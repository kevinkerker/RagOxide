//! Measurement program for README and report (I44, I45): quality at the 52 questions of
//! the embedding test and the times of an answer, with real models and the real server.
//!
//! - I44: share of questions whose relevant passage (`rel`) is among `Sources`, at
//!   place 1 and among the first five after reranking, each with 5, 10 and 20
//!   candidates, for `bge-reranker-v2-m3`, `gte-multilingual-reranker-base` (if present)
//!   and without reranker; the distribution of the scores of the right and of the best
//!   wrong passage (`neg`) per reranker and of the cosine without reranker, with a
//!   proposal for `min_relevance` and `min_similarity`; the share of citations on a
//!   `rel` passage and of answers with at least one citation (Fast).
//! - I45: time to `Sources` (embedding, search, reranking) with 5, 10 and 20 candidates
//!   per reranker, number and duration of the counting calls, time to the first `Delta`
//!   and to `Done`, with eight full sources; processor, machine with memory, date,
//!   load, other `llama-server` processes on the machine and the layers on the GPU as
//!   the running server got them (`-ngl`, `-ngld`; `all` with Metal on macOS, `0` on
//!   Windows; ADR 0301).
//!
//! The index is a `MockIndex` with `vector_weight` 0.5 (fusion constant 60, no
//! stemming): the numbers are not those of the app's index. Needs the folders of F-I12
//! (`RAGOXIDE_TEST_APP_MODELS_DIR`, `RAGOXIDE_TEST_LLAMA_SERVER_DIR`); the files are
//! checked against `models.toml` first. Without them it reports what is missing and
//! ends. Run it with a warm file cache and nothing else heavy on the machine:
//!
//! ```text
//! cargo build --release -p kb-llm --bin kb-llm-watchdog   # outside Windows
//! cargo run --release -p kb-rag --example measure-rag -- [threads] [answered questions]
//! ```
//!
//! Outside Windows the server runs under the watchdog of `kb-llm` as in the app
//! (ADR 0303); the program finds it next to itself in the build folder.

#[path = "../tests/real/mod.rs"]
mod real;

use std::collections::HashMap;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use kb_core::{
    AnswerEvent, AnswerLevel, Answerer, CancellationToken, Embedder, Generator, Index,
    PipelineConfig, Reranker, SearchHit, SearchRequest, UiLanguage,
};
use kb_rag::RagAnswerer;
use real::*;

const CONTEXT: u32 = 5120;
const CANDIDATES: [u32; 3] = [5, 10, 20];

fn today() -> String {
    #[cfg(windows)]
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", "Get-Date -Format yyyy-MM-dd"])
        .output();
    #[cfg(not(windows))]
    let output = Command::new("date").arg("+%Y-%m-%d").output();
    output
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn percent(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        f64::NAN
    } else {
        100.0 * part as f64 / whole as f64
    }
}

/// Min, 5 %, 10 %, 25 %, median, 75 % and max of `values`.
fn distribution(values: &[f64]) -> String {
    [0.0, 0.05, 0.1, 0.25, 0.5, 0.75, 1.0]
        .iter()
        .map(|q| format!("{:.3}", quantile(values, *q)))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Proposal for a threshold: the 5 % quantile of the right passages, rounded down to
/// 0.05, so that about 95 % of the right passages stay relevant.
fn proposal(right: &[f64]) -> f64 {
    (quantile(right, 0.05) * 20.0).floor() / 20.0
}

fn cosine(a: &[f32], b: &[f32]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| f64::from(*x) * f64::from(*y))
        .sum()
}

