//! Read-only access to the file system: listings with attributes, links and junctions,
//! resolved paths, folder checks and hashing. Nothing here writes, creates, renames or
//! deletes a file (F13).

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use kb_core::{CancellationToken, ErrorKind, Timestamp, canonical_path, content_hash};

/// Attribute hidden (`FILE_ATTRIBUTE_HIDDEN`).
#[cfg(windows)]
pub(crate) const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0000_0002;
/// Attribute system (`FILE_ATTRIBUTE_SYSTEM`).
#[cfg(windows)]
pub(crate) const FILE_ATTRIBUTE_SYSTEM: u32 = 0x0000_0004;
/// The content is not available locally (`FILE_ATTRIBUTE_OFFLINE`).
#[cfg(windows)]
pub(crate) const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
/// Opening the file fetches it (`FILE_ATTRIBUTE_RECALL_ON_OPEN`).
#[cfg(windows)]
pub(crate) const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
/// Reading the data fetches it, e.g. cloud placeholders
/// (`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`).
#[cfg(windows)]
pub(crate) const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

/// macOS: the Finder does not show the entry (`UF_HIDDEN` in `sys/stat.h` of the SDK).
#[cfg(target_os = "macos")]
pub(crate) const UF_HIDDEN: u32 = 0x0000_8000;
/// macOS: the content is not stored locally and reading it fetches it, e.g. iCloud
/// Drive (`SF_DATALESS` in `sys/stat.h` of the SDK).
#[cfg(target_os = "macos")]
pub(crate) const SF_DATALESS: u32 = 0x4000_0000;

/// Extensions of the folders passed over as packages outside Windows (ADR 0313, 0314),
/// compared without regard to case: what the Finder shows as one file in the common
/// cases. A package with another extension is read like a folder; a plain folder with
/// one of these extensions is passed over.
#[cfg(not(windows))]
pub(crate) const PACKAGE_EXTENSIONS: [&str; 16] = [
    "app",
    "bundle",
    "framework",
    "plugin",
    "kext",
    "photoslibrary",
    "musiclibrary",
    "tvlibrary",
    "fcpbundle",
    "logicx",
    "pages",
    "numbers",
    "key",
    "rtfd",
    "xcodeproj",
    "xcworkspace",
];

/// Links resolved in a row before a path counts as a loop.
const MAX_LINK_HOPS: usize = 32;

/// `true` if the content of a file with these attributes is only available online, so
/// that reading it would download it (ADR 0174).
#[cfg(windows)]
pub(crate) fn only_online(attributes: u32) -> bool {
    attributes
        & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_OFFLINE)
        != 0
}

/// `true` if a file with these flags (`st_flags`) is dataless, so that reading it would
/// download it (ADR 0174, 0313).
#[cfg(target_os = "macos")]
pub(crate) fn dataless(flags: u32) -> bool {
    flags & SF_DATALESS != 0
}

/// `true` if `name` ends in one of [`PACKAGE_EXTENSIONS`], whatever the case; a name
/// that is only an extension (`.app`) is no package.
#[cfg(not(windows))]
pub(crate) fn is_package_name(name: &OsStr) -> bool {
    Path::new(name)
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| {
            PACKAGE_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(ext))
        })
}

/// Size, modification time and whether the content is only online.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileMeta {
    pub(crate) size: u64,
    /// `None` if the file system does not report one.
    pub(crate) modified: Option<Timestamp>,
    pub(crate) online_only: bool,
}

impl FileMeta {
    /// The metadata of the file at `path`.
    fn of(path: &Path, metadata: &fs::Metadata) -> Self {
        Self {
            size: metadata.len(),
            modified: metadata.modified().ok().map(Timestamp::from_system_time),
            online_only: content_online(path, metadata),
        }
    }
}

#[cfg(windows)]
fn content_online(_path: &Path, metadata: &fs::Metadata) -> bool {
    only_online(attributes(metadata))
}

