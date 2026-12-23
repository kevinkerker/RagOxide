//! The worker process: converts one file with docling.rs and writes the result as JSON.
//!
//! Called by [`DoclingParser`](crate::DoclingParser) once per file as
//! `kb-parse-worker <file> <reply.json> [--trace]`, with the docling.rs settings in its
//! environment (README, "Worker-Prozess"). The reply goes to a file, not to standard
//! output, so that anything docling.rs prints cannot mix with it. Standard input carries
//! no data: it is the lifeline to the caller, and the worker ends when it ends
//! ([`EXIT_CALLER_GONE`], ADR 0303).

#[cfg(feature = "docling")]
use std::ffi::OsString;
#[cfg(feature = "docling")]
use std::io::Read;
#[cfg(feature = "docling")]
use std::path::PathBuf;
#[cfg(feature = "docling")]
use std::process::ExitCode;

#[cfg(feature = "docling")]
use kb_core::DocumentFormat;
use serde::{Deserialize, Serialize};

#[cfg(feature = "docling")]
use crate::convert;
use crate::convert::{Converted, Failure};

/// Exit code of a worker whose standard input ended before the reply was written: the
/// caller is gone (ended, crashed or killed), nobody waits for the reply.
pub const EXIT_CALLER_GONE: i32 = 3;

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
    let reply = match DocumentFormat::from_path(file) {
        Some(format) => match convert::convert(file, format, trace) {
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
