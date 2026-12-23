//! The check "no `llama-server` left" of the runs with real models (F-I12-mac): it
//! counts only the servers of this run, so that another `llama-server` on the machine
//! (another installation, a service of the user) does not fail the tests and the
//! measurement program. Pure cases with made-up process lists, and on Windows and macOS
//! stand-ins under the name `llama-server` that run as child and as foreign process.

#[path = "real/mod.rs"]
mod real;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use real::{Process, own_servers, processes, program_spellings};

const ROOT: u32 = 500;

fn process(pid: u32, parent: u32, program: &str) -> Process {
    Process {
        pid,
        parent,
        program: program.into(),
    }
}

#[test]
fn a_foreign_server_of_the_same_name_does_not_count() {
    let list = [
        process(1, 0, "/sbin/launchd"),
        process(ROOT, 1, "/repo/target/debug/deps/real_models"),
        process(81, 1, "/opt/homebrew/bin/llama-server"),
        process(82, 1, r"C:\Tools\llama\llama-server.exe"),
    ];
    assert_eq!(own_servers(&list, ROOT, &[]), Vec::<u32>::new());
    // Counter-check: as a child of this run the same program counts.
    let list = [
        list[1].clone(),
        process(81, ROOT, "/opt/homebrew/bin/llama-server"),
    ];
    assert_eq!(own_servers(&list, ROOT, &[]), vec![81]);
}

#[test]
fn the_watchdog_and_the_server_under_it_count() {
    let list = [
        process(ROOT, 1, "real_models"),
        process(600, ROOT, "/repo/target/debug/kb-llm-watchdog"),
        process(601, 600, "/srv/llama-b12359/llama-server"),
        process(700, ROOT, r"C:\srv\llama-server.exe"),
    ];
    assert_eq!(own_servers(&list, ROOT, &[]), vec![600, 601, 700]);
}

#[test]
fn the_configured_server_counts_without_its_parent() {
    // The watchdog died, the server lost its parent: found by its program.
    let server = "/data/llama mac/llama-b12359/llama-server";
    let list = [
        process(ROOT, 1, "real_models"),
        process(601, 1, server),
        process(602, 1, "/opt/homebrew/bin/llama-server"),
    ];
    assert_eq!(own_servers(&list, ROOT, &[server.into()]), vec![601]);
    assert_eq!(own_servers(&list, ROOT, &[]), Vec::<u32>::new());
}

#[test]
fn other_children_and_this_process_do_not_count() {
    let list = [
        process(ROOT, 1, "/x/llama-server"),
        process(600, ROOT, "/usr/bin/shasum"),
        process(601, 600, "/x/llama-server-helper"),
        process(602, ROOT, "/x/not-llama-server"),
    ];
    assert_eq!(own_servers(&list, ROOT, &[]), Vec::<u32>::new());
}

#[test]
fn a_loop_of_parent_ids_ends() {
    // Reused ids can close a loop; the walk ends without finding the root.
    let list = [
        process(ROOT, 1, "real_models"),
        process(10, 11, "/x/llama-server"),
        process(11, 10, "/x/kb-llm-watchdog"),
        process(12, 12, "/x/llama-server"),
    ];
    assert_eq!(own_servers(&list, ROOT, &[]), Vec::<u32>::new());
}

/// The process list of the system holds this test process with its program.
#[test]
fn the_process_list_holds_this_process() {
    let list = processes();
    let me = list
        .iter()
        .find(|p| p.pid == std::process::id())
        .unwrap_or_else(|| panic!("this process in the list of {} processes", list.len()));
    let name = Path::new(&me.program)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    assert!(name.starts_with("server_processes"), "{me:?}");
}

// ------------------------------------------------------------ with real processes

/// A program named `llama-server` that waits about 30 s: a link to `sleep` (macOS
/// kills a copy of a system program) or a copy of `PING.EXE` (Windows).
#[cfg(any(windows, target_os = "macos"))]
fn stand_in(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    #[cfg(windows)]
    {
        let path = dir.join("llama-server.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &path).unwrap();
        path
    }
    #[cfg(not(windows))]
    {
        let path = dir.join("llama-server");
        std::os::unix::fs::symlink("/bin/sleep", &path).unwrap();
        path
    }
}

#[cfg(any(windows, target_os = "macos"))]
fn wait_args() -> &'static [&'static str] {
    if cfg!(windows) {
        &["-n", "30", "127.0.0.1"]
    } else {
        &["30"]
    }
}

