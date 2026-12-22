//! The channel of the app on unix and the flow of the program `ragoxide-mcp` against it
//! in this process (J21-mac, J22, J23, J41 over the socket; F-J1-mac, F-J15-mac,
//! F-J17-mac). The counterpart of `tests/pipe.rs`.
//!
//! Every test uses a folder of its own under the temporary folder, removed at its end;
//! the rights are read with `std::fs::symlink_metadata`.
#![cfg(unix)]

mod common;

use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use futures::StreamExt;
use kb_core::mock::{Gate, GatedGenerator, MockGenerator};
use kb_core::{AnswerLevel, AnswerPhase, CancellationToken, Generator};
use kb_mcp::socket_security::{check_peer_owner, current_uid};
use kb_mcp::{BridgeOptions, McpServer, UNAVAILABLE_MESSAGE, run_bridge, socket_path_in};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinHandle;

/// A user id that belongs to nobody on this machine.
const INVENTED_UID: u32 = 4_242_424;

/// A short folder of its own under the temporary folder (as data folder of the app),
/// removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rx-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// The socket of the channel in this data folder.
    fn socket(&self) -> PathBuf {
        socket_path_in(&self.0)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Connects to the socket at `path`, waiting while it does not exist yet.
async fn open_client(path: &Path) -> UnixStream {
    let started = Instant::now();
    loop {
        match UnixStream::connect(path).await {
            Ok(client) => return client,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) && started.elapsed() < WAIT =>
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            Err(error) => panic!("cannot connect to the socket: {error}"),
        }
    }
}

/// A raw client over the socket at `path`.
async fn socket_client(path: &Path) -> Client {
    let (read, write) = open_client(path).await.into_split();
    Client::new(read, write)
}

/// Starts the channel of `server` at `path`; it serves until the token fires.
fn start_channel(
    server: &McpServer,
    path: &Path,
) -> (CancellationToken, JoinHandle<io::Result<()>>) {
    let token = CancellationToken::new();
    let server = server.clone();
    let path = path.to_owned();
    let shutdown = token.clone();
    let task = tokio::spawn(async move { server.serve_socket_at(&path, shutdown).await });
    (token, task)
}

/// Runs the flow of the program against the socket at `path` with the expected user id
/// `uid`; the test talks to it over an in-memory connection.
fn start_bridge(path: &Path, uid: u32) -> (Client, JoinHandle<io::Result<()>>) {
    let options = BridgeOptions {
        socket_path: path.to_owned(),
        expected_uid: uid,
    };
    let (client_end, bridge_end) = tokio::io::duplex(1 << 22);
    let task = tokio::spawn(async move {
        let (read, write) = tokio::io::split(bridge_end);
        run_bridge(read, write, &options).await
    });
    let (read, write) = tokio::io::split(client_end);
    (Client::new(read, write), task)
}

/// The error of a channel at `path` that must not open; fails the test instead of
/// waiting forever if it opens.
async fn refused(server: &McpServer, path: &Path) -> io::Error {
    match tokio::time::timeout(
        Duration::from_secs(5),
        server.serve_socket_at(path, CancellationToken::new()),
    )
    .await
    {
        Ok(result) => result.unwrap_err(),
        Err(_) => panic!("the channel opened"),
    }
}

/// Owner and rights (`mode & 0o7777`) of `path`, not following a link.
fn owner_and_mode(path: &Path) -> (u32, u32) {
    let metadata = fs::symlink_metadata(path).unwrap();
    (metadata.uid(), metadata.mode() & 0o7777)
}

/// Checks the rights of F-J17-mac: folder `0700`, socket `0600`, both of the own user.
fn assert_rights(socket: &Path) {
    let own = current_uid().unwrap();
    let folder = socket.parent().unwrap();
    let metadata = fs::symlink_metadata(folder).unwrap();
    assert!(metadata.file_type().is_dir());
    assert_eq!(owner_and_mode(folder), (own, 0o700), "folder");
    let metadata = fs::symlink_metadata(socket).unwrap();
    assert!(metadata.file_type().is_socket());
    assert_eq!(owner_and_mode(socket), (own, 0o600), "socket");
}

