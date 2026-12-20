//! Measurement of the knowledge base against the question catalogue (package N).
//!
//! `kb-eval run` reads `corpus/questions.toml` and `corpus/manifest.toml`, checks the
//! corpus files, ingests `corpus/documents` into its own data folder, runs a search pass
//! per mode and, with `--answers`, an answer pass, matches hits and citations against
//! the catalogue (F-N8) and writes `run.json` and `summary.md` (ADR 0231).
//! `kb-eval compare` puts two runs side by side.
//!
//! Like `kb-cli`, the library wires nothing: [`run`] takes a [`Factory`] that builds a
//! [`KnowledgeBase`] for a data folder, a [`PipelineConfig`] and an optional model file
//! (ADR 0226, ADR 0233). Output goes to the writers of a [`Console`], cancellation comes
//! from a [`CancellationToken`], and [`run`] returns the exit code (see [`exit_code`]).
//! Blocking work (hashing the corpus, measuring the load, `git`) runs on threads of its
//! own; the library starts no runtime.

pub mod catalog;
pub mod compare;
pub mod fsutil;
pub mod matching;
pub mod metrics;
mod output;
pub mod passes;
pub mod report;
pub mod system;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand, ValueEnum};
use kb_core::{
    AnswerLevel, CancellationToken, Error, FileResult, FileStatus, IngestEvent, KnowledgeBase,
    PipelineConfig, Result, ScopeEvent, SearchMode, SyncMode, UiLanguage, async_trait,
};
use serde::{Deserialize, Serialize};

pub use output::Console;

use catalog::{Catalog, Manifest};
use fsutil::Scrubber;
use matching::{CorpusDocuments, TRACKED_CHANGES_DOCUMENT, TRACKED_CHANGES_STANDS_FOR};
use metrics::Times;
use output::{Output, OutputThread, StdoutState};
use passes::{Judge, kind_name, search_plan};
use report::{
    AnswerPass, AnswerRepeat, CallRecord, CorpusRecord, ErrorRecord, FileCheckRecord,
    IngestFileRecord, IngestRecord, ModelDescription, QuestionInfo, RESULT_SCHEMA_VERSION, RunInfo,
    RunResult, SearchPass, SystemInfo, Wiring,
};

/// Exit codes of the program (F-N4).
pub mod exit_code {
    /// Success.
    pub const SUCCESS: u8 = 0;
    /// The run could not start or ended with an error: the knowledge base could not be
    /// built, a file could not be written.
    pub const FAILURE: u8 = 1;
    /// Wrong usage: unknown option, invalid configuration, catalogue, manifest or corpus
    /// files that do not fit, a data folder with another ingest, an unknown result
    /// format in `compare`.
    pub const USAGE: u8 = 2;
    /// Done, but at least one question or corpus file failed.
    pub const PARTIAL: u8 = 3;
    /// Cancelled (Ctrl+C); the result is written and marked incomplete.
    pub const CANCELLED: u8 = 130;
}

/// File in the data folder that records which ingest it holds (F-N12).
pub const DATA_MARKER_FILE: &str = "kb-eval-data.json";

/// What `kb-eval run` asks its [`Factory`] for.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildRequest {
    /// The data folder, absolute. It exists; the factory may create files in it.
    pub data_dir: PathBuf,
    /// The configuration of this run or variant, already checked with `validate`.
    pub config: PipelineConfig,
    /// `--models` (or `models` of a variant): a model file other than the default
    /// (I-2), absolute.
    pub models: Option<PathBuf>,
    /// The corpus folder that will be ingested, absolute (the mock wiring of Phase 1
    /// registers its files, like `seeded_backend` in the app).
    pub corpus_documents: PathBuf,
    /// `--ui-language` of the run. A wiring whose store does not outlive the process
    /// (the mocks of Phase 1) sets it in every build, so that `run.json` holds what the
    /// store holds; a lasting store keeps the one set in the fresh data folder (F-N6).
    pub ui_language: UiLanguage,
}

/// A knowledge base built by a [`Factory`], with the description of its wiring.
#[derive(Clone)]
pub struct Built {
    /// The facade the passes use.
    pub knowledge_base: KnowledgeBase,
    /// Models, model file, hardware tier, reranker and build label (F-N12).
    pub wiring: Wiring,
}

/// Builds the knowledge base for a run (ADR 0226, ADR 0233). `Error::Config` ends the
/// run with exit code 2, `Error::Cancelled` with 130, every other error with 1.
#[async_trait]
pub trait Factory: Send + Sync {
    /// Builds a knowledge base for `request`; long steps end early with
    /// `Error::Cancelled` when `cancel` is cancelled.
    async fn build(&self, request: BuildRequest, cancel: CancellationToken) -> Result<Built>;
}

/// Everything a run gets from the program besides the arguments.
pub struct Environment {
    /// Output streams. Progress and diagnostics go to standard error; standard output
    /// carries only the text of `compare`.
    pub console: Console,
    /// The current directory; relative paths are resolved against it.
    pub current_dir: PathBuf,
    /// Cancelled on Ctrl+C.
    pub cancel: CancellationToken,
}

