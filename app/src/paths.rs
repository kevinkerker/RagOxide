//! Where the app keeps its files (F-O6) and where it finds the programs it ships with
//! (F-O7).
//!
//! Everything that changes lies below one data folder, `app_local_data_dir()` in the app
//! (`%LOCALAPPDATA%\dev.kerker.ragoxide` on Windows): models, database, index, the
//! working folder of the parser and the log. Nothing goes to the roaming profile or the
//! program folder, which is read-only for users after a machine-wide installation
//! (ADR 0239).

use std::path::{Path, PathBuf};

/// Folder of the models below the data folder.
pub const MODELS_DIR: &str = "models";
/// File name of the database (`kb-store/README.md`).
pub const DATABASE_FILE: &str = "library.sqlite";
/// Folder of the search index.
pub const INDEX_DIR: &str = "index";
/// Working folder of the parser, on the drive of the models so that the parser links
/// its model files instead of copying about 360 MB per PDF (`kb-parse/README.md`).
pub const WORK_DIR: &str = "work";
/// Folder of the log (ADR 0247).
pub const LOGS_DIR: &str = "logs";
/// Folder of `llama-server` and its libraries next to the program (F-O7).
pub const LLAMA_SERVER_DIR: &str = "llama-server";

/// The files and folders of the app below one data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    /// The data folder itself.
    pub data_dir: PathBuf,
    /// `models/`: model directory of the model hub, parser and answer model.
    pub models_dir: PathBuf,
    /// `library.sqlite`: documents, chats and settings.
    pub database: PathBuf,
    /// `index/`: the search index.
    pub index_dir: PathBuf,
    /// `work/`: working folders of the parser.
    pub work_dir: PathBuf,
    /// `logs/`: the log of the app.
    pub logs_dir: PathBuf,
}

impl AppPaths {
    /// The layout below `data_dir`. Creates nothing.
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        Self {
            models_dir: data_dir.join(MODELS_DIR),
            database: data_dir.join(DATABASE_FILE),
            index_dir: data_dir.join(INDEX_DIR),
            work_dir: data_dir.join(WORK_DIR),
            logs_dir: data_dir.join(LOGS_DIR),
            data_dir,
        }
    }

    /// Creates the data folder and the folders the app writes into before anything else
    /// opens them. The index and model folders are created by their owners.
    pub fn create_folders(&self) -> std::io::Result<()> {
        for dir in [&self.data_dir, &self.work_dir, &self.logs_dir] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

/// The programs the app starts, as the installer lays them out next to `ragoxide.exe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Programs {
    /// `kb-parse-worker.exe` next to the program (`kb_parse::worker_next_to_executable`).
    pub parse_worker: PathBuf,
    /// `llama-server.exe` in its own folder, with the libraries of its release.
    pub llama_server: PathBuf,
}

impl Programs {
    /// The programs next to the executable in `program_dir`.
    pub fn in_folder(program_dir: &Path) -> Self {
        Self {
            parse_worker: program_dir.join(kb_parse::worker_file_name()),
            llama_server: program_dir
                .join(LLAMA_SERVER_DIR)
                .join(format!("llama-server{}", std::env::consts::EXE_SUFFIX)),
        }
    }

    /// The programs next to the running executable.
    pub fn next_to_executable() -> std::io::Result<Self> {
        let exe = std::env::current_exe()?;
        let dir = exe
            .parent()
            .ok_or_else(|| std::io::Error::other("the executable has no folder"))?;
        Ok(Self::in_folder(dir))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_lies_below_the_data_folder() {
        let paths = AppPaths::new(PathBuf::from("data"));
        for path in [
            &paths.models_dir,
            &paths.database,
            &paths.index_dir,
            &paths.work_dir,
            &paths.logs_dir,
        ] {
            assert!(path.starts_with(&paths.data_dir), "{}", path.display());
        }
        // The parser's working folder shares the drive (and the parent) of the models.
        assert_eq!(paths.work_dir.parent(), paths.models_dir.parent());
    }

    #[test]
    fn programs_lie_next_to_the_executable() {
        let programs = Programs::in_folder(Path::new("prog"));
        assert_eq!(
            programs.parse_worker,
            Path::new("prog").join(kb_parse::worker_file_name())
        );
        assert!(
            programs
                .llama_server
                .starts_with(Path::new("prog").join("llama-server"))
        );
    }
}
