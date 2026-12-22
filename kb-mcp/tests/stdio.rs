//! The example server and the program `ragoxide-mcp` as child processes (J22, J25, J31
//! stderr, J32, J33 over stdio and over the program, J34, J36, J37, J40 memory).
//!
//! These tests check behaviour with limits of 1 to 5 s; time measurements of "at once"
//! run in memory (F-J13). Every child is killed when its handle drops, also after a
//! panic, and every test ends its children itself.

mod common;

use std::path::{Path, PathBuf};
use std::process::Stdio;
#[cfg(any(windows, unix))]
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
#[cfg(any(windows, unix))]
use kb_core::mock::MockGenerator;
use kb_mcp::LOG_VARIABLE;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::task::JoinHandle;

/// Test-only variables of the example (README).
const DELAY: &str = "RAGOXIDE_MCP_EXAMPLE_DELAY_MS";
const PANIC: &str = "RAGOXIDE_MCP_EXAMPLE_PANIC";

/// A text in questions, queries and addresses that must never reach stderr (J31).
const SECRET: &str = "Geheimwort4711Zq";

/// The built example `mock_server` (`cargo test` builds the examples of the package).
fn example() -> PathBuf {
    let exe = std::env::current_exe().expect("path of the test");
    let path = exe
        .parent()
        .and_then(Path::parent)
        .expect("target directory")
        .join("examples")
        .join(format!("mock_server{}", std::env::consts::EXE_SUFFIX));
    assert!(
        path.exists(),
        "the example is missing; `cargo test -p kb-mcp` builds it"
    );
    path
}

/// The built program `ragoxide-mcp`.
fn program() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_ragoxide-mcp"))
}

/// A child process with a raw client on its stdio.
struct Child {
    process: tokio::process::Child,
    client: Client,
    stderr: JoinHandle<Vec<u8>>,
}

/// Starts `path` with only the given test variables set.
fn spawn(path: &Path, vars: &[(&str, &str)]) -> Child {
    spawn_command(tokio::process::Command::new(path), vars)
}