/// Command line.
#[derive(Debug, Parser)]
#[command(
    name = "kb-eval",
    version,
    about = "Measures hit rate and citation accuracy against the question catalogue."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Ingests the corpus, runs the search pass and optionally the answer pass, and
    /// writes run.json and summary.md.
    Run(Box<RunArgs>),
    /// Compares two results (run.json or the folders that hold it).
    Compare {
        /// The first run (A).
        a: PathBuf,
        /// The second run (B); differences are B minus A.
        b: PathBuf,
    },
}

#[derive(Debug, Args)]
struct RunArgs {
    /// Corpus folder with questions.toml, manifest.toml and documents.
    #[arg(long, default_value = "corpus", value_name = "FOLDER")]
    corpus: PathBuf,
    /// Question catalogue (default: questions.toml in the corpus folder).
    #[arg(long, value_name = "FILE")]
    catalog: Option<PathBuf>,
    /// Corpus manifest (default: manifest.toml in the corpus folder).
    #[arg(long, value_name = "FILE")]
    manifest: Option<PathBuf>,
    /// Folder of the corpus documents (default: documents in the corpus folder).
    #[arg(long, value_name = "FOLDER")]
    documents: Option<PathBuf>,
    /// Data folder of the measurement: new or empty, or one made by kb-eval with the
    /// same ingest. Never the data folder of the app.
    #[arg(long, value_name = "FOLDER")]
    data_dir: PathBuf,
    /// Folder for run.json and summary.md (outside the repository).
    #[arg(long, value_name = "FOLDER")]
    out: PathBuf,
    /// Ingests again into the data folder if it holds another ingest.
    #[arg(long)]
    reingest: bool,
    /// PipelineConfig as TOML; missing fields take their defaults.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Model file handed to the wiring instead of its default (I-2).
    #[arg(long, value_name = "FILE")]
    models: Option<PathBuf>,
    /// Several variants, one after another (ADR 0233).
    #[arg(long, value_name = "FILE")]
    plan: Option<PathBuf>,
    /// Search modes, each with a pass of its own.
    #[arg(long, value_enum, value_delimiter = ',', default_value = "hybrid")]
    modes: Vec<ModeArg>,
    /// Also runs the answer pass.
    #[arg(long)]
    answers: bool,
    /// Answer level of the answer pass.
    #[arg(long, value_enum, default_value_t = LevelArg::Fast)]
    level: LevelArg,
    /// Repeats of the answer pass (gate 3 runs with 3).
    #[arg(long, default_value_t = 1, requires = "answers",
        value_parser = clap::value_parser!(u32).range(1..=100))]
    repeat: u32,
    /// ui_language set once in a fresh data folder (language of the notice without
    /// sources).
    #[arg(long, value_enum, default_value_t = LanguageArg::De)]
    ui_language: LanguageArg,
    /// How long the processor load is measured before the run, milliseconds.
    #[arg(long, default_value_t = 1000, value_parser = clap::value_parser!(u64).range(200..=60_000))]
    load_window_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ModeArg {
    Hybrid,
    Vector,
    FullText,
}

impl From<ModeArg> for SearchMode {
    fn from(mode: ModeArg) -> Self {
        match mode {
            ModeArg::Hybrid => SearchMode::Hybrid,
            ModeArg::Vector => SearchMode::Vector,
            ModeArg::FullText => SearchMode::FullText,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum LevelArg {
    Fast,
    Balanced,
    Thorough,
}

impl From<LevelArg> for AnswerLevel {
    fn from(level: LevelArg) -> Self {
        match level {
            LevelArg::Fast => AnswerLevel::Fast,
            LevelArg::Balanced => AnswerLevel::Balanced,
            LevelArg::Thorough => AnswerLevel::Thorough,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum LanguageArg {
    De,
    En,
}

impl From<LanguageArg> for UiLanguage {
    fn from(language: LanguageArg) -> Self {
        match language {
            LanguageArg::De => UiLanguage::German,
            LanguageArg::En => UiLanguage::English,
        }
    }
}

/// Resolves a path given on the command line against `current_dir`.
pub fn absolute(current_dir: &Path, path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        current_dir.join(path)
    };
    std::path::absolute(&joined).unwrap_or(joined)
}

/// Runs `f` on a thread of its own and awaits its result, so that blocking work never
/// blocks the executor.
async fn on_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(f());
    });
    match receiver.await {
        Ok(value) => value,
        // The thread panicked; pass the panic on.
        Err(_) => panic!("helper thread ended without a result"),
    }
}

/// Runs the program with `args` (the first item is the program name) and returns the
/// exit code (see [`exit_code`]). Nothing is read from standard input.
pub async fn run<I, T>(args: I, environment: Environment, factory: &dyn Factory) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let Environment {
        mut console,
        current_dir,
        cancel,
    } = environment;
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) => {
            use clap::error::ErrorKind as ClapKind;
            if matches!(
                error.kind(),
                ClapKind::DisplayHelp | ClapKind::DisplayVersion
            ) {
                let _ = write!(console.stdout, "{error}");
                let _ = console.stdout.flush();
                return exit_code::SUCCESS;
            }
            let _ = write!(console.stderr, "{error}");
            let _ = console.stderr.flush();
            return exit_code::USAGE;
        }
    };
    let work = cancel.child_token();
    let (output, thread) = OutputThread::start(console, CancellationToken::new());
    let code = match &cli.command {
        Command::Run(args) => run_command(args, &current_dir, factory, &output, &work).await,
        Command::Compare { a, b } => compare_command(
            &absolute(&current_dir, a),
            &absolute(&current_dir, b),
            &output,
        ),
    };
    let stdout = thread.finish().await;
    if cancel.is_cancelled() {
        return exit_code::CANCELLED;
    }
    match stdout {
        StdoutState::ReaderClosed => exit_code::SUCCESS,
        StdoutState::Failed => exit_code::FAILURE,
        StdoutState::Written => code,
    }
}

