//! The question catalogue (`questions.toml`) and the corpus manifest (`manifest.toml`).
//!
//! Read and checked before a run (F-N7, step 1): the schema version, every field of a
//! question and of its entries (an unknown field is an error), the documents of the
//! entries against the manifest, the anchor against the format of the document, and the
//! corpus files against their SHA-256 in the manifest. Every error names the file, the
//! question or document and the field.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::path::Path;

use serde::Deserialize;

use crate::matching::{ExpectedAnchor, Location, fold, parse_a1};

/// The only `schema_version` of catalogue and manifest this program reads.
pub const SCHEMA_VERSION: u32 = 1;

/// An error in the catalogue, the manifest or the corpus files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogError {
    /// File the error is in (its name, never a full path).
    pub file: String,
    /// What is wrong, naming the question or document and the field.
    pub message: String,
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

impl std::error::Error for CatalogError {}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Format of a corpus document, from the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `pdf`.
    Pdf,
    /// `jpeg`, `png`, `tiff`: raster images, anchored by page like PDF.
    Image,
    /// `docx`.
    Docx,
    /// `pptx`.
    Pptx,
    /// `xlsx`.
    Xlsx,
    /// `html`.
    Html,
    /// `markdown`.
    Markdown,
}

impl Format {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "pdf" => Self::Pdf,
            "jpeg" | "png" | "tiff" => Self::Image,
            "docx" => Self::Docx,
            "pptx" => Self::Pptx,
            "xlsx" => Self::Xlsx,
            "html" => Self::Html,
            "markdown" => Self::Markdown,
            _ => return None,
        })
    }
}

/// One document of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestDocument {
    /// Its id: the file name without extension.
    pub id: String,
    /// File name in the documents folder.
    pub file: String,
    /// Format.
    pub format: Format,
    /// SHA-256 of the file, lowercase hex.
    pub sha256: String,
}

/// The corpus manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Documents in file order.
    pub documents: Vec<ManifestDocument>,
    /// SHA-256 of the manifest file.
    pub sha256: String,
}

impl Manifest {
    /// The document with `id`.
    pub fn document(&self, id: &str) -> Option<&ManifestDocument> {
        self.documents.iter().find(|d| d.id == id)
    }
}

#[derive(Deserialize)]
struct RawManifest {
    schema_version: u32,
    documents: Vec<RawManifestDocument>,
}

/// Fields the measurement needs; the manifest has more, which are not read here.
#[derive(Deserialize)]
struct RawManifestDocument {
    id: String,
    file: String,
    format: String,
    sha256: String,
}

/// Reads and checks the manifest text; `name` is the file name for messages.
pub fn parse_manifest(text: &str, name: &str) -> Result<Manifest, CatalogError> {
    let error = |message: String| CatalogError {
        file: name.to_owned(),
        message,
    };
    let table: toml::Table = toml::from_str(text).map_err(|e| error(e.to_string()))?;
    match table
        .get("schema_version")
        .and_then(toml::Value::as_integer)
    {
        Some(v) if v == i64::from(SCHEMA_VERSION) => {}
        Some(v) => {
            return Err(error(format!(
                "schema_version {v} is not supported (this program reads {SCHEMA_VERSION})"
            )));
        }
        None => return Err(error("schema_version is missing".into())),
    }
    let raw: RawManifest = toml::Value::Table(table)
        .try_into()
        .map_err(|e: toml::de::Error| error(e.to_string()))?;
    debug_assert_eq!(raw.schema_version, SCHEMA_VERSION);
    let mut ids = HashSet::new();
    let mut documents = Vec::with_capacity(raw.documents.len());
    for doc in raw.documents {
        let format = Format::parse(&doc.format).ok_or_else(|| {
            error(format!(
                "document {}: field `format`: unknown format {:?}",
                doc.id, doc.format
            ))
        })?;
        if !ids.insert(doc.id.clone()) {
            return Err(error(format!("document {}: field `id`: duplicate", doc.id)));
        }
        let stem = Path::new(&doc.file)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if stem != doc.id {
            return Err(error(format!(
                "document {}: field `file`: {:?} does not have the id as its name",
                doc.id, doc.file
            )));
        }
        if doc.sha256.len() != 64 || !doc.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(error(format!(
                "document {}: field `sha256`: not 64 hex digits",
                doc.id
            )));
        }
        documents.push(ManifestDocument {
            id: doc.id,
            file: doc.file,
            format,
            sha256: doc.sha256.to_ascii_lowercase(),
        });
    }
    Ok(Manifest {
        documents,
        sha256: kb_core::content_hash(text.as_bytes()).unwrap_or_default(),
    })
}

