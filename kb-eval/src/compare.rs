//! `kb-eval compare`: two runs side by side (ADR 0231). No limit decides anything; the
//! differences are shown in percentage points.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use crate::report::{
    QuestionInfo, RESULT_SCHEMA_VERSION, RunResult, answer_metrics, hit_ks, pool, search_metrics,
};

/// Why a result cannot be compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// The file cannot be read (exit code 1).
    Io(String),
    /// Not a result of this version (exit code 2).
    Format(String),
}

/// Reads `run.json` (or the folder that holds it) and checks its `schema_version`.
pub fn load(path: &Path) -> Result<RunResult, LoadError> {
    let file = if path.is_dir() {
        path.join("run.json")
    } else {
        path.to_path_buf()
    };
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let text = std::fs::read_to_string(&file)
        .map_err(|e| LoadError::Io(format!("cannot read {name}: {e}")))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| LoadError::Format(format!("{name} is not JSON: {e}")))?;
    match value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
    {
        Some(v) if v == u64::from(RESULT_SCHEMA_VERSION) => {}
        Some(v) => {
            return Err(LoadError::Format(format!(
                "{name}: schema_version {v} is not supported (this program reads {RESULT_SCHEMA_VERSION})"
            )));
        }
        None => {
            return Err(LoadError::Format(format!(
                "{name}: schema_version is missing"
            )));
        }
    }
    serde_json::from_value(value)
        .map_err(|e| LoadError::Format(format!("{name} is not a kb-eval result: {e}")))
}

fn pp(a: Option<f64>, b: Option<f64>) -> String {
    match (a, b) {
        (Some(a), Some(b)) => format!("{:+.1} pp", b - a),
        _ => "-".into(),
    }
}

fn value(rate: Option<&crate::metrics::Rate>) -> String {
    match rate {
        Some(r) => match r.percent {
            Some(p) => format!("{}/{} ({p:.1} %)", r.found, r.total),
            None => format!("{}/{}", r.found, r.total),
        },
        None => "-".into(),
    }
}

fn flat(value: &serde_json::Value, prefix: &str, out: &mut BTreeMap<String, String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flat(v, &key, out);
            }
        }
        other => {
            out.insert(prefix.to_owned(), other.to_string());
        }
    }
}

fn differences(title: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut String) {
    let (mut fa, mut fb) = (BTreeMap::new(), BTreeMap::new());
    flat(a, "", &mut fa);
    flat(b, "", &mut fb);
    let keys: BTreeSet<&String> = fa.keys().chain(fb.keys()).collect();
    for key in keys {
        let (va, vb) = (fa.get(key), fb.get(key));
        if va != vb {
            let name = if key.is_empty() {
                title.to_owned()
            } else {
                format!("{title}.{key}")
            };
            let _ = writeln!(
                out,
                "- {name}: {} -> {}",
                va.map_or("-", String::as_str),
                vb.map_or("-", String::as_str)
            );
        }
    }
}

