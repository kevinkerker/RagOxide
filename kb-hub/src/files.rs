//! Blocking file work: hashing, partial files, copying, moving, cleaning up. Called on
//! the blocking thread pool only, never on the async executor.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use aws_lc_rs::digest::{Context, SHA256};
use kb_core::{Error, Result};
use tokio_util::sync::CancellationToken;

use crate::cache::{ChecksumCache, Stamp};
use crate::errors::{io_error, is_held, is_in_use};
use crate::layout::{EXPECTED_SUFFIX, expected_file};
use crate::options::WriteFault;

/// Size of one read or write.
pub(crate) const CHUNK: usize = 1 << 20;

/// How long a file held by another program is retried before giving up (scanner,
/// `llama-server`, a call of this process that is just closing its handle).
const IN_USE_RETRY: Duration = Duration::from_secs(2);

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Lower-case hex of a digest.
fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(char::from(DIGITS[usize::from(b >> 4)]));
        out.push(char::from(DIGITS[usize::from(b & 0xf)]));
    }
    out
}

/// What the checksum checks share: the cache and the counter of bytes read for them.
pub(crate) struct Verifier<'a> {
    pub cache: &'a Mutex<ChecksumCache>,
    pub hashed: &'a AtomicU64,
}

impl Verifier<'_> {
    /// Whether the file at `path` exists and has the checksum `expected`. Uses the cache
    /// if size and modification time are unchanged, else hashes the file and records a
    /// match. Changes nothing but the cache.
    pub fn verify(
        &self,
        path: &Path,
        key: &str,
        expected: &str,
        cancel: &CancellationToken,
    ) -> Result<bool> {
        let meta = match fs::metadata(path) {
            Ok(meta) if meta.is_file() => meta,
            Ok(_) => return Ok(false),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(io_error(&format!("{key}: {}", path.display()), e)),
        };
        let stamp = Stamp::of(&meta);
        if let Some(stamp) = stamp
            && lock(self.cache).matches(key, stamp, expected)
        {
            return Ok(true);
        }
        let sha = self.hash_file(path, key, cancel)?;
        if sha != expected {
            return Ok(false);
        }
        let after = fs::metadata(path).ok().as_ref().and_then(Stamp::of);
        if let Some(stamp) = stamp
            && after == Some(stamp)
        {
            lock(self.cache).store(key, stamp, &sha);
        }
        Ok(true)
    }

    fn hash_file(&self, path: &Path, key: &str, cancel: &CancellationToken) -> Result<String> {
        let what = || format!("{key}: {}", path.display());
        let mut file = File::open(path).map_err(|e| io_error(&what(), e))?;
        let mut hasher = Context::new(&SHA256);
        let mut buffer = vec![0u8; CHUNK];
        loop {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let n = file.read(&mut buffer).map_err(|e| io_error(&what(), e))?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
            self.hashed.fetch_add(n as u64, Ordering::Relaxed);
        }
        Ok(hex(hasher.finish().as_ref()))
    }

    /// Records a file that was just moved to its target name with a matching checksum.
    pub fn record(&self, path: &Path, key: &str, sha: &str) {
        if let Some(stamp) = fs::metadata(path).ok().as_ref().and_then(Stamp::of) {
            lock(self.cache).store(key, stamp, sha);
        }
    }

    /// Forgets a file that was deleted.
    pub fn forget(&self, key: &str) {
        lock(self.cache).forget(key);
    }
}

/// A partial file in the work folder, held open exclusively (F-D16), with the SHA-256
/// of its bytes so far (F-D12).
pub(crate) struct PartFile {
    file: File,
    path: PathBuf,
    label: String,
    hasher: Context,
    len: u64,
    fault: Option<WriteFault>,
}

