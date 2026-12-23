//! An in-memory file system for the [`MockIngestor`](super::MockIngestor).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{fixtures, placeholder_hash};
use crate::document::key_within;
use crate::{Error, Result, Timestamp, canonical_path, path_key};

/// Modification time of a newly added file: 2026-11-15T00:00:00Z.
const START: Timestamp = Timestamp(1_794_700_800_000);

/// Links resolved in a row before a path counts as a loop that cannot be resolved.
const MAX_LINK_HOPS: usize = 32;

struct FileEntry {
    path: PathBuf,
    /// Content version; each content change increments it.
    version: u32,
    size: u64,
    modified: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LinkKind {
    Symlink,
    Junction,
}

struct LinkEntry {
    path: PathBuf,
    target: PathBuf,
    kind: LinkKind,
}

#[derive(Clone, Copy, Default)]
struct Attributes {
    hidden: bool,
    system: bool,
    online_only: bool,
    package: bool,
}

#[derive(Default)]
struct FilesState {
    /// Existing files by path key.
    files: BTreeMap<String, FileEntry>,
    /// Directories created explicitly (empty ones included), by path key.
    dirs: BTreeMap<String, PathBuf>,
    /// Symbolic links and junctions by path key.
    links: BTreeMap<String, LinkEntry>,
    /// Attributes of files, directories, links and junctions by path key.
    attributes: BTreeMap<String, Attributes>,
    /// Path keys of directories that cannot be read, with everything below them.
    unreachable: BTreeSet<String>,
    /// Rule for names that start with `.`, if set; otherwise that of the platform
    /// ([`MockFiles::dot_names_hidden`]).
    dot_names_hidden: Option<bool>,
    /// Number of content hashes computed so far.
    hashes: usize,
}

/// A path with every link and junction on it resolved.
struct Resolved {
    path: PathBuf,
    /// Path keys of the path and of every path passed on the way.
    visited: Vec<String>,
    /// `true` if a link or junction on the way points to nothing.
    dangling: bool,
}

/// Kind of an entry of a directory listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntryKind {
    File,
    Dir,
    Symlink,
    Junction,
}

/// One entry of a directory listing, with the attributes of the entry itself.
pub(crate) struct DirEntry {
    pub(crate) name: OsString,
    /// Path of the entry (no link resolved).
    pub(crate) path: PathBuf,
    pub(crate) kind: EntryKind,
    /// Hidden in the sense of the contract: the attribute hidden, a package, or a name
    /// that starts with `.` while [`MockFiles::dot_names_hidden`] holds.
    pub(crate) hidden: bool,
    pub(crate) system: bool,
}

impl FilesState {
    fn covered(&self, key: &str) -> bool {
        self.unreachable.iter().any(|u| key_within(key, u))
    }

    /// Whether a name that starts with `.` counts as hidden: the rule of macOS, off on
    /// Windows unless set.
    fn dot_names_hidden(&self) -> bool {
        self.dot_names_hidden.unwrap_or(cfg!(not(windows)))
    }

    fn below_link(&self, key: &str) -> bool {
        self.links.keys().any(|l| key_within(key, l))
    }

    /// `true` if the path with `key` leads through a link or junction (lies strictly
    /// below one).
    fn through_link(&self, key: &str) -> bool {
        self.links.keys().any(|l| key_within(key, l) && l != key)
    }

    fn is_dir_key(&self, key: &str) -> bool {
        !self.files.contains_key(key)
            && !self.links.contains_key(key)
            && (self.dirs.keys().any(|d| key_within(d, key))
                || self.files.keys().any(|k| key_within(k, key))
                || self.links.keys().any(|k| key_within(k, key)))
    }

    fn exists_key(&self, key: &str) -> bool {
        self.files.contains_key(key) || self.is_dir_key(key)
    }