/// Reads and checks the manifest file.
pub fn load_manifest(path: &Path) -> Result<Manifest, CatalogError> {
    let name = file_name(path);
    let text = std::fs::read_to_string(path).map_err(|e| CatalogError {
        file: name.clone(),
        message: format!("cannot read: {e}"),
    })?;
    parse_manifest(&text, &name)
}

/// Kind of a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// `fact`.
    Fact,
    /// `table_value`.
    TableValue,
    /// `multi_part`.
    MultiPart,
    /// `unanswerable`.
    Unanswerable,
}

impl Kind {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "fact" => Self::Fact,
            "table_value" => Self::TableValue,
            "multi_part" => Self::MultiPart,
            "unanswerable" => Self::Unanswerable,
            _ => return None,
        })
    }

    /// The name used in the catalogue.
    pub fn name(self) -> &'static str {
        match self {
            Self::Fact => "fact",
            Self::TableValue => "table_value",
            Self::MultiPart => "multi_part",
            Self::Unanswerable => "unanswerable",
        }
    }
}

/// One evidence entry: a location that answers a part of the question.
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    /// Part of the answer, from 1; entries of the same part are alternatives.
    pub part: u32,
    /// Where.
    pub location: Location,
    /// `true` for the same passage in the other-language edition.
    pub parallel: bool,
}

/// A question of the catalogue.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    /// `id`, such as `de-01`.
    pub id: String,
    /// `language`.
    pub language: String,
    /// `question`, the text that is searched and asked.
    pub text: String,
    /// `answerable`.
    pub answerable: bool,
    /// `kind`.
    pub kind: Kind,
    /// `features`.
    pub features: Vec<String>,
    /// Evidence entries (answerable questions).
    pub evidence: Vec<Evidence>,
    /// Near-miss locations (unanswerable questions).
    pub near_misses: Vec<Location>,
    /// SHA-256 of the question's table in canonical JSON, to compare runs over different
    /// catalogues.
    pub content_sha256: String,
}

impl Question {
    /// The parts, ascending, each once.
    pub fn parts(&self) -> Vec<u32> {
        self.evidence
            .iter()
            .map(|e| e.part)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// The documents of the evidence entries, each once.
    pub fn evidence_documents(&self) -> BTreeSet<&str> {
        self.evidence
            .iter()
            .map(|e| e.location.document.as_str())
            .collect()
    }
}

/// The question catalogue.
#[derive(Debug, Clone, PartialEq)]
pub struct Catalog {
    /// Questions in file order.
    pub questions: Vec<Question>,
    /// SHA-256 of the catalogue file.
    pub sha256: String,
}

impl Catalog {
    /// Number of answerable questions.
    pub fn answerable(&self) -> usize {
        self.questions.iter().filter(|q| q.answerable).count()
    }

    /// Number of evidence entries.
    pub fn evidence_entries(&self) -> usize {
        self.questions.iter().map(|q| q.evidence.len()).sum()
    }

    /// Number of near-miss entries.
    pub fn near_miss_entries(&self) -> usize {
        self.questions.iter().map(|q| q.near_misses.len()).sum()
    }
}

const QUESTION_FIELDS: &[&str] = &[
    "id",
    "language",
    "question",
    "answerable",
    "kind",
    "features",
    "answer",
    "shared_terms",
    "term_variants",
    "notes",
    "evidence",
    "near_miss",
];
const EVIDENCE_FIELDS: &[&str] = &[
    "part",
    "document",
    "page",
    "slide",
    "sheet",
    "cells",
    "heading_path",
    "quote",
    "parallel",
    "in_notes",
];
const NEAR_MISS_FIELDS: &[&str] = &[
    "document",
    "page",
    "slide",
    "sheet",
    "cells",
    "heading_path",
    "quote",
    "in_notes",
    "reason",
];
const ANCHOR_FIELDS: &[&str] = &["page", "slide", "sheet", "cells", "heading_path"];

/// SHA-256 of `bytes` as lowercase hex, like [`kb_core::content_hash`].
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    let digest = sha2::Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Canonical JSON of a TOML table: object keys sorted, so the hash does not depend on how
/// the TOML library orders tables.
fn canonical_table(table: &toml::Table) -> String {
    let mut keys: Vec<&String> = table.keys().collect();
    keys.sort();
    let items: Vec<String> = keys
        .into_iter()
        .map(|k| {
            format!(
                "{}:{}",
                serde_json::Value::String(k.clone()),
                canonical_json(&table[k])
            )
        })
        .collect();
    format!("{{{}}}", items.join(","))
}

/// Canonical JSON of a TOML value (see [`canonical_table`]).
fn canonical_json(value: &toml::Value) -> String {
    match value {
        toml::Value::Table(table) => canonical_table(table),
        toml::Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(canonical_json)
                .collect::<Vec<_>>()
                .join(",")
        ),
        toml::Value::String(s) => serde_json::Value::String(s.clone()).to_string(),
        toml::Value::Integer(i) => i.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Datetime(d) => serde_json::Value::String(d.to_string()).to_string(),
    }
}

