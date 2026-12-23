//! Measurement program for the protocol in the README (C30), with the real models.
//!
//! ```text
//! RAGOXIDE_TEST_APP_MODELS_DIR=<folder> cargo run --release -p kb-models --example measure-models -- <which> <threads>
//! ```
//!
//! `<which>` is `embedder`, `reranker`, `fallback` or `both` (embedder and main reranker in
//! one process); `<threads>` the intra-op threads per session (4 or 8 in the protocol).
//! Memory is per process, so each variant runs in a process of its own. The program
//! names processor, machine, date and the foreign load before the measurement (CPU load
//! and other model servers such as `llama-server` or Ollama with their memory), and the
//! memory of its own process: private bytes on Windows (PowerShell), `phys_footprint`
//! with its peak on macOS (`footprint`).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use kb_core::mock::fixtures;
use kb_core::{CancellationToken, Chunk, Embedder, ModelManifest, Reranker, ResolvedModel};
use kb_models::{OnnxEmbedder, OnnxReranker};
use tokenizers::Tokenizer;

const EMBEDDING_ID: &str = "embeddinggemma-2";
const RERANKER_ID: &str = "bge-reranker-v2-m3";
const FALLBACK_ID: &str = "gte-multilingual-reranker-base";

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

/// Memory of this process: private bytes on Windows, `phys_footprint` with its peak on
/// macOS.
fn memory() -> String {
    let pid = std::process::id().to_string();
    if cfg!(windows) {
        let bytes = powershell(&format!("(Get-Process -Id {pid}).PrivateMemorySize64"));
        return format!(
            "privat {:.2} GB",
            bytes.parse::<f64>().map_or(f64::NAN, |b| b / 1e9)
        );
    }
    let text = run("footprint", &["-f", "bytes", "--noCategories", "-p", &pid]);
    let value = |key: &str| -> f64 {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(key))
            .and_then(|v| v.split_whitespace().next()?.parse().ok())
            .map_or(f64::NAN, |b: f64| b / 1e9)
    };
    format!(
        "phys_footprint {:.2} GB (Spitze {:.2} GB)",
        value("phys_footprint:"),
        value("phys_footprint_peak:")
    )
}

fn model(dir: &Path, id: &str) -> ResolvedModel {
    let manifest =
        ModelManifest::from_toml_str(include_str!("../../models.toml")).expect("models.toml");
    let entry = manifest
        .models
        .into_iter()
        .find(|m| m.id == id)
        .expect("entry");
    ResolvedModel {
        entry,
        dir: dir.join(id),
    }
}

fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kb-index/testdata/embedding-test")
}

fn jsonl(name: &str, field: &str) -> Vec<(String, String)> {
    std::fs::read_to_string(testdata().join(name))
        .expect("test data")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let v: serde_json::Value = serde_json::from_str(l).expect("JSON line");
            let heading = v
                .get("heading")
                .and_then(|h| h.as_str())
                .unwrap_or_default()
                .to_string();
            (v[field].as_str().unwrap().to_string(), heading)
        })
        .collect()
}

fn chunk(text: &str, heading: &str) -> Chunk {
    let mut chunk = fixtures::chunks().remove(0);
    chunk.text = text.into();
    chunk.provenance.heading_path = heading.split(" / ").map(str::to_string).collect();
    chunk
}

