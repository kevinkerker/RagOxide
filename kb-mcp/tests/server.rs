//! Server, tool list, protocol cases and robustness over an in-memory connection
//! (J06, J07, J28 protocol part, J33 in memory, J40).

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use kb_core::mock::{Gate, GatedGenerator, MockGenerator};
use serde_json::{Value, json};

#[tokio::test]
async fn j06_server_info_capabilities_and_unknown_methods() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let answer = client.initialize().await;
    let result = &answer["result"];
    assert_eq!(result["protocolVersion"], "2025-11-25");
    assert_eq!(result["serverInfo"]["name"], "ragoxide");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        result["capabilities"],
        json!({"tools": {}, "resources": {}})
    );
    for method in [
        "prompts/list",
        "logging/setLevel",
        "resources/subscribe",
        "completion/complete",
    ] {
        let answer = client.request(method, json!({})).await;
        assert_eq!(answer["error"]["code"], -32601, "{method}: {answer}");
        let tools = client.request("tools/list", json!({})).await;
        assert_eq!(tools["result"]["tools"].as_array().map(Vec::len), Some(4));
    }
    for method in ["resources/templates/list", "resources/list"] {
        let answer = client.request(method, json!({})).await;
        assert!(answer.get("result").is_some(), "{method}: {answer}");
    }
}

#[tokio::test]
async fn j07_tool_list_is_fixed() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    client.initialize().await;
    let first = client.request("tools/list", json!({})).await;
    let second = client.request("tools/list", json!({})).await;
    assert_eq!(first["result"], second["result"]);
    let tools = &first["result"]["tools"];
    assert_eq!(*tools, expected_tools());
    let names: Vec<&str> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["search", "ask", "get_document", "list_documents"]);
    for tool in tools.as_array().unwrap() {
        let description = tool["description"].as_str().unwrap();
        assert!(
            description.contains("excerpts from the user's own documents"),
            "{description}"
        );
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert!(tool["outputSchema"].is_object());
        assert_eq!(
            tool["annotations"],
            json!({"readOnlyHint": true, "openWorldHint": false})
        );
    }
    let level = &tools[1]["inputSchema"]["properties"]["level"];
    assert_eq!(level["enum"], json!(["fast", "balanced", "thorough"]));
    assert_eq!(level["default"], "fast");
    assert_eq!(tools[1]["inputSchema"]["required"], json!(["question"]));
    let search = &tools[0]["inputSchema"];
    assert_eq!(search["required"], json!(["query"]));
    assert_eq!(search["properties"]["limit"]["minimum"], 1);
    assert_eq!(search["properties"]["limit"]["maximum"], 20);
    assert_eq!(search["properties"]["limit"]["default"], 8);
    assert_eq!(search["properties"]["document_ids"]["maxItems"], 10000);
    let get = &tools[2]["inputSchema"];
    assert_eq!(get["required"], json!(["document_id"]));
    assert_eq!(get["properties"]["max_chars"]["minimum"], 1000);
    assert_eq!(get["properties"]["max_chars"]["maximum"], 100000);
    assert_eq!(get["properties"]["max_chars"]["default"], 20000);
    let list = &tools[3]["inputSchema"];
    assert_eq!(list["properties"]["limit"]["maximum"], 1000);
    assert_eq!(list["properties"]["limit"]["default"], 200);
    assert_eq!(list["properties"]["offset"]["minimum"], 0);
}

#[tokio::test]
async fn j28_protocol_errors_keep_the_connection() {
    let gate = Gate::new();
    let generator = Arc::new(GatedGenerator::stalling(
        Arc::new(MockGenerator::new(REPLY)),
        gate.clone(),
    ));
    let kit = Options::new().generator(generator).build().await;
    let (mut client, _task) = connect(&kit.server);
    client.initialize().await;
    // Each case is followed by an answered request.
    client.send_raw(b"this is no json").await;
    let answer = client.next(WAIT).await.unwrap();
    assert_eq!(answer["error"]["code"], -32700);
    assert_eq!(answer["id"], Value::Null);
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );

    client
        .send_raw(br#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#)
        .await;
    let answer = client.next(WAIT).await.unwrap();
    assert_eq!(answer["error"]["code"], -32600);
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );

    let answer = client.request("no/such/method", json!({})).await;
    assert_eq!(answer["error"]["code"], -32601);
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );

    let answer = client
        .request(
            "tools/call",
            json!({"name": "delete_everything", "arguments": {}}),
        )
        .await;
    assert_eq!(answer["error"]["code"], -32602);
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );

    // A response and an unknown notification of the client get no answer.
    client
        .send(&json!({"jsonrpc": "2.0", "id": 77, "result": {}}))
        .await;
    client
        .send(&json!({"jsonrpc": "2.0", "method": "notifications/unknown", "params": {}}))
        .await;
    assert!(client.next(Duration::from_millis(300)).await.is_none());
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );

    // A second request with the id of a running one: -32600, the running one answers.
    let running = json!("same-id");
    let call = json!({"jsonrpc": "2.0", "id": running, "method": "tools/call",
        "params": {"name": "ask", "arguments": {"question": "Wie oft wird geprüft?"}}});
    client.send(&call).await;
    kit.answerer.asked(1).await;
    client
        .send(&json!({"jsonrpc": "2.0", "id": running, "method": "tools/list"}))
        .await;
    let duplicate = client.next(WAIT).await.unwrap();
    assert_eq!(duplicate["id"], running);
    assert_eq!(duplicate["error"]["code"], -32600);
    gate.open();
    let answer = client.wait(&running).await;
    assert_eq!(answer["result"]["structuredContent"]["outcome"], "complete");
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
}

