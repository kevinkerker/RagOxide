//! No call blocks the executor (J04): the server runs on a runtime with one thread of
//! its own, next to a task that takes a time stamp every millisecond; the client runs
//! on another runtime and is connected in memory.
//!
//! The test measures the load of other processes meanwhile (ADR 0293, as ADR 0258): up
//! to 50 % the limit of 50 ms holds; above, it checks only that all three answers are
//! complete and right and says in its output that the time check was left out, with
//! the measured load.

mod common;
#[path = "common/load.rs"]
mod load_check;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::*;
use kb_core::{
    DocumentFormat, DocumentId, DocumentRecord, DocumentStatus, Element, ElementKind,
    PipelineConfig,
};
use serde_json::json;

/// Eight documents with one chunk of 100,000 characters each.
fn big_library() -> BTreeMap<String, kb_core::Document> {
    (1..=8)
        .map(|i| {
            let name = format!("gross-{i}.md");
            let text = format!("Kalibrierung{i}{}", "x".repeat(100_000 - 13));
            (
                name.clone(),
                document(
                    &name,
                    DocumentFormat::Markdown,
                    vec![text_element(&text, vec![])],
                ),
            )
        })
        .collect()
}

/// A reply of about 1 MB citing all eight sources.
fn big_reply() -> String {
    let mut reply = String::from("[1] [2] [3] [4] [5] [6] [7] [8] ");
    while reply.len() < 1_000_000 {
        reply.push_str("Wort Prüfung Gerät ");
    }
    reply
}

