//! Download: redirects, resuming, ranges, checksum, partial files, error categories,
//! too many bytes, certificates and proxy, automatic resume (D23 to D28, D31, D39, D40).

mod support;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use kb_core::mock::Gate;
use kb_core::{
    AnswerLevel, CancellationToken, Error, ErrorKind, HardwareTier, ModelFileStatus, ModelHub,
};
use kb_hub::{LocalModelHub, TestProxy, Timings, WriteFault};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;
const FAST: AnswerLevel = AnswerLevel::Fast;

/// The file all tests here download: the tokenizer of the embedding model, 3 MB.
const ID: &str = "embed-test";
const FILE: &str = "tokenizer.json";
const SIZE: u64 = 3_000_000;

fn setup() -> (Server, Vec<ModelDef>, Content) {
    let server = Server::start();
    let mut models = standard_models();
    let content = Content::generated(SIZE, 77);
    find(&mut models, ID).file_mut(FILE).content = content.clone();
    serve_models(&server, &models);
    (server, models, content)
}

fn path() -> String {
    url_path(ID, FILE)
}

async fn provide(hub: &LocalModelHub, recorder: &Recorder) -> kb_core::Result<()> {
    hub.provide(
        SUPPORTED,
        FAST,
        None,
        recorder.callback(),
        CancellationToken::new(),
    )
    .await
    .map(|_| ())
}

fn part_len(dir: &Path) -> Option<u64> {
    std::fs::metadata(partial(dir, ID, FILE))
        .ok()
        .map(|m| m.len())
}

fn assert_done(dir: &Path, content: &Content) {
    assert_eq!(sha256_of_file(&target(dir, ID, FILE)), content.sha256());
    assert_eq!(part_len(dir), None);
}

