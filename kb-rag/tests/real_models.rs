//! With real models and the real `llama-server` (F-I12, ADR 0202): I22, I39 (part with
//! the real server) and I43. Without the variables `RAGOXIDE_TEST_APP_MODELS_DIR` and
//! `RAGOXIDE_TEST_LLAMA_SERVER_DIR` every test here reports "übersprungen" with the name
//! of the missing variable and passes (I46). With both, the server files and the models
//! are checked against `models.toml` first; a wrong file fails the test.
//! `embeddinggemma-2`, `bge-reranker-v2-m3` and `gemma-4-e2b` with drafter are required;
//! `gemma-4-e4b` and `gemma-4-12b` are optional (their parts are skipped if absent).
//!
//! The index is a `MockIndex` over the 357 passages of the embedding test with their
//! stored vectors; embedder and reranker come from `kb-models`, the generator from
//! `kb-llm`. Tests compare structure and citations, never wording. One test runs at a
//! time, and after each no `llama-server` of this run is left; another `llama-server`
//! on the machine does not count (`tests/server_processes.rs`).
//!
//! The server is the program of the runtime `models.toml` lists for this platform
//! (`kb_llm::server_runtime_for_target`, ADR 0304): under macOS the own build in the out
//! folder of `app/bundle/build-llama-server.sh` (ADR 0315), under Windows the program in
//! the unpacked archive. Outside Windows it runs under the
//! watchdog of `kb-llm` as in the app (ADR 0303), built first with
//! `cargo build -p kb-llm --bin kb-llm-watchdog`.

#[path = "real/mod.rs"]
mod real;

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use kb_core::mock::answer_order_violation;
use kb_core::{
    Answer, AnswerEvent, AnswerLevel, AnswerOutcome, AnswerPhase, Answerer, CancellationToken,
    ChatTurn, Embedder, ErrorKind, Generator, PipelineConfig, Reranker, Role, UiLanguage,
};
use kb_rag::{ANSWER_INSTRUCTION, RagAnswerer};
use real::*;

const THREADS: u32 = 8;
const CONTEXT: u32 = 5120;

/// One test with real models at a time, across the tests of this binary.
async fn serial() -> tokio::sync::MutexGuard<'static, ()> {
    static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    SERIAL.lock().await
}

