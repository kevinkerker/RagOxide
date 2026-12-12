//! The tool `search` (J08 to J10).

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use futures::StreamExt;
use kb_core::mock::{Gate, GatedGenerator, MockGenerator};
use kb_core::{
    AnswerLevel, AnswerPhase, CancellationToken, ChatId, DocumentId, SearchMode, SearchRequest,
};
use serde_json::{Value, json};

const QUERY: &str = "Prüfplan Messmittel";

fn assert_hits_match(hits: &Value, expected: &[kb_core::SearchHit]) {
    let hits = hits.as_array().expect("hits is a list");
    assert_eq!(hits.len(), expected.len());
    for (i, (hit, want)) in hits.iter().zip(expected).enumerate() {
        let chunk = &want.chunk;
        assert_eq!(hit["rank"], i + 1);
        assert_eq!(hit["document_id"], chunk.document_id().as_str());
        assert_eq!(
            hit["resource_uri"],
            kb_mcp::document_uri(chunk.document_id().as_str())
        );
        assert_eq!(hit["chunk_id"], chunk.id.as_str());
        assert_eq!(hit["file_name"], chunk.provenance.source.name);
        assert_eq!(hit["heading_path"], json!(chunk.provenance.heading_path));
        assert_eq!(
            hit["anchors"],
            serde_json::to_value(&chunk.provenance.anchors).unwrap()
        );
        assert_eq!(hit["text"], chunk.text);
        assert_eq!(
            hit["rerank_score"],
            serde_json::to_value(want.rerank_score).unwrap()
        );
        assert_eq!(
            hit["vector_score"],
            serde_json::to_value(want.vector_score).unwrap()
        );
    }
}

#[tokio::test]
async fn j08_hits_equal_the_facade() {
    for reranker in [true, false] {
        let options = if reranker {
            Options::new()
        } else {
            Options::new().without_reranker()
        };
        let kit = options.build().await;
        let (mut client, _task) = connect(&kit.server);
        let result = checked_tool(&mut client, "search", json!({"query": QUERY, "limit": 3})).await;
        assert_eq!(result["isError"], false);
        let searches = kit.answerer.searches();
        assert_eq!(searches.len(), 1);
        assert_eq!(searches[0].text, QUERY);
        assert_eq!(searches[0].limit, 3);
        assert_eq!(searches[0].mode, SearchMode::Hybrid);
        assert_eq!(searches[0].documents, None);
        let expected = kit
            .kb
            .search(&SearchRequest::new(QUERY, 3), CancellationToken::new())
            .await
            .unwrap();
        assert!(!expected.is_empty());
        assert_hits_match(&result["structuredContent"]["hits"], &expected);
        let hits = result["structuredContent"]["hits"].as_array().unwrap();
        if reranker {
            assert!(hits.iter().all(|h| h["rerank_score"].is_number()));
        } else {
            assert!(hits.iter().all(|h| h["rerank_score"].is_null()));
        }
        // Umlauts and table Markdown come character for character.
        let all = kit
            .kb
            .search(
                &SearchRequest::new("Budget Q1 Travel", 20),
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let result = checked_tool(
            &mut client,
            "search",
            json!({"query": "Budget Q1 Travel", "limit": 20}),
        )
        .await;
        assert_hits_match(&result["structuredContent"]["hits"], &all);
        assert!(all.iter().any(|h| h.chunk.text.contains("| --- |")));
    }
}

#[tokio::test]
async fn j08_untrimmed_query_default_limit_and_filters() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let untrimmed = "  Prüfplan Messmittel \t";
    checked_tool(&mut client, "search", json!({"query": untrimmed})).await;
    let searches = kit.answerer.searches();
    assert_eq!(searches[0].text, untrimmed);
    assert_eq!(searches[0].limit, 8);

    let ids = ["doc-pruefordnung", "doc-notizen"];
    let result = checked_tool(
        &mut client,
        "search",
        json!({"query": QUERY, "document_ids": ids}),
    )
    .await;
    let searches = kit.answerer.searches();
    assert_eq!(
        searches[1].documents,
        Some(ids.iter().map(|i| DocumentId::new(*i)).collect())
    );
    for hit in result["structuredContent"]["hits"].as_array().unwrap() {
        assert!(ids.contains(&hit["document_id"].as_str().unwrap()));
    }

    let result = checked_tool(
        &mut client,
        "search",
        json!({"query": QUERY, "document_ids": []}),
    )
    .await;
    assert_eq!(result["isError"], false);
    assert_eq!(result["structuredContent"]["hits"], json!([]));
    assert_eq!(kit.answerer.searches()[2].documents, Some(Vec::new()));

    let empty = Options::new().empty().build().await;
    let (mut client, _task) = connect(&empty.server);
    let result = checked_tool(&mut client, "search", json!({"query": QUERY})).await;
    assert_eq!(result["isError"], false);
    assert_eq!(result["structuredContent"]["hits"], json!([]));
    assert!(links(&result).is_empty());
}

#[tokio::test]
async fn j09_invalid_input_never_reaches_the_facade() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let too_many: Vec<String> = (0..10_001).map(|i| format!("doc-{i}")).collect();
    for arguments in [
        json!({}),
        json!({"query": ""}),
        json!({"query": "   \t\n"}),
        json!({"query": QUERY, "limit": 0}),
        json!({"query": QUERY, "limit": 21}),
        json!({"query": QUERY, "limit": -1}),
        json!({"query": QUERY, "limit": 2.5}),
        json!({"query": QUERY, "limit": "3"}),
        json!({"query": QUERY, "document_ids": "doc-notizen"}),
        json!({"query": QUERY, "document_ids": [1, 2]}),
        json!({"query": QUERY, "document_ids": too_many}),
        json!({"query": QUERY, "unknown": true}),
    ] {
        let result = checked_tool(&mut client, "search", arguments.clone()).await;
        assert_eq!(error_kind(&result), "invalid_input", "{arguments}");
        assert!(text(&result).starts_with("invalid_input: "));
    }
    assert_eq!(kit.answerer.calls(), 0);
}

#[tokio::test]
async fn j10_search_does_not_wait_for_the_queue() {
    let gate = Gate::new();
    let generator = Arc::new(GatedGenerator::stalling(
        Arc::new(MockGenerator::new(REPLY)),
        gate.clone(),
    ));
    let kit = Options::new().generator(generator).build().await;
    // A question of the app holds the turn.
    let mut app = kit
        .kb
        .ask(
            "Wie oft wird ein Gerät geprüft?",
            Some(&ChatId::new("app-chat")),
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let reader = tokio::spawn(async move { while app.next().await.is_some() {} });
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let (mut client, _task) = connect(&kit.server);
    let started = Instant::now();
    let result = checked_tool(&mut client, "search", json!({"query": QUERY})).await;
    let took = started.elapsed();
    assert_eq!(result["isError"], false);
    assert!(took < Duration::from_secs(1), "search took {took:?}");
    assert!(!gate.is_open());
    gate.open();
    reader.await.unwrap();
}