/// Starts `command` with only the given test variables set.
fn spawn_command(mut command: tokio::process::Command, vars: &[(&str, &str)]) -> Child {
    command
        .env_remove(LOG_VARIABLE)
        .env_remove(DELAY)
        .env_remove(PANIC)
        .envs(vars.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut process = command.spawn().expect("the child starts");
    let stdin = process.stdin.take().unwrap();
    let stdout = process.stdout.take().unwrap();
    let mut stderr = process.stderr.take().unwrap();
    let stderr = tokio::spawn(async move {
        let mut buffer = Vec::new();
        let _ = stderr.read_to_end(&mut buffer).await;
        buffer
    });
    let mut client = Client::new(stdout, stdin);
    client.keep_raw();
    Child {
        process,
        client,
        stderr,
    }
}

/// Exit of a child after the end of its stdin.
struct Exit {
    code: Option<i32>,
    took: Duration,
    stderr: String,
}

impl Child {
    /// Closes stdin and waits for the process (at most 5 s).
    async fn end(mut self) -> Exit {
        let started = Instant::now();
        self.client.close().await;
        let status = tokio::time::timeout(Duration::from_secs(5), self.process.wait())
            .await
            .expect("the child ends after its stdin")
            .unwrap();
        let took = started.elapsed();
        let stderr = String::from_utf8_lossy(&self.stderr.await.unwrap()).into_owned();
        Exit {
            code: status.code(),
            took,
            stderr,
        }
    }

    /// Closes stdin and stdout of the child at the same moment, without reading what is
    /// still due, and waits for the process (at most 5 s).
    async fn close_both(self) -> Exit {
        let Child {
            mut process,
            client,
            stderr,
        } = self;
        let started = Instant::now();
        drop(client);
        let status = tokio::time::timeout(Duration::from_secs(5), process.wait())
            .await
            .expect("the child ends after its client closed")
            .unwrap();
        let took = started.elapsed();
        let stderr = String::from_utf8_lossy(&stderr.await.unwrap()).into_owned();
        Exit {
            code: status.code(),
            took,
            stderr,
        }
    }
}

/// The line on stderr when the client closed while answers were due (ADR 0292).
const CLIENT_GONE_LINE: &str =
    "ragoxide-mcp: the client closed the connection before all answers were written";

/// J25, F-J8 (ADR 0292): the client sends `lines` and closes stdin and stdout at once,
/// in ten rounds; every round ends with code 0 within 1 s and exactly the one line on
/// stderr.
async fn closes_both_ten_times(path: &Path, vars: &[(&str, &str)], lines: &[Value]) {
    for round in 0..10 {
        let mut child = spawn(path, vars);
        for line in lines {
            child.client.send(line).await;
        }
        let exit = child.close_both().await;
        eprintln!(
            "J25: round {round}: code {:?} after {:?}, stderr {:?}",
            exit.code, exit.took, exit.stderr
        );
        assert_eq!(exit.code, Some(0), "round {round}: {}", exit.stderr);
        assert!(exit.took < Duration::from_secs(1), "round {round}");
        let stderr: Vec<&str> = exit.stderr.lines().collect();
        assert_eq!(stderr, [CLIENT_GONE_LINE], "round {round}");
    }
}

fn initialize_lines() -> Vec<Value> {
    vec![
        json!({"jsonrpc": "2.0", "id": "init", "method": "initialize",
               "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                          "clientInfo": {"name": "test", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    ]
}

#[tokio::test]
async fn j25_example_ends_with_code_0_when_the_client_closes_both() {
    let mut lines = initialize_lines();
    for i in 0..3 {
        lines.push(
            json!({"jsonrpc": "2.0", "id": format!("list{i}"), "method": "tools/call",
                          "params": {"name": "list_documents", "arguments": {}}}),
        );
    }
    lines.push(
        json!({"jsonrpc": "2.0", "id": "ask", "method": "tools/call",
                      "params": {"name": "ask",
                                 "arguments": {"question": "Wie oft wird ein Gerät geprüft?"},
                                 "_meta": {"progressToken": "p"}}}),
    );
    closes_both_ten_times(&example(), &[(DELAY, "20")], &lines).await;
}

// Runs on every platform: the program answers `tools/list` itself, without the channel.
#[tokio::test]
async fn j25_program_ends_with_code_0_when_the_client_closes_both() {
    let user = test_user("closes-both");
    let mut lines = initialize_lines();
    for i in 0..200 {
        lines.push(json!({"jsonrpc": "2.0", "id": i, "method": "tools/list"}));
    }
    closes_both_ten_times(&program(), &[("USERNAME", &user)], &lines).await;
}

/// Checks that every line the client got is one JSON-RPC 2.0 message ending in `\n`.
fn assert_only_messages(raw: &[Vec<u8>]) {
    assert!(!raw.is_empty());
    for line in raw {
        assert_eq!(line.last(), Some(&b'\n'));
        let body = &line[..line.len() - 1];
        assert!(!body.contains(&b'\n'));
        let message: Value = serde_json::from_slice(body)
            .unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(body)));
        assert_eq!(message["jsonrpc"], "2.0");
    }
}

#[tokio::test]
async fn j32_stdout_carries_only_messages() {
    let panic_query = format!("Panik {SECRET}");
    let mut child = spawn(
        &example(),
        &[
            (LOG_VARIABLE, "debug"),
            (DELAY, "30"),
            (PANIC, &panic_query),
        ],
    );
    let client = &mut child.client;
    client.initialize().await;
    // All tools, with progress.
    let list = client.tool("list_documents", json!({})).await;
    let id = list["structuredContent"]["documents"][0]["document_id"]
        .as_str()
        .unwrap()
        .to_owned();
    client
        .tool("get_document", json!({"document_id": id}))
        .await;
    let search = client.tool("search", json!({"query": SECRET})).await;
    assert_eq!(search["isError"], false);
    let ask = client
        .request(
            "tools/call",
            json!({"name": "ask", "arguments": {"question": format!("Wie oft wird {SECRET} geprüft?")},
                   "_meta": {"progressToken": "p1"}}),
        )
        .await;
    assert_eq!(ask["result"]["isError"], false, "{ask}");
    assert!(
        client
            .notifications
            .iter()
            .any(|n| n["params"]["progressToken"] == "p1")
    );
    // Errors, each with the text in the request.
    for (tool, arguments) in [
        ("search", json!({"query": SECRET, "limit": 0})),
        ("ask", json!({"question": SECRET, "level": SECRET})),
        ("get_document", json!({"document_id": SECRET})),
        ("list_documents", json!({"offset": SECRET})),
    ] {
        assert_eq!(client.tool(tool, arguments).await["isError"], true);
    }
    for (method, params) in [
        (
            "resources/read",
            json!({"uri": format!("ragoxide://document/{SECRET}")}),
        ),
        (
            "resources/read",
            json!({"uri": format!("https://{SECRET}/")}),
        ),
        ("resources/list", json!({"cursor": SECRET})),
        ("tools/call", json!({"name": SECRET, "arguments": {}})),
        (SECRET, json!({})),
    ] {
        assert!(client.request(method, params).await.get("error").is_some());
    }
    client.send_raw(format!("{{{SECRET}").as_bytes()).await;
    assert_eq!(client.next(WAIT).await.unwrap()["error"]["code"], -32700);
    // A cancelled question (cancelled at its first progress): after the cancel neither
    // an answer nor a progress notification for it.
    let cancelled = json!(client.new_id());
    client
        .send(&json!({"jsonrpc": "2.0", "id": cancelled, "method": "tools/call",
                       "params": {"name": "ask",
                                  "arguments": {"question": format!("Wie oft wird ein Gerät geprüft? {SECRET}")},
                                  "_meta": {"progressToken": cancelled}}}))
        .await;
    loop {
        let message = client.next(WAIT).await.expect("progress");
        assert_ne!(
            message["id"], cancelled,
            "answered before the cancel: {message}"
        );
        if message["params"]["progressToken"] == cancelled {
            break;
        }
    }
    client.cancel(&cancelled).await;
    // Lines are handled in order: what the server queued before it read the cancel
    // comes before the answer to this ping, and may be a progress notification.
    client
        .send(&json!({"jsonrpc": "2.0", "id": "after-cancel", "method": "ping"}))
        .await;
    loop {
        let message = client.next(WAIT).await.expect("answer to the ping");
        if message["id"] == "after-cancel" {
            break;
        }
        assert_ne!(
            message["id"], cancelled,
            "answered after the cancel: {message}"
        );
    }
    let after = client.about(&cancelled, Duration::from_secs(1)).await;
    assert!(after.is_empty(), "{after:?}");
    // A line ending in `\r\n`.
    client
        .send_raw(
            br#"{"jsonrpc":"2.0","id":"crlf","method":"tools/list"}"#
                .iter()
                .chain(b"\r")
                .copied()
                .collect::<Vec<u8>>()
                .as_slice(),
        )
        .await;
    let answer = client.wait(&json!("crlf")).await;
    assert!(answer.get("result").is_some(), "{answer}");
    // An answer of more than 1 MB in one line.
    let long_id = "i".repeat(1_000_000);
    client
        .send(&json!({"jsonrpc": "2.0", "id": long_id, "method": "ping"}))
        .await;
    let line = client.read_line(WAIT).await.unwrap();
    assert!(line.len() > 1_000_000);
    assert_eq!(line.iter().filter(|&&b| b == b'\n').count(), 1);
    // A panic in a tool function (test double): an error answer, stdout intact.
    let answer = client
        .request(
            "tools/call",
            json!({"name": "search", "arguments": {"query": panic_query}}),
        )
        .await;
    assert_eq!(answer["error"]["code"], -32603, "{answer}");
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
    assert_only_messages(&client.raw);
    let exit = child.end().await;
    assert_eq!(exit.code, Some(0));
    assert!(exit.took < Duration::from_secs(1), "took {:?}", exit.took);
    // Diagnostics went to stderr, without the text and without paths.
    assert!(exit.stderr.contains("ragoxide-mcp: "), "{}", exit.stderr);
    assert!(exit.stderr.contains("mock_server: internal error at "));
    assert!(!exit.stderr.contains(SECRET), "{}", exit.stderr);
    assert!(!exit.stderr.contains(r"C:\"), "{}", exit.stderr);
    eprintln!(
        "J32: {} lines on stderr with diagnostics on",
        exit.stderr.lines().count()
    );
}

#[tokio::test]
async fn j25_end_of_stdin_while_a_question_runs() {
    let mut child = spawn(&example(), &[(DELAY, "200")]);
    child.client.initialize().await;
    child
        .client
        .start(
            "tools/call",
            json!({"name": "ask", "arguments": {"question": "Wie oft wird ein Gerät geprüft?"}}),
        )
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let exit = child.end().await;
    eprintln!("J25: child ended after stdin in {:?}", exit.took);
    assert_eq!(exit.code, Some(0));
    assert!(exit.took < Duration::from_secs(1), "took {:?}", exit.took);
}

#[tokio::test]
async fn j33_both_versions_over_stdio() {
    let mut child = spawn(&example(), &[]);
    let uri = flow_2025(&mut child.client).await;
    assert_only_messages(&child.client.raw);
    assert_eq!(child.end().await.code, Some(0));
    let mut child = spawn(&example(), &[]);
    flow_2026(&mut child.client, &uri).await;
    unsupported_versions(&mut child.client).await;
    assert_eq!(child.end().await.code, Some(0));
}

#[tokio::test]
async fn j36_example_answers_sensibly() {
    let mut child = spawn(&example(), &[]);
    let client = &mut child.client;
    client.initialize().await;
    let names: Vec<String> = kb_core::mock::fixtures::documents().into_keys().collect();
    let list = client.tool("list_documents", json!({})).await;
    assert_eq!(list["structuredContent"]["total"], names.len());
    let documents = list["structuredContent"]["documents"].as_array().unwrap();
    for name in &names {
        assert!(documents.iter().any(|d| d["file_name"] == *name), "{name}");
    }
    for document in documents {
        let id = document["document_id"].as_str().unwrap();
        let result = client
            .tool("get_document", json!({"document_id": id}))
            .await;
        assert_eq!(result["isError"], false, "{id}");
    }
    let search = client.tool("search", json!({"query": "Kühlgeräte"})).await;
    let hits = search["structuredContent"]["hits"].as_array().unwrap();
    assert!(
        hits.iter()
            .any(|h| h["text"].as_str().unwrap().contains("Kühlgeräte"))
    );
    let ask = client
        .tool(
            "ask",
            json!({"question": "Wie oft wird ein Gerät geprüft?"}),
        )
        .await;
    assert!(
        !ask["structuredContent"]["citations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let resources = client.request("resources/list", json!({})).await;
    let resources = resources["result"]["resources"].as_array().unwrap();
    let indexed = documents
        .iter()
        .filter(|d| d["status"]["state"] == "indexed")
        .count();
    assert!(!resources.is_empty());
    assert!(resources.len() == indexed || indexed == 0, "{resources:?}");
    for resource in resources {
        let read = client
            .request("resources/read", json!({"uri": resource["uri"]}))
            .await;
        assert!(
            !read["result"]["contents"][0]["text"]
                .as_str()
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(child.end().await.code, Some(0));
}

/// J56: the payload of finding B1 in `docs/pruefung/kb-mcp.md` (RUSTSEC-2026-0650), built
/// as in the advisory: five layers, each the private key of a raw JSON value whose text
/// is 120 nested arrays around the next layer, as `params`. With `raw_value` and
/// `preserve_order` on and `serde_json` below 1.0.157, parsing it as a `Value` bypasses
/// the depth limit and overflows the stack of the process.
fn raw_value_payload() -> Vec<u8> {
    let mut nested = "1".to_owned();
    for _ in 0..5 {
        let text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120))
            .replace('\\', "\\u005c")
            .replace('"', "\\u0022");
        nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    format!(r#"{{"jsonrpc":"2.0","id":"b1","method":"tools/call","params":{nested}}}"#).into_bytes()
}

/// Sends the payload of J56 and checks: an error answer, no crash, `tools/list` after.
async fn survives_raw_value_payload(mut child: Child) {
    let client = &mut child.client;
    client.initialize().await;
    client.send_raw(&raw_value_payload()).await;
    let answer = client
        .next(WAIT)
        .await
        .expect("an answer instead of a crash");
    eprintln!("J56: answer {answer}");
    // A JSON-RPC error, or a tool result with `isError` (the program without the app).
    assert!(
        answer.get("error").is_some() || answer["result"]["isError"] == true,
        "{answer}"
    );
    let tools = client.request("tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"], expected_tools());
    let exit = child.end().await;
    assert_eq!(exit.code, Some(0), "{}", exit.stderr);
}

#[tokio::test]
async fn j56_raw_value_payload_over_stdio() {
    survives_raw_value_payload(spawn(&example(), &[])).await;
}

// Runs on every platform: without the channel the program answers `unavailable`.
#[tokio::test]
async fn j56_raw_value_payload_over_the_program() {
    let user = test_user("raw-value");
    survives_raw_value_payload(spawn(&program(), &[("USERNAME", &user)])).await;
}

// The peak is read with PowerShell on Windows and with `/usr/bin/time -l` on macOS.
#[cfg(any(windows, target_os = "macos"))]
#[tokio::test]
async fn j40_memory_with_a_line_over_16_mib() {
    #[cfg(windows)]
    let mut child = spawn(&example(), &[]);
    #[cfg(target_os = "macos")]
    let mut child = {
        let mut command = tokio::process::Command::new("/usr/bin/time");
        command.arg("-l").arg(example());
        spawn_command(command, &[])
    };
    child.client.initialize().await;
    #[cfg(windows)]
    let pid = child.process.id().unwrap();
    let long = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"search","arguments":{{"query":"{}"}}}}}}"#,
        "x".repeat(17 * 1024 * 1024)
    );
    child.client.send_raw(long.as_bytes()).await;
    let answer = child.client.next(WAIT).await.unwrap();
    assert_eq!(answer["error"]["code"], -32700);
    assert!(
        child
            .client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
    #[cfg(windows)]
    let (peak, exit) = (peak_memory(pid).await, child.end().await);
    #[cfg(target_os = "macos")]
    let (peak, exit) = {
        let exit = child.end().await;
        (peak_from_time(&exit.stderr), exit)
    };
    eprintln!("J40: peak working set of the server with a 17 MiB line: {peak} bytes");
    assert!(peak < 200 * 1024 * 1024, "{peak}");
    assert_eq!(exit.code, Some(0), "{}", exit.stderr);
}

/// The peak resident set in bytes from the report of `/usr/bin/time -l` on stderr.
#[cfg(target_os = "macos")]
fn peak_from_time(stderr: &str) -> u64 {
    stderr
        .lines()
        .find_map(|line| line.trim().strip_suffix("maximum resident set size"))
        .and_then(|bytes| bytes.trim().parse().ok())
        .unwrap_or_else(|| panic!("no report of /usr/bin/time: {stderr}"))
}

/// The peak working set of process `pid` in bytes (PowerShell `Get-Process`).
#[cfg(windows)]
async fn peak_memory(pid: u32) -> u64 {
    let output = tokio::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("(Get-Process -Id {pid}).PeakWorkingSet64"),
        ])
        .kill_on_drop(true)
        .output()
        .await
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap()
}

/// Runs the rmcp client against the server on `stdout`/`stdin` of `process`, in the
/// lifecycle `mode`, through every step of J37.
async fn rmcp_session(
    process: &mut tokio::process::Child,
    mode: Option<rmcp::ClientLifecycleMode>,
    cancelled_ask: impl AsyncFnOnce(),
) {
    use rmcp::model::{
        CallToolRequest, CallToolRequestParams, ClientRequest, ReadResourceRequestParams,
    };
    use rmcp::service::PeerRequestOptions;
    use rmcp::{ClientServiceExt, ServiceExt};
    let transport = (
        process.stdout.take().unwrap(),
        process.stdin.take().unwrap(),
    );
    let client = match mode {
        None => ().serve(transport).await.expect("handshake"),
        Some(mode) => ().serve_with_lifecycle(transport, mode).await.expect("discover"),
    };
    let info = serde_json::to_value(client.peer_info().expect("server info")).unwrap();
    assert_eq!(info["serverInfo"]["name"], "ragoxide", "{info}");
    let tools = client.list_all_tools().await.unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    assert_eq!(names, ["search", "ask", "get_document", "list_documents"]);
    let call = async |name: &'static str, arguments: Value| {
        let result = client
            .call_tool(
                CallToolRequestParams::new(name)
                    .with_arguments(arguments.as_object().unwrap().clone()),
            )
            .await
            .unwrap();
        serde_json::to_value(result).unwrap()
    };
    let search = call("search", json!({"query": "Prüfplan"})).await;
    assert_eq!(search["isError"], false, "{search}");
    for arguments in [
        json!({"question": "Wie oft wird ein Gerät geprüft?"}),
        json!({"question": "Wie oft wird ein Gerät geprüft?", "level": "thorough"}),
    ] {
        let ask = call("ask", arguments).await;
        assert_eq!(ask["structuredContent"]["outcome"], "complete", "{ask}");
    }
    let list = call("list_documents", json!({})).await;
    let id = list["structuredContent"]["documents"][0]["document_id"].clone();
    let document = call("get_document", json!({"document_id": id})).await;
    assert_eq!(document["isError"], false);
    let invalid = call("search", json!({"query": "Prüfplan", "limit": 0})).await;
    assert_eq!(invalid["isError"], true);
    let templates = client.list_all_resource_templates().await.unwrap();
    assert_eq!(templates.len(), 1);
    let resources = client.list_all_resources().await.unwrap();
    assert!(!resources.is_empty());
    let link = search["content"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["type"] == "resource_link")
        .expect("a resource link")["uri"]
        .as_str()
        .unwrap()
        .to_owned();
    let read = client
        .read_resource(ReadResourceRequestParams::new(link.clone()))
        .await
        .unwrap();
    let read = serde_json::to_value(read).unwrap();
    assert_eq!(read["contents"][0]["uri"], link);
    // Cancelling a running question.
    let params = CallToolRequestParams::new("ask").with_arguments(
        json!({"question": "Wie oft wird ein Gerät geprüft?"})
            .as_object()
            .unwrap()
            .clone(),
    );
    let handle = client
        .peer()
        .send_cancellable_request(
            ClientRequest::CallToolRequest(CallToolRequest::new(params)),
            PeerRequestOptions::no_options(),
        )
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    handle.cancel(Some("test".into())).await.unwrap();
    cancelled_ask().await;
    let after = call("search", json!({"query": "Prüfplan"})).await;
    assert_eq!(after["isError"], false);
    client.cancel().await.unwrap();
}

