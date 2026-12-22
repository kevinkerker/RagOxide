//! The tool `ask` (J11, J12, J14, J15, J26, J27, J29, J30).

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use futures::StreamExt;
use kb_core::mock::{Gate, GatedGenerator, MockAnswerer, MockGenerator, answer_order_violation};
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerOutcome, AnswerPhase, CancellationToken, ChatId, ErrorKind,
    PipelineConfig, UiLanguage,
};
use serde_json::{Value, json};

const QUESTION: &str = "  Wie oft wird ein Gerät geprüft? ";

/// Checks the citations of a result against the `Done` answer.
fn assert_citations(result: &Value, answer: &kb_core::Answer, language: UiLanguage) {
    let citations = result["structuredContent"]["citations"].as_array().unwrap();
    assert_eq!(citations.len(), answer.citations.len());
    for (item, citation) in citations.iter().zip(&answer.citations) {
        let chunk = &citation.chunk;
        assert_eq!(item["number"], citation.number);
        assert_eq!(item["document_id"], chunk.document_id().as_str());
        assert_eq!(
            item["resource_uri"],
            kb_mcp::document_uri(chunk.document_id().as_str())
        );
        assert_eq!(item["chunk_id"], chunk.id.as_str());
        assert_eq!(item["file_name"], chunk.provenance.source.name);
        assert_eq!(item["heading_path"], json!(chunk.provenance.heading_path));
        assert_eq!(
            item["location"],
            kb_mcp::location(&chunk.provenance.anchors, language)
        );
        assert_eq!(
            item["anchors"],
            serde_json::to_value(&chunk.provenance.anchors).unwrap()
        );
        assert_eq!(item["text"], chunk.text);
    }
}

#[tokio::test]
async fn j11_level_from_the_argument_never_from_the_settings() {
    for (saved, argument, expected) in [
        (AnswerLevel::Thorough, None, AnswerLevel::Fast),
        (AnswerLevel::Thorough, Some("fast"), AnswerLevel::Fast),
        (AnswerLevel::Fast, Some("balanced"), AnswerLevel::Balanced),
        (AnswerLevel::Fast, Some("thorough"), AnswerLevel::Thorough),
    ] {
        let generator = Arc::new(MockGenerator::new(REPLY));
        let kit = Options::new()
            .level(saved)
            .generator(generator.clone())
            .build()
            .await;
        let (mut client, _task) = connect(&kit.server);
        let mut arguments = json!({"question": QUESTION});
        if let Some(level) = argument {
            arguments["level"] = json!(level);
        }
        let result = checked_tool(&mut client, "ask", arguments).await;
        let asks = kit.answerer.asks();
        assert_eq!(asks.len(), 1);
        assert_eq!(
            asks[0],
            AskCall {
                question: QUESTION.into(),
                history: 0,
                level: expected,
                language: UiLanguage::German,
            }
        );
        assert!(generator.counted().iter().all(|l| *l == expected));
        assert!(!generator.requests().is_empty());
        assert!(generator.requests().iter().all(|r| r.level == expected));
        let answer = kit.answerer.done(0).await;
        let structured = &result["structuredContent"];
        assert_eq!(result["isError"], false);
        assert_eq!(structured["answer"], answer.text);
        assert_eq!(structured["no_sources"], answer.no_sources);
        assert_eq!(
            structured["level"],
            serde_json::to_value(answer.level).unwrap()
        );
        assert_eq!(structured["level"], serde_json::to_value(expected).unwrap());
        assert_eq!(structured["outcome"], "complete");
        assert_eq!(structured["error"], Value::Null);
        assert!(!answer.citations.is_empty());
        assert_citations(&result, &answer, UiLanguage::German);
        assert_eq!(answer_order_violation(&kit.answerer.events(0), false), None);
    }
}

#[tokio::test]
async fn j11_invalid_levels() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    for level in [
        json!("Fast"),
        json!("fastest"),
        json!(""),
        Value::Null,
        json!(1),
        json!(true),
    ] {
        let result = checked_tool(
            &mut client,
            "ask",
            json!({"question": QUESTION, "level": level}),
        )
        .await;
        assert_eq!(error_kind(&result), "invalid_input", "{level}");
    }
    for arguments in [
        json!({}),
        json!({"question": ""}),
        json!({"question": " \n "}),
        json!({"question": 3}),
        json!({"question": QUESTION, "chat": "x"}),
    ] {
        let result = checked_tool(&mut client, "ask", arguments).await;
        assert_eq!(error_kind(&result), "invalid_input");
    }
    assert_eq!(kit.answerer.calls(), 0);
}

