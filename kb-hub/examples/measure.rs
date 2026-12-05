//! Measurements for the report (D45), without target values.
//!
//! `cargo run --release -p kb-hub --example measure-hub -- <work folder> [<model folder>]`
//!
//! In `<work folder>` (it should be empty; about 4 GB are written and removed again) it
//! measures hashing, copying and downloading of a 1 GB file through the local test
//! server, and the growth of the private memory meanwhile. With `<model folder>` (layout
//! `<id>/<path>`, never written) it also measures `missing(Supported, Fast)` over hard
//! links of its files, at the first start without and at the second with the cache.

#[path = "../tests/support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use kb_core::{AnswerLevel, CancellationToken, HardwareTier, ModelHub};
use kb_hub::{LocalModelHub, TestOptions};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;
const GB: u64 = 1 << 30;

fn private_bytes() -> u64 {
    memory_stats::memory_stats().map_or(0, |m| m.virtual_mem as u64)
}

fn rate(bytes: u64, took: Duration) -> String {
    format!(
        "{:.0} MB/s ({took:.2?})",
        bytes as f64 / 1e6 / took.as_secs_f64()
    )
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    let mut args = std::env::args().skip(1);
    let work = PathBuf::from(args.next().expect("work folder"));
    let shared = args.next().map(PathBuf::from);
    std::fs::create_dir_all(&work).unwrap();

    let server = Server::start();
    let mut models = standard_models();
    let big = Content::generated(GB, 1);
    find(&mut models, "fast-test").file_mut("fast.gguf").content = big;
    serve_models(&server, &models);
    let manifest = manifest(&models);
    let package = work.join("package");
    write_models(&package, &models);

    let baseline = private_bytes();
    let peak = Arc::new(AtomicU64::new(baseline));
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let (peak, stop) = (Arc::clone(&peak), Arc::clone(&stop));
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                peak.fetch_max(private_bytes(), Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };

    let copied = work.join("copied");
    let hub = hub_with(manifest.clone(), &copied, server.network(), patient(), None);
    let started = Instant::now();
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        Some(package.clone()),
        Arc::new(|_| {}),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    println!(
        "copy 1 GB (with hashing while writing): {}",
        rate(GB, started.elapsed())
    );

    std::fs::remove_file(copied.join("partial files").join("checksums.json")).unwrap();
    let hub = hub_with(manifest.clone(), &copied, server.network(), patient(), None);
    let started = Instant::now();
    hub.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
    println!(
        "hash (missing without cache, {} bytes): {}",
        hub.checksum_bytes_read(),
        rate(hub.checksum_bytes_read(), started.elapsed())
    );

    let downloaded = work.join("downloaded");
    let hub = hub_with(manifest, &downloaded, server.network(), patient(), None);
    let started = Instant::now();
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        None,
        Arc::new(|_| {}),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    println!(
        "download 1 GB from the local server: {}",
        rate(GB, started.elapsed())
    );
    stop.store(true, Ordering::SeqCst);
    sampler.join().unwrap();
    println!(
        "growth of the private memory: {:.1} MB",
        peak.load(Ordering::SeqCst).saturating_sub(baseline) as f64 / 1e6
    );
    for dir in [&package, &copied, &downloaded] {
        std::fs::remove_dir_all(dir).unwrap();
    }

    if let Some(shared) = shared {
        measure_shared(&shared, &work.join("linked")).await;
    }
}

async fn measure_shared(shared: &Path, own: &Path) {
    let manifest = real_manifest();
    for model in &manifest.models {
        for file in &model.files {
            let from = target(shared, &model.id, &file.path);
            if from.is_file() {
                let to = target(own, &model.id, &file.path);
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                if std::fs::hard_link(&from, &to).is_err() {
                    std::fs::copy(&from, &to).unwrap();
                }
            }
        }
    }
    let options = || TestOptions {
        network: Some(resolving_to(closed_port())),
        ..TestOptions::default()
    };
    for start in ["first start (no cache)", "second start (cache)"] {
        let hub =
            LocalModelHub::with_test_options(manifest.clone(), own.to_owned(), options()).unwrap();
        let started = Instant::now();
        let missing = hub.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
        let took = started.elapsed();
        println!(
            "missing(Supported, Fast), {start}: {took:.2?}, {} bytes hashed, {} files missing",
            hub.checksum_bytes_read(),
            missing.len()
        );
    }
    // The answer model of the fast level alone (Gemma 4 E2B in models.toml).
    let fast = manifest.answer_model(SUPPORTED, AnswerLevel::Fast).unwrap();
    let file = fast.files.iter().max_by_key(|f| f.size_bytes).unwrap();
    std::fs::remove_file(own.join("partial files").join("checksums.json")).unwrap();
    let path = target(own, &fast.id, &file.path);
    if path.is_file() {
        let size = std::fs::metadata(&path).unwrap().len();
        let started = Instant::now();
        assert_eq!(sha256_of_file(&path), file.sha256.clone().unwrap());
        println!(
            "hash {} ({size} bytes): {}",
            file.path,
            rate(size, started.elapsed())
        );
    }
    std::fs::remove_dir_all(own).unwrap();
}
