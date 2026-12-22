//! Desktop app of the knowledge base (Tauri 2).
//!
//! Exposes the commands and events the user interface in `ui/` is built against, over a
//! backend built from the real crates ([`wiring`]). With the feature `mock-backend` the
//! app runs on the Phase 0 backend over the mocks of `kb-core` instead (module `mock`, F-O1).
//!
//! - `api`: arguments, results, errors and the event list (data types come from
//!   `kb-core` with its feature `ts`),
//! - `commands`: the command list and the Tauri glue,
//! - `backend`: the command logic, testable without a window,
//! - `wiring`, `lazy`, `pending`: the real backend, its lazy models and the placeholder
//!   for answering (stage 1, ADR 0238),
//! - `slot`, `start_error`, `paths`, `log`: start, end, files and log of the app,
//! - `bindings`: generation of `ui/api/bindings.ts`.

pub mod api;
pub mod backend;
mod bindings;
mod commands;
pub mod lazy;
pub mod log;
#[cfg(feature = "mock-backend")]
pub mod mock;
pub mod paths;
pub mod pending;
pub mod slot;
pub mod start_error;
pub mod wiring;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kb_core::ColorScheme;
use tauri::{AppHandle, Emitter, Manager, RunEvent, Theme};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

pub use bindings::generate_bindings;

use crate::slot::BackendSlot;

/// Time the app waits at its end for running work to stop (F-O9).
pub const SHUTDOWN_LIMIT: Duration = Duration::from_secs(5);

/// Native window theme for the colour scheme setting (ADR 0024): `None` follows the
/// operating system. Applied to the title bar, which the web view cannot style.
pub fn window_theme(scheme: ColorScheme) -> Option<Theme> {
    match scheme {
        ColorScheme::System => None,
        ColorScheme::Light => Some(Theme::Light),
        ColorScheme::Dark => Some(Theme::Dark),
    }
}

fn apply_theme(app: &AppHandle, scheme: ColorScheme) {
    app.set_theme(window_theme(scheme));
}

/// Makes `aws-lc-rs` the default crypto provider of rustls (ADR 0266). The program holds
/// both `ring` (through the index) and `aws-lc-rs` (through the model hub); without a
/// default, building a TLS configuration without an explicit provider panics. Called
/// first thing at start; later calls change nothing.
pub fn install_crypto_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// The wired backend until the end of the app.
#[derive(Default)]
struct Running(Mutex<Option<wiring::Wired>>);

fn event_sink(handle: AppHandle) -> backend::EventSink {
    Arc::new(move |event: api::Event| match event.payload() {
        Ok(payload) => {
            if let api::Event::SettingsChanged(settings) = &event {
                apply_theme(&handle, settings.color_scheme);
            }
            if handle.emit(event.name(), payload).is_err() {
                log::event(&format!("cannot emit {}", event.name()));
            }
        }
        Err(_) => log::event(&format!("cannot serialise {}", event.name())),
    })
}

/// Builds the backend in the background, so the window shows at once (F-O4).
fn start(app: &AppHandle) -> tauri::Result<()> {
    let data_dir = app.path().app_local_data_dir()?;
    if std::fs::create_dir_all(data_dir.join(paths::LOGS_DIR)).is_ok() {
        log::init(&data_dir.join(paths::LOGS_DIR));
    }
    log::event(&format!("start, version {}", env!("CARGO_PKG_VERSION")));
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let begun = Instant::now();
        let emit = event_sink(handle.clone());
        #[cfg(feature = "mock-backend")]
        let result = start_mock(&data_dir, emit).await;
        #[cfg(not(feature = "mock-backend"))]
        let result = start_real(&handle, data_dir, emit).await;
        match result {
            Ok(backend) => {
                if let Ok(settings) = backend.get_settings().await {
                    apply_theme(&handle, settings.color_scheme);
                }
                handle.state::<BackendSlot>().set_ready(backend);
                log::event(&format!("ready after {} ms", begun.elapsed().as_millis()));
            }
            Err(error) => fail(&handle, error).await,
        }
    });
    Ok(())
}