/// Chunks of exactly 400 tokens of the embedding model from the passages.
fn chunks_400(tokenizer: &Tokenizer, n: usize) -> Vec<Chunk> {
    let passages = jsonl("passages.jsonl", "text");
    let mut text = String::new();
    let mut out = Vec::new();
    for (passage, heading) in passages.iter().cycle() {
        text.push_str(passage);
        text.push(' ');
        let encoding = tokenizer.encode(text.as_str(), false).unwrap();
        if encoding.len() >= 400 {
            out.push(chunk(&text[..encoding.get_offsets()[399].1], heading));
            text.clear();
            if out.len() == n {
                return out;
            }
        }
    }
    out
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

async fn measure_embedder(embedder: &OnnxEmbedder, tokenizer: &Tokenizer) {
    let questions = jsonl("questions.jsonl", "q");
    for (q, _) in questions.iter().take(3) {
        embedder.embed_query(q).await.unwrap();
    }
    let mut times = Vec::new();
    for (q, _) in &questions {
        let time = Instant::now();
        embedder.embed_query(q).await.unwrap();
        times.push(ms(time.elapsed()));
    }
    println!(
        "embed_query: Median {:.1} ms über {} Fragen",
        median(times),
        questions.len()
    );
    let chunks = chunks_400(tokenizer, 32);
    let time = Instant::now();
    embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    let seconds = time.elapsed().as_secs_f64();
    println!(
        "embed_documents: {} Chunks zu 400 Token in {:.2} s = {:.2} Chunks/s",
        chunks.len(),
        seconds,
        chunks.len() as f64 / seconds
    );
    println!("Speicher nach Chunks zu 400 Token: {}", memory());
    let long = chunk(
        &chunks
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        "Lang",
    );
    let input = embedder.document_input(&long).unwrap();
    let time = Instant::now();
    embedder
        .embed_documents(&[long], CancellationToken::new())
        .await
        .unwrap();
    println!(
        "Eingabe mit {} Token: {:.0} ms, Speicher danach: {}",
        input.input_ids.len(),
        ms(time.elapsed()),
        memory()
    );
}

async fn measure_reranker(name: &str, reranker: &OnnxReranker, tokenizer: &Tokenizer) {
    let chunks = chunks_400(tokenizer, 20);
    reranker
        .rerank("Aufwärmen", &chunks[..2], CancellationToken::new())
        .await
        .unwrap();
    for k in [5, 10, 20] {
        let mut times = Vec::new();
        for _ in 0..2 {
            let time = Instant::now();
            reranker
                .rerank(
                    "Wer wählt den Bundespräsidenten?",
                    &chunks[..k],
                    CancellationToken::new(),
                )
                .await
                .unwrap();
            times.push(time.elapsed().as_secs_f64());
        }
        println!(
            "rerank {name}: {k} Chunks zu rund 400 Token: {:.2} s (Mittel aus 2)",
            times.iter().sum::<f64>() / times.len() as f64
        );
    }
}

fn load_embedder(dir: &Path, threads: usize) -> (OnnxEmbedder, Tokenizer) {
    let model = model(dir, EMBEDDING_ID);
    let time = Instant::now();
    let tokenizer = Tokenizer::from_file(model.dir.join("tokenizer.json")).unwrap();
    let tokenizer_time = time.elapsed();
    let time = Instant::now();
    let embedder = OnnxEmbedder::new(&model, threads).unwrap();
    let total = time.elapsed();
    println!(
        "Laden {EMBEDDING_ID}: Tokenizer {:.2} s, Sitzung {:.2} s (Embedder gesamt {:.2} s)",
        tokenizer_time.as_secs_f64(),
        (total.saturating_sub(tokenizer_time)).as_secs_f64(),
        total.as_secs_f64()
    );
    (embedder, tokenizer)
}

fn load_reranker(dir: &Path, id: &str, threads: usize) -> OnnxReranker {
    let model = model(dir, id);
    let time = Instant::now();
    let _ = Tokenizer::from_file(model.dir.join("tokenizer.json")).unwrap();
    let tokenizer_time = time.elapsed();
    let time = Instant::now();
    let reranker = OnnxReranker::new(&model, threads).unwrap();
    let total = time.elapsed();
    println!(
        "Laden {id}: Tokenizer {:.2} s, Sitzung {:.2} s (Reranker gesamt {:.2} s)",
        tokenizer_time.as_secs_f64(),
        (total.saturating_sub(tokenizer_time)).as_secs_f64(),
        total.as_secs_f64()
    );
    reranker
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let which = args.next().unwrap_or_else(|| "both".into());
    let threads: usize = args.next().and_then(|t| t.parse().ok()).unwrap_or(8);
    let Some(dir) = std::env::var_os("RAGOXIDE_TEST_APP_MODELS_DIR").map(PathBuf::from) else {
        eprintln!(
            "measure-models: übersprungen, RAGOXIDE_TEST_APP_MODELS_DIR ist nicht gesetzt (Modellordner <id>/<path> mit {EMBEDDING_ID}, {RERANKER_ID} und für fallback {FALLBACK_ID})"
        );
        std::process::exit(2);
    };
    let needed: &[&str] = match which.as_str() {
        "embedder" => &[EMBEDDING_ID],
        "reranker" => &[EMBEDDING_ID, RERANKER_ID],
        "fallback" => &[EMBEDDING_ID, FALLBACK_ID],
        "both" => &[EMBEDDING_ID, RERANKER_ID],
        _ => {
            eprintln!(
                "measure-models: unbekannte Variante {which}, erwartet embedder, reranker, fallback oder both"
            );
            std::process::exit(2);
        }
    };
    for id in needed {
        if !dir.join(id).is_dir() {
            eprintln!(
                "measure-models: übersprungen, {id} fehlt in {} (Modellordner <id>/<path>)",
                dir.display()
            );
            std::process::exit(2);
        }
    }

    print_host();
    println!(
        "Variante {which}, {threads} Threads; Speicher vor dem Laden: {}",
        memory()
    );

    let gemma_tokenizer =
        || Tokenizer::from_file(dir.join(EMBEDDING_ID).join("tokenizer.json")).unwrap();
    match which.as_str() {
        "embedder" => {
            let (embedder, tokenizer) = load_embedder(&dir, threads);
            println!("Speicher nach dem Laden: {}", memory());
            measure_embedder(&embedder, &tokenizer).await;
            println!("Speicher nach Last: {}", memory());
        }
        "reranker" | "fallback" => {
            let id = if which == "reranker" {
                RERANKER_ID
            } else {
                FALLBACK_ID
            };
            let tokenizer = gemma_tokenizer();
            let reranker = load_reranker(&dir, id, threads);
            println!("Speicher nach dem Laden (mit Zähl-Tokenizer): {}", memory());
            measure_reranker(id, &reranker, &tokenizer).await;
            println!("Speicher nach Last: {}", memory());
        }
        _ => {
            let (embedder, tokenizer) = load_embedder(&dir, threads);
            let reranker = load_reranker(&dir, RERANKER_ID, threads);
            println!("Speicher nach dem Laden: {}", memory());
            measure_embedder(&embedder, &tokenizer).await;
            measure_reranker(RERANKER_ID, &reranker, &tokenizer).await;
            println!("Speicher nach Last: {}", memory());
        }
    }
}
