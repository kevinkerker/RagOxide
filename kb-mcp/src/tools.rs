//! The four tools and the two resource requests on the knowledge base (F-J3 to F-J7,
//! F-J10, F-J16). Read only: from the facade only `search`, `ask` without chat,
//! `documents`, `document`, `document_content` and the settings are used (F-J11).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::StreamExt;
use futures::channel::mpsc::UnboundedSender;
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerOutcome, AnswerPhase, CancellationToken, Chunk, DocumentId,
    DocumentRecord, DocumentStatus, Error, ErrorKind, KnowledgeBase, SearchMode, SearchRequest,
    UiLanguage,
};
use serde_json::{Map, Value, json};

use crate::catalog::{
    DOCUMENT_IDS_MAX, LIST_LIMIT_DEFAULT, LIST_LIMIT_MAX, MARKDOWN, MAX_CHARS_DEFAULT,
    MAX_CHARS_MAX, MAX_CHARS_MIN, SEARCH_LIMIT_DEFAULT, SEARCH_LIMIT_MAX,
};
use crate::protocol::{Era, RpcError, code, progress_line};
use crate::render::{self, document_uri, location, source_line};

/// Kind of a request that only this package reports: too many requests at once
/// (ADR 0216).
pub(crate) const BUSY: &str = "busy";
/// Kind of a request the program `ragoxide-mcp` cannot pass on (ADR 0209).
pub(crate) const UNAVAILABLE: &str = "unavailable";
/// Kind of invalid arguments, as [`ErrorKind::InvalidInput`].
const INVALID_INPUT: &str = "invalid_input";

/// Message of `busy` for a second question of a connection.
pub(crate) const BUSY_ASK: &str =
    "Another question of this connection is still running. Wait for its answer and try again.";
/// Message of `busy` for a request beyond the limit of a connection.
pub(crate) const BUSY_OTHER: &str = "Too many requests of this connection are running at the \
    same time. Wait for an answer and try again.";
/// Message of `unavailable` (ADR 0209, ADR 0212).
pub const UNAVAILABLE_MESSAGE: &str = "RagOxide is not running, or MCP access is turned off in \
    its settings. Start the app or turn MCP on and try again.";

const MODEL_MISSING_FAST: &str =
    "The answer model is not installed yet. Open RagOxide to set it up.";
const MODEL_MISSING_HIGHER: &str = "The answer model for this level is not installed yet. Ask \
    again with level \"fast\", or open RagOxide to set it up.";
const LEVEL_NOT_OFFERED: &str =
    "This computer does not offer this level. Ask again with level \"fast\".";

/// Most entries of one page of `resources/list` (F-J16).
const RESOURCE_PAGE: usize = 200;
/// Most characters of a resource text before it is cut (F-J16).
const RESOURCE_MAX_CHARS: usize = 1_000_000;

/// The snake_case name of an error kind (F-J10).
pub(crate) fn kind_name(kind: ErrorKind) -> String {
    match serde_json::to_value(kind) {
        Ok(Value::String(name)) => name,
        _ => "io".into(),
    }
}

/// The result of a tool call (`content`, `structuredContent`, `isError`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ToolResult {
    pub content: Vec<Value>,
    pub structured: Value,
    pub is_error: bool,
}

impl ToolResult {
    fn success(text: String, structured: Map<String, Value>) -> Self {
        let mut structured = structured;
        structured.insert("error".into(), Value::Null);
        Self {
            content: vec![text_content(text)],
            structured: Value::Object(structured),
            is_error: false,
        }
    }

    /// An error with `kind` and `message`; `notice` is a fixed sentence before it in the
    /// text (F-J10).
    pub(crate) fn error(kind: &str, message: &str, notice: Option<&str>) -> Self {
        let line = format!("{kind}: {message}");
        let text = match notice {
            Some(notice) => format!("{notice}\n\n{line}"),
            None => line,
        };
        Self {
            content: vec![text_content(text)],
            structured: json!({"error": {"kind": kind, "message": message}}),
            is_error: true,
        }
    }