#[cfg(not(feature = "mock-backend"))]
async fn start_real(
    handle: &AppHandle,
    data_dir: std::path::PathBuf,
    emit: backend::EventSink,
) -> Result<backend::Backend, start_error::StartError> {
    let programs = paths::Programs::next_to_executable().map_err(|e| {
        start_error::StartError::new(start_error::StartFailure::Configuration, e.to_string())
    })?;
    let config = wiring::WiringConfig::new(data_dir, programs);
    let wired = wiring::wire(config, wiring::Components::default(), emit).await?;
    let backend = wired.backend.clone();
    if !wired.notices.is_empty() {
        let language = backend
            .get_settings()
            .await
            .map_or_else(|_| start_error::system_language(), |s| s.ui_language);
        for notice in &wired.notices {
            match notice {
                wiring::StartNotice::IndexRebuilt { .. } => {
                    log::event("index rebuilt");
                    handle
                        .dialog()
                        .message(start_error::text(language, "start_index_rebuilt"))
                        .kind(MessageDialogKind::Info)
                        .show(|_| {});
                }
            }
        }
    }
    *handle
        .state::<Running>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(wired);
    Ok(backend)
}

#[cfg(feature = "mock-backend")]
async fn start_mock(
    data_dir: &std::path::Path,
    emit: backend::EventSink,
) -> Result<backend::Backend, start_error::StartError> {
    let config = mock::MockConfig {
        models_dir: data_dir.join(paths::MODELS_DIR),
        pace: Duration::from_millis(40),
        // The app starts without models, so the setup shows.
        provided: Vec::new(),
        ..mock::MockConfig::default()
    };
    mock::seeded_backend(emit, &config)
        .await
        .map(|setup| setup.backend)
        .map_err(|e| {
            start_error::StartError::new(start_error::StartFailure::Configuration, e.to_string())
        })
}

/// A failed start: dialog in the language of the system, then the end with the exit code
/// of the failure (F-O5). Nothing was changed on disk.
async fn fail(handle: &AppHandle, error: start_error::StartError) {
    log::event(&format!("start failed: {:?}", error.failure));
    handle
        .state::<BackendSlot>()
        .set_failed(format!("{:?}", error.failure));
    let (title, message) = error.dialog(start_error::system_language());
    let dialog = handle.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        dialog
            .dialog()
            .message(message)
            .title(title)
            .kind(MessageDialogKind::Error)
            .blocking_show();
    })
    .await;
    handle.exit(error.exit_code());
}

/// Ends running work and frees the components, at most [`SHUTDOWN_LIMIT`] (F-O9). Runs on
/// the main thread when the event loop ends: after the last window closed, and when
/// Windows ends the session (`WM_ENDSESSION` ends the event loop before the process).
fn shutdown(app: &AppHandle) {
    let begun = Instant::now();
    let backend = app.state::<BackendSlot>().stop();
    let wired = app.try_state::<Running>().and_then(|running| {
        running
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    });
    let finished = tauri::async_runtime::block_on(tokio::time::timeout(SHUTDOWN_LIMIT, async {
        match (wired, backend) {
            (Some(wired), backend) => {
                // The wired value must hold the last references, so that the store
                // closes on the blocking thread of `Wired::shutdown`.
                drop(backend);
                wired.shutdown().await;
            }
            (None, Some(backend)) => backend.shutdown().await,
            (None, None) => {}
        }
    }));
    log::event(&format!(
        "shutdown {} after {} ms",
        if finished.is_ok() { "done" } else { "cut off" },
        begun.elapsed().as_millis()
    ));
}

/// Starts the application.
pub fn run() -> tauri::Result<()> {
    install_crypto_provider();
    let app = tauri::Builder::default()
        // First plugin (ADR 0246): a second start brings this window to the front and
        // ends with exit code 0, before it opens database or index.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(BackendSlot::new())
        .manage(Running::default())
        .setup(|app| {
            start(app.handle())?;
            Ok(())
        })
        .invoke_handler(commands::invoke_handler())
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            shutdown(app);
        }
    });
    Ok(())
}
