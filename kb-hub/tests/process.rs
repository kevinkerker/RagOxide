//! Tests with a child process: a hard kill during a download (D34), two processes
//! fetching the same file (D35, D35-mac), nothing written to the temp folder of the system
//! (D43) and the proxy from the environment as the app sees it (D39).
//!
//! The child is this test binary again, started with `child_process` as filter and the
//! variable `KB_HUB_TEST_CHILD` naming what it does.

mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use kb_core::mock::Gate;
use kb_core::{AnswerLevel, CancellationToken, HardwareTier, ModelFileStatus, ModelHub};
use kb_hub::{TestNetwork, TestProxy};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;
const FAST: AnswerLevel = AnswerLevel::Fast;
const CHILD: &str = "KB_HUB_TEST_CHILD";
const PAUSE: u64 = 3 << 20;

/// The models of all tests here: the layout file, fetched first, has 20 MB.
fn models() -> Vec<ModelDef> {
    let mut models = standard_models();
    find(&mut models, "layout-test")
        .file_mut("layout.onnx")
        .content = Content::generated(20 << 20, 91);
    models
}

fn layout() -> String {
    url_path("layout-test", "layout.onnx")
}

/// The seam of the child: every host to the port of the parent's server, the parent's
/// authority trusted.
fn child_network() -> TestNetwork {
    let port: u16 = std::env::var("KB_HUB_TEST_PORT").unwrap().parse().unwrap();
    TestNetwork {
        lookup: Arc::new(move |_| Some(vec![([127, 0, 0, 1], port).into()])),
        extra_root_certificates_pem: vec![std::env::var("KB_HUB_TEST_CA").unwrap().into_bytes()],
        proxy: TestProxy::None,
    }
}

/// What the child does; the parent starts it through [`spawn`].
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn child_process() {
    let Ok(mode) = std::env::var(CHILD) else {
        return;
    };
    let dir = PathBuf::from(std::env::var("KB_HUB_TEST_DIR").unwrap());
    let manifest = manifest(&models());
    match mode.as_str() {
        // Fetch the base equipment; the parent's server pauses or completes it.
        "fetch" => {
            let hub = hub_with(manifest, &dir, child_network(), patient(), None);
            hub.provide(
                SUPPORTED,
                FAST,
                None,
                Arc::new(|_| {}),
                CancellationToken::new(),
            )
            .await
            .unwrap();
            println!("CHILD DONE");
        }
        // A complete run of everything the hub does, with TEMP pointing to an empty
        // folder that the parent checks afterwards.
        "full" => {
            let package = PathBuf::from(std::env::var("KB_HUB_TEST_PACKAGE").unwrap());
            let hub = hub_with(manifest.clone(), &dir, child_network(), quick(), None);
            hub.hardware().unwrap();
            hub.storage().unwrap();
            hub.missing(SUPPORTED, AnswerLevel::Balanced).await.unwrap();
            hub.provide(
                SUPPORTED,
                FAST,
                Some(package),
                Arc::new(|_| {}),
                CancellationToken::new(),
            )
            .await
            .unwrap();
            hub.provide(
                SUPPORTED,
                AnswerLevel::Thorough,
                None,
                Arc::new(|_| {}),
                CancellationToken::new(),
            )
            .await
            .unwrap();
            assert!(
                hub.missing(SUPPORTED, AnswerLevel::Thorough)
                    .await
                    .unwrap()
                    .is_empty()
            );
            println!("CHILD DONE");
        }
        // The proxy of the environment, like the app: HTTPS_PROXY and NO_PROXY are set
        // by the parent.
        "env-proxy" => {
            let mut network = child_network();
            network.proxy = TestProxy::System;
            let hub = hub_with(manifest, &dir, network, quick(), None);
            hub.provide(
                SUPPORTED,
                FAST,
                None,
                Arc::new(|_| {}),
                CancellationToken::new(),
            )
            .await
            .unwrap();
            println!("CHILD DONE");
        }
        other => panic!("unknown child mode {other}"),
    }
}

fn spawn(mode: &str, server: &Server, dir: &Path, extra: &[(&str, String)]) -> Child {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "child_process",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, mode)
        .env("KB_HUB_TEST_PORT", server.addr.port().to_string())
        .env("KB_HUB_TEST_CA", &trusted().ca_pem)
        .env("KB_HUB_TEST_DIR", dir)
        .env_remove("HTTPS_PROXY")
        .env_remove("https_proxy")
        .env_remove("ALL_PROXY")
        .env_remove("all_proxy")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in extra {
        command.env(key, value);
    }
    command.spawn().unwrap()
}

