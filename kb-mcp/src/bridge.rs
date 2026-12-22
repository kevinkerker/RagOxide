//! The flow of the program `ragoxide-mcp` (F-J15, ADR 0206, ADR 0209, ADR 0214): stdio
//! of the client on one side, the channel of the app on the other.
//!
//! Without a connection it answers the handshake, `tools/list` and
//! `resources/templates/list` itself (the same code as the server) and everything that
//! needs the knowledge base with `unavailable`. It connects at the start and on every
//! `tools/call`, `resources/list` and `resources/read` without a connection, replays the
//! remembered `initialize` with its own id, swallows that answer and from then on passes
//! lines through byte for byte. When the channel ends, every open request gets exactly
//! one answer `unavailable`, and the program goes back to answering itself.

use std::collections::{HashMap, HashSet};
use std::io;
use std::time::Duration;

use futures::FutureExt;
use futures::StreamExt;
use futures::channel::mpsc::{self, UnboundedSender};
use futures::future::BoxFuture;
use futures::stream::BoxStream;
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::connection::{Ending, LineRead, after_drain, lines, write_lines, writer_ended};
use crate::diag::{Level, log};
use crate::protocol::{
    Era, Incoming, Local, MAX_LINE_BYTES, RpcError, answer_locally, classify, code, error_line,
    finish, id_key, request_era, response_line,
};
use crate::tools::{self, ToolResult, UNAVAILABLE, UNAVAILABLE_MESSAGE};

/// Longest line accepted from the app (results with whole documents are large).
#[cfg(any(windows, unix))]
const APP_LINE_LIMIT: usize = 256 * 1024 * 1024;

/// How long queued lines may take to reach the client after stdin ended.
const DRAIN_LIMIT: Duration = Duration::from_secs(1);

/// Prefix of the ids of replayed `initialize` requests, whose answers are swallowed.
const REPLAY_PREFIX: &str = "ragoxide-mcp-replay-";

/// Where the program finds the app and whom it must belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeOptions {
    /// Full name of the pipe, `\\.\pipe\…` (see [`crate::pipe_name`]).
    #[cfg(windows)]
    pub pipe_name: String,
    /// SID (`S-1-5-…`) the process behind the pipe must belong to (F-J17, task 2).
    #[cfg(windows)]
    pub expected_owner: String,
    /// Path of the socket of the app (see [`crate::socket_path`]).
    #[cfg(unix)]
    pub socket_path: std::path::PathBuf,
    /// User id the process behind the socket must run as (F-J17-mac).
    #[cfg(unix)]
    pub expected_uid: u32,
}

impl BridgeOptions {
    /// The channel of the app of the current user: the pipe after [`crate::pipe_name`],
    /// owned by the user this process runs as.
    #[cfg(windows)]
    pub fn for_current_user() -> io::Result<Self> {
        Ok(Self {
            pipe_name: crate::pipe_name(),
            expected_owner: crate::pipe_security::current_user_sid()?,
        })
    }

    /// The channel of the app of the current user: the socket after
    /// [`crate::socket_path`], served by a process of the user this process runs as.
    /// Needs a running `tokio` runtime (for [`crate::socket_security::current_uid`]).
    #[cfg(unix)]
    pub fn for_current_user() -> io::Result<Self> {
        Ok(Self {
            socket_path: crate::socket_path()?,
            expected_uid: crate::socket_security::current_uid()?,
        })
    }

    /// Without a channel on this platform.
    #[cfg(not(any(windows, unix)))]
    pub fn for_current_user() -> io::Result<Self> {
        Ok(Self {})
    }
}

/// An open connection to the app.
struct Link {
    to_app: UnboundedSender<Vec<u8>>,
    lines: BoxStream<'static, io::Result<LineRead>>,
    writing: BoxFuture<'static, io::Result<()>>,
}

impl Link {
    #[cfg(any(windows, unix))]
    fn new<R, W>(reader: R, writer: W) -> Self
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let (to_app, queue) = mpsc::unbounded();
        Self {
            to_app,
            lines: lines(reader, APP_LINE_LIMIT).boxed(),
            writing: write_lines(writer, queue).boxed(),
        }
    }
}

