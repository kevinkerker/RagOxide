//! Local log of the app without contents (ADR 0247).
//!
//! Lines go to `logs/ragoxide.log` in the data folder, at most [`MAX_FILE_BYTES`] per
//! file and [`KEPT_FILES`] files (`ragoxide.log`, `ragoxide.1.log`, …). The log holds
//! events, error kinds and durations only: no text from documents, questions or answers
//! and no paths. Callers pass fixed texts and kinds, never messages of components, which
//! may contain both. A panic hook writes the source location of a panic, not its message.
//! Nothing is sent anywhere.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Name of the current log file.
pub const LOG_FILE: &str = "ragoxide.log";
/// Size after which the log moves on to a new file.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Number of log files kept, the current one included.
pub const KEPT_FILES: usize = 5;

/// A log in one folder.
pub struct Log {
    dir: PathBuf,
    file: Mutex<Option<File>>,
}

fn rotated(dir: &Path, n: usize) -> PathBuf {
    if n == 0 {
        dir.join(LOG_FILE)
    } else {
        dir.join(format!("ragoxide.{n}.log"))
    }
}

impl Log {
    /// The log in `dir`; the folder must exist.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            file: Mutex::new(None),
        }
    }

    /// Writes one line with the time in seconds since 1970. Errors are ignored: the log
    /// never stops the app.
    pub fn write(&self, text: &str) {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        let current = rotated(&self.dir, 0);
        if current
            .metadata()
            .is_ok_and(|meta| meta.len() >= MAX_FILE_BYTES)
        {
            *file = None;
            for n in (0..KEPT_FILES - 1).rev() {
                let _ = std::fs::rename(rotated(&self.dir, n), rotated(&self.dir, n + 1));
            }
        }
        if file.is_none() {
            *file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&current)
                .ok();
        }
        if let Some(file) = file.as_mut() {
            let seconds = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let line = text.replace(['\r', '\n'], " ");
            let _ = writeln!(file, "{seconds} {line}");
        }
    }
}

static LOG: OnceLock<Log> = OnceLock::new();

/// Opens the log of the app in `dir` and installs the panic hook. Later calls do nothing.
pub fn init(dir: &Path) {
    if LOG.set(Log::new(dir)).is_ok() {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let place = info.location().map_or_else(
                || "unknown".to_owned(),
                |l| format!("{}:{}", l.file(), l.line()),
            );
            event(&format!("panic at {place}"));
            previous(info);
        }));
    }
}

/// Writes an event to the log of the app, if it is open. `text` must hold no content
/// and no path.
pub fn event(text: &str) {
    if let Some(log) = LOG.get() {
        log.write(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_rotates_and_keeps_five_files() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path());
        let line = "x".repeat(1000);
        // About 7 MB: more than the five files can hold.
        for _ in 0..7 * 1024 {
            log.write(&line);
        }
        let mut files: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        assert_eq!(
            files,
            [
                "ragoxide.1.log",
                "ragoxide.2.log",
                "ragoxide.3.log",
                "ragoxide.4.log",
                "ragoxide.log"
            ]
        );
        for file in files {
            let size = std::fs::metadata(dir.path().join(file)).unwrap().len();
            assert!(size <= MAX_FILE_BYTES + 1100, "{size}");
        }
    }

    #[test]
    fn a_line_stays_one_line() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log::new(dir.path());
        log.write("a\nb\r\nc");
        let text = std::fs::read_to_string(dir.path().join(LOG_FILE)).unwrap();
        assert_eq!(text.lines().count(), 1);
    }
}
