//! Where files lie in the model directory (F-D4, F-D6).

use std::path::{Path, PathBuf};

use kb_core::{Error, ModelEntry, ModelFile, ModelRole, Result};

/// Name of the work folder in the model directory. It contains whitespace, which no
/// model `id` can (`ModelManifest::validate`), so it never collides with a model folder.
pub(crate) const WORK_DIR: &str = "partial files";

/// Suffix of the file next to a partial file that holds its expected SHA-256 (F-D15).
/// Whitespace again keeps it apart from every file name of `models.toml`.
pub(crate) const EXPECTED_SUFFIX: &str = " sha256";

/// Name of the checksum cache in the work folder (F-D5).
pub(crate) const CACHE_FILE: &str = "checksums.json";

/// Longest path in characters that the model runtimes, `llama-server` and the parser can
/// open through Win32 paths (F-D6).
pub(crate) const MAX_PATH_CHARS: usize = 259;

/// One model file of a call, with everything the hub needs about it.
#[derive(Debug, Clone)]
pub(crate) struct FileSpec {
    pub model_id: String,
    pub role: ModelRole,
    pub path: String,
    pub sha256: Option<String>,
    pub size_bytes: Option<u64>,
    pub url: Option<String>,
    pub target: PathBuf,
    pub partial: PathBuf,
}

impl FileSpec {
    /// `<id>/<path>`, the name in messages and the key of cache and jobs.
    pub fn key(&self) -> String {
        format!("{}/{}", self.model_id, self.path)
    }
}

/// `path` of `models.toml` (parts joined by `/`) as a relative path, built only with
/// `join` of its parts.
pub(crate) fn relative(path: &str) -> PathBuf {
    path.split('/').collect()
}

/// The files of `entries` in order, with target and partial path.
pub(crate) fn specs(dir: &Path, entries: &[ModelEntry]) -> Vec<FileSpec> {
    let work = dir.join(WORK_DIR);
    entries
        .iter()
        .flat_map(|entry| {
            let work = &work;
            entry
                .files
                .iter()
                .map(move |file| spec(dir, work, entry, file))
        })
        .collect()
}

fn spec(dir: &Path, work: &Path, entry: &ModelEntry, file: &ModelFile) -> FileSpec {
    let rel = relative(&file.path);
    FileSpec {
        model_id: entry.id.clone(),
        role: entry.role,
        path: file.path.clone(),
        sha256: file.sha256.clone(),
        size_bytes: file.size_bytes,
        url: file.url(),
        target: dir.join(&entry.id).join(&rel),
        partial: work.join(&entry.id).join(&rel),
    }
}

/// The file next to `partial` holding its expected checksum.
pub(crate) fn expected_file(partial: &Path) -> PathBuf {
    let mut name = partial.as_os_str().to_owned();
    name.push(EXPECTED_SUFFIX);
    PathBuf::from(name)
}

/// Length of `path` in characters as Windows counts them (UTF-16 code units).
pub(crate) fn path_chars(path: &Path) -> usize {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str().encode_wide().count()
    }
    #[cfg(not(windows))]
    {
        path.as_os_str().to_string_lossy().chars().count()
    }
}

/// F-D6: every target and partial path fits into 259 characters and lies below `dir`.
pub(crate) fn check_paths(dir: &Path, files: &[FileSpec]) -> Result<()> {
    for file in files {
        for path in [&file.target, &file.partial] {
            if !path.starts_with(dir) {
                return Err(Error::Model(format!(
                    "{}: path leaves the model directory",
                    file.key()
                )));
            }
            let chars = path_chars(path);
            if chars > MAX_PATH_CHARS {
                return Err(Error::Model(format!(
                    "{}: the path {} has {chars} characters, more than {MAX_PATH_CHARS}; choose a shorter model directory",
                    file.key(),
                    path.display()
                )));
            }
        }
    }
    Ok(())
}
