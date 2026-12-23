//! `kb-eval run` over the test catalogue and the mocks: metrics (N21, N23, N24, N26),
//! search plan (N22), ingest and data folder (N27), run data (N28), result and compare
//! (N29), repeats (N30), configuration and plan (N31), the corpus catalogue (N32),
//! no chat (N16), cancel (N11 e, also in the load window), times (N25).

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::*;
use kb_core::mock::{Gate, GatedGenerator, MockEmbedder, MockGenerator};
use kb_core::{
    AnswerLevel, CancellationToken, Embedder, Embedding, EmbeddingSpace, Error, GenerationRequest,
    GenerationStream, Generator, Result, SearchMode, UiLanguage, async_trait,
};
use kb_eval::exit_code;
use kb_eval::metrics::Rate;

fn round(v: f64, digits: i32) -> f64 {
    let f = 10_f64.powi(digits);
    (v * f).round() / f
}

fn rate(r: &Rate) -> (u64, u64) {
    (r.found, r.total)
}

#[tokio::test(flavor = "multi_thread")]
async fn search_metrics_match_the_hand_computed_values() {
    let (data, out) = (temp(), temp());
    let factory = FixedFactory::new(catalogue_answerer());
    let args = testdata_args(data.path(), out.path());
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let result = result(out.path());
    assert!(result.complete);
    let pass = &result.search[0];
    assert_eq!(pass.mode, SearchMode::Hybrid);
    let all = &pass.metrics.all;
    let at = |k: u32| rate(&all.hit_at[&k]);
    assert_eq!(
        [at(1), at(5), at(8), at(10), at(20)],
        [(2, 7), (3, 7), (4, 7), (5, 7), (6, 7)]
    );
    let r10 = &all.hit_at[&10];
    assert_eq!(r10.threshold, Some(7));
    assert_eq!(round(r10.percent.unwrap(), 2), 71.43);
    let [low, high] = r10.wilson.unwrap();
    assert_eq!((round(low, 2), round(high, 2)), (35.89, 91.78));
    assert_eq!(all.hit_at[&1].threshold, None);
    assert_eq!(round(all.mrr_at_10.unwrap(), 6), 0.393424);

    let de = &pass.metrics.by_language["de"];
    assert_eq!(
        [1, 5, 8, 10, 20].map(|k| rate(&de.hit_at[&k])),
        [(1, 4), (2, 4), (3, 4), (4, 4), (4, 4)]
    );
    assert_eq!(round(de.mrr_at_10.unwrap(), 6), 0.438492);
    let en = &pass.metrics.by_language["en"];
    assert_eq!(
        [1, 5, 8, 10, 20].map(|k| rate(&en.hit_at[&k])),
        [(1, 3), (1, 3), (1, 3), (1, 3), (2, 3)]
    );
    assert_eq!(round(en.mrr_at_10.unwrap(), 6), 0.333333);
    let fact = &pass.metrics.by_kind["fact"];
    assert_eq!(
        [1, 5, 10, 20].map(|k| rate(&fact.hit_at[&k])),
        [(1, 5), (2, 5), (3, 5), (4, 5)]
    );
    assert_eq!(round(fact.mrr_at_10.unwrap(), 6), 0.322222);
    let multi = &pass.metrics.by_kind["multi_part"];
    assert_eq!(rate(&multi.hit_at[&5]), (0, 1));
    assert_eq!(rate(&multi.hit_at[&8]), (1, 1));
    assert_eq!(round(multi.mrr_at_10.unwrap(), 6), round(1.0 / 7.0, 6));
    assert!(!pass.metrics.by_kind.contains_key("unanswerable"));
    let office = &pass.metrics.by_feature["office"];
    assert_eq!(
        [1, 5, 10, 20].map(|k| rate(&office.hit_at[&k])),
        [(1, 4), (1, 4), (2, 4), (3, 4)]
    );
    assert_eq!(round(office.mrr_at_10.unwrap(), 6), 0.277778);
    assert_eq!(
        rate(&pass.metrics.by_feature["speaker_notes"].hit_at[&8]),
        (0, 1)
    );
    assert_eq!(
        rate(&pass.metrics.by_feature["speaker_notes"].hit_at[&10]),
        (1, 1)
    );

    // Ranks per part (N20): de-03 with part 1 on rank 2 and part 2 on rank 7.
    let de03 = pass.questions.iter().find(|q| q.id == "de-03").unwrap();
    assert_eq!(
        de03.parts.iter().map(|p| p.rank).collect::<Vec<_>>(),
        vec![Some(2), Some(7)]
    );
    assert_eq!(de03.rank, Some(7));
    assert!(de03.found[&10]);
    assert!(!de03.found[&5]);
    // No chunk texts in the result (N29).
    let json = std::fs::read_to_string(out.path().join("run.json")).unwrap();
    assert!(!json.contains("text of "));
}