fn compare_command(a: &Path, b: &Path, output: &Output) -> u8 {
    let load = |path: &Path| match compare::load(path) {
        Ok(result) => Ok(result),
        Err(compare::LoadError::Io(message)) => {
            output.err(format!("error: io: {message}\n"));
            Err(exit_code::FAILURE)
        }
        Err(compare::LoadError::Format(message)) => {
            output.err(format!("error: format: {message}\n"));
            Err(exit_code::USAGE)
        }
    };
    let (ra, rb) = match (load(a), load(b)) {
        (Ok(ra), Ok(rb)) => (ra, rb),
        (Err(code), _) | (_, Err(code)) => return code,
    };
    let text = compare::compare(&ra, &rb);
    for line in text.lines().filter(|l| l.starts_with("warning:")) {
        output.err(format!("{line}\n"));
    }
    output.out(text);
    exit_code::SUCCESS
}

/// One variant of a run: a configuration, a model file and a name (ADR 0233).
#[derive(Debug, Clone)]
struct Variant {
    name: Option<String>,
    config: PipelineConfig,
    models: Option<PathBuf>,
}

/// What an ingest depends on (F-N12): if it differs, the data folder is ingested again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct IngestKey {
    corpus: BTreeMap<String, String>,
    models: Vec<ModelDescription>,
    models_file_sha256: Option<String>,
    chunk_max_tokens: u32,
    ui_language: UiLanguage,
}

/// Content of [`DATA_MARKER_FILE`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Marker {
    schema_version: u32,
    complete: bool,
    key: Option<IngestKey>,
}

/// State of the data folder during a run.
enum DataState {
    /// Created or emptied by this run; nothing ingested yet.
    Fresh,
    /// Ingested by this run with `key`.
    Ingested {
        key: IngestKey,
        record: IngestRecord,
    },
    /// Made by an earlier run.
    Existing(Marker),
}

fn usage(output: &Output, category: &str, message: &str) -> u8 {
    output.err(format!("error: {category}: {message}\n"));
    exit_code::USAGE
}

fn read_text(path: &Path) -> std::result::Result<String, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {name}: {e}"))
}

/// The keys `PipelineConfig` knows.
fn config_keys() -> BTreeSet<String> {
    match serde_json::to_value(PipelineConfig::default()) {
        Ok(serde_json::Value::Object(map)) => map.keys().cloned().collect(),
        _ => BTreeSet::new(),
    }
}

