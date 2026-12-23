//! The watchdog `kb-llm-watchdog` on its own (ADR 0303, F-F4-mac): it ends its server
//! when its standard input ends and passes the server's exit code on. Outside Windows
//! only, where it is used; the child is a shell that prints its process id.

#![cfg(not(windows))]

mod common;

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::pid_alive;

fn watchdog() -> Command {
    Command::new(env!("CARGO_BIN_EXE_kb-llm-watchdog"))
}

/// Starts the watchdog with `sh -c <script>` as its server; the script prints its
/// process id first. Returns the watchdog and the id of its server.
fn start(script: &str) -> (Child, u32) {
    let mut child = watchdog()
        .args(["/bin/sh", "-c", &format!("echo $$; {script}")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let pid = line.trim().parse().expect("the server printed its id");
    (child, pid)
}

/// Waits up to 5 s for the end of `pid`; how long it took.
fn wait_gone(pid: u32) -> Option<Duration> {
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_secs(5) {
        if !pid_alive(pid) {
            return Some(begin.elapsed());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

#[test]
fn the_end_of_stdin_ends_the_server() {
    let (mut child, server) = start("exec sleep 60");
    std::thread::sleep(Duration::from_millis(200));
    assert!(pid_alive(server));
    assert!(child.try_wait().unwrap().is_none(), "the watchdog waits");
    drop(child.stdin.take());
    let took = wait_gone(server).expect("the server ended within 5 s");
    assert_eq!(child.wait().unwrap().code(), Some(3));
    println!("server ended {took:?} after stdin closed");
}

/// Counter-check: as long as standard input stays open, the server runs on.
#[test]
fn an_open_stdin_keeps_the_server() {
    let (mut child, server) = start("exec sleep 60");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(pid_alive(server));
    assert!(child.try_wait().unwrap().is_none());
    drop(child.stdin.take());
    wait_gone(server).expect("the server ended");
    let _ = child.wait();
}

#[test]
fn the_exit_code_of_the_server_is_passed_on() {
    // `wait` closes standard input first; it stays open here, as in the app.
    let (mut child, _) = start("exit 5");
    let _stdin = child.stdin.take();
    assert_eq!(child.wait().unwrap().code(), Some(5));
    // A signal shows as 128 plus its number, as a shell reports it.
    let (mut child, _) = start("kill -9 $$");
    let _stdin = child.stdin.take();
    assert_eq!(child.wait().unwrap().code(), Some(137));
}

#[test]
fn usage_and_missing_server_are_reported() {
    let output = watchdog().stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage"));
    let output = watchdog()
        .arg("/nonexistent/llama-server")
        .stdin(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot start"));
}