/// Writes a line past the output capture of the test harness.
macro_rules! report {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

struct Pipeline {
    answerer: RagAnswerer,
    generator: Arc<RecordingGenerator>,
    index: TestIndex,
}

fn pipeline(env: &RealEnv, config: PipelineConfig, context: u32) -> Pipeline {
    let embedder: Arc<dyn Embedder> = Arc::new(env.embedder(THREADS as usize));
    let reranker: Arc<dyn Reranker> = Arc::new(env.reranker(RERANKER_ID, THREADS as usize));
    let index = passage_index(embedder.space());
    let generator = Arc::new(RecordingGenerator::new(Arc::new(
        env.generator(context, THREADS),
    )));
    let answerer = RagAnswerer::new(
        embedder,
        Arc::clone(&index.index) as Arc<dyn kb_core::Index>,
        Some(reranker),
        Arc::clone(&generator) as Arc<dyn Generator>,
        config,
    )
    .expect("valid configuration");
    Pipeline {
        answerer,
        generator,
        index,
    }
}

async fn ask(
    answerer: &RagAnswerer,
    question: &str,
    history: &[ChatTurn],
    level: AnswerLevel,
) -> Vec<AnswerEvent> {
    answerer
        .ask(
            question,
            history,
            level,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .expect("question accepted")
        .map(|e| e.expect("no error item"))
        .collect()
        .await
}

fn done(events: &[AnswerEvent]) -> Answer {
    match events.last() {
        Some(AnswerEvent::Done { answer }) => answer.clone(),
        other => panic!("the last event is not Done: {other:?}"),
    }
}

fn sources(events: &[AnswerEvent]) -> usize {
    events
        .iter()
        .find_map(|e| match e {
            AnswerEvent::Sources { hits } => Some(hits.len()),
            _ => None,
        })
        .unwrap_or(0)
}

/// Every marker `[n]` of the text has a citation, and every citation refers to a
/// delivered source.
fn assert_markers_point_to_sources(answer: &Answer, sources: usize) {
    for citation in &answer.citations {
        assert!(
            (1..=sources as u32).contains(&citation.number),
            "citation {} beyond {sources} sources",
            citation.number
        );
        assert!(answer.text.contains(&format!("[{}]", citation.number)));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn i43_questions_follow_up_levels_and_cancel_with_real_models() {
    let Some(env) = RealEnv::get("i43_questions_follow_up_levels_and_cancel_with_real_models")
    else {
        return;
    };
    let _serial = serial().await;
    {
        let p = pipeline(&env, PipelineConfig::default(), CONTEXT);
        let questions = questions();

        // Five of the 52 questions in Fast, case A.
        let mut first = None;
        for question in questions.iter().take(5) {
            let time = Instant::now();
            let events = ask(&p.answerer, &question.text, &[], AnswerLevel::Fast).await;
            assert_eq!(answer_order_violation(&events, false), None, "{events:?}");
            let answer = done(&events);
            assert_eq!(answer.level, AnswerLevel::Fast);
            assert_eq!(answer.outcome, AnswerOutcome::Complete);
            assert_markers_point_to_sources(&answer, sources(&events));
            let cited: Vec<String> = answer
                .citations
                .iter()
                .filter_map(|c| p.index.passage_of.get(&c.chunk.id).cloned())
                .collect();
            report!(
                "I43 Fast: {:.1} s, {} Quellen, Zitate {:?}, rel {:?}: {}",
                time.elapsed().as_secs_f64(),
                sources(&events),
                cited,
                question.relevant,
                question.text
            );
            first.get_or_insert((question.text.clone(), answer));
        }

        // A follow-up runs as case B with a real rewriting call.
        let (question, answer) = first.expect("one answer");
        let history = vec![ChatTurn { question, answer }];
        p.generator.take_requests();
        let follow_up = "Und wer wählt ihn?";
        let events = ask(&p.answerer, follow_up, &history, AnswerLevel::Fast).await;
        assert_eq!(answer_order_violation(&events, true), None, "{events:?}");
        let requests = p.generator.take_requests();
        let rewriting = requests
            .iter()
            .find(|r| r.messages.len() > 2)
            .expect("a rewriting call");
        assert_eq!(rewriting.messages.last().map(|m| m.role), Some(Role::User));
        let answer_prompt = &requests.last().expect("an answer call").messages[1].content;
        report!(
            "I43 Folgefrage (Fall B): Frage im Prompt: {:?}",
            answer_prompt
                .rsplit("Question: ")
                .next()
                .unwrap_or_default()
        );

        // One question in each further level present.
        for level in env
            .levels
            .iter()
            .copied()
            .filter(|l| *l != AnswerLevel::Fast)
        {
            let time = Instant::now();
            let events = ask(&p.answerer, &questions[5].text, &[], level).await;
            assert_eq!(answer_order_violation(&events, false), None, "{events:?}");
            let answer = done(&events);
            assert_eq!(answer.level, level);
            assert_markers_point_to_sources(&answer, sources(&events));
            report!(
                "I43 {level:?}: {:.1} s, {} Zitate",
                time.elapsed().as_secs_f64(),
                answer.citations.len()
            );
        }

        // A cancel in ReadingSources ends the answer at once; the next question shows
        // the wait of the server under ReadingSources (ADR 0171).
        let cancel = CancellationToken::new();
        let mut stream = p
            .answerer
            .ask(
                &questions[6].text,
                &[],
                AnswerLevel::Fast,
                UiLanguage::German,
                cancel.clone(),
            )
            .await
            .expect("question accepted");
        let mut events = Vec::new();
        while let Some(event) = stream.next().await {
            let event = event.expect("no error item");
            let reading = matches!(
                event,
                AnswerEvent::Status {
                    phase: AnswerPhase::ReadingSources,
                    ..
                }
            );
            events.push(event);
            if reading {
                break;
            }
        }
        let time = Instant::now();
        cancel.cancel();
        while let Some(event) = stream.next().await {
            events.push(event.expect("no error item"));
        }
        let cancel_ms = ms(time.elapsed());
        assert_eq!(answer_order_violation(&events, false), None, "{events:?}");
        assert_eq!(done(&events).outcome, AnswerOutcome::Cancelled);
        assert!(cancel_ms < 1000.0, "the cancel took {cancel_ms:.0} ms");
        drop(stream);

        let mut stream = p
            .answerer
            .ask(
                &questions[7].text,
                &[],
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await
            .expect("question accepted");
        let mut reading_since = None;
        let mut wait = None;
        let mut events = Vec::new();
        while let Some(event) = stream.next().await {
            let event = event.expect("no error item");
            match &event {
                AnswerEvent::Status {
                    phase: AnswerPhase::ReadingSources,
                    ..
                } => {
                    reading_since.get_or_insert_with(Instant::now);
                }
                AnswerEvent::Status {
                    phase: AnswerPhase::Writing,
                    ..
                } => wait = reading_since.map(|t| t.elapsed()),
                _ => {}
            }
            events.push(event);
        }
        assert_eq!(answer_order_violation(&events, false), None, "{events:?}");
        report!(
            "I43 Abbruch in ReadingSources: Done nach {cancel_ms:.0} ms; nächste Frage unter ReadingSources {:.1} s",
            wait.unwrap_or(Duration::ZERO).as_secs_f64()
        );
    }
    assert_no_server_left();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn i22_chat_template_tokens_per_level() {
    let Some(env) = RealEnv::get("i22_chat_template_tokens_per_level") else {
        return;
    };
    let _serial = serial().await;
    {
        // Every reranked hit relevant, so that the prompt holds 8 sources if they fit.
        let config = PipelineConfig {
            min_relevance: 0.0,
            ..PipelineConfig::default()
        };
        let p = pipeline(&env, config, CONTEXT);
        let question = &questions()[0].text;
        for level in env.levels.clone() {
            // The prompt as the answerer builds it: cancelled once the model reads it.
            p.generator.take_requests();
            let cancel = CancellationToken::new();
            let mut stream = p
                .answerer
                .ask(question, &[], level, UiLanguage::German, cancel.clone())
                .await
                .expect("question accepted");
            while let Some(event) = stream.next().await {
                if matches!(
                    event.expect("no error item"),
                    AnswerEvent::Status {
                        phase: AnswerPhase::ReadingSources,
                        ..
                    }
                ) {
                    cancel.cancel();
                }
            }
            drop(stream);
            let mut request = p.generator.take_requests().pop().expect("an answer call");
            let user = request.messages[1].content.clone();
            let sources = user
                .lines()
                .filter(|l| {
                    l.strip_prefix('[')
                        .and_then(|r| r.split_once("] "))
                        .is_some_and(|(n, _)| n.bytes().all(|b| b.is_ascii_digit()))
                })
                .count();
            let generator: &dyn Generator = p.generator.inner.as_ref();
            let instruction = generator
                .count_tokens(level, ANSWER_INSTRUCTION)
                .await
                .expect("counting");
            let counted = generator
                .count_tokens(level, &format!("{ANSWER_INSTRUCTION}\n{user}"))
                .await
                .expect("counting");
            request.max_tokens = Some(16);
            let total = prompt_total(generator, request)
                .await
                .expect("the server reports the prompt tokens");
            let template = i64::from(total) - counted as i64;
            let reserve = i64::from(CONTEXT) - i64::from(total) - 1024;
            report!(
                "I22 {level:?}: Anweisung {instruction} Token; Prompt mit {sources} Quellen gezählt {counted}, vom Server gelesen {total}; Vorlage {template} Token; Reserve zu {CONTEXT} bei max_tokens 1024: {reserve} Token{}",
                if template > 128 {
                    " (Befund für Phase 2: über 128)"
                } else {
                    ""
                }
            );
            assert!(total > 0 && counted > 0 && instruction > 0);
        }
    }
    assert_no_server_left();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn i39_prompt_over_the_context_of_the_real_server() {
    let Some(env) = RealEnv::get("i39_prompt_over_the_context_of_the_real_server") else {
        return;
    };
    let _serial = serial().await;
    {
        // The generator starts with 2,048 tokens, the configuration stays at 5,120 and
        // passes `validate`; eight full sources make the prompt longer than 1,024.
        let embedder: Arc<dyn Embedder> = Arc::new(env.embedder(THREADS as usize));
        let index = full_chunk_index(embedder.space(), 8, 1600);
        let config = PipelineConfig {
            min_similarity: -1.0,
            ..PipelineConfig::default()
        };
        let generator: Arc<dyn Generator> = Arc::new(env.generator(2048, THREADS));
        let answerer = RagAnswerer::new(embedder, index, None, generator, config)
            .expect("valid configuration");
        let events = ask(&answerer, &questions()[0].text, &[], AnswerLevel::Fast).await;
        assert_eq!(answer_order_violation(&events, false), None, "{events:?}");
        assert_eq!(sources(&events), 8);
        match done(&events).outcome {
            AnswerOutcome::Failed { kind, message } => {
                assert_eq!(kind, ErrorKind::InvalidInput, "{message}");
                report!("I39 echter Server mit 2.048 Token: Failed InvalidInput: {message}");
            }
            other => panic!("expected Failed with InvalidInput, got {other:?}"),
        }
    }
    assert_no_server_left();
}