/// A `PipelineConfig` from TOML tables, later ones overriding earlier ones; missing
/// fields take their defaults, unknown fields are an error, the result is validated.
fn config_from(tables: &[&toml::Table], what: &str) -> std::result::Result<PipelineConfig, String> {
    let known = config_keys();
    let mut merged = toml::Table::new();
    for table in tables {
        for (key, value) in *table {
            if !known.contains(key) {
                return Err(format!("{what}: unknown field `{key}`"));
            }
            merged.insert(key.clone(), value.clone());
        }
    }
    let parse = |table: toml::Table| -> std::result::Result<PipelineConfig, toml::de::Error> {
        toml::Value::Table(table).try_into()
    };
    let config = parse(merged.clone()).map_err(|e| {
        // Name the field: the error of the whole table does not.
        let field = merged.iter().find_map(|(key, value)| {
            let single = toml::Table::from_iter([(key.clone(), value.clone())]);
            parse(single)
                .err()
                .map(|e| format!("field `{key}`: {}", e.message()))
        });
        format!(
            "{what}: {}",
            field.unwrap_or_else(|| e.message().to_owned())
        )
    })?;
    config.validate().map_err(|e| format!("{what}: {e}"))?;
    Ok(config)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanFile {
    variants: Vec<PlanVariant>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanVariant {
    name: String,
    #[serde(default)]
    config: toml::Table,
    models: Option<PathBuf>,
}

/// The variants of the run: one without `--plan`, the plan's otherwise.
fn variants(args: &RunArgs, current_dir: &Path) -> std::result::Result<Vec<Variant>, String> {
    let base = match &args.config {
        Some(path) => {
            let text = read_text(&absolute(current_dir, path))?;
            toml::from_str::<toml::Table>(&text).map_err(|e| format!("--config: {e}"))?
        }
        None => toml::Table::new(),
    };
    let models = args.models.as_ref().map(|m| absolute(current_dir, m));
    let Some(plan_path) = &args.plan else {
        return Ok(vec![Variant {
            name: None,
            config: config_from(&[&base], "--config")?,
            models,
        }]);
    };
    let plan_path = absolute(current_dir, plan_path);
    let plan_dir = plan_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let text = read_text(&plan_path)?;
    let plan: PlanFile = toml::from_str(&text).map_err(|e| format!("--plan: {e}"))?;
    if plan.variants.is_empty() {
        return Err("--plan: no variants".into());
    }
    let mut names = BTreeSet::new();
    let mut out = Vec::new();
    for v in plan.variants {
        let valid = !v.name.is_empty()
            && v.name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && !v.name.starts_with('.');
        if !valid {
            return Err(format!(
                "--plan: variant name {:?} must be letters, digits, '-', '_' or '.'",
                v.name
            ));
        }
        if !names.insert(v.name.to_ascii_lowercase()) {
            return Err(format!("--plan: variant name {:?} appears twice", v.name));
        }
        out.push(Variant {
            config: config_from(&[&base, &v.config], &format!("--plan, variant {}", v.name))?,
            models: v
                .models
                .map(|m| absolute(&plan_dir, &m))
                .or_else(|| models.clone()),
            name: Some(v.name),
        });
    }
    Ok(out)
}

/// Paths and data shared by all variants of a run.
struct Context<'a> {
    args: &'a RunArgs,
    documents: PathBuf,
    data_dir: PathBuf,
    catalog: Catalog,
    manifest: Manifest,
    corpus: CorpusDocuments,
    scrubber: Scrubber,
    files: Vec<FileCheckRecord>,
    revision: system::Revision,
    system: SystemInfo,
    output: &'a Output,
    cancel: &'a CancellationToken,
}

async fn run_command(
    args: &RunArgs,
    current_dir: &Path,
    factory: &dyn Factory,
    output: &Output,
    cancel: &CancellationToken,
) -> u8 {
    let corpus_dir = absolute(current_dir, &args.corpus);
    let catalog_path = args.catalog.as_ref().map_or_else(
        || corpus_dir.join("questions.toml"),
        |p| absolute(current_dir, p),
    );
    let manifest_path = args.manifest.as_ref().map_or_else(
        || corpus_dir.join("manifest.toml"),
        |p| absolute(current_dir, p),
    );
    let documents = args.documents.as_ref().map_or_else(
        || corpus_dir.join("documents"),
        |p| absolute(current_dir, p),
    );
    let data_dir = absolute(current_dir, &args.data_dir);
    let out_dir = absolute(current_dir, &args.out);

    // (1) Configuration, catalogue, manifest and corpus files, before anything is built.
    let variants = match variants(args, current_dir) {
        Ok(v) => v,
        Err(message) => return usage(output, "config", &message),
    };
    let manifest = match catalog::load_manifest(&manifest_path) {
        Ok(m) => m,
        Err(e) => return usage(output, "catalog", &e.to_string()),
    };
    let catalog = match catalog::load_catalog(&catalog_path, &manifest) {
        Ok(c) => c,
        Err(e) => return usage(output, "catalog", &e.to_string()),
    };
    output.err(format!("catalogue: {}\n", catalog::describe(&catalog)));
    let window = Duration::from_millis(args.load_window_ms);
    let revision_dir = current_dir.to_path_buf();
    let probe_cancel = cancel.clone();
    let (system, revision) = on_thread(move || {
        (
            system::probe(window, &probe_cancel),
            system::revision(&revision_dir),
        )
    })
    .await;
    output.err(format!(
        "computer: {}, {} threads, load before the run {:.0} %\n",
        system.processor, system.threads, system.load_before_percent
    ));
    // After a cancel in the load window the corpus check is skipped.
    let files = if cancel.is_cancelled() {
        Vec::new()
    } else {
        let check_dir = documents.clone();
        let check_manifest = manifest.clone();
        match on_thread(move || catalog::check_corpus(&check_dir, &check_manifest)).await {
            Ok(checks) => checks
                .into_iter()
                .map(|c| FileCheckRecord {
                    id: c.id,
                    sha256_ok: c.ok,
                })
                .collect(),
            Err(e) => return usage(output, "corpus", &e.to_string()),
        }
    };

    let scrubber = Scrubber::new(&[
        (documents.clone(), "<documents>"),
        (corpus_dir.clone(), "<corpus>"),
        (data_dir.clone(), "<data>"),
        (out_dir.clone(), "<out>"),
        (current_dir.to_path_buf(), "<cwd>"),
        (std::env::temp_dir(), "<temp>"),
        (
            std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default(),
            "<home>",
        ),
    ]);
    let context = Context {
        args,
        corpus: CorpusDocuments::new(&documents, manifest.documents.iter().map(|d| d.id.as_str())),
        documents,
        data_dir,
        catalog,
        manifest,
        scrubber,
        files,
        revision,
        system,
        output,
        cancel,
    };

    // A cancel before the data folder (load window, corpus check) still leaves a result
    // marked incomplete, in the folder of the variant that would have run first: catalogue
    // and manifest are read by then, so the run data say what was there. A cancel while
    // reading configuration and catalogue leaves nothing, as there is nothing to describe.
    if cancel.is_cancelled() {
        let mut result = new_result(&context, &variants[0]);
        result.info.ended_utc = system::now_utc();
        result.error = Some(ErrorRecord {
            category: "cancelled".into(),
            message: "cancelled before the data folder was opened".into(),
        });
        if let Err(message) = write_result(&result_folder(&out_dir, &variants[0]), &result) {
            output.err(format!("error: io: {message}\n"));
            return exit_code::FAILURE;
        }
        output.err("cancelled; the result is marked incomplete\n");
        return exit_code::CANCELLED;
    }

    // (2) Data folder.
    let mut state = match open_data_dir(&context.data_dir) {
        Ok(state) => state,
        Err((code, message)) => {
            output.err(format!("error: data folder: {message}\n"));
            return code;
        }
    };

    let mut worst = exit_code::SUCCESS;
    for variant in &variants {
        let (result, code) = run_variant(&context, variant, factory, &mut state).await;
        if let Err(message) = write_result(&result_folder(&out_dir, variant), &result) {
            output.err(format!("error: io: {message}\n"));
            return exit_code::FAILURE;
        }
        output.err(format!(
            "result: {} ({})\n",
            variant.name.as_deref().unwrap_or("run"),
            if result.complete {
                "complete"
            } else {
                "incomplete"
            }
        ));
        worst = match (worst, code) {
            (_, exit_code::CANCELLED) => return exit_code::CANCELLED,
            (exit_code::SUCCESS, c) => c,
            (w, exit_code::SUCCESS) => w,
            (exit_code::PARTIAL, c) => c,
            (w, _) => w,
        };
        if matches!(code, exit_code::FAILURE | exit_code::USAGE) {
            return code;
        }
    }
    worst
}

/// The result folder of `variant`: `--out`, or `--out/<name>` with `--plan`.
fn result_folder(out_dir: &Path, variant: &Variant) -> PathBuf {
    match &variant.name {
        Some(name) => out_dir.join(name),
        None => out_dir.to_path_buf(),
    }
}

fn write_result(folder: &Path, result: &RunResult) -> std::result::Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("cannot create the result folder: {e}"))?;
    let mut json = serde_json::to_string_pretty(result).map_err(|e| e.to_string())?;
    json.push('\n');
    fsutil::write_atomic(&folder.join("run.json"), json.as_bytes())
        .map_err(|e| format!("cannot write run.json: {e}"))?;
    fsutil::write_atomic(
        &folder.join("summary.md"),
        report::summary(result).as_bytes(),
    )
    .map_err(|e| format!("cannot write summary.md: {e}"))
}

