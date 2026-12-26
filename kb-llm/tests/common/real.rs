//! Helpers for runs with the real `llama-server` and the real models (F-F12): the two
//! variables, checksums against `models.toml`, prompts from the German corpus, and the
//! command line, ports and connections of the running server. Shared by the tests with
//! the real server and the measurement program.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use kb_core::{
    AnswerLevel, GenerationRequest, Generator, HardwareTier, Message, ModelManifest, Role,
};

/// Folder with `llama-server` of the runtime of [`kb_llm::server_runtime_for_target`]: on
/// Windows the unpacked release archive, on macOS the out folder of
/// `app/bundle/build-llama-server.sh` (F-F12, F-F12-mac; ADR 0315).
pub const SERVER_VAR: &str = "RAGOXIDE_TEST_LLAMA_SERVER_DIR";
/// Model folder in the layout `<id>/<path>`.
pub const MODELS_VAR: &str = "RAGOXIDE_TEST_APP_MODELS_DIR";

/// The two folders of F-F12.
#[derive(Debug, Clone)]
pub struct RealEnv {
    pub server_dir: PathBuf,
    pub models: PathBuf,
}

impl RealEnv {
    /// The folders, or `None` with a visible "übersprungen" naming the missing variable.
    pub fn get(test: &str) -> Option<Self> {
        let server_dir = std::env::var_os(SERVER_VAR);
        let models = std::env::var_os(MODELS_VAR);
        match (server_dir, models) {
            (Some(server_dir), Some(models)) => Some(Self {
                server_dir: server_dir.into(),
                models: models.into(),
            }),
            (server_dir, _) => {
                let missing = if server_dir.is_none() {
                    SERVER_VAR
                } else {
                    MODELS_VAR
                };
                eprintln!("{test}: übersprungen, {missing} ist nicht gesetzt");
                None
            }
        }
    }

    /// The program `llama-server` of the platform's runtime in the server folder.
    pub fn server(&self) -> PathBuf {
        let manifest = repo_manifest();
        let runtime = kb_llm::server_runtime_for_target(&manifest).expect("a runtime");
        let file = kb_llm::server_file(runtime, std::env::consts::OS).expect("the program");
        relative(&self.server_dir, &file.path)
    }
}

fn hash_cache() -> &'static Mutex<HashMap<PathBuf, String>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// SHA-256 of a file as lowercase hex, computed by `certutil` of Windows (several
/// gigabytes per minute, unlike a hash in a test build without optimisation); each file
/// is hashed once per process.
pub fn sha256(path: &Path) -> std::io::Result<String> {
    if let Some(hash) = hash_cache().lock().unwrap().get(path) {
        return Ok(hash.clone());
    }
    if !path.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no file"));
    }
    let hash = sha256_by_tool(path)?;
    hash_cache()
        .lock()
        .unwrap()
        .insert(path.to_path_buf(), hash.clone());
    Ok(hash)
}

/// SHA-256 of a file from `certutil`.
#[cfg(windows)]
fn sha256_by_tool(path: &Path) -> std::io::Result<String> {
    let output = Command::new("certutil")
        .arg("-hashfile")
        .arg(path)
        .arg("SHA256")
        .output()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.replace(' ', "").to_ascii_lowercase())
        .find(|line| line.len() == 64 && line.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| std::io::Error::other("certutil printed no SHA-256"))
}

/// SHA-256 of a file from `shasum` (first word of its output).
#[cfg(not(windows))]
fn sha256_by_tool(path: &Path) -> std::io::Result<String> {
    let output = Command::new("shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()?;
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .map(str::to_ascii_lowercase)
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| std::io::Error::other("shasum printed no SHA-256"))
}

/// Checks one file against its expected SHA-256.
pub fn verify_file(path: &Path, expected: &str) -> Result<(), String> {
    let actual = sha256(path).map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "{} does not match models.toml: SHA-256 {actual}, expected {expected}",
            path.display()
        ))
    }
}

