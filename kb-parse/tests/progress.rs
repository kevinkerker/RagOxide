//! Progress of a parse (ADR 0328, `kb-core` Fassung 15): the worker's progress lines reach
//! `parse_with_progress`, other output does not, and the result stays the same.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use kb_core::{CancellationToken, Parser, ProgressUnit, StageProgress};
use kb_parse::DoclingParser;

/// Collects the reports of a parse.
fn collector() -> (
    Arc<Mutex<Vec<StageProgress>>>,
    kb_core::StageProgressCallback,
) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    (seen, Arc::new(move |p| sink.lock().unwrap().push(p)))
}

/// A stand-in for the worker: prints other output and progress lines (one going back,
/// one repeated, one broken) and writes an empty document as its reply.
#[cfg(unix)]
fn stub_worker() -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("stub-worker");
    let script = dir.join("kb-parse-worker");
    std::fs::write(
        &script,
        r#"#!/bin/sh
echo "docling: loading"
echo 'kb-parse-progress {"done":1,"total":3}'
echo 'kb-parse-progress {"done":1,"total":3}'
echo 'kb-parse-progress {"done":7,"total":3}'
printf 'warning without line break kb-parse-progress {"done":2,"total":3}\n'
echo 'kb-parse-progress {"done":1,"total":3}'
echo 'kb-parse-progress {"done":3,"total":3}'
printf '{"ok":{"title":"Stub","language":null,"pages":[],"elements":[]}}' > "$2"
"#,
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
#[test]
fn a_progress_reaches_the_caller_in_order_without_other_output() {
    let mut config = config(temp_dir("no-models"));
    config.worker = stub_worker();
    let parser = DoclingParser::new(config);
    let source = source(&testdata("structure.md"));
    let (seen, progress) = collector();
    let document = run(parser.parse_with_progress(&source, CancellationToken::new(), progress))
        .expect("parse");
    assert_eq!(document.title.as_deref(), Some("Stub"));
    let seen: Vec<(u32, u32, ProgressUnit)> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|p| (p.done, p.total, p.unit))
        .collect();
    assert_eq!(
        seen,
        [
            (1, 3, ProgressUnit::Pages),
            (2, 3, ProgressUnit::Pages),
            (3, 3, ProgressUnit::Pages)
        ]
    );
    // `parse` takes the same reply and reports nothing.
    let plain = run(parser.parse(&source, CancellationToken::new())).expect("parse");
    assert_eq!(plain, document);
}

#[test]
fn formats_without_pages_report_nothing() {
    let parser = office_parser();
    let source = source(&testdata("structure.md"));
    let (seen, progress) = collector();
    let with = run(parser.parse_with_progress(&source, CancellationToken::new(), progress))
        .expect("parse");
    let without = run(parser.parse(&source, CancellationToken::new())).expect("parse");
    assert_eq!(with, without);
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_pdf_reports_its_pages_up_to_the_last() {
    let Some(parser) = model_parser() else {
        skipped("a_pdf_reports_its_pages_up_to_the_last");
        return;
    };
    let source = source(&testdata("frames-text.pdf"));
    let (seen, progress) = collector();
    let with = run(parser.parse_with_progress(&source, CancellationToken::new(), progress))
        .expect("parse");
    let seen = seen.lock().unwrap().clone();
    let pages = u32::try_from(with.pages.len()).unwrap();
    assert!(pages > 1, "test file has several pages");
    assert!(!seen.is_empty());
    assert!(
        seen.iter()
            .all(|p| p.total == pages && p.unit == ProgressUnit::Pages)
    );
    assert!(seen.windows(2).all(|w| w[0].done < w[1].done), "{seen:?}");
    assert_eq!(seen.last().map(|p| p.done), Some(pages));
    // The result is that of `parse`.
    let without = run(parser.parse(&source, CancellationToken::new())).expect("parse");
    assert_eq!(with, without);
}