#[tokio::test(flavor = "multi_thread")]
async fn search_plan_calls_follow_n22() {
    for (rerank_candidates, reranker, calls) in [
        (20, true, vec![(20, vec![1, 5, 8, 10, 20])]),
        (10, true, vec![(10, vec![1, 5, 8, 10])]),
        (
            20,
            false,
            vec![
                (1, vec![1]),
                (5, vec![5]),
                (8, vec![8]),
                (10, vec![10]),
                (20, vec![20]),
            ],
        ),
    ] {
        let (data, out, config_dir) = (temp(), temp(), temp());
        let config = config_dir.path().join("config.toml");
        std::fs::write(
            &config,
            format!("rerank_candidates = {rerank_candidates}\n"),
        )
        .unwrap();
        let mut factory = FixedFactory::new(catalogue_answerer());
        factory.reranker = reranker;
        let mut args = testdata_args(data.path(), out.path());
        args.extend(["--config".into(), config.display().to_string()]);
        let ran = run(&strs(&args), &factory).await;
        assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
        let searches = factory.answerer.searches.lock().unwrap().clone();
        let per_question: Vec<u32> = calls.iter().map(|(limit, _)| *limit).collect();
        assert_eq!(searches.len(), 10 * per_question.len());
        for (i, request) in searches.iter().enumerate() {
            assert_eq!(request.limit, per_question[i % per_question.len()]);
            assert_eq!(request.mode, SearchMode::Hybrid);
            assert_eq!(request.documents, None);
        }
        let result = result(out.path());
        let plan: Vec<(u32, Vec<u32>)> = result.search[0]
            .plan
            .iter()
            .map(|c| (c.limit, c.ks.clone()))
            .collect();
        assert_eq!(plan, calls);
        // With rerank_candidates 10, @10 must come from a list of 10: de-04 (rank 9)
        // is found, en-02 (rank 12) is not; hit rate@20 is not measured.
        if rerank_candidates == 10 {
            let all = &result.search[0].metrics.all;
            assert_eq!(rate(&all.hit_at[&10]), (5, 7));
            assert!(!all.hit_at.contains_key(&20));
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn answer_metrics_match_the_hand_computed_values() {
    let (data, out) = (temp(), temp());
    let factory = FixedFactory::new(catalogue_answerer());
    let mut args = testdata_args(data.path(), out.path());
    args.push("--answers".into());
    let ran = run(&strs(&args), &factory).await;
    // A failed answer and an error before the stream do not stop the run (N23).
    assert_eq!(ran.code, exit_code::PARTIAL, "{}", ran.stderr);
    let result = result(out.path());
    assert!(result.complete);
    let answers = result.answers.as_ref().unwrap();
    assert_eq!(answers.repeats.len(), 1);
    let m = &answers.repeats[0].metrics;
    assert_eq!(rate(&m.evidence_in_sources), (6, 7));
    assert_eq!(rate(&m.answers_with_citation), (4, 7));
    assert_eq!(m.citations, 8);
    assert_eq!(rate(&m.citation_on_evidence), (5, 8));
    assert_eq!(m.citation_on_evidence.threshold, Some(8));
    let [low, high] = m.citation_on_evidence.wilson.unwrap();
    assert_eq!((round(low, 2), round(high, 2)), (30.57, 86.32));
    assert_eq!(m.outcomes.complete, 7);
    assert_eq!(m.outcomes.cancelled, 1);
    assert_eq!(m.outcomes.failed.get("generator"), Some(&1));
    assert_eq!(m.outcomes.errors.get("model_missing"), Some(&1));
    assert_eq!(m.outcomes.no_sources, 1);
    // Unanswerable (N26).
    assert_eq!(m.unanswerable.questions, vec!["de-05", "en-04", "en-05"]);
    assert_eq!(rate(&m.unanswerable.correct), (2, 3));
    assert_eq!(rate(&m.unanswerable.near_miss_in_sources), (2, 3));
    assert_eq!(rate(&m.unanswerable.near_miss_cited), (1, 3));

    // Records (N23): events, sources with document and anchors, citations with number.
    let records = &answers.repeats[0].questions;
    assert_eq!(
        records.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        [
            "de-01", "de-02", "de-03", "de-04", "en-01", "en-02", "en-03", "de-05", "en-04",
            "en-05"
        ]
    );
    let de01 = &records[0];
    assert_eq!(
        de01.events,
        [
            "status:searching",
            "sources",
            "status:writing",
            "delta",
            "done"
        ]
    );
    assert_eq!(de01.sources[0].document.as_deref(), Some("pruefordnung"));
    assert_eq!(de01.citations.len(), 2);
    assert_eq!(de01.citations[0].number, 1);
    assert!(de01.citations[0].on_evidence());
    assert!(!de01.citations[1].on_evidence());
    assert_eq!(de01.text, "Jährlich [1], siehe [1] und [2].");
    let en02 = &records[5];
    assert_eq!(en02.citations[1].number, 3);
    assert!(
        !en02.citations[1].on_evidence(),
        "evidence of another question"
    );
    let en03 = &records[6];
    assert_eq!(en03.error.as_ref().unwrap().category, "model_missing");
    let de04 = &records[3];
    assert_eq!(de04.outcome.as_deref(), Some("failed"));
    assert_eq!(de04.failure.as_ref().unwrap().category, "generator");
    // Strictly one after another, in catalogue order, without a chat (N16, N23).
    let asks = factory.answerer.asks.lock().unwrap().clone();
    assert_eq!(asks.len(), 10);
    assert!(
        asks.iter()
            .all(|(_, history, level)| *history == 0 && *level == AnswerLevel::Fast)
    );
    assert_eq!(asks[0].0, question_text("de-01"));
    // No rating command, no rating form (N24).
    assert!(!out.path().join("rating.toml").exists());
    let summary = std::fs::read_to_string(out.path().join("summary.md")).unwrap();
    assert!(summary.starts_with("Built with the mocks of kb-core"));
    assert!(summary.contains("citation on evidence"));
}

#[tokio::test(flavor = "multi_thread")]
async fn repeats_share_one_denominator() {
    let (data, out) = (temp(), temp());
    let factory = FixedFactory::new(catalogue_answerer());
    let mut args = testdata_args(data.path(), out.path());
    args.extend(["--answers".into(), "--repeat".into(), "3".into()]);
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::PARTIAL, "{}", ran.stderr);
    let result = result(out.path());
    assert_eq!(result.info.repeat, 3);
    // The search pass runs once (N30).
    assert_eq!(result.search.len(), 1);
    assert_eq!(factory.answerer.searches.lock().unwrap().len(), 10);
    let answers = result.answers.unwrap();
    assert_eq!(answers.repeats.len(), 3);
    let per: Vec<(u64, u64)> = answers
        .pooled
        .citation_on_evidence_per_repeat
        .iter()
        .map(rate)
        .collect();
    assert_eq!(per, [(5, 8), (5, 9), (5, 8)]);
    assert_eq!(rate(&answers.pooled.citation_on_evidence), (15, 25));
    assert_eq!(answers.pooled.citation_on_evidence.threshold, Some(24));
    let [low, high] = answers.pooled.citation_on_evidence.wilson.unwrap();
    assert_eq!((round(low, 2), round(high, 2)), (40.74, 76.6));
    let spread = &answers.pooled.spread["citation_on_evidence_percent"];
    assert_eq!(
        (
            round(spread.mean, 3),
            round(spread.min, 3),
            round(spread.max, 3)
        ),
        (60.185, 55.556, 62.5)
    );
    let citations = &answers.pooled.spread["citations"];
    assert_eq!(
        (round(citations.mean, 3), citations.min, citations.max),
        (8.333, 8.0, 9.0)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn two_search_passes_give_the_same_lists() {
    let (data, out_a, out_b) = (temp(), temp(), temp());
    let factory = MockKbFactory::new();
    let ran = run(&strs(&testdata_args(data.path(), out_a.path())), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let ran = run(&strs(&testdata_args(data.path(), out_b.path())), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let (a, b) = (result(out_a.path()), result(out_b.path()));
    assert_eq!(b.corpus.ingest.as_ref().unwrap().mode, "synced");
    let ids = |r: &kb_eval::report::RunResult| {
        r.search[0]
            .questions
            .iter()
            .map(|q| {
                q.hits
                    .iter()
                    .map(|h| h.chunk_id.clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&a), ids(&b));
    assert!(ids(&a).iter().any(|hits| !hits.is_empty()));
}

#[tokio::test(flavor = "multi_thread")]
async fn ingest_and_data_folder() {
    let (data, out) = (temp(), temp());
    let factory = MockKbFactory::new();
    let mut first = testdata_args(data.path(), out.path());
    first.extend(["--answers".into(), "--level".into(), "thorough".into()]);
    let ran = run(&strs(&first), &factory).await;
    assert!(
        ran.code == exit_code::SUCCESS || ran.code == exit_code::PARTIAL,
        "{}",
        ran.stderr
    );
    let result = result(out.path());
    assert_eq!(
        result.answers.as_ref().unwrap().level,
        AnswerLevel::Thorough
    );
    let ingest = result.corpus.ingest.as_ref().unwrap();
    assert_eq!(ingest.mode, "fresh");
    assert_eq!(ingest.files.len(), 7);
    assert!(
        ingest
            .files
            .iter()
            .all(|f| f.state == "indexed" && f.chunks.unwrap() > 0)
    );
    assert!(result.corpus.files.iter().all(|f| f.sha256_ok));
    assert!(data.path().join(kb_eval::DATA_MARKER_FILE).is_file());
    // ui_language set once in the fresh folder; folders and nothing else changed (N16).
    let shared = factory.cache.latest();
    let settings = kb_core::Store::settings(shared.store.as_ref())
        .await
        .unwrap();
    assert_eq!(settings.ui_language, UiLanguage::German);
    assert_eq!(settings.watched_folders.len(), 1);
    assert_eq!(settings.answer_level, AnswerLevel::Fast);
    assert_eq!(
        settings.color_scheme,
        kb_core::Settings::default().color_scheme
    );
    // No chat after the answer pass at the level thorough.
    assert!(
        kb_core::Store::chats(shared.store.as_ref())
            .await
            .unwrap()
            .is_empty()
    );

    // Another ui_language does not fit the ingest: refused without --reingest.
    let out2 = temp();
    let mut args = testdata_args(data.path(), out2.path());
    args.extend(["--ui-language".into(), "en".into()]);
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::USAGE);
    assert!(ran.stderr.contains("--reingest"), "{}", ran.stderr);
    args.push("--reingest".into());
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let again = common::result(out2.path());
    assert_eq!(again.corpus.ingest.unwrap().mode, "fresh");
    let shared = factory.cache.latest();
    assert_eq!(
        kb_core::Store::settings(shared.store.as_ref())
            .await
            .unwrap()
            .ui_language,
        UiLanguage::English
    );

    // A non-empty folder that kb-eval did not make is refused and left alone.
    let foreign = temp();
    std::fs::write(foreign.path().join("library.db"), "user data").unwrap();
    let out3 = temp();
    let mut args = testdata_args(foreign.path(), out3.path());
    args.push("--reingest".into());
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::USAGE);
    assert_eq!(
        std::fs::read_to_string(foreign.path().join("library.db")).unwrap(),
        "user data"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_whose_evidence_is_not_indexed_are_marked() {
    // A copy of the test corpus with one more document that the mock parser does not
    // know, and a question on it.
    let corpus = temp();
    let documents = corpus.path().join("documents");
    std::fs::create_dir_all(&documents).unwrap();
    for entry in std::fs::read_dir(testdata().join("documents")).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), documents.join(entry.file_name())).unwrap();
    }
    std::fs::copy(
        testdata().join("questions.toml"),
        corpus.path().join("questions.toml"),
    )
    .unwrap();
    std::fs::copy(
        testdata().join("manifest.toml"),
        corpus.path().join("manifest.toml"),
    )
    .unwrap();
    let (data, out) = (temp(), temp());
    let extra = "Placeholder unknown to the mock parser.\n";
    std::fs::write(documents.join("unknown.md"), extra).unwrap();
    let sha = kb_core::content_hash(extra.as_bytes()).unwrap();
    let mut manifest = std::fs::read_to_string(corpus.path().join("manifest.toml")).unwrap();
    manifest.push_str(&format!(
        "\n[[documents]]\nid = \"unknown\"\nfile = \"unknown.md\"\nformat = \"markdown\"\nsha256 = \"{sha}\"\n"
    ));
    std::fs::write(corpus.path().join("manifest.toml"), manifest).unwrap();
    let mut questions = std::fs::read_to_string(corpus.path().join("questions.toml")).unwrap();
    questions.push_str(
        "\n[[questions]]\nid = \"de-09\"\nlanguage = \"de\"\nquestion = \"Was ist unbekannt?\"\nanswerable = true\nkind = \"fact\"\nfeatures = []\nanswer = \"x\"\nshared_terms = []\nterm_variants = []\n\n[[questions.evidence]]\npart = 1\ndocument = \"unknown\"\nheading_path = [\"Unknown\"]\nquote = \"x\"\n",
    );
    std::fs::write(corpus.path().join("questions.toml"), questions).unwrap();
    let factory = MockKbFactory::new();
    let args = vec![
        "run".to_owned(),
        "--corpus".into(),
        corpus.path().display().to_string(),
        "--data-dir".into(),
        data.path().display().to_string(),
        "--out".into(),
        out.path().display().to_string(),
        "--load-window-ms".into(),
        "200".into(),
    ];
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::PARTIAL, "{}", ran.stderr);
    let result = result(out.path());
    let unknown = result
        .corpus
        .ingest
        .as_ref()
        .unwrap()
        .files
        .iter()
        .find(|f| f.id == "unknown")
        .unwrap()
        .clone();
    assert_eq!(unknown.state, "failed");
    assert_eq!(unknown.error.unwrap().category, "parse");
    let marked: Vec<&str> = result
        .questions
        .iter()
        .filter(|q| !q.evidence_not_indexed.is_empty())
        .map(|q| q.id.as_str())
        .collect();
    assert_eq!(marked, ["de-09"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn run_data_is_complete_and_free_of_personal_data() {
    let (data, out) = (temp(), temp());
    let factory = FixedFactory::new(catalogue_answerer());
    let mut args = testdata_args(data.path(), out.path());
    args.push("--answers".into());
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::PARTIAL);
    let json = std::fs::read_to_string(out.path().join("run.json")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    for key in [
        "schema_version",
        "complete",
        "info",
        "corpus",
        "questions",
        "search",
        "answers",
        "tracked_changes_counts_as",
    ] {
        assert!(value.get(key).is_some(), "missing {key}");
    }
    let info = &value["info"];
    for key in [
        "program_version",
        "commit",
        "worktree_modified",
        "catalog_sha256",
        "manifest_sha256",
        "wiring",
        "pipeline_config",
        "level",
        "ui_language",
        "modes",
        "repeat",
        "started_utc",
        "ended_utc",
        "system",
    ] {
        assert!(info.get(key).is_some(), "missing info.{key}");
    }
    for key in [
        "models",
        "models_file_sha256",
        "hardware_tier",
        "mock",
        "build_label",
    ] {
        assert!(info["wiring"].get(key).is_some(), "missing wiring.{key}");
    }
    for key in [
        "processor",
        "threads",
        "memory_bytes",
        "load_before_percent",
    ] {
        assert!(info["system"].get(key).is_some(), "missing system.{key}");
    }
    let config = &info["pipeline_config"];
    assert_eq!(config.as_object().unwrap().len(), 10);
    // The question text from the catalogue, for a spot check (F-N10).
    let questions = value["questions"].as_array().unwrap();
    assert_eq!(questions.len(), 10);
    for q in questions {
        let id = q["id"].as_str().unwrap();
        assert_eq!(q["question"].as_str().unwrap(), question_text(id), "{id}");
    }
    let sha = |file: &str| {
        kb_core::content_hash(std::fs::File::open(testdata().join(file)).unwrap()).unwrap()
    };
    assert_eq!(info["catalog_sha256"], sha("questions.toml"));
    assert_eq!(info["manifest_sha256"], sha("manifest.toml"));
    assert!(value["corpus"]["ingest"]["duration_ms"].is_number());
    for text in [
        json.clone(),
        std::fs::read_to_string(out.path().join("summary.md")).unwrap(),
    ] {
        assert!(!text.contains(":\\"), "absolute path");
        assert!(!text.contains(":/"), "absolute path");
        for variable in ["USERNAME", "COMPUTERNAME"] {
            if let Ok(name) = std::env::var(variable) {
                assert!(
                    !text.to_lowercase().contains(&name.to_lowercase()),
                    "{variable}"
                );
            }
        }
        #[cfg(not(windows))]
        no_user_or_machine_on_unix(&text, &[data.path(), out.path(), &testdata()]);
    }
}

/// N28-mac: no home folder, no absolute path given to the run, no host or user name.
#[cfg(not(windows))]
fn no_user_or_machine_on_unix(text: &str, paths: &[&std::path::Path]) {
    let lower = text.to_lowercase();
    assert!(!text.contains("/Users/"), "home folder");
    if let Ok(home) = std::env::var("HOME")
        && home.len() > 1
    {
        assert!(!text.contains(&home), "HOME");
    }
    for path in paths {
        let path = path.display().to_string();
        assert!(!text.contains(&path), "absolute path {path}");
    }
    if let Ok(user) = std::env::var("USER") {
        assert!(!lower.contains(&user.to_lowercase()), "USER");
    }
    let output = std::process::Command::new("hostname").output().unwrap();
    assert!(output.status.success(), "hostname");
    let host = String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .to_lowercase();
    assert!(!host.is_empty(), "hostname is empty");
    let short = host.split('.').next().unwrap();
    for name in [host.as_str(), short] {
        assert!(!lower.contains(name), "host name {name}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn compare_two_runs() {
    let (data, out_a, out_b, config_dir) = (temp(), temp(), temp(), temp());
    let factory = MockKbFactory::new();
    let ran = run(&strs(&testdata_args(data.path(), out_a.path())), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let config = config_dir.path().join("config.toml");
    std::fs::write(&config, "max_sources = 3\n").unwrap();
    let mut args = testdata_args(data.path(), out_b.path());
    args.extend(["--config".into(), config.display().to_string()]);
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let a = out_a.path().display().to_string();
    let b = out_b.path().display().to_string();
    let ran = run(&["compare", &a, &b], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    assert!(
        ran.stdout.contains("pipeline_config.max_sources: 8 -> 3"),
        "{}",
        ran.stdout
    );
    assert!(ran.stdout.contains("hit rate@10:"));
    assert!(ran.stdout.contains("pp"));
    assert!(ran.stdout.contains("newly found"));
    assert!(ran.stdout.contains("no longer found"));

    // Another catalogue: warning, only questions with the same id and content.
    let mut changed = common::result(out_b.path());
    changed.info.catalog_sha256 = "0".repeat(64);
    changed.questions[0].content_sha256 = "f".repeat(64);
    let changed_dir = temp();
    std::fs::write(
        changed_dir.path().join("run.json"),
        serde_json::to_string(&changed).unwrap(),
    )
    .unwrap();
    let c = changed_dir.path().display().to_string();
    let ran = run(&["compare", &a, &c], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    assert!(
        ran.stderr.contains("warning: the catalogues differ"),
        "{}",
        ran.stderr
    );
    assert!(
        ran.stdout.contains("questions compared: 9"),
        "{}",
        ran.stdout
    );

    // Unknown schema_version: refused.
    let mut value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out_a.path().join("run.json")).unwrap())
            .unwrap();
    value["schema_version"] = 99.into();
    let unknown = temp();
    std::fs::write(unknown.path().join("run.json"), value.to_string()).unwrap();
    let u = unknown.path().display().to_string();
    let ran = run(&["compare", &a, &u], &factory).await;
    assert_eq!(ran.code, exit_code::USAGE);
    assert!(ran.stderr.contains("schema_version 99"), "{}", ran.stderr);
}

#[tokio::test(flavor = "multi_thread")]
async fn config_and_plan() {
    let dir = temp();
    let factory = MockKbFactory::new();
    // Invalid configuration: exit code 2 with the text of the error, nothing built.
    for (text, expected) in [
        ("rewrite_history_tokens = 99999\n", "rewrite_history_tokens"),
        ("no_such_field = 1\n", "no_such_field"),
        ("max_sources = \"x\"\n", "max_sources"),
    ] {
        let config = dir.path().join("bad.toml");
        std::fs::write(&config, text).unwrap();
        let (data, out) = (temp(), temp());
        let mut args = testdata_args(data.path(), out.path());
        args.extend(["--config".into(), config.display().to_string()]);
        let ran = run(&strs(&args), &factory).await;
        assert_eq!(ran.code, exit_code::USAGE, "{text}: {}", ran.stderr);
        assert!(ran.stderr.contains(expected), "{text}: {}", ran.stderr);
    }
    // Error::Config of the factory: exit code 2.
    let (data, out) = (temp(), temp());
    let failing = FailingFactory(|| Error::Config("min_relevance is not finite".into()));
    let ran = run(&strs(&testdata_args(data.path(), out.path())), &failing).await;
    assert_eq!(ran.code, exit_code::USAGE);
    assert!(ran.stderr.contains("min_relevance is not finite"));

    // A plan with three variants, one of which changes chunk_max_tokens: two ingests.
    let models = dir.path().join("models-alt.toml");
    std::fs::write(&models, "# other model file\n").unwrap();
    let plan = dir.path().join("plan.toml");
    std::fs::write(
        &plan,
        "[[variants]]\nname = \"base\"\n\n[[variants]]\nname = \"fewer-sources\"\nconfig = { max_sources = 4 }\n\n[[variants]]\nname = \"small-chunks\"\nconfig = { chunk_max_tokens = 200 }\n",
    )
    .unwrap();
    let (data, out) = (temp(), temp());
    let mut args = testdata_args(data.path(), out.path());
    args.extend(["--plan".into(), plan.display().to_string()]);
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let modes: Vec<String> = ["base", "fewer-sources", "small-chunks"]
        .iter()
        .map(|v| {
            common::result(&out.path().join(v))
                .corpus
                .ingest
                .unwrap()
                .mode
        })
        .collect();
    assert_eq!(modes, ["fresh", "reused", "fresh"]);
    // Exactly two ingests: the reused variant carries the ingest of the first.
    let base = common::result(&out.path().join("base"))
        .corpus
        .ingest
        .unwrap();
    let reused = common::result(&out.path().join("fewer-sources"))
        .corpus
        .ingest
        .unwrap();
    assert_eq!(base.duration_ms, reused.duration_ms);
    let small = common::result(&out.path().join("small-chunks"));
    assert_eq!(small.info.pipeline_config.chunk_max_tokens, 200);
    assert_eq!(small.info.variant.as_deref(), Some("small-chunks"));
    assert_eq!(
        common::result(&out.path().join("fewer-sources"))
            .info
            .pipeline_config
            .max_sources,
        4
    );

    // --models: its SHA-256 is in the run data.
    let (data, out) = (temp(), temp());
    let mut args = testdata_args(data.path(), out.path());
    args.extend(["--models".into(), models.display().to_string()]);
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    assert_eq!(
        common::result(out.path())
            .info
            .wiring
            .unwrap()
            .models_file_sha256,
        Some(kb_core::content_hash(std::fs::File::open(&models).unwrap()).unwrap())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn report_over_the_corpus_catalogue() {
    let (data, out) = (temp(), temp());
    let factory = MockKbFactory::new();
    let args = vec![
        "run".to_owned(),
        "--corpus".into(),
        corpus().display().to_string(),
        "--data-dir".into(),
        data.path().display().to_string(),
        "--out".into(),
        out.path().display().to_string(),
        "--answers".into(),
        "--load-window-ms".into(),
        "200".into(),
    ];
    let start = Instant::now();
    let ran = run(&strs(&args), &factory).await;
    let took = start.elapsed();
    assert_eq!(ran.code, exit_code::PARTIAL, "{}", ran.stderr);
    assert!(took < Duration::from_secs(60), "{took:?}");
    eprintln!("N32: run over the corpus catalogue took {took:?}");
    let result = result(out.path());
    let ingest = result.corpus.ingest.as_ref().unwrap();
    assert_eq!(ingest.files.len(), 19);
    for f in &ingest.files {
        assert_eq!(f.state, "failed");
        let error = f.error.as_ref().unwrap();
        assert_eq!(error.category, "parse");
        assert!(error.message.contains("no mock document for"));
    }
    assert_eq!(result.questions.len(), 50);
    assert_eq!(result.search[0].questions.len(), 50);
    assert_eq!(result.search[0].metrics.all.hit_at[&10].found, 0);
    assert_eq!(result.search[0].metrics.all.hit_at[&10].total, 44);
    assert_eq!(result.search[0].metrics.all.hit_at[&10].threshold, Some(40));
    assert_eq!(
        result.answers.as_ref().unwrap().repeats[0].questions.len(),
        50
    );
    let summary = std::fs::read_to_string(out.path().join("summary.md")).unwrap();
    let first = summary.lines().next().unwrap();
    assert!(
        first.contains("mocks") && first.contains("say nothing about the app"),
        "{first}"
    );
    // Progress per question on stderr (N34, Phase 1 part).
    assert!(ran.stderr.contains("question 50 of 50"));
}

/// Answers the first question normally; from the second on stalls like
/// `GatedGenerator::stalling` and cancels the run shortly after.
struct CancelOnSecond {
    first: Arc<dyn Generator>,
    stalling: GatedGenerator,
    cancel: CancellationToken,
    calls: std::sync::atomic::AtomicUsize,
}

#[async_trait]
impl Generator for CancelOnSecond {
    fn check_level(&self, level: AnswerLevel) -> Result<()> {
        self.first.check_level(level)
    }
    async fn count_tokens(&self, level: AnswerLevel, text: &str) -> Result<usize> {
        self.first.count_tokens(level, text).await
    }
    async fn generate(
        &self,
        request: GenerationRequest,
        cancel: CancellationToken,
    ) -> Result<GenerationStream> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            return self.first.generate(request, cancel).await;
        }
        let token = self.cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            token.cancel();
        });
        self.stalling.generate(request, cancel).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_writes_an_incomplete_result() {
    let (data, out) = (temp(), temp());
    let gate = Gate::new();
    let cancel = CancellationToken::new();
    let first: Arc<dyn Generator> = Arc::new(MockGenerator::new("Antwort [1]."));
    let mut factory = MockKbFactory::new();
    factory.generator = Some(Arc::new(CancelOnSecond {
        stalling: GatedGenerator::stalling(Arc::clone(&first), gate.clone()),
        first,
        cancel: cancel.clone(),
        calls: std::sync::atomic::AtomicUsize::new(0),
    }));
    let mut args = testdata_args(data.path(), out.path());
    args.push("--answers".into());
    let ran = run_with(&strs(&args), &factory, cancel).await;
    assert_eq!(ran.code, exit_code::CANCELLED, "{}", ran.stderr);
    let result = result(out.path());
    assert!(!result.complete);
    assert_eq!(result.search[0].questions.len(), 10);
    let answers = result.answers.unwrap();
    assert!(!answers.repeats[0].complete);
    // Only the finished questions are in the result: those before the stalled one.
    let done = &answers.repeats[0].questions;
    assert!(!done.is_empty() && done.len() < 10, "{}", done.len());
    assert!(
        done.iter()
            .all(|q| q.outcome.as_deref() == Some("complete"))
    );
    let summary = std::fs::read_to_string(out.path().join("summary.md")).unwrap();
    assert!(summary.contains("Incomplete run"));
    gate.open();
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_in_the_load_window_ends_it_and_marks_the_result() {
    let (data, out) = (temp(), temp());
    let cancel = CancellationToken::new();
    let factory = MockKbFactory::new();
    let mut args = testdata_args(data.path(), out.path());
    let window = args.iter().position(|a| a == "--load-window-ms").unwrap() + 1;
    args[window] = "60000".into();
    let canceller = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        canceller.cancel();
    });
    let started = Instant::now();
    let ran = run_with(&strs(&args), &factory, cancel).await;
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(ran.code, exit_code::CANCELLED, "{}", ran.stderr);
    let result = result(out.path());
    assert!(!result.complete);
    assert_eq!(result.error.as_ref().unwrap().category, "cancelled");
    assert!(result.info.wiring.is_none());
    assert!(result.info.system.load_window_ms < 60_000);
    assert_eq!(result.questions.len(), 10);
    assert!(result.search.is_empty() && result.answers.is_none());
    let summary = std::fs::read_to_string(out.path().join("summary.md")).unwrap();
    assert!(summary.contains("Incomplete run"));
    // The data folder was not touched.
    assert_eq!(std::fs::read_dir(data.path()).unwrap().count(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn usage_errors() {
    let factory = MockKbFactory::new();
    let (data, out) = (temp(), temp());
    for extra in [
        vec!["--repeat", "3"],
        vec!["--modes", "sideways"],
        vec!["--no-such-option"],
        vec!["--answers", "--repeat", "0"],
    ] {
        let mut args = testdata_args(data.path(), out.path());
        args.extend(extra.iter().map(|s| (*s).to_owned()));
        let ran = run(&strs(&args), &factory).await;
        assert_eq!(ran.code, exit_code::USAGE, "{extra:?}");
    }
    // There is no command to rate citations (ADR 0227).
    assert_eq!(run(&["rate"], &factory).await.code, exit_code::USAGE);
    // Build errors: 1, the data folder of a running app named in the message and by its
    // kind (`kb-core` version 13, ADR 0280).
    let ran = run(
        &strs(&testdata_args(data.path(), out.path())),
        &FailingFactory(|| Error::ResourceBusy("database is in use by another process".into())),
    )
    .await;
    assert_eq!(ran.code, exit_code::FAILURE);
    assert!(ran.stderr.contains("error: resource_busy: "));
    assert!(ran.stderr.contains("in use by another process"));
}

// --------------------------------------------------------------------- times ---

/// An embedder that waits a fixed time for every query.
struct SlowEmbedder {
    inner: MockEmbedder,
    wait: Duration,
}

#[async_trait]
impl Embedder for SlowEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space()
    }
    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        tokio::time::sleep(self.wait).await;
        self.inner.embed_query(query).await
    }
    async fn embed_documents(
        &self,
        texts: &[kb_core::Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        self.inner.embed_documents(texts, cancel).await
    }
}

/// A `GatedGenerator` (loading) whose gate opens a fixed time after the first request:
/// the answer model of the first answer loads.
struct OpeningGenerator {
    gated: GatedGenerator,
    gate: Gate,
    load: Duration,
    started: std::sync::atomic::AtomicBool,
}

#[async_trait]
impl Generator for OpeningGenerator {
    fn check_level(&self, level: AnswerLevel) -> Result<()> {
        self.gated.check_level(level)
    }
    async fn count_tokens(&self, level: AnswerLevel, text: &str) -> Result<usize> {
        if !self.started.swap(true, Ordering::SeqCst) {
            let (gate, load) = (self.gate.clone(), self.load);
            tokio::spawn(async move {
                tokio::time::sleep(load).await;
                gate.open();
            });
        }
        self.gated.count_tokens(level, text).await
    }
    async fn generate(
        &self,
        request: GenerationRequest,
        cancel: CancellationToken,
    ) -> Result<GenerationStream> {
        self.gated.generate(request, cancel).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn times_with_cold_start_apart() {
    let wait = Duration::from_millis(200);
    let load = Duration::from_millis(400);
    let gate = Gate::new();
    let mut factory = MockKbFactory::new();
    factory.embedder = Some(Arc::new(SlowEmbedder {
        inner: MockEmbedder::default(),
        wait,
    }));
    factory.generator = Some(Arc::new(OpeningGenerator {
        gated: GatedGenerator::loading(Arc::new(MockGenerator::new("Antwort [1].")), gate.clone()),
        gate,
        load,
        started: std::sync::atomic::AtomicBool::new(false),
    }));
    let (data, out) = (temp(), temp());
    let mut args = testdata_args(data.path(), out.path());
    args.push("--answers".into());
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let result = result(out.path());
    let tolerance = std::env::var("KB_EVAL_TIME_TOLERANCE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100.0);
    let near = |value: f64, target: f64| (value - target).abs() <= tolerance;
    let search = &result.search[0].times;
    assert!(search.cold_ms.is_some());
    assert_eq!(search.rest_ms.count, 9);
    assert!(near(search.rest_ms.median.unwrap(), 200.0), "{search:?}");
    let answers = &result.answers.as_ref().unwrap();
    let records = &answers.repeats[0].questions;
    // Questions that found sources go on to the model; the first of those is cold.
    let with_model: Vec<_> = records
        .iter()
        .filter(|r| r.times.first_delta_ms.is_some())
        .collect();
    assert!(with_model.len() >= 2, "{records:?}");
    for r in records {
        assert!(
            near(r.times.sources_ms.unwrap(), 200.0),
            "sources {:?}",
            r.times
        );
    }
    let first = with_model[0];
    let first_is_first = records[0].times.first_delta_ms.is_some();
    assert!(
        near(first.times.first_delta_ms.unwrap(), 600.0),
        "cold {:?}",
        first.times
    );
    for r in &with_model[1..] {
        assert!(
            near(r.times.first_delta_ms.unwrap(), 200.0),
            "warm {:?}",
            r.times
        );
    }
    let t = &answers.times;
    assert!(t.sources.cold_ms.is_some());
    assert_eq!(t.sources.rest_ms.count, 9);
    if first_is_first {
        assert!(near(t.first_delta.cold_ms.unwrap(), 600.0));
        assert!(t.first_delta.rest_ms.max.unwrap() < 600.0 - tolerance);
    }
    eprintln!(
        "N25: search median {:?} ms, sources median {:?} ms, first delta cold {:?} ms / median {:?} ms",
        search.rest_ms.median,
        t.sources.rest_ms.median,
        first.times.first_delta_ms,
        t.first_delta.rest_ms.median
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn callbacks_do_not_wait_for_a_slow_reader() {
    let (data, out) = (temp(), temp());
    let factory = TimedFactory::new(catalogue_answerer());
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    let slow = Box::new(SlowWriter {
        buffer: stderr.clone(),
        delay: Duration::from_millis(200),
    });
    let args = testdata_args(data.path(), out.path());
    let start = Instant::now();
    let ran = run_console(
        &strs(&args),
        &factory,
        CancellationToken::new(),
        &stdout,
        &stderr,
        slow,
    )
    .await;
    let took = start.elapsed();
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let max = *factory.callback_max.lock().unwrap();
    eprintln!("N06 kb-eval: longest callback {max:?}, whole run {took:?} with 200 ms per write");
    assert!(max <= Duration::from_millis(5), "{max:?}");
    // Every ingest line arrives, in the order of the events.
    let expected: Vec<String> = factory
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.status.is_terminal())
        .map(|e| e.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(expected.len(), 7);
    let got: Vec<String> = ran
        .stderr
        .lines()
        .filter(|l| l.starts_with("ingest ") && !l.starts_with("ingest:"))
        .map(|l| l.rsplit(' ').next().unwrap().to_owned())
        .collect();
    assert_eq!(got, expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn each_mode_has_a_pass_and_only_the_first_search_is_cold() {
    let (data, out) = (temp(), temp());
    let factory = FixedFactory::new(catalogue_answerer());
    let mut args = testdata_args(data.path(), out.path());
    args.extend(["--modes".into(), "hybrid,vector,full-text".into()]);
    let ran = run(&strs(&args), &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{}", ran.stderr);
    let modes = [SearchMode::Hybrid, SearchMode::Vector, SearchMode::FullText];
    // One call per question and mode (reranker, rerank_candidates 20), mode by mode.
    let searches = factory.answerer.searches.lock().unwrap().clone();
    assert_eq!(searches.len(), 30);
    for (i, request) in searches.iter().enumerate() {
        assert_eq!(request.mode, modes[i / 10], "call {i}");
        assert_eq!(request.limit, 20);
    }
    let result = result(out.path());
    assert_eq!(
        result.search.iter().map(|p| p.mode).collect::<Vec<_>>(),
        modes
    );
    for pass in &result.search {
        assert_eq!(pass.questions.len(), 10);
        assert!(pass.complete);
    }
    // The first search of the run loads embedder and reranker; the later modes are warm.
    assert!(result.search[0].times.cold_ms.is_some());
    assert_eq!(result.search[0].times.rest_ms.count, 9);
    for pass in &result.search[1..] {
        assert_eq!(pass.times.cold_ms, None);
        assert_eq!(pass.times.rest_ms.count, 10);
    }
}
