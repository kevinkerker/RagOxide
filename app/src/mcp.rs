//! The MCP channel of the app (F-O22, O52; ADR 0206, 0212, 0248, 0279, 0284, 0305).
//!
//! The MCP server of package J runs inside the app over the same [`KnowledgeBase`];
//! clients reach it through the program `ragoxide-mcp` and the channel: a Unix domain
//! socket `mcp/mcp.sock` in the data folder on unix (ADR 0305), a named pipe of the user
//! on Windows. The channel is open only while the switch is on.
//!
//! The switch lies in its own file [`SWITCH_FILE`] in the data folder, written
//! atomically (temporary file, `fsync`, rename): `{"enabled":true}` or
//! `{"enabled":false}`. A missing, unreadable or malformed file means off (ADR 0212,
//! 0279); `Settings` of `kb-core` carries no switch.
//!
//! Lifecycle (seam of stage 1, `lib.rs`): the app opens the channel after the wiring if
//! the switch is on ([`McpChannel::start`]); `set_mcp_enabled` writes the switch and
//! opens or closes the channel ([`McpChannel::set_enabled`]); the end of the app closes
//! it before the components are freed ([`McpChannel::shutdown`]).

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use kb_core::{CancellationToken, ErrorKind, KnowledgeBase};
use kb_mcp::McpServer;

use crate::api::{ApiError, McpState};
use serde::{Deserialize, Serialize};

/// File of the switch in the data folder.
pub const SWITCH_FILE: &str = "mcp.json";

/// How long opening may take before the channel counts as open. Opening is local work
/// (folder, rights, first instance, bind); a failure ends the serving future within this
/// time, a running channel keeps it pending.
pub const OPEN_WAIT: Duration = Duration::from_millis(200);

#[derive(Serialize, Deserialize)]
struct Switch {
    enabled: bool,
}

/// The stored switch in `data_dir`; off without a readable, well-formed file.
pub fn read_switch(data_dir: &Path) -> bool {
    std::fs::read(data_dir.join(SWITCH_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Switch>(&bytes).ok())
        .is_some_and(|switch| switch.enabled)
}

/// Writes the switch to `data_dir` atomically: a temporary file next to it, flushed to
/// disk, then renamed over [`SWITCH_FILE`]. A reader sees the old or the new file, never
/// a partial one.
pub fn write_switch(data_dir: &Path, enabled: bool) -> io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let temporary = data_dir.join(format!("{SWITCH_FILE}.tmp"));
    let mut file = std::fs::File::create(&temporary)?;
    file.write_all(&serde_json::to_vec(&Switch { enabled })?)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&temporary, data_dir.join(SWITCH_FILE))
}

/// Where the channel listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Endpoint {
    /// A Unix domain socket at this path (F-J1-mac).
    #[cfg(unix)]
    Socket(PathBuf),
    /// A named pipe of this full name (F-J1).
    #[cfg(windows)]
    Pipe(String),
}

impl Endpoint {
    /// The channel of the app with the data folder `data_dir`: the socket
    /// `mcp/mcp.sock` in it (where `ragoxide-mcp` looks while it is the default data
    /// folder), on Windows the pipe of the user.
    pub fn of_app(data_dir: &Path) -> Self {
        #[cfg(unix)]
        {
            Self::Socket(kb_mcp::socket_path_in(data_dir))
        }
        #[cfg(windows)]
        {
            let _ = data_dir;
            Self::Pipe(kb_mcp::pipe_name())
        }
    }
}

async fn serve(server: McpServer, endpoint: Endpoint, token: CancellationToken) -> io::Result<()> {
    match endpoint {
        #[cfg(unix)]
        Endpoint::Socket(path) => server.serve_socket_at(&path, token).await,
        #[cfg(windows)]
        Endpoint::Pipe(name) => server.serve_pipe_named(&name, token).await,
    }
}

/// Drives `serving` (opening, then serving the channel) for up to [`OPEN_WAIT`]: if it
/// ends within that time, opening failed and its error comes back; if it still runs, the
/// channel is open and `serving` goes on as a task.
pub async fn start_serving<F>(serving: F) -> io::Result<tokio::task::JoinHandle<io::Result<()>>>
where
    F: std::future::Future<Output = io::Result<()>> + Send + 'static,
{
    let mut serving = Box::pin(serving);
    if let Ok(result) = tokio::time::timeout(OPEN_WAIT, serving.as_mut()).await {
        return Err(result
            .err()
            .unwrap_or_else(|| io::Error::other("the MCP channel closed at once")));
    }
    Ok(tokio::spawn(serving))
}

struct Open {
    token: CancellationToken,
    task: tokio::task::JoinHandle<io::Result<()>>,
}

