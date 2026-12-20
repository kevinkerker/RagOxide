//! The four commands.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use futures::StreamExt;
use kb_core::{
    Answer, AnswerEvent, AnswerLevel, AnswerOutcome, CancellationToken, DocumentId, DocumentStatus,
    Error, FileStatus, IngestEvent, KnowledgeBase, ScopeEvent, SearchHit, SearchMode,
    SearchRequest, SyncMode,
};
use serde_json::json;

use crate::{Ended, Printer, exit_code, format};

/// Characters of the chunk text shown per hit.
const EXCERPT_CHARS: usize = 200;

/// `ingest`: `add_folder` per folder, then one `sync` (F-N2).
pub(crate) async fn ingest(
    kb: &KnowledgeBase,
    folders: &[PathBuf],
    mode: SyncMode,
    printer: &Printer,
    work: &CancellationToken,
) -> Ended {
    for folder in folders {
        if let Err(error) = kb.add_folder(folder).await {
            printer.contract_error(&error);
            return Ended::Code(exit_code::FAILURE);
        }
    }
    // Callbacks only format and queue a line; after the end of the run they drop
    // everything, so no line follows the closing message.
    let open = Arc::new(AtomicBool::new(true));
    let unavailable = Arc::new(AtomicU32::new(0));
    let progress = {
        let open = Arc::clone(&open);
        let output = printer.output.clone();
        let json = printer.json;
        Arc::new(move |event: IngestEvent| {
            if !open.load(Ordering::SeqCst) {
                return;
            }
            if json {
                output.out(format!("{}\n", json!({"kind": "ingest", "event": event})));
            } else if let Some(line) = format::file_line(&event.path, &event.status) {
                output.out(format!("{line}\n"));
            }
        })
    };
    let scope = {
        let open = Arc::clone(&open);
        let unavailable = Arc::clone(&unavailable);
        let output = printer.output.clone();
        let json = printer.json;
        Arc::new(move |event: ScopeEvent| {
            if matches!(event, ScopeEvent::FolderUnavailable { .. }) {
                unavailable.fetch_add(1, Ordering::SeqCst);
            }
            if !open.load(Ordering::SeqCst) {
                return;
            }
            if json {
                output.out(format!("{}\n", json!({"kind": "scope", "event": event})));
            } else {
                output.out(format!("{}\n", scope_line(&event)));
            }
        })
    };
    let started = Instant::now();
    let result = kb.sync(progress, scope, mode, work.clone()).await;
    open.store(false, Ordering::SeqCst);
    let duration_ms = started.elapsed().as_millis();
    let results = match result {
        Ok(results) => results,
        Err(Error::Cancelled) => {
            printer.output.err("ingest cancelled\n");
            if printer.json {
                printer.json_line(&json!({
                    "kind": "error",
                    "category": "cancelled",
                    "message": "ingest cancelled",
                }));
            }
            return Ended::Cancelled;
        }
        Err(error) => {
            printer.contract_error(&error);
            return Ended::Code(exit_code::FAILURE);
        }
    };
    let mut counts: BTreeMap<&str, u32> = [
        ("indexed", 0),
        ("unchanged", 0),
        ("removed", 0),
        ("failed", 0),
    ]
    .into_iter()
    .collect();
    for result in &results {
        let key = match result.status {
            FileStatus::Indexed { .. } => "indexed",
            FileStatus::Unchanged { .. } => "unchanged",
            FileStatus::Removed { .. } => "removed",
            FileStatus::Failed { .. } => "failed",
            // A run returns terminal states only; a stage here is not counted.
            _ => continue,
        };
        *counts.entry(key).or_default() += 1;
    }
    let unavailable = unavailable.load(Ordering::SeqCst);
    if printer.json {
        printer.json_line(&json!({
            "kind": "summary",
            "counts": counts,
            "folders_unavailable": unavailable,
            "duration_ms": duration_ms,
        }));
    } else {
        printer.output.out(format!(
            "indexed {}, unchanged {}, removed {}, failed {}, folders unavailable {} in {:.2} s\n",
            counts["indexed"],
            counts["unchanged"],
            counts["removed"],
            counts["failed"],
            unavailable,
            duration_ms as f64 / 1000.0,
        ));
    }
    if counts["failed"] > 0 || unavailable > 0 {
        Ended::Code(exit_code::PARTIAL)
    } else {
        Ended::Code(exit_code::SUCCESS)
    }
}