fn write_marker(data_dir: &Path, marker: &Marker) -> std::result::Result<(), String> {
    let mut json = serde_json::to_string_pretty(marker).map_err(|e| e.to_string())?;
    json.push('\n');
    fsutil::write_atomic(&data_dir.join(DATA_MARKER_FILE), json.as_bytes())
        .map_err(|e| format!("cannot write {DATA_MARKER_FILE}: {e}"))
}

/// Opens the data folder: a new or empty folder becomes ours; a folder with our marker
/// is an earlier ingest; any other non-empty folder is refused (never emptied).
fn open_data_dir(data_dir: &Path) -> std::result::Result<DataState, (u8, String)> {
    let empty = match std::fs::read_dir(data_dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => return Err((exit_code::FAILURE, format!("cannot read it: {e}"))),
    };
    if empty {
        std::fs::create_dir_all(data_dir)
            .map_err(|e| (exit_code::FAILURE, format!("cannot create it: {e}")))?;
        write_marker(
            data_dir,
            &Marker {
                schema_version: 1,
                complete: false,
                key: None,
            },
        )
        .map_err(|e| (exit_code::FAILURE, e))?;
        return Ok(DataState::Fresh);
    }
    let marker_path = data_dir.join(DATA_MARKER_FILE);
    if !marker_path.is_file() {
        return Err((
            exit_code::USAGE,
            format!(
                "the folder is not empty and holds no {DATA_MARKER_FILE}; give a new or empty folder (it is never emptied)"
            ),
        ));
    }
    let text = std::fs::read_to_string(&marker_path).map_err(|e| {
        (
            exit_code::FAILURE,
            format!("cannot read {DATA_MARKER_FILE}: {e}"),
        )
    })?;
    let marker: Marker = serde_json::from_str(&text).map_err(|e| {
        (
            exit_code::USAGE,
            format!("{DATA_MARKER_FILE} is not readable ({e}); use another folder"),
        )
    })?;
    Ok(DataState::Existing(marker))
}

/// Empties a data folder made by kb-eval and marks it as ours again.
fn wipe_data_dir(data_dir: &Path) -> std::result::Result<(), String> {
    std::fs::remove_dir_all(data_dir).map_err(|e| format!("cannot empty the data folder: {e}"))?;
    std::fs::create_dir_all(data_dir).map_err(|e| format!("cannot create the data folder: {e}"))?;
    write_marker(
        data_dir,
        &Marker {
            schema_version: 1,
            complete: false,
            key: None,
        },
    )
}

