//! Command line for the knowledge base without the desktop UI (package N).
//!
//! Commands `ingest`, `search`, `ask` and `status` over
//! [`KnowledgeBase`], the facade of `kb-core`. Text for people by
//! default, one JSON object per line with `--json` (ADR 0230).
//!
//! The library does not wire a knowledge base itself: [`run`] takes a [`Factory`] that
//! builds one for a data folder (ADR 0226). In Phase 1 the program wires the mocks of
//! `kb-core` behind the feature `mock`; in Phase 2 the factory comes from the shared
//! wiring crate. Output goes to the writers of a [`Console`], cancellation comes from a
//! [`CancellationToken`], and [`run`] returns the exit code
//! (see [`exit_code`]). Nothing here blocks the executor: output is written by a thread
//! of its own, and the library starts no runtime.

mod commands;
mod format;
mod output;

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use kb_core::{
    AnswerLevel, CancellationToken, Error, KnowledgeBase, Result, SearchMode, SyncMode, async_trait,
};

pub use format::{a1_range, column_letters};
pub use output::Console;

use output::{Output, OutputThread, StdoutState};

/// Exit codes of the program (F-N4).
pub mod exit_code {
    /// Success, also when the reader closed standard output early.
    pub const SUCCESS: u8 = 0;
    /// The call failed, or the knowledge base could not be built (data folder in use,
    /// models missing).
    pub const FAILURE: u8 = 1;
    /// Wrong usage: unknown option, invalid value, empty text, a configuration error of
    /// the factory.
    pub const USAGE: u8 = 2;
    /// Done, but with errors in detail: a file failed or a folder was unavailable during
    /// `ingest`, or the answer ended with outcome `failed`.
    pub const PARTIAL: u8 = 3;
    /// Cancelled (Ctrl+C).
    pub const CANCELLED: u8 = 130;
}

/// The command a knowledge base is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    /// `ingest`.
    Ingest,
    /// `search`.
    Search,
    /// `ask`.
    Ask,
    /// `status`.
    Status,
}

/// What the program asks its [`Factory`] for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildRequest {
    /// `--data-dir`, absolute; `None` without the option. A wiring of the real crates
    /// fails with `Error::Config` without it (ADR 0229); there is no default that points
    /// to the data folder of the app.
    pub data_dir: Option<PathBuf>,
    /// The command that will run.
    pub command: CommandKind,
    /// For `ingest`: the folders, absolute, in the order given. Empty otherwise.
    pub folders: Vec<PathBuf>,
}

/// A knowledge base built by a [`Factory`].
#[derive(Clone)]
pub struct Built {
    /// The facade the commands use.
    pub knowledge_base: KnowledgeBase,
    /// `true` if the data is kept in memory only and lost when the program ends (the
    /// mock wiring of Phase 1); the program says so on standard error.
    pub in_memory: bool,
}

/// Builds the knowledge base for a run (ADR 0226). Errors arrive in the library and set
/// the exit code: `Error::Config` is wrong usage (2), `Error::Cancelled` is a cancel
/// (130), every other error (data folder in use, models missing) is a failure (1).
#[async_trait]
pub trait Factory: Send + Sync {
    /// Builds a knowledge base for `request`. Long steps (loading models, opening the
    /// store) end early with `Error::Cancelled` when `cancel` is cancelled.
    async fn build(&self, request: BuildRequest, cancel: CancellationToken) -> Result<Built>;
}

/// Everything a run gets from the program besides the arguments.
pub struct Environment {
    /// Output streams.
    pub console: Console,
    /// The current directory; relative paths in arguments are resolved against it.
    pub current_dir: PathBuf,
    /// Cancelled on Ctrl+C. The run ends as soon as possible with exit code 130.
    pub cancel: CancellationToken,
}

/// Command line.
#[derive(Debug, Parser)]
#[command(
    name = "kb-cli",
    version,
    about = "Ingest folders, search and ask the knowledge base without the desktop app."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    /// Data folder of the knowledge base (required with the real crates; never the
    /// folder of a running app).
    #[arg(long, global = true, value_name = "FOLDER")]
    data_dir: Option<PathBuf>,
    /// One JSON object per line on standard output instead of text.
    #[arg(long, global = true)]
    json: bool,
    /// Writes standard output into this file (UTF-8 without BOM, LF).
    #[arg(long, global = true, value_name = "FILE")]
    output: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Registers folders as watched folders and synchronises the library once.
    Ingest {
        /// Folders to register; relative ones are resolved against the current directory.
        #[arg(required = true, value_name = "FOLDER")]
        folders: Vec<PathBuf>,
        /// Which files are processed again.
        #[arg(long, value_enum, default_value_t = SyncModeArg::Normal)]
        mode: SyncModeArg,
    },
    /// Searches and ranks like "Ähnliche Stellen" in the app.
    Search {
        /// Query text.
        text: String,
        /// Number of hits, 1 to 100.
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=100))]
        limit: u32,
        /// Search strategy.
        #[arg(long, value_enum, default_value_t = SearchModeArg::Hybrid)]
        mode: SearchModeArg,
        /// Restricts the search to this document id; may be given several times.
        #[arg(long = "document", value_name = "ID")]
        documents: Vec<String>,
    },
    /// Answers a question with citations, without a chat.
    Ask {
        /// The question.
        question: String,
        /// Answer level.
        #[arg(long, value_enum, default_value_t = LevelArg::Fast)]
        level: LevelArg,
    },
    /// Shows watched folders, exclusions and the state of the documents.
    Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum SyncModeArg {
    Normal,
    RetryFailed,
    Full,
}