fn scope_line(event: &ScopeEvent) -> String {
    match event {
        ScopeEvent::FolderAvailable { folder } => {
            format!("folder available    {}", folder.display())
        }
        ScopeEvent::FolderUnavailable {
            folder,
            kind,
            message,
        } => format!(
            "folder unavailable  {}: {}: {}",
            folder.display(),
            format::kind_name(*kind),
            format::one_line(message)
        ),
        ScopeEvent::ExclusionRemoved { path } => {
            format!("exclusion removed   {}", path.display())
        }
    }
}

/// `search`: one call of `KnowledgeBase::search` (F-N2).
pub(crate) async fn search(
    kb: &KnowledgeBase,
    text: &str,
    limit: u32,
    mode: SearchMode,
    documents: &[String],
    printer: &Printer,
    work: &CancellationToken,
) -> Ended {
    let request = SearchRequest {
        text: text.to_owned(),
        limit,
        documents: (!documents.is_empty()).then(|| documents.iter().map(DocumentId::new).collect()),
        mode,
    };
    let hits = match kb.search(&request, work.clone()).await {
        Ok(hits) => hits,
        Err(Error::Cancelled) => {
            printer.output.err("search cancelled\n");
            return Ended::Cancelled;
        }
        Err(error) => {
            printer.contract_error(&error);
            return Ended::Code(exit_code::FAILURE);
        }
    };
    if printer.json {
        printer.json_line(&json!({"kind": "hits", "hits": hits}));
    } else {
        let mut text = String::new();
        for (rank, hit) in hits.iter().enumerate() {
            text.push_str(&hit_text(rank + 1, hit));
        }
        if hits.is_empty() {
            printer.output.err("no hits\n");
        }
        printer.output.out(text);
    }
    Ended::Code(exit_code::SUCCESS)
}

/// The text block of one hit.
fn hit_text(rank: usize, hit: &SearchHit) -> String {
    let provenance = &hit.chunk.provenance;
    let mut text = format!(
        "{rank}. {} | {} | retrieval {} | vector {} | rerank {}\n",
        provenance.source.name,
        format::location(provenance),
        format::score(Some(hit.retrieval_score)),
        format::score(hit.vector_score),
        format::score(hit.rerank_score),
    );
    if !provenance.heading_path.is_empty() {
        text.push_str(&format!(
            "   {}\n",
            format::one_line(&provenance.heading_path.join(" > "))
        ));
    }
    text.push_str(&format!(
        "   {}\n",
        format::excerpt(&hit.chunk.text, EXCERPT_CHARS)
    ));
    text
}

/// `ask`: `KnowledgeBase::ask` without a chat (F-N2, F-N3).
pub(crate) async fn ask(
    kb: &KnowledgeBase,
    question: &str,
    level: AnswerLevel,
    printer: &Printer,
    work: &CancellationToken,
) -> Ended {
    let started = Instant::now();
    let mut stream = match kb.ask(question, None, level, work.clone()).await {
        Ok(stream) => stream,
        Err(Error::Cancelled) => {
            printer.output.err("cancelled\n");
            return Ended::Cancelled;
        }
        Err(error) => {
            printer.contract_error(&error);
            return Ended::Code(exit_code::FAILURE);
        }
    };
    let terminal = printer.output.stderr_is_terminal();
    let mut streamed = false;
    let mut answer: Option<Answer> = None;
    while let Some(item) = stream.next().await {
        let event = match item {
            Ok(event) => event,
            Err(error) => {
                printer.contract_error(&error);
                return Ended::Code(exit_code::FAILURE);
            }
        };
        if printer.json {
            printer.json_line(&json!({"kind": "answer", "event": event}));
        }
        match event {
            AnswerEvent::Status { phase, progress } => {
                if streamed {
                    printer.output.err("\n");
                    streamed = false;
                }
                let progress = progress
                    .map(|p| format!(" {}/{}", p.done, p.total))
                    .unwrap_or_default();
                printer
                    .output
                    .err(format!("[{}{progress}]\n", format::phase_name(phase)));
            }
            AnswerEvent::Sources { hits } => {
                printer.output.err(format!("[sources: {}]\n", hits.len()));
            }
            AnswerEvent::Delta { text } => {
                // The raw text, markers unchecked: only for a person watching.
                if terminal {
                    printer.output.err(text);
                    streamed = true;
                }
            }
            AnswerEvent::Done { answer: done } => {
                if streamed {
                    printer.output.err("\n");
                }
                answer = Some(done);
                break;
            }
        }
    }
    let Some(answer) = answer else {
        printer.error("generator", "the answer ended without Done");
        return Ended::Code(exit_code::FAILURE);
    };
    let duration_ms = started.elapsed().as_millis();
    if printer.json {
        printer.json_line(&json!({
            "kind": "summary",
            "outcome": answer.outcome,
            "no_sources": answer.no_sources,
            "citations": answer.citations.len(),
            "duration_ms": duration_ms,
        }));
    } else {
        printer.output.out(answer_text(&answer));
    }
    match &answer.outcome {
        AnswerOutcome::Complete => Ended::Code(exit_code::SUCCESS),
        AnswerOutcome::Cancelled => Ended::Cancelled,
        AnswerOutcome::Failed { kind, message } => {
            printer.output.err(format!(
                "error: {}: {}\n",
                format::kind_name(*kind),
                format::one_line(message)
            ));
            Ended::Code(exit_code::PARTIAL)
        }
    }
}

