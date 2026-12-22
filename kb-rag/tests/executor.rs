//! The executor stays free (I05), robustness and linear time of the citation check,
//! nothing left behind after many answers (I49).

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::*;
use kb_core::mock::MockEmbedder;
use kb_core::*;

/// Runs `work` on a runtime with one thread next to a task that ticks every
/// millisecond; returns the result and the longest gap between two ticks.
fn with_ticker<T: Send + 'static>(
    work: impl std::future::Future<Output = T> + Send + 'static,
) -> (T, Duration) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async move {
        let longest = Arc::new(AtomicU64::new(0));
        let running = Arc::new(AtomicBool::new(true));
        let ticker = {
            let (longest, running) = (Arc::clone(&longest), Arc::clone(&running));
            tokio::spawn(async move {
                let mut last = Instant::now();
                while running.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                    let now = Instant::now();
                    let gap = u64::try_from((now - last).as_micros()).unwrap_or(u64::MAX);
                    longest.fetch_max(gap, Ordering::SeqCst);
                    last = now;
                }
            })
        };
        // Let the ticker start.
        tokio::time::sleep(Duration::from_millis(5)).await;
        let result = work.await;
        running.store(false, Ordering::SeqCst);
        ticker.await.unwrap();
        (
            result,
            Duration::from_micros(longest.load(Ordering::SeqCst)),
        )
    })
}

/// A 1 MB answer with 20,000 markers, in pieces of about 50 bytes.
fn big_answer() -> Vec<String> {
    let mut text = String::new();
    let mut n = 0;
    while text.len() < 1_000_000 {
        if n < 20_000 {
            text.push_str(&format!("Satz {} mit Beleg [{}]. ", n, n % 8 + 1));
            n += 1;
        } else {
            text.push_str("Weiterer Text ohne Marke. ");
        }
    }
    let chars: Vec<char> = text.chars().collect();
    chars.chunks(50).map(|c| c.iter().collect()).collect()
}