#[tokio::test]
async fn j12_citations_keep_the_numbers_of_the_contract() {
    for language in [UiLanguage::German, UiLanguage::English] {
        let config = PipelineConfig {
            min_relevance: 0.0,
            min_similarity: -1.0,
            ..PipelineConfig::default()
        };
        let kit = Options::new()
            .config(config)
            .language(language)
            .generator(Arc::new(MockGenerator::new(
                "Erstens gilt dies [2]. Zweitens gilt das [5].",
            )))
            .build()
            .await;
        let (mut client, _task) = connect(&kit.server);
        let result = checked_tool(&mut client, "ask", json!({"question": QUESTION})).await;
        let answer = kit.answerer.done(0).await;
        let sources = kit
            .answerer
            .events(0)
            .into_iter()
            .find_map(|e| match e {
                AnswerEvent::Sources { hits } => Some(hits),
                _ => None,
            })
            .unwrap();
        assert!(sources.len() >= 5);
        let numbers: Vec<u32> = answer.citations.iter().map(|c| c.number).collect();
        assert_eq!(numbers, [2, 5]);
        let structured = &result["structuredContent"];
        let got: Vec<u64> = structured["citations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["number"].as_u64().unwrap())
            .collect();
        assert_eq!(got, [2, 5]);
        assert_eq!(
            structured["citations"][0]["chunk_id"],
            sources[1].chunk.id.as_str()
        );
        assert_eq!(
            structured["citations"][1]["chunk_id"],
            sources[4].chunk.id.as_str()
        );
        assert_citations(&result, &answer, language);
        // Text content after ADR 0211: answer, blank line, heading, one line per citation.
        let heading = match language {
            UiLanguage::German => "Quellen:",
            UiLanguage::English => "Sources:",
        };
        let mut expected = format!("{}\n\n{heading}", answer.text);
        for citation in &answer.citations {
            let p = &citation.chunk.provenance;
            expected.push_str(&format!(
                "\n[{}] {}, {}",
                citation.number,
                p.source.name,
                kb_mcp::location(&p.anchors, language)
            ));
            if !p.heading_path.is_empty() {
                expected.push_str(&format!(" \u{2013} {}", p.heading_path.join(" > ")));
            }
        }
        assert_eq!(text(&result), expected);
        assert!(text(&result).contains("[2]") && text(&result).contains("[5]"));
        // Every marker has one citation and the other way round.
        for n in 1..=8 {
            let marker = format!("[{n}]");
            assert_eq!(
                answer.text.contains(&marker),
                numbers.contains(&n),
                "{marker}"
            );
        }
        // After the text only resource links follow.
        let content = result["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "text");
        assert!(content[1..].iter().all(|c| c["type"] == "resource_link"));
    }
}

#[tokio::test]
async fn j14_no_sources() {
    for (language, hint) in [
        (UiLanguage::German, MockAnswerer::NO_SOURCES_DE),
        (UiLanguage::English, MockAnswerer::NO_SOURCES_EN),
    ] {
        let kit = Options::new().empty().language(language).build().await;
        let (mut client, _task) = connect(&kit.server);
        let result = checked_tool(&mut client, "ask", json!({"question": QUESTION})).await;
        let structured = &result["structuredContent"];
        assert_eq!(result["isError"], false);
        assert_eq!(structured["no_sources"], true);
        assert_eq!(structured["answer"], hint);
        assert_eq!(structured["citations"], json!([]));
        assert_eq!(text(&result), hint);
        assert!(links(&result).is_empty());
    }
}

#[tokio::test]
async fn j15_nothing_is_stored_or_changed() {
    for (saved, levels) in [
        (AnswerLevel::Thorough, vec![None, Some("fast")]),
        (AnswerLevel::Fast, vec![Some("thorough")]),
    ] {
        let kit = Options::new().level(saved).build().await;
        // A chat of the app exists before the connection.
        let mut app = kit
            .kb
            .ask(
                "Frage der App",
                Some(&ChatId::new("app")),
                AnswerLevel::Fast,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        while app.next().await.is_some() {}
        let chats = kit.kb.store().chats().await.unwrap();
        let settings = kit.kb.store().settings().await.unwrap();
        let writes = kit.store.writes();
        let asks_before = kit.answerer.asks().len();
        let (mut client, _task) = connect(&kit.server);
        for level in levels {
            let mut arguments = json!({"question": QUESTION});
            if let Some(level) = level {
                arguments["level"] = json!(level);
            }
            // Successful.
            let result = checked_tool(&mut client, "ask", arguments.clone()).await;
            assert_eq!(result["structuredContent"]["outcome"], "complete");
            // Cancelled.
            let gate = Gate::new();
            kit.embedder.gate(Some(gate.clone()));
            let n = kit.answerer.asks().len();
            let id = client
                .start(
                    "tools/call",
                    json!({"name": "ask", "arguments": arguments.clone()}),
                )
                .await;
            kit.answerer.asked(n + 1).await;
            client.cancel(&id).await;
            let answer = kit.answerer.done(n).await;
            assert_eq!(answer.outcome, AnswerOutcome::Cancelled);
            kit.embedder.gate(None);
            gate.open();
            // Failed.
            kit.index.fail(Some((ErrorKind::Index, "index broken")));
            let result = checked_tool(&mut client, "ask", arguments.clone()).await;
            assert_eq!(result["structuredContent"]["outcome"], "failed");
            kit.index.fail(None);
            // Without sources.
            kit.index.hide(true);
            let result = checked_tool(&mut client, "ask", arguments.clone()).await;
            assert_eq!(result["structuredContent"]["no_sources"], true);
            kit.index.hide(false);
        }
        assert_eq!(kit.kb.store().chats().await.unwrap(), chats);
        assert_eq!(kit.kb.store().settings().await.unwrap(), settings);
        assert_eq!(kit.store.writes(), writes);
        let asks = kit.answerer.asks();
        assert!(asks.len() > asks_before);
        assert!(asks[asks_before..].iter().all(|a| a.history == 0));
    }
}

/// The messages of the progress notifications for `token`.
fn progress_messages(client: &Client, token: &Value) -> Vec<(u64, String)> {
    client
        .notifications
        .iter()
        .filter(|n| {
            n["method"] == "notifications/progress" && n["params"]["progressToken"] == *token
        })
        .map(|n| {
            (
                n["params"]["progress"].as_u64().unwrap(),
                n["params"]["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn phase_names(messages: &[(u64, String)]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (_, message) in messages {
        let name = message.split(' ').next().unwrap().to_owned();
        if names.last() != Some(&name) {
            names.push(name);
        }
    }
    names
}

fn assert_increasing(messages: &[(u64, String)]) {
    for pair in messages.windows(2) {
        assert!(
            pair[0].0 < pair[1].0,
            "progress not increasing: {messages:?}"
        );
    }
}

#[tokio::test]
async fn j26_progress_follows_the_phases() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let token = json!("p-1");
    let id = client
        .start(
            "tools/call",
            json!({"name": "ask", "arguments": {"question": QUESTION}, "_meta": {"progressToken": token}}),
        )
        .await;
    let answer = client.wait(&id).await;
    assert_eq!(answer["result"]["isError"], false);
    let messages = progress_messages(&client, &token);
    assert_increasing(&messages);
    assert_eq!(
        phase_names(&messages),
        ["searching", "starting_model", "reading_sources", "writing"]
    );
    let reading: Vec<&String> = messages
        .iter()
        .map(|(_, m)| m)
        .filter(|m| m.starts_with("reading_sources"))
        .collect();
    assert_eq!(reading.len(), 2);
    assert!(reading.iter().all(|m| m.contains('/')));
    // None after the answer.
    assert!(
        client
            .about(&token, Duration::from_millis(300))
            .await
            .is_empty()
    );

    // Without a token no progress at all; other tools and resources report none.
    let before = client.notifications.len();
    checked_tool(&mut client, "ask", json!({"question": QUESTION})).await;
    for (method, params) in [
        (
            "tools/call",
            json!({"name": "search", "arguments": {"query": "Prüfplan"}, "_meta": {"progressToken": "s"}}),
        ),
        (
            "tools/call",
            json!({"name": "list_documents", "arguments": {}, "_meta": {"progressToken": "l"}}),
        ),
        (
            "tools/call",
            json!({"name": "get_document", "arguments": {"document_id": "doc-notizen"}, "_meta": {"progressToken": "g"}}),
        ),
        ("resources/list", json!({"_meta": {"progressToken": "r"}})),
        (
            "resources/read",
            json!({"uri": "ragoxide://document/doc-notizen", "_meta": {"progressToken": "rr"}}),
        ),
    ] {
        let answer = client.request(method, params).await;
        assert!(answer.get("result").is_some());
    }
    assert!(client.next(Duration::from_millis(200)).await.is_none());
    assert_eq!(client.notifications.len(), before);
}

#[tokio::test]
async fn j26_progress_after_a_wait_and_with_thorough() {
    let gate = Gate::new();
    let generator = Arc::new(GatedGenerator::loading(
        Arc::new(MockGenerator::new(REPLY)),
        gate.clone(),
    ));
    let kit = Options::new().generator(generator).build().await;
    // The app holds the turn while its model loads.
    let mut app = kit
        .kb
        .ask(
            "Frage der App",
            None,
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let reader = tokio::spawn(async move { while app.next().await.is_some() {} });
    kit.answerer.phase(0, AnswerPhase::StartingModel).await;
    let (mut client, _task) = connect(&kit.server);
    let token = json!(42);
    let id = client
        .start(
            "tools/call",
            json!({"name": "ask", "arguments": {"question": QUESTION, "level": "thorough"}, "_meta": {"progressToken": token}}),
        )
        .await;
    let first = client.next(WAIT).await.unwrap();
    assert_eq!(first["params"]["message"], "waiting");
    gate.open();
    let answer = client.wait(&id).await;
    assert_eq!(answer["result"]["structuredContent"]["level"], "thorough");
    reader.await.unwrap();
    let messages = progress_messages(&client, &token);
    assert_increasing(&messages);
    assert_eq!(
        phase_names(&messages),
        [
            "waiting",
            "searching",
            "starting_model",
            "reading_sources",
            "writing"
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn j27_no_own_time_limit() {
    let generator = Arc::new(SlowGenerator {
        inner: Arc::new(MockGenerator::new(REPLY)),
        delay: Duration::from_secs(15 * 60),
    });
    let kit = Options::new().generator(generator).build().await;
    let (mut client, _task) = connect(&kit.server);
    let started = tokio::time::Instant::now();
    let id = client
        .start(
            "tools/call",
            json!({"name": "ask", "arguments": {"question": QUESTION}}),
        )
        .await;
    let mut answer = None;
    while answer.is_none() {
        tokio::time::advance(Duration::from_secs(60)).await;
        if let Some(message) = client.next(Duration::from_millis(1)).await
            && message["id"] == id
        {
            answer = Some(message);
        }
    }
    let answer = answer.unwrap();
    assert!(started.elapsed() >= Duration::from_secs(15 * 60));
    assert_eq!(answer["result"]["isError"], false);
    assert_eq!(answer["result"]["structuredContent"]["outcome"], "complete");
}

#[tokio::test]
async fn j29_missing_model_and_level_not_offered() {
    // Fast without its model.
    let generator = Arc::new(MockGenerator::new(REPLY).without_model(AnswerLevel::Fast));
    let kit = Options::new().generator(generator.clone()).build().await;
    let chats = kit.kb.store().chats().await.unwrap();
    let (mut client, _task) = connect(&kit.server);
    let result = checked_tool(&mut client, "ask", json!({"question": QUESTION})).await;
    assert_eq!(error_kind(&result), "model_missing");
    assert_eq!(
        result["structuredContent"]["error"]["message"],
        kb_core::Error::ModelMissing("Fast".into()).to_string()
    );
    assert_eq!(
        text(&result),
        format!(
            "The answer model is not installed yet. Open RagOxide to set it up.\n\nmodel_missing: {}",
            kb_core::Error::ModelMissing("Fast".into())
        )
    );
    let asks = kit.answerer.asks();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].level, AnswerLevel::Fast);
    assert!(generator.counted().is_empty() && generator.requests().is_empty());
    assert_eq!(kit.kb.store().chats().await.unwrap(), chats);
    assert_eq!(kit.store.writes(), 0);
    let mut app = kit
        .kb
        .ask(
            "Frage der App",
            None,
            AnswerLevel::Balanced,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let first = app.next().await.unwrap().unwrap();
    assert!(!matches!(
        first,
        AnswerEvent::Status {
            phase: AnswerPhase::Waiting,
            ..
        }
    ));
    drop(app);

    // Thorough without its model; fast afterwards works.
    let generator = Arc::new(MockGenerator::new(REPLY).without_model(AnswerLevel::Thorough));
    let kit = Options::new().generator(generator.clone()).build().await;
    let (mut client, _task) = connect(&kit.server);
    let result = checked_tool(
        &mut client,
        "ask",
        json!({"question": QUESTION, "level": "thorough"}),
    )
    .await;
    assert_eq!(error_kind(&result), "model_missing");
    assert!(text(&result).starts_with(
        "The answer model for this level is not installed yet. Ask again with level \"fast\", or open RagOxide to set it up.\n\n"
    ));
    assert_eq!(kit.answerer.asks().len(), 1);
    assert!(generator.counted().is_empty());
    let result = checked_tool(&mut client, "ask", json!({"question": QUESTION})).await;
    assert_eq!(result["structuredContent"]["outcome"], "complete");
    assert_eq!(kit.answerer.asks()[1].level, AnswerLevel::Fast);

    // A tier that offers only fast.
    let generator = Arc::new(MockGenerator::new(REPLY).offering(&[AnswerLevel::Fast]));
    let kit = Options::new().generator(generator.clone()).build().await;
    let (mut client, _task) = connect(&kit.server);
    for (level, expected) in [
        ("balanced", AnswerLevel::Balanced),
        ("thorough", AnswerLevel::Thorough),
    ] {
        let result = checked_tool(
            &mut client,
            "ask",
            json!({"question": QUESTION, "level": level}),
        )
        .await;
        assert_eq!(error_kind(&result), "invalid_input");
        let message = format!("invalid input: level {expected:?} is not offered");
        assert_eq!(result["structuredContent"]["error"]["message"], message);
        assert_eq!(
            text(&result),
            format!(
                "This computer does not offer this level. Ask again with level \"fast\".\n\ninvalid_input: {message}"
            )
        );
        assert_eq!(kit.answerer.asks().last().unwrap().level, expected);
    }
    assert_eq!(kit.answerer.asks().len(), 2);
    assert!(generator.counted().is_empty() && generator.requests().is_empty());
    assert_eq!(kit.store.writes(), 0);

    // An embedder that fails with `model`.
    let kit = Options::new().build().await;
    kit.embedder
        .fail(Some((ErrorKind::Model, "embedding model broken")));
    let (mut client, _task) = connect(&kit.server);
    let result = checked_tool(&mut client, "search", json!({"query": "Prüfplan"})).await;
    assert_eq!(error_kind(&result), "model");
    let result = checked_tool(&mut client, "ask", json!({"question": QUESTION})).await;
    assert_eq!(error_kind(&result), "model");
    assert_eq!(result["structuredContent"]["outcome"], "failed");
    assert_eq!(result["structuredContent"]["answer"], "");
    let result = checked_tool(&mut client, "list_documents", json!({})).await;
    assert_eq!(result["isError"], false);
    let result = checked_tool(
        &mut client,
        "get_document",
        json!({"document_id": "doc-notizen"}),
    )
    .await;
    assert_eq!(result["isError"], false);
    let read = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-notizen"}),
        )
        .await;
    assert!(read.get("result").is_some());
}

#[tokio::test]
async fn j30_failed_answer_keeps_the_checked_text() {
    let kit = Options::new()
        .generator(Arc::new(MockGenerator::failing_after(REPLY, 3)))
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    let result = checked_tool(&mut client, "ask", json!({"question": QUESTION})).await;
    let answer = kit.answerer.done(0).await;
    let AnswerOutcome::Failed { kind, message } = &answer.outcome else {
        panic!("answer did not fail: {answer:?}");
    };
    assert_eq!(*kind, ErrorKind::Generator);
    let structured = &result["structuredContent"];
    assert_eq!(result["isError"], true);
    assert_eq!(structured["outcome"], "failed");
    assert_eq!(structured["error"]["kind"], "generator");
    assert_eq!(structured["error"]["message"], *message);
    assert_eq!(structured["answer"], answer.text);
    assert!(!answer.text.is_empty());
    assert_citations(&result, &answer, UiLanguage::German);
    assert_eq!(text(&result), format!("generator: {message}"));
}