fn kind(result: &kb_core::Result<()>) -> Option<ErrorKind> {
    result.as_ref().err().map(Error::kind)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn redirects_to_another_host_are_followed_and_ranges_go_to_the_original_address() {
    let (server, models, content) = setup();
    server.route(
        &path(),
        Route::Redirect("https://cdn.test/blobs/tokenizer".into()),
    );
    server.file_with(
        "/blobs/tokenizer",
        content.clone(),
        vec![
            Plan {
                abort_at: Some(1_234_567),
                ..Plan::default()
            },
            Plan::default(),
        ],
    );
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_done(dir.path(), &content);

    let original = server.requests(&path());
    assert_eq!(original.len(), 2, "{original:?}");
    assert_eq!(original[0].range, None);
    assert_eq!(original[1].range.as_deref(), Some("bytes=1234567-"));
    let cdn = server.requests("/blobs/tokenizer");
    assert_eq!(cdn.len(), 2);
    assert_eq!(
        cdn[1].range.as_deref(),
        Some("bytes=1234567-"),
        "the range survives the redirect"
    );
    assert_eq!(cdn[1].host.as_deref(), Some("cdn.test"));
    assert_eq!(original[0].host.as_deref(), Some("huggingface.co"));
    assert_eq!(server.sent("/blobs/tokenizer"), SIZE, "every byte once");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ten_redirects_are_followed_eleven_are_network() {
    for (hops, ok) in [(10, true), (11, false)] {
        let (server, models, content) = setup();
        let mut from = path();
        for hop in 0..hops {
            let next = format!("/hop/{hop}");
            server.route(&from, Route::Redirect(format!("https://cdn.test{next}")));
            from = next;
        }
        server.file(&from, content.clone());
        let dir = temp();
        let hub = support::hub(manifest(&models), dir.path(), &server);
        let result = provide(&hub, &Recorder::default()).await;
        if ok {
            result.unwrap();
            assert_done(dir.path(), &content);
        } else {
            assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
            assert_eq!(server.count(&path()), 1, "no automatic resume");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_redirect_to_http_is_network() {
    let (server, models, _) = setup();
    server.route(
        &path(),
        Route::Redirect("http://cdn.test/blobs/tokenizer".into()),
    );
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
    assert_eq!(server.count(&path()), 1);
    assert!(server.requests("/blobs/tokenizer").is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cancelled_download_resumes_with_range_and_the_server_sends_each_byte_once() {
    let (server, models, content) = setup();
    let gate = Gate::new();
    server.file_with(
        &path(),
        content.clone(),
        vec![
            Plan {
                pause_at: Some((1_000_000, gate)),
                ..Plan::default()
            },
            Plan::default(),
        ],
    );
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let cancel = CancellationToken::new();
    let call = {
        let hub = Arc::clone(&hub);
        let cancel = cancel.clone();
        tokio::spawn(async move {
            hub.provide(SUPPORTED, FAST, None, Arc::new(|_| {}), cancel)
                .await
        })
    };
    let dir_path = dir.path().to_owned();
    assert!(
        wait_for(Duration::from_secs(20), || part_len(&dir_path)
            == Some(1_000_000))
        .await
    );
    cancel.cancel();
    assert!(matches!(call.await.unwrap(), Err(Error::Cancelled)));
    assert_eq!(part_len(dir.path()), Some(1_000_000));
    assert!(!target(dir.path(), ID, FILE).exists());

    let recorder = Recorder::default();
    provide(&hub, &recorder).await.unwrap();
    assert_eq!(
        done_bytes(&first_transfer(&recorder.of(ID, FILE)).unwrap()),
        Some(1_000_000)
    );
    assert_eq!(
        server.requests(&path())[1].range.as_deref(),
        Some("bytes=1000000-")
    );
    assert_eq!(server.sent(&path()), SIZE);
    assert_done(dir.path(), &content);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn after_network_the_partial_file_stays_and_the_next_call_resumes() {
    let (server, models, content) = setup();
    let abort = Plan {
        abort_at: Some(700_000),
        ..Plan::default()
    };
    server.file_with(
        &path(),
        content.clone(),
        vec![
            abort.clone(),
            abort.clone(),
            abort.clone(),
            abort,
            Plan::default(),
        ],
    );
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
    assert_eq!(server.count(&path()), 4, "three automatic resumes");
    assert_eq!(part_len(dir.path()), Some(700_000));

    let recorder = Recorder::default();
    provide(&hub, &recorder).await.unwrap();
    assert_eq!(
        done_bytes(&first_transfer(&recorder.of(ID, FILE)).unwrap()),
        Some(700_000)
    );
    assert_eq!(
        server.requests(&path())[4].range.as_deref(),
        Some("bytes=700000-")
    );
    assert_eq!(server.sent(&path()), SIZE);
    assert_done(dir.path(), &content);
}

/// The raw codes of a full disk: Windows 112 and 39, unix `ENOSPC` and `EDQUOT`
/// (F-D7-mac).
#[cfg(windows)]
const DISK_FULL: [i32; 2] = [112, 39];
#[cfg(target_os = "macos")]
const DISK_FULL: [i32; 2] = [28, 69];
#[cfg(all(unix, not(target_os = "macos")))]
const DISK_FULL: [i32; 2] = [28, 122];

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn after_storage_full_the_partial_file_stays_and_the_next_call_resumes() {
    for code in DISK_FULL {
        let (server, models, content) = setup();
        // The server stops one byte after the failing write, so it sends that byte twice.
        server.file_with(
            &path(),
            content.clone(),
            vec![
                Plan {
                    pause_at: Some((900_001, Gate::new())),
                    ..Plan::default()
                },
                Plan::default(),
            ],
        );
        let dir = temp();
        let full = hub_with(
            manifest(&models),
            dir.path(),
            server.network(),
            patient(),
            Some(WriteFault {
                at_byte: 900_000,
                raw_os_error: code,
            }),
        );
        let result = provide(&full, &Recorder::default()).await;
        assert_eq!(
            kind(&result),
            Some(ErrorKind::StorageFull),
            "{code}: {result:?}"
        );
        assert_eq!(server.count(&path()), 1, "no automatic resume");
        drop(full);
        assert_eq!(part_len(dir.path()), Some(900_000));

        let hub = support::hub(manifest(&models), dir.path(), &server);
        let recorder = Recorder::default();
        provide(&hub, &recorder).await.unwrap();
        assert_eq!(
            done_bytes(&first_transfer(&recorder.of(ID, FILE)).unwrap()),
            Some(900_000)
        );
        assert_eq!(
            server.requests(&path())[1].range.as_deref(),
            Some("bytes=900000-")
        );
        assert_eq!(server.sent(&path()), SIZE + 1);
        assert_done(dir.path(), &content);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_server_ignoring_the_range_restarts_the_partial_file_without_double_bytes() {
    let (server, models, content) = setup();
    // The first request stops at 1,500,000 bytes until the call has reported them, then
    // sends one more byte and breaks off; the resume is answered with 200.
    let gate = Gate::new();
    server.file_with(
        &path(),
        content.clone(),
        vec![
            Plan {
                pause_at: Some((1_500_000, gate.clone())),
                abort_at: Some(1_500_001),
                ..Plan::default()
            },
            Plan {
                ignore_range: true,
                ..Plan::default()
            },
        ],
    );
    let dir = temp();
    let hub = Arc::new(support::hub(manifest(&models), dir.path(), &server));
    let recorder = Recorder::default();
    let call = {
        let hub = Arc::clone(&hub);
        let callback = recorder.callback();
        tokio::spawn(async move {
            hub.provide(SUPPORTED, FAST, None, callback, CancellationToken::new())
                .await
        })
    };
    let probe = recorder.clone();
    assert!(
        wait_for(Duration::from_secs(20), move || probe
            .of(ID, FILE)
            .iter()
            .filter_map(done_bytes)
            .any(|d| d >= 1_500_000))
        .await,
        "no progress above 0 before the break"
    );
    gate.open();
    call.await.unwrap().unwrap();
    assert_done(dir.path(), &content);
    assert_eq!(
        server.requests(&path())[1].range.as_deref(),
        Some("bytes=1500001-")
    );
    // done_bytes falls exactly once, to 0, and rises again.
    let done: Vec<u64> = recorder
        .of(ID, FILE)
        .iter()
        .filter_map(done_bytes)
        .collect();
    let falls: Vec<&[u64]> = done.windows(2).filter(|w| w[1] < w[0]).collect();
    assert_eq!(falls.len(), 1, "{done:?}");
    assert_eq!(falls[0][1], 0, "the fall goes to 0: {done:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wrong_bytes_are_checksum_mismatch_and_the_next_call_starts_at_zero() {
    let (server, models, content) = setup();
    server.file_with(
        &path(),
        content.clone(),
        vec![
            Plan {
                corrupt: true,
                ..Plan::default()
            },
            Plan::default(),
        ],
    );
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    match provide(&hub, &Recorder::default()).await {
        Err(Error::ChecksumMismatch(message)) => {
            assert!(message.contains("embed-test/tokenizer.json"), "{message}")
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(server.count(&path()), 1, "no automatic resume");
    assert_eq!(part_len(dir.path()), None, "partial file deleted");
    assert!(!target(dir.path(), ID, FILE).exists());

    let recorder = Recorder::default();
    provide(&hub, &recorder).await.unwrap();
    assert_eq!(
        done_bytes(&first_transfer(&recorder.of(ID, FILE)).unwrap()),
        Some(0)
    );
    assert_eq!(server.requests(&path())[1].range, None);
    assert_done(dir.path(), &content);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_partial_download_never_lies_under_the_target_name() {
    let (server, models, content) = setup();
    let gate = Gate::new();
    server.file_with(
        &path(),
        content.clone(),
        vec![Plan {
            pause_at: Some((2_000_000, gate.clone())),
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
    let dir_path = dir.path().to_owned();
    assert!(
        wait_for(Duration::from_secs(20), || part_len(&dir_path)
            == Some(2_000_000))
        .await
    );
    // Paused: the target name does not exist, the bytes are in the work folder.
    let target_path = target(dir.path(), ID, FILE);
    assert!(!target_path.exists());
    assert!(partial(dir.path(), ID, FILE).starts_with(dir.path().join("partial files")));
    gate.open();
    call.await.unwrap().unwrap();
    assert_eq!(std::fs::metadata(&target_path).unwrap().len(), SIZE);
    assert_done(dir.path(), &content);
}

// ------------------------------------------------------------------ error categories

/// Leaves a partial file of 500,000 bytes (four aborted requests), then lets `route`
/// answer the second call; returns its result and the number of requests it made.
async fn second_call(route: Route) -> (kb_core::Result<()>, usize, Option<u64>, TestDir) {
    let (server, models, content) = setup();
    let abort = Plan {
        abort_at: Some(500_000),
        ..Plan::default()
    };
    server.file_with(&path(), content.clone(), vec![abort; 4]);
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let _ = provide(&hub, &Recorder::default()).await;
    assert_eq!(part_len(dir.path()), Some(500_000));
    let before = server.count(&path());
    server.route(&path(), route);
    let result = provide(&hub, &Recorder::default()).await;
    let requests = server.count(&path()) - before;
    let left = part_len(dir.path());
    // The next call succeeds once the server answers properly.
    server.file(&path(), content.clone());
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_done(dir.path(), &content);
    (result, requests, left, dir)
}

async fn status_case(status: u16, kind_expected: ErrorKind, requests_expected: usize) {
    let (result, requests, left, _dir) = second_call(Route::Status(status)).await;
    assert_eq!(kind(&result), Some(kind_expected), "{status}: {result:?}");
    assert_eq!(requests, requests_expected, "{status}");
    let message = result.unwrap_err().to_string();
    assert!(message.contains("embed-test/tokenizer.json"), "{message}");
    assert!(message.contains("huggingface.co"), "{message}");
    assert!(message.contains(&status.to_string()), "{message}");
    if kind_expected == ErrorKind::Model {
        assert_eq!(left, None, "deleted after Model");
    } else {
        assert_eq!(left, Some(500_000), "kept after {status}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_500_is_network_after_three_resumes() {
    status_case(500, ErrorKind::Network, 4).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_503_is_network_after_three_resumes() {
    status_case(503, ErrorKind::Network, 4).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_429_is_network_after_three_resumes() {
    status_case(429, ErrorKind::Network, 4).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_403_is_network_without_resume() {
    status_case(403, ErrorKind::Network, 1).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_407_is_network_without_resume() {
    status_case(407, ErrorKind::Network, 1).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_404_is_model_without_resume_and_deletes_the_partial_file() {
    status_case(404, ErrorKind::Model, 1).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_410_is_model() {
    status_case(410, ErrorKind::Model, 1).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_break_in_the_transfer_is_network_after_three_resumes_and_keeps_the_part() {
    let (server, models, content) = setup();
    let plans = (1..=4)
        .map(|i| Plan {
            abort_at: Some(i * 300_000),
            ..Plan::default()
        })
        .collect();
    server.file_with(&path(), content.clone(), plans);
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
    assert_eq!(server.count(&path()), 4);
    assert_eq!(
        part_len(dir.path()),
        Some(1_200_000),
        "every resume kept its bytes"
    );
    server.file(&path(), content.clone());
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_done(dir.path(), &content);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_read_pause_over_the_limit_is_network_after_three_resumes() {
    let (server, models, content) = setup();
    let stall = Plan {
        pause_at: Some((400_000, Gate::new())),
        ..Plan::default()
    };
    server.file_with(&path(), content.clone(), vec![stall; 4]);
    let dir = temp();
    let timings = Timings {
        read_timeout: Duration::from_millis(500),
        ..quick()
    };
    let hub = hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        timings,
        None,
    );
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
    assert_eq!(server.count(&path()), 4);
    assert_eq!(part_len(dir.path()), Some(400_000));
    server.file(&path(), content.clone());
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_done(dir.path(), &content);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refused_connection_is_network_after_three_resumes() {
    let (server, models, content) = setup();
    let refused = closed_port();
    let (network, lookups) = counting(move |_| Some(vec![refused]));
    let dir = temp();
    let hub = hub_with(manifest(&models), dir.path(), network, quick(), None);
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
    assert_eq!(lookups.load(Ordering::SeqCst), 4, "four attempts");
    // With the server reachable again, the call succeeds.
    let hub = support::hub(manifest(&models), dir.path(), &server);
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_eq!(
        sha256_of_file(&target(dir.path(), ID, FILE)),
        content.sha256()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failed_name_resolution_is_network_after_three_resumes() {
    let (server, models, content) = setup();
    let (network, lookups) = counting(|_| None);
    let dir = temp();
    let hub = hub_with(manifest(&models), dir.path(), network, quick(), None);
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
    assert!(result.unwrap_err().to_string().contains("huggingface.co"));
    assert_eq!(lookups.load(Ordering::SeqCst), 4);
    let hub = support::hub(manifest(&models), dir.path(), &server);
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_eq!(
        sha256_of_file(&target(dir.path(), ID, FILE)),
        content.sha256()
    );
}

async fn write_failure(code: i32) -> (kb_core::Result<()>, Option<u64>) {
    let (server, models, content) = setup();
    let dir = temp();
    let hub = hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        quick(),
        Some(WriteFault {
            at_byte: 1_048_576,
            raw_os_error: code,
        }),
    );
    let result = provide(&hub, &Recorder::default()).await;
    let left = part_len(dir.path());
    assert_eq!(server.count(&path()), 1, "no automatic resume");
    drop(hub);
    let hub = support::hub(manifest(&models), dir.path(), &server);
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_done(dir.path(), &content);
    (result, left)
}

/// Windows 112, unix `ENOSPC`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_full_disk_112_is_storage_full_and_keeps_the_part() {
    let (result, left) = write_failure(DISK_FULL[0]).await;
    assert_eq!(kind(&result), Some(ErrorKind::StorageFull), "{result:?}");
    assert_eq!(left, Some(1_048_576));
}

/// Windows 39, unix `EDQUOT`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_full_disk_39_is_storage_full_and_keeps_the_part() {
    let (result, left) = write_failure(DISK_FULL[1]).await;
    assert_eq!(kind(&result), Some(ErrorKind::StorageFull), "{result:?}");
    assert_eq!(left, Some(1_048_576));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn another_write_failure_is_io_and_keeps_the_part() {
    // A data error of the disk: ERROR_CRC on Windows, EIO on unix.
    let code = if cfg!(windows) { 23 } else { 5 };
    let (result, left) = write_failure(code).await;
    assert_eq!(kind(&result), Some(ErrorKind::Io), "{result:?}");
    assert_eq!(left, Some(1_048_576));
}

// ------------------------------------------------------------------ too many bytes

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn more_bytes_than_the_content_range_announced_are_network_and_not_written() {
    let (server, models, content) = setup();
    server.file_with(
        &path(),
        content.clone(),
        vec![
            Plan {
                abort_at: Some(1_000_000),
                ..Plan::default()
            },
            Plan {
                extra_bytes: 100_000,
                ..Plan::default()
            },
        ],
    );
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
    assert_eq!(server.count(&path()), 2, "no automatic resume");
    assert_eq!(
        part_len(dir.path()),
        Some(SIZE),
        "the extra bytes are not in the partial file"
    );
    // The announced bytes were right: the next call finds the range past the end and
    // the partial file complete.
    server.file(&path(), content.clone());
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_done(dir.path(), &content);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn more_bytes_than_the_content_length_never_reach_the_partial_file() {
    // HTTP/1.1 reads exactly Content-Length bytes; what follows is not part of the body.
    let (server, models, content) = setup();
    server.file_with(
        &path(),
        content.clone(),
        vec![Plan {
            extra_bytes: 100_000,
            ..Plan::default()
        }],
    );
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_done(dir.path(), &content);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_endless_stream_without_announcement_ends_with_storage_full() {
    let (server, models, content) = setup();
    server.file_with(
        &path(),
        content.clone(),
        vec![Plan {
            endless: true,
            ..Plan::default()
        }],
    );
    let dir = temp();
    // The disk is "full" at 8 MB; size_bytes (3 MB) sets no limit.
    let hub = hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        quick(),
        Some(WriteFault {
            at_byte: 8 << 20,
            raw_os_error: DISK_FULL[0],
        }),
    );
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::StorageFull), "{result:?}");
    assert_eq!(
        part_len(dir.path()),
        Some(8 << 20),
        "the partial file stays"
    );
}

// ------------------------------------------------------------------ certificates and proxy

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_server_with_an_untrusted_certificate_is_network_without_resume() {
    let server = Server::with_identity(untrusted());
    let mut models = standard_models();
    find(&mut models, ID).file_mut(FILE).content = Content::generated(SIZE, 77);
    serve_models(&server, &models);
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let result = hub
        .provide(
            SUPPORTED,
            FAST,
            None,
            Arc::new(|_| {}),
            CancellationToken::new(),
        )
        .await;
    match &result {
        Err(Error::Network(message)) => assert!(message.contains("TLS"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert!(
        server.all_requests().is_empty(),
        "no request over an untrusted connection"
    );
    assert_eq!(server.connections(), 1, "no automatic resume");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_proxy_answering_407_is_network_without_resume() {
    let (server, models, _) = setup();
    let proxy = Proxy::start(407, server.addr);
    let mut network = server.network();
    network.proxy = TestProxy::Url(format!("http://{}", proxy.addr));
    let dir = temp();
    let hub = hub_with(manifest(&models), dir.path(), network, quick(), None);
    let result = provide(&hub, &Recorder::default()).await;
    match &result {
        Err(Error::Network(message)) => assert!(message.contains("proxy"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(proxy.connects.load(Ordering::SeqCst), 1);
    assert!(server.all_requests().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_download_goes_through_a_proxy_with_the_certificate_still_checked() {
    let (server, models, _) = setup();
    let proxy = Proxy::start(200, server.addr);
    let mut network = server.network();
    network.proxy = TestProxy::Url(format!("http://{}", proxy.addr));
    let dir = temp();
    let hub = hub_with(manifest(&models), dir.path(), network, quick(), None);
    provide(&hub, &Recorder::default()).await.unwrap();
    assert!(proxy.connects.load(Ordering::SeqCst) >= 1);
    // Through the proxy to an untrusted server: still refused.
    let bad = Server::with_identity(untrusted());
    serve_models(&bad, &models);
    let proxy = Proxy::start(200, bad.addr);
    let mut network = bad.network();
    network.proxy = TestProxy::Url(format!("http://{}", proxy.addr));
    let dir = temp();
    let hub = hub_with(manifest(&models), dir.path(), network, quick(), None);
    let result = provide(&hub, &Recorder::default()).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network), "{result:?}");
}

// ------------------------------------------------------------------ automatic resume

#[test]
fn the_standard_times_are_2_8_30_seconds_and_30_and_60_seconds_limits() {
    assert_eq!(
        Timings::STANDARD,
        Timings {
            connect_timeout: Duration::from_secs(30),
            read_timeout: Duration::from_secs(60),
            resume_pauses: [
                Duration::from_secs(2),
                Duration::from_secs(8),
                Duration::from_secs(30)
            ],
        }
    );
    assert_eq!(Timings::default(), Timings::STANDARD);
    let dir = temp();
    let hub = LocalModelHub::new(manifest(&standard_models()), dir.path().to_owned()).unwrap();
    assert_eq!(
        hub.timings(),
        Timings::STANDARD,
        "the app's hub uses the standard values"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn resumes_wait_their_pauses_send_no_events_and_a_cancel_ends_a_pause_at_once() {
    let (server, models, content) = setup();
    server.route(&path(), Route::Status(503));
    let dir = temp();
    let timings = Timings {
        resume_pauses: [
            Duration::from_millis(300),
            Duration::from_millis(600),
            Duration::from_millis(900),
        ],
        ..quick()
    };
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        timings,
        None,
    ));

    // Pauses are kept: four requests take at least 300 + 600 + 900 ms.
    let recorder = Recorder::default();
    let started = Instant::now();
    let result = provide(&hub, &recorder).await;
    assert_eq!(kind(&result), Some(ErrorKind::Network));
    assert!(
        started.elapsed() >= Duration::from_millis(1800),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(server.count(&path()), 4);
    // No event for the file besides Verifying and the one Downloading: the pauses are silent.
    let mine = recorder.of(ID, FILE);
    assert_eq!(mine.len(), 2, "{mine:?}");

    // A cancel during a pause ends the call at once.
    let long = Timings {
        resume_pauses: [Duration::from_secs(30); 3],
        ..quick()
    };
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        long,
        None,
    ));
    let before = server.count(&path());
    let cancel = CancellationToken::new();
    let call = {
        let hub = Arc::clone(&hub);
        let cancel = cancel.clone();
        tokio::spawn(async move {
            hub.provide(SUPPORTED, FAST, None, Arc::new(|_| {}), cancel)
                .await
        })
    };
    assert!(wait_for(Duration::from_secs(10), || server.count(&path()) > before).await);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let cancelled = Instant::now();
    cancel.cancel();
    assert!(matches!(call.await.unwrap(), Err(Error::Cancelled)));
    assert!(cancelled.elapsed() < Duration::from_secs(1));
    assert_eq!(server.count(&path()), before + 1);

    server.file(&path(), content.clone());
    provide(&hub, &Recorder::default()).await.unwrap();
    assert_eq!(
        sha256_of_file(&target(dir.path(), ID, FILE)),
        content.sha256()
    );
    let _ = ModelFileStatus::Ready;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_call_joining_after_the_file_started_over_reports_zero_first_and_then_rising() {
    // F-D13: done_bytes falls only once to 0 when the server ignores the range; a call
    // that joins after that starts at 0 as well, not at the part that was thrown away.
    let server = Server::start();
    let mut models = standard_models();
    let content = Content::generated(8 << 20, 79);
    find(&mut models, "layout-test")
        .file_mut("layout.onnx")
        .content = content.clone();
    serve_models(&server, &models);
    let layout = url_path("layout-test", "layout.onnx");
    server.file_with(
        &layout,
        content.clone(),
        vec![
            Plan {
                pause_at: Some((2 << 20, Gate::new())),
                ..Plan::default()
            },
            Plan {
                ignore_range: true,
                throttle: Some(2 << 20),
                ..Plan::default()
            },
        ],
    );
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let part = partial(dir.path(), "layout-test", "layout.onnx");
    let start = |recorder: &Recorder, cancel: CancellationToken| {
        let hub = Arc::clone(&hub);
        let callback = recorder.callback();
        tokio::spawn(async move { hub.provide(SUPPORTED, FAST, None, callback, cancel).await })
    };

    // A part of 2 MiB from a cancelled first call.
    let cancel = CancellationToken::new();
    let first = start(&Recorder::default(), cancel.clone());
    let watched = part.clone();
    assert!(
        wait_for(Duration::from_secs(20), move || std::fs::metadata(&watched)
            .is_ok_and(|m| m.len() == 2 << 20))
        .await
    );
    cancel.cancel();
    assert!(matches!(first.await.unwrap(), Err(Error::Cancelled)));

    // The next call: the server answers the range with 200, the file starts over.
    let restarted = Recorder::default();
    let a = start(&restarted, CancellationToken::new());
    let watched = part.clone();
    let probe = restarted.clone();
    assert!(
        wait_for(Duration::from_secs(20), move || {
            probe
                .of("layout-test", "layout.onnx")
                .iter()
                .filter_map(done_bytes)
                .any(|d| d == 0)
                && std::fs::metadata(&watched)
                    .is_ok_and(|m| m.len() >= 400_000 && m.len() < 2 << 20)
        })
        .await,
        "the restart was not seen in time"
    );
    // A call joins now.
    let joined = Recorder::default();
    let b = start(&joined, CancellationToken::new());
    a.await.unwrap().unwrap();
    b.await.unwrap().unwrap();

    let done: Vec<u64> = joined
        .of("layout-test", "layout.onnx")
        .iter()
        .filter_map(done_bytes)
        .collect();
    assert_eq!(done.first(), Some(&0), "{done:?}");
    assert!(done.windows(2).all(|w| w[1] >= w[0]), "{done:?}");
    let before: Vec<u64> = restarted
        .of("layout-test", "layout.onnx")
        .iter()
        .filter_map(done_bytes)
        .collect();
    assert_eq!(before.first(), Some(&(2 << 20)), "{before:?}");
    assert_eq!(
        before.windows(2).filter(|w| w[1] < w[0]).count(),
        1,
        "{before:?}"
    );
    assert_eq!(
        sha256_of_file(&target(dir.path(), "layout-test", "layout.onnx")),
        content.sha256()
    );
}
