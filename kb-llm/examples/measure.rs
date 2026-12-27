//! Measurement program for the protocol in the README (F38, F38-mac): load time with and
//! without drafter, `count_tokens` of about 3,500 tokens, time to the first text and
//! tokens per second at about 1,000 and 3,500 prompt tokens, the wait after a cancel
//! while reading and while writing, memory of the server after loading and at its peak,
//! and the time of a switch between two levels; with processor, machine, threads, date
//! and foreign load (CPU load and other model servers on the machine with their memory).
//!
//! On macOS the memory of the server is its `phys_footprint` with peak (`footprint`), its
//! resident size and its Metal share (`IOAccelerator` regions); the whole machine's Metal
//! memory comes from `ioreg` (`AGXAccelerator`). Per level the program then starts the
//! server once more by itself with the same arguments and takes from its log the buffers
//! on Metal and whether all layers are on the GPU. No administrator rights are needed.
//!
//! Needs the folders of F-F12 (`RAGOXIDE_TEST_LLAMA_SERVER_DIR`,
//! `RAGOXIDE_TEST_APP_MODELS_DIR`); the files are checked against `models.toml` first.
//! Outside Windows the server runs under the watchdog `kb-llm-watchdog` as in the app
//! (ADR 0303); build it together with the program. Run it with a warm file cache and
//! nothing else heavy on the machine:
//!
//! ```text
//! cargo build --release -p kb-llm --bin kb-llm-watchdog --example measure-llm
//! target/release/examples/measure-llm [threads] [fast,balanced,thorough]
//! ```

#[path = "../tests/common/real.rs"]
mod real;

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use futures::StreamExt;
use kb_core::{
    AnswerLevel, CancellationToken, GenerationEvent, GenerationRequest, Generator, HardwareTier,
    Message, ModelManifest, Role,
};
use kb_llm::{GeneratorConfig, LlamaGenerator};
use real::*;

const CONTEXT: u32 = 5120;
const GB: f64 = 1e9;

// ------------------------------------------------- the machine and its foreign load
// The same block stands in the measurement programs of kb-llm, kb-models, kb-index and
// kb-hub (and similar in kb-rag); keep them equal until they move to a shared helper.