#[test]
fn j04_no_call_blocks_the_executor() {
    let server_runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let kit = server_runtime.block_on(async {
        let config = PipelineConfig {
            min_relevance: 0.0,
            min_similarity: -1.0,
            ..PipelineConfig::default()
        };
        let kit = Options::new()
            .documents(big_library())
            .config(config)
            .generator(Arc::new(BigGenerator { reply: big_reply() }))
            .build()
            .await;
        // The store lists 100,000 documents; one of them has 100,000 elements.
        let mut records: Vec<DocumentRecord> = (0..100_000)
            .map(|i| DocumentRecord {
                id: DocumentId::new(format!("doc-{i:06}")),
                path: Path::new(FOLDER).join(format!("datei-{i:06}.md")),
                format: DocumentFormat::Markdown,
                title: None,
                content_hash: None,
                size_bytes: None,
                modified_at: None,
                status: DocumentStatus::Indexed { chunks: 1 },
            })
            .collect();
        let elements: Vec<Element> = (0..100_000)
            .map(|i| Element {
                kind: ElementKind::Text,
                text: format!("Absatz {i} mit etwas Text"),
                anchors: Vec::new(),
            })
            .collect();
        let long = document("lang.md", DocumentFormat::Markdown, elements);
        records.push(DocumentRecord {
            id: long.source.document_id.clone(),
            path: long.source.path.clone(),
            format: DocumentFormat::Markdown,
            title: None,
            content_hash: None,
            size_bytes: None,
            modified_at: None,
            status: DocumentStatus::Indexed { chunks: 1 },
        });
        kit.store.set_listing(records, vec![long]);
        kit
    });
    let (client_end, server_end) = tokio::io::duplex(1 << 22);
    let stop = Arc::new(AtomicBool::new(false));
    let max_gap = Arc::new(AtomicU64::new(0));
    let ticks = Arc::new(AtomicU64::new(0));
    let server = kit.server.clone();
    let (stop_s, gap_s, ticks_s) = (Arc::clone(&stop), Arc::clone(&max_gap), Arc::clone(&ticks));
    let server_thread = std::thread::spawn(move || {
        server_runtime.block_on(async move {
            let ticker = tokio::spawn(async move {
                let mut last = Instant::now();
                let mut interval = tokio::time::interval(Duration::from_millis(1));
                while !stop_s.load(Ordering::SeqCst) {
                    interval.tick().await;
                    let now = Instant::now();
                    let gap = now.duration_since(last).as_micros() as u64;
                    gap_s.fetch_max(gap, Ordering::SeqCst);
                    ticks_s.fetch_add(1, Ordering::SeqCst);
                    last = now;
                }
            });
            let (read, write) = tokio::io::split(server_end);
            server.serve_connection(read, write).await.unwrap();
            ticker.await.unwrap();
        });
    });
    let client_runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let mut checks = load_check::TimeChecks::start("J04");
    let rounds = client_runtime.block_on(async {
        let (read, write) = tokio::io::split(client_end);
        let mut client = Client::new(read, write);
        // Warm up, then each request alone (for the report), then all at once.
        client.request("tools/list", json!({})).await;
        for (name, arguments) in [
            ("ask", json!({"question": "Kalibrierung"})),
            (
                "get_document",
                json!({"document_id": "doc-lang", "max_chars": 100000}),
            ),
            ("list_documents", json!({"offset": 0, "limit": 1000})),
        ] {
            tokio::time::sleep(Duration::from_millis(50)).await;
            max_gap.store(0, Ordering::SeqCst);
            let started = Instant::now();
            client.tool(name, arguments).await;
            eprintln!(
                "J04 {name} alone: {:?}, longest gap {:?}",
                started.elapsed(),
                Duration::from_micros(max_gap.load(Ordering::SeqCst))
            );
        }
        // All three at once, up to three rounds: a round counts when no gap exceeds
        // 50 ms. A gap the scheduler of the system causes under load of other
        // processes is not one of the executor, while a blocking call shows in every
        // round. Every round checks the answers.
        let mut rounds = Vec::new();
        for _ in 0..3 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            max_gap.store(0, Ordering::SeqCst);
            let started = Instant::now();
            all_three(&mut client).await;
            let gap = Duration::from_micros(max_gap.load(Ordering::SeqCst));
            rounds.push((started.elapsed(), gap));
            if gap <= Duration::from_millis(50) {
                break;
            }
        }
        client.close().await;
        rounds
    });
    stop.store(true, Ordering::SeqCst);
    server_thread.join().unwrap();
    for (took, gap) in &rounds {
        eprintln!("J04: three requests answered in {took:?}, longest gap between ticks {gap:?}");
    }
    eprintln!("J04: {} ticks", ticks.load(Ordering::SeqCst));
    let best = rounds.iter().map(|(_, gap)| *gap).min().unwrap();
    checks.record(
        &format!("longest gap between ticks, best of {} rounds", rounds.len()),
        best,
        Duration::from_millis(50),
    );
    checks.finish();
}

/// Starts `ask`, `get_document` and `list_documents` at once and checks their answers.
async fn all_three(client: &mut Client) {
    let ask = client
        .start(
            "tools/call",
            json!({"name": "ask", "arguments": {"question": "Kalibrierung"}}),
        )
        .await;
    let get = client
        .start(
            "tools/call",
            json!({"name": "get_document", "arguments": {"document_id": "doc-lang", "max_chars": 100000}}),
        )
        .await;
    let list = client
        .start(
            "tools/call",
            json!({"name": "list_documents", "arguments": {"offset": 0, "limit": 1000}}),
        )
        .await;
    let answer = client.wait(&ask).await;
    let result = &answer["result"]["structuredContent"];
    assert_eq!(
        result["outcome"], "complete",
        "{}",
        answer["result"]["content"][0]
    );
    assert!(result["answer"].as_str().unwrap().len() >= 1_000_000);
    assert_eq!(result["citations"].as_array().unwrap().len(), 8);
    for citation in result["citations"].as_array().unwrap() {
        assert_eq!(citation["text"].as_str().unwrap().chars().count(), 100_000);
    }
    let answer = client.wait(&get).await;
    let text = answer["result"]["structuredContent"]["text"]
        .as_str()
        .unwrap();
    assert!(text.chars().count() <= 100_000 && text.chars().count() > 90_000);
    let answer = client.wait(&list).await;
    assert_eq!(answer["result"]["structuredContent"]["total"], 100_001);
}
