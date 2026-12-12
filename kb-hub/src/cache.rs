//! Cache of verified checksums (F-D5).
//!
//! One JSON file in the work folder holds per file `<id>/<path>` its size, modification
//! time and the SHA-256 found when it was hashed. An entry counts only if all three
//! match the file and the expected checksum. A missing or damaged cache is rebuilt by
//! hashing again, without an error. Only matching results are stored.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

/// What identifies an unchanged file: size and modification time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stamp {
    pub size: u64,
    pub modified_ns: u64,
}

impl Stamp {
    /// The stamp of a file, `None` if the system gives no modification time.
    pub fn of(meta: &fs::Metadata) -> Option<Self> {
        let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some(Self {
            size: meta.len(),
            modified_ns: u64::try_from(modified.as_nanos()).ok()?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    #[serde(flatten)]
    stamp: Stamp,
    sha256: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    entries: BTreeMap<String, Entry>,
}

const VERSION: u32 = 1;

/// The cache of one model directory, loaded on first use.
#[derive(Debug)]
pub(crate) struct ChecksumCache {
    path: PathBuf,
    loaded: Option<CacheFile>,
}

impl ChecksumCache {
    pub fn new(path: PathBuf) -> Self {
        Self { path, loaded: None }
    }

    fn file(&mut self) -> &mut CacheFile {
        let path = &self.path;
        self.loaded.get_or_insert_with(|| {
            fs::read(path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<CacheFile>(&bytes).ok())
                .filter(|f| f.version == VERSION)
                .unwrap_or_default()
        })
    }

    /// Whether `key` is known to have `expected` as checksum at `stamp`.
    pub fn matches(&mut self, key: &str, stamp: Stamp, expected: &str) -> bool {
        self.file()
            .entries
            .get(key)
            .is_some_and(|e| e.stamp == stamp && e.sha256 == expected)
    }

    /// Records a verified file and writes the cache (atomically: temporary file in the
    /// work folder, then renamed). A failure to write only costs a later hash.
    pub fn store(&mut self, key: &str, stamp: Stamp, sha256: &str) {
        let entry = Entry {
            stamp,
            sha256: sha256.to_owned(),
        };
        let file = self.file();
        file.version = VERSION;
        file.entries.insert(key.to_owned(), entry);
        let _ = self.save();
    }

    /// Forgets `key`, for example after the file was deleted.
    pub fn forget(&mut self, key: &str) {
        if self.file().entries.remove(key).is_some() {
            let _ = self.save();
        }
    }

    fn save(&mut self) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self.file()).map_err(std::io::Error::other)?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut temp = self.path.clone().into_os_string();
        temp.push(" new");
        let temp = PathBuf::from(temp);
        {
            let mut out = fs::File::create(&temp)?;
            out.write_all(&bytes)?;
            out.sync_data()?;
        }
        fs::rename(&temp, &self.path).inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })
    }
}