/// Starts `program` as a child of this process.
#[cfg(any(windows, target_os = "macos"))]
fn start_child(program: &Path) -> Child {
    Command::new(program)
        .args(wait_args())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// Starts `program` through a shell that ends at once, so it is not a descendant of
/// this process (like a server another program started); returns its id.
#[cfg(any(windows, target_os = "macos"))]
fn start_foreign(program: &Path) -> u32 {
    #[cfg(windows)]
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "(Start-Process -FilePath '{}' -ArgumentList '-n','30','127.0.0.1' -WindowStyle Hidden -PassThru).Id",
                program.display()
            ),
        ])
        .output()
        .unwrap();
    #[cfg(not(windows))]
    let output = Command::new("sh")
        .args(["-c", r#""$0" 30 </dev/null >/dev/null 2>&1 & echo $!"#])
        .arg(program)
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("no id from the shell: {output:?}"))
}

/// Ends the foreign stand-in also after a failed assertion.
#[cfg(any(windows, target_os = "macos"))]
struct Foreign(u32);

#[cfg(any(windows, target_os = "macos"))]
impl Drop for Foreign {
    fn drop(&mut self) {
        let _ = if cfg!(windows) {
            Command::new("taskkill")
                .args(["/F", "/PID", &self.0.to_string()])
                .output()
        } else {
            Command::new("kill")
                .args(["-9", &self.0.to_string()])
                .output()
        };
    }
}

/// Ends the child also after a failed assertion.
#[cfg(any(windows, target_os = "macos"))]
struct Own(Child);

#[cfg(any(windows, target_os = "macos"))]
impl Drop for Own {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Waits up to 10 s until `check` holds for the process list.
#[cfg(any(windows, target_os = "macos"))]
fn eventually(what: &str, check: impl Fn(&[Process]) -> bool) {
    let begin = Instant::now();
    loop {
        let list = processes();
        if check(&list) {
            return;
        }
        assert!(begin.elapsed() < Duration::from_secs(10), "{what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn only_the_servers_of_this_run_count_among_real_processes() {
    let folder = tempfile::tempdir().unwrap();
    let mine = stand_in(&folder.path().join("own server"));
    let theirs = stand_in(&folder.path().join("foreign server"));
    let root = std::process::id();

    let foreign = Foreign(start_foreign(&theirs));
    eventually("the foreign stand-in runs", |list| {
        list.iter().any(|p| p.pid == foreign.0)
    });
    // Another llama-server on the machine: not counted.
    assert!(!own_servers(&processes(), root, &[]).contains(&foreign.0));
    // Counter-check: given as the program of SERVER_VAR it counts, without parent.
    assert!(own_servers(&processes(), root, &program_spellings(&theirs)).contains(&foreign.0));

    let child = Own(start_child(&mine));
    let id = child.0.id();
    eventually("the own stand-in counts", |list| {
        own_servers(list, root, &[]).contains(&id)
    });
    drop(child);
    eventually("nothing of this run is left", |list| {
        own_servers(list, root, &[]).is_empty()
    });
    // The foreign one still runs and still does not count.
    assert!(processes().iter().any(|p| p.pid == foreign.0));
    drop(foreign);
}

/// Outside Windows the runs with real models need the watchdog of `kb-llm` next to the
/// program; if cargo has not built it, the message says how to build it.
#[cfg(not(windows))]
#[test]
fn the_watchdog_is_found_or_the_message_says_how_to_build_it() {
    match real::watchdog() {
        Ok(path) => assert!(path.ends_with("kb-llm-watchdog"), "{}", path.display()),
        Err(message) => assert!(
            message.contains("cargo build -p kb-llm --bin kb-llm-watchdog"),
            "{message}"
        ),
    }
}

/// The measurement report reads the layers on the GPU from the server's command line.
#[test]
fn the_switch_value_comes_from_the_command_line() {
    let line = "/x/kb-llm-watchdog /x/llama-b12359/llama-server -m a.gguf -ngl all -ngld all";
    assert_eq!(real::switch_value(line, "-ngl"), Some("all"));
    assert_eq!(real::switch_value(line, "-ngld"), Some("all"));
    assert_eq!(
        real::switch_value("llama-server.exe -ngl 0", "-ngl"),
        Some("0")
    );
    assert_eq!(real::switch_value("llama-server -ngl", "-ngl"), None);
    assert_eq!(real::switch_value("llama-server -t 8", "-ngl"), None);
}

/// The head of the measurement report names the machine with its memory.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn the_machine_line_names_model_and_memory() {
    let machine = real::machine();
    assert!(machine.ends_with(" GB RAM"), "{machine}");
    assert!(!machine.starts_with("unbekannt"), "{machine}");
    assert!(!real::processor().is_empty());
}