/// Waits for `process` after its client is gone; returns the time it took.
async fn ended(process: &mut tokio::process::Child) -> Duration {
    let started = Instant::now();
    let status = tokio::time::timeout(Duration::from_secs(5), process.wait())
        .await
        .expect("the child ends")
        .unwrap();
    assert_eq!(status.code(), Some(0));
    started.elapsed()
}

/// A child for rmcp: stdin and stdout piped, stderr dropped.
fn rmcp_child(path: &Path, vars: &[(&str, &str)]) -> tokio::process::Child {
    tokio::process::Command::new(path)
        .env_remove(LOG_VARIABLE)
        .env_remove(DELAY)
        .envs(vars.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap()
}

#[tokio::test]
async fn j37_end_to_end_with_the_example() {
    for mode in [
        None,
        Some(rmcp::ClientLifecycleMode::Discover {
            preferred_versions: vec![rmcp::model::ProtocolVersion::V_2026_07_28],
        }),
    ] {
        let mut process = rmcp_child(&example(), &[(DELAY, "50")]);
        rmcp_session(&mut process, mode.clone(), async || {}).await;
        let took = ended(&mut process).await;
        eprintln!("J37: example ended {took:?} after the client closed ({mode:?})");
        assert!(took < Duration::from_secs(1));
    }
}

/// Every TCP and UDP endpoint of the processes `pids` (J34).
#[cfg(windows)]
async fn network_endpoints(pids: &[u32]) -> String {
    let list = pids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let script = format!(
        "foreach ($p in @({list})) {{ \
           $t = @(Get-NetTCPConnection -OwningProcess $p -ErrorAction SilentlyContinue).Count; \
           $u = @(Get-NetUDPEndpoint -OwningProcess $p -ErrorAction SilentlyContinue).Count; \
           \"$p tcp=$t udp=$u\" }}"
    );
    let output = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .kill_on_drop(true)
        .output()
        .await
        .unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Waits until the pipe `name` takes connections (the channel task has started).
#[cfg(windows)]
async fn wait_for_pipe(name: &str) {
    use tokio::net::windows::named_pipe::ClientOptions;
    let started = Instant::now();
    while ClientOptions::new().open(name).is_err() {
        assert!(started.elapsed() < WAIT, "the channel did not open");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// A user name of its own for the program, so that it looks for a pipe of this test
/// and never for the channel of a real RagOxide.
fn test_user(tag: &str) -> String {
    format!("ragoxide-test-{tag}-{}", std::process::id())
}

#[cfg(windows)]
#[tokio::test]
async fn j37_end_to_end_over_the_program_and_the_channel() {
    let kit = Options::new()
        .generator(Arc::new(SlowGenerator {
            inner: Arc::new(MockGenerator::new(REPLY)),
            delay: Duration::from_millis(500),
        }))
        .build()
        .await;
    let user = test_user("e2e");
    let token = kb_core::CancellationToken::new();
    let server = kit.server.clone();
    let name = kb_mcp::pipe_name_for(&user);
    let shutdown = token.clone();
    let channel = tokio::spawn(async move { server.serve_pipe_named(&name, shutdown).await });
    wait_for_pipe(&kb_mcp::pipe_name_for(&user)).await;
    let mut server_child = rmcp_child(&example(), &[(DELAY, "50")]);
    let mut process = rmcp_child(&program(), &[("USERNAME", &user)]);
    let pids = [
        process.id().unwrap(),
        server_child.id().unwrap(),
        std::process::id(),
    ];
    let answerer = Arc::clone(&kit.answerer);
    rmcp_session(&mut process, None, async || {
        // The cancel reached the app: the question ended with `Cancelled`.
        let n = answerer.asks().len() - 1;
        let answer = answerer.done(n).await;
        assert_eq!(answer.outcome, kb_core::AnswerOutcome::Cancelled);
    })
    .await;
    // J34: no network endpoint of the program, the example server or this process
    // (which runs the channel) while they run.
    let endpoints = network_endpoints(&pids).await;
    eprintln!("J34: {endpoints}");
    for line in endpoints.lines() {
        assert!(line.ends_with("tcp=0 udp=0"), "{line}");
    }
    assert_eq!(endpoints.lines().count(), 3);
    let took = ended(&mut process).await;
    eprintln!("J37: program ended {took:?} after the client closed");
    assert!(took < Duration::from_secs(1));
    // The app's connection ended with the program.
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    drop(server_child.stdin.take());
    ended(&mut server_child).await;
    token.cancel();
    channel.await.unwrap().unwrap();
}

#[cfg(windows)]
#[tokio::test]
async fn j33_both_versions_over_the_program() {
    // Without the app: handshake, lists and errors of the versions come from the
    // program itself.
    let user = test_user("versions");
    let mut child = spawn(&program(), &[("USERNAME", &user)]);
    let client = &mut child.client;
    let init = client.initialize().await;
    assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(init["result"]["serverInfo"]["name"], "ragoxide");
    let tools = client.request("tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"], expected_tools());
    let discover = client
        .request("server/discover", json!({"_meta": modern_meta()}))
        .await;
    assert_eq!(
        discover["result"]["supportedVersions"],
        json!([MODERN, "2025-11-25"])
    );
    unsupported_versions(client).await;
    let unavailable = client.tool("search", json!({"query": "Prüfplan"})).await;
    assert_eq!(error_kind(&unavailable), "unavailable");
    assert_only_messages(&client.raw);
    let exit = child.end().await;
    eprintln!(
        "J22: program without the app ended after stdin in {:?}",
        exit.took
    );
    assert_eq!(exit.code, Some(0));
    assert!(exit.took < Duration::from_secs(1));

    // With the app, after the replay of the handshake: the flows of both versions.
    let kit = Options::new().build().await;
    let token = kb_core::CancellationToken::new();
    let server = kit.server.clone();
    let name = kb_mcp::pipe_name_for(&user);
    let mut child = spawn(&program(), &[("USERNAME", &user)]);
    // The program runs without the app ...
    let first = child
        .client
        .tool("search", json!({"query": "Prüfplan"}))
        .await;
    assert_eq!(error_kind(&first), "unavailable");
    // ... until the app opens its channel.
    let shutdown = token.clone();
    let channel = tokio::spawn(async move { server.serve_pipe_named(&name, shutdown).await });
    wait_for_pipe(&kb_mcp::pipe_name_for(&user)).await;
    let uri = flow_2025(&mut child.client).await;
    assert_eq!(child.end().await.code, Some(0));
    let mut child = spawn(&program(), &[("USERNAME", &user)]);
    flow_2026(&mut child.client, &uri).await;
    unsupported_versions(&mut child.client).await;
    assert_eq!(child.end().await.code, Some(0));
    token.cancel();
    channel.await.unwrap().unwrap();
}

/// A home folder of its own for the program on unix, so that it looks for the socket of
/// this test and never for the channel of a real RagOxide. Under `/tmp`, because the
/// temporary folder of macOS (`/var/folders/…`) with the layout of the data folder
/// exceeds the length of a socket address (F-J1-mac). Removed on drop.
#[cfg(unix)]
struct TestHome(PathBuf);

#[cfg(unix)]
impl TestHome {
    fn new(tag: &str) -> Self {
        let path = PathBuf::from(format!("/tmp/rx-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// The socket the program looks for with this home folder.
    fn socket(&self) -> PathBuf {
        #[cfg(target_os = "macos")]
        let data = self.0.join("Library/Application Support");
        #[cfg(not(target_os = "macos"))]
        let data = self.0.join(".local/share");
        kb_mcp::socket_path_in(&data.join(kb_mcp::APP_IDENTIFIER))
    }

    /// Variables of the program: this home folder and no other data folder.
    fn vars(&self) -> [(&str, &str); 2] {
        [("HOME", self.0.to_str().unwrap()), ("XDG_DATA_HOME", "")]
    }
}

#[cfg(unix)]
impl Drop for TestHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Waits until the socket at `path` takes connections (the channel task has started).
#[cfg(unix)]
async fn wait_for_socket(path: &Path) {
    let started = Instant::now();
    while tokio::net::UnixStream::connect(path).await.is_err() {
        assert!(started.elapsed() < WAIT, "the channel did not open");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Every network connection of the processes `pids` after `lsof -nP -i -a -p` (J34-mac);
/// a line `<pid> net=<count>` each, with the raw output of `lsof` after it.
#[cfg(target_os = "macos")]
async fn network_endpoints(pids: &[u32]) -> String {
    let mut report = String::new();
    for pid in pids {
        let output = tokio::process::Command::new("lsof")
            .args(["-nP", "-i", "-a", "-p", &pid.to_string()])
            .kill_on_drop(true)
            .output()
            .await
            .expect("lsof runs");
        let stdout = String::from_utf8_lossy(&output.stdout);
        // Without a match `lsof` prints nothing and ends with 1.
        let count = stdout.lines().skip(1).count();
        report.push_str(&format!("{pid} net={count}\n"));
        for line in stdout.lines() {
            report.push_str(&format!("  {line}\n"));
        }
    }
    report
}

#[cfg(unix)]
#[tokio::test]
async fn j37_end_to_end_over_the_program_and_the_socket() {
    let kit = Options::new()
        .generator(Arc::new(SlowGenerator {
            inner: Arc::new(MockGenerator::new(REPLY)),
            delay: Duration::from_millis(500),
        }))
        .build()
        .await;
    let home = TestHome::new("e2e");
    let path = home.socket();
    let token = kb_core::CancellationToken::new();
    let server = kit.server.clone();
    let shutdown = token.clone();
    let socket = path.clone();
    let channel = tokio::spawn(async move { server.serve_socket_at(&socket, shutdown).await });
    wait_for_socket(&path).await;
    let mut server_child = rmcp_child(&example(), &[(DELAY, "50")]);
    let mut process = rmcp_child(&program(), &home.vars());
    #[cfg(target_os = "macos")]
    let pids = [
        process.id().unwrap(),
        server_child.id().unwrap(),
        std::process::id(),
    ];
    let answerer = Arc::clone(&kit.answerer);
    rmcp_session(&mut process, None, async || {
        // The cancel reached the app: the question ended with `Cancelled`.
        let n = answerer.asks().len() - 1;
        let answer = answerer.done(n).await;
        assert_eq!(answer.outcome, kb_core::AnswerOutcome::Cancelled);
    })
    .await;
    // J34-mac: no network connection of the program, the example server or this
    // process (which runs the channel) while they run.
    #[cfg(target_os = "macos")]
    {
        let endpoints = network_endpoints(&pids).await;
        eprintln!("J34-mac:\n{endpoints}");
        let counts: Vec<&str> = endpoints
            .lines()
            .filter(|line| !line.starts_with(' '))
            .collect();
        assert_eq!(counts.len(), 3);
        for line in counts {
            assert!(line.ends_with("net=0"), "{endpoints}");
        }
    }
    let took = ended(&mut process).await;
    eprintln!("J37: program ended {took:?} after the client closed (socket)");
    assert!(took < Duration::from_secs(1));
    // The app's connection ended with the program.
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    drop(server_child.stdin.take());
    ended(&mut server_child).await;
    token.cancel();
    channel.await.unwrap().unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn j33_both_versions_over_the_program_and_the_socket() {
    // Without the app: handshake, lists and errors of the versions come from the
    // program itself.
    let home = TestHome::new("versions");
    let mut child = spawn(&program(), &home.vars());
    let client = &mut child.client;
    let init = client.initialize().await;
    assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(init["result"]["serverInfo"]["name"], "ragoxide");
    let tools = client.request("tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"], expected_tools());
    let discover = client
        .request("server/discover", json!({"_meta": modern_meta()}))
        .await;
    assert_eq!(
        discover["result"]["supportedVersions"],
        json!([MODERN, "2025-11-25"])
    );
    unsupported_versions(client).await;
    let unavailable = client.tool("search", json!({"query": "Prüfplan"})).await;
    assert_eq!(error_kind(&unavailable), "unavailable");
    assert_only_messages(&client.raw);
    let exit = child.end().await;
    eprintln!(
        "J22: program without the app ended after stdin in {:?} (socket)",
        exit.took
    );
    assert_eq!(exit.code, Some(0));
    assert!(exit.took < Duration::from_secs(1));

    // With the app, after the replay of the handshake: the flows of both versions.
    let kit = Options::new().build().await;
    let token = kb_core::CancellationToken::new();
    let server = kit.server.clone();
    let path = home.socket();
    let mut child = spawn(&program(), &home.vars());
    // The program runs without the app ...
    let first = child
        .client
        .tool("search", json!({"query": "Prüfplan"}))
        .await;
    assert_eq!(error_kind(&first), "unavailable");
    // ... until the app opens its channel.
    let shutdown = token.clone();
    let socket = path.clone();
    let channel = tokio::spawn(async move { server.serve_socket_at(&socket, shutdown).await });
    wait_for_socket(&path).await;
    let uri = flow_2025(&mut child.client).await;
    assert_eq!(child.end().await.code, Some(0));
    let mut child = spawn(&program(), &home.vars());
    flow_2026(&mut child.client, &uri).await;
    unsupported_versions(&mut child.client).await;
    assert_eq!(child.end().await.code, Some(0));
    token.cancel();
    channel.await.unwrap().unwrap();
}