    /// Resolves every link and junction on the canonical `path`; `None` for a loop.
    fn resolve(&self, path: &Path, depth: usize) -> Option<Resolved> {
        if depth > MAX_LINK_HOPS {
            return None;
        }
        let key = path_key(path).ok()?;
        let components: Vec<Component<'_>> = path.components().collect();
        let mut prefix = PathBuf::new();
        for (i, component) in components.iter().enumerate() {
            prefix.push(component);
            let Some(link) = path_key(&prefix).ok().and_then(|k| self.links.get(&k)) else {
                continue;
            };
            let base = self.resolve(&link.target, depth + 1)?;
            let missing = !self.exists_key(&path_key(&base.path).ok()?);
            let mut next = base.path.clone();
            next.extend(&components[i + 1..]);
            let rest = self.resolve(&next, depth + 1)?;
            let mut visited = vec![key];
            visited.extend(base.visited);
            visited.extend(rest.visited);
            return Some(Resolved {
                path: rest.path,
                visited,
                dangling: missing || base.dangling || rest.dangling,
            });
        }
        Some(Resolved {
            path: path.to_path_buf(),
            visited: vec![key],
            dangling: false,
        })
    }

    /// Path key of `path` with every link and junction resolved.
    fn resolved_key(&self, path: &Path) -> Option<String> {
        let path = canonical_path(path).ok()?;
        path_key(&self.resolve(&path, 0)?.path).ok()
    }

    /// Removes everything at or below `key`.
    fn clear(&mut self, key: &str) {
        self.files.retain(|k, _| !key_within(k, key));
        self.dirs.retain(|k, _| !key_within(k, key));
        self.links.retain(|k, _| !key_within(k, key));
        self.attributes.retain(|k, _| !key_within(k, key));
    }
}

/// Files the mock ingestor sees instead of the disk.
///
/// A directory exists if it was created with [`MockFiles::add_dir`] (empty directories
/// included) or a file, link or junction lies below it; a path that is a file, link or
/// junction is never a directory. A directory marked unreachable (and everything below
/// it) cannot be read, like an offline network drive. Each file has a content version, a
/// size and a modification time; [`MockFiles::hash_count`] tells how often a content
/// hash was computed.
///
/// Like a Windows file system, an entry (file, directory, link or junction) can carry
/// the attributes hidden and system, and a file the attribute only online (its content
/// lies with a cloud storage, see [`MockFiles::set_online_only`]). The marks of macOS
/// map onto them or come in addition (ADR 0313): the flag `UF_HIDDEN` is the attribute
/// hidden ([`MockFiles::set_hidden`]), a dataless file (flag `SF_DATALESS`, such as one
/// in iCloud Drive) is only online, a package is a folder marked with
/// [`MockFiles::set_package`], and a name that starts with `.` counts as hidden while
/// [`MockFiles::dot_names_hidden`] holds, which it does by default on every platform
/// but Windows. The mock honours every mark on every platform, so that the rules of
/// both platforms can be tested anywhere; a real file system has only those of its
/// platform (no attribute system on macOS, no packages and no hidden dot names on
/// Windows). A symbolic link ([`MockFiles::add_symlink`]) and a junction
/// ([`MockFiles::add_junction`]) point to a target path; a folder a volume is mounted
/// in ([`MockFiles::add_mount_point`]) is a junction to the root of that volume. A path
/// without a folder name, such as `E:\`, is the root of a volume.
/// [`MockFiles::exists`], [`MockFiles::is_dir`] and [`MockFiles::readable`] follow
/// links and junctions like the file system; a link whose target is missing counts as
/// missing, and nothing behind it can be read. The methods that change an entry or its
/// attributes act on the entry at the path itself, never on a link target: a path
/// through a link or junction (below one) is `InvalidInput` for
/// [`MockFiles::add_file`], [`MockFiles::add_dir`], [`MockFiles::modify`] and its
/// variants, [`MockFiles::touch`], [`MockFiles::remove`], [`MockFiles::set_hidden`],
/// [`MockFiles::set_system`], [`MockFiles::set_online_only`],
/// [`MockFiles::set_package`] and the methods that add links; use the path at the
/// target. [`MockFiles::add_file`] and [`MockFiles::add_dir`] also refuse the path of a
/// link itself. Attributes are kept until the entry is removed or replaced.
#[derive(Default)]
pub struct MockFiles {
    state: Mutex<FilesState>,
}