/// Reads and checks the catalogue text against `manifest`; `name` is the file name for
/// messages.
pub fn parse_catalog(text: &str, name: &str, manifest: &Manifest) -> Result<Catalog, CatalogError> {
    let error = |message: String| CatalogError {
        file: name.to_owned(),
        message,
    };
    let table: toml::Table = toml::from_str(text).map_err(|e| error(e.to_string()))?;
    match table
        .get("schema_version")
        .and_then(toml::Value::as_integer)
    {
        Some(v) if v == i64::from(SCHEMA_VERSION) => {}
        Some(v) => {
            return Err(error(format!(
                "schema_version {v} is not supported (this program reads {SCHEMA_VERSION})"
            )));
        }
        None => return Err(error("schema_version is missing".into())),
    }
    for key in table.keys() {
        if key != "schema_version" && key != "questions" {
            return Err(error(format!("unknown field `{key}`")));
        }
    }
    let raw_questions = match table.get("questions") {
        Some(toml::Value::Array(items)) => items.as_slice(),
        Some(_) => return Err(error("field `questions` must be an array of tables".into())),
        None => &[],
    };
    let mut ids = HashSet::new();
    let mut questions = Vec::with_capacity(raw_questions.len());
    for (index, value) in raw_questions.iter().enumerate() {
        let Some(question_table) = value.as_table() else {
            return Err(error(format!("question #{}: not a table", index + 1)));
        };
        let label = question_table
            .get("id")
            .and_then(toml::Value::as_str)
            .map_or_else(
                || format!("question #{}", index + 1),
                |id| format!("question {id}"),
            );
        let question = parse_question(question_table, &label, manifest).map_err(error)?;
        if !ids.insert(question.id.clone()) {
            return Err(error(format!("{label}: field `id`: duplicate")));
        }
        questions.push(question);
    }
    Ok(Catalog {
        questions,
        sha256: kb_core::content_hash(text.as_bytes()).unwrap_or_default(),
    })
}

/// Reads and checks the catalogue file against `manifest`.
pub fn load_catalog(path: &Path, manifest: &Manifest) -> Result<Catalog, CatalogError> {
    let name = file_name(path);
    let text = std::fs::read_to_string(path).map_err(|e| CatalogError {
        file: name.clone(),
        message: format!("cannot read: {e}"),
    })?;
    parse_catalog(&text, &name, manifest)
}

/// Typed access to the fields of one table, with messages naming the place and the field.
struct Fields<'t> {
    table: &'t toml::Table,
    where_: &'t str,
}

impl<'t> Fields<'t> {
    fn error(&self, field: &str, what: &str) -> String {
        format!("{}: field `{field}`: {what}", self.where_)
    }

    fn check_keys(&self, allowed: &[&str]) -> Result<(), String> {
        match self.table.keys().find(|k| !allowed.contains(&k.as_str())) {
            Some(key) => Err(format!("{}: unknown field `{key}`", self.where_)),
            None => Ok(()),
        }
    }