impl PartFile {
    /// Opens or creates the partial file at `path` for the file `label` and writes
    /// `expected` next to it. A partial file kept for another checksum starts over.
    /// Another process holding the file is `Error::ResourceBusy` (ADR 0280).
    pub fn open(
        path: &Path,
        label: &str,
        expected: &str,
        fault: Option<WriteFault>,
    ) -> Result<Self> {
        let what = |e: io::Error| io_error(&format!("{label}: partial file {}", path.display()), e);
        let expected_path = expected_file(path);
        let start = Instant::now();
        let mut tries = 0;
        let file = loop {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(what)?;
            }
            match open_exclusive(path) {
                Ok(file) => break file,
                // Another call removed the empty folder in between: create it again.
                Err(e) if e.kind() == io::ErrorKind::NotFound && tries < 5 => tries += 1,
                Err(e) if is_held(&e) => {
                    if start.elapsed() >= IN_USE_RETRY {
                        return Err(Error::ResourceBusy(format!(
                            "{label}: the file is being fetched by another process ({})",
                            path.display()
                        )));
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(what(e)),
            }
        };
        // Read only now that the partial file is held: no other process changes it.
        let known = fs::read_to_string(&expected_path).ok();
        let mut part = Self {
            len: file.metadata().map_err(what)?.len(),
            file,
            path: path.to_owned(),
            label: label.to_owned(),
            hasher: Context::new(&SHA256),
            fault,
        };
        if known.as_deref() != Some(expected) {
            part.restart().map_err(what)?;
            fs::write(&expected_path, expected).map_err(what)?;
        }
        Ok(part)
    }

    /// Bytes in the file.
    pub fn len(&self) -> u64 {
        self.len
    }

    /// Hashes the bytes already in the file, so the checksum covers them (F-D12).
    pub fn hash_existing(&mut self, hashed: &AtomicU64, cancel: &CancellationToken) -> Result<()> {
        let what = |e: io::Error| {
            io_error(
                &format!("{}: partial file {}", self.label, self.path.display()),
                e,
            )
        };
        self.file.seek(SeekFrom::Start(0)).map_err(what)?;
        let mut hasher = Context::new(&SHA256);
        let mut buffer = vec![0u8; CHUNK];
        let mut left = self.len;
        while left > 0 {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let want = usize::try_from(left.min(CHUNK as u64)).unwrap_or(CHUNK);
            let n = self.file.read(&mut buffer[..want]).map_err(what)?;
            if n == 0 {
                // Shorter than its metadata said: keep what was read.
                break;
            }
            hasher.update(&buffer[..n]);
            hashed.fetch_add(n as u64, Ordering::Relaxed);
            left -= n as u64;
        }
        self.len -= left;
        self.file.set_len(self.len).map_err(what)?;
        self.file.seek(SeekFrom::Start(self.len)).map_err(what)?;
        self.hasher = hasher;
        Ok(())
    }

    /// Appends `data`. With a [`WriteFault`] the write stops at its byte with its error.
    pub fn write(&mut self, data: &[u8]) -> io::Result<()> {
        let mut data = data;
        let mut failure = None;
        if let Some(fault) = self.fault {
            let room = fault.at_byte.saturating_sub(self.len);
            if (data.len() as u64) > room {
                data = &data[..usize::try_from(room).unwrap_or(0)];
                failure = Some(io::Error::from_raw_os_error(fault.raw_os_error));
            }
        }
        self.file.write_all(data)?;
        self.hasher.update(data);
        self.len += data.len() as u64;
        failure.map_or(Ok(()), Err)
    }

    /// Empties the file to start from the beginning.
    pub fn restart(&mut self) -> io::Result<()> {
        self.file.set_len(0)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.hasher = Context::new(&SHA256);
        self.len = 0;
        Ok(())
    }

    /// Wraps an I/O error of this file.
    pub fn error(&self, error: io::Error) -> Error {
        io_error(
            &format!("{}: partial file {}", self.label, self.path.display()),
            error,
        )
    }

    /// Flushes and closes the file and returns the checksum of its bytes.
    pub fn finish(self) -> Result<String> {
        self.file.sync_data().map_err(|e| self.error(e))?;
        Ok(hex(self.hasher.finish().as_ref()))
    }
}

#[cfg(windows)]
fn open_exclusive(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(path)
}

/// Elsewhere through an exclusive lock of the operating system (`flock` on unix), which
/// ends with the process (F-D16-mac). A lock held by another handle is
/// `ErrorKind::WouldBlock`, see [`is_held`].
#[cfg(not(windows))]
fn open_exclusive(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(io::ErrorKind::WouldBlock.into()),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Retries `op` while another program holds the file, at most [`IN_USE_RETRY`].
fn retry_in_use(mut op: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match op() {
            Err(e) if is_in_use(&e) && start.elapsed() < IN_USE_RETRY => {
                thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// Deletes the partial file and its expected checksum; failures are ignored (the file
/// is gone or held by another process).
pub(crate) fn discard_partial(path: &Path, work: &Path) {
    let _ = retry_in_use(|| match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    });
    let _ = fs::remove_file(expected_file(path));
    remove_empty_parents(path, work);
}

/// Removes the empty folders between `path` and `stop` (exclusive).
fn remove_empty_parents(path: &Path, stop: &Path) {
    let mut dir = path.parent();
    while let Some(d) = dir {
        if d == stop || !d.starts_with(stop) || fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

/// Deletes a damaged file under its target name (F-D14).
pub(crate) fn remove_damaged(path: &Path, label: &str) -> Result<()> {
    retry_in_use(|| fs::remove_file(path)).map_err(|e| {
        let message = format!(
            "{label}: the damaged file {} cannot be deleted: {e}",
            path.display()
        );
        if is_held(&e) {
            Error::ResourceBusy(message)
        } else {
            Error::Io(io::Error::new(e.kind(), message))
        }
    })
}

/// Moves a complete, verified partial file to its target name in one step.
pub(crate) fn move_into_place(
    partial: &Path,
    target: &Path,
    work: &Path,
    label: &str,
) -> Result<()> {
    let what = |e: io::Error| io_error(&format!("{label}: moving to {}", target.display()), e);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(what)?;
    }
    retry_in_use(|| fs::rename(partial, target)).map_err(what)?;
    let _ = fs::remove_file(expected_file(partial));
    remove_empty_parents(partial, work);
    Ok(())
}

/// Copies the rest of `source` from the length of `part` on (F-D12: the part is hashed
/// before). `report` gets the length after every chunk, and `true` when the partial
/// file starts over because it is longer than the source.
pub(crate) fn copy_from(
    part: &mut PartFile,
    source: &Path,
    cancel: &CancellationToken,
    report: &dyn Fn(u64, bool),
) -> Result<()> {
    let label = part.label.clone();
    let what = |e: io::Error| io_error(&format!("{label}: source file {}", source.display()), e);
    let mut input = File::open(source).map_err(what)?;
    let size = input.metadata().map_err(what)?.len();
    if part.len() > size {
        part.restart().map_err(|e| part.error(e))?;
        report(0, true);
    }
    input.seek(SeekFrom::Start(part.len())).map_err(what)?;
    let mut buffer = vec![0u8; CHUNK];
    loop {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let n = input.read(&mut buffer).map_err(what)?;
        if n == 0 {
            return Ok(());
        }
        part.write(&buffer[..n]).map_err(|e| part.error(e))?;
        report(part.len(), false);
    }
}

/// F-D15: deletes partial files in `work` whose file is no longer in `models.toml`
/// (`expected` maps lower-case `<id>/<path>` to its checksum) or whose expected checksum
/// changed, and expected checksums without a partial file. Files under target names are
/// not touched. Partial files open in another process stay (on Windows deleting them
/// fails, elsewhere their lock is checked).
pub(crate) fn remove_orphans(work: &Path, expected: &HashMap<String, Option<String>>) {
    let Ok(entries) = fs::read_dir(work) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir()
            && let Some(id) = path.file_name().and_then(|n| n.to_str())
        {
            walk(&path, id, work, expected);
        }
    }
}

fn walk(dir: &Path, prefix: &str, work: &Path, expected: &HashMap<String, Option<String>>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let key = format!("{prefix}/{name}");
        if path.is_dir() {
            walk(&path, &key, work, expected);
            continue;
        }
        if let Some(partial_name) = name.strip_suffix(EXPECTED_SUFFIX) {
            if !dir.join(partial_name).is_file() {
                let _ = fs::remove_file(&path);
            }
            continue;
        }
        let wanted = expected.get(&key.to_lowercase()).cloned().flatten();
        let recorded = fs::read_to_string(expected_file(&path)).ok();
        if wanted.is_none() || recorded != wanted {
            // Unix deletes a file another process holds; it keeps its partial file
            // (F-D16-mac). On Windows deleting it fails.
            #[cfg(not(windows))]
            let _lock = match open_exclusive(&path) {
                Err(e) if is_held(&e) => continue,
                lock => lock,
            };
            let _ = fs::remove_file(&path);
            let _ = fs::remove_file(expected_file(&path));
        }
    }
    if dir != work {
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_file_is_held_exclusively_until_its_handle_closes() {
        // F-D16, F-D16-mac: a second handle, even in the same process, is refused.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("part");
        let first = open_exclusive(&path).unwrap();
        let second = open_exclusive(&path).unwrap_err();
        assert!(is_held(&second), "{second:?}");
        drop(first);
        open_exclusive(&path).unwrap();
    }
}