impl MockFiles {
    /// Folder that holds the fixture files in [`MockFiles::fixtures`], in the form of
    /// the current platform ([`fixtures::fixture_path`]).
    #[cfg(windows)]
    pub const FIXTURE_FOLDER: &'static str = r"C:\Ablage";
    /// Folder that holds the fixture files in [`MockFiles::fixtures`], in the form of
    /// the current platform ([`fixtures::fixture_path`]).
    #[cfg(not(windows))]
    pub const FIXTURE_FOLDER: &'static str = "/Ablage";

    /// No files.
    pub fn new() -> Self {
        Self::default()
    }

    /// The seven fixture documents as files in [`MockFiles::FIXTURE_FOLDER`], matching
    /// the sources in `documents.json`.
    pub fn fixtures() -> Self {
        let files = Self::new();
        for name in fixtures::documents().into_keys() {
            files
                .add_file(&Path::new(Self::FIXTURE_FOLDER).join(name))
                .expect("fixture paths are absolute");
        }
        files
    }

    fn lock(&self) -> MutexGuard<'_, FilesState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state, locked, after checking that `path` does not lead through a link or
    /// junction (`InvalidInput` otherwise); with the path key of `path`.
    fn entry_state(&self, path: &Path) -> Result<(MutexGuard<'_, FilesState>, String)> {
        let key = path_key(path)?;
        let state = self.lock();
        if state.through_link(&key) {
            return Err(Self::below_link_error(path));
        }
        Ok((state, key))
    }

    fn update(&self, path: &Path, change: impl FnOnce(&mut FileEntry)) -> Result<()> {
        let (mut state, key) = self.entry_state(path)?;
        if let Some(entry) = state.files.get_mut(&key) {
            change(entry);
        }
        Ok(())
    }

    fn set_attribute(&self, path: &Path, change: impl FnOnce(&mut Attributes)) -> Result<()> {
        let (mut state, key) = self.entry_state(path)?;
        change(state.attributes.entry(key).or_default());
        Ok(())
    }

    fn below_link_error(path: &Path) -> Error {
        Error::InvalidInput(format!(
            "path lies at or below a link or junction: {}",
            path.display()
        ))
    }

    /// Creates a file (or resets an existing one to its first version) with a size of
    /// 1000 bytes and a fixed modification time. A path at or below a link or junction
    /// is `InvalidInput`.
    pub fn add_file(&self, path: &Path) -> Result<()> {
        let path = canonical_path(path)?;
        let key = path_key(&path)?;
        let entry = FileEntry {
            path: path.clone(),
            version: 0,
            size: 1000,
            modified: START,
        };
        let mut state = self.lock();
        if state.below_link(&key) {
            return Err(Self::below_link_error(&path));
        }
        state.files.insert(key, entry);
        Ok(())
    }

    /// Changes the content of a file: its hash changes, it grows by one byte and its
    /// modification time moves forward by a minute.
    /// A path through a link or junction is `InvalidInput`.
    pub fn modify(&self, path: &Path) -> Result<()> {
        self.update(path, |e| {
            e.version += 1;
            e.size += 1;
            e.modified = Timestamp(e.modified.0 + 60_000);
        })
    }

    /// Creates a directory (empty unless files are added below it). A path at or below
    /// a link or junction is `InvalidInput`.
    pub fn add_dir(&self, path: &Path) -> Result<()> {
        let path = canonical_path(path)?;
        let key = path_key(&path)?;
        let mut state = self.lock();
        if state.below_link(&key) {
            return Err(Self::below_link_error(&path));
        }
        state.dirs.insert(key, path);
        Ok(())
    }

