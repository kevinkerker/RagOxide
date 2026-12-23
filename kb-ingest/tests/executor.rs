//! The executor, memory and the files themselves (H46 to H48), and the measurements of
//! H56 (ignored by default, run with `--ignored`).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use futures::future::{Either, select};
use kb_core::*;

const MB: u64 = 1024 * 1024;
const BIG: u64 = 512 * MB;

fn big_file(path: &Path, bytes: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::File::create(path).unwrap().set_len(bytes).unwrap();
}

/// 10,000 files with an unsupported extension: listed, never processed.
fn listed_only(lib: &Lib, dir: &str, count: usize) {
    for i in 0..count {
        let path = lib.p(&format!("{dir}\\teil-{}\\datei-{i}.txt", i / 1000));
        if i % 1000 == 0 {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
        }
        fs::write(path, b"x").unwrap();
    }
}

/// Runs `work` on a runtime with one thread next to a task that ticks every 10 ms;
/// returns the longest gap between two ticks.
fn longest_tick_gap<F>(work: impl FnOnce() -> F) -> Duration
where
    F: std::future::Future<Output = ()>,
{
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    rt.block_on(async {
        let done = Arc::new(AtomicBool::new(false));
        let gap = Arc::new(Mutex::new(Duration::ZERO));
        let ticker = {
            let (done, gap) = (Arc::clone(&done), Arc::clone(&gap));
            tokio::spawn(async move {
                let mut last = Instant::now();
                while !done.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    let now = Instant::now();
                    let mut longest = gap.lock().unwrap();
                    *longest = (*longest).max(now - last);
                    last = now;
                }
            })
        };
        // Let the ticker start.
        tokio::time::sleep(Duration::from_millis(20)).await;
        work().await;
        done.store(true, Ordering::SeqCst);
        ticker.await.unwrap();
        *gap.lock().unwrap()
    })
}

/// Runs `future` until it ends or `limit` passes (then it is cancelled through `token`).
async fn run_for<T>(
    future: impl std::future::Future<Output = T>,
    token: CancellationToken,
    limit: Duration,
) {
    let future = Box::pin(future);
    let timer = Box::pin(tokio::time::sleep(limit));
    if let Either::Right((_, future)) = select(future, timer).await {
        token.cancel();
        future.await;
    }
}

/// The limit of H46 for a gap of the ticker: 50 ms on Windows (ADR 0258); elsewhere at
/// least 50 ms and at most twice the longest gap of the same ticker without work of H
/// (H46-mac, ADR 0317: on the macOS runners of the CI even that gap is 55 to 109 ms).
fn h46_limit(idle: Duration) -> Duration {
    let floor = Duration::from_millis(50);
    if cfg!(windows) {
        floor
    } else {
        floor.max(idle * 2)
    }
}

#[test]
fn h46_limit_is_relative_to_the_idle_gap_outside_windows() {
    let ms = Duration::from_millis;
    assert_eq!(h46_limit(ms(10)), ms(50));
    if cfg!(windows) {
        assert_eq!(h46_limit(ms(100)), ms(50));
    } else {
        assert_eq!(h46_limit(ms(25)), ms(50));
        assert_eq!(h46_limit(ms(55)), ms(110));
        assert_eq!(h46_limit(ms(109)), ms(218));
    }
}

/// H46: listing 10,000 files, hashing 512 MB and setting up `watch` leave a runtime with
/// one thread free: a task ticking every 10 ms never waits more than 50 ms, outside
/// Windows more than [`h46_limit`] of the gap measured first without work (H46-mac). The
/// limit holds while other processes load the machine by at most 50 % (ADR 0258).
#[test]
fn h46_the_executor_is_never_blocked() {
    let mut checks = TimeChecks::start("H46");
    // First the same ticker with nothing else on the runtime, so that a gap caused by
    // the machine (timer resolution, load) can be told from one of the crate.
    let idle = longest_tick_gap(|| tokio::time::sleep(Duration::from_millis(1500)));
    let limit = h46_limit(idle);
    let lib = Lib::new();
    listed_only(&lib, "Viele", 10_000);
    big_file(&lib.p("Gross\\pruefordnung.pdf"), BIG);
    let noop: ProgressCallback = Arc::new(|_| {});
    let scope: ScopeCallback = Arc::new(|_| {});

    lib.set_watched(&["Viele"]);
    let ingestor = Arc::clone(&lib.ingestor);
    let (p, s) = (Arc::clone(&noop), Arc::clone(&scope));
    let listing = longest_tick_gap(|| async move {
        let results = ingestor
            .sync(p, s, SyncMode::Normal, CancellationToken::new())
            .await
            .unwrap();
        assert!(results.is_empty());
    });

    lib.set_watched(&["Gross"]);
    let ingestor = Arc::clone(&lib.ingestor);
    let (p, s) = (Arc::clone(&noop), Arc::clone(&scope));
    let hashing = longest_tick_gap(|| async move {
        let token = CancellationToken::new();
        let sync = ingestor.sync(p, s, SyncMode::Normal, token.clone());
        run_for(sync, token, Duration::from_millis(1500)).await;
    });

    lib.set_watched(&["Viele", "Gross"]);
    let ingestor = Arc::clone(&lib.ingestor);
    let watching = longest_tick_gap(|| async move {
        let token = CancellationToken::new();
        let watch = ingestor.watch(noop, scope, token.clone());
        run_for(watch, token, Duration::from_millis(1500)).await;
    });
    println!(
        "H46 longest tick gap: listing {listing:?}, hashing {hashing:?}, watch {watching:?}, \
         idle runtime {idle:?}, limit {limit:?}"
    );
    for (what, gap) in [
        ("listing", listing),
        ("hashing", hashing),
        ("watch", watching),
    ] {
        checks.record(what, gap, limit);
    }
    checks.finish();
}