/// Checks the files of the server that `models.toml` lists for the platform's runtime
/// (F40, F40-mac): on Windows every file of the release archive against its SHA-256; on
/// macOS the program of the own build (ADR 0315), which has no checksum: that it is there
/// and that `--version` names build and commit of `models.toml`.
pub fn verify_server(manifest: &ModelManifest, env: &RealEnv) -> Result<(), String> {
    let runtime = kb_llm::server_runtime_for_target(manifest).map_err(|e| e.to_string())?;
    let Some(program) = kb_llm::server_file(runtime, std::env::consts::OS) else {
        return Err(format!("runtime {} lists no llama-server", runtime.id));
    };
    let mut checked = 0;
    for file in runtime.files.iter().filter(|f| f.archive.is_some()) {
        let expected = file
            .sha256
            .as_deref()
            .ok_or("runtime file without checksum")?;
        verify_file(&relative(&env.server_dir, &file.path), expected)?;
        checked += 1;
    }
    if program.archive.is_some() && checked < 3 {
        return Err(format!("only {checked} server files listed in models.toml"));
    }
    let path = relative(&env.server_dir, &program.path);
    if !path.is_file() {
        return Err(format!("{} cannot be read: no file", path.display()));
    }
    if program.sha256.is_none() {
        check_build(&path, runtime)?;
    }
    Ok(())
}

/// The version line an own build of `runtime` prints (`llama-server --version`):
/// `build <n>, commit <first 9 digits>` from the version (`b<n>`) and the commit at the
/// end of `source` (ADR 0315).
fn expected_build(runtime: &kb_core::RuntimeEntry) -> String {
    let build = runtime
        .version
        .as_deref()
        .unwrap_or_default()
        .trim_start_matches('b');
    let commit = runtime.source.rsplit('/').next().unwrap_or_default();
    format!("build {build}, commit {}", &commit[..commit.len().min(9)])
}

/// Runs `program --version` and checks it names the build of `runtime`.
fn check_build(program: &Path, runtime: &kb_core::RuntimeEntry) -> Result<(), String> {
    let output = std::process::Command::new(program)
        .arg("--version")
        .output()
        .map_err(|e| format!("{} cannot be started: {e}", program.display()))?;
    let text = String::from_utf8_lossy(&output.stderr).into_owned()
        + &String::from_utf8_lossy(&output.stdout);
    let expected = expected_build(runtime);
    if output.status.success() && text.contains(&expected) {
        Ok(())
    } else {
        Err(format!(
            "{} is not the build of models.toml: expected \"{expected}\", got \"{}\"",
            program.display(),
            text.trim()
        ))
    }
}

/// `folder` joined with a manifest path whose parts are separated by `/`.
fn relative(folder: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(folder.to_path_buf(), |p, part| p.join(part))
}

