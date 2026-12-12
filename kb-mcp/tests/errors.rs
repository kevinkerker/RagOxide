//! Mapping of component errors and no content in messages (J28 component part, J31).

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use kb_core::mock::{Gate, MockGenerator};
use kb_core::{Error, ErrorKind};
use serde_json::{Value, json};

/// A message of a component without any content of questions or documents.
const MESSAGE: &str = "component failed on purpose";

fn kinds_without(skip: &[ErrorKind]) -> Vec<ErrorKind> {
    ALL_KINDS
        .iter()
        .copied()
        .filter(|k| !skip.contains(k))
        .collect()
}

#[tokio::test]
async fn j28_every_kind_from_a_component() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    for kind in kinds_without(&[ErrorKind::Cancelled, ErrorKind::ModelMissing]) {
        let expected = error_of(kind, MESSAGE).to_string();
        let name = kind_name(kind);
        // search: once from the embedder, once from the index.
        kit.embedder.fail(Some((kind, MESSAGE)));
        let result = checked_tool(&mut client, "search", json!({"query": "Prüfplan"})).await;
        assert_eq!(error_kind(&result), name);
        assert_eq!(result["structuredContent"]["error"]["message"], expected);
        assert_eq!(text(&result), format!("{name}: {expected}"));
        kit.embedder.fail(None);
        kit.index.fail(Some((kind, MESSAGE)));
        let result = checked_tool(&mut client, "search", json!({"query": "Prüfplan"})).await;
        assert_eq!(error_kind(&result), name);
        assert_eq!(result["structuredContent"]["error"]["message"], expected);
        kit.index.fail(None);
        // list_documents, get_document and the resources: from the store.
        kit.store.fail(Reads::Library, Some((kind, MESSAGE)));
        for (tool, arguments) in [
            ("list_documents", json!({})),
            ("get_document", json!({"document_id": "doc-notizen"})),
        ] {
            let result = checked_tool(&mut client, tool, arguments).await;
            assert_eq!(error_kind(&result), name, "{tool}");
            assert_eq!(result["structuredContent"]["error"]["message"], expected);
            assert_eq!(text(&result), format!("{name}: {expected}"));
        }
        let answer = client.request("resources/list", json!({})).await;
        assert_eq!(answer["error"]["code"], -32603);
        assert_eq!(answer["error"]["message"], format!("{name}: {expected}"));
        assert_eq!(
            answer["error"]["data"],
            json!({"kind": name, "message": expected})
        );
        let answer = client
            .request(
                "resources/read",
                json!({"uri": "ragoxide://document/doc-notizen"}),
            )
            .await;
        assert_eq!(answer["error"]["code"], -32603);
        assert_eq!(
            answer["error"]["data"],
            json!({"kind": name, "message": expected})
        );
        kit.store.fail(Reads::Library, None);
    }
    // Cancelled from a component without a cancel of the client.
    kit.embedder.fail(Some((ErrorKind::Cancelled, MESSAGE)));
    let result = checked_tool(&mut client, "search", json!({"query": "Prüfplan"})).await;
    assert_eq!(error_kind(&result), "cancelled");
    assert_eq!(
        result["structuredContent"]["error"]["message"],
        Error::Cancelled.to_string()
    );
    let result = checked_tool(&mut client, "ask", json!({"question": "Wie oft?"})).await;
    assert_eq!(error_kind(&result), "cancelled");
    assert_eq!(result["structuredContent"]["outcome"], "cancelled");
    kit.embedder.fail(None);
    // The settings cannot be read in `ask`.
    kit.store
        .fail(Reads::Settings, Some((ErrorKind::Store, MESSAGE)));
    let result = checked_tool(&mut client, "ask", json!({"question": "Wie oft?"})).await;
    assert_eq!(error_kind(&result), "store");
    assert_eq!(
        result["structuredContent"]["error"]["message"],
        Error::Store(MESSAGE.into()).to_string()
    );
    kit.store.fail(Reads::Settings, None);
    // After every error the next request is answered.
    let result = checked_tool(&mut client, "search", json!({"query": "Prüfplan"})).await;
    assert_eq!(result["isError"], false);
}

/// A text that stands in the question, in every chunk and in every document.
const SECRET: &str = "Geheimwort4711Zq";