/// The trimmed standard output of `program`, empty if it cannot run.
fn run(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn powershell(script: &str) -> String {
    run("powershell", &["-NoProfile", "-Command", script])
}

fn processor() -> String {
    if cfg!(windows) {
        powershell("(Get-CimInstance Win32_Processor).Name")
    } else {
        run("sysctl", &["-n", "machdep.cpu.brand_string"])
    }
}

/// Model, cores and memory of the machine and the system version.
fn machine() -> String {
    if cfg!(windows) {
        powershell(
            "$c = Get-CimInstance Win32_ComputerSystem; $o = Get-CimInstance Win32_OperatingSystem; \"$($c.Model), $([math]::Round($c.TotalPhysicalMemory / 1GB, 1)) GB, $($o.Caption) $($o.Version)\"",
        )
    } else {
        let memory = run("sysctl", &["-n", "hw.memsize"])
            .parse::<f64>()
            .map_or(f64::NAN, |b| b / (1u64 << 30) as f64);
        // Core kinds per performance level, e.g. "2 Super, 4 Performance, 6 Efficiency".
        let levels: u32 = run("sysctl", &["-n", "hw.nperflevels"])
            .parse()
            .unwrap_or(0);
        let kinds: Vec<String> = (0..levels)
            .map(|i| {
                format!(
                    "{} {}",
                    run("sysctl", &["-n", &format!("hw.perflevel{i}.physicalcpu")]),
                    run("sysctl", &["-n", &format!("hw.perflevel{i}.name")])
                )
            })
            .collect();
        format!(
            "{}, {} Kerne ({}), {memory:.0} GB, macOS {}",
            run("sysctl", &["-n", "hw.model"]),
            run("sysctl", &["-n", "hw.ncpu"]),
            kinds.join(", "),
            run("sw_vers", &["-productVersion"])
        )
    }
}

fn now() -> String {
    if cfg!(windows) {
        powershell("Get-Date -Format 'yyyy-MM-dd HH:mm'")
    } else {
        run("date", &["+%Y-%m-%d %H:%M"])
    }
}

/// Free memory of the machine.
fn free_memory() -> String {
    if cfg!(windows) {
        format!(
            "{} GB frei",
            powershell(
                "[math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB, 1)"
            )
        )
    } else {
        format!(
            "{} % frei (kern.memorystatus_level)",
            run("sysctl", &["-n", "kern.memorystatus_level"])
        )
    }
}

/// Mean CPU load of the whole machine over `seconds` in percent, with the load average
/// outside Windows (`top`, one sample per second; the first sample of `top` has no span
/// and is left out).
fn system_load(seconds: u32) -> String {
    if cfg!(windows) {
        return format!(
            "{} % CPU über {seconds} s",
            powershell(&format!(
                "$s = 0; 1..{seconds} | % {{ $s += (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average; Start-Sleep 1 }}; [math]::Round($s / {seconds}, 1)"
            ))
        );
    }
    let text = run(
        "top",
        &["-l", &(seconds + 1).to_string(), "-n", "0", "-s", "1"],
    );
    // "CPU usage: 12.53% user, 7.76% sys, 79.70% idle"
    let busy: Vec<f64> = text
        .lines()
        .filter(|l| l.starts_with("CPU usage:"))
        .skip(1)
        .filter_map(|l| {
            let idle = l.split(',').find(|p| p.contains("idle"))?;
            let idle: f64 = idle
                .trim()
                .trim_end_matches("idle")
                .trim()
                .trim_end_matches('%')
                .parse()
                .ok()?;
            Some(100.0 - idle)
        })
        .collect();
    let cpu = if busy.is_empty() {
        "CPU unbekannt".to_owned()
    } else {
        format!(
            "{:.1} % CPU über {} s",
            busy.iter().sum::<f64>() / busy.len() as f64,
            busy.len()
        )
    };
    format!("{cpu}, Load {}", run("sysctl", &["-n", "vm.loadavg"]))
}

/// Other model servers on the machine (`llama-server`, Ollama) with their resident
/// memory; processes started by this program (and their children) do not count.
fn foreign_servers() -> String {
    let mut found: Vec<(u32, String, f64)> = Vec::new();
    if cfg!(windows) {
        let text = run("tasklist", &["/FO", "CSV", "/NH"]);
        for line in text.lines() {
            let fields: Vec<&str> = line.split("\",\"").map(|f| f.trim_matches('"')).collect();
            let (Some(name), Some(pid), Some(memory)) =
                (fields.first(), fields.get(1), fields.get(4))
            else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            if !(lower.starts_with("llama-server") || lower.starts_with("ollama")) {
                continue;
            }
            let kib: String = memory.chars().filter(char::is_ascii_digit).collect();
            found.push((
                pid.parse().unwrap_or(0),
                name.to_string(),
                kib.parse::<f64>().unwrap_or(0.0) * 1024.0 / 1e9,
            ));
        }
    } else {
        let text = run("ps", &["-axo", "pid=,ppid=,rss=,comm="]);
        let rows: Vec<(u32, u32, f64, String)> = text
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let pid = parts.next()?.parse().ok()?;
                let ppid = parts.next()?.parse().ok()?;
                let rss: f64 = parts.next()?.parse().ok()?;
                let command = parts.collect::<Vec<_>>().join(" ");
                Some((pid, ppid, rss * 1024.0 / 1e9, command))
            })
            .collect();
        let mut own = vec![std::process::id()];
        // Children and grandchildren of this program (watchdog and server).
        for _ in 0..2 {
            let children: Vec<u32> = rows
                .iter()
                .filter(|r| own.contains(&r.1) && !own.contains(&r.0))
                .map(|r| r.0)
                .collect();
            own.extend(children);
        }
        for (pid, _, rss, command) in rows {
            let name = command.rsplit('/').next().unwrap_or_default().to_owned();
            let lower = name.to_ascii_lowercase();
            if (lower.starts_with("llama-server") || lower.starts_with("ollama"))
                && !own.contains(&pid)
            {
                found.push((pid, name, rss));
            }
        }
    }
    if found.is_empty() {
        return "keine".into();
    }
    let total: f64 = found.iter().map(|f| f.2).sum();
    let list: Vec<String> = found
        .iter()
        .map(|(pid, name, gb)| format!("{name} (PID {pid}, {gb:.2} GB)"))
        .collect();
    format!(
        "{} Prozess(e), zusammen {total:.2} GB resident: {}",
        found.len(),
        list.join(", ")
    )
}