/// Why the key of an earlier ingest does not fit.
fn key_differences(old: Option<&IngestKey>, new: &IngestKey) -> String {
    let Some(old) = old else {
        return "the earlier ingest did not finish".into();
    };
    let mut parts = Vec::new();
    if old.corpus != new.corpus {
        parts.push("corpus files");
    }
    if old.models != new.models {
        parts.push("models");
    }
    if old.models_file_sha256 != new.models_file_sha256 {
        parts.push("model file");
    }
    if old.chunk_max_tokens != new.chunk_max_tokens {
        parts.push("chunk_max_tokens");
    }
    if old.ui_language != new.ui_language {
        parts.push("ui_language");
    }
    format!("it holds an ingest with other {}", parts.join(", "))
}

fn build_error_code(error: &Error) -> u8 {
    match error {
        Error::Config(_) => exit_code::USAGE,
        Error::Cancelled => exit_code::CANCELLED,
        _ => exit_code::FAILURE,
    }
}

/// The result of `variant` before anything has run: not complete, no wiring.
fn new_result(context: &Context<'_>, variant: &Variant) -> RunResult {
    let args = context.args;
    let ui_language: UiLanguage = args.ui_language.into();
    let modes: Vec<SearchMode> = {
        let mut modes = Vec::new();
        for m in &args.modes {
            let mode = SearchMode::from(*m);
            if !modes.contains(&mode) {
                modes.push(mode);
            }
        }
        modes
    };
    RunResult {
        schema_version: RESULT_SCHEMA_VERSION,
        complete: false,
        error: None,
        tracked_changes_counts_as: BTreeMap::from([(
            TRACKED_CHANGES_DOCUMENT.to_owned(),
            TRACKED_CHANGES_STANDS_FOR.to_owned(),
        )]),
        info: RunInfo {
            program_version: env!("CARGO_PKG_VERSION").to_owned(),
            commit: context.revision.commit.clone(),
            worktree_modified: context.revision.modified,
            catalog_sha256: context.catalog.sha256.clone(),
            manifest_sha256: context.manifest.sha256.clone(),
            wiring: None,
            variant: variant.name.clone(),
            pipeline_config: variant.config.clone(),
            level: args.level.into(),
            ui_language,
            modes: modes.clone(),
            answers: args.answers,
            repeat: if args.answers { args.repeat } else { 0 },
            started_utc: system::now_utc(),
            ended_utc: String::new(),
            system: context.system.clone(),
        },
        corpus: CorpusRecord {
            files: context.files.clone(),
            ingest: None,
        },
        questions: context
            .catalog
            .questions
            .iter()
            .map(|q| QuestionInfo {
                id: q.id.clone(),
                question: q.text.clone(),
                content_sha256: q.content_sha256.clone(),
                language: q.language.clone(),
                kind: q.kind.name().to_owned(),
                features: q.features.clone(),
                answerable: q.answerable,
                parts: q.parts(),
                evidence_not_indexed: Vec::new(),
            })
            .collect(),
        search: Vec::new(),
        answers: None,
    }
}

async fn run_variant(
    context: &Context<'_>,
    variant: &Variant,
    factory: &dyn Factory,
    state: &mut DataState,
) -> (RunResult, u8) {
    let output = context.output;
    if let Some(name) = &variant.name {
        output.err(format!("variant {name}\n"));
    }
    let mut result = new_result(context, variant);
    let modes = result.info.modes.clone();
    let code = run_variant_steps(context, variant, factory, state, &modes, &mut result).await;
    result.info.ended_utc = system::now_utc();
    if code == exit_code::CANCELLED {
        result.complete = false;
        output.err("cancelled; the result is marked incomplete\n");
    }
    (result, code)
}

async fn build(
    context: &Context<'_>,
    variant: &Variant,
    factory: &dyn Factory,
    result: &mut RunResult,
) -> std::result::Result<Built, u8> {
    let request = BuildRequest {
        data_dir: context.data_dir.clone(),
        config: variant.config.clone(),
        models: variant.models.clone(),
        corpus_documents: context.documents.clone(),
        ui_language: context.args.ui_language.into(),
    };
    match factory.build(request, context.cancel.clone()).await {
        Ok(built) => Ok(built),
        Err(error) => {
            let code = build_error_code(&error);
            let record = ErrorRecord {
                category: kind_name(error.kind()),
                message: context.scrubber.scrub(&error.to_string()),
            };
            if code != exit_code::CANCELLED {
                context.output.err(format!(
                    "error: {}: cannot build the knowledge base: {}\n",
                    record.category, record.message
                ));
            }
            result.error = Some(record);
            Err(code)
        }
    }
}

