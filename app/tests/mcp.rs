//! The MCP switch and channel of the app over the Phase 0 backend (F-O22, O52; ADR 0212,
//! 0248, 0279, 0284): off without a file, `set_mcp_enabled` writes the switch and opens
//! or closes the channel, an error while opening comes back and leaves the switch off,
//! and after a restart the stored value holds.

use std::path::Path;
use std::sync::Arc;

use kb_core::{ErrorKind, KnowledgeBase};
use ragoxide_app::backend::EventSink;
use ragoxide_app::mcp::{Endpoint, McpChannel, SWITCH_FILE, mcp_error_kind, read_switch};
use ragoxide_app::mock::{self, MockSetup};

async fn knowledge_base() -> KnowledgeBase {
    let emit: EventSink = Arc::new(|_| {});
    let MockSetup { backend, .. } = mock::seeded_backend(emit, &mock::MockConfig::default())
        .await
        .unwrap();
    backend.knowledge_base().clone()
}

/// An endpoint of its own per test: a socket below `dir` on unix (the temporary folder
/// must be short, socket addresses take 103 bytes on macOS), a pipe of its own name on
/// Windows.
fn endpoint(dir: &Path) -> Endpoint {
    #[cfg(unix)]
    {
        Endpoint::Socket(kb_mcp::socket_path_in(dir))
    }
    #[cfg(windows)]
    {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let _ = dir;
        Endpoint::Pipe(format!(
            r"\\.\pipe\ragoxide-app-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ))
    }
}

fn stored(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(SWITCH_FILE)).ok()
}

/// Sends `initialize` over the socket and returns the answer line (what `ragoxide-mcp`
/// does when it connects).
#[cfg(unix)]
async fn initialize(endpoint: &Endpoint) -> std::io::Result<String> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let Endpoint::Socket(path) = endpoint;
    let stream = tokio::net::UnixStream::connect(path).await?;
    let (reader, mut writer) = stream.into_split();
    writer
        .write_all(
            b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\
              \"protocolVersion\":\"2025-11-25\",\"capabilities\":{},\
              \"clientInfo\":{\"name\":\"test\",\"version\":\"1\"}}}\n",
        )
        .await?;
    let mut line = String::new();
    BufReader::new(reader).read_line(&mut line).await?;
    Ok(line)
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_file_mcp_is_off_and_the_channel_closed() {
    let dir = tempfile::tempdir().unwrap();
    let channel = McpChannel::with_endpoint(
        knowledge_base().await,
        dir.path().to_owned(),
        endpoint(dir.path()),
    );
    assert!(!channel.start().await.unwrap());
    assert!(!channel.is_open().await);
    assert_eq!(stored(dir.path()), None, "starting writes nothing");
    #[cfg(unix)]
    assert!(initialize(channel.endpoint()).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unreadable_file_is_off() {
    let dir = tempfile::tempdir().unwrap();
    for content in ["", "true", "{\"enabled\":\"yes\"}", "{\"enabled\":tru"] {
        std::fs::write(dir.path().join(SWITCH_FILE), content).unwrap();
        assert!(!read_switch(dir.path()), "{content:?}");
    }
    // A folder in place of the file cannot be read.
    std::fs::remove_file(dir.path().join(SWITCH_FILE)).unwrap();
    std::fs::create_dir(dir.path().join(SWITCH_FILE)).unwrap();
    assert!(!read_switch(dir.path()));
    let channel = McpChannel::with_endpoint(
        knowledge_base().await,
        dir.path().to_owned(),
        endpoint(dir.path()),
    );
    assert!(!channel.start().await.unwrap());
    assert!(!channel.is_open().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_on_writes_and_opens_turning_off_writes_and_closes() {
    let dir = tempfile::tempdir().unwrap();
    let kb = knowledge_base().await;
    let settings = kb.store().settings().await.unwrap();
    let channel =
        McpChannel::with_endpoint(kb.clone(), dir.path().to_owned(), endpoint(dir.path()));

    channel.set_enabled(true).await.unwrap();
    assert!(channel.is_open().await);
    assert_eq!(stored(dir.path()).as_deref(), Some("{\"enabled\":true}"));
    assert!(read_switch(dir.path()));
    assert!(
        !dir.path().join(format!("{SWITCH_FILE}.tmp")).exists(),
        "the temporary file is renamed"
    );
    #[cfg(unix)]
    {
        let answer = initialize(channel.endpoint()).await.unwrap();
        assert!(answer.contains("\"serverInfo\""), "{answer}");
        assert!(answer.contains("\"id\":1"), "{answer}");
    }
    // Turning on twice keeps the one channel.
    channel.set_enabled(true).await.unwrap();
    assert!(channel.is_open().await);

    channel.set_enabled(false).await.unwrap();
    assert!(!channel.is_open().await);
    assert_eq!(stored(dir.path()).as_deref(), Some("{\"enabled\":false}"));
    #[cfg(unix)]
    {
        let Endpoint::Socket(path) = channel.endpoint();
        assert!(!path.exists(), "the socket file is removed");
        assert!(initialize(channel.endpoint()).await.is_err());
    }
    // The switch is no setting (ADR 0279).
    assert_eq!(kb.store().settings().await.unwrap(), settings);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_error_while_opening_comes_back_and_the_switch_stays_off() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let kb = knowledge_base().await;
    let place = endpoint(dir.path());
    // Another program serves the channel already.
    let first = McpChannel::with_endpoint(kb.clone(), other.path().to_owned(), place.clone());
    first.set_enabled(true).await.unwrap();

    let channel = McpChannel::with_endpoint(kb, dir.path().to_owned(), place);
    let error = channel.set_enabled(true).await.unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse, "{error}");
    assert_eq!(mcp_error_kind(&error), ErrorKind::ResourceBusy);
    assert!(!channel.is_open().await);
    assert_eq!(stored(dir.path()).as_deref(), Some("{\"enabled\":false}"));
    // The first channel still serves.
    assert!(first.is_open().await);
    first.shutdown().await;

    // Once the channel is free, turning on works.
    channel.set_enabled(true).await.unwrap();
    assert!(channel.is_open().await);
    channel.shutdown().await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_with_other_rights_is_an_io_error_naming_the_reason() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("mcp");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let channel = McpChannel::with_endpoint(
        knowledge_base().await,
        dir.path().to_owned(),
        endpoint(dir.path()),
    );
    let error = channel.set_enabled(true).await.unwrap_err();
    assert_eq!(mcp_error_kind(&error), ErrorKind::Io);
    assert!(error.to_string().contains("0755"), "{error}");
    assert!(!read_switch(dir.path()));
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_restart_the_stored_value_holds() {
    let dir = tempfile::tempdir().unwrap();
    let kb = knowledge_base().await;
    let place = endpoint(dir.path());

    let before = McpChannel::with_endpoint(kb.clone(), dir.path().to_owned(), place.clone());
    before.set_enabled(true).await.unwrap();
    before.shutdown().await;
    assert!(!before.is_open().await);
    assert!(
        read_switch(dir.path()),
        "the end of the app keeps the switch"
    );

    let after = McpChannel::with_endpoint(kb.clone(), dir.path().to_owned(), place.clone());
    assert!(after.start().await.unwrap());
    assert!(after.is_open().await);
    #[cfg(unix)]
    assert!(
        initialize(after.endpoint())
            .await
            .unwrap()
            .contains("serverInfo")
    );
    after.set_enabled(false).await.unwrap();
    after.shutdown().await;

    let off = McpChannel::with_endpoint(kb, dir.path().to_owned(), place);
    assert!(!off.start().await.unwrap());
    assert!(!off.is_open().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_open_at_start_keeps_the_switch_on() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let kb = knowledge_base().await;
    let place = endpoint(dir.path());
    ragoxide_app::mcp::write_switch(dir.path(), true).unwrap();
    let busy = McpChannel::with_endpoint(kb.clone(), other.path().to_owned(), place.clone());
    busy.set_enabled(true).await.unwrap();

    let channel = McpChannel::with_endpoint(kb, dir.path().to_owned(), place);
    let error = channel.start().await.unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
    assert!(!channel.is_open().await);
    assert!(read_switch(dir.path()), "the user's choice stays");
    busy.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn after_the_end_nothing_opens_and_the_switch_stays() {
    let dir = tempfile::tempdir().unwrap();
    let channel = McpChannel::with_endpoint(
        knowledge_base().await,
        dir.path().to_owned(),
        endpoint(dir.path()),
    );
    channel.set_enabled(true).await.unwrap();
    channel.shutdown().await;
    assert!(!channel.is_open().await);
    let error = channel.set_enabled(true).await.unwrap_err();
    assert_eq!(mcp_error_kind(&error), ErrorKind::Cancelled);
    let error = channel.set_enabled(false).await.unwrap_err();
    assert_eq!(mcp_error_kind(&error), ErrorKind::Cancelled);
    assert!(read_switch(dir.path()));
    assert!(!channel.is_open().await);
}

/// Turning on opens first and writes then: with a busy endpoint and a data folder that
/// cannot be written, the error is the one of opening, not of writing.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn turning_on_opens_before_it_writes() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir(&data).unwrap();
    let place = endpoint(dir.path());
    let kb = knowledge_base().await;
    let busy = McpChannel::with_endpoint(kb.clone(), dir.path().join("other"), place.clone());
    busy.set_enabled(true).await.unwrap();

    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o500)).unwrap();
    let channel = McpChannel::with_endpoint(kb, data.clone(), place);
    let error = channel.set_enabled(true).await.unwrap_err();
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse, "{error}");
    assert_eq!(stored(&data), None);
    busy.shutdown().await;
}

/// The end of the app closes the channel before the components are freed: when they
/// are, the channel is closed, its socket gone and it opens no more.
#[tokio::test(flavor = "multi_thread")]
async fn the_end_closes_the_channel_before_the_components() {
    let dir = tempfile::tempdir().unwrap();
    let channel = Arc::new(McpChannel::with_endpoint(
        knowledge_base().await,
        dir.path().to_owned(),
        endpoint(dir.path()),
    ));
    channel.set_enabled(true).await.unwrap();
    let seen = Arc::clone(&channel);
    let freed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mark = Arc::clone(&freed);
    ragoxide_app::mcp::finish(Some(Arc::clone(&channel)), async move {
        assert!(!seen.is_open().await, "the channel still runs");
        #[cfg(unix)]
        {
            let Endpoint::Socket(path) = seen.endpoint();
            assert!(!path.exists(), "the socket is still there");
        }
        let error = seen.set_enabled(true).await.unwrap_err();
        assert_eq!(mcp_error_kind(&error), ErrorKind::Cancelled);
        mark.store(true, std::sync::atomic::Ordering::SeqCst);
    })
    .await;
    assert!(freed.load(std::sync::atomic::Ordering::SeqCst));
}

/// A channel set up while the app ends is refused by the closed slot, so that the start
/// closes it again instead of leaving a socket behind.
#[tokio::test(flavor = "multi_thread")]
async fn a_closed_slot_refuses_a_late_channel() {
    let dir = tempfile::tempdir().unwrap();
    let channel = Arc::new(McpChannel::with_endpoint(
        knowledge_base().await,
        dir.path().to_owned(),
        endpoint(dir.path()),
    ));
    let slot = ragoxide_app::mcp::McpSlot::default();
    assert!(slot.set(Arc::clone(&channel)));
    assert!(slot.take().is_some());
    assert!(slot.is_closed());
    assert!(!slot.set(Arc::clone(&channel)));
    assert!(slot.get().is_none());
}