/// Head of the protocol: date, processor, machine, free memory, CPU load over 5 s and
/// other model servers.
fn print_host() {
    println!("Datum: {}", now());
    println!("Prozessor: {}", processor());
    println!("Maschine: {}", machine());
    println!("Freier Speicher vorher: {}", free_memory());
    println!("Fremdlast vorher: {}", system_load(5));
    println!("Fremde Modellserver vorher: {}", foreign_servers());
}

// ---------------------------------------------------------------- the server process

/// Memory of all Metal allocations of the machine (`ioreg`, `AGXAccelerator`): in use and
/// allocated, in bytes. `None` outside macOS or if it cannot be read.
fn metal_system() -> Option<(f64, f64)> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let text = run("ioreg", &["-r", "-c", "AGXAccelerator", "-d", "1"]);
    let value = |key: &str| -> Option<f64> {
        let at = text.find(key)? + key.len();
        let digits: String = text[at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    };
    Some((
        value("\"In use system memory\"=")?,
        value("\"Alloc system memory\"=")?,
    ))
}

fn metal_system_line() -> String {
    match metal_system() {
        Some((in_use, alloc)) => format!(
            "in Benutzung {:.2} GB, zugeteilt {:.2} GB",
            in_use / GB,
            alloc / GB
        ),
        None => "nicht lesbar".into(),
    }
}

/// Memory of the server process `pid` (the server itself, not the watchdog).
fn memory(pid: u32) -> String {
    if cfg!(windows) {
        let text = powershell(&format!(
            "$p = Get-Process -Id {pid}; \"$($p.WorkingSet64) $($p.PrivateMemorySize64) $($p.PeakWorkingSet64) $($p.PeakPagedMemorySize64)\""
        ));
        let mut values = text
            .split_whitespace()
            .map(|v| v.parse::<f64>().unwrap_or(0.0) / GB);
        let [ws, private, peak_ws, peak_private] = [(); 4].map(|()| values.next().unwrap_or(0.0));
        return format!(
            "Working Set {ws:.2} GB, privat {private:.2} GB (Spitze {peak_ws:.2} / {peak_private:.2} GB)"
        );
    }
    let text = run("footprint", &["-f", "bytes", "-p", &pid.to_string()]);
    let auxiliary = |key: &str| -> f64 {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(key))
            .and_then(|v| v.split_whitespace().next()?.parse().ok())
            .map_or(f64::NAN, |b: f64| b / GB)
    };
    // Category rows: "<dirty> B <clean> B <reclaimable> B <regions> <category>".
    let metal: f64 = text
        .lines()
        .filter(|l| l.contains("IOAccelerator"))
        .filter_map(|l| l.split_whitespace().next()?.parse::<f64>().ok())
        .sum::<f64>()
        / GB;
    let rss = run("ps", &["-o", "rss=", "-p", &pid.to_string()])
        .parse::<f64>()
        .map_or(f64::NAN, |k| k * 1024.0 / GB);
    format!(
        "phys_footprint {:.2} GB (Spitze {:.2} GB), resident {rss:.2} GB, davon Metal (IOAccelerator, schmutzig) {metal:.2} GB",
        auxiliary("phys_footprint:"),
        auxiliary("phys_footprint_peak:")
    )
}

/// Whether the process `pid` still runs (a zombie counts as ended).
fn alive(pid: u32) -> bool {
    if cfg!(windows) {
        run(
            "tasklist",
            &["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"],
        )
        .contains(&format!("\"{pid}\""))
    } else {
        let stat = run("ps", &["-o", "stat=", "-p", &pid.to_string()]);
        !stat.is_empty() && !stat.starts_with('Z')
    }
}