#[cfg(target_os = "macos")]
fn content_online(path: &Path, metadata: &fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    dataless(metadata.st_flags()) || marked_dataless(path)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn content_online(path: &Path, _metadata: &fs::Metadata) -> bool {
    marked_dataless(path)
}

/// Whether the entry `name` with `metadata` (of the entry itself, no link followed) is
/// hidden, and whether it has the attribute system. Windows: the attributes.
#[cfg(windows)]
fn hidden_and_system(_name: &OsStr, metadata: &fs::Metadata) -> (bool, bool) {
    let attributes = attributes(metadata);
    (
        attributes & FILE_ATTRIBUTE_HIDDEN != 0,
        attributes & FILE_ATTRIBUTE_SYSTEM != 0,
    )
}

/// Elsewhere (ADR 0313, 0314): a name that begins with a dot, on macOS the flag
/// `UF_HIDDEN`, and a folder that is a package; there is no system attribute.
#[cfg(not(windows))]
fn hidden_and_system(name: &OsStr, metadata: &fs::Metadata) -> (bool, bool) {
    #[cfg(target_os = "macos")]
    let flagged = {
        use std::os::macos::fs::MetadataExt;
        metadata.st_flags() & UF_HIDDEN != 0
    };
    #[cfg(not(target_os = "macos"))]
    let flagged = false;
    let hidden = name.as_encoded_bytes().starts_with(b".")
        || flagged
        || (metadata.is_dir() && is_package_name(name));
    (hidden, false)
}

/// Path keys of the files that count as dataless although the file system does not say
/// so (test support: a dataless file cannot be made without iCloud).
#[cfg(all(not(windows), feature = "test-support"))]
static DATALESS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Key of `path` for [`DATALESS`]: of the resolved path, so that a path through a link
/// such as `/tmp` names the same file.
#[cfg(all(not(windows), feature = "test-support"))]
fn dataless_key(path: &Path) -> Option<String> {
    let resolved = fs::canonicalize(path).ok()?;
    kb_core::path_key(&resolved).ok()
}

/// Lets the file at `path` count as dataless (`on`) or not (test support).
#[cfg(all(not(windows), feature = "test-support"))]
pub(crate) fn mark_dataless(path: &Path, on: bool) {
    let key = dataless_key(path).expect("key of the marked file");
    let mut marked = DATALESS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    marked.retain(|k| *k != key);
    if on {
        marked.push(key);
    }
}

/// `true` if the file at `path` was marked with `mark_dataless`.
#[cfg(all(not(windows), feature = "test-support"))]
fn marked_dataless(path: &Path) -> bool {
    let marked = DATALESS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if marked.is_empty() {
        return false;
    }
    dataless_key(path).is_some_and(|key| marked.contains(&key))
}

#[cfg(all(not(windows), not(feature = "test-support")))]
fn marked_dataless(_path: &Path) -> bool {
    false
}

/// Kind of a directory entry; links are not resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    File,
    Dir,
    Symlink,
    Junction,
    /// A symbolic link or junction whose kind could not be told (the check failed):
    /// counts as a folder that cannot be read.
    Unknown,
}

/// One entry of a listing, with the attributes of the entry itself.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) name: OsString,
    /// Path of the entry in the listed directory (no link resolved).
    pub(crate) path: PathBuf,
    pub(crate) kind: EntryKind,
    pub(crate) hidden: bool,
    pub(crate) system: bool,
    /// For files.
    pub(crate) meta: FileMeta,
}

#[cfg(windows)]
fn attributes(metadata: &fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes()
}

/// Attempts to read the kind of a reparse point that another handle holds open.
#[cfg(windows)]
const LINK_ATTEMPTS: u32 = 6;

/// `ERROR_SHARING_VIOLATION`.
#[cfg(windows)]
const SHARING_VIOLATION: i32 = 32;

