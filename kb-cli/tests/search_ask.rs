//! `search` and `ask` (N09, N10, N11 a to c, N16).

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use kb_cli::exit_code;
use kb_core::mock::{Gate, GatedEmbedder, GatedGenerator, MockEmbedder, MockGenerator};
use kb_core::{AnswerLevel, CancellationToken, SearchHit, SearchMode, SearchRequest, Store};

async fn seeded(options: Options) -> Parts {
    let parts = mock_kb(options);
    seed(&parts.knowledge_base).await;
    parts
}

#[tokio::test(flavor = "multi_thread")]
async fn search_output_is_the_facade_result() {
    let parts = seeded(Options::default()).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    for (args, request) in [
        (
            vec!["search", "Prüfung", "--json"],
            SearchRequest::new("Prüfung", 10),
        ),
        (
            vec![
                "search",
                "Folie Notizen",
                "--json",
                "--limit",
                "3",
                "--mode",
                "vector",
            ],
            SearchRequest {
                mode: SearchMode::Vector,
                ..SearchRequest::new("Folie Notizen", 3)
            },
        ),
        (
            vec![
                "search",
                "budget",
                "--json",
                "--mode",
                "full-text",
                "--document",
                "doc-budget",
                "--document",
                "doc-faq",
            ],
            SearchRequest {
                mode: SearchMode::FullText,
                documents: Some(vec![
                    kb_core::DocumentId::new("doc-budget"),
                    kb_core::DocumentId::new("doc-faq"),
                ]),
                ..SearchRequest::new("budget", 10)
            },
        ),
    ] {
        let ran = run(&args, &factory).await;
        assert_eq!(ran.code, exit_code::SUCCESS, "{ran:?}");
        let lines = json_lines(&ran.stdout);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["kind"], "hits");
        let hits: Vec<SearchHit> = serde_json::from_value(lines[0]["hits"].clone()).unwrap();
        let direct = parts
            .knowledge_base
            .search(&request, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(hits, direct, "{args:?}");
        // The program's request reached the answerer unchanged.
        let searches = parts.answerer.searches.lock().unwrap();
        assert_eq!(searches[searches.len() - 2], request, "{args:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn search_shows_every_anchor_variant() {
    let parts = seeded(Options::default()).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let mut seen = String::new();
    for query in ["Prüffristen", "Folie", "Budget", "Onboarding", "Wartung"] {
        let ran = run(&["search", query, "--limit", "100"], &factory).await;
        assert_eq!(ran.code, exit_code::SUCCESS);
        seen.push_str(&ran.stdout);
    }
    for expected in [
        "| page 1, page 2 |",
        "| slide 2 (notes) |",
        "| sheet Budget B3:D5 |",
        "| paragraph ",
        "| page 1 |",
    ] {
        assert!(seen.contains(expected), "{expected}\n{seen}");
    }
    assert!(
        seen.contains("Frequently Asked Questions > Opening Hours")
            || seen.contains("Onboarding Guide > First Day")
    );
    assert!(seen.contains("retrieval 0."));
}

#[tokio::test(flavor = "multi_thread")]
async fn usage_errors_never_call_the_factory() {
    for args in [
        vec!["search", ""],
        vec!["search", "   "],
        vec!["search", "x", "--limit", "0"],
        vec!["search", "x", "--limit", "101"],
        vec!["ask", ""],
        vec!["search", "x", "--mode", "sideways"],
        vec!["ingest"],
        vec!["frobnicate"],
    ] {
        let ran = run(&args, &NoFactory).await;
        assert_eq!(ran.code, exit_code::USAGE, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
    }
    // With --json the error is a JSON line too.
    let ran = run(&["search", "", "--json"], &NoFactory).await;
    let lines = json_lines(&ran.stdout);
    assert_eq!(lines.last().unwrap()["kind"], "error");
    assert_eq!(lines.last().unwrap()["category"], "invalid_input");
    let ran = run(&["search", "x", "--limit", "0", "--json"], &NoFactory).await;
    assert_eq!(ran.code, exit_code::USAGE);
    assert_eq!(json_lines(&ran.stdout).last().unwrap()["kind"], "error");
}

/// Lets every candidate through, so that each question gets several sources.
fn open_config() -> kb_core::PipelineConfig {
    kb_core::PipelineConfig {
        min_relevance: 0.0,
        min_similarity: 0.0,
        ..kb_core::PipelineConfig::default()
    }
}

fn first_word_kb(gate: &Gate, reply: &str) -> Parts {
    mock_kb(Options {
        generator: Arc::new(FirstWordGenerator {
            inner: Arc::new(MockGenerator::new(reply)),
            gate: gate.clone(),
        }),
        config: open_config(),
        ..Options::default()
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_streams_on_stderr_and_prints_the_checked_answer() {
    for terminal in [true, false] {
        let gate = Gate::new();
        let parts = first_word_kb(&gate, "Geprüft wird jährlich [1, 3] laut [9].");
        seed(&parts.knowledge_base).await;
        let factory = SharedFactory::new(parts.knowledge_base.clone());
        let (stdout, stderr) = (Buffer::default(), Buffer::default());
        let mut setup = Setup::new(&stdout, &stderr);
        setup.terminal = terminal;
        let task = tokio::spawn(async move {
            run_setup(
                &["ask", "Wie oft wird geprüft?", "--level", "balanced"],
                &factory,
                setup,
            )
            .await
        });
        let err = stderr.clone();
        assert!(wait_for(Duration::from_secs(10), || err.text().contains("[writing]")).await);
        if terminal {
            let err = stderr.clone();
            assert!(wait_for(Duration::from_secs(5), || err.text().contains("Geprüft")).await);
        } else {
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(!stderr.text().contains("Geprüft"));
        }
        assert!(stdout.text().is_empty(), "stdout before Done");
        gate.open();
        let code = task.await.unwrap();
        assert_eq!(code, exit_code::SUCCESS, "{}", stderr.text());
        let out = stdout.text();
        // Checked text: [1, 3] becomes [1][3], [9] without a source is gone.
        assert!(
            out.starts_with("Geprüft wird jährlich [1][3] laut .\n"),
            "{out}"
        );
        assert!(out.contains("\nSources:\n[1] "), "{out}");
        assert!(out.contains("\n[3] "), "{out}");
        assert!(!out.contains("[9]"));
        if terminal {
            assert!(stderr.text().contains("[1, 3]"), "raw form on stderr");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_outcomes_and_level() {
    // no_sources: fixed notice, exit code 0.
    let parts = mock_kb(Options::default());
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let ran = run(&["ask", "Wie oft wird geprüft?"], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    assert_eq!(ran.stdout, "Keine passenden Quellen gefunden.\n");

    // Failed: exit code 3 with kind and message.
    let parts = seeded(Options {
        generator: Arc::new(MockGenerator::failing_after(
            "Jedes Gerät wird geprüft [1].",
            2,
        )),
        ..Options::default()
    })
    .await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let ran = run(&["ask", "Wie oft wird geprüft?"], &factory).await;
    assert_eq!(ran.code, exit_code::PARTIAL, "{ran:?}");
    assert!(
        ran.stdout.contains("\nOutcome: failed (generator): "),
        "{}",
        ran.stdout
    );
    assert!(ran.stderr.contains("error: generator: "), "{}", ran.stderr);

    // A level without a model: before the stream, exit code 1, model_missing.
    let generator = Arc::new(MockGenerator::new("x").without_model(AnswerLevel::Thorough));
    let parts = seeded(Options {
        generator: generator.clone(),
        ..Options::default()
    })
    .await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let ran = run(
        &["ask", "Wie oft wird geprüft?", "--level", "thorough"],
        &factory,
    )
    .await;
    assert_eq!(ran.code, exit_code::FAILURE);
    assert!(
        ran.stderr.contains("error: model_missing: "),
        "{}",
        ran.stderr
    );
    assert!(ran.stdout.is_empty());

    // --level goes to the facade unchanged; no chat is stored; answer_level unchanged (N16).
    let generator = Arc::new(MockGenerator::new("Antwort [1]."));
    let parts = seeded(Options {
        generator: generator.clone(),
        ..Options::default()
    })
    .await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let before = parts.store.settings().await.unwrap();
    for (flag, level) in [
        ("fast", AnswerLevel::Fast),
        ("balanced", AnswerLevel::Balanced),
        ("thorough", AnswerLevel::Thorough),
    ] {
        let ran = run(&["ask", "Wie oft wird geprüft?", "--level", flag], &factory).await;
        assert_eq!(ran.code, exit_code::SUCCESS, "{ran:?}");
        assert_eq!(generator.requests().last().unwrap().level, level);
        assert_eq!(parts.answerer.asks.lock().unwrap().last().unwrap().1, level);
    }
    assert!(parts.store.chats().await.unwrap().is_empty());
    assert_eq!(parts.store.settings().await.unwrap(), before);
    // Without --level: fast.
    let ran = run(&["ask", "Wie oft wird geprüft?"], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    assert_eq!(
        generator.requests().last().unwrap().level,
        AnswerLevel::Fast
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_while_writing_prints_the_checked_part() {
    let gate = Gate::new();
    let parts = first_word_kb(&gate, "Geprüft wird jährlich [1].");
    seed(&parts.knowledge_base).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    let mut setup = Setup::new(&stdout, &stderr);
    setup.terminal = true;
    let cancel = CancellationToken::new();
    setup.cancel = cancel.clone();
    let task = tokio::spawn(async move { run_setup(&["ask", "Wie oft?"], &factory, setup).await });
    let err = stderr.clone();
    assert!(wait_for(Duration::from_secs(10), || err.text().contains("Geprüft")).await);
    let start = Instant::now();
    cancel.cancel();
    let code = tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
    let took = start.elapsed();
    assert_eq!(code, exit_code::CANCELLED);
    assert!(took <= Duration::from_secs(1), "{took:?}");
    let out = stdout.text();
    assert!(out.starts_with("Geprüft"), "{out}");
    assert!(out.ends_with("\nOutcome: cancelled\n"), "{out}");
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_while_the_backend_stalls() {
    let gate = Gate::new();
    let parts = seeded(Options {
        generator: Arc::new(GatedGenerator::stalling(
            Arc::new(MockGenerator::new("Antwort [1].")),
            gate.clone(),
        )),
        ..Options::default()
    })
    .await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    let mut setup = Setup::new(&stdout, &stderr);
    let cancel = CancellationToken::new();
    setup.cancel = cancel.clone();
    let task = tokio::spawn(async move { run_setup(&["ask", "Wie oft?"], &factory, setup).await });
    let err = stderr.clone();
    assert!(
        wait_for(Duration::from_secs(10), || err
            .text()
            .contains("[reading sources"))
        .await,
        "{}",
        stderr.text()
    );
    cancel.cancel();
    let code = tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(code, exit_code::CANCELLED);
    assert_eq!(stdout.text(), "\n\nOutcome: cancelled\n");
    gate.open();
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_while_waiting_searching_and_building() {
    // Waiting: a second question behind a running one.
    let gate = Gate::new();
    let parts = first_word_kb(&gate, "Antwort [1].");
    seed(&parts.knowledge_base).await;
    let mut first = parts
        .knowledge_base
        .ask(
            "Erste Frage",
            None,
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let holder = tokio::spawn(async move {
        use futures::StreamExt as _;
        while first.next().await.is_some() {}
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let ran = cancelled_after(&["ask", "Zweite Frage"], &factory, "[waiting]").await;
    assert_eq!(ran.code, exit_code::CANCELLED, "{ran:?}");
    assert!(
        ran.stdout.is_empty() || ran.stdout.ends_with("Outcome: cancelled\n"),
        "{}",
        ran.stdout
    );
    gate.open();
    holder.await.unwrap();

    // Searching: the query embedding waits.
    let gate = Gate::new();
    let parts = seeded_with_gated_embedder(&gate).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let ran = cancelled_after(&["ask", "Wie oft?"], &factory, "[searching]").await;
    assert_eq!(ran.code, exit_code::CANCELLED, "{ran:?}");

    // search.
    let ran = cancelled_after(&["search", "Prüfung"], &factory, "").await;
    assert_eq!(ran.code, exit_code::CANCELLED, "{ran:?}");
    assert!(ran.stdout.is_empty());
    gate.open();

    // While the factory builds.
    let waiting = FailingFactory::waiting();
    let ran = cancelled_after(&["status"], &waiting, "").await;
    assert_eq!(ran.code, exit_code::CANCELLED);
    assert!(ran.stdout.is_empty());
}

async fn seeded_with_gated_embedder(gate: &Gate) -> Parts {
    // The gate holds only the query embedding, so the ingest runs through.
    let parts = mock_kb(Options {
        embedder: Arc::new(GatedEmbedder::new(MockEmbedder::default(), gate.clone())),
        config: open_config(),
        ..Options::default()
    });
    seed(&parts.knowledge_base).await;
    parts
}

/// Runs `args`, cancels once `marker` is on stderr (at once for an empty marker after
/// 200 ms) and returns the output.
async fn cancelled_after(
    args: &[&str],
    factory: &(dyn kb_cli::Factory + 'static),
    marker: &str,
) -> Ran {
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    let mut setup = Setup::new(&stdout, &stderr);
    let cancel = CancellationToken::new();
    setup.cancel = cancel.clone();
    let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let err = stderr.clone();
    let marker = marker.to_owned();
    let canceller = tokio::spawn(async move {
        if marker.is_empty() {
            tokio::time::sleep(Duration::from_millis(200)).await;
        } else {
            wait_for(Duration::from_secs(10), || err.text().contains(&marker)).await;
        }
        cancel.cancel();
    });
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let code = tokio::time::timeout(Duration::from_secs(10), run_setup(&refs, factory, setup))
        .await
        .expect("ends after the cancel");
    canceller.await.unwrap();
    Ran {
        code,
        stdout: stdout.text(),
        stderr: stderr.text(),
    }
}