/// The comparison of run `a` with run `b` as text. Warns, and compares only questions
/// with the same `id` and content, if the catalogues differ.
pub fn compare(a: &RunResult, b: &RunResult) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "kb-eval compare: A -> B (difference = B - A)\n");
    if !a.complete || !b.complete {
        let _ = writeln!(
            out,
            "warning: incomplete run (A complete: {}, B complete: {})",
            a.complete, b.complete
        );
    }
    let b_questions: BTreeMap<&str, &QuestionInfo> =
        b.questions.iter().map(|q| (q.id.as_str(), q)).collect();
    let common: Vec<QuestionInfo> = a
        .questions
        .iter()
        .filter(|q| {
            b_questions
                .get(q.id.as_str())
                .is_some_and(|other| other.content_sha256 == q.content_sha256)
        })
        .cloned()
        .collect();
    if a.info.catalog_sha256 != b.info.catalog_sha256 {
        let _ = writeln!(
            out,
            "warning: the catalogues differ (sha256 {} / {}); comparing only the {} questions with the same id and content",
            a.info.catalog_sha256,
            b.info.catalog_sha256,
            common.len()
        );
    }
    let _ = writeln!(
        out,
        "questions compared: {} (answerable {})\n",
        common.len(),
        common.iter().filter(|q| q.answerable).count()
    );
    let ids: BTreeSet<&str> = common.iter().map(|q| q.id.as_str()).collect();

    let _ = writeln!(out, "## Differences in the run data\n");
    let mut diff = String::new();
    differences(
        "pipeline_config",
        &serde_json::to_value(&a.info.pipeline_config).unwrap_or_default(),
        &serde_json::to_value(&b.info.pipeline_config).unwrap_or_default(),
        &mut diff,
    );
    let wiring = |r: &RunResult, f: &dyn Fn(&crate::report::Wiring) -> serde_json::Value| {
        r.info.wiring.as_ref().map_or(serde_json::Value::Null, f)
    };
    differences(
        "models",
        &wiring(a, &|w| serde_json::to_value(&w.models).unwrap_or_default()),
        &wiring(b, &|w| serde_json::to_value(&w.models).unwrap_or_default()),
        &mut diff,
    );
    differences(
        "model_file_sha256",
        &wiring(a, &|w| {
            serde_json::to_value(&w.models_file_sha256).unwrap_or_default()
        }),
        &wiring(b, &|w| {
            serde_json::to_value(&w.models_file_sha256).unwrap_or_default()
        }),
        &mut diff,
    );
    differences(
        "build_label",
        &wiring(a, &|w| {
            serde_json::to_value(&w.build_label).unwrap_or_default()
        }),
        &wiring(b, &|w| {
            serde_json::to_value(&w.build_label).unwrap_or_default()
        }),
        &mut diff,
    );
    for (name, va, vb) in [
        (
            "level",
            serde_json::to_value(a.info.level),
            serde_json::to_value(b.info.level),
        ),
        (
            "ui_language",
            serde_json::to_value(a.info.ui_language),
            serde_json::to_value(b.info.ui_language),
        ),
        (
            "repeat",
            serde_json::to_value(a.info.repeat),
            serde_json::to_value(b.info.repeat),
        ),
        (
            "mock",
            serde_json::to_value(a.info.wiring.as_ref().map(|w| w.mock)),
            serde_json::to_value(b.info.wiring.as_ref().map(|w| w.mock)),
        ),
    ] {
        differences(
            name,
            &va.unwrap_or_default(),
            &vb.unwrap_or_default(),
            &mut diff,
        );
    }
    if diff.is_empty() {
        diff.push_str("- none\n");
    }
    out.push_str(&diff);

    for pass_a in &a.search {
        let Some(pass_b) = b.search.iter().find(|p| p.mode == pass_a.mode) else {
            continue;
        };
        let mode = serde_json::to_value(pass_a.mode)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let ks: Vec<u32> = hit_ks(a.info.pipeline_config.rerank_candidates)
            .into_iter()
            .filter(|k| hit_ks(b.info.pipeline_config.rerank_candidates).contains(k))
            .collect();
        let ma = search_metrics(&common, &pass_a.questions, &ks);
        let mb = search_metrics(&common, &pass_b.questions, &ks);
        let _ = writeln!(out, "\n## Search, mode {mode}\n");
        for k in &ks {
            let (ra, rb) = (ma.all.hit_at.get(k), mb.all.hit_at.get(k));
            let _ = writeln!(
                out,
                "- hit rate@{k}: {} | {} | {}",
                value(ra),
                value(rb),
                pp(ra.and_then(|r| r.percent), rb.and_then(|r| r.percent))
            );
        }
        let _ = writeln!(
            out,
            "- MRR@10: {} | {} | {}",
            ma.all.mrr_at_10.map_or("-".into(), |v| format!("{v:.3}")),
            mb.all.mrr_at_10.map_or("-".into(), |v| format!("{v:.3}")),
            match (ma.all.mrr_at_10, mb.all.mrr_at_10) {
                (Some(x), Some(y)) => format!("{:+.3}", y - x),
                _ => "-".into(),
            }
        );
        let found = |pass: &crate::report::SearchPass| -> BTreeSet<String> {
            pass.questions
                .iter()
                .filter(|r| ids.contains(r.id.as_str()) && r.found.get(&10) == Some(&true))
                .map(|r| r.id.clone())
                .collect()
        };
        let (fa, fb) = (found(pass_a), found(pass_b));
        let _ = writeln!(
            out,
            "- found @10 only in B (newly found): {}",
            list(fb.difference(&fa))
        );
        let _ = writeln!(
            out,
            "- found @10 only in A (no longer found): {}",
            list(fa.difference(&fb))
        );
    }

    if let (Some(aa), Some(ab)) = (&a.answers, &b.answers) {
        let metrics = |pass: &crate::report::AnswerPass| {
            pass.repeats
                .iter()
                .map(|r| answer_metrics(&common, &r.questions))
                .collect::<Vec<_>>()
        };
        let (pa, pb) = (pool(&metrics(aa)), pool(&metrics(ab)));
        let _ = writeln!(out, "\n## Answers\n");
        let _ = writeln!(
            out,
            "- citation on evidence (all repeats): {} | {} | {}",
            value(Some(&pa.citation_on_evidence)),
            value(Some(&pb.citation_on_evidence)),
            pp(
                pa.citation_on_evidence.percent,
                pb.citation_on_evidence.percent
            )
        );
        for (name, sa) in &pa.spread {
            if let Some(sb) = pb.spread.get(name) {
                let unit = if name.ends_with("_percent") {
                    " pp"
                } else {
                    ""
                };
                let _ = writeln!(
                    out,
                    "- {name} (mean): {:.1} | {:.1} | {:+.1}{unit}",
                    sa.mean,
                    sb.mean,
                    sb.mean - sa.mean
                );
            }
        }
        let on_evidence = |pass: &crate::report::AnswerPass| -> BTreeMap<String, usize> {
            let mut counts = BTreeMap::new();
            for r in pass.repeats.iter().flat_map(|r| r.questions.iter()) {
                if !ids.contains(r.id.as_str()) {
                    continue;
                }
                let n = if r.outcome.as_deref() == Some("complete") {
                    r.citations.iter().filter(|c| c.on_evidence()).count()
                } else {
                    0
                };
                *counts.entry(r.id.clone()).or_default() += n;
            }
            counts
        };
        let (ca, cb) = (on_evidence(aa), on_evidence(ab));
        let changed: Vec<String> = ids
            .iter()
            .filter_map(|id| {
                let (x, y) = (
                    ca.get(*id).copied().unwrap_or(0),
                    cb.get(*id).copied().unwrap_or(0),
                );
                (x != y).then(|| format!("{id} ({x} -> {y})"))
            })
            .collect();
        let _ = writeln!(
            out,
            "- questions whose citations on evidence changed (sum over repeats): {}",
            if changed.is_empty() {
                "none".into()
            } else {
                changed.join(", ")
            }
        );
    }
    out
}

fn list<'a>(items: impl Iterator<Item = &'a String>) -> String {
    let items: Vec<&str> = items.map(String::as_str).collect();
    if items.is_empty() {
        "none".into()
    } else {
        items.join(", ")
    }
}