impl From<SyncModeArg> for SyncMode {
    fn from(mode: SyncModeArg) -> Self {
        match mode {
            SyncModeArg::Normal => SyncMode::Normal,
            SyncModeArg::RetryFailed => SyncMode::RetryFailed,
            SyncModeArg::Full => SyncMode::Full,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum SearchModeArg {
    Hybrid,
    Vector,
    FullText,
}

impl From<SearchModeArg> for SearchMode {
    fn from(mode: SearchModeArg) -> Self {
        match mode {
            SearchModeArg::Hybrid => SearchMode::Hybrid,
            SearchModeArg::Vector => SearchMode::Vector,
            SearchModeArg::FullText => SearchMode::FullText,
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

/// How a command ended, before the state of standard output is taken into account.
pub(crate) enum Ended {
    /// With this exit code.
    Code(u8),
    /// Through the cancel token.
    Cancelled,
}

/// Output helper shared by the commands: text or JSON lines, errors in both forms.
pub(crate) struct Printer {
    pub(crate) output: Output,
    pub(crate) json: bool,
}

impl Printer {
    /// One JSON line on standard output.
    pub(crate) fn json_line(&self, value: &serde_json::Value) {
        self.output.out(format!("{value}\n"));
    }

    /// An error: a line on standard error, with `--json` also an error object as the last
    /// line on standard output.
    pub(crate) fn error(&self, category: &str, message: &str) {
        self.output.err(format!(
            "error: {category}: {}\n",
            format::one_line(message)
        ));
        if self.json {
            self.json_line(&serde_json::json!({
                "kind": "error",
                "category": category,
                "message": message,
            }));
        }
    }

    /// An error of the contract with its kind as category.
    pub(crate) fn contract_error(&self, error: &Error) {
        self.error(&format::kind_name(error.kind()), &error.to_string());
    }

    /// A notice on standard error.
    pub(crate) fn notice(&self, text: &str) {
        self.output.err(format!("note: {text}\n"));
    }
}

/// Resolves a path given on the command line against `current_dir` (F-N2: `ingest` makes
/// every folder absolute before `add_folder`, which only takes absolute paths).
pub fn absolute(current_dir: &Path, path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        current_dir.join(path)
    };
    std::path::absolute(&joined).unwrap_or(joined)
}

/// Runs the program with `args` (the first item is the program name) and returns the
/// exit code (see [`exit_code`]).
///
/// Arguments are parsed and checked before the factory is called, so a usage error never
/// builds a knowledge base. Nothing is read from standard input.
pub async fn run<I, T>(args: I, environment: Environment, factory: &dyn Factory) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let Environment {
        mut console,
        current_dir,
        cancel,
    } = environment;

    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(error) => return usage_error(&mut console, &args, &error),
    };

    // Checks before anything is written or built: a usage error neither touches the
    // file of `--output` nor builds a knowledge base.
    if let Some(message) = input_error(&cli.command) {
        let _ = writeln!(console.stderr, "error: invalid_input: {message}");
        let _ = console.stderr.flush();
        if cli.json && cli.output.is_none() {
            let line = serde_json::json!({
                "kind": "error",
                "category": "invalid_input",
                "message": message,
            });
            let _ = writeln!(console.stdout, "{line}");
            let _ = console.stdout.flush();
        }
        return exit_code::USAGE;
    }

    // `--output` is written atomically (F-N5): into a temporary file in the same folder,
    // renamed onto the target when the run ends with a result (0 or 3). After an error
    // or a cancel the temporary file is removed and the old file stays as it was.
    let mut output_file = None;
    if let Some(file) = &cli.output {
        let target = absolute(&current_dir, file);
        let temp = temp_path(&target);
        match std::fs::File::create(&temp) {
            Ok(file) => {
                console.stdout = Box::new(std::io::BufWriter::new(file));
                output_file = Some((temp, target));
            }
            Err(error) => {
                let _ = writeln!(
                    console.stderr,
                    "error: io: cannot create the output file {}: {error}",
                    target.display()
                );
                return exit_code::FAILURE;
            }
        }
    }

    // Work stops on Ctrl+C and when the reader of standard output goes away.
    let work = cancel.child_token();
    let (output, thread) = OutputThread::start(console, work.clone());
    let printer = Printer {
        output,
        json: cli.json,
    };
    let ended = execute(&cli, &current_dir, factory, &printer, &work).await;
    let (stdout, mut stderr) = thread.finish().await;

    let code = if cancel.is_cancelled() {
        exit_code::CANCELLED
    } else {
        match (stdout, ended) {
            (StdoutState::ReaderClosed, _) => exit_code::SUCCESS,
            (StdoutState::Failed, _) => exit_code::FAILURE,
            (StdoutState::Written, Ended::Code(code)) => code,
            (StdoutState::Written, Ended::Cancelled) => exit_code::CANCELLED,
        }
    };
    let Some((temp, target)) = output_file else {
        return code;
    };
    if code != exit_code::SUCCESS && code != exit_code::PARTIAL {
        let _ = std::fs::remove_file(&temp);
        return code;
    }
    if let Err(error) = std::fs::rename(&temp, &target) {
        let _ = std::fs::remove_file(&temp);
        let _ = writeln!(
            stderr,
            "error: io: cannot write the output file {}: {error}",
            target.display()
        );
        let _ = stderr.flush();
        return exit_code::FAILURE;
    }
    code
}

/// The temporary file next to `target` that `--output` writes first.
fn temp_path(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    target.with_file_name(format!(".{name}.{}.tmp", std::process::id()))
}

/// A usage error in the values of a command that `clap` does not check.
fn input_error(command: &Command) -> Option<&'static str> {
    match command {
        Command::Search { text, .. } if text.trim().is_empty() => Some("the query text is empty"),
        Command::Ask { question, .. } if question.trim().is_empty() => {
            Some("the question is empty")
        }
        _ => None,
    }
}

/// Reports a parse error of `clap` (exit code 2), or prints help and version (0).
fn usage_error(console: &mut Console, args: &[OsString], error: &clap::Error) -> u8 {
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
    if args.iter().any(|a| a == "--json") {
        let line = serde_json::json!({
            "kind": "error",
            "category": "invalid_input",
            "message": error.to_string().trim_end(),
        });
        let _ = writeln!(console.stdout, "{line}");
        let _ = console.stdout.flush();
    }
    exit_code::USAGE
}

/// Checks the arguments, builds the knowledge base and runs the command.
async fn execute(
    cli: &Cli,
    current_dir: &Path,
    factory: &dyn Factory,
    printer: &Printer,
    work: &CancellationToken,
) -> Ended {
    let (kind, folders) = match &cli.command {
        Command::Ingest { folders, .. } => (
            CommandKind::Ingest,
            folders
                .iter()
                .map(|f| absolute(current_dir, f))
                .collect::<Vec<_>>(),
        ),
        Command::Search { .. } => (CommandKind::Search, Vec::new()),
        Command::Ask { .. } => (CommandKind::Ask, Vec::new()),
        Command::Status => (CommandKind::Status, Vec::new()),
    };
    let request = BuildRequest {
        data_dir: cli.data_dir.as_ref().map(|d| absolute(current_dir, d)),
        command: kind,
        folders: folders.clone(),
    };
    let has_data_dir = request.data_dir.is_some();
    let built = match factory.build(request, work.clone()).await {
        Ok(built) => built,
        Err(Error::Cancelled) => {
            printer.output.err("cancelled\n");
            return Ended::Cancelled;
        }
        Err(error) => return Ended::Code(build_error(printer, &error)),
    };
    if built.in_memory {
        if has_data_dir {
            printer.notice(
                "this program keeps the knowledge base in memory only; --data-dir is not used \
                 and nothing is saved",
            );
        } else {
            printer.notice(
                "no --data-dir: the knowledge base is kept in memory only and is lost when the \
                 program ends",
            );
        }
    }
    let kb = &built.knowledge_base;
    match &cli.command {
        Command::Ingest { mode, .. } => {
            commands::ingest(kb, &folders, (*mode).into(), printer, work).await
        }
        Command::Search {
            text,
            limit,
            mode,
            documents,
        } => commands::search(kb, text, *limit, (*mode).into(), documents, printer, work).await,
        Command::Ask { question, level } => {
            commands::ask(kb, question, (*level).into(), printer, work).await
        }
        Command::Status => commands::status(kb, printer).await,
    }
}

/// Reports an error of the factory and returns its exit code.
fn build_error(printer: &Printer, error: &Error) -> u8 {
    printer.contract_error(error);
    match error {
        Error::Config(_) => exit_code::USAGE,
        Error::Store(message) if message.contains("in use by another process") => {
            // Recognised by its text until there is a kind of its own (F-N14 (4)).
            printer.output.err(
                "hint: the data folder is open in another process, probably the running app. \
                 Close the app or choose another folder with --data-dir.\n",
            );
            exit_code::FAILURE
        }
        _ => exit_code::FAILURE,
    }
}
