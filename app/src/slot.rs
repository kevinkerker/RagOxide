//! The backend behind the commands, available once the wiring is done (F-O4).
//!
//! The window opens before store and index are open; commands that arrive meanwhile wait
//! in [`BackendSlot::wait`] and run once the backend is ready. After a failed start they
//! end with `config` (the app shows its own dialog and ends), after the end of the app
//! with `cancelled`.

use kb_core::ErrorKind;
use tokio::sync::watch;

use crate::api::ApiError;
use crate::backend::{ApiResult, Backend};

#[derive(Clone)]
enum State {
    Starting,
    Ready(Backend),
    Failed(String),
    Stopped,
}

/// Holds the backend once it is wired. Cheap to share by reference (Tauri state).
pub struct BackendSlot {
    state: watch::Sender<State>,
}

impl Default for BackendSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl BackendSlot {
    /// An empty slot: commands wait.
    pub fn new() -> Self {
        Self {
            state: watch::Sender::new(State::Starting),
        }
    }

    /// The backend is ready; waiting commands go on.
    pub fn set_ready(&self, backend: Backend) {
        self.state.send_replace(State::Ready(backend));
    }

    /// The start failed; waiting commands end with `config`.
    pub fn set_failed(&self, message: impl Into<String>) {
        self.state.send_replace(State::Failed(message.into()));
    }

    /// The app ends; commands end with `cancelled`. Returns the backend if it was ready.
    pub fn stop(&self) -> Option<Backend> {
        match self.state.send_replace(State::Stopped) {
            State::Ready(backend) => Some(backend),
            _ => None,
        }
    }

    /// The backend if it is ready now, without waiting.
    pub fn get(&self) -> Option<Backend> {
        match &*self.state.borrow() {
            State::Ready(backend) => Some(backend.clone()),
            _ => None,
        }
    }

    /// Waits until the backend is ready (or the start failed, or the app ends).
    pub async fn wait(&self) -> ApiResult<Backend> {
        let mut receiver = self.state.subscribe();
        let state = receiver
            .wait_for(|state| !matches!(state, State::Starting))
            .await
            .map_err(|_| ApiError::new(ErrorKind::Cancelled, "the app is shutting down"))?
            .clone();
        match state {
            State::Ready(backend) => Ok(backend),
            State::Failed(message) => Err(ApiError::new(ErrorKind::Config, message)),
            State::Starting | State::Stopped => Err(ApiError::new(
                ErrorKind::Cancelled,
                "the app is shutting down",
            )),
        }
    }
}