/// A generator that stalls after `ReadingSources` until `gate` opens.
fn stalling(gate: &Gate) -> Arc<dyn Generator> {
    Arc::new(GatedGenerator::stalling(
        Arc::new(MockGenerator::new(REPLY)),
        gate.clone(),
    ))
}

fn ask(question: &str) -> Value {
    json!({"name": "ask", "arguments": {"question": question}})
}

#[tokio::test]
async fn j21_mac_rights_of_folder_and_socket() {
    let kit = Options::new().build().await;
    let scratch = Scratch::new("rights");
    let path = scratch.socket();
    // The data folder exists, the folder `mcp` not yet: the channel creates it.
    assert!(!path.parent().unwrap().exists());
    let (token, task) = start_channel(&kit.server, &path);
    let mut client = socket_client(&path).await;
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
    assert_rights(&path);
    let (uid, folder) = owner_and_mode(path.parent().unwrap());
    let (_, socket) = owner_and_mode(&path);
    eprintln!("J21-mac rights: uid {uid}, folder {folder:04o}, socket {socket:04o}");
    token.cancel();
    task.await.unwrap().unwrap();
    // After the shutdown the socket file is gone; the folder stays.
    assert!(
        fs::symlink_metadata(&path).is_err(),
        "the socket file is left"
    );
    assert!(path.parent().unwrap().is_dir());
}

#[tokio::test]
async fn j21_mac_four_connections_share_the_queue_and_close_on_shutdown() {
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let scratch = Scratch::new("four");
    let path = scratch.socket();
    let (token, task) = start_channel(&kit.server, &path);
    let mut clients = Vec::new();
    for _ in 0..4 {
        clients.push(socket_client(&path).await);
    }
    // All four are served at the same time.
    let mut ids = Vec::new();
    for client in &mut clients {
        ids.push(client.start("tools/list", json!({})).await);
    }
    for (client, id) in clients.iter_mut().zip(&ids) {
        assert!(client.wait(id).await.get("result").is_some());
    }
    // J19 (c) over the socket: one connection holds the turn, another one waits.
    let first = clients[0]
        .start("tools/call", ask("Wie oft wird ein Gerät geprüft?"))
        .await;
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let mut params = ask("Wie oft wird ein Gerät geprüft?");
    params["_meta"] = json!({"progressToken": "second"});
    let second = clients[1].start("tools/call", params).await;
    let progress = clients[1].next(WAIT).await.unwrap();
    assert_eq!(progress["params"]["progressToken"], "second");
    assert_eq!(progress["params"]["message"], "waiting");
    // The rights while four connections are open.
    assert_rights(&path);
    // The other two connections still answer.
    for client in &mut clients[2..] {
        let result = client.tool("search", json!({"query": "Prüfplan"})).await;
        assert_eq!(result["isError"], false);
    }
    // Shutdown: within 1 s every connection is closed and the requests are dropped.
    // A question cut off this way may still answer with `cancelled` (F-J8) before its
    // connection closes; then the connection ends (end of stream, not a timeout).
    let started = Instant::now();
    token.cancel();
    task.await.unwrap().unwrap();
    for client in &mut clients {
        while let Some(line) = client.read_line(Duration::from_secs(1)).await {
            let message: Value = serde_json::from_slice(&line).unwrap();
            assert!(
                message["id"] == first || message["id"] == second,
                "{message}"
            );
            assert_eq!(
                message["result"]["structuredContent"]["outcome"],
                "cancelled"
            );
        }
    }
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    let took = started.elapsed();
    eprintln!("J21-mac shutdown with four connections: {took:?}");
    assert!(took < Duration::from_secs(1), "closing took {took:?}");
    assert!(
        fs::symlink_metadata(&path).is_err(),
        "the socket file is left"
    );
    // The next question of the app starts at once (no MCP answer holds the turn).
    let asks = kit.answerer.asks().len();
    let mut app = kit
        .kb
        .ask(
            "Wie oft wird ein Gerät geprüft?",
            None,
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let first_event = app.next().await.unwrap().unwrap();
    assert!(
        !matches!(
            first_event,
            kb_core::AnswerEvent::Status {
                phase: AnswerPhase::Waiting,
                ..
            }
        ),
        "the app waited: {first_event:?}"
    );
    let reader = tokio::spawn(async move { while app.next().await.is_some() {} });
    kit.answerer.phase(asks, AnswerPhase::ReadingSources).await;
    gate.open();
    reader.await.unwrap();
}

#[tokio::test]
async fn j21_mac_answering_server_is_a_clear_error() {
    let kit = Options::new().build().await;
    // A second channel at the path of a running one.
    let scratch = Scratch::new("taken");
    let path = scratch.socket();
    let (token, task) = start_channel(&kit.server, &path);
    socket_client(&path).await.close().await;
    let started = Instant::now();
    let error = refused(&kit.server, &path).await;
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse, "{error}");
    assert!(error.to_string().contains("answers"), "{error}");
    // The running channel keeps its socket and still answers.
    let mut client = socket_client(&path).await;
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
    token.cancel();
    task.await.unwrap().unwrap();

    // A foreign test server (standard rights) holds the path.
    let scratch = Scratch::new("foreign");
    let path = scratch.socket();
    fs::DirBuilder::new()
        .mode(0o700)
        .create(path.parent().unwrap())
        .unwrap();
    let foreign = UnixListener::bind(&path).unwrap();
    let error = refused(&kit.server, &path).await;
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse, "{error}");
    // The foreign socket is untouched.
    assert!(fs::symlink_metadata(&path).unwrap().file_type().is_socket());
    drop(foreign);
}

