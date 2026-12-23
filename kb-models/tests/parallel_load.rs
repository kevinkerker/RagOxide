//! Models with external weights (`model.onnx_data`) load correctly when several are
//! built at the same time in one process (C10, loading when built).

mod common;

use std::path::PathBuf;
use std::sync::Barrier;
use std::time::{Duration, Instant};

use common::*;
use kb_models::OnnxEmbedder;

/// Threads that build an embedder at the same moment, per round.
const THREADS: usize = 8;
/// Rounds; without the lock in `load_session` 9 of 40 runs of this test failed on the M6.
const ROUNDS: usize = 25;

/// Eight embedders from eight copies of the test model in folders of different name
/// lengths, built at the same moment, 25 times: every load succeeds. Before the fix,
/// ONNX Runtime mixed up the paths of the external weights of two loads running at the
/// same time (`…/targedels/…/model.onnx_data`) and the load failed with `Error::Model`.
#[test]
fn models_with_external_weights_load_in_parallel() {
    let root = temp_dir();
    let dirs: Vec<PathBuf> = (0..THREADS)
        .map(|i| {
            let dir = root.path().join(format!("m{}", "o".repeat(i * 7)));
            std::fs::create_dir(&dir).unwrap();
            copy_model("tiny-embedding", &dir);
            dir
        })
        .collect();
    let mut failures = Vec::new();
    let mut slowest = Duration::ZERO;
    let start = Instant::now();
    for round in 0..ROUNDS {
        let round_start = Instant::now();
        let barrier = Barrier::new(THREADS);
        let results: Vec<Result<OnnxEmbedder, kb_core::Error>> = std::thread::scope(|s| {
            let handles: Vec<_> = dirs
                .iter()
                .map(|dir| {
                    let barrier = &barrier;
                    s.spawn(move || {
                        barrier.wait();
                        OnnxEmbedder::with_format(
                            &tiny_embedding_model(dir, 768),
                            1,
                            gemma_format(),
                        )
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        slowest = slowest.max(round_start.elapsed());
        failures.extend(
            results
                .into_iter()
                .filter_map(Result::err)
                .map(|e| format!("round {round}: {e}")),
        );
    }
    report!(
        "{THREADS} gleichzeitige Ladevorgänge × {ROUNDS} Runden: {:.0} ms, im Mittel {:.1} ms je Runde, längste Runde {:.1} ms",
        start.elapsed().as_secs_f64() * 1e3,
        start.elapsed().as_secs_f64() * 1e3 / ROUNDS as f64,
        slowest.as_secs_f64() * 1e3
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