#[derive(Default)]
struct State {
    /// `None` after [`McpChannel::shutdown`]: the channel holds no reference to the
    /// knowledge base any more and opens no more.
    server: Option<McpServer>,
    open: Option<Open>,
    /// Kind and reason of the last failed opening (or of writing the switch while
    /// turning on); cleared by a successful opening and by turning off (ADR 0322).
    error: Option<ApiError>,
}

/// Receives the state of the channel after every change (`mcp_state_changed`).
pub type StateSink = Arc<dyn Fn(McpState) + Send + Sync>;

/// The channel and its switch. All calls run one after the other.
pub struct McpChannel {
    data_dir: PathBuf,
    endpoint: Endpoint,
    state: tokio::sync::Mutex<State>,
    notify: Option<StateSink>,
}

/// Error kind of `set_mcp_enabled` for an error of the channel: `resource_busy` if
/// another program serves the channel already (`AddrInUse`), `cancelled` at the end of
/// the app, otherwise `io` (rights of the folder, path too long, writing the switch).
pub fn mcp_error_kind(error: &io::Error) -> ErrorKind {
    match error.kind() {
        io::ErrorKind::AddrInUse => ErrorKind::ResourceBusy,
        io::ErrorKind::Interrupted => ErrorKind::Cancelled,
        _ => ErrorKind::Io,
    }
}

fn ending() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "the app is shutting down")
}

impl McpChannel {
    /// The channel of the app over `kb`, its switch in `data_dir`.
    pub fn new(kb: KnowledgeBase, data_dir: PathBuf) -> Self {
        let endpoint = Endpoint::of_app(&data_dir);
        Self::with_endpoint(kb, data_dir, endpoint)
    }

    /// Like [`McpChannel::new`] with another endpoint (tests).
    pub fn with_endpoint(kb: KnowledgeBase, data_dir: PathBuf, endpoint: Endpoint) -> Self {
        Self {
            data_dir,
            endpoint,
            state: tokio::sync::Mutex::new(State {
                server: Some(McpServer::new(kb)),
                open: None,
                error: None,
            }),
            notify: None,
        }
    }

    /// Sends the state to `notify` after every change: after the start (if the switch is
    /// on or opening failed) and after every `set_enabled` (ADR 0322).
    pub fn with_notify(mut self, notify: StateSink) -> Self {
        self.notify = Some(notify);
        self
    }

    /// `get_mcp_state` (ADR 0322): the stored switch, whether the channel is open and the
    /// error of the last opening.
    pub async fn state(&self) -> McpState {
        let state = self.state.lock().await;
        self.snapshot(&state).await
    }

    async fn snapshot(&self, state: &State) -> McpState {
        let data_dir = self.data_dir.clone();
        let enabled = tokio::task::spawn_blocking(move || read_switch(&data_dir))
            .await
            .unwrap_or(false);
        McpState {
            enabled,
            open: state
                .open
                .as_ref()
                .is_some_and(|open| !open.task.is_finished()),
            error: state.error.clone(),
        }
    }

    /// Records the outcome of an opening (or writing while turning on) and tells the
    /// listener. The end of the app is no error of the channel.
    async fn changed(&self, state: &mut State, outcome: &io::Result<()>) {
        match outcome {
            Ok(()) => state.error = None,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => return,
            Err(error) => {
                state.error = Some(ApiError::new(mcp_error_kind(error), error.to_string()));
            }
        }
        if let Some(notify) = &self.notify {
            notify(self.snapshot(state).await);
        }
    }

    /// Where the channel listens.
    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    /// At the start of the app: opens the channel if the stored switch is on. `Ok(true)`
    /// if it is open, `Ok(false)` if the switch is off. A failure leaves the switch as it
    /// is; the user can turn it on again.
    pub async fn start(&self) -> io::Result<bool> {
        let data_dir = self.data_dir.clone();
        let enabled = tokio::task::spawn_blocking(move || read_switch(&data_dir))
            .await
            .unwrap_or(false);
        if !enabled {
            return Ok(false);
        }
        let mut state = self.state.lock().await;
        let opened = self.open(&mut state).await;
        self.changed(&mut state, &opened).await;
        opened.map(|()| true)
    }