#[test]
fn an_answer_does_not_block_the_executor() {
    // Test data outside the measured run.
    let sources: Vec<SearchHit> = (0..8)
        .map(|i| hit(i, &format!("Wort{i} ").repeat(2000), Some(0.9)))
        .collect();
    let generator = Arc::new(
        ScriptedGenerator::new()
            .reply_pieces(big_answer())
            .yielding(),
    );
    let rag = simple(generator, sources);
    let ((events, elapsed), longest) = with_ticker(async move {
        let started = Instant::now();
        let stream = rag
            .ask(
                QUESTION,
                &[],
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let events = collect(stream).await;
        (events, started.elapsed())
    });
    let done = answer(&events);
    assert_eq!(done.outcome, AnswerOutcome::Complete);
    // One full source fits the prompt; markers on the other seven are removed.
    assert!(done.text.len() > 900_000);
    assert_eq!(done.citations.len(), 1);
    eprintln!("I05: answer of 1 MB in {elapsed:?}, longest tick gap {longest:?}");
    assert!(longest <= Duration::from_millis(50), "tick gap {longest:?}");
}

/// Answers one text as the reply (pieces of 4 KiB) and returns the answer and time.
async fn check_time(text: &str) -> (Answer, Duration) {
    let chars: Vec<char> = text.chars().collect();
    let pieces: Vec<String> = chars.chunks(4096).map(|c| c.iter().collect()).collect();
    let generator = Arc::new(ScriptedGenerator::new().reply_pieces(pieces));
    let rag = simple(generator, hits(8));
    let started = Instant::now();
    let stream = rag
        .ask(
            QUESTION,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let events = collect(stream).await;
    (answer(&events).clone(), started.elapsed())
}

#[tokio::test]
async fn the_citation_check_grows_linearly() {
    let repeat = |unit: &str, size: usize| unit.repeat(size / unit.len() + 1);
    type Make = Box<dyn Fn(usize) -> String>;
    let classes: [(&str, Make); 4] = [
        (
            "plain",
            Box::new(move |s| repeat("Fließtext ohne Klammern. ", s)),
        ),
        ("markers", Box::new(move |s| repeat("[1]", s))),
        ("open", Box::new(move |s| repeat("[", s))),
        (
            "invalid",
            Box::new(move |s| repeat(&format!("[{}] ", "ungültig ".repeat(100)), s)),
        ),
    ];
    for (name, make) in &classes {
        let small = make(100_000);
        let large = make(1_000_000);
        let (answer_small, t_small) = check_time(&small).await;
        let (answer_large, t_large) = check_time(&large).await;
        // Expected results: every class except "markers" stays unchanged.
        assert_eq!(answer_small.text, small, "{name}");
        assert_eq!(answer_large.text, large, "{name}");
        let cited = usize::from(*name == "markers");
        assert_eq!(answer_large.citations.len(), cited);
        let factor = t_large.as_secs_f64() / t_small.as_secs_f64().max(1e-6);
        eprintln!("I49 {name}: 100 KB {t_small:?}, 1 MB {t_large:?}, factor {factor:.1}");
        assert!(t_large < Duration::from_secs(1), "{name}: {t_large:?}");
        assert!(factor <= 20.0, "{name}: factor {factor:.1}");
    }
}

#[tokio::test]
async fn odd_input_does_not_panic() {
    let questions = [
        format!("{QUESTION} {}", "x".repeat(1_000_000)),
        "Frage\0mit NUL".to_owned(),
        "Emoji 🙂👍🏽 und e\u{301} kombiniert".to_owned(),
        "\u{202e}Schreibrichtung\u{202c} \u{2066}isoliert\u{2069}".to_owned(),
    ];
    for question in &questions {
        for history in [vec![], vec![turn(question, question)]] {
            let rag = simple(Arc::new(ScriptedGenerator::new()), hits(3));
            let events = ask_valid(&rag, question, &history, AnswerLevel::Fast).await;
            assert!(matches!(
                answer(&events).outcome,
                AnswerOutcome::Complete | AnswerOutcome::Failed { .. }
            ));
        }
    }
    // Chunks of 100,000 characters: the first is shortened.
    let long: Vec<SearchHit> = (0..3)
        .map(|i| hit(i, &"Prüfung ".repeat(12_500), Some(0.9)))
        .collect();
    let generator = Arc::new(ScriptedGenerator::new());
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, long);
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    assert_eq!(answer(&events).outcome, AnswerOutcome::Complete);
    assert!(
        generator.answer_requests()[0].messages[1]
            .content
            .contains('\u{2026}')
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_left_after_many_answers() {
    let tasks = || {
        tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks()
    };
    let before = tasks();
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::new(64));
    let index: Arc<dyn Index> = Arc::new(FixedIndex::new(hits(3)));
    let generator = Arc::new(ScriptedGenerator::new().hanging_after(4));
    let complete = Arc::new(ScriptedGenerator::new());
    {
        let rag = answerer(
            Arc::clone(&embedder),
            Arc::clone(&index),
            None,
            Arc::clone(&complete) as Arc<dyn Generator>,
            PipelineConfig::default(),
        );
        for _ in 0..200 {
            ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
        }
        let rag = answerer(
            Arc::clone(&embedder),
            Arc::clone(&index),
            None,
            Arc::clone(&generator) as Arc<dyn Generator>,
            PipelineConfig::default(),
        );
        for _ in 0..200 {
            let cancel = CancellationToken::new();
            let mut stream = rag
                .ask(
                    QUESTION,
                    &[],
                    AnswerLevel::Fast,
                    UiLanguage::German,
                    cancel.clone(),
                )
                .await
                .unwrap();
            let mut events = read_until(&mut stream, Duration::from_secs(1), |e| {
                last_phase(e) == Some(AnswerPhase::ReadingSources)
            })
            .await;
            let (rest, _) = cancel_and_finish(&mut stream, &cancel).await;
            events.extend(rest);
            assert_valid(&events, false);
            assert_eq!(answer(&events).outcome, AnswerOutcome::Cancelled);
        }
    }
    assert_eq!(tasks(), before);
    assert_eq!(Arc::strong_count(&embedder), 1);
    assert_eq!(Arc::strong_count(&index), 1);
    assert_eq!(Arc::strong_count(&generator), 1);
    assert_eq!(Arc::strong_count(&complete), 1);
    assert_eq!(generator.in_flight(), 0);
}