    fn of(error: &Error) -> Self {
        Self::error(&kind_name(error.kind()), &error.to_string(), None)
    }

    fn invalid(message: &str) -> Self {
        Self::error(INVALID_INPUT, message, None)
    }

    /// The result object without era fields.
    pub(crate) fn into_map(self) -> Map<String, Value> {
        let mut map = Map::new();
        map.insert("content".into(), Value::Array(self.content));
        map.insert("structuredContent".into(), self.structured);
        map.insert("isError".into(), Value::Bool(self.is_error));
        map
    }
}

fn text_content(text: String) -> Value {
    json!({"type": "text", "text": text})
}

/// One `resource_link` per document in the order of first occurrence (F-J16).
fn resource_links<'a>(chunks: impl Iterator<Item = &'a Chunk>) -> Vec<Value> {
    let mut seen: Vec<&DocumentId> = Vec::new();
    let mut links = Vec::new();
    for chunk in chunks {
        let id = chunk.document_id();
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        links.push(json!({
            "type": "resource_link",
            "uri": document_uri(id.as_str()),
            "name": chunk.provenance.source.name,
            "mimeType": MARKDOWN,
        }));
    }
    links
}

/// The fields of a chunk shared by hits and citations.
fn passage(chunk: &Chunk, language: UiLanguage) -> Map<String, Value> {
    let provenance = &chunk.provenance;
    let mut map = Map::new();
    map.insert("document_id".into(), json!(chunk.document_id().as_str()));
    map.insert(
        "resource_uri".into(),
        json!(document_uri(chunk.document_id().as_str())),
    );
    map.insert("chunk_id".into(), json!(chunk.id.as_str()));
    map.insert("file_name".into(), json!(provenance.source.name));
    map.insert("heading_path".into(), json!(provenance.heading_path));
    map.insert(
        "location".into(),
        json!(location(&provenance.anchors, language)),
    );
    map.insert(
        "anchors".into(),
        serde_json::to_value(&provenance.anchors).unwrap_or(Value::Array(Vec::new())),
    );
    map.insert("text".into(), json!(chunk.text));
    map
}

/// Rejects every field outside `allowed`.
fn only_fields(args: &Map<String, Value>, allowed: &[&str]) -> Result<(), &'static str> {
    if args.keys().all(|k| allowed.contains(&k.as_str())) {
        Ok(())
    } else {
        Err("the arguments contain a field the tool does not know")
    }
}

/// An optional integer within `min..=max`.
fn integer(
    args: &Map<String, Value>,
    field: &str,
    min: i64,
    max: i64,
    message: &'static str,
) -> Result<Option<i64>, &'static str> {
    match args.get(field) {
        None => Ok(None),
        Some(value) => match value.as_i64() {
            Some(n) if (min..=max).contains(&n) => Ok(Some(n)),
            _ => Err(message),
        },
    }
}

/// A text that is not empty after trimming.
fn text_field(
    args: &Map<String, Value>,
    field: &str,
    message: &'static str,
) -> Result<String, &'static str> {
    match args.get(field) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.clone()),
        _ => Err(message),
    }
}

/// Valid arguments of `search`.
#[derive(Debug)]
pub(crate) struct SearchArgs {
    request: SearchRequest,
}