#[tokio::test]
async fn j33_both_protocol_versions_in_memory() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let uri = flow_2025(&mut client).await;
    let (mut client, _task) = connect(&kit.server);
    flow_2026(&mut client, &uri).await;
    unsupported_versions(&mut client).await;
}

#[tokio::test]
async fn j40_robust_against_hostile_input() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    client.initialize().await;
    let alive = |answer: Value| assert!(answer.get("result").is_some(), "{answer}");

    client.send_raw(b"\xff\xfe{\"jsonrpc\":\"2.0\"}").await;
    assert_eq!(client.next(WAIT).await.unwrap()["error"]["code"], -32700);
    alive(client.request("tools/list", json!({})).await);

    let deep = format!("{}{}", "[".repeat(10_000), "]".repeat(10_000));
    client.send_raw(deep.as_bytes()).await;
    let answer = client.next(WAIT).await.unwrap();
    assert!(answer.get("error").is_some());
    alive(client.request("tools/list", json!({})).await);

    let answer = client
        .request("tools/list", json!({"unknown": 1, "deeper": {"x": [1, 2]}}))
        .await;
    alive(answer);

    for arguments in [
        json!({"query": 5}),
        json!({"query": ["a"]}),
        json!({"query": "a", "limit": "3"}),
        json!({"query": "a", "limit": 2.5}),
        json!({"query": "a", "document_ids": "doc"}),
    ] {
        let result = client.tool("search", arguments).await;
        assert_eq!(error_kind(&result), "invalid_input");
    }
    alive(client.request("tools/list", json!({})).await);

    let strange = "a\u{0}b 😀 e\u{301} \u{202e}rtl\u{202c} \u{200f}";
    let big_question = format!("{} {strange}", "Frage ".repeat(175_000));
    assert!(big_question.len() >= 1_000_000);
    let result = client.tool("ask", json!({"question": big_question})).await;
    assert!(result["structuredContent"].is_object());
    alive(client.request("tools/list", json!({})).await);
    for (tool, arguments) in [
        ("search", json!({"query": strange})),
        ("ask", json!({"question": strange})),
        ("get_document", json!({"document_id": strange})),
        ("list_documents", json!({"offset": 0})),
    ] {
        let result = client.tool(tool, arguments).await;
        assert!(result["structuredContent"].is_object(), "{tool}");
        assert_schema(tool, &result["structuredContent"]);
    }
    let ids: Vec<String> = (0..10_000).map(|i| format!("doc-{i}")).collect();
    let result = client
        .tool("search", json!({"query": "Prüfplan", "document_ids": ids}))
        .await;
    assert_eq!(result["isError"], false);
    let long_id = "x".repeat(100_000);
    let result = client
        .tool("get_document", json!({"document_id": long_id}))
        .await;
    assert_eq!(error_kind(&result), "not_found");
    for uri in [
        format!("ragoxide://document/{}", "y".repeat(100_000)),
        "ragoxide://document/a\u{0}b".to_owned(),
        "ragoxide://document/%zz".to_owned(),
        "ragoxide://document/%C3".to_owned(),
    ] {
        let answer = client.request("resources/read", json!({"uri": uri})).await;
        assert!(answer.get("error").is_some());
    }
    for cursor in ["c".repeat(100_000), "a\u{0}b".to_owned(), "%zz".to_owned()] {
        let answer = client
            .request("resources/list", json!({"cursor": cursor}))
            .await;
        assert_eq!(answer["error"]["code"], -32602);
    }
    alive(client.request("tools/list", json!({})).await);

    // A line over 16 MiB: -32700, discarded, the server stays reachable.
    let mut long = Vec::with_capacity(17 << 20);
    long.extend_from_slice(br#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"pad":""#);
    long.resize(17 << 20, b'a');
    long.extend_from_slice(br#""}}"#);
    client.send_raw(&long).await;
    let answer = client.next(WAIT).await.unwrap();
    assert_eq!(answer["error"]["code"], -32700);
    alive(client.request("tools/list", json!({})).await);
}