/// Kind of the entry at `path`, which the file system reports as a name surrogate
/// (symbolic link or junction): decided by the kind of the reparse point, not by
/// `file_type()` alone, which reports both as `is_symlink`.
///
/// The crate `junction` opens the reparse point itself (not what it points to) without
/// sharing; the standard library offers no way to read the kind without `unsafe`. While
/// another handle holds the reparse point open (another run, another program), that
/// open fails with a sharing violation: it is tried again a few times. Any error other
/// than "not a junction" leaves the kind unknown, and the entry counts as a folder that
/// cannot be read, so the documents below it stay. Reading and listing through the
/// junction is never blocked by this check.
#[cfg(windows)]
fn link_kind(path: &Path) -> EntryKind {
    let path = verbatim(path);
    for attempt in 0..LINK_ATTEMPTS {
        match junction::get_target(&path) {
            Ok(_) => return EntryKind::Junction,
            Err(error) if is_not_mount_point(&error) => return EntryKind::Symlink,
            Err(error) if error.raw_os_error() == Some(SHARING_VIOLATION) => {
                #[cfg(feature = "test-support")]
                sharing_violation(&path, attempt);
                std::thread::sleep(std::time::Duration::from_millis(1 << attempt));
            }
            Err(_) => return EntryKind::Unknown,
        }
    }
    EntryKind::Unknown
}

/// Test hook for a failed attempt of [`link_kind`], see
/// [`crate::on_sharing_violation`]: path key and hook.
#[cfg(all(windows, feature = "test-support"))]
type SharingHook = (String, Box<dyn FnMut(u32) -> bool + Send>);

#[cfg(all(windows, feature = "test-support"))]
static SHARING_HOOKS: std::sync::Mutex<Vec<SharingHook>> = std::sync::Mutex::new(Vec::new());

/// Registers `hook` for the reparse point at `path` (test support).
#[cfg(all(windows, feature = "test-support"))]
pub(crate) fn on_sharing_violation(path: &Path, hook: Box<dyn FnMut(u32) -> bool + Send>) {
    let key = kb_core::path_key(path).expect("path key of the hooked path");
    SHARING_HOOKS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push((key, hook));
}

/// Calls the hook registered for `path`, if any, with the number of the failed attempt;
/// a hook that returns `true` is removed.
#[cfg(all(windows, feature = "test-support"))]
fn sharing_violation(path: &Path, attempt: u32) {
    let Ok(key) = kb_core::path_key(path) else {
        return;
    };
    let mut hooks = SHARING_HOOKS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(index) = hooks.iter().position(|(hooked, _)| *hooked == key)
        && (hooks[index].1)(attempt)
    {
        drop(hooks.remove(index));
    }
}

/// `true` for the error of `junction::get_target` (version 2.1.0) for a reparse point
/// that is not a junction or mount point, such as a symbolic link.
#[cfg(windows)]
fn is_not_mount_point(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::Other
        && error.raw_os_error().is_none()
        && error.to_string() == "not a reparse tag mount point"
}

#[cfg(not(windows))]
fn link_kind(_path: &Path) -> EntryKind {
    EntryKind::Symlink
}

/// `path` with the prefix `\\?\`, so that a path over 260 characters can be opened by
/// functions that do not add it themselves.
#[cfg(windows)]
fn verbatim(path: &Path) -> PathBuf {
    let Ok(path) = canonical_path(path) else {
        return path.to_path_buf();
    };
    let text = path.as_os_str().to_string_lossy();
    if text.len() < 240 || text.starts_with(r"\\") {
        return path;
    }
    let mut long = OsString::from(r"\\?\");
    long.push(path.as_os_str());
    PathBuf::from(long)
}

/// Lists `dir` (following a link or junction at `dir` itself, as listing does). Stops
/// with `Interrupted` when `cancel` is cancelled.
pub(crate) fn list(dir: &Path, cancel: &CancellationToken) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)? {
        if cancel.is_cancelled() {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        let entry = entry?;
        let file_type = entry.file_type()?;
        // The entry itself: on unix `DirEntry::metadata` follows no link.
        let metadata = entry.metadata()?;
        let (hidden, system) = hidden_and_system(&entry.file_name(), &metadata);
        let path = dir.join(entry.file_name());
        let kind = if file_type.is_symlink() {
            link_kind(&path)
        } else if file_type.is_dir() {
            EntryKind::Dir
        } else {
            EntryKind::File
        };
        let meta = FileMeta::of(&path, &metadata);
        entries.push(Entry {
            name: entry.file_name(),
            path,
            kind,
            hidden,
            system,
            meta,
        });
    }
    Ok(entries)
}

