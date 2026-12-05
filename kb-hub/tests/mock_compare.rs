//! The same sequence with `MockModelHub` and with the package (D38): `missing` before
//! the setup, `provide` for the fast level, an overlapping `provide` for the balanced
//! level that is cancelled and called again, `missing` afterwards, the tier below the
//! minimum and a full disk. Equal are the resolved models (but for the model folder),
//! the lists of `missing`, the error categories and the order of `Ready` per call.

mod support;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use kb_core::mock::{Gate, MockModelHub};
use kb_core::{
    AnswerLevel, CancellationToken, ErrorKind, HardwareInfo, HardwareTier, MissingModelFile,
    ModelFileStatus, ModelHub, ModelManifest, ResolvedModel,
};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;
const BELOW: HardwareTier = HardwareTier::BelowMinimum;

/// What the comparison looks at.
#[derive(Debug, PartialEq)]
enum Step {
    Missing(Result<Vec<MissingModelFile>, ErrorKind>),
    Provide {
        result: Result<Vec<(kb_core::ModelEntry, String)>, ErrorKind>,
        ready: Vec<(String, String)>,
    },
}

fn relative(models: Vec<ResolvedModel>, dir: &Path) -> Vec<(kb_core::ModelEntry, String)> {
    models
        .into_iter()
        .map(|m| {
            let rel = m
                .dir
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (m.entry, rel)
        })
        .collect()
}

fn ready(recorder: &Recorder) -> Vec<(String, String)> {
    recorder
        .events()
        .into_iter()
        .filter(|e| e.status == ModelFileStatus::Ready)
        .map(|e| (e.model_id, e.file))
        .collect()
}

async fn provide(
    hub: &dyn ModelHub,
    dir: &Path,
    tier: HardwareTier,
    level: AnswerLevel,
    cancel: CancellationToken,
) -> Step {
    let recorder = Recorder::default();
    let result = hub
        .provide(tier, level, None, recorder.callback(), cancel)
        .await
        .map(|m| relative(m, dir))
        .map_err(|e| e.kind());
    Step::Provide {
        result,
        ready: ready(&recorder),
    }
}

async fn missing(hub: &dyn ModelHub, tier: HardwareTier, level: AnswerLevel) -> Step {
    Step::Missing(hub.missing(tier, level).await.map_err(|e| e.kind()))
}

/// The sequence; `hold` holds the first file until `release` is called.
async fn sequence(
    hub: Arc<dyn ModelHub>,
    dir: &Path,
    full: Arc<dyn ModelHub>,
    release: impl FnOnce(),
    started: impl Fn() -> bool,
) -> Vec<Step> {
    let mut steps = vec![missing(&*hub, SUPPORTED, AnswerLevel::Fast).await];

    // Fast and an overlapping balanced call; the balanced one is cancelled.
    let cancel = CancellationToken::new();
    let fast = {
        let hub = Arc::clone(&hub);
        let dir = dir.to_owned();
        tokio::spawn(async move {
            provide(
                &*hub,
                &dir,
                SUPPORTED,
                AnswerLevel::Fast,
                CancellationToken::new(),
            )
            .await
        })
    };
    let balanced = {
        let hub = Arc::clone(&hub);
        let dir = dir.to_owned();
        let cancel = cancel.clone();
        tokio::spawn(
            async move { provide(&*hub, &dir, SUPPORTED, AnswerLevel::Balanced, cancel).await },
        )
    };
    assert!(wait_for(Duration::from_secs(20), &started).await);
    tokio::time::sleep(Duration::from_millis(100)).await;
    cancel.cancel();
    let cancelled = balanced.await.unwrap();
    release();
    steps.push(fast.await.unwrap());
    steps.push(cancelled);
    steps.push(
        provide(
            &*hub,
            dir,
            SUPPORTED,
            AnswerLevel::Balanced,
            CancellationToken::new(),
        )
        .await,
    );
    steps.push(missing(&*hub, SUPPORTED, AnswerLevel::Balanced).await);
    steps.push(missing(&*hub, SUPPORTED, AnswerLevel::Thorough).await);

    // Below the minimum.
    steps.push(missing(&*hub, BELOW, AnswerLevel::Fast).await);
    steps.push(
        provide(
            &*hub,
            dir,
            BELOW,
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await,
    );
    steps.push(
        provide(
            &*hub,
            dir,
            BELOW,
            AnswerLevel::Balanced,
            CancellationToken::new(),
        )
        .await,
    );
    steps.push(missing(&*hub, BELOW, AnswerLevel::Thorough).await);

    // A full disk.
    steps.push(
        provide(
            &*full,
            dir,
            SUPPORTED,
            AnswerLevel::Thorough,
            CancellationToken::new(),
        )
        .await,
    );
    steps
}

fn huge(models: &[ModelDef]) -> ModelManifest {
    let mut models = models.to_vec();
    find(&mut models, "thorough-test")
        .file_mut("thorough.gguf")
        .size = Some(Some(1 << 60));
    manifest(&models)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_package_behaves_like_the_mock() {
    let models = standard_models();
    let manifest = manifest(&models);
    let hardware = HardwareInfo {
        total_ram_bytes: 16 << 30,
        logical_cpus: 8,
    };

    // The mock.
    let mock_dir = temp();
    let gate = Gate::new();
    let mock: Arc<dyn ModelHub> = Arc::new(
        MockModelHub::new(manifest.clone(), hardware, mock_dir.path().to_owned())
            .with_fetch_gate(gate.clone()),
    );
    let mock_full: Arc<dyn ModelHub> = Arc::new(MockModelHub::new(
        huge(&models),
        hardware,
        mock_dir.path().to_owned(),
    ));
    let mock_gate = gate.clone();
    let mock_steps = sequence(
        mock,
        mock_dir.path(),
        mock_full,
        move || gate.open(),
        move || !mock_gate.is_open(),
    )
    .await;

    // The package against the local server, holding the first file.
    let server = Server::start();
    serve_models(&server, &models);
    let hold = Gate::new();
    let first = &models[0];
    server.file_with(
        &url_path(&first.id, &first.files[0].path),
        first.files[0].content.clone(),
        vec![Plan {
            pause_at: Some((0, hold.clone())),
            ..Plan::default()
        }],
    );
    let dir = temp();
    let canonical = kb_core::canonical_path(dir.path()).unwrap();
    let real: Arc<dyn ModelHub> = Arc::new(hub_with(
        manifest,
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let real_full: Arc<dyn ModelHub> = Arc::new(hub_with(
        huge(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let path = url_path(&first.id, &first.files[0].path);
    let real_steps = sequence(
        real,
        &canonical,
        real_full,
        move || hold.open(),
        || server.count(&path) > 0,
    )
    .await;

    assert_eq!(mock_steps.len(), real_steps.len());
    for (i, (m, r)) in mock_steps.iter().zip(&real_steps).enumerate() {
        assert_eq!(m, r, "step {i}");
    }
    // The sequence covered what it should.
    assert!(matches!(
        &real_steps[2],
        Step::Provide {
            result: Err(ErrorKind::Cancelled),
            ..
        }
    ));
    assert!(matches!(
        &real_steps[10],
        Step::Provide {
            result: Err(ErrorKind::StorageFull),
            ..
        }
    ));
}