/// Working set of this process in bytes, read with `tasklist`.
#[cfg(windows)]
fn working_set() -> u64 {
    let output = Command::new("tasklist")
        .args([
            "/FI",
            &format!("PID eq {}", std::process::id()),
            "/FO",
            "CSV",
            "/NH",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    // "name","pid","session","number","1.234 K"
    let field = text.trim().rsplit("\",\"").next().unwrap_or_default();
    let digits: String = field.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<u64>().unwrap_or(0) * 1024
}

/// Resident set of this process in bytes, read with `ps`.
#[cfg(not(windows))]
fn working_set() -> u64 {
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim().parse::<u64>().unwrap_or(0) * 1024
}

/// Hashes a file of 512 MB (a full run over its indexed record) and samples the working
/// set meanwhile; returns the time of the run and the growth of the working set.
fn hash_big_file(lib: &Lib) -> (Duration, u64) {
    let base = working_set();
    let peak = Arc::new(AtomicU64::new(base));
    let done = Arc::new(AtomicBool::new(false));
    let sampler = {
        let (peak, done) = (Arc::clone(&peak), Arc::clone(&done));
        std::thread::spawn(move || {
            while !done.load(Ordering::SeqCst) {
                peak.fetch_max(working_set(), Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(100));
            }
        })
    };
    let start = Instant::now();
    let run = lib.sync_with(SyncMode::Full);
    let took = start.elapsed();
    done.store(true, Ordering::SeqCst);
    sampler.join().unwrap();
    assert!(unchanged(run.status(&lib.p("Gross\\pruefordnung.pdf"))));
    let peak = peak.load(Ordering::SeqCst);
    println!(
        "working set before {:.1} MB, highest while hashing {:.1} MB",
        base as f64 / MB as f64,
        peak as f64 / MB as f64
    );
    assert!(base > 0, "working set could not be read");
    (took, peak.saturating_sub(base))
}

/// H47: hashing 512 MB streams the file: the working set grows by far less than the
/// file. Slow in a debug build (the hash runs unoptimised).
#[test]
fn h47_hashing_512_mb_does_not_load_the_file_slow() {
    let lib = Lib::new();
    big_file(&lib.p("Gross\\pruefordnung.pdf"), BIG);
    lib.set_watched(&["Gross"]);
    assert!(lib.sync().all_indexed());
    let (took, growth) = hash_big_file(&lib);
    println!(
        "H47 hashing 512 MB took {took:?} ({:.0} MB/s), working set grew by {:.1} MB",
        512.0 / took.as_secs_f64(),
        growth as f64 / MB as f64
    );
    assert!(growth < 64 * MB, "{growth}");
}

/// Size, time and hash of every entry below `root`, without following links.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, String> {
    let mut entries = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(list) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in list {
            let entry = entry.unwrap();
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).unwrap();
            let line = if meta.file_type().is_symlink() {
                format!("link {:?}", fs::read_link(&path).ok())
            } else if meta.is_dir() {
                stack.push(path.clone());
                "dir".to_string()
            } else {
                let hash = fs::File::open(&path)
                    .ok()
                    .and_then(|f| content_hash(f).ok());
                format!("{} {:?} {hash:?}", meta.len(), meta.modified().unwrap())
            };
            entries.insert(path, line);
        }
    }
    entries
}

/// H48: no run changes anything in the watched folders.
#[test]
fn h48_the_ingestor_changes_no_file() {
    let lib = Lib::build(
        |p| p.parser = Arc::new(FormatParser::new()),
        |i| i.with_quiet_period(Duration::from_millis(200)),
    );
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.files(&[
        "W\\kaputt.md",
        "W\\notiz.txt",
        "W\\~$sperre.docx",
        "W\\Sub\\tief.md",
        "D\\X\\ziel.md",
    ]);
    lib.write("W\\leer.md", b"");
    #[cfg(windows)]
    {
        lib.attrib("W\\notiz.txt", &["+H"]);
        lib.junction("W\\j", "D\\X");
    }
    lib.set_watched(&["W"]);
    let before = snapshot(&lib.root);
    lib.sync();
    lib.sync_with(SyncMode::Full);
    lib.sync_with(SyncMode::RetryFailed);
    lib.exclude("W\\Sub");
    lib.exclude("W\\fehlt.md");
    lib.sync();
    let watching = lib.start_watch();
    std::thread::sleep(Duration::from_millis(700));
    lib.stop_watch(watching).0.unwrap();
    assert_eq!(snapshot(&lib.root), before);
}

