//! Cancelling, overlapping calls, dropping the hub, the pace of events and a free
//! executor (D05, D11, D32, D33, D36).

mod support;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use kb_core::mock::Gate;
use kb_core::{AnswerLevel, CancellationToken, Error, HardwareTier, ModelFileStatus, ModelHub};
use kb_hub::LocalModelHub;
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;
const FAST: AnswerLevel = AnswerLevel::Fast;

fn len(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|m| m.len())
}

/// Waits until the length of `path` stays the same for `still`, at most `limit`;
/// returns the time it took until the last change. Every change goes to the output of
/// the test, so a failure shows how the file grew.
async fn settles(path: &Path, still: Duration, limit: Duration) -> Option<Duration> {
    let started = Instant::now();
    let mut last = len(path);
    let mut changed = Instant::now();
    while started.elapsed() < limit {
        tokio::time::sleep(Duration::from_millis(20)).await;
        let now = len(path);
        if now != last {
            println!(
                "settles: {} from {last:?} to {now:?} bytes after {:?}",
                path.display(),
                started.elapsed()
            );
            last = now;
            changed = Instant::now();
        } else if changed.elapsed() >= still {
            return Some(changed - started);
        }
    }
    None
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn progress_comes_every_second_at_most_twenty_times_and_never_falls() {
    let server = Server::start();
    let mut models = standard_models();
    let content = Content::generated(50 << 20, 41);
    find(&mut models, "fast-test").file_mut("fast.gguf").content = content.clone();
    serve_models(&server, &models);
    let path = url_path("fast-test", "fast.gguf");
    // 50 MB in about 3 s, with a stop of 1.5 s in the middle that must stay silent.
    let gate = Gate::new();
    server.file_with(
        &path,
        content,
        vec![Plan {
            throttle: Some(16 << 20),
            pause_at: Some((25 << 20, gate.clone())),
            ..Plan::default()
        }],
    );
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let recorder = Recorder::default();
    let call = {
        let hub = Arc::clone(&hub);
        let callback = recorder.callback();
        tokio::spawn(async move {
            hub.provide(SUPPORTED, FAST, None, callback, CancellationToken::new())
                .await
        })
    };
    let part = partial(dir.path(), "fast-test", "fast.gguf");
    assert!(wait_for(Duration::from_secs(30), || len(&part) == Some(25 << 20)).await);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let during = recorder.len();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(recorder.len(), during, "no event while no bytes come");
    gate.open();
    call.await.unwrap().unwrap();

    let timed: Vec<(Instant, u64)> = recorder
        .timed()
        .into_iter()
        .filter(|(_, e)| e.file == "fast.gguf")
        .filter_map(|(t, e)| done_bytes(&e.status).map(|d| (t, d)))
        .collect();
    assert!(timed.len() > 10, "{}", timed.len());
    assert!(
        timed.windows(2).all(|w| w[1].1 > w[0].1),
        "done_bytes rises"
    );
    for (i, (start, _)) in timed.iter().enumerate() {
        let within = timed[i..]
            .iter()
            .take_while(|(t, _)| *t < *start + Duration::from_secs(1))
            .count();
        assert!(within <= 20, "{within} events within one second");
    }
    // While bytes arrive (all gaps except the stop), an event at least every second.
    let gaps: Vec<Duration> = timed.windows(2).map(|w| w[1].0 - w[0].0).collect();
    let long: Vec<_> = gaps
        .iter()
        .filter(|g| **g > Duration::from_secs(1))
        .collect();
    assert!(
        long.len() <= 1,
        "only the stop is longer than a second: {long:?}"
    );
    assert_eq!(
        recorder.of("fast-test", "fast.gguf").last(),
        Some(&ModelFileStatus::Ready)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_token_cancelled_before_the_call_writes_nothing() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let base = temp();
    let dir = base.path().join("Modelle");
    let hub = support::hub(manifest(&models), &dir, &server);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let recorder = Recorder::default();
    let result = hub
        .provide(SUPPORTED, FAST, None, recorder.callback(), cancel)
        .await;
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(!dir.exists());
    assert_eq!(recorder.len(), 0);
    assert!(server.all_requests().is_empty());
}

/// Starts `provide` for a hub whose file `fast.gguf` is large, waits until `ready`
/// holds, cancels and checks the call ends within a second and sends nothing after.
async fn cancel_within_a_second(
    hub: Arc<LocalModelHub>,
    source: Option<std::path::PathBuf>,
    ready: impl FnMut() -> bool,
) {
    let cancel = CancellationToken::new();
    let recorder = Recorder::default();
    let call = {
        let callback = recorder.callback();
        let cancel = cancel.clone();
        tokio::spawn(async move { hub.provide(SUPPORTED, FAST, source, callback, cancel).await })
    };
    assert!(wait_for(Duration::from_secs(120), ready).await);
    let started = Instant::now();
    cancel.cancel();
    assert!(matches!(call.await.unwrap(), Err(Error::Cancelled)));
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    let after = recorder.len();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(recorder.len(), after, "no event after the return");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cancel_ends_hashing_copying_and_downloading_of_1_gb_within_a_second() {
    let server = Server::start();
    let mut models = standard_models();
    let big = Content::generated(1 << 30, 51);
    find(&mut models, "fast-test").file_mut("fast.gguf").content = big.clone();
    serve_models(&server, &models);
    let manifest = manifest(&models);

    // Hashing a file found under its target name (no cache yet, so it is hashed).
    let dir = temp();
    write_models(dir.path(), &models);
    let found = target(dir.path(), "fast-test", "fast.gguf");
    let hub = Arc::new(hub_with(
        manifest.clone(),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let watch = Arc::clone(&hub);
    cancel_within_a_second(Arc::clone(&hub), None, move || {
        watch.checksum_bytes_read() > 100 << 20
    })
    .await;
    assert_eq!(len(&found), Some(1 << 30), "the found file is untouched");
    drop(dir);

    // Copying from a package.
    let package = temp();
    write_models(package.path(), &models);
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest.clone(),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let part = partial(dir.path(), "fast-test", "fast.gguf");
    let watched = part.clone();
    cancel_within_a_second(
        Arc::clone(&hub),
        Some(package.path().to_owned()),
        move || len(&watched).is_some_and(|l| l > 100 << 20),
    )
    .await;
    assert!(
        settles(&part, Duration::from_millis(500), Duration::from_secs(5))
            .await
            .is_some()
    );
    assert!(
        len(&part).is_some_and(|l| l > 0 && l < 1 << 30),
        "the copy stays as a part"
    );
    drop(package);

    // Downloading.
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest,
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let part = partial(dir.path(), "fast-test", "fast.gguf");
    let watched = part.clone();
    cancel_within_a_second(Arc::clone(&hub), None, move || {
        len(&watched).is_some_and(|l| l > 100 << 20)
    })
    .await;
    let settled = settles(&part, Duration::from_millis(500), Duration::from_secs(5)).await;
    assert!(
        settled.is_some_and(|t| t < Duration::from_secs(1)),
        "{settled:?}"
    );
    assert!(
        len(&part).is_some_and(|l| l > 0 && l < 1 << 30),
        "the download stays as a part"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_dropped_future_works_like_a_cancel() {
    let server = Server::start();
    let mut models = standard_models();
    find(&mut models, "fast-test").file_mut("fast.gguf").content =
        Content::generated(300 << 20, 52);
    serve_models(&server, &models);
    let path = url_path("fast-test", "fast.gguf");
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let call = {
        let hub = Arc::clone(&hub);
        tokio::spawn(async move {
            hub.provide(
                SUPPORTED,
                FAST,
                None,
                Arc::new(|_| {}),
                CancellationToken::new(),
            )
            .await
        })
    };
    let part = partial(dir.path(), "fast-test", "fast.gguf");
    let watched = part.clone();
    assert!(
        wait_for(Duration::from_secs(60), move || len(&watched)
            .is_some_and(|l| l > 20 << 20))
        .await
    );
    call.abort();
    let settled = settles(&part, Duration::from_millis(500), Duration::from_secs(5)).await;
    assert!(
        settled.is_some_and(|t| t < Duration::from_secs(1)),
        "{settled:?}"
    );
    let kept = len(&part).unwrap();
    assert!(kept < 300 << 20);
    hub.provide(
        SUPPORTED,
        FAST,
        None,
        Arc::new(|_| {}),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(
        server.requests(&path)[1].range,
        Some(format!("bytes={kept}-"))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn overlapping_calls_share_every_file_and_a_cancel_ends_only_its_own_call() {
    let server = Server::start();
    let mut models = standard_models();
    let content = Content::generated(20 << 20, 61);
    find(&mut models, "layout-test")
        .file_mut("layout.onnx")
        .content = content.clone();
    serve_models(&server, &models);
    let layout = url_path("layout-test", "layout.onnx");
    let manifest = manifest(&models);

    for cancel_fast in [false, true] {
        let gate = Gate::new();
        server.file_with(
            &layout,
            content.clone(),
            vec![Plan {
                pause_at: Some((5 << 20, gate.clone())),
                ..Plan::default()
            }],
        );
        let before: Vec<usize> = models
            .iter()
            .flat_map(|m| {
                m.files
                    .iter()
                    .map(|f| server.count(&url_path(&m.id, &f.path)))
            })
            .collect();
        let dir = temp();
        let hub = Arc::new(hub_with(
            manifest.clone(),
            dir.path(),
            server.network(),
            patient(),
            None,
        ));
        let (fast_events, balanced_events) = (Recorder::default(), Recorder::default());
        let fast_cancel = CancellationToken::new();
        let fast = {
            let hub = Arc::clone(&hub);
            let callback = fast_events.callback();
            let cancel = fast_cancel.clone();
            tokio::spawn(async move { hub.provide(SUPPORTED, FAST, None, callback, cancel).await })
        };
        let balanced = {
            let hub = Arc::clone(&hub);
            let callback = balanced_events.callback();
            tokio::spawn(async move {
                hub.provide(
                    SUPPORTED,
                    AnswerLevel::Balanced,
                    None,
                    callback,
                    CancellationToken::new(),
                )
                .await
            })
        };
        let downloading = |r: &Recorder| {
            r.of("layout-test", "layout.onnx")
                .iter()
                .any(|s| matches!(s, ModelFileStatus::Downloading { .. }))
        };
        assert!(
            wait_for(Duration::from_secs(20), || downloading(&fast_events)
                && downloading(&balanced_events))
            .await,
            "both report the shared file: fast {:?}, balanced {:?}",
            fast_events.of("layout-test", "layout.onnx"),
            balanced_events.of("layout-test", "layout.onnx")
        );
        if cancel_fast {
            fast_cancel.cancel();
            assert!(matches!(fast.await.unwrap(), Err(Error::Cancelled)));
            gate.open();
            balanced.await.unwrap().unwrap();
        } else {
            gate.open();
            fast.await.unwrap().unwrap();
            balanced.await.unwrap().unwrap();
        }
        let after: Vec<usize> = models
            .iter()
            .flat_map(|m| {
                m.files
                    .iter()
                    .map(|f| server.count(&url_path(&m.id, &f.path)))
            })
            .collect();
        let per_file: Vec<usize> = after.iter().zip(&before).map(|(a, b)| a - b).collect();
        // Every file of the balanced level once; the thorough model not at all.
        let thorough = models
            .iter()
            .flat_map(|m| m.files.iter().map(move |_| m.id == "thorough-test"))
            .collect::<Vec<_>>();
        for (count, is_thorough) in per_file.iter().zip(thorough) {
            assert_eq!(*count, usize::from(!is_thorough), "{per_file:?}");
        }
        assert!(
            hub.missing(SUPPORTED, AnswerLevel::Balanced)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn when_the_last_waiting_call_cancels_the_transfer_ends_within_a_second() {
    let server = Server::start();
    let mut models = standard_models();
    let content = Content::generated(200 << 20, 62);
    find(&mut models, "layout-test")
        .file_mut("layout.onnx")
        .content = content.clone();
    serve_models(&server, &models);
    let layout = url_path("layout-test", "layout.onnx");
    server.file_with(
        &layout,
        content,
        vec![Plan {
            throttle: Some(20 << 20),
            ..Plan::default()
        }],
    );
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let (one, two) = (CancellationToken::new(), CancellationToken::new());
    let calls: Vec<_> = [(FAST, one.clone()), (AnswerLevel::Balanced, two.clone())]
        .into_iter()
        .map(|(level, cancel)| {
            let hub = Arc::clone(&hub);
            tokio::spawn(async move {
                hub.provide(SUPPORTED, level, None, Arc::new(|_| {}), cancel)
                    .await
            })
        })
        .collect();
    let part = partial(dir.path(), "layout-test", "layout.onnx");
    let watched = part.clone();
    assert!(
        wait_for(Duration::from_secs(30), move || len(&watched)
            .is_some_and(|l| l > 5 << 20))
        .await
    );
    one.cancel();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let growing = len(&part).unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(
        len(&part).unwrap() > growing,
        "the transfer goes on for the other call"
    );
    two.cancel();
    for call in calls {
        assert!(matches!(call.await.unwrap(), Err(Error::Cancelled)));
    }
    let settled = settles(&part, Duration::from_millis(500), Duration::from_secs(5)).await;
    assert!(
        settled.is_some_and(|t| t < Duration::from_secs(1)),
        "{settled:?}"
    );
    let kept = len(&part).unwrap();
    assert!(kept > 0, "the part stays");
    hub.provide(
        SUPPORTED,
        FAST,
        None,
        Arc::new(|_| {}),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(
        server.requests(&layout)[1].range,
        Some(format!("bytes={kept}-"))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dropping_the_hub_ends_its_transfer_within_a_second() {
    let server = Server::start();
    let mut models = standard_models();
    let content = Content::generated(200 << 20, 63);
    find(&mut models, "layout-test")
        .file_mut("layout.onnx")
        .content = content.clone();
    serve_models(&server, &models);
    server.file_with(
        &url_path("layout-test", "layout.onnx"),
        content,
        vec![Plan {
            throttle: Some(20 << 20),
            ..Plan::default()
        }],
    );
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let task = {
        let hub = Arc::clone(&hub);
        tokio::spawn(async move {
            hub.provide(
                SUPPORTED,
                FAST,
                None,
                Arc::new(|_| {}),
                CancellationToken::new(),
            )
            .await
        })
    };
    drop(hub);
    let part = partial(dir.path(), "layout-test", "layout.onnx");
    let watched = part.clone();
    assert!(
        wait_for(Duration::from_secs(30), move || len(&watched)
            .is_some_and(|l| l > 5 << 20))
        .await
    );
    // The task holds the last reference: aborting it drops the hub.
    task.abort();
    let settled = settles(&part, Duration::from_secs(1), Duration::from_secs(5)).await;
    assert!(
        settled.is_some_and(|t| t < Duration::from_secs(1)),
        "{settled:?}"
    );
    let left = snapshot(dir.path());
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        snapshot(dir.path()),
        left,
        "nothing writes into the model folder any more"
    );
}

#[test]
fn hashing_copying_and_downloading_1_gb_leave_the_executor_free() {
    let server = Server::start();
    let mut models = standard_models();
    let big = Content::generated(1 << 30, 71);
    find(&mut models, "fast-test").file_mut("fast.gguf").content = big;
    serve_models(&server, &models);
    let manifest = manifest(&models);
    let package = temp();
    write_models(package.path(), &models);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        // A second task on the same single thread, ticking every 10 ms.
        let ticks = Arc::new(AtomicU64::new(0));
        let gap = Arc::new(AtomicU64::new(0));
        let ticker = {
            let (ticks, gap) = (Arc::clone(&ticks), Arc::clone(&gap));
            tokio::spawn(async move {
                let mut last = Instant::now();
                loop {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    let now = Instant::now();
                    gap.fetch_max((now - last).as_millis() as u64, Ordering::SeqCst);
                    ticks.fetch_add(1, Ordering::SeqCst);
                    last = now;
                }
            })
        };
        let dir = temp();
        let hub = hub_with(
            manifest.clone(),
            dir.path(),
            server.network(),
            patient(),
            None,
        );
        // Copy (and the storage check), then hash the copied file in a new instance,
        // then download into another folder.
        let started = Instant::now();
        hub.provide(
            SUPPORTED,
            FAST,
            Some(package.path().to_owned()),
            Arc::new(|_| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        let other = hub_with(
            manifest.clone(),
            dir.path(),
            server.network(),
            patient(),
            None,
        );
        std::fs::remove_file(dir.path().join("partial files").join("checksums.json")).unwrap();
        assert!(other.missing(SUPPORTED, FAST).await.unwrap().is_empty());
        assert!(other.checksum_bytes_read() >= 1 << 30);
        let fresh = temp();
        let downloader = hub_with(
            manifest.clone(),
            fresh.path(),
            server.network(),
            patient(),
            None,
        );
        downloader
            .provide(
                SUPPORTED,
                FAST,
                None,
                Arc::new(|_| {}),
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let _ = downloader.storage().unwrap();
        let _ = downloader.hardware().unwrap();
        let took = started.elapsed();
        ticker.abort();
        let ticks = ticks.load(Ordering::SeqCst);
        let gap = gap.load(Ordering::SeqCst);
        eprintln!("{took:?}, {ticks} ticks, longest gap {gap} ms");
        assert!(
            ticks as u128 >= took.as_millis() / 100,
            "{ticks} ticks in {took:?}"
        );
        assert!(gap < 500, "longest gap {gap} ms");
    });
}