async fn run_variant_steps(
    context: &Context<'_>,
    variant: &Variant,
    factory: &dyn Factory,
    state: &mut DataState,
    modes: &[SearchMode],
    result: &mut RunResult,
) -> u8 {
    let args = context.args;
    let output = context.output;
    let cancel = context.cancel;
    let ui_language: UiLanguage = args.ui_language.into();

    let mut built = match build(context, variant, factory, result).await {
        Ok(built) => built,
        Err(code) => return code,
    };
    let key = IngestKey {
        corpus: context
            .manifest
            .documents
            .iter()
            .map(|d| (d.id.clone(), d.sha256.clone()))
            .collect(),
        models: built.wiring.models.clone(),
        models_file_sha256: built.wiring.models_file_sha256.clone(),
        chunk_max_tokens: variant.config.chunk_max_tokens,
        ui_language,
    };

    enum Action {
        Reuse(IngestRecord),
        Sync,
        Fresh,
        Wipe,
    }
    let action = match &*state {
        DataState::Ingested { key: k, record } if *k == key => Action::Reuse(record.clone()),
        DataState::Existing(m) if m.complete && m.key.as_ref() == Some(&key) => Action::Sync,
        DataState::Fresh => Action::Fresh,
        DataState::Ingested { .. } => Action::Wipe,
        DataState::Existing(_) if args.reingest => Action::Wipe,
        DataState::Existing(m) => {
            let message = format!(
                "{}; give --reingest to ingest again or use another folder",
                key_differences(m.key.as_ref().filter(|_| m.complete), &key)
            );
            output.err(format!("error: data folder: {message}\n"));
            result.error = Some(ErrorRecord {
                category: "data_folder".into(),
                message,
            });
            return exit_code::USAGE;
        }
    };
    result.info.wiring = Some(built.wiring.clone());
    let action = if let Action::Wipe = action {
        output.err("data folder: ingesting again\n");
        drop(built);
        let data_dir = context.data_dir.clone();
        if let Err(message) = on_thread(move || wipe_data_dir(&data_dir)).await {
            output.err(format!("error: io: {message}\n"));
            result.error = Some(ErrorRecord {
                category: "io".into(),
                message: context.scrubber.scrub(&message),
            });
            return exit_code::FAILURE;
        }
        *state = DataState::Fresh;
        built = match build(context, variant, factory, result).await {
            Ok(built) => built,
            Err(code) => return code,
        };
        result.info.wiring = Some(built.wiring.clone());
        Action::Fresh
    } else {
        action
    };
    let knowledge_base = &built.knowledge_base;

    // (3) Ingest.
    let ingest = match action {
        Action::Reuse(record) => IngestRecord {
            mode: "reused".into(),
            ..record
        },
        Action::Fresh | Action::Sync => {
            let fresh = matches!(action, Action::Fresh);
            if fresh {
                if let Err(message) = write_marker(
                    &context.data_dir,
                    &Marker {
                        schema_version: 1,
                        complete: false,
                        key: Some(key.clone()),
                    },
                ) {
                    output.err(format!("error: io: {message}\n"));
                    return exit_code::FAILURE;
                }
                // The only change to the settings besides the corpus folder (F-N6).
                let set = knowledge_base
                    .store()
                    .update_settings(Box::new(move |s| {
                        s.ui_language = ui_language;
                        Ok(())
                    }))
                    .await;
                if let Err(error) = set {
                    return fail(context, result, &error);
                }
            }
            match ingest(context, knowledge_base, fresh).await {
                Ok(record) => {
                    if !record.complete {
                        result.corpus.ingest = Some(record);
                        return exit_code::CANCELLED;
                    }
                    if let Err(message) = write_marker(
                        &context.data_dir,
                        &Marker {
                            schema_version: 1,
                            complete: true,
                            key: Some(key.clone()),
                        },
                    ) {
                        output.err(format!("error: io: {message}\n"));
                        return exit_code::FAILURE;
                    }
                    *state = DataState::Ingested {
                        key: key.clone(),
                        record: record.clone(),
                    };
                    record
                }
                Err(error) => return fail(context, result, &error),
            }
        }
        Action::Wipe => unreachable!("handled above"),
    };
    let usable: BTreeSet<&str> = ingest
        .files
        .iter()
        .filter(|f| f.state == "indexed" || f.state == "unchanged")
        .map(|f| f.id.as_str())
        .collect();
    for (info, question) in result.questions.iter_mut().zip(&context.catalog.questions) {
        info.evidence_not_indexed = question
            .evidence_documents()
            .into_iter()
            .filter(|d| !usable.contains(d))
            .map(str::to_owned)
            .collect();
    }
    let ingest_failed = ingest
        .files
        .iter()
        .any(|f| f.state != "indexed" && f.state != "unchanged");
    result.corpus.ingest = Some(ingest);

    // (4) Search passes.
    let judge = Judge {
        corpus: &context.corpus,
        scrubber: &context.scrubber,
    };
    let rerank_candidates = variant.config.rerank_candidates;
    let plan = search_plan(rerank_candidates, built.wiring.reranker);
    let ks = report::hit_ks(rerank_candidates);
    let progress = |line: String| output.err(line);
    let mut question_failed = false;
    for (index, mode) in modes.iter().enumerate() {
        let pass = passes::search_pass(
            knowledge_base,
            &context.catalog.questions,
            *mode,
            &plan,
            &judge,
            cancel,
            &progress,
        )
        .await;
        question_failed |= pass.records.iter().any(|r| r.error.is_some());
        result.search.push(SearchPass {
            mode: *mode,
            plan: plan
                .iter()
                .map(|c| CallRecord {
                    limit: c.limit,
                    ks: c.ks.clone(),
                    duration_ms: 0.0,
                    hits: 0,
                })
                .collect(),
            metrics: report::search_metrics(&result.questions, &pass.records, &ks),
            questions: pass.records,
            times: Times::of(&pass.durations, index == 0),
            complete: !pass.cancelled,
        });
        if pass.cancelled {
            return exit_code::CANCELLED;
        }
    }

    // (5) Answer passes.
    if args.answers {
        let level: AnswerLevel = args.level.into();
        let mut repeats = Vec::new();
        let mut cancelled = false;
        for repeat in 1..=args.repeat {
            let label = if args.repeat > 1 {
                format!(" (repeat {repeat} of {})", args.repeat)
            } else {
                String::new()
            };
            let pass = passes::answer_pass(
                knowledge_base,
                &context.catalog.questions,
                level,
                &judge,
                cancel,
                &progress,
                &label,
            )
            .await;
            question_failed |= pass
                .records
                .iter()
                .any(|r| r.error.is_some() || r.outcome.as_deref() == Some("failed"));
            repeats.push(AnswerRepeat {
                repeat,
                metrics: report::answer_metrics(&result.questions, &pass.records),
                questions: pass.records,
                complete: !pass.cancelled,
            });
            if pass.cancelled {
                cancelled = true;
                break;
            }
        }
        let metrics: Vec<_> = repeats.iter().map(|r| r.metrics.clone()).collect();
        result.answers = Some(AnswerPass {
            level,
            pooled: report::pool(&metrics),
            times: report::answer_times(&repeats),
            repeats,
        });
        if cancelled {
            return exit_code::CANCELLED;
        }
    }
    result.complete = true;
    if ingest_failed || question_failed {
        exit_code::PARTIAL
    } else {
        exit_code::SUCCESS
    }
}