/// Checks the arguments of `search` (F-J3).
pub(crate) fn search_args(args: &Map<String, Value>) -> Result<SearchArgs, ToolResult> {
    let check = || -> Result<SearchArgs, &'static str> {
        only_fields(args, &["query", "limit", "document_ids"])?;
        let query = text_field(args, "query", "query must be a text that is not empty")?;
        let limit = integer(
            args,
            "limit",
            1,
            SEARCH_LIMIT_MAX,
            "limit must be an integer from 1 to 20",
        )?
        .unwrap_or(SEARCH_LIMIT_DEFAULT);
        let documents = match args.get("document_ids") {
            None => None,
            Some(Value::Array(items)) if items.len() <= DOCUMENT_IDS_MAX => Some(
                items
                    .iter()
                    .map(|item| item.as_str().map(DocumentId::new))
                    .collect::<Option<Vec<_>>>()
                    .ok_or("document_ids must be a list of texts")?,
            ),
            Some(Value::Array(_)) => return Err("document_ids may hold at most 10000 entries"),
            Some(_) => return Err("document_ids must be a list of texts"),
        };
        Ok(SearchArgs {
            request: SearchRequest {
                text: query,
                limit: u32::try_from(limit).unwrap_or(1),
                documents,
                mode: SearchMode::Hybrid,
            },
        })
    };
    check().map_err(ToolResult::invalid)
}

/// `search` (F-J3): the hits of the facade in its order, without queueing.
pub(crate) async fn search(
    kb: KnowledgeBase,
    args: SearchArgs,
    cancel: CancellationToken,
) -> ToolResult {
    let hits = match kb.search(&args.request, cancel).await {
        Ok(hits) => hits,
        Err(error) => return ToolResult::of(&error),
    };
    let language = match kb.store().settings().await {
        Ok(settings) => settings.ui_language,
        Err(error) => return ToolResult::of(&error),
    };
    let mut blocks = Vec::new();
    let mut items = Vec::new();
    for (i, hit) in hits.iter().enumerate() {
        let rank = i + 1;
        let mut item = passage(&hit.chunk, language);
        blocks.push(format!(
            "{}\n{}",
            source_line(
                &rank.to_string(),
                &hit.chunk.provenance.source.name,
                item["location"].as_str().unwrap_or_default(),
                &hit.chunk.provenance.heading_path
            ),
            hit.chunk.text
        ));
        item.insert("rank".into(), json!(rank));
        item.insert("rerank_score".into(), json!(hit.rerank_score));
        item.insert("vector_score".into(), json!(hit.vector_score));
        items.push(Value::Object(item));
    }
    let text = if blocks.is_empty() {
        match language {
            UiLanguage::German => "Keine Treffer.".to_owned(),
            UiLanguage::English => "No hits.".to_owned(),
        }
    } else {
        blocks.join("\n\n")
    };
    let mut structured = Map::new();
    structured.insert("hits".into(), Value::Array(items));
    let mut result = ToolResult::success(text, structured);
    result
        .content
        .extend(resource_links(hits.iter().map(|h| &h.chunk)));
    result
}

/// Valid arguments of `ask`.
#[derive(Debug)]
pub(crate) struct AskArgs {
    question: String,
    level: AnswerLevel,
}

/// Checks the arguments of `ask` (F-J4).
pub(crate) fn ask_args(args: &Map<String, Value>) -> Result<AskArgs, ToolResult> {
    let check = || -> Result<AskArgs, &'static str> {
        only_fields(args, &["question", "level"])?;
        let question = text_field(
            args,
            "question",
            "question must be a text that is not empty",
        )?;
        let level = match args.get("level") {
            None => AnswerLevel::Fast,
            Some(Value::String(s)) if s == "fast" => AnswerLevel::Fast,
            Some(Value::String(s)) if s == "balanced" => AnswerLevel::Balanced,
            Some(Value::String(s)) if s == "thorough" => AnswerLevel::Thorough,
            Some(_) => return Err("level must be \"fast\", \"balanced\" or \"thorough\""),
        };
        Ok(AskArgs { question, level })
    };
    check().map_err(ToolResult::invalid)
}

/// Where progress of an `ask` request goes (F-J9).
pub(crate) struct Progress {
    pub token: Value,
    pub sink: UnboundedSender<String>,
    /// Set when the client cancelled; nothing is sent after that.
    pub stopped: Arc<AtomicBool>,
}