/// Opens the pipe and checks its owner before the first byte; `None` without a usable
/// channel.
#[cfg(windows)]
async fn open_link(options: &BridgeOptions) -> Option<Link> {
    use tokio::net::windows::named_pipe::ClientOptions;
    /// All instances are busy for a moment (the server creates the next one at once).
    const ERROR_PIPE_BUSY: i32 = 231;
    let mut attempts = 0;
    let client = loop {
        match ClientOptions::new().open(&options.pipe_name) {
            Ok(client) => break client,
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempts < 20 => {
                attempts += 1;
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Err(error) => {
                log(Level::Debug, format_args!("no channel: {:?}", error.kind()));
                return None;
            }
        }
    };
    if let Err(error) = crate::pipe_security::check_server_owner(&client, &options.expected_owner) {
        log(
            Level::Error,
            format_args!(
                "channel refused, its server belongs to another user: {:?}",
                error.kind()
            ),
        );
        return None;
    }
    log(Level::Info, format_args!("channel connected"));
    let (reader, writer) = tokio::io::split(client);
    Some(Link::new(reader, writer))
}

/// Connects to the socket and checks the user of its server before the first byte
/// (F-J15-mac, F-J17-mac); `None` without a usable channel.
#[cfg(unix)]
async fn open_link(options: &BridgeOptions) -> Option<Link> {
    let stream = match tokio::net::UnixStream::connect(&options.socket_path).await {
        Ok(stream) => stream,
        Err(error) => {
            log(Level::Debug, format_args!("no channel: {:?}", error.kind()));
            return None;
        }
    };
    if let Err(error) = crate::socket_security::check_peer_owner(&stream, options.expected_uid) {
        // Dropping the stream closes it before anything was written.
        log(
            Level::Error,
            format_args!(
                "channel refused, its server belongs to another user: {:?}",
                error.kind()
            ),
        );
        return None;
    }
    log(Level::Info, format_args!("channel connected"));
    let (reader, writer) = stream.into_split();
    Some(Link::new(reader, writer))
}

#[cfg(not(any(windows, unix)))]
async fn open_link(_options: &BridgeOptions) -> Option<Link> {
    None
}

/// A request passed to the app and not answered yet.
struct Open {
    tool: bool,
    era: Era,
    count: u32,
}

enum AppEvent {
    Line(Vec<u8>),
    Closed,
}

/// The next line of the app, or the end of the channel; never ready without a channel.
async fn next_from_app(link: &mut Option<Link>) -> AppEvent {
    let Some(link) = link else {
        return std::future::pending().await;
    };
    tokio::select! {
        line = link.lines.next() => match line {
            Some(Ok(LineRead::Line(line))) => AppEvent::Line(line),
            Some(Ok(LineRead::TooLong)) | Some(Err(_)) | None => AppEvent::Closed,
        },
        _ = &mut link.writing => AppEvent::Closed,
    }
}

struct Bridge<'a> {
    options: &'a BridgeOptions,
    out: UnboundedSender<Vec<u8>>,
    link: Option<Link>,
    open: HashMap<String, Open>,
    initialize: Option<Value>,
    initialized: Option<Vec<u8>>,
    replays: u64,
    replay_ids: HashSet<String>,
}

