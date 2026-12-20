//! Computer, load, commit and time for the run data (F-N12, ADR 0187).
//!
//! Everything here blocks (sleeping for the load window, starting `git`); the library
//! calls it on a thread of its own and awaits the result, so the executor never blocks.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kb_core::CancellationToken;

use crate::report::SystemInfo;

/// Commit and state of the working tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    /// Commit hash, or `unknown`.
    pub commit: String,
    /// `true` if the working tree has changes; `None` if unknown.
    pub modified: Option<bool>,
}

/// Processor, threads, memory and the processor load over `window` (at least 200 ms,
/// the shortest interval the measurement supports).
///
/// The window is waited for in short steps against `cancel`: a cancel ends it at once,
/// and the load is then the one over the time waited (`load_window_ms` says how long).
pub fn probe(window: Duration, cancel: &CancellationToken) -> SystemInfo {
    let window = window.max(Duration::from_millis(200));
    let threads = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    let Ok(mut system) = sysinfo::System::new() else {
        return SystemInfo {
            processor: "unknown".into(),
            threads,
            memory_bytes: 0,
            load_before_percent: f64::NAN,
            load_window_ms: 0,
        };
    };
    system.refresh_cpu_all();
    let started = Instant::now();
    while !cancel.is_cancelled() {
        let left = window.saturating_sub(started.elapsed());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(Duration::from_millis(20)));
    }
    let window = started.elapsed();
    system.refresh_cpu_usage();
    system.refresh_memory();
    let processor = system
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_owned())
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| "unknown".into());
    SystemInfo {
        processor,
        threads,
        memory_bytes: system.total_memory(),
        load_before_percent: f64::from(system.global_cpu_usage()),
        load_window_ms: u64::try_from(window.as_millis()).unwrap_or(u64::MAX),
    }
}

/// Commit and state of the working tree in `folder`, from `git`; `unknown` if `git` is
/// missing or `folder` is not in a repository.
pub fn revision(folder: &Path) -> Revision {
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(folder)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    match git(&["rev-parse", "HEAD"]) {
        Some(commit) if !commit.trim().is_empty() => Revision {
            commit: commit.trim().to_owned(),
            modified: git(&["status", "--porcelain"]).map(|s| !s.trim().is_empty()),
        },
        _ => Revision {
            commit: "unknown".into(),
            modified: None,
        },
    }
}

/// The current time, UTC, RFC 3339 with seconds (`2026-12-12T10:04:05Z`).
pub fn now_utc() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format_utc(seconds)
}

/// Seconds since 1970 as RFC 3339, UTC.
pub fn format_utc(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    let (hour, minute, second) = (rest / 3600, rest % 3600 / 60, rest % 60);
    // Civil date from days since 1970-01-01 (proleptic Gregorian calendar).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_dates() {
        assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(format_utc(1_798_675_200 + 3661), "2026-12-31T01:01:01Z");
    }
}