/// The processes of the running server of `generator`: the id it reports (the watchdog
/// outside Windows) and the server itself.
fn own_processes(generator: &LlamaGenerator) -> Vec<u32> {
    let Some(pid) = generator.server_pid() else {
        return Vec::new();
    };
    let server = server_process(pid);
    if server == pid {
        vec![pid]
    } else {
        vec![pid, server]
    }
}

/// Waits until the processes `pids` of this program have ended (at most 60 s, then a
/// note: the next values would be disturbed).
async fn wait_gone(pids: &[u32]) {
    let begin = Instant::now();
    while pids.iter().any(|&p| alive(p)) {
        if begin.elapsed() > Duration::from_secs(60) {
            println!("WARNUNG: eigener Server {pids:?} nach 60 s nicht beendet");
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The watchdog `kb-llm-watchdog` next to this program (cargo puts examples in
/// `examples/` below the folder of the programs).
fn watchdog() -> Result<PathBuf, String> {
    let name = kb_llm::watchdog_file_name();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.ancestors()
        .skip(1)
        .take(2)
        .map(|dir| dir.join(&name))
        .find(|path| path.is_file())
        .ok_or_else(|| {
            format!(
                "{name} fehlt neben {}; zuerst bauen: cargo build --release -p kb-llm --bin kb-llm-watchdog --example measure-llm",
                exe.display()
            )
        })
}

/// A server started by this program itself, killed when dropped.
struct OwnServer(std::process::Child);

impl Drop for OwnServer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the server once more with the arguments from `command`, the command line of
/// the watchdog (on a free port), and returns the lines of its log about the GPU: layers
/// on the GPU and buffers, and whether the server became ready. The start adds `-lv 4`
/// (without it `b12359` does not log the lines "offloaded" and "buffer size") and counts
/// both ready lines, "server is listening" (older builds) and "listening on" (the own
/// build `b12359`, ADR 0315). Call it while no other server of this program holds a model.
/// `Err` with the reason if the arguments cannot be taken over: the command line is
/// split at spaces, so none of `paths` may contain one.
fn gpu_log(command: &str, paths: &[PathBuf]) -> Result<(Vec<String>, bool), String> {
    if paths
        .iter()
        .any(|p| p.to_string_lossy().chars().any(char::is_whitespace))
    {
        return Err("Pfad mit Leerzeichen, Befehlszeile nicht eindeutig teilbar".into());
    }
    let mut words: Vec<String> = command.split_whitespace().map(str::to_owned).collect();
    if words.len() < 3 {
        return Err("Befehlszeile des Wächters nicht lesbar".into());
    }
    // "<watchdog> <server> arguments..."
    let mut args = words.split_off(1);
    let server = args.remove(0);
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map_err(|e| e.to_string())?
        .port();
    let at = args
        .iter()
        .position(|a| a == "--port")
        .ok_or("kein --port in der Befehlszeile")?;
    args[at + 1] = port.to_string();
    if !args.iter().any(|a| a == "-lv" || a == "--verbosity") {
        args.extend(["-lv".to_owned(), "4".to_owned()]);
    }
    let mut child = Command::new(&server)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{server}: {e}"))?;
    let stderr = child.stderr.take().ok_or("keine Fehlerausgabe")?;
    let _server = OwnServer(child);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                return;
            }
        }
    });
    let wanted = [
        "offloaded",
        "buffer size",
        "recommendedMaxWorkingSetSize",
        "using device",
        "GPU name",
    ];
    let end = Instant::now() + Duration::from_secs(300);
    let mut lines = Vec::new();
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(left) {
            Ok(line) => {
                if wanted.iter().any(|w| line.contains(w)) {
                    lines.push(line.trim().to_owned());
                }
                if line.contains("server is listening") || line.contains("listening on") {
                    return Ok((lines, true));
                }
            }
            Err(_) => {
                lines.push("(Server nach 300 s nicht bereit oder beendet)".into());
                return Ok((lines, false));
            }
        }
    }
}

