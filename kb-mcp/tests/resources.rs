//! Resources: template, list, read and the links in tool results (J49 to J51).

mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use common::*;
use kb_core::mock::MockGenerator;
use kb_core::{
    DocumentFormat, DocumentId, DocumentRecord, DocumentStatus, ErrorKind, PipelineConfig,
};
use serde_json::{Value, json};

fn modern(params: Value) -> Value {
    let mut params = params;
    params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28"});
    params
}

#[tokio::test]
async fn j49_template_and_paged_list() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let first = client.request("resources/templates/list", json!({})).await;
    let second = client.request("resources/templates/list", json!({})).await;
    assert_eq!(first["result"], second["result"]);
    let templates = first["result"]["resourceTemplates"].as_array().unwrap();
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0], kb_mcp::resource_template());
    assert_eq!(templates[0]["uriTemplate"], "ragoxide://document/{id}");
    assert_eq!(templates[0]["name"], "document");
    assert_eq!(templates[0]["mimeType"], "text/markdown");
    assert!(
        templates[0]["description"]
            .as_str()
            .unwrap()
            .contains("excerpts from the user's own documents")
    );

    let records = many_records(2500);
    kit.store.set_listing(records.clone(), Vec::new());
    let listed = checked_tool(
        &mut client,
        "list_documents",
        json!({"offset": 0, "limit": 1000}),
    )
    .await;
    let uri_of: BTreeMap<String, String> = listed["structuredContent"]["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["document_id"].as_str().unwrap().to_owned(),
                d["resource_uri"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut pages = 0;
    let mut entries: Vec<Value> = Vec::new();
    let mut cursor: Option<String> = None;
    let mut cursors = Vec::new();
    loop {
        let params = match &cursor {
            Some(c) => json!({"cursor": c}),
            None => json!({}),
        };
        let answer = client.request("resources/list", params).await;
        let result = &answer["result"];
        let resources = result["resources"].as_array().unwrap();
        assert!(resources.len() <= 200);
        pages += 1;
        entries.extend(resources.iter().cloned());
        match result.get("nextCursor") {
            Some(next) => {
                cursor = Some(next.as_str().unwrap().to_owned());
                cursors.push(cursor.clone().unwrap());
            }
            None => break,
        }
    }
    assert_eq!(pages, 12);
    let indexed: Vec<&DocumentRecord> = records
        .iter()
        .filter(|r| matches!(r.status, DocumentStatus::Indexed { .. }))
        .collect();
    assert_eq!(indexed.len(), 2300);
    assert_eq!(entries.len(), 2300);
    for (entry, record) in entries.iter().zip(&indexed) {
        let name = record.path.file_name().unwrap().to_str().unwrap();
        assert_eq!(entry["uri"], kb_mcp::document_uri(record.id.as_str()));
        if let Some(uri) = uri_of.get(record.id.as_str()) {
            assert_eq!(entry["uri"], *uri);
        }
        assert_eq!(entry["name"], name);
        assert_eq!(
            entry["title"],
            record.title.clone().unwrap_or_else(|| name.to_owned())
        );
        assert_eq!(entry["mimeType"], "text/markdown");
        assert!(!entry.to_string().contains(FOLDER_MARK));
    }
    for cursor in &cursors {
        assert!(!cursor.contains(FOLDER_MARK) && !cursor.contains("Ablage"));
    }
    // Invented, cut and changed cursors.
    let good = cursors[0].clone();
    let mut changed = good.clone().into_bytes();
    let last = changed.len() - 1;
    changed[last] = if changed[last] == b'0' { b'1' } else { b'0' };
    for bad in [
        "p200.0123456789abcdef".to_owned(),
        good[..good.len() - 1].to_owned(),
        String::from_utf8(changed).unwrap(),
        good.replace("p200", "p400"),
        "abc".to_owned(),
    ] {
        let answer = client
            .request("resources/list", json!({"cursor": bad}))
            .await;
        assert_eq!(answer["error"]["code"], -32602, "{bad}");
        let next = client.request("resources/list", json!({})).await;
        assert!(next.get("result").is_some());
    }

    // An empty library.
    kit.store.set_listing(Vec::new(), Vec::new());
    let answer = client.request("resources/list", json!({})).await;
    assert_eq!(answer["result"]["resources"], json!([]));
    assert!(answer["result"].get("nextCursor").is_none());
}

#[tokio::test]
async fn j49_reserved_characters_round_trip() {
    let kit = Options::new().build().await;
    let id = "doc mit/Sonder%zeichen?und#Ümlaut";
    let mut document = document(
        "sonder.md",
        DocumentFormat::Markdown,
        vec![text_element("Inhalt mit Sonderzeichen", vec![])],
    );
    document.source.document_id = DocumentId::new(id);
    let record = DocumentRecord {
        id: DocumentId::new(id),
        path: document.source.path.clone(),
        format: DocumentFormat::Markdown,
        title: None,
        content_hash: None,
        size_bytes: None,
        modified_at: None,
        status: DocumentStatus::Indexed { chunks: 1 },
    };
    kit.store.set_listing(vec![record], vec![document]);
    let (mut client, _task) = connect(&kit.server);
    let answer = client.request("resources/list", json!({})).await;
    let uri = answer["result"]["resources"][0]["uri"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        uri,
        "ragoxide://document/doc%20mit%2FSonder%25zeichen%3Fund%23%C3%9Cmlaut"
    );
    assert_eq!(kb_mcp::parse_document_uri(&uri).as_deref(), Some(id));
    let read = client.request("resources/read", json!({"uri": uri})).await;
    assert_eq!(
        read["result"]["contents"][0]["text"],
        "Inhalt mit Sonderzeichen"
    );
}

#[tokio::test]
async fn j50_read_equals_get_document() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    for name in kb_core::mock::fixtures::documents().keys() {
        let id = format!(
            "doc-{}",
            Path::new(name).file_stem().unwrap().to_str().unwrap()
        );
        let uri = kb_mcp::document_uri(&id);
        let read = client.request("resources/read", json!({"uri": uri})).await;
        let contents = read["result"]["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 1);
        assert_eq!(contents[0]["uri"], uri);
        assert_eq!(contents[0]["mimeType"], "text/markdown");
        let full = checked_tool(
            &mut client,
            "get_document",
            json!({"document_id": id, "max_chars": 100000}),
        )
        .await;
        assert_eq!(
            contents[0]["text"], full["structuredContent"]["text"],
            "{name}"
        );
    }
}

#[tokio::test]
async fn j50_long_documents_errors_and_eras() {
    let kit = Options::new().build().await;
    // 150 elements of 10,000 characters each.
    let piece = |i: usize| format!("{i:05}{}", "x".repeat(9_995));
    let long = document(
        "lang.md",
        DocumentFormat::Markdown,
        (0..150).map(|i| text_element(&piece(i), vec![])).collect(),
    );
    let huge = document(
        "riesig.md",
        DocumentFormat::Markdown,
        vec![
            text_element(&"y".repeat(1_200_000), vec![]),
            text_element("danach", vec![]),
        ],
    );
    let old = document(
        "alt.md",
        DocumentFormat::Markdown,
        vec![text_element("Frühere Fassung", vec![])],
    );
    let failed = document("kaputt.md", DocumentFormat::Markdown, Vec::new());
    let waiting = document("neu.md", DocumentFormat::Markdown, Vec::new());
    let record = |d: &kb_core::Document, status| DocumentRecord {
        id: d.source.document_id.clone(),
        path: d.source.path.clone(),
        format: d.format,
        title: None,
        content_hash: None,
        size_bytes: None,
        modified_at: None,
        status,
    };
    let indexed = DocumentStatus::Indexed { chunks: 1 };
    kit.store.set_listing(
        vec![
            record(&long, indexed.clone()),
            record(&huge, indexed.clone()),
            record(&old, DocumentStatus::Queued),
            record(
                &failed,
                DocumentStatus::Failed {
                    kind: ErrorKind::Parse,
                    message: "parser error".into(),
                },
            ),
            record(&waiting, DocumentStatus::Queued),
        ],
        vec![long.clone(), huge, old],
    );
    let (mut client, _task) = connect(&kit.server);
    let read = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-lang"}),
        )
        .await;
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    // 99 whole elements fit (99 * 10,000 + 98 * 2 characters), the 100th does not.
    let trailer = "\n\n<!-- truncated: continue with get_document, start_element 99 -->";
    assert!(text.ends_with(trailer), "{}", &text[text.len() - 100..]);
    let body = &text[..text.len() - trailer.len()];
    assert!(body.chars().count() <= 1_000_000);
    assert!(body.ends_with(&piece(98)));
    let next = checked_tool(
        &mut client,
        "get_document",
        json!({"document_id": "doc-lang", "start_element": 99, "max_chars": 1000}),
    )
    .await;
    assert!(
        next["structuredContent"]["text"]
            .as_str()
            .unwrap()
            .starts_with(&piece(99))
    );
    let read = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-riesig"}),
        )
        .await;
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(text.starts_with(&"y".repeat(1_200_000)));
    assert!(text.ends_with("start_element 1 -->"));
    let read = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-alt"}),
        )
        .await;
    assert_eq!(read["result"]["contents"][0]["text"], "Frühere Fassung");

    for id in ["doc-unbekannt", "doc-kaputt", "doc-neu"] {
        let uri = format!("ragoxide://document/{id}");
        let legacy = client.request("resources/read", json!({"uri": uri})).await;
        assert_eq!(legacy["error"]["code"], -32002, "{id}");
        let modern_answer = client
            .request("resources/read", modern(json!({"uri": uri})))
            .await;
        assert_eq!(modern_answer["error"]["code"], -32602, "{id}");
    }
    for uri in [
        "https://example.invalid/doc-lang",
        "ragoxide://chunk/doc-lang#0",
        "ragoxide://document/",
        "ragoxide://document/doc-lang?x=1",
        "ragoxide://document/doc-lang#frag",
        "ragoxide://document/doc-lang/mehr",
        "ragoxide://document/doc%2",
        "ragoxide://document/doc%FF",
    ] {
        let answer = client.request("resources/read", json!({"uri": uri})).await;
        assert_eq!(answer["error"]["code"], -32602, "{uri}");
    }
    let answer = client.request("resources/read", json!({})).await;
    assert_eq!(answer["error"]["code"], -32602);

    kit.store
        .fail(Reads::Library, Some((ErrorKind::Store, "database locked")));
    let answer = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-lang"}),
        )
        .await;
    assert_eq!(answer["error"]["code"], -32603);
    assert_eq!(answer["error"]["data"]["kind"], "store");
    assert_eq!(
        answer["error"]["data"]["message"],
        "store error: database locked"
    );
}