impl Progress {
    fn report(&self, count: &mut u64, phase: AnswerPhase, done_total: Option<(u32, u32)>) {
        if self.stopped.load(Ordering::SeqCst) {
            return;
        }
        *count += 1;
        let name = match phase {
            AnswerPhase::Waiting => "waiting",
            AnswerPhase::Searching => "searching",
            AnswerPhase::StartingModel => "starting_model",
            AnswerPhase::ReadingSources => "reading_sources",
            AnswerPhase::Writing => "writing",
        };
        let message = match done_total {
            Some((done, total)) => format!("{name} {done}/{total}"),
            None => name.to_owned(),
        };
        let _ = self
            .sink
            .unbounded_send(progress_line(&self.token, *count, &message));
    }
}

/// `ask` (F-J4): the facade without chat in the level of the arguments; the stream is
/// read to `Done`, text and citations come only from `Done`.
pub(crate) async fn ask(
    kb: KnowledgeBase,
    args: AskArgs,
    cancel: CancellationToken,
    progress: Option<Progress>,
) -> ToolResult {
    // The facade reads the settings itself before it queues the question; the language
    // of the result is read only after the stream, so that nothing but the facade stands
    // between the request and the token (F-J8).
    let mut stream = match kb.ask(&args.question, None, args.level, cancel).await {
        Ok(stream) => stream,
        Err(error) => {
            let notice = match (error.kind(), args.level) {
                (ErrorKind::ModelMissing, AnswerLevel::Fast) => Some(MODEL_MISSING_FAST),
                (ErrorKind::ModelMissing, _) => Some(MODEL_MISSING_HIGHER),
                (ErrorKind::InvalidInput, AnswerLevel::Balanced | AnswerLevel::Thorough) => {
                    Some(LEVEL_NOT_OFFERED)
                }
                _ => None,
            };
            return ToolResult::error(&kind_name(error.kind()), &error.to_string(), notice);
        }
    };
    let mut count = 0;
    let mut done = None;
    while let Some(item) = stream.next().await {
        match item {
            Ok(AnswerEvent::Status { phase, progress: p }) => {
                if let Some(progress) = &progress {
                    progress.report(&mut count, phase, p.map(|p| (p.done, p.total)));
                }
            }
            Ok(AnswerEvent::Done { answer }) => {
                done = Some(answer);
                break;
            }
            Ok(AnswerEvent::Sources { .. } | AnswerEvent::Delta { .. }) => {}
            Err(error) => return ToolResult::of(&error),
        }
        // A stream whose items are all ready would otherwise be read in one poll and
        // keep the other connections and requests waiting (J04).
        tokio::task::yield_now().await;
    }
    // Frees the turn of the queue before the result is built.
    drop(stream);
    let Some(answer) = done else {
        return ToolResult::error(
            &kind_name(ErrorKind::Generator),
            "the answer ended without a final answer",
            None,
        );
    };
    let language = match kb.store().settings().await {
        Ok(settings) => settings.ui_language,
        Err(error) => return ToolResult::of(&error),
    };
    let (outcome, error) = match &answer.outcome {
        AnswerOutcome::Complete => ("complete", None),
        AnswerOutcome::Cancelled => (
            "cancelled",
            Some((
                kind_name(ErrorKind::Cancelled),
                Error::Cancelled.to_string(),
            )),
        ),
        AnswerOutcome::Failed { kind, message } => {
            ("failed", Some((kind_name(*kind), message.clone())))
        }
    };
    let citations: Vec<Value> = answer
        .citations
        .iter()
        .map(|citation| {
            let mut item = passage(&citation.chunk, language);
            item.insert("number".into(), json!(citation.number));
            Value::Object(item)
        })
        .collect();
    let level = serde_json::to_value(answer.level).unwrap_or(json!("fast"));
    let mut structured = Map::new();
    structured.insert("answer".into(), json!(answer.text));
    structured.insert("no_sources".into(), json!(answer.no_sources));
    structured.insert("level".into(), level);
    structured.insert("outcome".into(), json!(outcome));
    structured.insert("citations".into(), Value::Array(citations));
    let links = resource_links(answer.citations.iter().map(|c| &c.chunk));
    let mut result = match error {
        None => {
            let mut text = answer.text.clone();
            if !answer.citations.is_empty() {
                text.push_str(match language {
                    UiLanguage::German => "\n\nQuellen:",
                    UiLanguage::English => "\n\nSources:",
                });
                for citation in &answer.citations {
                    let provenance = &citation.chunk.provenance;
                    text.push('\n');
                    text.push_str(&source_line(
                        &citation.number.to_string(),
                        &provenance.source.name,
                        &location(&provenance.anchors, language),
                        &provenance.heading_path,
                    ));
                }
            }
            ToolResult::success(text, structured)
        }
        Some((kind, message)) => {
            // The text of a failed answer carries only the error; the partial answer and
            // its citations are in the structured content (F-J10, J31).
            structured.insert("error".into(), json!({"kind": kind, "message": message}));
            ToolResult {
                content: vec![text_content(format!("{kind}: {message}"))],
                structured: Value::Object(structured),
                is_error: true,
            }
        }
    };
    result.content.extend(links);
    result
}