/// "ja" if every `offloaded N/M layers` line of the log has N = M.
fn all_layers_on_gpu(lines: &[String]) -> &'static str {
    let counts: Vec<(u32, u32)> = lines
        .iter()
        .filter_map(|l| {
            let rest = &l[l.find("offloaded ")? + "offloaded ".len()..];
            let (done, rest) = rest.split_once('/')?;
            let total: String = rest.chars().take_while(char::is_ascii_digit).collect();
            Some((done.trim().parse().ok()?, total.parse().ok()?))
        })
        .collect();
    match counts.as_slice() {
        [] => "unbekannt (keine Zeile „offloaded“ im Log)",
        c if c.iter().all(|(n, m)| n == m) => "ja",
        _ => "NEIN",
    }
}

// ---------------------------------------------------------------- measurements

struct Measure {
    env: RealEnv,
    manifest: ModelManifest,
    threads: u32,
    watchdog: Option<PathBuf>,
}

impl Measure {
    fn generator(&self, manifest: &ModelManifest) -> LlamaGenerator {
        let config = GeneratorConfig {
            watchdog: self.watchdog.clone(),
            ..GeneratorConfig::new(
                manifest.clone(),
                &self.env.models,
                HardwareTier::Supported,
                CONTEXT,
                self.env.server(),
                self.threads,
            )
        };
        LlamaGenerator::new(config).unwrap()
    }

    /// Time from a fresh generator to a loaded model (`count_tokens` of the empty text).
    async fn load_time(&self, manifest: &ModelManifest, level: AnswerLevel) -> Duration {
        let generator = self.generator(manifest);
        let begin = Instant::now();
        generator.count_tokens(level, "").await.unwrap();
        let took = begin.elapsed();
        let own = own_processes(&generator);
        drop(generator);
        wait_gone(&own).await;
        took
    }
}

/// Time to the first text and tokens per second of the generation.
async fn answer_speed(
    generator: &LlamaGenerator,
    request: GenerationRequest,
) -> (Duration, f64, usize) {
    let level = request.level;
    let begin = Instant::now();
    let mut stream = generator
        .generate(request, CancellationToken::new())
        .await
        .unwrap();
    let mut first = None;
    let mut last = begin;
    let mut text = String::new();
    while let Some(item) = stream.next().await {
        if let GenerationEvent::Text(piece) = item.unwrap() {
            first.get_or_insert_with(|| begin.elapsed());
            last = Instant::now();
            text.push_str(&piece);
        }
    }
    let first = first.unwrap_or_default();
    let tokens = generator.count_tokens(level, &text).await.unwrap();
    let writing = (last - begin).saturating_sub(first).as_secs_f64();
    let speed = if writing > 0.0 {
        (tokens.saturating_sub(1)) as f64 / writing
    } else {
        0.0
    };
    (first, speed, tokens)
}

fn tiny(level: AnswerLevel) -> GenerationRequest {
    GenerationRequest {
        level,
        messages: vec![Message {
            role: Role::User,
            content: "Sag Hallo.".into(),
        }],
        max_tokens: Some(4),
        temperature: Some(0.0),
    }
}

/// Time from sending a tiny request to its first progress report.
async fn first_progress(generator: &LlamaGenerator, level: AnswerLevel) -> Duration {
    let begin = Instant::now();
    let mut stream = generator
        .generate(tiny(level), CancellationToken::new())
        .await
        .unwrap();
    let mut at = None;
    while let Some(item) = stream.next().await {
        if let GenerationEvent::Phase {
            progress: Some(_), ..
        } = item.unwrap()
        {
            at.get_or_insert_with(|| begin.elapsed());
        }
    }
    at.unwrap_or_default()
}

/// Cancels `request` while reading (1.5 s after its second progress report, inside
/// the first full batch of 2,048 tokens) or while writing (after 5 text pieces); returns
/// the wait of the next tiny request for its first progress report.
async fn wait_after_cancel(
    generator: &LlamaGenerator,
    request: GenerationRequest,
    reading: bool,
) -> Duration {
    let level = request.level;
    let cancel = CancellationToken::new();
    let mut stream = generator.generate(request, cancel.clone()).await.unwrap();
    let mut texts = 0;
    let mut reports = 0;
    while let Some(item) = stream.next().await {
        match item.unwrap() {
            GenerationEvent::Phase {
                progress: Some(_), ..
            } if reading => {
                reports += 1;
                if reports == 2 {
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                    break;
                }
            }
            GenerationEvent::Text(_) if !reading => {
                texts += 1;
                if texts == 5 {
                    break;
                }
            }
            _ => {}
        }
    }
    cancel.cancel();
    drop(stream);
    first_progress(generator, level).await
}