/// Own documents for the link checks: `name -> texts of its elements`.
fn library(texts: &[(&str, &[&str])]) -> BTreeMap<String, kb_core::Document> {
    texts
        .iter()
        .map(|(name, elements)| {
            (
                (*name).to_owned(),
                document(
                    name,
                    DocumentFormat::Markdown,
                    elements.iter().map(|t| text_element(t, vec![])).collect(),
                ),
            )
        })
        .collect()
}

fn open_config() -> PipelineConfig {
    PipelineConfig {
        min_relevance: 0.0,
        min_similarity: -1.0,
        ..PipelineConfig::default()
    }
}

#[tokio::test]
async fn j51_resource_links_once_per_document() {
    let documents = library(&[
        (
            "eins.md",
            &[
                "Kalibrierung Messschieber erster Teil",
                "Kalibrierung Messschieber zweiter Teil",
            ],
        ),
        ("zwei.md", &["Kalibrierung Messschieber in zwei"]),
        ("drei.md", &["Kalibrierung Messschieber in drei"]),
    ]);
    let kit = Options::new()
        .documents(documents)
        .config(open_config())
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    let result = checked_tool(
        &mut client,
        "search",
        json!({"query": "Kalibrierung Messschieber", "limit": 4}),
    )
    .await;
    let hits = result["structuredContent"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 4);
    let mut first_seen: Vec<(String, String)> = Vec::new();
    for hit in hits {
        let pair = (
            hit["resource_uri"].as_str().unwrap().to_owned(),
            hit["file_name"].as_str().unwrap().to_owned(),
        );
        if !first_seen.contains(&pair) {
            first_seen.push(pair);
        }
    }
    let found = links(&result);
    assert_eq!(found.len(), 3);
    for (link, (uri, name)) in found.iter().zip(&first_seen) {
        assert_eq!(
            *link,
            json!({"type": "resource_link", "uri": uri, "name": name, "mimeType": "text/markdown"})
        );
        let read = client.request("resources/read", json!({"uri": uri})).await;
        assert!(read.get("result").is_some());
    }
    assert!(!text(&result).contains("ragoxide://"));
    let content = result["content"].as_array().unwrap();
    assert_eq!(content.len(), 4);

    // Without hits no link; get_document and list_documents have none but a resource_uri.
    kit.index.hide(true);
    let result = checked_tool(&mut client, "search", json!({"query": "nichts"})).await;
    assert!(links(&result).is_empty());
    kit.index.hide(false);
    for (tool, arguments) in [
        ("get_document", json!({"document_id": "doc-eins"})),
        ("list_documents", json!({})),
    ] {
        let result = checked_tool(&mut client, tool, arguments).await;
        assert!(links(&result).is_empty());
        assert!(
            result["structuredContent"]
                .to_string()
                .contains("resource_uri")
        );
    }
}