#[tokio::test]
async fn j21_mac_orphaned_socket_file_is_replaced() {
    let kit = Options::new().build().await;
    let scratch = Scratch::new("orphan");
    let path = scratch.socket();
    fs::DirBuilder::new()
        .mode(0o700)
        .create(path.parent().unwrap())
        .unwrap();
    // A server that ended without removing its socket file.
    drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
    assert!(fs::symlink_metadata(&path).unwrap().file_type().is_socket());
    let error = UnixStream::connect(&path).await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::ConnectionRefused);
    let (token, task) = start_channel(&kit.server, &path);
    let mut client = socket_client(&path).await;
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
    assert_rights(&path);
    token.cancel();
    task.await.unwrap().unwrap();
    assert!(fs::symlink_metadata(&path).is_err());

    // Something other than a socket at the path is left alone.
    fs::write(&path, b"keep").unwrap();
    let error = refused(&kit.server, &path).await;
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists, "{error}");
    assert_eq!(fs::read(&path).unwrap(), b"keep");
}

#[tokio::test]
async fn j21_mac_folder_with_other_rights_is_refused() {
    let kit = Options::new().build().await;
    for mode in [0o755, 0o750, 0o701, 0o1700] {
        let scratch = Scratch::new("mode");
        let path = scratch.socket();
        let folder = path.parent().unwrap();
        fs::create_dir(folder).unwrap();
        fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
        let error = refused(&kit.server, &path).await;
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{error}");
        assert!(
            error.to_string().contains(&format!("{mode:04o}")),
            "{error}"
        );
        assert!(error.to_string().contains("0700"), "{error}");
        // The rights are not changed, and no socket was created.
        assert_eq!(owner_and_mode(folder).1, mode);
        assert!(fs::symlink_metadata(&path).is_err());
    }
    // A link to a folder with the right rights is no folder of the channel.
    let scratch = Scratch::new("link");
    let path = scratch.socket();
    let target = scratch.0.join("elsewhere");
    fs::DirBuilder::new().mode(0o700).create(&target).unwrap();
    std::os::unix::fs::symlink(&target, path.parent().unwrap()).unwrap();
    let error = refused(&kit.server, &path).await;
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{error}");
    assert!(fs::read_dir(&target).unwrap().next().is_none());
}

/// A data folder under `base` with which the socket path is exactly `length` bytes long.
fn data_folder_for(base: &Path, length: usize) -> PathBuf {
    let rest = socket_path_in(base).as_os_str().len();
    let fill = length - rest - 1;
    base.join("d".repeat(fill))
}