fn secs(d: Duration) -> String {
    format!("{:.2} s", d.as_secs_f64())
}

#[tokio::main]
async fn main() {
    let Some(env) = RealEnv::get("measure-llm") else {
        eprintln!(
            "measure-llm braucht {SERVER_VAR} (Ordner mit llama-server der Plattform: unter macOS der Ausgabeordner von app/bundle/build-llama-server.sh, unter Windows der Ordner mit dem entpackten Archiv) und {MODELS_VAR} (Modellordner <id>/<path>)"
        );
        std::process::exit(2);
    };
    let watchdog = if cfg!(windows) {
        None
    } else {
        match watchdog() {
            Ok(path) => Some(path),
            Err(message) => {
                eprintln!("measure-llm: {message}");
                std::process::exit(2);
            }
        }
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let threads: u32 = args.first().and_then(|t| t.parse().ok()).unwrap_or(8);
    let wanted: Vec<AnswerLevel> = match args.get(1) {
        Some(list) => list
            .split(',')
            .filter_map(|l| match l {
                "fast" => Some(AnswerLevel::Fast),
                "balanced" => Some(AnswerLevel::Balanced),
                "thorough" => Some(AnswerLevel::Thorough),
                _ => None,
            })
            .collect(),
        None => AnswerLevel::ALL.to_vec(),
    };
    let manifest = repo_manifest();
    if let Err(message) = verify_server(&manifest, &env) {
        eprintln!("measure-llm: Dateien des Servers: {message}");
        std::process::exit(2);
    }
    let mut levels = Vec::new();
    for level in wanted {
        match verify_level(&manifest, &env, HardwareTier::Supported, level) {
            Ok(true) => levels.push(level),
            Ok(false) => println!("{level:?}: Modell nicht vorhanden, übersprungen"),
            Err(message) => {
                eprintln!("measure-llm: {level:?}: {message}");
                std::process::exit(2);
            }
        }
    }
    let server = env.server();
    let models = env.models.clone();
    let measure = Measure {
        env,
        manifest: manifest.clone(),
        threads,
        watchdog,
    };
    let plain = without_drafters(&manifest);

    print_host();
    println!(
        "Server: {}, unter Wächter: {}",
        server.display(),
        if measure.watchdog.is_some() {
            "ja"
        } else {
            "nein"
        }
    );
    println!("Threads: {threads}, Kontext {CONTEXT}");
    if cfg!(target_os = "macos") {
        let limit = run("sysctl", &["-n", "iogpu.wired_limit_mb"]);
        println!(
            "Grenze des GPU-Speichers (iogpu.wired_limit_mb): {}",
            if limit == "0" {
                "0 = Standard des Systems".to_owned()
            } else {
                format!("{limit} MB")
            }
        );
        println!("Metal gesamt vorher (ioreg): {}", metal_system_line());
    }

    for &level in &levels {
        println!("\n## {level:?}");
        println!(
            "Systemlast vorher (10 s, ohne eigenen Server): {}",
            system_load(10)
        );
        println!("Fremde Modellserver: {}", foreign_servers());
        // Warm the file cache, then alternate without and with drafter.
        measure.load_time(&measure.manifest, level).await;
        let mut plain_times = Vec::new();
        let mut draft_times = Vec::new();
        for _ in 0..2 {
            plain_times.push(secs(measure.load_time(&plain, level).await));
            draft_times.push(secs(measure.load_time(&measure.manifest, level).await));
        }
        println!(
            "Ladezeit bis /health 200 ohne Drafter: {}",
            plain_times.join(" / ")
        );
        println!(
            "Ladezeit bis /health 200 mit Drafter: {}",
            draft_times.join(" / ")
        );

        let metal_before = metal_system();
        let generator = measure.generator(&measure.manifest);
        generator.count_tokens(level, "").await.unwrap();
        let own = own_processes(&generator);
        let pid = *own.last().unwrap();
        println!("Speicher nach dem Laden: {}", memory(pid));
        if let (Some((before, _)), Some((after, alloc))) = (metal_before, metal_system()) {
            println!(
                "Metal gesamt nach dem Laden (ioreg): in Benutzung {:.2} GB ({:+.2} GB), zugeteilt {:.2} GB",
                after / GB,
                (after - before) / GB,
                alloc / GB
            );
        }
        let command = command_line(own[0]);
        let switch = |name: &str| {
            let words: Vec<&str> = command.split_whitespace().collect();
            words
                .iter()
                .position(|w| *w == name)
                .and_then(|i| words.get(i + 1))
                .map_or("fehlt".to_owned(), |v| (*v).to_owned())
        };
        println!(
            "Schichten auf der GPU laut Befehlszeile: -ngl {}, -ngld {}",
            switch("-ngl"),
            switch("-ngld")
        );

        let (long, long_tokens) = sources_prompt(&generator, level, 3400).await;
        let (short, short_tokens) = sources_prompt(&generator, level, 900).await;
        let user_text = long.messages[1].content.clone();
        let begin = Instant::now();
        let counted = generator.count_tokens(level, &user_text).await.unwrap();
        println!(
            "count_tokens für {counted} Token: {}",
            secs(begin.elapsed())
        );

        let load_before = system_load(3);
        for (name, request, tokens) in [
            ("~1.000", short.clone(), short_tokens),
            ("~3.500", long.clone(), long_tokens),
        ] {
            let (first, speed, generated) = answer_speed(&generator, request).await;
            println!(
                "Prompt {name} ({tokens} Token Nutzertext): erster Text nach {}, {speed:.1} Token/s ({generated} Token)",
                secs(first)
            );
        }
        let idle_wait = first_progress(&generator, level).await;
        let after_reading = wait_after_cancel(&generator, long.clone(), true).await;
        let after_writing = wait_after_cancel(&generator, short.clone(), false).await;
        println!(
            "Erster Fortschritt einer kleinen Anfrage: frei {}, nach Abbruch beim Lesen {}, nach Abbruch beim Schreiben {}",
            secs(idle_wait),
            secs(after_reading),
            secs(after_writing)
        );
        println!("Speicher am Ende (mit Spitze): {}", memory(pid));
        println!("Systemlast während der Läufe (Stichprobe 3 s vor den Anfragen): {load_before}");
        println!("Fremde Modellserver am Ende: {}", foreign_servers());
        drop(generator);
        wait_gone(&own).await;

        if !cfg!(windows) {
            let mut paths = vec![server.clone(), models.clone()];
            paths.extend(measure.watchdog.clone());
            match gpu_log(&command, &paths) {
                Ok((lines, ready)) => {
                    let verdict = if ready {
                        all_layers_on_gpu(&lines)
                    } else {
                        "unbekannt (Server nicht bereit)"
                    };
                    println!("Alle Schichten auf der GPU (Log): {verdict}");
                    println!(
                        "Log des Servers zu GPU und Puffern (eigener Start mit denselben Argumenten):"
                    );
                    for line in lines {
                        println!("    {line}");
                    }
                }
                Err(reason) => println!("Log des Servers: nicht gelesen ({reason})"),
            }
        }
    }

    if levels.len() > 1 {
        println!("\n## Wechsel");
        let generator = measure.generator(&measure.manifest);
        let mut order = levels.clone();
        order.push(levels[0]);
        generator.count_tokens(order[0], "").await.unwrap();
        let mut own = own_processes(&generator);
        for pair in order.windows(2) {
            let begin = Instant::now();
            generator.count_tokens(pair[1], "").await.unwrap();
            println!(
                "Wechsel {:?} -> {:?}: {}",
                pair[0],
                pair[1],
                secs(begin.elapsed())
            );
            own.extend(own_processes(&generator));
        }
        drop(generator);
        wait_gone(&own).await;
    }
}