fn status_json(status: &DocumentStatus) -> Value {
    match status {
        DocumentStatus::Indexed { chunks } => json!({"type": "indexed", "chunks": chunks}),
        DocumentStatus::Queued => json!({"type": "queued"}),
        DocumentStatus::Failed { kind, .. } => json!({"type": "failed", "kind": kind_name(*kind)}),
    }
}

fn status_word(status: &DocumentStatus) -> &'static str {
    match status {
        DocumentStatus::Indexed { .. } => "indexed",
        DocumentStatus::Queued => "queued",
        DocumentStatus::Failed { .. } => "failed",
    }
}

fn format_name(format: &kb_core::DocumentFormat) -> Value {
    serde_json::to_value(format).unwrap_or(Value::Null)
}

/// Where `get_document` starts.
#[derive(Debug)]
enum Start {
    Element(usize),
    Page(u32),
    Slide(u32),
    Sheet(String),
}

/// Valid arguments of `get_document`.
#[derive(Debug)]
pub(crate) struct GetDocumentArgs {
    id: DocumentId,
    start: Start,
    max_chars: usize,
}

/// Checks the arguments of `get_document` (F-J5) as far as they do not depend on the
/// document.
pub(crate) fn get_document_args(args: &Map<String, Value>) -> Result<GetDocumentArgs, ToolResult> {
    let check = || -> Result<GetDocumentArgs, &'static str> {
        only_fields(
            args,
            &[
                "document_id",
                "start_element",
                "page",
                "slide",
                "sheet",
                "max_chars",
            ],
        )?;
        let id = match args.get("document_id") {
            Some(Value::String(id)) => DocumentId::new(id.clone()),
            _ => return Err("document_id must be a text"),
        };
        let starts = ["start_element", "page", "slide", "sheet"]
            .iter()
            .filter(|f| args.contains_key(**f))
            .count();
        if starts > 1 {
            return Err("give at most one of start_element, page, slide and sheet");
        }
        let positive = |field, message| {
            integer(args, field, 1, i64::from(u32::MAX), message)
                .map(|n| n.map(|n| u32::try_from(n).unwrap_or(u32::MAX)))
        };
        let start = if let Some(n) = integer(
            args,
            "start_element",
            0,
            i64::MAX,
            "start_element must be an integer from 0",
        )? {
            Start::Element(usize::try_from(n).unwrap_or(usize::MAX))
        } else if let Some(page) = positive("page", "page must be an integer from 1")? {
            Start::Page(page)
        } else if let Some(slide) = positive("slide", "slide must be an integer from 1")? {
            Start::Slide(slide)
        } else if let Some(sheet) = args.get("sheet") {
            Start::Sheet(sheet.as_str().ok_or("sheet must be a text")?.to_owned())
        } else {
            Start::Element(0)
        };
        let max_chars = integer(
            args,
            "max_chars",
            MAX_CHARS_MIN,
            MAX_CHARS_MAX,
            "max_chars must be an integer from 1000 to 100000",
        )?
        .unwrap_or(MAX_CHARS_DEFAULT);
        Ok(GetDocumentArgs {
            id,
            start,
            max_chars: usize::try_from(max_chars).unwrap_or(20_000),
        })
    };
    check().map_err(ToolResult::invalid)
}