/// Collects every message the client got, as text.
fn all_text(client: &Client) -> String {
    client
        .raw
        .iter()
        .map(|line| String::from_utf8_lossy(line).into_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every error message and error text of the answers in `lines`.
fn error_texts(lines: &[Vec<u8>]) -> Vec<String> {
    let mut texts = Vec::new();
    for line in lines {
        let message: Value = serde_json::from_slice(line).unwrap();
        if let Some(error) = message.get("error") {
            // `data.uri` of "resource not found" repeats the address the client sent
            // (as in the example of the specification); message and kind never do.
            let mut error = error.clone();
            if let Some(data) = error.get_mut("data").and_then(Value::as_object_mut) {
                data.remove("uri");
            }
            texts.push(error.to_string());
        }
        let result = &message["result"];
        if result["isError"] == true {
            texts.push(result["content"][0]["text"].to_string());
            texts.push(result["structuredContent"]["error"].to_string());
        }
    }
    texts
}

#[tokio::test]
async fn j31_no_content_in_messages() {
    let kit = Options::new()
        .documents(fixture_documents(Some(SECRET)))
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    client.keep_raw();
    let question = format!("Wie oft wird {SECRET} geprüft?");
    // J09 and the input errors of the other tools.
    for (tool, arguments) in [
        ("search", json!({"query": SECRET, "limit": 0})),
        ("search", json!({"query": SECRET, "unknown": SECRET})),
        (
            "search",
            json!({"query": SECRET, "document_ids": [SECRET, 1]}),
        ),
        ("ask", json!({"question": question, "level": SECRET})),
        ("get_document", json!({"document_id": SECRET})),
        (
            "get_document",
            json!({"document_id": "doc-notizen", "sheet": SECRET}),
        ),
        ("list_documents", json!({"offset": SECRET})),
    ] {
        let result = client.tool(tool, arguments).await;
        assert_eq!(result["isError"], true);
    }
    // J28: every kind from the components.
    for kind in kinds_without(&[]) {
        kit.embedder.fail(Some((kind, MESSAGE)));
        client.tool("search", json!({"query": SECRET})).await;
        client.tool("ask", json!({"question": question})).await;
        kit.embedder.fail(None);
        kit.store.fail(Reads::Library, Some((kind, MESSAGE)));
        client.tool("list_documents", json!({})).await;
        client
            .tool("get_document", json!({"document_id": "doc-notizen"}))
            .await;
        client.request("resources/list", json!({})).await;
        client
            .request(
                "resources/read",
                json!({"uri": "ragoxide://document/doc-notizen"}),
            )
            .await;
        kit.store.fail(Reads::Library, None);
    }
    // Protocol errors with the text in the request.
    client.send_raw(format!("{{{SECRET}").as_bytes()).await;
    client.next(WAIT).await;
    client
        .request("tools/call", json!({"name": SECRET, "arguments": {}}))
        .await;
    client.request(SECRET, json!({})).await;
    client
        .request(
            "resources/read",
            json!({"uri": format!("ragoxide://document/{SECRET}")}),
        )
        .await;
    client
        .request(
            "resources/read",
            json!({"uri": format!("https://{SECRET}/")}),
        )
        .await;
    client
        .request("resources/list", json!({"cursor": SECRET}))
        .await;
    // A cancel.
    let gate = Gate::new();
    kit.embedder.gate(Some(gate.clone()));
    let id = client
        .start(
            "tools/call",
            json!({"name": "ask", "arguments": {"question": question}}),
        )
        .await;
    kit.answerer.asked(kit.answerer.asks().len()).await;
    client.cancel(&id).await;
    client.about(&id, Duration::from_millis(200)).await;
    kit.embedder.gate(None);
    gate.open();
    for text in error_texts(&client.raw) {
        assert!(!text.contains(SECRET), "content in an error: {text}");
    }
    // A failed answer: its text carries only the error.
    let kit = Options::new()
        .documents(fixture_documents(Some(SECRET)))
        .generator(Arc::new(MockGenerator::failing_after(
            format!("Antwort {SECRET} [1] mehr Text"),
            3,
        )))
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    client.keep_raw();
    let result = client.tool("ask", json!({"question": question})).await;
    assert_eq!(result["isError"], true);
    assert!(!text(&result).contains(SECRET));
    assert!(
        !result["structuredContent"]["error"]
            .to_string()
            .contains(SECRET)
    );
    assert!(
        all_text(&client).contains(SECRET),
        "the answer itself is in the result"
    );
}

#[tokio::test]
async fn j31_messages_of_components_pass_unchanged() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let message = format!("broken near {SECRET}");
    kit.index.fail(Some((ErrorKind::Index, &message)));
    let result = client.tool("search", json!({"query": "Prüfplan"})).await;
    assert_eq!(
        result["structuredContent"]["error"]["message"],
        format!("index error: {message}")
    );
    kit.index.fail(None);
    kit.store
        .fail(Reads::Library, Some((ErrorKind::Store, &message)));
    let answer = client.request("resources/list", json!({})).await;
    assert_eq!(
        answer["error"]["data"]["message"],
        format!("store error: {message}")
    );
}