/// The resolved path of `path`: its final target with every junction and link
/// resolved, in canonical form. Works for missing and unreadable targets too (the part
/// that cannot be opened is resolved link by link); `None` for a loop of links.
pub(crate) fn resolve(path: &Path) -> Option<PathBuf> {
    resolve_hops(path, 0)
}

fn resolve_hops(path: &Path, hops: usize) -> Option<PathBuf> {
    if hops > MAX_LINK_HOPS {
        return None;
    }
    let path = canonical_path(path).ok()?;
    if let Ok(resolved) = fs::canonicalize(&path) {
        return canonical_path(&resolved).ok();
    }
    if let Ok(metadata) = fs::symlink_metadata(&path)
        && metadata.file_type().is_symlink()
        && let Ok(target) = fs::read_link(&path)
    {
        let target = if target.is_absolute() {
            target
        } else {
            path.parent()?.join(target)
        };
        return resolve_hops(&target, hops + 1);
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => Some(resolve_hops(parent, hops + 1)?.join(name)),
        _ => Some(path),
    }
}

/// The resolved target of the junction at `junction` if it exists; `None` if it is
/// missing or a loop. A target that exists but cannot be read is returned.
pub(crate) fn junction_target(junction: &Path) -> Option<PathBuf> {
    let target = resolve(junction)?;
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.is_dir() => Some(target),
        Ok(_) => None,
        Err(error) if is_not_found(&error) => None,
        Err(_) => Some(target),
    }
}

/// `true` if `path` names no folder, such as `C:\` or the root of a volume by its
/// GUID (`\\?\Volume{…}\`, what a mount point leads to); outside Windows `/` and a
/// mounted volume `/Volumes/<name>`, like `MockFiles`.
pub(crate) fn is_volume_root(path: &Path) -> bool {
    let Ok(path) = canonical_path(path) else {
        return false;
    };
    let mut names = path.components().filter_map(|c| match c {
        Component::Normal(name) => Some(name),
        _ => None,
    });
    match (names.next(), names.next(), names.next()) {
        (None, _, _) => true,
        (Some(volumes), Some(_), None) => cfg!(not(windows)) && volumes == "Volumes",
        _ => false,
    }
}

/// `true` for the errors that say a path does not exist.
pub(crate) fn is_not_found(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    ) || (cfg!(windows) && error.raw_os_error() == Some(3)) // ERROR_PATH_NOT_FOUND
}

/// What step 1 finds at a watched folder.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FolderState {
    Available,
    Unavailable { kind: ErrorKind, message: String },
}

/// Step 1: a watched folder must be a directory that can be listed.
pub(crate) fn check_folder(folder: &Path) -> FolderState {
    match fs::metadata(folder) {
        Err(error) if is_not_found(&error) => FolderState::Unavailable {
            kind: ErrorKind::NotFound,
            message: format!("folder does not exist: {}", folder.display()),
        },
        Err(error) => FolderState::Unavailable {
            kind: ErrorKind::Io,
            message: format!("cannot read folder {}: {error}", folder.display()),
        },
        Ok(metadata) if !metadata.is_dir() => FolderState::Unavailable {
            kind: ErrorKind::InvalidInput,
            message: format!("not a directory: {}", folder.display()),
        },
        Ok(_) => match fs::read_dir(folder) {
            Ok(_) => FolderState::Available,
            Err(error) => FolderState::Unavailable {
                kind: ErrorKind::Io,
                message: format!("cannot read folder {}: {error}", folder.display()),
            },
        },
    }
}

