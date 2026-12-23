//! Watchdog for `llama-server` where no job object exists (macOS; ADR 0303, F-F4-mac).
//!
//! `kb-llm-watchdog <server> [arguments...]` starts the server with the arguments, with
//! its own standard output and error output and an empty standard input. Its own
//! standard input carries no data: it is the lifeline to the caller. When it reaches its
//! end, the watchdog kills the server, waits for its end and exits with
//! [`EXIT_CALLER_GONE`]. The operating system closes the pipe when the caller ends in any
//! way, also after `kill -9`, so the server does not outlive the app. `llama-server`
//! itself does not watch its standard input.
//!
//! When the server ends on its own, the watchdog exits with the server's exit code, or
//! with 128 plus the signal number if a signal ended it (as a shell reports it). The
//! watchdog exits with 2 for missing arguments and with 127 if the server cannot be
//! started, with the reason on the error output. No `unsafe`; the end of the server is
//! awaited with the process support of `tokio`, which the package uses anyway.

use std::ffi::OsString;
use std::io::Read;
use std::process::{ExitCode, ExitStatus, Stdio};

use tokio::sync::oneshot;

/// Exit code after the standard input ended: the caller is gone, the server is killed.
const EXIT_CALLER_GONE: u8 = 3;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(server) = args.next() else {
        eprintln!("usage: kb-llm-watchdog <server> [arguments...]");
        return ExitCode::from(2);
    };
    let arguments: Vec<OsString> = args.collect();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("kb-llm-watchdog: no runtime: {error}");
            return ExitCode::from(127);
        }
    };
    runtime.block_on(run(server, arguments))
}

/// Starts the server and waits for its end or for the end of standard input, whichever
/// comes first; no polling, so the end of the server is passed on at once.
async fn run(server: OsString, arguments: Vec<OsString>) -> ExitCode {
    let mut child = match tokio::process::Command::new(&server)
        .args(&arguments)
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            eprintln!(
                "kb-llm-watchdog: cannot start {}: {error}",
                std::path::Path::new(&server).display()
            );
            return ExitCode::from(127);
        }
    };
    tokio::select! {
        status = child.wait() => {
            if let Ok(status) = status {
                return ExitCode::from(exit_code(status));
            }
        }
        _ = caller_gone() => {}
    }
    let _ = child.kill().await;
    ExitCode::from(EXIT_CALLER_GONE)
}

/// Resolves when standard input reaches its end or fails; a thread of its own reads it
/// (blocking), the runtime keeps waiting for the server.
fn caller_gone() -> oneshot::Receiver<()> {
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || {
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
        let _ = sender.send(());
    });
    receiver
}

/// The exit code to pass on: the server's own, or 128 plus the signal that ended it.
fn exit_code(status: ExitStatus) -> u8 {
    if let Some(code) = status.code() {
        return code.clamp(0, 255) as u8;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return (128 + signal).clamp(0, 255) as u8;
        }
    }
    1
}
