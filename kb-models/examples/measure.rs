//! Measurement program for the protocol in the README (C30), with the real models.
//!
//! ```text
//! RAGOXIDE_TEST_APP_MODELS_DIR=<folder> cargo run --release -p kb-models --example measure-models -- <which> <threads>
//! ```
//!
//! `<which>` is `embedder`, `reranker`, `fallback` or `both` (embedder and main reranker in
//! one process); `<threads>` the intra-op threads per session (4 or 8 in the protocol).
//! Memory is per process, so each variant runs in a process of its own. On Windows the
//! program asks PowerShell for the processor, the CPU load before the measurement
//! (foreign load) and the private memory of its own process.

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

fn powershell(command: &str) -> String {
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", command])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Private memory of this process in GB.
fn private_gb() -> f64 {
    let bytes = powershell(&format!(
        "(Get-Process -Id {}).PrivateMemorySize64",
        std::process::id()
    ));
    bytes.parse::<f64>().map_or(f64::NAN, |b| b / 1e9)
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
    println!(
        "privater Speicher nach Chunks zu 400 Token {:.2} GB",
        private_gb()
    );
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
        "Eingabe mit {} Token: {:.0} ms, privater Speicher danach {:.2} GB",
        input.input_ids.len(),
        ms(time.elapsed()),
        private_gb()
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
    let dir = PathBuf::from(
        std::env::var_os("RAGOXIDE_TEST_APP_MODELS_DIR").expect("RAGOXIDE_TEST_APP_MODELS_DIR"),
    );

    println!(
        "Prozessor: {}",
        powershell("(Get-CimInstance Win32_Processor).Name")
    );
    println!(
        "Fremdlast vor der Messung (CPU in %, 5 Proben): {}",
        powershell(
            "(1..5 | ForEach-Object { (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average; Start-Sleep -Milliseconds 800 }) -join ', '"
        )
    );
    println!(
        "Variante {which}, {threads} Threads; privater Speicher vor dem Laden {:.2} GB",
        private_gb()
    );

    let gemma_tokenizer =
        || Tokenizer::from_file(dir.join(EMBEDDING_ID).join("tokenizer.json")).unwrap();
    match which.as_str() {
        "embedder" => {
            let (embedder, tokenizer) = load_embedder(&dir, threads);
            println!("privater Speicher nach dem Laden {:.2} GB", private_gb());
            measure_embedder(&embedder, &tokenizer).await;
            println!("privater Speicher nach Last {:.2} GB", private_gb());
        }
        "reranker" | "fallback" => {
            let id = if which == "reranker" {
                RERANKER_ID
            } else {
                FALLBACK_ID
            };
            let tokenizer = gemma_tokenizer();
            let reranker = load_reranker(&dir, id, threads);
            println!(
                "privater Speicher nach dem Laden {:.2} GB (mit Zähl-Tokenizer)",
                private_gb()
            );
            measure_reranker(id, &reranker, &tokenizer).await;
            println!("privater Speicher nach Last {:.2} GB", private_gb());
        }
        _ => {
            let (embedder, tokenizer) = load_embedder(&dir, threads);
            let reranker = load_reranker(&dir, RERANKER_ID, threads);
            println!("privater Speicher nach dem Laden {:.2} GB", private_gb());
            measure_embedder(&embedder, &tokenizer).await;
            measure_reranker(RERANKER_ID, &reranker, &tokenizer).await;
            println!("privater Speicher nach Last {:.2} GB", private_gb());
        }
    }
}