/// Whether something exists at `path`, following links like the file system:
/// `Some(false)` only if the file system says it is not there.
pub(crate) fn exists(path: &Path) -> Option<bool> {
    match fs::metadata(path) {
        Ok(_) => Some(true),
        Err(error) if is_not_found(&error) => Some(false),
        Err(_) => None,
    }
}

/// `true` if the directory `dir` can be listed.
pub(crate) fn readable(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok()
}

/// Size and modification time of the file at `path`, following links.
pub(crate) fn stat(path: &Path) -> io::Result<FileMeta> {
    fs::metadata(path).map(|m| FileMeta::of(path, &m))
}

/// A reader that stops with `Interrupted` once `cancel` is cancelled, checked before
/// every block.
struct CancelReader<'a, R> {
    inner: R,
    cancel: &'a CancellationToken,
}

impl<R: Read> Read for CancelReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.is_cancelled() {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        self.inner.read(buf)
    }
}

/// Hashes the file at `path` with [`content_hash`], streaming, opened for reading only
/// with the default sharing (others may read, write, rename and delete it meanwhile).
/// Stops with `Interrupted` when `cancel` is cancelled.
pub(crate) fn hash(path: &Path, cancel: &CancellationToken) -> io::Result<String> {
    let file = fs::File::open(path)?;
    content_hash(CancelReader {
        inner: io::BufReader::with_capacity(64 * 1024, file),
        cancel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn only_online_follows_the_three_attributes() {
        assert!(only_online(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS));
        assert!(only_online(FILE_ATTRIBUTE_RECALL_ON_OPEN));
        assert!(only_online(FILE_ATTRIBUTE_OFFLINE));
        assert!(only_online(
            FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_HIDDEN | 0x20
        ));
        // Archive, hidden, system, read-only, reparse point (a pinned placeholder):
        // the content is local.
        assert!(!only_online(0x20 | 0x1 | 0x400 | 0x0008_0000));
        assert!(!only_online(FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM));
        assert!(!only_online(0));
    }

    #[test]
    fn volume_roots_name_no_folder() {
        use kb_core::mock::fixtures::fixture_path;
        assert!(is_volume_root(&fixture_path(r"C:\")));
        assert!(!is_volume_root(&fixture_path(r"C:\Daten")));
    }

    /// The flag values of `sys/stat.h` in the macOS SDK.
    #[cfg(target_os = "macos")]
    #[test]
    fn flag_values_match_the_sdk() {
        assert_eq!(UF_HIDDEN, 0x0000_8000);
        assert_eq!(SF_DATALESS, 0x4000_0000);
    }

    /// H44-mac: only `SF_DATALESS` makes a file dataless.
    #[cfg(target_os = "macos")]
    #[test]
    fn dataless_follows_only_its_flag() {
        assert!(dataless(SF_DATALESS));
        assert!(dataless(SF_DATALESS | UF_HIDDEN | 0x20));
        // Hidden, compressed (`UF_COMPRESSED`), immutable (`UF_IMMUTABLE`), archived
        // (`SF_ARCHIVED`), restricted (`SF_RESTRICTED`): the content is local.
        assert!(!dataless(
            UF_HIDDEN | 0x20 | 0x2 | 0x0001_0000 | 0x0008_0000
        ));
        assert!(!dataless(0));
    }

    /// Plan B8: `/` and a mounted volume `/Volumes/<name>` name no folder, a folder on
    /// such a volume and `/Volumes` itself do.
    #[cfg(not(windows))]
    #[test]
    fn mounted_volumes_name_no_folder() {
        assert!(is_volume_root(Path::new("/")));
        assert!(is_volume_root(Path::new("/Volumes/USB-Stick")));
        assert!(is_volume_root(Path::new("/Volumes/USB-Stick/")));
        assert!(is_volume_root(Path::new("/Volumes/Macintosh HD/../Daten")));
        assert!(!is_volume_root(Path::new("/Volumes")));
        assert!(!is_volume_root(Path::new("/Volumes/USB-Stick/Ablage")));
        assert!(!is_volume_root(Path::new("/Users/Volumes")));
        assert!(!is_volume_root(Path::new("/Users/test")));
    }

    /// H43-mac, H44-mac on a real folder: the flags are read from the entry itself; a
    /// file with a package extension and a link to a package are no hidden folder (the
    /// link is passed over as a link); a plain file is not dataless.
    #[cfg(target_os = "macos")]
    #[test]
    fn listing_reads_dot_names_flags_and_packages() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for folder in [
            ".git",
            "Markiert",
            "Paket.app",
            "Fotos.PhotosLibrary",
            "Ordner",
        ] {
            fs::create_dir(root.join(folder)).unwrap();
        }
        for file in [".notizen.md", "versteckt.md", "Datei.app", "offen.md"] {
            fs::write(root.join(file), b"x").unwrap();
        }
        std::os::unix::fs::symlink(root.join("Paket.app"), root.join("Verweis")).unwrap();
        for name in ["Markiert", "versteckt.md"] {
            let status = std::process::Command::new("chflags")
                .arg("hidden")
                .arg(root.join(name))
                .status()
                .unwrap();
            assert!(status.success());
        }
        let entries = list(root, &CancellationToken::new()).unwrap();
        let hidden = |name: &str| {
            let entry = entries.iter().find(|e| e.name == name).unwrap();
            assert!(!entry.system, "{name}");
            assert!(!entry.meta.online_only, "{name}");
            entry.hidden
        };
        for name in [
            ".git",
            "Markiert",
            "Paket.app",
            "Fotos.PhotosLibrary",
            ".notizen.md",
            "versteckt.md",
        ] {
            assert!(hidden(name), "{name}");
        }
        for name in ["Ordner", "Datei.app", "offen.md", "Verweis"] {
            assert!(!hidden(name), "{name}");
        }
        let link = entries.iter().find(|e| e.name == "Verweis").unwrap();
        assert_eq!(link.kind, EntryKind::Symlink);
    }

    /// ADR 0314: every extension of the list, in any case; others and bare extensions
    /// are no package.
    #[cfg(not(windows))]
    #[test]
    fn package_names_follow_the_list() {
        assert_eq!(PACKAGE_EXTENSIONS.len(), 16);
        for ext in PACKAGE_EXTENSIONS {
            assert!(is_package_name(OsStr::new(&format!("Name.{ext}"))), "{ext}");
            let upper = format!("Name.{}", ext.to_uppercase());
            assert!(is_package_name(OsStr::new(&upper)), "{upper}");
        }
        for name in [
            "Fotos.Photoslibrary",
            "Projekt.APP",
            "Bericht.rtfd",
            "a.b.pages",
        ] {
            assert!(is_package_name(OsStr::new(name)), "{name}");
        }
        for name in [
            "Projekt",
            "Projekt.apps",
            "Projekt.app.bak",
            "app",
            ".app",
            "Notizen.md",
            "Schlüssel",
            "keynote.keys",
        ] {
            assert!(!is_package_name(OsStr::new(name)), "{name}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn volume_roots_in_windows_spellings_name_no_folder() {
        assert!(is_volume_root(Path::new(r"\\?\C:\")));
        assert!(is_volume_root(Path::new(
            r"\\?\Volume{a3e53843-cbad-4b40-9f64-bda43d07c4c0}\"
        )));
        assert!(!is_volume_root(Path::new(r"\\server\share\x")));
    }
}