    /// Changes the content and size of a file but keeps its modification time.
    /// A path through a link or junction is `InvalidInput`.
    pub fn modify_keeping_time(&self, path: &Path) -> Result<()> {
        self.update(path, |e| {
            e.version += 1;
            e.size += 1;
        })
    }

    /// Changes the content of a file but keeps size and modification time, like a
    /// tool that restores timestamps. The case the shortcut cannot see. A path through
    /// a link or junction is `InvalidInput`.
    pub fn modify_keeping_metadata(&self, path: &Path) -> Result<()> {
        self.update(path, |e| e.version += 1)
    }

    /// Moves the modification time forward by a minute without changing the content.
    /// A path through a link or junction is `InvalidInput`.
    pub fn touch(&self, path: &Path) -> Result<()> {
        self.update(path, |e| e.modified = Timestamp(e.modified.0 + 60_000))
    }

    /// Deletes a file, a link or a junction (not its target), or a directory with
    /// everything below it, together with their attributes. A path through a link or
    /// junction is `InvalidInput`.
    pub fn remove(&self, path: &Path) -> Result<()> {
        let (mut state, key) = self.entry_state(path)?;
        state.clear(&key);
        Ok(())
    }

    /// Makes a directory and everything below it unreadable or readable again.
    pub fn set_reachable(&self, dir: &Path, reachable: bool) -> Result<()> {
        let key = path_key(dir)?;
        let mut state = self.lock();
        if reachable {
            state.unreachable.remove(&key);
        } else {
            state.unreachable.insert(key);
        }
        Ok(())
    }

    /// `true` if `dir` can be read: neither it nor a directory above it is unreachable,
    /// also on the way through links and junctions, and no link or junction on the way
    /// points to nothing.
    pub fn readable(&self, dir: &Path) -> bool {
        let Ok(path) = canonical_path(dir) else {
            return false;
        };
        let state = self.lock();
        state
            .resolve(&path, 0)
            .is_some_and(|r| !r.dangling && !r.visited.iter().any(|k| state.covered(k)))
    }

    /// `true` if `path` is a directory (see the type docs), following links and
    /// junctions.
    pub fn is_dir(&self, path: &Path) -> bool {
        let state = self.lock();
        state
            .resolved_key(path)
            .is_some_and(|key| state.is_dir_key(&key))
    }

    /// `true` if `path` is a file or a directory, following links and junctions.
    pub fn exists(&self, path: &Path) -> bool {
        let state = self.lock();
        state
            .resolved_key(path)
            .is_some_and(|key| state.exists_key(&key))
    }

    /// Number of content hashes computed so far.
    pub fn hash_count(&self) -> usize {
        self.lock().hashes
    }

    /// Sets or clears the attribute hidden of the entry at `path` (for a link or
    /// junction: of the link itself, not of its target). A path through a link or
    /// junction is `InvalidInput`.
    pub fn set_hidden(&self, path: &Path, hidden: bool) -> Result<()> {
        self.set_attribute(path, |a| a.hidden = hidden)
    }

    /// Sets or clears the attribute system of the entry at `path` (for a link or
    /// junction: of the link itself, not of its target). A path through a link or
    /// junction is `InvalidInput`.
    pub fn set_system(&self, path: &Path, system: bool) -> Result<()> {
        self.set_attribute(path, |a| a.system = system)
    }

    /// Marks the content of the file at `path` as only available online (a placeholder
    /// of a cloud storage; on macOS a dataless file) or as local again. Size,
    /// modification time and content stay; the mock still hashes such a file when it is
    /// asked to. A path through a link or junction is `InvalidInput`.
    pub fn set_online_only(&self, path: &Path, online_only: bool) -> Result<()> {
        self.set_attribute(path, |a| a.online_only = online_only)
    }