/// The checked answer for standard output: text, cited sources with their number from
/// the contract (gaps stay visible), and the outcome if it is not complete.
fn answer_text(answer: &Answer) -> String {
    let mut text = answer.text.clone();
    text.push('\n');
    if !answer.citations.is_empty() {
        text.push_str("\nSources:\n");
        for citation in &answer.citations {
            let provenance = &citation.chunk.provenance;
            text.push_str(&format!(
                "[{}] {}, {}\n",
                citation.number,
                provenance.source.name,
                format::location(provenance)
            ));
        }
    }
    match &answer.outcome {
        AnswerOutcome::Complete => {}
        AnswerOutcome::Cancelled => text.push_str("\nOutcome: cancelled\n"),
        AnswerOutcome::Failed { kind, message } => text.push_str(&format!(
            "\nOutcome: failed ({}): {}\n",
            format::kind_name(*kind),
            format::one_line(message)
        )),
    }
    text
}

/// `status`: watched folders, exclusions and the documents by state (F-N2).
pub(crate) async fn status(kb: &KnowledgeBase, printer: &Printer) -> Ended {
    let settings = match kb.store().settings().await {
        Ok(settings) => settings,
        Err(error) => {
            printer.contract_error(&error);
            return Ended::Code(exit_code::FAILURE);
        }
    };
    let documents = match kb.documents().await {
        Ok(documents) => documents,
        Err(error) => {
            printer.contract_error(&error);
            return Ended::Code(exit_code::FAILURE);
        }
    };
    let mut counts: BTreeMap<&str, u32> = [("queued", 0), ("indexed", 0), ("failed", 0)]
        .into_iter()
        .collect();
    for record in &documents {
        let key = match record.status {
            DocumentStatus::Queued => "queued",
            DocumentStatus::Indexed { .. } => "indexed",
            DocumentStatus::Failed { .. } => "failed",
        };
        *counts.entry(key).or_default() += 1;
    }
    if printer.json {
        printer.json_line(&json!({
            "kind": "status",
            "watched_folders": settings.watched_folders,
            "excluded": settings.excluded,
            "counts": counts,
            "documents": documents,
        }));
        return Ended::Code(exit_code::SUCCESS);
    }
    let mut text = String::from("Watched folders:\n");
    push_paths(&mut text, &settings.watched_folders);
    text.push_str("Excluded:\n");
    push_paths(&mut text, &settings.excluded);
    text.push_str(&format!(
        "Documents: {} (queued {}, indexed {}, failed {})\n",
        documents.len(),
        counts["queued"],
        counts["indexed"],
        counts["failed"]
    ));
    let failed: Vec<_> = documents
        .iter()
        .filter_map(|r| match &r.status {
            DocumentStatus::Failed { kind, message } => Some((r, *kind, message)),
            _ => None,
        })
        .collect();
    if !failed.is_empty() {
        text.push_str("Failed:\n");
        for (record, kind, message) in failed {
            text.push_str(&format!(
                "  {}: {}: {}\n",
                record.path.display(),
                format::kind_name(kind),
                format::one_line(message)
            ));
        }
    }
    printer.output.out(text);
    Ended::Code(exit_code::SUCCESS)
}

fn push_paths(text: &mut String, paths: &[PathBuf]) {
    if paths.is_empty() {
        text.push_str("  (none)\n");
    }
    for path in paths {
        text.push_str(&format!("  {}\n", path.display()));
    }
}