    fn opt_str(&self, field: &str) -> Result<Option<&'t str>, String> {
        match self.table.get(field) {
            None => Ok(None),
            Some(v) => v
                .as_str()
                .map(Some)
                .ok_or_else(|| self.error(field, "expected a string")),
        }
    }

    fn str(&self, field: &str) -> Result<&'t str, String> {
        self.opt_str(field)?
            .ok_or_else(|| self.error(field, "missing"))
    }

    fn opt_bool(&self, field: &str) -> Result<Option<bool>, String> {
        match self.table.get(field) {
            None => Ok(None),
            Some(v) => v
                .as_bool()
                .map(Some)
                .ok_or_else(|| self.error(field, "expected true or false")),
        }
    }

    fn opt_u32(&self, field: &str) -> Result<Option<u32>, String> {
        match self.table.get(field) {
            None => Ok(None),
            Some(v) => v
                .as_integer()
                .and_then(|i| u32::try_from(i).ok())
                .map(Some)
                .ok_or_else(|| self.error(field, "expected a whole number from 0")),
        }
    }

    fn strings(&self, field: &str) -> Result<Vec<&'t str>, String> {
        match self.table.get(field) {
            None => Err(self.error(field, "missing")),
            Some(toml::Value::Array(items)) => items
                .iter()
                .map(|i| {
                    i.as_str()
                        .ok_or_else(|| self.error(field, "expected strings"))
                })
                .collect(),
            Some(_) => Err(self.error(field, "expected a list of strings")),
        }
    }

    fn tables(&self, field: &str) -> Result<Vec<&'t toml::Table>, String> {
        match self.table.get(field) {
            None => Ok(Vec::new()),
            Some(toml::Value::Array(items)) => items
                .iter()
                .map(|i| {
                    i.as_table()
                        .ok_or_else(|| self.error(field, "expected an array of tables"))
                })
                .collect(),
            Some(_) => Err(self.error(field, "expected an array of tables")),
        }
    }
}

fn parse_question(
    table: &toml::Table,
    label: &str,
    manifest: &Manifest,
) -> Result<Question, String> {
    let f = Fields {
        table,
        where_: label,
    };
    f.check_keys(QUESTION_FIELDS)?;
    let id = f.str("id")?;
    let language = f.str("language")?;
    let text = f.str("question")?;
    let answerable = f
        .opt_bool("answerable")?
        .ok_or_else(|| f.error("answerable", "missing"))?;
    let kind_text = f.str("kind")?;
    let features = f.strings("features")?;
    f.str("answer")?;
    f.strings("shared_terms")?;
    f.strings("term_variants")?;
    f.opt_str("notes")?;
    if language != "de" && language != "en" {
        return Err(f.error("language", &format!("{language:?} is not de or en")));
    }
    let kind = Kind::parse(kind_text)
        .ok_or_else(|| f.error("kind", &format!("unknown kind {kind_text:?}")))?;
    if (kind == Kind::Unanswerable) == answerable {
        return Err(f.error("answerable", "must be false exactly for kind unanswerable"));
    }
    let mut evidence = Vec::new();
    for (i, entry) in f.tables("evidence")?.into_iter().enumerate() {
        let where_ = format!("{label}, evidence {}", i + 1);
        let e = Fields {
            table: entry,
            where_: &where_,
        };
        e.check_keys(EVIDENCE_FIELDS)?;
        let part = e
            .opt_u32("part")?
            .filter(|p| *p >= 1)
            .ok_or_else(|| e.error("part", "missing or below 1"))?;
        let parallel = e.opt_bool("parallel")?;
        if parallel == Some(false) {
            return Err(e.error("parallel", "must be true when present"));
        }
        evidence.push(Evidence {
            part,
            location: parse_entry(&e, manifest)?,
            parallel: parallel == Some(true),
        });
    }
    let mut near_misses = Vec::new();
    for (i, entry) in f.tables("near_miss")?.into_iter().enumerate() {
        let where_ = format!("{label}, near_miss {}", i + 1);
        let e = Fields {
            table: entry,
            where_: &where_,
        };
        e.check_keys(NEAR_MISS_FIELDS)?;
        e.str("reason")?;
        near_misses.push(parse_entry(&e, manifest)?);
    }
    if answerable && evidence.is_empty() {
        return Err(f.error("evidence", "an answerable question needs evidence"));
    }
    if !answerable && !evidence.is_empty() {
        return Err(f.error("evidence", "an unanswerable question has no evidence"));
    }
    Ok(Question {
        id: id.to_owned(),
        language: language.to_owned(),
        text: text.to_owned(),
        answerable,
        kind,
        features: features.into_iter().map(str::to_owned).collect(),
        evidence,
        near_misses,
        content_sha256: sha256_hex(canonical_table(table).as_bytes()),
    })
}