/// The record and stored content of a document, or why there is none.
enum Lookup {
    Found(Box<DocumentRecord>, Box<kb_core::Document>),
    Unknown,
    NoContent(&'static str),
}

async fn lookup(kb: &KnowledgeBase, id: &DocumentId) -> Result<Lookup, Error> {
    let Some(record) = kb.document(id).await? else {
        return Ok(Lookup::Unknown);
    };
    match kb.document_content(id).await? {
        Some(document) => Ok(Lookup::Found(Box::new(record), Box::new(document))),
        None => Ok(Lookup::NoContent(status_word(&record.status))),
    }
}

/// Frees a large value on the blocking pool of the runtime: dropping 100,000 library
/// records or document elements at once holds the executor for tens of milliseconds
/// (J04).
fn free_later<T: Send + 'static>(value: T) {
    drop(tokio::task::spawn_blocking(move || drop(value)));
}

/// `get_document` (F-J5).
pub(crate) async fn get_document(kb: KnowledgeBase, args: GetDocumentArgs) -> ToolResult {
    let (record, document) = match lookup(&kb, &args.id).await {
        Err(error) => return ToolResult::of(&error),
        Ok(Lookup::Unknown) => {
            return ToolResult::error("not_found", "the document does not exist", None);
        }
        Ok(Lookup::NoContent(status)) => {
            return ToolResult::error(
                "not_found",
                &format!("the document has no stored content (status {status})"),
                None,
            );
        }
        Ok(Lookup::Found(record, document)) => (record, document),
    };
    use kb_core::{Anchor, DocumentFormat};
    let format = document.format;
    let total = document.elements.len();
    let first_anchor = |i: usize| document.elements[i].anchors.first();
    let start = match &args.start {
        Start::Element(n) => {
            if *n >= total && !(total == 0 && *n == 0) {
                return ToolResult::invalid("start_element lies behind the last element");
            }
            *n
        }
        Start::Page(page) => {
            if !matches!(format, DocumentFormat::Pdf | DocumentFormat::Image) {
                return ToolResult::invalid("page applies only to PDF documents and images");
            }
            match (0..total).find(
                |&i| matches!(first_anchor(i), Some(Anchor::Page { page: p, .. }) if p == page),
            ) {
                Some(i) => i,
                None => return ToolResult::invalid("no element starts on this page"),
            }
        }
        Start::Slide(slide) => {
            if format != DocumentFormat::Pptx {
                return ToolResult::invalid("slide applies only to PPTX documents");
            }
            match (0..total).find(
                |&i| matches!(first_anchor(i), Some(Anchor::Slide { slide: s, .. }) if s == slide),
            ) {
                Some(i) => i,
                None => return ToolResult::invalid("no element starts on this slide"),
            }
        }
        Start::Sheet(sheet) => {
            if format != DocumentFormat::Xlsx {
                return ToolResult::invalid("sheet applies only to XLSX documents");
            }
            match (0..total).find(
                |&i| matches!(first_anchor(i), Some(Anchor::Sheet { sheet: s, .. }) if s == sheet),
            ) {
                Some(i) => i,
                None => return ToolResult::invalid("no element starts on this sheet"),
            }
        }
    };
    let section = render::section(&document, start, args.max_chars);
    let mut text = section.text.clone();
    if let Some(next) = section.next {
        text.push_str(&format!(
            "\n\n<!-- continue with get_document, start_element {next} -->"
        ));
    }
    let id = args.id.as_str();
    let mut structured = Map::new();
    structured.insert("document_id".into(), json!(id));
    structured.insert("resource_uri".into(), json!(document_uri(id)));
    structured.insert("file_name".into(), json!(document.source.name));
    structured.insert("format".into(), format_name(&format));
    structured.insert("title".into(), json!(document.title));
    structured.insert("language".into(), json!(document.language));
    structured.insert("status".into(), status_json(&record.status));
    structured.insert(
        "outdated".into(),
        json!(record.status == DocumentStatus::Queued),
    );
    structured.insert("elements_total".into(), json!(total));
    structured.insert("start_element".into(), json!(start));
    structured.insert("next_element".into(), json!(section.next));
    structured.insert("text".into(), json!(section.text));
    free_later(document);
    ToolResult::success(text, structured)
}