fn fail(context: &Context<'_>, result: &mut RunResult, error: &Error) -> u8 {
    let code = build_error_code(error);
    let record = ErrorRecord {
        category: kind_name(error.kind()),
        message: context.scrubber.scrub(&error.to_string()),
    };
    if code != exit_code::CANCELLED {
        context
            .output
            .err(format!("error: {}: {}\n", record.category, record.message));
    }
    result.error = Some(record);
    code
}

/// Registers the corpus folder and synchronises once (F-N7, step 3). Progress goes into
/// the output channel only (N06).
async fn ingest(
    context: &Context<'_>,
    knowledge_base: &KnowledgeBase,
    fresh: bool,
) -> Result<IngestRecord> {
    let output = context.output.clone();
    let started = Instant::now();
    knowledge_base.add_folder(&context.documents).await?;
    let progress_output = output.clone();
    let progress = Arc::new(move |event: IngestEvent| {
        if event.status.is_terminal() {
            let name = event
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let state = match &event.status {
                FileStatus::Indexed { chunks, .. } => format!("indexed ({chunks} chunks)"),
                FileStatus::Unchanged { .. } => "unchanged".into(),
                FileStatus::Removed { .. } => "removed".into(),
                FileStatus::Failed { kind, .. } => format!("failed ({})", kind_name(*kind)),
                _ => String::new(),
            };
            progress_output.err(format!(
                "ingest {}/{}: {state} {name}\n",
                event.completed, event.total
            ));
        }
    });
    let scope_output = output.clone();
    let scope = Arc::new(move |event: ScopeEvent| {
        if let ScopeEvent::FolderUnavailable { kind, .. } = &event {
            scope_output.err(format!(
                "ingest: the corpus folder is unavailable ({})\n",
                kind_name(*kind)
            ));
        }
    });
    let results = match knowledge_base
        .sync(progress, scope, SyncMode::Normal, context.cancel.clone())
        .await
    {
        Ok(results) => results,
        Err(Error::Cancelled) => {
            return Ok(IngestRecord {
                mode: if fresh { "fresh" } else { "synced" }.into(),
                duration_ms: started.elapsed().as_secs_f64() * 1000.0,
                files: Vec::new(),
                other_files: 0,
                complete: false,
            });
        }
        Err(error) => return Err(error),
    };
    Ok(ingest_record(
        &results,
        context,
        if fresh { "fresh" } else { "synced" },
        started.elapsed().as_secs_f64() * 1000.0,
    ))
}

fn ingest_record(
    results: &[FileResult],
    context: &Context<'_>,
    mode: &str,
    duration_ms: f64,
) -> IngestRecord {
    let mut by_id: BTreeMap<&str, &FileStatus> = BTreeMap::new();
    let mut other_files = 0;
    for r in results {
        match context.corpus.document_of(&r.path) {
            Some(id) => {
                by_id.insert(id, &r.status);
            }
            None => other_files += 1,
        }
    }
    let files = context
        .manifest
        .documents
        .iter()
        .map(|d| {
            let (state, chunks, error) = match by_id.get(d.id.as_str()) {
                Some(FileStatus::Indexed { chunks, .. }) => ("indexed", Some(*chunks), None),
                Some(FileStatus::Unchanged { .. }) => ("unchanged", None, None),
                Some(FileStatus::Removed { .. }) => ("removed", None, None),
                Some(FileStatus::Failed { kind, message }) => (
                    "failed",
                    None,
                    Some(ErrorRecord {
                        category: kind_name(*kind),
                        message: context.scrubber.scrub(message),
                    }),
                ),
                _ => ("missing", None, None),
            };
            IngestFileRecord {
                id: d.id.clone(),
                state: state.into(),
                chunks,
                error,
            }
        })
        .collect();
    IngestRecord {
        mode: mode.into(),
        duration_ms,
        files,
        other_files,
        complete: true,
    }
}