    /// Marks the folder at `path` as a package of macOS (a folder the Finder shows as one
    /// file, such as `Fotos.photoslibrary` or `Rechner.app`) or as an ordinary folder
    /// again. A package below a watched folder is skipped like a hidden folder (ADR
    /// 0313). A path through a link or junction is `InvalidInput`.
    pub fn set_package(&self, path: &Path, package: bool) -> Result<()> {
        self.set_attribute(path, |a| a.package = package)
    }

    /// Whether a name that starts with `.` (such as `.git` or `.DS_Store`) counts as
    /// hidden, as on macOS (ADR 0313). The default is `false` on Windows, where only the
    /// attribute counts, and `true` on every other platform.
    pub fn dot_names_hidden(&self) -> bool {
        self.lock().dot_names_hidden()
    }

    /// Switches the rule of [`MockFiles::dot_names_hidden`], to test the rule of the
    /// other platform. Takes effect with the next listing.
    pub fn set_dot_names_hidden(&self, hidden: bool) {
        self.lock().dot_names_hidden = Some(hidden);
    }

    fn add_link(&self, path: &Path, target: &Path, kind: LinkKind) -> Result<()> {
        let path = canonical_path(path)?;
        let target = canonical_path(target)?;
        let key = path_key(&path)?;
        let mut state = self.lock();
        if state.links.keys().any(|l| key_within(&key, l) && *l != key) {
            return Err(Self::below_link_error(&path));
        }
        state.clear(&key);
        state.links.insert(key, LinkEntry { path, target, kind });
        Ok(())
    }

    /// Creates a symbolic link at `path` to `target` (a file or a folder, which need
    /// not exist), replacing whatever was at `path` with its attributes. A path below a
    /// link or junction is `InvalidInput`.
    pub fn add_symlink(&self, path: &Path, target: &Path) -> Result<()> {
        self.add_link(path, target, LinkKind::Symlink)
    }

    /// Creates a junction at `path` to the folder `target` (which need not exist),
    /// replacing whatever was at `path` with its attributes. A path below a link or
    /// junction is `InvalidInput`.
    pub fn add_junction(&self, path: &Path, target: &Path) -> Result<()> {
        self.add_link(path, target, LinkKind::Junction)
    }

    /// Mounts the volume with the root `volume` (such as `F:\`) in the folder at
    /// `folder`: a junction to the root of that volume. A `volume` that is not the root
    /// of a volume is `InvalidInput`.
    pub fn add_mount_point(&self, folder: &Path, volume: &Path) -> Result<()> {
        if !Self::is_volume_root(volume) {
            return Err(Error::InvalidInput(format!(
                "not the root of a volume: {}",
                volume.display()
            )));
        }
        self.add_link(folder, volume, LinkKind::Junction)
    }

    /// `true` if `path` is absolute and names no folder, such as `E:\` or `/`; on macOS
    /// also a mounted volume `/Volumes/<name>`.
    pub(crate) fn is_volume_root(path: &Path) -> bool {
        let Ok(path) = canonical_path(path) else {
            return false;
        };
        let names: Vec<Component<'_>> = path
            .components()
            .filter(|c| matches!(c, Component::Normal(_)))
            .collect();
        match names.as_slice() {
            [] => true,
            [Component::Normal(volumes), _] => cfg!(not(windows)) && *volumes == "Volumes",
            _ => false,
        }
    }

    /// `true` if a link or junction on `path` points to nothing, with no unreachable
    /// directory on the way: the path is missing rather than unreadable.
    pub(crate) fn dangling(&self, path: &Path) -> bool {
        let Ok(path) = canonical_path(path) else {
            return false;
        };
        let state = self.lock();
        state
            .resolve(&path, 0)
            .is_some_and(|r| r.dangling && !r.visited.iter().any(|k| state.covered(k)))
    }

    /// `path` with every link and junction resolved (the target need not exist); `None`
    /// for a loop of links.
    pub(crate) fn resolve(&self, path: &Path) -> Option<PathBuf> {
        let path = canonical_path(path).ok()?;
        Some(self.lock().resolve(&path, 0)?.path)
    }