/// Valid arguments of `list_documents`.
#[derive(Debug)]
pub(crate) struct ListArgs {
    offset: usize,
    limit: usize,
}

/// Checks the arguments of `list_documents` (F-J6).
pub(crate) fn list_args(args: &Map<String, Value>) -> Result<ListArgs, ToolResult> {
    let check = || -> Result<ListArgs, &'static str> {
        only_fields(args, &["offset", "limit"])?;
        let offset = integer(
            args,
            "offset",
            0,
            i64::MAX,
            "offset must be an integer from 0",
        )?
        .unwrap_or(0);
        let limit = integer(
            args,
            "limit",
            1,
            LIST_LIMIT_MAX,
            "limit must be an integer from 1 to 1000",
        )?
        .unwrap_or(LIST_LIMIT_DEFAULT);
        Ok(ListArgs {
            offset: usize::try_from(offset).unwrap_or(usize::MAX),
            limit: usize::try_from(limit).unwrap_or(200),
        })
    };
    check().map_err(ToolResult::invalid)
}

/// `list_documents` (F-J6): all records in the order of the facade, without paths.
pub(crate) async fn list_documents(kb: KnowledgeBase, args: ListArgs) -> ToolResult {
    let records = match kb.documents().await {
        Ok(records) => records,
        Err(error) => return ToolResult::of(&error),
    };
    let total = records.len();
    let page: Vec<&DocumentRecord> = records.iter().skip(args.offset).take(args.limit).collect();
    let mut lines = Vec::with_capacity(page.len() + 1);
    if page.is_empty() {
        lines.push(format!("No documents in this range ({total} in total)."));
    } else {
        lines.push(format!(
            "Documents {} to {} of {total}:",
            args.offset + 1,
            args.offset + page.len()
        ));
    }
    let documents: Vec<Value> = page
        .iter()
        .map(|record| {
            let name = render::file_name(&record.path);
            lines.push(format!(
                "- {name} ({}), document_id {}",
                status_word(&record.status),
                record.id
            ));
            json!({
                "document_id": record.id.as_str(),
                "resource_uri": document_uri(record.id.as_str()),
                "file_name": name,
                "format": format_name(&record.format),
                "title": record.title,
                "status": status_json(&record.status),
            })
        })
        .collect();
    let mut structured = Map::new();
    structured.insert("total".into(), json!(total));
    structured.insert("offset".into(), json!(args.offset));
    structured.insert("documents".into(), Value::Array(documents));
    free_later(records);
    ToolResult::success(lines.join("\n"), structured)
}

/// A component error outside the tools: `-32603` with `data = {kind, message}`.
fn component_error(error: &Error) -> RpcError {
    let kind = kind_name(error.kind());
    let message = error.to_string();
    RpcError::new(code::INTERNAL_ERROR, format!("{kind}: {message}"))
        .with_data(json!({"kind": kind, "message": message}))
}

/// `busy` or `unavailable` outside the tools: `-32000` with `data = {kind, message}`.
pub(crate) fn own_error(kind: &str, message: &str) -> RpcError {
    RpcError::new(code::SERVER_ERROR, message).with_data(json!({"kind": kind, "message": message}))
}

