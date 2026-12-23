//! Local answer model via the bundled `llama-server` (package F): [`LlamaGenerator`]
//! implements [`kb_core::Generator`].
//!
//! The generator starts and watches one `llama-server` process, loads the answer model
//! of the requested level (from [`kb_core::ModelManifest::answer_model`], with its
//! drafter where the manifest names one for the hardware tier), streams phases and text,
//! cancels at once and catches crashes. The answer model counts tokens through
//! [`kb_core::Generator::count_tokens`]; this package has no `TokenCounter`. On Windows
//! only the CPU is used (`-ngl 0`, ADR 0160), on macOS all layers go to the GPU through
//! Metal (`-ngl all`, ADR 0301); reasoning is off (ADR 0169), and `Balanced` and
//! `Thorough` are unloaded after an idle time (ADR 0170). The runtime of `llama-server`
//! in the manifest follows the platform ([`server_runtime_for_target`], ADR 0304).
//! Outside Windows the server runs under the watchdog `kb-llm-watchdog` of this package,
//! which ends it when the app ends (ADR 0303).
//!
//! Depends only on `kb-core` from the workspace. See `README.md` for the switches of the
//! server, the mapping onto phases and the known limits.

mod config;
mod generator;
mod manager;
mod platform;
mod protocol;
mod server;
mod sse;
mod tail;

pub use config::{DEFAULT_IDLE_TIMEOUT, GeneratorConfig, watchdog_file_name};
pub use generator::LlamaGenerator;
pub use platform::{server_file, server_runtime, server_runtime_for_target, server_runtime_id};
