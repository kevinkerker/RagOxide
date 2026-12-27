//! The worker process: converts one file with docling.rs and writes the result as JSON.
//!
//! Called by [`DoclingParser`](crate::DoclingParser) once per file as
//! `kb-parse-worker <file> <reply.json> [--trace]`, with the docling.rs settings in its
//! environment (README, "Worker-Prozess"). The reply goes to a file, not to standard
//! output, so that anything docling.rs prints cannot mix with it. Standard input carries
//! no data: it is the lifeline to the caller, and the worker ends when it ends
//! ([`EXIT_CALLER_GONE`], ADR 0303).
//!
//! Standard output carries the progress of PDF and images (ADR 0328): one line
//! `kb-parse-progress {"done":<pages converted>,"total":<pages>}` after a page, at most
//! every 250 ms (`PROGRESS_INTERVAL`), the first and the last page always. The caller ignores
//! every other line, so output of docling.rs on standard output does no harm.

#[cfg(feature = "docling")]
use std::ffi::OsString;
#[cfg(feature = "docling")]
use std::io::{Read, Write};
#[cfg(feature = "docling")]
use std::path::PathBuf;
#[cfg(feature = "docling")]
use std::process::ExitCode;

#[cfg(feature = "docling")]
use kb_core::DocumentFormat;
#[cfg(any(feature = "docling", test))]
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[cfg(feature = "docling")]
use crate::convert;
use crate::convert::{Converted, Failure};

/// Exit code of a worker whose standard input ended before the reply was written: the
/// caller is gone (ended, crashed or killed), nobody waits for the reply.
pub const EXIT_CALLER_GONE: i32 = 3;

/// Start of a progress line on standard output (ADR 0328).
pub(crate) const PROGRESS_PREFIX: &str = "kb-parse-progress ";

/// Shortest time between two progress lines; the first and the last page are always
/// reported.
#[cfg(any(feature = "docling", test))]
pub(crate) const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// One progress line: pages converted and pages in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PageProgress {
    pub done: u32,
    pub total: u32,
}

impl PageProgress {
    /// The line as the worker writes it, without the line break.
    #[cfg(any(feature = "docling", test))]
    pub(crate) fn line(&self) -> String {
        format!(
            "{PROGRESS_PREFIX}{}",
            serde_json::to_string(self).unwrap_or_default()
        )
    }

    /// The progress in a line of the worker's standard output, `None` for any other line.
    /// The prefix may follow other output on the same line.
    pub(crate) fn parse(line: &str) -> Option<Self> {
        let at = line.rfind(PROGRESS_PREFIX)?;
        let progress: Self =
            serde_json::from_str(line[at + PROGRESS_PREFIX.len()..].trim()).ok()?;
        (progress.total > 0 && progress.done <= progress.total).then_some(progress)
    }
}

/// Decides which page reports become lines: pages of a parallel walk finish out of order
/// and their reports may arrive out of order, so only a count above the last one passes,
/// and at most one per [`PROGRESS_INTERVAL`] unless it is the first or the last page.
#[cfg(any(feature = "docling", test))]
#[derive(Debug)]
pub(crate) struct Throttle {
    interval: Duration,
    last: Option<(Instant, u32)>,
}

#[cfg(any(feature = "docling", test))]
impl Throttle {
    pub(crate) fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
        }
    }

    /// Whether the report `done` of `total` at `now` becomes a line.
    pub(crate) fn admit(&mut self, now: Instant, done: u32, total: u32) -> bool {
        let pass = match self.last {
            None => true,
            Some((at, last)) => {
                done > last && (done == total || now.duration_since(at) >= self.interval)
            }
        };
        if pass {
            self.last = Some((now, done));
        }
        pass
    }
}

/// What the worker writes into its reply file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reply {
    /// The parsed content.
    Ok(Box<Converted>),
    /// Why the file could not be parsed.
    Err(Failure),
}