fn finish(child: Child) {
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("CHILD DONE"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Starts a child that fetches and stops at [`PAUSE`] bytes of the layout file.
async fn paused_child(server: &Server, dir: &Path) -> (Child, Gate) {
    let gate = Gate::new();
    let content = models()[0].file("layout.onnx").content.clone();
    server.file_with(
        &layout(),
        content,
        vec![
            Plan {
                pause_at: Some((PAUSE, gate.clone())),
                ..Plan::default()
            },
            Plan::default(),
        ],
    );
    let child = spawn("fetch", server, dir, &[]);
    let part = partial(dir, "layout-test", "layout.onnx");
    assert!(
        wait_for(Duration::from_secs(60), || std::fs::metadata(&part)
            .is_ok_and(|m| m.len() == PAUSE))
        .await,
        "the child did not reach the pause"
    );
    (child, gate)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hard_kill_during_a_download_leaves_no_incomplete_target_and_the_next_start_resumes() {
    let server = Server::start();
    let models = models();
    serve_models(&server, &models);
    let dir = temp();
    let (mut child, _gate) = paused_child(&server, dir.path()).await;
    child.kill().unwrap();
    child.wait().unwrap();

    assert!(!target(dir.path(), "layout-test", "layout.onnx").exists());
    assert_eq!(
        std::fs::metadata(partial(dir.path(), "layout-test", "layout.onnx"))
            .unwrap()
            .len(),
        PAUSE
    );
    let hub = hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    );
    let recorder = Recorder::default();
    hub.provide(
        SUPPORTED,
        FAST,
        None,
        recorder.callback(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(matches!(
        first_transfer(&recorder.of("layout-test", "layout.onnx")),
        Some(ModelFileStatus::Downloading {
            done_bytes: PAUSE,
            ..
        })
    ));
    assert_eq!(
        server.requests(&layout())[1].range,
        Some(format!("bytes={PAUSE}-"))
    );
    assert_eq!(
        sha256_of_file(&target(dir.path(), "layout-test", "layout.onnx")),
        models[0].file("layout.onnx").content.sha256()
    );
    // The cache agrees: a new instance confirms every file without reading it.
    let fresh = hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    );
    assert!(fresh.missing(SUPPORTED, FAST).await.unwrap().is_empty());
    assert_eq!(fresh.checksum_bytes_read(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_fetched_by_another_process_is_io_and_its_part_stays_untouched() {
    let server = Server::start();
    let models = models();
    serve_models(&server, &models);
    // Held exclusively: on Windows through share_mode, elsewhere through the lock of the
    // operating system (F-D16-mac); `kill` is a hard kill (SIGKILL on unix).
    {
        let dir = temp();
        let (mut child, gate) = paused_child(&server, dir.path()).await;
        let part = partial(dir.path(), "layout-test", "layout.onnx");
        let before = (
            std::fs::metadata(&part).unwrap().len(),
            std::fs::metadata(&part).unwrap().modified().unwrap(),
        );

        let hub = hub_with(
            manifest(&models),
            dir.path(),
            server.network(),
            patient(),
            None,
        );
        match hub
            .provide(
                SUPPORTED,
                FAST,
                None,
                Arc::new(|_| {}),
                CancellationToken::new(),
            )
            .await
        {
            Err(kb_core::Error::ResourceBusy(message)) => {
                assert!(message.contains("another process"), "{message}")
            }
            other => panic!("{other:?}"),
        }
        let after = (
            std::fs::metadata(&part).unwrap().len(),
            std::fs::metadata(&part).unwrap().modified().unwrap(),
        );
        assert_eq!(before, after, "the part of the other process is unchanged");
        assert_eq!(server.count(&layout()), 1, "only the child's request");

        // After a hard kill of the child the call succeeds.
        child.kill().unwrap();
        child.wait().unwrap();
        hub.provide(
            SUPPORTED,
            FAST,
            None,
            Arc::new(|_| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        drop(gate);
    }

    // After a child that ends normally as well.
    let dir = temp();
    let (child, gate) = paused_child(&server, dir.path()).await;
    gate.open();
    finish(child);
    let hub = hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    );
    hub.provide(
        SUPPORTED,
        FAST,
        None,
        Arc::new(|_| {}),
        CancellationToken::new(),
    )
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_complete_run_writes_nothing_into_the_temp_folder_of_the_system() {
    let server = Server::start();
    let models = models();
    serve_models(&server, &models);
    let base = temp();
    let empty_temp = base.path().join("temp");
    let dir = base.path().join("models");
    let package = base.path().join("package");
    std::fs::create_dir_all(&empty_temp).unwrap();
    write_models(&package, &models);
    std::fs::remove_file(target(&package, "fast-test", "fast.gguf")).unwrap();
    let child = spawn(
        "full",
        &server,
        &dir,
        &[
            ("TEMP", empty_temp.display().to_string()),
            ("TMP", empty_temp.display().to_string()),
            ("KB_HUB_TEST_PACKAGE", package.display().to_string()),
        ],
    );
    finish(child);
    let left: Vec<_> = std::fs::read_dir(&empty_temp)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(
        server.count(&url_path("fast-test", "fast.gguf")) == 1,
        "the run downloaded"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_proxy_of_the_environment_is_used_and_no_proxy_is_respected() {
    let server = Server::start();
    let models = models();
    serve_models(&server, &models);
    let proxy = Proxy::start(200, server.addr);
    let proxy_url = format!("http://{}", proxy.addr);

    let dir = temp();
    finish(spawn(
        "env-proxy",
        &server,
        dir.path(),
        &[("HTTPS_PROXY", proxy_url.clone())],
    ));
    let through = proxy.connects.load(Ordering::SeqCst);
    assert!(through >= 1, "HTTPS_PROXY was used");

    let dir = temp();
    finish(spawn(
        "env-proxy",
        &server,
        dir.path(),
        &[
            ("HTTPS_PROXY", proxy_url),
            ("NO_PROXY", "huggingface.co".to_owned()),
        ],
    ));
    assert_eq!(
        proxy.connects.load(Ordering::SeqCst),
        through,
        "NO_PROXY was respected"
    );
}