#[tokio::test]
async fn j51_links_of_answers() {
    let documents = library(&[
        (
            "eins.md",
            &[
                "Kalibrierung Messschieber erster Teil",
                "Kalibrierung Messschieber zweiter Teil",
            ],
        ),
        ("zwei.md", &["Kalibrierung Messschieber in zwei"]),
    ]);
    let reply = "Erstens [1] und zweitens [2] und drittens [3] und mehr Text danach.";
    for (generator, error) in [
        (Arc::new(MockGenerator::new(reply)), false),
        (Arc::new(MockGenerator::failing_after(reply, 8)), true),
    ] {
        let kit = Options::new()
            .documents(documents.clone())
            .config(open_config())
            .generator(generator)
            .build()
            .await;
        let (mut client, _task) = connect(&kit.server);
        let result = checked_tool(
            &mut client,
            "ask",
            json!({"question": "Kalibrierung Messschieber"}),
        )
        .await;
        assert_eq!(result["isError"], error);
        let citations = result["structuredContent"]["citations"].as_array().unwrap();
        assert_eq!(citations.len(), 3);
        let found = links(&result);
        assert_eq!(found.len(), 2);
        let mut uris: Vec<&str> = Vec::new();
        for citation in citations {
            let uri = citation["resource_uri"].as_str().unwrap();
            if !uris.contains(&uri) {
                uris.push(uri);
            }
        }
        let linked: Vec<&str> = found.iter().map(|l| l["uri"].as_str().unwrap()).collect();
        assert_eq!(linked, uris);
        for link in &found {
            let read = client
                .request("resources/read", json!({"uri": link["uri"]}))
                .await;
            assert!(read.get("result").is_some());
        }
        assert!(!text(&result).contains("ragoxide://"));
    }
    // No sources and an error without citations: no links.
    let kit = Options::new().empty().build().await;
    let (mut client, _task) = connect(&kit.server);
    let result = checked_tool(&mut client, "ask", json!({"question": "Wie oft?"})).await;
    assert_eq!(result["structuredContent"]["no_sources"], true);
    assert!(links(&result).is_empty());
    kit.index.fail(Some((ErrorKind::Index, "kaputt")));
    let result = checked_tool(&mut client, "ask", json!({"question": "Wie oft?"})).await;
    assert_eq!(result["isError"], true);
    assert!(links(&result).is_empty());
    let result = checked_tool(&mut client, "search", json!({"query": "Wie oft?"})).await;
    assert_eq!(result["isError"], true);
    assert!(links(&result).is_empty());
}