/// The process of the server itself for the id `generator.server_pid()` returns: outside
/// Windows that is the watchdog, and the server is its only child.
#[cfg(not(windows))]
pub fn server_process(pid: u32) -> u32 {
    let output = Command::new("pgrep")
        .args(["-P", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .next()
        .unwrap_or(pid)
}

/// The process of the server itself; on Windows the server runs without watchdog.
#[cfg(windows)]
pub fn server_process(pid: u32) -> u32 {
    pid
}

/// Process ids of the running `llama-server` processes started from the folder of
/// [`SERVER_VAR`]; other servers of the same name (another installation) do not count.
#[cfg(not(windows))]
pub fn server_pids() -> Vec<u32> {
    let Some(env) = std::env::var_os(SERVER_VAR) else {
        return Vec::new();
    };
    let server = RealEnv {
        server_dir: env.into(),
        models: PathBuf::new(),
    }
    .server();
    let server = server.to_string_lossy().into_owned();
    let output = Command::new("ps")
        .args(["-axo", "pid=,stat=,command="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.trim_start().splitn(3, ' ');
            let pid = parts.next()?.parse().ok()?;
            let stat = parts.next()?.trim();
            let command = parts.next()?.trim_start();
            (!stat.starts_with('Z') && command.starts_with(server.as_str())).then_some(pid)
        })
        .collect()
}

/// Process ids of all running `llama-server.exe`.
#[cfg(windows)]
pub fn server_pids() -> Vec<u32> {
    let output = Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq llama-server.exe", "/FO", "CSV", "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|l| l.split("\",\"").nth(1))
        .filter_map(|p| p.trim_matches('"').parse().ok())
        .collect()
}

/// Kills the server process `pid` hard, like a crash.
pub fn kill_hard(pid: u32) -> bool {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("taskkill");
        command.args(["/F", "/PID"]);
        command
    } else {
        let mut command = Command::new("kill");
        command.arg("-9");
        command
    };
    command
        .arg(pid.to_string())
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Whether the files of `level` on `tier` are present (`Ok(false)` if not all are), and
/// if so, whether they match `models.toml`.
pub fn verify_level(
    manifest: &ModelManifest,
    env: &RealEnv,
    tier: HardwareTier,
    level: AnswerLevel,
) -> Result<bool, String> {
    let entry = manifest
        .answer_model(tier, level)
        .ok_or("level not offered")?;
    let paths: Vec<(PathBuf, &str)> = entry
        .files
        .iter()
        .map(|f| {
            let path = f
                .path
                .split('/')
                .fold(env.models.join(&entry.id), |p, part| p.join(part));
            (path, f.sha256.as_deref().unwrap_or(""))
        })
        .collect();
    if !paths.iter().all(|(p, _)| p.is_file()) {
        return Ok(false);
    }
    for (path, expected) in paths {
        verify_file(&path, expected)?;
    }
    Ok(true)
}

/// The manifest of the repository.
pub fn repo_manifest() -> ModelManifest {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../models.toml");
    ModelManifest::from_toml_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The manifest with the drafter of every answer model switched off (for load times
/// without drafter on `Supported`).
pub fn without_drafters(manifest: &ModelManifest) -> ModelManifest {
    let mut manifest = manifest.clone();
    for model in manifest.models.iter_mut().filter(|m| m.level.is_some()) {
        if let Some(draft) = model.mtp_draft.take() {
            model.files.retain(|f| f.path != draft);
            model.mtp_tiers.clear();
        }
    }
    manifest
}

/// The articles of the Grundgesetz from the corpus, as in the measurement of
/// `docs/analyse/tempomessung.md` ("Prompts").
pub fn articles() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../corpus/documents/de-grundgesetz-bundestag-gesetze-77abca2.md");
    let text = std::fs::read_to_string(path).unwrap();
    text.split("\n### ")
        .skip(1)
        .filter(|part| part.starts_with("Art"))
        .map(|part| {
            let mut lines = part.lines();
            let title = lines.next().unwrap_or_default().trim().to_owned();
            let body: Vec<&str> = lines.map(str::trim).filter(|l| !l.is_empty()).collect();
            format!("Grundgesetz, {title}\n{}", body.join("\n"))
        })
        .collect()
}

pub const SYSTEM: &str = "Du bist ein Assistent für eine interne Wissensdatenbank. Beantworte die Frage ausschließlich anhand der unten aufgeführten, nummerierten Quellen. Antworte auf Deutsch, sachlich und vollständig. Belege jede Aussage mit der Nummer der Quelle in eckigen Klammern, zum Beispiel [3]. Wenn die Quellen die Frage nicht beantworten, sage das ausdrücklich und erfinde nichts.";

pub const QUESTION: &str = "Welche Grundrechte schützen die Meinungs- und Pressefreiheit, wo finden sie ihre Schranken, und in welchen Fällen kann man sie verwirken? Antworte ausführlich in mehreren Absätzen.";

/// A user message with as many articles as fit under `target` tokens of the user text
/// (counted with the generator; the chat template adds about 96 tokens).
pub async fn sources_prompt(
    generator: &dyn Generator,
    level: AnswerLevel,
    target: usize,
) -> (GenerationRequest, usize) {
    let articles = articles();
    let build = |n: usize| {
        let sources: Vec<String> = articles[..n]
            .iter()
            .enumerate()
            .map(|(i, a)| format!("[{}] {a}", i + 1))
            .collect();
        format!("Quellen:\n\n{}\n\nFrage: {QUESTION}", sources.join("\n\n"))
    };
    let mut n = 1;
    let mut tokens = generator.count_tokens(level, &build(1)).await.unwrap();
    while n < articles.len() {
        let next = generator.count_tokens(level, &build(n + 1)).await.unwrap();
        if next > target {
            break;
        }
        n += 1;
        tokens = next;
    }
    let request = GenerationRequest {
        level,
        messages: vec![
            Message {
                role: Role::System,
                content: SYSTEM.into(),
            },
            Message {
                role: Role::User,
                content: build(n),
            },
        ],
        max_tokens: Some(256),
        temperature: Some(0.0),
    };
    (request, tokens)
}

/// The command line of a running process.
#[cfg(windows)]
pub fn command_line(pid: u32) -> String {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!("(Get-CimInstance Win32_Process -Filter \"ProcessId={pid}\").CommandLine"),
        ])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).to_string()
}