    /// The resolved target of the junction at `junction` if it is an existing
    /// directory; `None` if it is missing or a loop.
    pub(crate) fn junction_target(&self, junction: &Path) -> Option<PathBuf> {
        let path = canonical_path(junction).ok()?;
        let state = self.lock();
        let resolved = state.resolve(&path, 0)?;
        let key = path_key(&resolved.path).ok()?;
        (!resolved.dangling && state.is_dir_key(&key)).then_some(resolved.path)
    }

    /// The entries directly in the directory `dir` (no link resolved), sorted by path
    /// key: the order of their names.
    pub(crate) fn entries(&self, dir: &Path) -> Vec<DirEntry> {
        let Ok(dir_key) = path_key(dir) else {
            return Vec::new();
        };
        let depth = Path::new(&dir_key).components().count();
        let state = self.lock();
        let all = state
            .files
            .iter()
            .map(|(k, e)| (k, &e.path, EntryKind::File))
            .chain(state.dirs.iter().map(|(k, p)| (k, p, EntryKind::Dir)))
            .chain(state.links.iter().map(|(k, l)| {
                let kind = match l.kind {
                    LinkKind::Symlink => EntryKind::Symlink,
                    LinkKind::Junction => EntryKind::Junction,
                };
                (k, &l.path, kind)
            }));
        let mut found: BTreeMap<String, DirEntry> = BTreeMap::new();
        for (key, path, kind) in all {
            if *key == dir_key || !key_within(key, &dir_key) {
                continue;
            }
            let child_key: PathBuf = Path::new(key).components().take(depth + 1).collect();
            let child_key = child_key.to_string_lossy().into_owned();
            let Some(name) = path.components().nth(depth) else {
                continue;
            };
            let exact = child_key == *key;
            let entry = found.entry(child_key).or_insert_with(|| DirEntry {
                name: name.as_os_str().to_owned(),
                path: path.components().take(depth + 1).collect(),
                kind: EntryKind::Dir,
                hidden: false,
                system: false,
            });
            if exact {
                entry.kind = kind;
            }
        }
        for (key, entry) in &mut found {
            if let Some(attributes) = state.attributes.get(key) {
                entry.hidden = attributes.hidden || attributes.package;
                entry.system = attributes.system;
            }
            if state.dot_names_hidden() && entry.name.as_encoded_bytes().starts_with(b".") {
                entry.hidden = true;
            }
        }
        found.into_values().collect()
    }

    /// `true` if the content of the file at `path` (links resolved) is only available
    /// online.
    pub(crate) fn online_only(&self, path: &Path) -> bool {
        let state = self.lock();
        state
            .resolved_key(path)
            .and_then(|key| state.attributes.get(&key).map(|a| a.online_only))
            .unwrap_or(false)
    }

    /// Size and modification time of a file (links resolved).
    pub(crate) fn metadata(&self, path: &Path) -> Result<Option<(u64, Timestamp)>> {
        path_key(path)?;
        let state = self.lock();
        Ok(state
            .resolved_key(path)
            .and_then(|key| state.files.get(&key).map(|e| (e.size, e.modified))))
    }

    /// Content hash of a file (links resolved) in the format of a SHA-256:
    /// [`placeholder_hash`] of its path for the first version, derived from it for later
    /// versions. Counted.
    pub(crate) fn hash(&self, path: &Path) -> Result<Option<String>> {
        path_key(path)?;
        let file = {
            let mut state = self.lock();
            state.hashes += 1;
            state
                .resolved_key(path)
                .and_then(|key| state.files.get(&key).map(|e| (e.path.clone(), e.version)))
        };
        file.map(|(path, v)| match v {
            0 => placeholder_hash(&path),
            v => placeholder_hash(&path.join(format!("version-{v}"))),
        })
        .transpose()
    }
}