impl Bridge<'_> {
    fn send(&self, line: String) {
        let _ = self.out.unbounded_send(line.into_bytes());
    }

    fn unavailable(&self, id: &Value, tool: bool, era: Era) {
        if tool {
            let result = ToolResult::error(UNAVAILABLE, UNAVAILABLE_MESSAGE, None);
            self.send(response_line(id, finish(era, false, result.into_map())));
        } else {
            self.send(error_line(
                id,
                &tools::own_error(UNAVAILABLE, UNAVAILABLE_MESSAGE),
            ));
        }
    }

    /// Connects and replays the remembered handshake; false without a channel.
    async fn connect(&mut self) -> bool {
        let Some(link) = open_link(self.options).await else {
            return false;
        };
        if let Some(params) = &self.initialize {
            self.replays += 1;
            let id = Value::String(format!("{REPLAY_PREFIX}{}", self.replays));
            self.replay_ids.insert(id_key(&id));
            let request =
                json!({"jsonrpc": "2.0", "id": id, "method": "initialize", "params": params});
            let _ = link.to_app.unbounded_send(request.to_string().into_bytes());
            if let Some(initialized) = &self.initialized {
                let _ = link.to_app.unbounded_send(initialized.clone());
            }
            log(Level::Info, format_args!("handshake replayed"));
        }
        self.link = Some(link);
        true
    }

    /// Passes a client line to the app unchanged and tracks open requests.
    fn forward(&mut self, line: Vec<u8>, message: Option<&Incoming>) {
        match message {
            Some(Incoming::Request { id, method, params }) => {
                let era = request_era(params).unwrap_or(Era::Legacy);
                let open = self.open.entry(id_key(id)).or_insert(Open {
                    tool: method == "tools/call",
                    era,
                    count: 0,
                });
                open.count += 1;
            }
            Some(Incoming::Notification { method, params })
                if method == "notifications/cancelled" =>
            {
                // The app sends nothing more for a cancelled request (F-J8).
                if let Some(request) = params.get("requestId") {
                    self.open.remove(&id_key(request));
                }
            }
            _ => {}
        }
        if let Some(link) = &self.link {
            let _ = link.to_app.unbounded_send(line);
        }
    }

    async fn on_client(&mut self, line: LineRead) {
        let LineRead::Line(line) = line else {
            log(
                Level::Info,
                format_args!("line longer than 16 MiB discarded"),
            );
            return self.send(error_line(
                &Value::Null,
                &RpcError::new(
                    code::PARSE_ERROR,
                    "Parse error: the line is longer than 16 MiB",
                ),
            ));
        };
        let message = classify(&line);
        match &message {
            Some(Incoming::Request { method, params, .. }) if method == "initialize" => {
                self.initialize = Some(params.clone());
            }
            Some(Incoming::Notification { method, .. })
                if method == "notifications/initialized" =>
            {
                self.initialized = Some(line.clone());
            }
            _ => {}
        }
        if self.link.is_some() {
            return self.forward(line, message.as_ref());
        }
        let Some(Incoming::Request { id, method, params }) = &message else {
            if let Some(Incoming::Invalid { id, error }) = &message {
                self.send(error_line(id, error));
            }
            return;
        };
        match answer_locally(id, method, params) {
            Local::Answered(answer) => self.send(answer),
            Local::NeedsKnowledgeBase(era, _) => {
                if self.connect().await {
                    self.forward(line, message.as_ref());
                } else {
                    log(Level::Info, format_args!("{method}: unavailable"));
                    self.unavailable(id, method == "tools/call", era);
                }
            }
        }
    }

    fn on_app(&mut self, line: Vec<u8>) {
        if let Ok(Value::Object(message)) = serde_json::from_slice::<Value>(&line)
            && !message.contains_key("method")
            && let Some(id) = message.get("id")
        {
            let key = id_key(id);
            if self.replay_ids.remove(&key) {
                return;
            }
            if let Some(open) = self.open.get_mut(&key) {
                open.count = open.count.saturating_sub(1);
                if open.count == 0 {
                    self.open.remove(&key);
                }
            }
        }
        let _ = self.out.unbounded_send(line);
    }

    /// The channel ended: every open request gets `unavailable` in its form (F-J15 d).
    fn lost(&mut self) {
        log(
            Level::Info,
            format_args!("channel lost, {} requests open", self.open.len()),
        );
        self.link = None;
        self.replay_ids.clear();
        for (key, open) in std::mem::take(&mut self.open) {
            let id: Value = serde_json::from_str(&key).unwrap_or(Value::Null);
            self.unavailable(&id, open.tool, open.era);
        }
    }
}

enum Event {
    WriterEnded(io::Result<()>),
    Client(Option<io::Result<LineRead>>),
    App(AppEvent),
}

/// Runs the flow of the program `ragoxide-mcp` (F-J15) between the client on `input` and
/// `output` and the channel described by `options`, until `input` ends. Opens no network
/// connection and never starts the app (ADR 0209).
///
/// A write that fails because the client closed the connection is a normal end: the
/// function writes one line without content to stderr and returns `Ok` (F-J8, ADR 0292).
pub async fn run_bridge<R, W>(input: R, output: W, options: &BridgeOptions) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let ending = run(input, output, options).await?;
    if ending == Ending::ClientGone {
        crate::diag::client_gone_notice();
    }
    Ok(())
}

async fn run<R, W>(input: R, output: W, options: &BridgeOptions) -> io::Result<Ending>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let (out, queue) = mpsc::unbounded::<Vec<u8>>();
    let writing = write_lines(output, queue);
    futures::pin_mut!(writing);
    let input = lines(input, MAX_LINE_BYTES);
    futures::pin_mut!(input);
    let mut bridge = Bridge {
        options,
        out,
        link: None,
        open: HashMap::new(),
        initialize: None,
        initialized: None,
        replays: 0,
        replay_ids: HashSet::new(),
    };
    bridge.connect().await;
    let ended = loop {
        let event = tokio::select! {
            biased;
            result = &mut writing => Event::WriterEnded(result),
            line = input.next() => Event::Client(line),
            event = next_from_app(&mut bridge.link) => Event::App(event),
        };
        match event {
            Event::WriterEnded(result) => return writer_ended(result),
            Event::Client(None) => break Ok(()),
            Event::Client(Some(Err(error))) => break Err(error),
            Event::Client(Some(Ok(line))) => bridge.on_client(line).await,
            Event::App(AppEvent::Line(line)) => bridge.on_app(line),
            Event::App(AppEvent::Closed) => bridge.lost(),
        }
    };
    log(Level::Info, format_args!("input ended"));
    // Closes the channel; the app cancels the requests of this connection (F-J8).
    drop(bridge);
    after_drain(tokio::time::timeout(DRAIN_LIMIT, writing).await, ended)
}
