//! Measurement protocol of `kb-index` (criterion E50): adds 5,000 and 100,000
//! entries with dimension 768 (texts derived from the passages of the embedding test,
//! random L2-normalised vectors), times `add` per 1,000 entries, `search` per mode
//! and the maintenance, measures the folder before and after maintenance and checks
//! that the vector search equals the exact cosine over all entries (E34).
//!
//! ```text
//! cargo run --release -p kb-index --example measure [-- 5000,100000]
//! ```
//!
//! The indexes are written below `target/kb-index-measure/` of the workspace.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use kb_core::{
    Anchor, Chunk, ChunkId, DocumentId, EmbeddingSpace, Index, IndexEntry, Provenance, SearchMode,
    SearchRequest, SourceFile,
};
use kb_index::LanceIndex;

const DIMENSION: u32 = 768;
const BATCH: usize = 1000;
const QUERIES: usize = 20;
const EXACT_CHECKS: u64 = 3;

fn random_unit(seed: u64) -> Vec<f32> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut v: Vec<f32> = (0..DIMENSION)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f32 / (1u64 << 53) as f32 - 0.5
        })
        .collect();
    let n = v.iter().map(|a| a * a).sum::<f32>().sqrt();
    v.iter_mut().for_each(|a| *a /= n);
    v
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let (mut d, mut na, mut nb) = (0.0f64, 0.0f64, 0.0f64);
    for (x, y) in a.iter().zip(b) {
        d += f64::from(*x) * f64::from(*y);
        na += f64::from(*x).powi(2);
        nb += f64::from(*y).powi(2);
    }
    (d / (na.sqrt() * nb.sqrt())) as f32
}

fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|it| {
            it.flatten()
                .map(|e| {
                    let p = e.path();
                    if p.is_dir() {
                        dir_size(&p)
                    } else {
                        e.metadata().map(|m| m.len()).unwrap_or(0)
                    }
                })
                .sum()
        })
        .unwrap_or(0)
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

fn jsonl_texts(path: &Path, field: &str) -> Vec<String> {
    std::fs::read_to_string(path)
        .expect("test data")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let v: serde_json::Value = serde_json::from_str(l).expect("json line");
            v[field].as_str().unwrap_or_default().to_string()
        })
        .collect()
}

fn entry(i: usize, texts: &[String]) -> IndexEntry {
    let doc = DocumentId(format!("doc-{:06}", i / 10));
    let n = (i % 10) as u32;
    IndexEntry {
        chunk: Chunk {
            id: ChunkId::new(&doc, n),
            text: format!("{} (Fassung {i})", texts[i % texts.len()]),
            language: Some("de".into()),
            provenance: Provenance {
                source: SourceFile {
                    document_id: doc.clone(),
                    // An absolute path of the platform (SourceFile holds absolute paths).
                    path: Path::new(if cfg!(windows) {
                        "C:\\Messung"
                    } else {
                        "/Messung"
                    })
                    .join(format!("{}.md", doc.0)),
                    name: format!("{}.md", doc.0),
                    content_hash: "0".repeat(64),
                },
                heading_path: vec!["Messung".into()],
                anchors: vec![Anchor::Paragraph { element: n }],
            },
        },
        embedding: random_unit(i as u64 + 1),
    }
}

async fn measure(n: usize, root: &Path, texts: &[String], questions: &[String]) {
    let dir = root.join(format!("{n}"));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clear measurement folder");
    }
    let space = EmbeddingSpace {
        model_id: "measure".into(),
        dimension: DIMENSION,
    };
    let index = LanceIndex::open(&dir, space, 0.5).await.expect("open");
    let mut batch_ms = Vec::new();
    let mut vectors = Vec::with_capacity(n);
    for start in (0..n).step_by(BATCH) {
        let entries: Vec<IndexEntry> = (start..(start + BATCH).min(n))
            .map(|i| entry(i, texts))
            .collect();
        vectors.extend(
            entries
                .iter()
                .map(|e| (e.chunk.id.0.clone(), e.embedding.clone())),
        );
        let t = Instant::now();
        index.add(&entries).await.expect("add");
        batch_ms.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let before = dir_size(&dir);
    let t = Instant::now();
    index.optimize().await.expect("optimize");
    let optimize_ms = t.elapsed().as_secs_f64() * 1000.0;
    let after = dir_size(&dir);

    let mut search = Vec::new();
    for mode in [SearchMode::Vector, SearchMode::FullText, SearchMode::Hybrid] {
        let req = |q: &str| SearchRequest {
            text: q.to_string(),
            limit: 10,
            documents: None,
            mode,
        };
        index
            .search(&req(&questions[0]), &random_unit(7))
            .await
            .expect("warm-up");
        let mut times = Vec::new();
        for (i, q) in questions.iter().take(QUERIES).enumerate() {
            let v = random_unit(1_000_000 + i as u64);
            let t = Instant::now();
            index.search(&req(q), &v).await.expect("search");
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        let max = times.iter().cloned().fold(0.0, f64::max);
        search.push((mode, mean, max));
    }

    let mut exact = true;
    for s in 0..EXACT_CHECKS {
        let q = random_unit(2_000_000 + s);
        let hits = index
            .search(
                &SearchRequest {
                    text: "x".into(),
                    limit: 10,
                    documents: None,
                    mode: SearchMode::Vector,
                },
                &q,
            )
            .await
            .expect("search");
        let mut all: Vec<(&String, f32)> =
            vectors.iter().map(|(id, v)| (id, cosine(&q, v))).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        for (h, (id, cos)) in hits.iter().zip(&all) {
            if &h.chunk.id.0 != *id || (h.retrieval_score - cos).abs() > 1e-6 {
                exact = false;
            }
        }
        exact &= hits.len() == 10;
    }

    let mean_batch = batch_ms.iter().sum::<f64>() / batch_ms.len() as f64;
    let max_batch = batch_ms.iter().cloned().fold(0.0, f64::max);
    println!(
        "| {n} | {mean_batch:.0} | {max_batch:.0} | {optimize_ms:.0} | {:.1} | {:.1} |",
        before as f64 / 1e6,
        after as f64 / 1e6
    );
    for (mode, mean, max) in search {
        println!("|   search {mode:?} | Ø {mean:.1} ms | max {max:.1} ms |");
    }
    println!(
        "|   exact cosine order over all {n} entries ({EXACT_CHECKS} queries): {}",
        if exact { "yes" } else { "NO" }
    );
    drop(index);
}

#[tokio::main]
async fn main() {
    let sizes: Vec<usize> = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "5000,100000".into())
        .split(',')
        .map(|s| s.trim().parse().expect("size"))
        .collect();
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = crate_dir.join("testdata/embedding-test");
    let texts = jsonl_texts(&data.join("passages.jsonl"), "text");
    let questions = jsonl_texts(&data.join("questions.jsonl"), "q");
    let root = crate_dir.join("../target/kb-index-measure");
    print_host();
    println!(
        "{} logische CPUs",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0)
    );
    println!(
        "| entries | add per 1,000 (ms, mean) | slowest 1,000 (ms) | maintenance (ms) | folder before (MB) | folder after (MB) |"
    );
    for n in sizes {
        measure(n, &root, &texts, &questions).await;
    }
}