/// The command line of a running process (the watchdog's holds the server's arguments).
#[cfg(not(windows))]
pub fn command_line(pid: u32) -> String {
    let output = Command::new("ps")
        .args(["-o", "command=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).to_string()
}

/// Port and API key of a running server, from its command line.
pub fn port_and_key(pid: u32) -> (u16, String) {
    let line = command_line(pid);
    let words: Vec<&str> = line.split_whitespace().collect();
    let after = |name: &str| {
        words
            .iter()
            .position(|w| *w == name)
            .and_then(|i| words.get(i + 1))
            .map(|w| w.trim_matches('"').to_owned())
            .unwrap_or_else(|| panic!("{name} not in the command line"))
    };
    (after("--port").parse().unwrap(), after("--api-key"))
}

/// TCP rows of `lsof` for `pid` and its children (the server under the watchdog):
/// (local, remote, state); a listening socket has the remote `0.0.0.0:0`.
#[cfg(not(windows))]
pub fn tcp_of(pid: u32) -> Vec<(String, String, String)> {
    let mut pids = vec![pid];
    if server_process(pid) != pid {
        pids.push(server_process(pid));
    }
    let mut rows = Vec::new();
    for pid in pids {
        let output = Command::new("lsof")
            .args(["-nP", "-a", "-iTCP", "-p", &pid.to_string()])
            .output()
            .unwrap();
        for line in String::from_utf8_lossy(&output.stdout).lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let (Some(name), Some(state)) = (parts.get(8), parts.get(9)) else {
                continue;
            };
            let state = state.trim_matches(|c| c == '(' || c == ')').to_owned();
            let (local, remote) = match name.split_once("->") {
                Some((local, remote)) => (local.to_owned(), remote.to_owned()),
                None => (name.to_string(), "0.0.0.0:0".to_owned()),
            };
            rows.push((local, remote, state));
        }
    }
    rows
}

/// TCP rows of `netstat -ano` for `pid`: (local, remote, state).
#[cfg(windows)]
pub fn tcp_of(pid: u32) -> Vec<(String, String, String)> {
    let output = Command::new("netstat")
        .args(["-ano", "-p", "TCP"])
        .output()
        .unwrap();
    let mut rows = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() == 5 && parts[0] == "TCP" && parts[4] == pid.to_string() {
            rows.push((parts[1].into(), parts[2].into(), parts[3].into()));
        }
    }
    let output = Command::new("netstat")
        .args(["-ano", "-p", "TCPv6"])
        .output()
        .unwrap();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() == 5 && parts[0] == "TCP" && parts[4] == pid.to_string() {
            rows.push((parts[1].into(), parts[2].into(), parts[3].into()));
        }
    }
    rows
}

/// Whether an address of `netstat` is on this machine only (127.0.0.1 or ::1), or the
/// unspecified remote of a listening socket.
pub fn loopback(address: &str) -> bool {
    address.starts_with("127.0.0.1:") || address.starts_with("[::1]:")
}

/// A plain HTTP client without proxy for direct requests of the tests.
pub fn client() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
}
