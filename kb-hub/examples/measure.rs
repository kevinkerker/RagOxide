//! Measurements for the report (D45), without target values.
//!
//! `cargo run --release -p kb-hub --example measure-hub -- <work folder> [<model folder>]`
//!
//! In `<work folder>` (it should be empty; about 4 GB are written and removed again) it
//! measures hashing, copying and downloading of a 1 GB file through the local test
//! server, and the growth of the memory of the process meanwhile (private bytes on
//! Windows, resident memory elsewhere: the virtual size of macOS says nothing). With
//! `<model folder>` (layout
//! `<id>/<path>`, never written) it also measures `missing(Supported, Fast)` over hard
//! links of its files, at the first start without and at the second with the cache. The
//! head of the output names processor, machine, date and the foreign load.

#[path = "../tests/support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use kb_core::{AnswerLevel, CancellationToken, HardwareTier, ModelHub};
use kb_hub::{LocalModelHub, TestOptions};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;
const GB: u64 = 1 << 30;

/// Private bytes on Windows (`virtual_mem` there is the pagefile usage), the resident
/// memory elsewhere.
fn private_bytes() -> u64 {
    memory_stats::memory_stats().map_or(0, |m| {
        if cfg!(windows) {
            m.virtual_mem as u64
        } else {
            m.physical_mem as u64
        }
    })
}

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

fn rate(bytes: u64, took: Duration) -> String {
    format!(
        "{:.0} MB/s ({took:.2?})",
        bytes as f64 / 1e6 / took.as_secs_f64()
    )
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    let mut args = std::env::args().skip(1);
    let Some(work) = args.next().map(PathBuf::from) else {
        eprintln!(
            "measure-hub: Arbeitsordner fehlt; Aufruf: measure-hub <Arbeitsordner> [<Modellordner>] (schreibt rund 4 GB in den Arbeitsordner und entfernt sie wieder)"
        );
        std::process::exit(2);
    };
    let shared = args.next().map(PathBuf::from);
    print_host();
    std::fs::create_dir_all(&work).unwrap();

    let server = Server::start();
    let mut models = standard_models();
    let big = Content::generated(GB, 1);
    find(&mut models, "fast-test").file_mut("fast.gguf").content = big;
    serve_models(&server, &models);
    let manifest = manifest(&models);
    let package = work.join("package");
    write_models(&package, &models);

    let baseline = private_bytes();
    let peak = Arc::new(AtomicU64::new(baseline));
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let (peak, stop) = (Arc::clone(&peak), Arc::clone(&stop));
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                peak.fetch_max(private_bytes(), Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };

    let copied = work.join("copied");
    let hub = hub_with(manifest.clone(), &copied, server.network(), patient(), None);
    let started = Instant::now();
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        Some(package.clone()),
        Arc::new(|_| {}),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    println!(
        "copy 1 GB (with hashing while writing): {}",
        rate(GB, started.elapsed())
    );

    std::fs::remove_file(copied.join("partial files").join("checksums.json")).unwrap();
    let hub = hub_with(manifest.clone(), &copied, server.network(), patient(), None);
    let started = Instant::now();
    hub.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
    println!(
        "hash (missing without cache, {} bytes): {}",
        hub.checksum_bytes_read(),
        rate(hub.checksum_bytes_read(), started.elapsed())
    );

    let downloaded = work.join("downloaded");
    let hub = hub_with(manifest, &downloaded, server.network(), patient(), None);
    let started = Instant::now();
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        None,
        Arc::new(|_| {}),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    println!(
        "download 1 GB from the local server: {}",
        rate(GB, started.elapsed())
    );
    stop.store(true, Ordering::SeqCst);
    sampler.join().unwrap();
    println!(
        "growth of the {} memory: {:.1} MB",
        if cfg!(windows) { "private" } else { "resident" },
        peak.load(Ordering::SeqCst).saturating_sub(baseline) as f64 / 1e6
    );
    for dir in [&package, &copied, &downloaded] {
        std::fs::remove_dir_all(dir).unwrap();
    }

    if let Some(shared) = shared {
        measure_shared(&shared, &work.join("linked")).await;
    }
}

async fn measure_shared(shared: &Path, own: &Path) {
    let manifest = real_manifest();
    for model in &manifest.models {
        for file in &model.files {
            let from = target(shared, &model.id, &file.path);
            if from.is_file() {
                let to = target(own, &model.id, &file.path);
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                if std::fs::hard_link(&from, &to).is_err() {
                    std::fs::copy(&from, &to).unwrap();
                }
            }
        }
    }
    let options = || TestOptions {
        network: Some(resolving_to(closed_port())),
        ..TestOptions::default()
    };
    for start in ["first start (no cache)", "second start (cache)"] {
        let hub =
            LocalModelHub::with_test_options(manifest.clone(), own.to_owned(), options()).unwrap();
        let started = Instant::now();
        let missing = hub.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
        let took = started.elapsed();
        println!(
            "missing(Supported, Fast), {start}: {took:.2?}, {} bytes hashed, {} files missing",
            hub.checksum_bytes_read(),
            missing.len()
        );
    }
    // The answer model of the fast level alone (Gemma 4 E2B in models.toml).
    let fast = manifest.answer_model(SUPPORTED, AnswerLevel::Fast).unwrap();
    let file = fast.files.iter().max_by_key(|f| f.size_bytes).unwrap();
    std::fs::remove_file(own.join("partial files").join("checksums.json")).unwrap();
    let path = target(own, &fast.id, &file.path);
    if path.is_file() {
        let size = std::fs::metadata(&path).unwrap().len();
        let started = Instant::now();
        assert_eq!(sha256_of_file(&path), file.sha256.clone().unwrap());
        println!(
            "hash {} ({size} bytes): {}",
            file.path,
            rate(size, started.elapsed())
        );
    }
    std::fs::remove_dir_all(own).unwrap();
}