/// Entry point of the worker binary `kb-parse-worker`.
///
/// Exit code 0 when a reply was written (also for a file that could not be parsed),
/// 2 for wrong arguments or a reply that could not be written, [`EXIT_CALLER_GONE`] when
/// standard input ended first. A crash shows as any other exit; the parser then reports
/// [`kb_core::Error::Parse`].
#[cfg(feature = "docling")]
pub fn main() -> ExitCode {
    end_with_caller();
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let trace = args.iter().any(|a| a == "--trace");
    let paths: Vec<PathBuf> = args
        .iter()
        .filter(|a| *a != "--trace")
        .map(PathBuf::from)
        .collect();
    let [file, reply_path] = paths.as_slice() else {
        eprintln!("usage: kb-parse-worker <file> <reply.json> [--trace]");
        return ExitCode::from(2);
    };
    let throttle = std::sync::Mutex::new(Throttle::new(PROGRESS_INTERVAL));
    let on_page: std::sync::Arc<dyn Fn(usize, usize) + Send + Sync> =
        std::sync::Arc::new(move |done, total| {
            let done = u32::try_from(done).unwrap_or(u32::MAX);
            let total = u32::try_from(total).unwrap_or(u32::MAX);
            if total == 0 || done > total {
                return;
            }
            let mut throttle = throttle.lock().unwrap_or_else(|e| e.into_inner());
            if throttle.admit(Instant::now(), done, total) {
                // Under the lock, so lines keep their order; a failed write only loses
                // the display.
                let mut out = std::io::stdout().lock();
                let _ = writeln!(out, "{}", PageProgress { done, total }.line());
                let _ = out.flush();
            }
        });
    let reply = match DocumentFormat::from_path(file) {
        Some(format) => match convert::convert(file, format, trace, Some(on_page)) {
            Ok(converted) => Reply::Ok(Box::new(converted)),
            Err(failure) => Reply::Err(failure),
        },
        None => Reply::Err(Failure::Parse(format!(
            "unsupported format: {}",
            file.display()
        ))),
    };
    let written = std::fs::File::create(reply_path)
        .map_err(|e| e.to_string())
        .and_then(|f| {
            let mut out = std::io::BufWriter::new(f);
            serde_json::to_writer(&mut out, &reply).map_err(|e| e.to_string())?;
            std::io::Write::flush(&mut out).map_err(|e| e.to_string())
        });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!(
                "kb-parse-worker: cannot write {}: {e}",
                reply_path.display()
            );
            ExitCode::from(2)
        }
    }
}

/// Ends the process with [`EXIT_CALLER_GONE`] as soon as standard input reaches its end
/// or fails. The caller holds the other end of the pipe for the whole call and never
/// writes to it; the operating system closes it when the caller ends in any way, also
/// when it is killed, so the worker does not outlive its caller (ADR 0303, A06-mac). A
/// thread of its own waits for that, the conversion runs on.
#[cfg(feature = "docling")]
fn end_with_caller() {
    std::thread::spawn(|| {
        let mut stdin = std::io::stdin().lock();
        let mut buffer = [0u8; 64];
        loop {
            match stdin.read(&mut buffer) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        std::process::exit(EXIT_CALLER_GONE);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_progress_line_reads_back_and_other_lines_do_not() {
        let line = PageProgress { done: 3, total: 10 }.line();
        assert_eq!(line, r#"kb-parse-progress {"done":3,"total":10}"#);
        assert_eq!(
            PageProgress::parse(&line),
            Some(PageProgress { done: 3, total: 10 })
        );
        // After other output on the same line, with a carriage return.
        assert_eq!(
            PageProgress::parse(&format!("docling: page 2 {line}\r")),
            Some(PageProgress { done: 3, total: 10 })
        );
        for other in [
            "",
            "docling: warning",
            "kb-parse-progress ",
            "kb-parse-progress {\"done\":1}",
            r#"kb-parse-progress {"done":11,"total":10}"#,
            r#"kb-parse-progress {"done":0,"total":0}"#,
        ] {
            assert_eq!(PageProgress::parse(other), None, "{other}");
        }
    }

    #[test]
    fn the_throttle_passes_first_and_last_and_one_report_per_interval() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut throttle = Throttle::new(PROGRESS_INTERVAL);
        let passed: Vec<u32> = [
            (0, 1),
            (10, 2),
            (100, 3),
            (260, 4),
            (300, 5),
            (520, 6),
            (530, 10),
        ]
        .into_iter()
        .filter(|&(ms, done)| throttle.admit(at(ms), done, 10))
        .map(|(_, done)| done)
        .collect();
        // 1 first, 4 after 260 ms, 6 after 260 ms more, 10 the last page at once.
        assert_eq!(passed, [1, 4, 6, 10]);
    }

    #[test]
    fn the_throttle_never_goes_back() {
        let start = Instant::now();
        let mut throttle = Throttle::new(PROGRESS_INTERVAL);
        assert!(throttle.admit(start, 5, 10));
        // Reported late by another thread: smaller count, even after the interval.
        assert!(!throttle.admit(start + Duration::from_secs(1), 4, 10));
        assert!(!throttle.admit(start + Duration::from_secs(1), 5, 10));
        assert!(throttle.admit(start + Duration::from_secs(1), 6, 10));
        assert!(throttle.admit(start + Duration::from_secs(1), 10, 10));
        assert!(!throttle.admit(start + Duration::from_secs(2), 10, 10));
    }
}