fn parse_entry(e: &Fields<'_>, manifest: &Manifest) -> Result<Location, String> {
    let name = e.str("document")?;
    e.str("quote")?;
    let document = manifest
        .document(name)
        .ok_or_else(|| e.error("document", &format!("{name:?} is not in the manifest")))?;
    let in_notes = e.opt_bool("in_notes")?;
    if in_notes == Some(false) {
        return Err(e.error("in_notes", "must be true when present"));
    }
    if in_notes.is_some() && document.format != Format::Pptx {
        return Err(e.error(
            "in_notes",
            &format!("only for pptx, {} is {:?}", document.id, document.format),
        ));
    }
    let present: Vec<&str> = ANCHOR_FIELDS
        .iter()
        .copied()
        .filter(|f| e.table.contains_key(*f))
        .collect();
    let expected: &[&str] = match document.format {
        Format::Pdf | Format::Image => &["page"],
        Format::Pptx => &["slide"],
        Format::Xlsx => &["sheet", "cells"],
        Format::Docx | Format::Html | Format::Markdown => &["heading_path"],
    };
    if present != expected {
        return Err(format!(
            "{}: anchor fields {present:?} do not fit format {:?} of {}; expected {expected:?}",
            e.where_, document.format, document.id
        ));
    }
    let anchor = match document.format {
        Format::Pdf | Format::Image => ExpectedAnchor::Page(
            e.opt_u32("page")?
                .filter(|p| *p >= 1)
                .ok_or_else(|| e.error("page", "must be a page number from 1"))?,
        ),
        Format::Pptx => ExpectedAnchor::Slide {
            slide: e
                .opt_u32("slide")?
                .filter(|s| *s >= 1)
                .ok_or_else(|| e.error("slide", "must be a slide number from 1"))?,
            in_notes: in_notes == Some(true),
        },
        Format::Xlsx => {
            let sheet = e.str("sheet")?;
            if sheet.is_empty() {
                return Err(e.error("sheet", "empty"));
            }
            let range = parse_a1(e.str("cells")?).map_err(|m| e.error("cells", &m))?;
            ExpectedAnchor::Cells {
                sheet: crate::matching::normalize_nfc(sheet),
                range,
            }
        }
        Format::Docx | Format::Html | Format::Markdown => {
            let folded: Vec<String> = e.strings("heading_path")?.iter().map(|h| fold(h)).collect();
            if folded.is_empty() || folded.iter().any(String::is_empty) {
                return Err(e.error(
                    "heading_path",
                    "must be a non-empty list of non-empty headings",
                ));
            }
            ExpectedAnchor::Headings(folded)
        }
    };
    Ok(Location {
        document: document.id.clone(),
        anchor,
    })
}

/// Result of checking one corpus file against the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCheck {
    /// Manifest id.
    pub id: String,
    /// The SHA-256 of the file equals the manifest.
    pub ok: bool,
}

/// Checks every manifest document in `documents_dir` against its SHA-256. Fails on the
/// first missing or different file; returns the checks otherwise.
pub fn check_corpus(
    documents_dir: &Path,
    manifest: &Manifest,
) -> Result<Vec<FileCheck>, CatalogError> {
    let mut checks = Vec::with_capacity(manifest.documents.len());
    for document in &manifest.documents {
        let error = |message: String| CatalogError {
            file: document.file.clone(),
            message,
        };
        let file = std::fs::File::open(documents_dir.join(&document.file)).map_err(|e| {
            error(format!(
                "document {}: cannot read the file: {e}",
                document.id
            ))
        })?;
        let hash = kb_core::content_hash(std::io::BufReader::new(file)).map_err(|e| {
            error(format!(
                "document {}: cannot read the file: {e}",
                document.id
            ))
        })?;
        if hash != document.sha256 {
            return Err(error(format!(
                "document {}: field `sha256`: the file has {hash}, the manifest says {}",
                document.id, document.sha256
            )));
        }
        checks.push(FileCheck {
            id: document.id.clone(),
            ok: true,
        });
    }
    Ok(checks)
}

/// Counts of the catalogue for the log line of a run.
pub fn describe(catalog: &Catalog) -> String {
    let mut languages: BTreeMap<&str, usize> = BTreeMap::new();
    for q in &catalog.questions {
        *languages.entry(q.language.as_str()).or_default() += 1;
    }
    format!(
        "{} questions ({}), {} answerable, {} evidence entries, {} near misses",
        catalog.questions.len(),
        languages
            .iter()
            .map(|(l, n)| format!("{l} {n}"))
            .collect::<Vec<_>>()
            .join(", "),
        catalog.answerable(),
        catalog.evidence_entries(),
        catalog.near_miss_entries()
    )
}
