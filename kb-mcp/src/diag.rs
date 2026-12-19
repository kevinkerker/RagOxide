//! Diagnostics on stderr only (F-J12): method, request id, duration and error kind,
//! never content of questions, answers or documents and never paths.
//!
//! Off unless the environment variable [`LOG_VARIABLE`] is `error`, `info` or `debug`.

use std::io::Write;
use std::sync::OnceLock;

/// Environment variable with the level of the diagnostics: `off` (default), `error`,
/// `info` or `debug`.
pub const LOG_VARIABLE: &str = "RAGOXIDE_MCP_LOG";

/// Level of a diagnostic line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Error = 1,
    Info = 2,
    Debug = 3,
}

fn threshold() -> u8 {
    static LEVEL: OnceLock<u8> = OnceLock::new();
    *LEVEL.get_or_init(|| match std::env::var(LOG_VARIABLE).as_deref() {
        Ok("error") => 1,
        Ok("info") => 2,
        Ok("debug") => 3,
        _ => 0,
    })
}

/// Writes one line to stderr if `level` is enabled. Callers pass only method names,
/// ids, durations and error kinds.
pub(crate) fn log(level: Level, message: std::fmt::Arguments<'_>) {
    if level as u8 > threshold() {
        return;
    }
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "ragoxide-mcp: {message}");
}

/// The one line on stderr, whatever the level, when a connection over stdio ended
/// because the client closed it while answers were still due (F-J8, ADR 0292).
pub(crate) fn client_gone_notice() {
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(
        stderr,
        "ragoxide-mcp: the client closed the connection before all answers were written"
    );
}

/// `method` if it is a method of the protocol, otherwise a placeholder: an unknown
/// method name comes from the client and may carry content (J31).
pub(crate) fn method_label(method: &str) -> &str {
    const KNOWN: [&str; 8] = [
        "initialize",
        "ping",
        "server/discover",
        "tools/list",
        "tools/call",
        "resources/list",
        "resources/read",
        "resources/templates/list",
    ];
    if KNOWN.contains(&method) {
        method
    } else {
        "unknown method"
    }
}