/// H48: while a file of 512 MB is hashed, another program can rename, overwrite and
/// delete it.
#[test]
fn h48_a_file_being_hashed_can_be_renamed_overwritten_and_deleted() {
    for operation in ["rename", "overwrite", "delete"] {
        let lib = Lib::new();
        let path = lib.p("W\\pruefordnung.pdf");
        big_file(&path, BIG);
        lib.set_watched(&["W"]);
        let token = CancellationToken::new();
        let kb = Arc::clone(&lib.kb);
        let (progress, scope, cancel) = (lib.progress(), lib.scope_callback(), token.clone());
        let ingestor = Arc::clone(&lib.ingestor);
        let target = path.clone();
        let done = lib.rt.block_on(async move {
            let sync = Box::pin(kb.sync(progress, scope, SyncMode::Normal, cancel));
            let act = Box::pin(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                assert_eq!(ingestor.hashed_files(), 0, "still hashing");
                let renamed = target.with_file_name("umbenannt.pdf");
                match operation {
                    "rename" => fs::rename(&target, renamed),
                    "overwrite" => fs::write(&target, b"neu"),
                    _ => fs::remove_file(&target),
                }
            });
            match select(sync, act).await {
                Either::Left(_) => panic!("{operation}: the hash ended too soon"),
                Either::Right((result, sync)) => {
                    token.cancel();
                    let _ = sync.await;
                    result
                }
            }
        });
        done.unwrap_or_else(|e| panic!("{operation}: {e}"));
        match operation {
            "rename" => assert!(lib.p("W\\umbenannt.pdf").exists() && !path.exists()),
            "overwrite" => assert_eq!(fs::read(&path).unwrap(), b"neu"),
            _ => assert!(!path.exists()),
        }
    }
}

// ---------------------------------------------------------------- measurements (H56)

/// H56: measurements for the report. Run with `--ignored --nocapture`, in debug and in
/// release.
#[test]
#[ignore = "measurement for the report (H56), run by hand"]
fn h56_measurements() {
    // First run over 1,000 small files with the mock chain.
    let lib = Lib::build(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
    for i in 0..1000 {
        lib.file(&format!("W\\teil-{}\\datei-{i}.md", i / 100));
    }
    lib.set_watched(&["W"]);
    let start = Instant::now();
    let run = lib.sync();
    let took = start.elapsed();
    assert_eq!(run.results.len(), 1000);
    println!(
        "H56 first run over 1,000 files: {took:?}, {:.0} files/s",
        1000.0 / took.as_secs_f64()
    );

    // Second run over 10,000 unchanged files (records found by path key in constant
    // time, see `FastStore`).
    let lib = Lib::build_fast(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
    for i in 0..10_000 {
        let path = lib.p(&format!("W\\teil-{}\\datei-{i}.md", i / 1000));
        if i % 1000 == 0 {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
        }
        fs::write(path, b"x").unwrap();
    }
    lib.set_watched(&["W"]);
    assert_eq!(lib.sync().results.len(), 10_000);
    let hashed = lib.ingestor.hashed_files();
    let start = Instant::now();
    let run = lib.sync();
    let took = start.elapsed();
    assert_eq!(
        run.count(|s| matches!(s, FileStatus::Unchanged { .. })),
        10_000
    );
    println!(
        "H56 second run over 10,000 unchanged files: {took:?}, {} files hashed",
        lib.ingestor.hashed_files() - hashed
    );

    // Hashing 512 MB and the working set meanwhile.
    let lib = Lib::new();
    big_file(&lib.p("Gross\\pruefordnung.pdf"), BIG);
    lib.set_watched(&["Gross"]);
    assert!(lib.sync().all_indexed());
    let (took, growth) = hash_big_file(&lib);
    println!(
        "H56 hashing 512 MB: {took:?}, {:.0} MB/s, working set +{:.1} MB",
        512.0 / took.as_secs_f64(),
        growth as f64 / MB as f64
    );

    // Delay of watch from a change to the terminal state, with the default times.
    let lib = Lib::new();
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(Duration::from_secs(10), |l| l.library().len() == 7));
    let mut delays = Vec::new();
    for f in ["faq.html", "notizen.md", "budget.xlsx"] {
        let rel = format!("W\\{f}");
        let old = lib.record(&rel).unwrap().content_hash;
        let start = Instant::now();
        lib.modify(&rel);
        assert!(lib.wait_for(Duration::from_secs(20), |l| {
            l.record(&rel).unwrap().content_hash != old && l.is_indexed(&rel)
        }));
        delays.push(start.elapsed());
    }
    lib.stop_watch(watching).0.unwrap();
    println!("H56 watch from change to terminal state (quiet period 2 s): {delays:?}");
}