fn not_found(era: Era, uri: &str) -> RpcError {
    let code = match era {
        Era::Legacy => code::RESOURCE_NOT_FOUND_LEGACY,
        Era::Modern => code::INVALID_PARAMS,
    };
    RpcError::new(code, "Resource not found").with_data(json!({"uri": uri}))
}

/// Checks the params of `resources/list` and returns the offset of the page.
pub(crate) fn resources_list_args(params: &Map<String, Value>) -> Result<usize, RpcError> {
    match params.get("cursor") {
        None | Some(Value::Null) => Ok(0),
        Some(Value::String(cursor)) => render::parse_cursor(cursor)
            .filter(|offset| *offset > 0 && offset % RESOURCE_PAGE == 0)
            .ok_or_else(|| RpcError::new(code::INVALID_PARAMS, "Invalid params: invalid cursor")),
        Some(_) => Err(RpcError::new(
            code::INVALID_PARAMS,
            "Invalid params: invalid cursor",
        )),
    }
}

/// `resources/list` (F-J16): the indexed documents, 200 per page.
pub(crate) async fn resources_list(
    kb: KnowledgeBase,
    offset: usize,
) -> Result<Map<String, Value>, RpcError> {
    let records = kb.documents().await.map_err(|e| component_error(&e))?;
    let indexed: Vec<&DocumentRecord> = records
        .iter()
        .filter(|r| matches!(r.status, DocumentStatus::Indexed { .. }))
        .collect();
    let resources: Vec<Value> = indexed
        .iter()
        .skip(offset)
        .take(RESOURCE_PAGE)
        .map(|record| {
            let name = render::file_name(&record.path);
            json!({
                "uri": document_uri(record.id.as_str()),
                "name": name,
                "title": record.title.clone().unwrap_or_else(|| name.clone()),
                "mimeType": MARKDOWN,
            })
        })
        .collect();
    let mut result = Map::new();
    result.insert("resources".into(), Value::Array(resources));
    if offset + RESOURCE_PAGE < indexed.len() {
        result.insert(
            "nextCursor".into(),
            json!(render::cursor(offset + RESOURCE_PAGE)),
        );
    }
    drop(indexed);
    free_later(records);
    Ok(result)
}

/// Checks the params of `resources/read` and returns the address and document id.
pub(crate) fn resources_read_args(
    params: &Map<String, Value>,
) -> Result<(String, DocumentId), RpcError> {
    let Some(Value::String(uri)) = params.get("uri") else {
        return Err(RpcError::new(
            code::INVALID_PARAMS,
            "Invalid params: uri must be a text",
        ));
    };
    let id = render::parse_document_uri(uri).ok_or_else(|| {
        RpcError::new(
            code::INVALID_PARAMS,
            "Invalid params: the uri is no document address ragoxide://document/{id}",
        )
    })?;
    Ok((uri.clone(), DocumentId::new(id)))
}

/// `resources/read` (F-J16): the whole text of a document, cut after 1,000,000
/// characters.
pub(crate) async fn resources_read(
    kb: KnowledgeBase,
    era: Era,
    uri: String,
    id: DocumentId,
) -> Result<Map<String, Value>, RpcError> {
    let document = match lookup(&kb, &id).await.map_err(|e| component_error(&e))? {
        Lookup::Found(_, document) => document,
        Lookup::Unknown | Lookup::NoContent(_) => return Err(not_found(era, &uri)),
    };
    let section = render::section(&document, 0, RESOURCE_MAX_CHARS);
    free_later(document);
    let mut text = section.text;
    if let Some(next) = section.next {
        text.push_str(&format!(
            "\n\n<!-- truncated: continue with get_document, start_element {next} -->"
        ));
    }
    let mut result = Map::new();
    result.insert(
        "contents".into(),
        json!([{"uri": uri, "mimeType": MARKDOWN, "text": text}]),
    );
    Ok(result)
}