    /// `set_mcp_enabled` (F-O22, O52). On: opens the channel, then writes the switch; if
    /// opening fails, the error comes back and the switch is written off. Off: writes the
    /// switch and closes the channel (also when writing fails; the error comes back).
    pub async fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        let mut state = self.state.lock().await;
        if state.server.is_none() {
            return Err(ending());
        }
        let outcome = self.switch(&mut state, enabled).await;
        self.changed(&mut state, &outcome).await;
        outcome
    }

    async fn switch(&self, state: &mut State, enabled: bool) -> io::Result<()> {
        if enabled {
            if let Err(error) = self.open(state).await {
                if let Err(written) = self.write(false).await {
                    crate::log::event(&format!("mcp switch not written off: {:?}", written.kind()));
                }
                return Err(error);
            }
            if let Err(error) = self.write(true).await {
                Self::close(state).await;
                return Err(error);
            }
            Ok(())
        } else {
            let written = self.write(false).await;
            Self::close(state).await;
            written
        }
    }

    /// Whether the channel is open now.
    pub async fn is_open(&self) -> bool {
        self.state
            .lock()
            .await
            .open
            .as_ref()
            .is_some_and(|open| !open.task.is_finished())
    }

    /// At the end of the app: closes the channel (running MCP requests are cancelled,
    /// connections closed within one second, the socket file removed) and drops the
    /// server, so that the components can be freed. The switch stays as it is.
    pub async fn shutdown(&self) {
        let mut state = self.state.lock().await;
        Self::close(&mut state).await;
        state.server = None;
    }

    async fn write(&self, enabled: bool) -> io::Result<()> {
        let data_dir = self.data_dir.clone();
        tokio::task::spawn_blocking(move || write_switch(&data_dir, enabled))
            .await
            .map_err(io::Error::other)?
    }

    async fn open(&self, state: &mut State) -> io::Result<()> {
        if state
            .open
            .as_ref()
            .is_some_and(|open| !open.task.is_finished())
        {
            return Ok(());
        }
        Self::close(state).await;
        let server = state.server.clone().ok_or_else(ending)?;
        let token = CancellationToken::new();
        let task = start_serving(serve(server, self.endpoint.clone(), token.clone())).await?;
        state.open = Some(Open { token, task });
        Ok(())
    }

    async fn close(state: &mut State) {
        if let Some(open) = state.open.take() {
            open.token.cancel();
            let _ = open.task.await;
        }
    }
}

/// The channel of the running app (Tauri state), set once the backend is ready and
/// taken at the end. After [`McpSlot::take`] the slot is closed: a channel that the start
/// set up meanwhile is refused, so that its caller shuts it down.
#[derive(Default)]
pub struct McpSlot(Mutex<SlotState>);

#[derive(Default)]
enum SlotState {
    #[default]
    Empty,
    Set(Arc<McpChannel>),
    Closed,
}

impl McpSlot {
    fn state(&self) -> std::sync::MutexGuard<'_, SlotState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds `channel`; `false` if the app ends already and the slot is closed.
    pub fn set(&self, channel: Arc<McpChannel>) -> bool {
        let mut state = self.state();
        if matches!(*state, SlotState::Closed) {
            return false;
        }
        *state = SlotState::Set(channel);
        true
    }

    /// Whether the app ends already.
    pub fn is_closed(&self) -> bool {
        matches!(*self.state(), SlotState::Closed)
    }

    /// The channel, if the app runs.
    pub fn get(&self) -> Option<Arc<McpChannel>> {
        match &*self.state() {
            SlotState::Set(channel) => Some(Arc::clone(channel)),
            SlotState::Empty | SlotState::Closed => None,
        }
    }

    /// Takes the channel at the end of the app and closes the slot.
    pub fn take(&self) -> Option<Arc<McpChannel>> {
        match std::mem::replace(&mut *self.state(), SlotState::Closed) {
            SlotState::Set(channel) => Some(channel),
            SlotState::Empty | SlotState::Closed => None,
        }
    }
}

/// The end of the app (F-O9, ADR 0248): first the MCP channel, which cancels running MCP
/// requests and lets go of the knowledge base, then `components`, which free the
/// components and need the last references to them.
pub async fn finish(
    mcp: Option<Arc<McpChannel>>,
    components: impl std::future::Future<Output = ()>,
) {
    if let Some(mcp) = mcp {
        mcp.shutdown().await;
    }
    components.await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failure_after_a_while_within_the_window_is_an_error() {
        // Opening that takes 100 ms (as `connect` to an existing socket could) still
        // counts: the window must be wider than that.
        let late = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            Err(io::Error::new(io::ErrorKind::AddrInUse, "late"))
        };
        let error = start_serving(late).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AddrInUse);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_serving_future_that_runs_on_counts_as_open() {
        let token = CancellationToken::new();
        let stop = token.clone();
        let task = start_serving(async move {
            stop.cancelled().await;
            Ok(())
        })
        .await
        .unwrap();
        assert!(!task.is_finished());
        token.cancel();
        task.await.unwrap().unwrap();
    }

    #[test]
    fn taking_closes_the_slot() {
        let slot = McpSlot::default();
        assert!(!slot.is_closed());
        assert!(slot.take().is_none());
        assert!(slot.is_closed());
        assert!(slot.get().is_none());
    }
}