#[tokio::test]
async fn j21_mac_path_length() {
    let kit = Options::new().build().await;
    let scratch = Scratch::new("len");
    // At the limit the channel opens.
    let fits = socket_path_in(&data_folder_for(&scratch.0, kb_mcp::MAX_SOCKET_PATH_BYTES));
    assert_eq!(fits.as_os_str().len(), kb_mcp::MAX_SOCKET_PATH_BYTES);
    let (token, task) = start_channel(&kit.server, &fits);
    let mut client = socket_client(&fits).await;
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
    token.cancel();
    task.await.unwrap().unwrap();
    // One byte more is a clear error naming the length; nothing is created.
    let data = data_folder_for(&scratch.0, kb_mcp::MAX_SOCKET_PATH_BYTES + 1);
    let long = socket_path_in(&data);
    let length = long.as_os_str().len();
    let error = refused(&kit.server, &long).await;
    eprintln!("J21-mac path of {length} bytes: {error}");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error}");
    assert!(
        error.to_string().contains(&format!("{length} bytes")),
        "{error}"
    );
    assert!(!data.exists());
    #[cfg(target_os = "macos")]
    assert_eq!(kb_mcp::MAX_SOCKET_PATH_BYTES, 103);
}

#[tokio::test]
async fn j21_mac_owner_check() {
    let kit = Options::new().build().await;
    let scratch = Scratch::new("owner");
    let path = scratch.socket();
    let (token, task) = start_channel(&kit.server, &path);
    let own = current_uid().unwrap();
    let client = open_client(&path).await;
    check_peer_owner(&client, own).unwrap();
    for foreign in [0, INVENTED_UID] {
        if foreign == own {
            continue;
        }
        let error = check_peer_owner(&client, foreign).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{error}");
    }
    drop(client);
    token.cancel();
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn j21_mac_current_uid_needs_a_runtime() {
    let error = std::thread::spawn(current_uid).join().unwrap().unwrap_err();
    assert!(error.to_string().contains("runtime"), "{error}");
}

#[tokio::test]
async fn j21_mac_socket_path_of_the_user() {
    let path = kb_mcp::socket_path().unwrap();
    let home = std::env::home_dir().unwrap();
    #[cfg(target_os = "macos")]
    assert_eq!(
        path,
        home.join("Library/Application Support/dev.kerker.ragoxide/mcp/mcp.sock")
    );
    assert!(path.starts_with(&home) || std::env::var_os("XDG_DATA_HOME").is_some());
    assert!(path.ends_with("dev.kerker.ragoxide/mcp/mcp.sock"));
    // The identifier is the one of the app (its data folder).
    let config: Value = serde_json::from_str(
        &fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/tauri.conf.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(config["identifier"], kb_mcp::APP_IDENTIFIER);
    let options = BridgeOptions::for_current_user().unwrap();
    assert_eq!(options.socket_path, path);
    assert_eq!(options.expected_uid, current_uid().unwrap());
}

/// A foreign test server on a socket with standard rights: it records every line it
/// gets and answers each with `answer`; on the first connection it drops the connection
/// after `drop_after` lines.
struct TestServer {
    received: Arc<Mutex<Vec<Vec<u8>>>>,
    sent: Arc<Mutex<Vec<Vec<u8>>>>,
    bytes: Arc<AtomicUsize>,
    connections: Arc<AtomicUsize>,
    task: JoinHandle<()>,
}

type AnswerFn = Arc<dyn Fn(&[u8]) -> Option<Vec<u8>> + Send + Sync>;

impl TestServer {
    fn start(path: &Path, answer: AnswerFn, drop_after: Option<usize>) -> Self {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let listener = UnixListener::bind(path).unwrap();
        let received = Arc::new(Mutex::new(Vec::new()));
        let sent = Arc::new(Mutex::new(Vec::new()));
        let bytes = Arc::new(AtomicUsize::new(0));
        let connections = Arc::new(AtomicUsize::new(0));
        let (r, s, b, c) = (
            Arc::clone(&received),
            Arc::clone(&sent),
            Arc::clone(&bytes),
            Arc::clone(&connections),
        );
        let task = tokio::spawn(async move {
            let mut running = Vec::new();
            while let Ok((stream, _)) = listener.accept().await {
                let number = c.fetch_add(1, Ordering::SeqCst);
                let limit = if number == 0 { drop_after } else { None };
                let (r, s, b, answer) = (
                    Arc::clone(&r),
                    Arc::clone(&s),
                    Arc::clone(&b),
                    Arc::clone(&answer),
                );
                running.push(tokio::spawn(async move {
                    let (read, mut write) = stream.into_split();
                    let mut reader = BufReader::with_capacity(1 << 20, read);
                    let mut count = 0;
                    loop {
                        let mut line = Vec::new();
                        match reader.read_until(b'\n', &mut line).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => b.fetch_add(n, Ordering::SeqCst),
                        };
                        if line.last() == Some(&b'\n') {
                            line.pop();
                        }
                        lock(&r).push(line.clone());
                        count += 1;
                        if let Some(limit) = limit {
                            // Takes `limit` lines without answering, then ends.
                            if count == limit {
                                break;
                            }
                            continue;
                        }
                        if let Some(reply) = answer(&line) {
                            lock(&s).push(reply.clone());
                            let mut out = reply;
                            out.push(b'\n');
                            if write.write_all(&out).await.is_err() {
                                break;
                            }
                        }
                    }
                }));
            }
            for task in running {
                task.abort();
            }
        });
        Self {
            received,
            sent,
            bytes,
            connections,
            task,
        }
    }

    fn received(&self) -> Vec<Vec<u8>> {
        lock(&self.received).clone()
    }

    fn sent(&self) -> Vec<Vec<u8>> {
        lock(&self.sent).clone()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The id of a request line, as raw JSON text.
fn raw_id(line: &[u8]) -> Option<String> {
    let message: Value = serde_json::from_slice(line).ok()?;
    message.get("method")?;
    Some(message.get("id")?.to_string())
}

/// Answers every request with a result written in an unusual form (spaces, order,
/// escapes), echoing its size.
fn echo() -> AnswerFn {
    Arc::new(|line: &[u8]| {
        let id = raw_id(line)?;
        let message: Value = serde_json::from_slice(line).ok()?;
        let payload = message["params"]["arguments"]["query"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        Some(
            format!(
                "{{ \"result\" : {{\"len\": {} , \"echo\":{}, \"note\":\"\\u00fc\" }}, \"id\":{id},\"jsonrpc\" :\"2.0\"}}",
                line.len(),
                Value::String(payload),
            )
            .into_bytes(),
        )
    })
}

#[tokio::test]
async fn j21_mac_bridge_refuses_a_server_of_another_user() {
    let own = current_uid().unwrap();
    for foreign in [0, INVENTED_UID] {
        if foreign == own {
            continue;
        }
        let scratch = Scratch::new("foreign");
        let path = scratch.socket();
        let server = TestServer::start(&path, echo(), None);
        let (mut client, task) = start_bridge(&path, foreign);
        client.initialize().await;
        let result = client.tool("search", json!({"query": "Prüfplan"})).await;
        assert_eq!(error_kind(&result), "unavailable");
        assert_eq!(text(&result), format!("unavailable: {UNAVAILABLE_MESSAGE}"));
        let answer = client.request("resources/list", json!({})).await;
        assert_eq!(answer["error"]["data"]["kind"], "unavailable");
        client.close().await;
        task.await.unwrap().unwrap();
        // The bridge connected (at the start and on each request) and sent not one byte.
        assert!(server.connections.load(Ordering::SeqCst) >= 1);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(server.bytes.load(Ordering::SeqCst), 0, "uid {foreign}");
        assert!(server.received().is_empty());
    }
}

#[tokio::test]
async fn j22_bridge_passes_lines_byte_for_byte_over_the_socket() {
    let scratch = Scratch::new("bytes");
    let path = scratch.socket();
    let server = TestServer::start(
        &path,
        Arc::new(|line: &[u8]| {
            let message: Value = serde_json::from_slice(line).ok()?;
            if message["method"] == "initialize" {
                let id = message["id"].to_string();
                return Some(
                    format!(
                        r#"{{"jsonrpc":"2.0","id":{id},"result":{{"protocolVersion":"2025-11-25","capabilities":{{}},"serverInfo":{{"name":"test","version":"1"}}}}}}"#
                    )
                    .into_bytes(),
                );
            }
            echo()(line)
        }),
        None,
    );
    let (mut client, task) = start_bridge(&path, current_uid().unwrap());
    client.keep_raw();
    let answer = client.initialize().await;
    assert_eq!(answer["result"]["serverInfo"]["name"], "test");
    let mut sent = Vec::new();
    for i in 1..=1000 {
        let padding = if i % 100 == 0 {
            "Prüfung ".repeat(2_000_000 / 9)
        } else {
            String::new()
        };
        let line = format!(
            "{{\"jsonrpc\": \"2.0\" , \"id\":{i},\"method\":\"tools/call\",\"params\":{{\"name\":\"search\",\"arguments\":{{\"query\":\"Gerät 🦀 Prüfplan {i} \\u00e4 {padding}\"}}}}}}"
        );
        client.send_raw(line.as_bytes()).await;
        sent.push(line.into_bytes());
        let reply = client.read_line(WAIT).await.expect("an answer");
        let expected = server.sent().last().cloned().unwrap();
        assert_eq!(reply[..reply.len() - 1], expected[..], "answer {i}");
    }
    let largest = sent.iter().map(Vec::len).max().unwrap();
    eprintln!("J22 socket: 1000 lines byte for byte, largest {largest} bytes");
    assert!(largest >= 2_000_000);
    let received = server.received();
    // The server got the client's `initialize`, `initialized` and the 1000 lines.
    assert_eq!(received.len(), 1002);
    assert_eq!(received[2..], sent[..]);
    client.close().await;
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn j22_replay_of_the_handshake_over_the_socket() {
    let scratch = Scratch::new("replay");
    let path = scratch.socket();
    // No channel yet: the bridge answers the handshake itself.
    let (mut client, task) = start_bridge(&path, current_uid().unwrap());
    client.keep_raw();
    let answer = client.initialize().await;
    assert_eq!(answer["result"]["serverInfo"]["name"], kb_mcp::SERVER_NAME);
    let tools = client.request("tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"], json!(kb_mcp::tools()));
    // Now the channel exists; the next call connects and replays the handshake.
    let server = TestServer::start(
        &path,
        Arc::new(|line: &[u8]| {
            let message: Value = serde_json::from_slice(line).ok()?;
            let id = message.get("id")?.to_string();
            message.get("method")?;
            let result = if message["method"] == "initialize" {
                r#"{"protocolVersion":"2025-11-25","capabilities":{},"serverInfo":{"name":"app","version":"1"}}"#.to_owned()
            } else {
                r#"{"content":[{"type":"text","text":"from the app"}],"isError":false}"#.to_owned()
            };
            Some(format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#).into_bytes())
        }),
        None,
    );
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":"call-1","method":"tools/call","params":{}}}"#,
        ask("Wie oft?")
    );
    client.send_raw(call.as_bytes()).await;
    let reply = client.next(WAIT).await.unwrap();
    assert_eq!(reply["id"], "call-1");
    assert_eq!(reply["result"]["content"][0]["text"], "from the app");
    // The client sees nothing of the replay.
    assert!(client.next(Duration::from_millis(300)).await.is_none());
    for line in &client.raw {
        assert!(!String::from_utf8_lossy(line).contains("ragoxide-mcp-replay"));
    }
    let received = server.received();
    assert_eq!(received.len(), 3, "{received:?}");
    let replay: Value = serde_json::from_slice(&received[0]).unwrap();
    assert_eq!(replay["method"], "initialize");
    assert_eq!(replay["id"], "ragoxide-mcp-replay-1");
    assert_eq!(replay["params"]["protocolVersion"], "2025-11-25");
    assert_eq!(
        received[1],
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
            .to_string()
            .into_bytes()
    );
    assert_eq!(received[2], call.into_bytes());
    client.close().await;
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn j22_no_replay_in_the_stateless_version_over_the_socket() {
    let scratch = Scratch::new("modern");
    let path = scratch.socket();
    let (mut client, task) = start_bridge(&path, current_uid().unwrap());
    let meta = json!({"io.modelcontextprotocol/protocolVersion": kb_mcp::MODERN_VERSION});
    let discover = client
        .request("server/discover", json!({"_meta": meta}))
        .await;
    assert!(discover.get("result").is_some(), "{discover}");
    let server = TestServer::start(&path, echo(), None);
    let id = client
        .start(
            "tools/call",
            json!({"name": "search", "arguments": {"query": "x"}, "_meta": meta}),
        )
        .await;
    let reply = client.wait(&id).await;
    assert!(reply["result"]["echo"].is_string(), "{reply}");
    let received = server.received();
    assert_eq!(received.len(), 1, "no initialize was replayed");
    client.close().await;
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn j23_without_the_app_and_reconnect_over_the_socket() {
    let kit = Options::new().build().await;
    let scratch = Scratch::new("absent");
    let path = scratch.socket();
    let (mut reference, _reference_task) = connect(&kit.server);
    let (mut client, task) = start_bridge(&path, current_uid().unwrap());
    // Both versions of the handshake, answered like the server of the app.
    let init = json!({
        "protocolVersion": "2025-11-25",
        "capabilities": {},
        "clientInfo": {"name": "test", "version": "1"}
    });
    let own = client.request("initialize", init.clone()).await;
    let app = reference.request("initialize", init).await;
    assert_eq!(own["result"], app["result"]);
    let meta = json!({"io.modelcontextprotocol/protocolVersion": kb_mcp::MODERN_VERSION});
    let own = client
        .request("server/discover", json!({"_meta": meta}))
        .await;
    let app = reference
        .request("server/discover", json!({"_meta": meta}))
        .await;
    assert_eq!(own["result"], app["result"]);
    for method in ["tools/list", "resources/templates/list"] {
        let own = client.request(method, json!({})).await;
        let app = reference.request(method, json!({})).await;
        assert_eq!(own["result"], app["result"], "{method}");
    }
    // Everything that needs the app is unavailable, in both versions.
    for params in [
        json!({"name": "search", "arguments": {"query": "Prüfplan"}}),
        json!({"name": "list_documents", "arguments": {}}),
        json!({"name": "search", "arguments": {"query": "Prüfplan"}, "_meta": meta}),
    ] {
        let answer = client.request("tools/call", params).await;
        let result = tool_result(answer);
        assert_eq!(error_kind(&result), "unavailable");
        assert_eq!(text(&result), format!("unavailable: {UNAVAILABLE_MESSAGE}"));
    }
    for (method, params) in [
        ("resources/list", json!({})),
        (
            "resources/read",
            json!({"uri": "ragoxide://document/doc-notizen"}),
        ),
        ("resources/list", json!({"_meta": meta})),
    ] {
        let answer = client.request(method, params).await;
        assert_eq!(answer["error"]["code"], -32000, "{answer}");
        assert_eq!(answer["error"]["data"]["kind"], "unavailable");
        assert_eq!(answer["error"]["message"], UNAVAILABLE_MESSAGE);
    }
    // The app opens its channel: the same call is answered without a restart.
    let (token, channel) = start_channel(&kit.server, &path);
    let started = Instant::now();
    let result = loop {
        let result = client.tool("search", json!({"query": "Prüfplan"})).await;
        if result["isError"] == false || started.elapsed() > WAIT {
            break result;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    assert_eq!(result["isError"], false, "{result}");
    assert!(
        !result["structuredContent"]["hits"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let answer = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-notizen"}),
        )
        .await;
    assert!(answer.get("result").is_some(), "{answer}");
    client.close().await;
    task.await.unwrap().unwrap();
    token.cancel();
    channel.await.unwrap().unwrap();
}

#[tokio::test]
async fn j23_channel_lost_with_open_requests_over_the_socket() {
    let scratch = Scratch::new("lost");
    let path = scratch.socket();
    // The first connection takes two requests and ends without answering.
    let server = TestServer::start(&path, echo(), Some(2));
    let (mut client, task) = start_bridge(&path, current_uid().unwrap());
    let call = client
        .start(
            "tools/call",
            json!({"name": "search", "arguments": {"query": "a"}}),
        )
        .await;
    let read = client
        .start(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-notizen"}),
        )
        .await;
    let mut answers = Vec::new();
    while let Some(message) = client.next(Duration::from_millis(500)).await {
        answers.push(message);
    }
    assert_eq!(answers.len(), 2, "{answers:?}");
    let of = |id: &Value| answers.iter().find(|a| a["id"] == *id).unwrap().clone();
    let result = tool_result(of(&call));
    assert_eq!(error_kind(&result), "unavailable");
    let error = of(&read);
    assert_eq!(error["error"]["code"], -32000);
    assert_eq!(error["error"]["data"]["kind"], "unavailable");
    // The next request connects again and is answered by the server.
    let again = client
        .request(
            "tools/call",
            json!({"name": "search", "arguments": {"query": "b"}}),
        )
        .await;
    assert_eq!(again["result"]["echo"], "b", "{again}");
    assert_eq!(server.connections.load(Ordering::SeqCst), 2);
    client.close().await;
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn j22_end_of_stdin_ends_the_connection_to_the_app_over_the_socket() {
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let scratch = Scratch::new("stdin");
    let path = scratch.socket();
    let (token, channel) = start_channel(&kit.server, &path);
    open_client(&path).await;
    let (mut client, task) = start_bridge(&path, current_uid().unwrap());
    client.initialize().await;
    client.start("tools/call", ask("Wie oft?")).await;
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let started = Instant::now();
    client.close().await;
    task.await.unwrap().unwrap();
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    let took = started.elapsed();
    eprintln!("J22 socket: end of stdin to dropped answer stream: {took:?}");
    assert!(took < Duration::from_secs(1), "took {took:?}");
    gate.open();
    token.cancel();
    channel.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn j41_no_leaks_over_the_socket() {
    let kit = Options::new().build().await;
    let scratch = Scratch::new("leaks");
    let path = scratch.socket();
    let (token, channel) = start_channel(&kit.server, &path);
    // The channel itself is up before the counts are taken.
    let mut probe = socket_client(&path).await;
    probe.request("tools/list", json!({})).await;
    probe.close().await;
    drop(probe);
    tokio::time::sleep(Duration::from_millis(50)).await;
    let metrics = tokio::runtime::Handle::current().metrics();
    let tasks_before = metrics.num_alive_tasks();
    let answerer_count = Arc::strong_count(&kit.answerer);
    let store_count = Arc::strong_count(&kit.store);
    let started = Instant::now();
    for i in 0..50 {
        let mut client = socket_client(&path).await;
        let result = client.tool("ask", json!({"question": "Wie oft?"})).await;
        assert_eq!(result["isError"], false, "connection {i}");
        let answer = client
            .request(
                "resources/read",
                json!({"uri": "ragoxide://document/doc-notizen"}),
            )
            .await;
        assert!(answer.get("result").is_some());
        drop(client);
    }
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    wait_for(|| (metrics.num_alive_tasks() == tasks_before).then_some(())).await;
    wait_for(|| (Arc::strong_count(&kit.answerer) == answerer_count).then_some(())).await;
    // The last connection future may still hold its clone of the knowledge base for a
    // moment (seen once in the CI for the pipe, 6 instead of 5).
    wait_for(|| (Arc::strong_count(&kit.store) == store_count).then_some(())).await;
    eprintln!(
        "J41 socket: 50 connections with ask and resources/read in {:?}",
        started.elapsed()
    );
    // The channel still takes connections.
    let mut client = socket_client(&path).await;
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
    client.close().await;
    token.cancel();
    channel.await.unwrap().unwrap();
}