struct Setup {
    threads: u32,
    embedder: Arc<TimedEmbedder>,
    rerankers: Vec<(&'static str, Option<Arc<TimedReranker>>)>,
    generator: Arc<RecordingGenerator>,
}

impl Setup {
    fn answerer(
        &self,
        index: Arc<dyn Index>,
        reranker: Option<&Arc<TimedReranker>>,
        config: PipelineConfig,
    ) -> RagAnswerer {
        RagAnswerer::new(
            Arc::clone(&self.embedder) as Arc<dyn Embedder>,
            index,
            reranker.map(|r| Arc::clone(r) as Arc<dyn Reranker>),
            Arc::clone(&self.generator) as Arc<dyn Generator>,
            config,
        )
        .expect("valid configuration")
    }
}

/// Whether a hit counts as relevant by the rule of the answerer (F-I3).
fn relevant(hit: &SearchHit, config: &PipelineConfig) -> bool {
    match (hit.rerank_score, hit.vector_score) {
        (Some(score), _) => score >= config.min_relevance,
        (None, Some(similarity)) => similarity >= config.min_similarity,
        (None, None) => false,
    }
}

async fn retrieval(setup: &Setup, index: &TestIndex) {
    let questions = questions();
    println!("\n## I44 Trefferquote (52 Fragen, Startwerte, max_sources 8)\n");
    println!(
        "| Reranker | Kandidaten | rel unter Sources | rel auf Platz 1 | rel unter den ersten 5 |"
    );
    println!("| --- | --- | --- | --- | --- |");
    for (name, reranker) in &setup.rerankers {
        let candidates: &[u32] = if reranker.is_some() {
            &CANDIDATES
        } else {
            &[0]
        };
        for &n in candidates {
            let config = PipelineConfig {
                rerank_candidates: n.max(1),
                ..PipelineConfig::default()
            };
            let answerer = setup.answerer(
                Arc::clone(&index.index) as Arc<dyn Index>,
                reranker.as_ref(),
                config.clone(),
            );
            let (mut in_sources, mut first, mut five) = (0, 0, 0);
            for question in &questions {
                let hits = answerer
                    .search(
                        &SearchRequest::new(&question.text, config.max_sources),
                        CancellationToken::new(),
                    )
                    .await
                    .expect("search");
                let is_rel = |hit: &SearchHit| {
                    index
                        .passage_of
                        .get(&hit.chunk.id)
                        .is_some_and(|id| question.relevant.contains(id))
                };
                in_sources += usize::from(hits.iter().filter(|h| relevant(h, &config)).any(is_rel));
                first += usize::from(hits.first().is_some_and(is_rel));
                five += usize::from(hits.iter().take(5).any(is_rel));
            }
            let total = questions.len();
            let label = if reranker.is_some() {
                n.to_string()
            } else {
                "–".into()
            };
            println!(
                "| {name} | {label} | {:.1} % | {:.1} % | {:.1} % |",
                percent(in_sources, total),
                percent(first, total),
                percent(five, total)
            );
        }
    }
    println!("\nMit 5 Kandidaten holt der Index max(max_sources, rerank_candidates) = 8 Treffer.");

    println!("\n## I44 Verteilung der Scores (min | 5 % | 10 % | 25 % | Median | 75 % | max)\n");
    for (name, reranker) in &setup.rerankers {
        let (mut right, mut wrong) = (Vec::new(), Vec::new());
        for question in &questions {
            let rel: Vec<_> = question
                .relevant
                .iter()
                .filter_map(|id| index.chunks.get(id).cloned())
                .collect();
            let neg: Vec<_> = question
                .wrong
                .iter()
                .filter_map(|id| index.chunks.get(id).cloned())
                .collect();
            let scores: Vec<f64> = match reranker {
                Some(reranker) => {
                    let chunks: Vec<_> = rel.iter().chain(&neg).cloned().collect();
                    reranker
                        .rerank(&question.text, &chunks, CancellationToken::new())
                        .await
                        .expect("rerank")
                        .into_iter()
                        .map(f64::from)
                        .collect()
                }
                None => {
                    let query = setup
                        .embedder
                        .embed_query(&question.text)
                        .await
                        .expect("embedding");
                    let vectors = passage_vectors();
                    let position: HashMap<_, _> = passages()
                        .into_iter()
                        .enumerate()
                        .map(|(i, p)| (p.id, i))
                        .collect();
                    question
                        .relevant
                        .iter()
                        .chain(&question.wrong)
                        .filter(|id| index.chunks.contains_key(*id))
                        .map(|id| cosine(&query, &vectors[position[id]]))
                        .collect()
                }
            };
            let (r, w) = scores.split_at(rel.len().min(scores.len()));
            if let Some(best) = r.iter().copied().reduce(f64::max) {
                right.push(best);
            }
            if let Some(best) = w.iter().copied().reduce(f64::max) {
                wrong.push(best);
            }
        }
        let what = if reranker.is_some() {
            "rerank_score"
        } else {
            "Kosinus"
        };
        println!(
            "- {name}, {what}, richtige Stelle: {}",
            distribution(&right)
        );
        println!(
            "- {name}, {what}, beste falsche Stelle: {}",
            distribution(&wrong)
        );
        let threshold = if reranker.is_some() {
            "min_relevance"
        } else {
            "min_similarity"
        };
        println!(
            "- Vorschlag {threshold} für {name}: {:.2} (5-%-Quantil der richtigen Stelle, abgerundet auf 0,05)",
            proposal(&right)
        );
    }
}

/// One answer with its times.
struct Timed {
    to_sources: Duration,
    first_delta: Option<Duration>,
    done: Duration,
    counts: Vec<Duration>,
    sources: usize,
    events: Vec<AnswerEvent>,
}

async fn timed_answer(setup: &Setup, answerer: &RagAnswerer, question: &str) -> Timed {
    setup.generator.counts.take();
    let begin = Instant::now();
    let mut stream = answerer
        .ask(
            question,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .expect("question accepted");
    let (mut to_sources, mut first_delta, mut sources) = (Duration::ZERO, None, 0);
    let mut events = Vec::new();
    while let Some(event) = stream.next().await {
        let event = event.expect("no error item");
        match &event {
            AnswerEvent::Sources { hits } => {
                to_sources = begin.elapsed();
                sources = hits.len();
            }
            AnswerEvent::Delta { .. } => {
                first_delta.get_or_insert_with(|| begin.elapsed());
            }
            _ => {}
        }
        events.push(event);
    }
    Timed {
        to_sources,
        first_delta,
        done: begin.elapsed(),
        counts: setup.generator.counts.take(),
        sources,
        events,
    }
}

async fn citations(setup: &Setup, index: &TestIndex, answered: usize) {
    let questions = questions();
    let bge = setup.rerankers.first().and_then(|(_, r)| r.as_ref());
    let answerer = setup.answerer(
        Arc::clone(&index.index) as Arc<dyn Index>,
        bge,
        PipelineConfig::default(),
    );
    let (mut cited, mut on_rel, mut with_citation, mut answers) = (0, 0, 0, 0);
    for question in questions.iter().take(answered) {
        let timed = timed_answer(setup, &answerer, &question.text).await;
        let Some(AnswerEvent::Done { answer }) = timed.events.last() else {
            continue;
        };
        answers += 1;
        with_citation += usize::from(!answer.citations.is_empty());
        for citation in &answer.citations {
            cited += 1;
            on_rel += usize::from(
                index
                    .passage_of
                    .get(&citation.chunk.id)
                    .is_some_and(|id| question.relevant.contains(id)),
            );
        }
    }
    println!(
        "\n## I44 Zitate (Stufe Schnell, {RERANKER_ID}, 20 Kandidaten, {answers} Antworten)\n"
    );
    println!(
        "- Zitate auf einer rel-Passage: {on_rel} von {cited} = {:.1} %",
        percent(on_rel, cited)
    );
    println!(
        "- Antworten mit mindestens einem Zitat: {with_citation} von {answers} = {:.1} %",
        percent(with_citation, answers)
    );
}

async fn times(setup: &Setup) {
    let questions = questions();
    let index: Arc<dyn Index> = full_chunk_index(setup.embedder.space(), 40, 1600);
    println!(
        "\n## I45 Zeiten (Stufe Schnell, {} Threads, 8 volle Quellen zu rund 1.600 Zeichen)\n",
        setup.threads
    );
    println!("| Reranker | Kandidaten | Embedding ms | Suche ms | Reranking ms | bis Sources ms |");
    println!("| --- | --- | --- | --- | --- | --- |");
    let config = |n: u32| PipelineConfig {
        rerank_candidates: n,
        min_relevance: 0.0,
        min_similarity: -1.0,
        ..PipelineConfig::default()
    };
    for (name, reranker) in setup.rerankers.iter().filter(|(_, r)| r.is_some()) {
        let timed_index = Arc::new(TimedIndex {
            inner: Arc::clone(&index),
            calls: Calls::default(),
        });
        for n in CANDIDATES {
            let answerer = setup.answerer(
                Arc::clone(&timed_index) as Arc<dyn Index>,
                reranker.as_ref(),
                config(n),
            );
            let reranker = reranker.as_ref().expect("reranker");
            setup.embedder.calls.take();
            reranker.calls.take();
            timed_index.calls.take();
            let mut total = Vec::new();
            for question in questions.iter().take(5) {
                let begin = Instant::now();
                answerer
                    .search(
                        &SearchRequest::new(&question.text, 8),
                        CancellationToken::new(),
                    )
                    .await
                    .expect("search");
                total.push(ms(begin.elapsed()));
            }
            let med = |calls: &Calls| median(&calls.take().into_iter().map(ms).collect::<Vec<_>>());
            println!(
                "| {name} | {n} | {:.0} | {:.0} | {:.0} | {:.0} |",
                med(&setup.embedder.calls),
                med(&timed_index.calls),
                med(&reranker.calls),
                median(&total)
            );
        }
    }
    println!("\nMedian über 5 Fragen.\n");
    println!(
        "| Reranker | Quellen | bis Sources s | Zählaufrufe | Zählen gesamt s | erstes Delta s | Done s |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- |");
    for (name, reranker) in setup.rerankers.iter().filter(|(_, r)| r.is_some()) {
        let answerer = setup.answerer(Arc::clone(&index), reranker.as_ref(), config(20));
        let timed = timed_answer(setup, &answerer, &questions[0].text).await;
        println!(
            "| {name} | {} | {:.2} | {} | {:.2} | {} | {:.2} |",
            timed.sources,
            timed.to_sources.as_secs_f64(),
            timed.counts.len(),
            timed.counts.iter().sum::<Duration>().as_secs_f64(),
            timed
                .first_delta
                .map_or("–".into(), |d| format!("{:.2}", d.as_secs_f64())),
            timed.done.as_secs_f64()
        );
    }
}

/// The layers on the GPU as the running server got them: `-ngl` and `-ngld` from its
/// command line (on macOS that of the watchdog, which holds the server's switches).
fn gpu_layers(llama: &kb_llm::LlamaGenerator) {
    let Some(pid) = llama.server_pid() else {
        println!("\n- GPU-Schichten: kein Server geladen");
        return;
    };
    let line = command_line(pid);
    let model = switch_value(&line, "-ngl").unwrap_or("–");
    let drafter = switch_value(&line, "-ngld").unwrap_or("–");
    let note = match model {
        "all" => "alle Schichten auf der GPU über Metal",
        "0" => "nur CPU",
        _ => "Schichten teilweise auf der GPU",
    };
    println!("\n- GPU-Schichten des Servers: `-ngl {model}`, `-ngld {drafter}` ({note})");
}

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let threads: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(8);
    let answered: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(52);
    let Some(env) = RealEnv::get("measure-rag") else {
        eprintln!("Die Messung braucht {MODELS_VAR} und {SERVER_VAR} (F-I12); nichts gemessen.");
        return;
    };
    println!("# Messprotokoll kb-rag\n");
    println!("- Prozessor: {}", processor());
    println!("- Maschine: {}", machine());
    println!(
        "- System: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    println!("- Datum: {}", today());
    println!("- Last vor dem Lauf: {}", system_load());
    println!(
        "- Andere llama-server auf dem Rechner (nicht aus diesem Lauf): {}",
        foreign_servers()
    );
    println!("- Threads: {threads}");

    {
        let embedder = Arc::new(TimedEmbedder {
            inner: Arc::new(env.embedder(threads as usize)),
            calls: Calls::default(),
        });
        let timed = |id| {
            Arc::new(TimedReranker {
                inner: Arc::new(env.reranker(id, threads as usize)),
                calls: Calls::default(),
            })
        };
        let mut rerankers = vec![(RERANKER_ID, Some(timed(RERANKER_ID)))];
        if env.has_fallback_reranker {
            rerankers.push((FALLBACK_RERANKER_ID, Some(timed(FALLBACK_RERANKER_ID))));
        }
        rerankers.push(("ohne Reranker", None));
        let llama = Arc::new(env.generator(CONTEXT, threads));
        let generator = Arc::new(RecordingGenerator::new(
            Arc::clone(&llama) as Arc<dyn Generator>
        ));
        let setup = Setup {
            threads,
            embedder,
            rerankers,
            generator,
        };
        let index = passage_index(setup.embedder.space());
        retrieval(&setup, &index).await;
        citations(&setup, &index, answered).await;
        gpu_layers(&llama);
        times(&setup).await;
        println!("\n- Last nach dem Lauf: {}", system_load());
    }
    assert_no_server_left();
    println!("- Kein llama-server dieses Laufs läuft mehr.");
}
