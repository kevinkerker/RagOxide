//! The channel of the app and the flow of the program `ragoxide-mcp` in this process
//! (J21, J22, J23, J41 over the pipe; F-J1, F-J15, F-J17).
//!
//! Every test opens pipes with a name of its own; the pipes vanish with their handles,
//! also after a panic. The rights are read by a PowerShell child process through .NET;
//! the tests themselves call no Windows API.
#![cfg(windows)]

mod common;

use std::collections::BTreeSet;
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use futures::StreamExt;
use kb_core::mock::{Gate, GatedGenerator, MockGenerator};
use kb_core::{AnswerLevel, AnswerPhase, CancellationToken, Generator};
use kb_mcp::pipe_security::{SYSTEM_SID, check_server_owner, current_user_sid};
use kb_mcp::{BridgeOptions, McpServer, UNAVAILABLE_MESSAGE, run_bridge};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, ServerOptions};
use tokio::task::JoinHandle;

/// A user SID that belongs to nobody on this machine.
const INVENTED_SID: &str = "S-1-5-21-1111111111-2222222222-3333333333-4242";

/// Windows error when all instances of a pipe are busy.
const ERROR_PIPE_BUSY: i32 = 231;

/// A pipe name used by no other test and no other run.
fn unique_pipe(tag: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!(
        r"\\.\pipe\ragoxide-mcp-test-{tag}-{}-{}-{nanos}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    )
}

/// Opens a client end of `name`, waiting while the pipe does not exist yet or all its
/// instances are busy.
async fn open_client(name: &str) -> NamedPipeClient {
    let started = Instant::now();
    loop {
        match ClientOptions::new().open(name) {
            Ok(client) => return client,
            Err(error)
                if (error.raw_os_error() == Some(ERROR_PIPE_BUSY)
                    || error.kind() == io::ErrorKind::NotFound)
                    && started.elapsed() < WAIT =>
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            Err(error) => panic!("cannot open the pipe: {error}"),
        }
    }
}

/// A raw client over the pipe `name`.
async fn pipe_client(name: &str) -> Client {
    let (read, write) = tokio::io::split(open_client(name).await);
    Client::new(read, write)
}

/// Starts the channel of `server` under `name`; it serves until the token fires.
fn start_channel(
    server: &McpServer,
    name: &str,
) -> (CancellationToken, JoinHandle<io::Result<()>>) {
    let token = CancellationToken::new();
    let server = server.clone();
    let name = name.to_owned();
    let shutdown = token.clone();
    let task = tokio::spawn(async move { server.serve_pipe_named(&name, shutdown).await });
    (token, task)
}

/// Runs the flow of the program against the pipe `name` with the expected owner
/// `owner`; the test talks to it over an in-memory connection.
fn start_bridge(name: &str, owner: &str) -> (Client, JoinHandle<io::Result<()>>) {
    let options = BridgeOptions {
        pipe_name: name.to_owned(),
        expected_owner: owner.to_owned(),
    };
    let (client_end, bridge_end) = tokio::io::duplex(1 << 22);
    let task = tokio::spawn(async move {
        let (read, write) = tokio::io::split(bridge_end);
        run_bridge(read, write, &options).await
    });
    let (read, write) = tokio::io::split(client_end);
    (Client::new(read, write), task)
}

/// The DACL of a pipe with the SIDs themselves, not SDDL aliases such as `LA`.
struct Dacl {
    /// The SDDL form, only for messages.
    sddl: String,
    protected: bool,
    /// Type, inherited flag and SID of each entry, in order.
    entries: Vec<(String, bool, String)>,
}

/// The DACL of the pipe `name`, read over .NET in a PowerShell child process
/// (`Get-Acl` of Windows PowerShell 5.1 does not find pipes). The child connects as a
/// client, which the channel serves like any other connection. The entries are read
/// from the binary form, so every SID comes as `S-1-…` and never as an SDDL alias
/// (`LA` for the built-in administrator, `LG`, `BA` and others).
async fn dacl(name: &str) -> Dacl {
    let short = name.strip_prefix(r"\\.\pipe\").expect("full pipe name");
    let script = format!(
        "Add-Type -AssemblyName System.Core; \
         $c = New-Object System.IO.Pipes.NamedPipeClientStream('.', '{short}', \
         [System.IO.Pipes.PipeDirection]::InOut); $c.Connect(5000); \
         $d = [System.Security.AccessControl.RawSecurityDescriptor]::new(\
         $c.GetAccessControl().GetSecurityDescriptorBinaryForm(), 0); $c.Dispose(); \
         'sddl ' + $d.GetSddlForm('Access'); \
         'protected ' + $d.ControlFlags.HasFlag(\
         [System.Security.AccessControl.ControlFlags]::DiscretionaryAclProtected); \
         foreach ($a in $d.DiscretionaryAcl) {{ \
         'ace ' + $a.AceType + ' ' + $a.IsInherited + ' ' + $a.SecurityIdentifier.Value }}"
    );
    let output = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .kill_on_drop(true)
        .output()
        .await
        .expect("PowerShell runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "reading the rights failed: {}\n{stdout}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut dacl = Dacl {
        sddl: String::new(),
        protected: false,
        entries: Vec::new(),
    };
    for line in stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        match key {
            "sddl" => dacl.sddl = rest.to_owned(),
            "protected" => dacl.protected = rest == "True",
            "ace" => {
                let fields: Vec<&str> = rest.split(' ').collect();
                assert_eq!(fields.len(), 3, "entry {line:?} in {stdout}");
                dacl.entries.push((
                    fields[0].to_owned(),
                    fields[1] == "True",
                    fields[2].to_owned(),
                ));
            }
            _ => panic!("unexpected line {line:?} in {stdout}"),
        }
    }
    dacl
}

/// Checks `dacl`: protected, no inherited entries, exactly one allowing entry for the
/// user and one for System, nothing else (F-J17, task 1).
fn assert_rights(dacl: &Dacl, user: &str) {
    let sddl = &dacl.sddl;
    assert!(dacl.protected, "the DACL is not protected: {sddl}");
    assert_eq!(dacl.entries.len(), 2, "exactly two entries: {sddl}");
    for (kind, inherited, sid) in &dacl.entries {
        assert_eq!(kind, "AccessAllowed", "only allowing entries: {sddl}");
        assert!(!inherited, "inherited entry: {sddl}");
        assert!(sid.starts_with("S-1-"), "SID {sid:?}: {sddl}");
    }
    let sids: BTreeSet<String> = dacl.entries.iter().map(|(_, _, sid)| sid.clone()).collect();
    let expected: BTreeSet<String> = [user.to_owned(), SYSTEM_SID.to_owned()].into();
    assert_eq!(sids, expected, "{sddl}");
    for foreign in ["S-1-5-32-544", "S-1-1-0", "S-1-5-7", "S-1-5-2", "S-1-5-11"] {
        assert!(!sids.contains(foreign), "entry for {foreign}: {sddl}");
    }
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
async fn j21_rights_of_the_pipe() {
    let kit = Options::new().build().await;
    let name = unique_pipe("rights");
    let (token, task) = start_channel(&kit.server, &name);
    // The channel answers before its rights are read.
    let mut client = pipe_client(&name).await;
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
    let user = current_user_sid().unwrap();
    let rights = dacl(&name).await;
    eprintln!("J21 rights: {} {:?}", rights.sddl, rights.entries);
    assert_rights(&rights, &user);
    token.cancel();
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn j21_four_connections_share_the_queue_and_close_on_shutdown() {
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let name = unique_pipe("four");
    let (token, task) = start_channel(&kit.server, &name);
    let mut clients = Vec::new();
    for _ in 0..4 {
        clients.push(pipe_client(&name).await);
    }
    // All four are served at the same time.
    let mut ids = Vec::new();
    for client in &mut clients {
        ids.push(client.start("tools/list", json!({})).await);
    }
    for (client, id) in clients.iter_mut().zip(&ids) {
        assert!(client.wait(id).await.get("result").is_some());
    }
    // J19 (c) over the pipe: one connection holds the turn, another one waits.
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
    // The rights while four instances are connected.
    let rights = dacl(&name).await;
    assert_rights(&rights, &current_user_sid().unwrap());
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
    eprintln!("J21 shutdown with four connections: {took:?}");
    assert!(took < Duration::from_secs(1), "closing took {took:?}");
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
async fn j21_existing_pipe_is_a_clear_error() {
    let kit = Options::new().build().await;
    let name = unique_pipe("taken");
    // A foreign test server holds the name (with standard rights).
    let foreign = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&name)
        .unwrap();
    let started = Instant::now();
    let error = kit
        .server
        .serve_pipe_named(&name, CancellationToken::new())
        .await
        .unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse, "{error}");
    assert!(error.to_string().contains("exists already"), "{error}");
    drop(foreign);
}

#[tokio::test]
async fn j21_owner_check() {
    let kit = Options::new().build().await;
    let name = unique_pipe("owner");
    let (token, task) = start_channel(&kit.server, &name);
    let user = current_user_sid().unwrap();
    assert!(user.starts_with("S-1-"), "{user}");
    let client = open_client(&name).await;
    check_server_owner(&client, &user).unwrap();
    for foreign in [SYSTEM_SID, INVENTED_SID] {
        let error = check_server_owner(&client, foreign).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{error}");
    }
    drop(client);
    token.cancel();
    task.await.unwrap().unwrap();
}

/// A foreign test server on a pipe with standard rights: it records every line it gets
/// and answers each with `answer`; on the first connection it drops the connection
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
    fn start(name: &str, answer: AnswerFn, drop_after: Option<usize>) -> Self {
        let mut listening = ServerOptions::new()
            .first_pipe_instance(true)
            .create(name)
            .unwrap();
        let name = name.to_owned();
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
            loop {
                if listening.connect().await.is_err() {
                    break;
                }
                let next = ServerOptions::new().create(&name).unwrap();
                let pipe = std::mem::replace(&mut listening, next);
                let number = c.fetch_add(1, Ordering::SeqCst);
                let limit = if number == 0 { drop_after } else { None };
                let (r, s, b, answer) = (
                    Arc::clone(&r),
                    Arc::clone(&s),
                    Arc::clone(&b),
                    Arc::clone(&answer),
                );
                running.push(tokio::spawn(async move {
                    let (read, mut write) = tokio::io::split(pipe);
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
async fn j21_bridge_refuses_a_server_of_another_user() {
    let name = unique_pipe("foreign");
    let server = TestServer::start(&name, echo(), None);
    let (mut client, task) = start_bridge(&name, SYSTEM_SID);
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
    assert_eq!(server.bytes.load(Ordering::SeqCst), 0);
    assert!(server.received().is_empty());
}

#[tokio::test]
async fn j22_bridge_passes_lines_byte_for_byte() {
    let name = unique_pipe("bytes");
    let server = TestServer::start(
        &name,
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
    let (mut client, task) = start_bridge(&name, &current_user_sid().unwrap());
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
    eprintln!("J22: 1000 lines byte for byte, largest {largest} bytes");
    assert!(largest >= 2_000_000);
    let received = server.received();
    // The server got the client's `initialize`, `initialized` and the 1000 lines.
    assert_eq!(received.len(), 1002);
    assert_eq!(received[2..], sent[..]);
    client.close().await;
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn j22_replay_of_the_handshake() {
    let name = unique_pipe("replay");
    // No channel yet: the bridge answers the handshake itself.
    let (mut client, task) = start_bridge(&name, &current_user_sid().unwrap());
    client.keep_raw();
    let answer = client.initialize().await;
    assert_eq!(answer["result"]["serverInfo"]["name"], kb_mcp::SERVER_NAME);
    let tools = client.request("tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"], json!(kb_mcp::tools()));
    // Now the channel exists; the next call connects and replays the handshake.
    let server = TestServer::start(
        &name,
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
async fn j22_no_replay_in_the_stateless_version() {
    let name = unique_pipe("modern");
    let (mut client, task) = start_bridge(&name, &current_user_sid().unwrap());
    let meta = json!({"io.modelcontextprotocol/protocolVersion": kb_mcp::MODERN_VERSION});
    let discover = client
        .request("server/discover", json!({"_meta": meta}))
        .await;
    assert!(discover.get("result").is_some(), "{discover}");
    let server = TestServer::start(&name, echo(), None);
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
async fn j23_without_the_app_and_reconnect() {
    let kit = Options::new().build().await;
    let name = unique_pipe("absent");
    let (mut reference, _reference_task) = connect(&kit.server);
    let (mut client, task) = start_bridge(&name, &current_user_sid().unwrap());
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
    let (token, channel) = start_channel(&kit.server, &name);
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
async fn j23_channel_lost_with_open_requests() {
    let name = unique_pipe("lost");
    // The first connection takes two requests and ends without answering.
    let server = TestServer::start(&name, echo(), Some(2));
    let (mut client, task) = start_bridge(&name, &current_user_sid().unwrap());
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
async fn j22_end_of_stdin_ends_the_connection_to_the_app() {
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let name = unique_pipe("stdin");
    let (token, channel) = start_channel(&kit.server, &name);
    let (mut client, task) = start_bridge(&name, &current_user_sid().unwrap());
    client.initialize().await;
    client.start("tools/call", ask("Wie oft?")).await;
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let started = Instant::now();
    client.close().await;
    task.await.unwrap().unwrap();
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    let took = started.elapsed();
    eprintln!("J22: end of stdin to dropped answer stream: {took:?}");
    assert!(took < Duration::from_secs(1), "took {took:?}");
    gate.open();
    token.cancel();
    channel.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn j41_no_leaks_over_the_pipe() {
    let kit = Options::new().build().await;
    let name = unique_pipe("leaks");
    let (token, channel) = start_channel(&kit.server, &name);
    // The channel itself is up before the counts are taken.
    let mut probe = pipe_client(&name).await;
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
        let mut client = pipe_client(&name).await;
        let result = client.tool("ask", json!({"question": "Wie oft?"})).await;
        assert_eq!(result["isError"], false, "connection {i}");
        let answer = client
            .request(
                "resources/read",
                json!({"uri": "ragoxide://document/doc-notizen"}),
            )
            .await;
        assert!(answer.get("result").is_some());
        // A pipe has no half close: the client closes by dropping its end.
        drop(client);
    }
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    wait_for(|| (metrics.num_alive_tasks() == tasks_before).then_some(())).await;
    wait_for(|| (Arc::strong_count(&kit.answerer) == answerer_count).then_some(())).await;
    // The last connection future may still hold its clone of the knowledge base for a
    // moment (seen in the CI, 6 instead of 5), like over the socket.
    wait_for(|| (Arc::strong_count(&kit.store) == store_count).then_some(())).await;
    eprintln!(
        "J41 pipe: 50 connections with ask and resources/read in {:?}",
        started.elapsed()
    );
    eprintln!(
        "J41 pipe: tasks {tasks_before} -> {}, answerer {answerer_count} -> {}, store {store_count} -> {}",
        metrics.num_alive_tasks(),
        Arc::strong_count(&kit.answerer),
        Arc::strong_count(&kit.store)
    );
    // The channel still takes connections.
    let mut client = pipe_client(&name).await;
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

#[tokio::test]
async fn j21_pipe_name_of_the_user() {
    let name = kb_mcp::pipe_name_for("Testnutzer");
    let hex = name.strip_prefix(r"\\.\pipe\ragoxide-mcp-").unwrap();
    assert_eq!(hex.len(), 16);
    assert!(
        hex.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    assert_ne!(name, kb_mcp::pipe_name_for("testnutzer2"));
    let user = std::env::var("USERNAME").unwrap_or_default();
    assert_eq!(kb_mcp::pipe_name(), kb_mcp::pipe_name_for(&user));
}
