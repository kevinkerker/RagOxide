//! The listing of one run: which files to process and what was seen on the way, with
//! the rules for skipped entries, junctions decided in rounds and symbolic links (trait
//! `Ingestor`, ADR 0173 to 0175, 0188 to 0190, 0194).
//!
//! Runs synchronously on a blocking thread; it only reads the file system.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use kb_core::{CancellationToken, DocumentFormat, Error, Result, Settings, path_key};

use crate::fs::{self, EntryKind, FileMeta};

/// `true` if the path key `child` equals `parent` or lies below it (whole components).
pub(crate) fn key_within(child: &str, parent: &str) -> bool {
    Path::new(child).starts_with(Path::new(parent))
}

/// What a run saw at a path below a watched folder, by the path through junctions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    /// A directory that was listed.
    Listed,
    /// A directory that could not be read, or a followed junction whose target is
    /// missing or cannot be read: the documents below it stay.
    Unreadable,
    /// A skipped entry or an excluded path: nothing below it is read.
    Skipped,
    /// A file that is not skipped.
    File,
}

/// A supported file in scope that is not skipped.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    /// Path through junctions, canonical.
    pub(crate) path: PathBuf,
    pub(crate) key: String,
    pub(crate) meta: FileMeta,
}

/// A junction found while listing, before the decision of its round.
struct FoundJunction {
    /// Path through the junction.
    path: PathBuf,
    key: String,
    /// Path key of the resolved folder that holds the junction.
    holder: String,
    /// Resolved target, `None` if it is missing.
    target: Option<PathBuf>,
    /// The kind of the entry could not be read (`EntryKind::Unknown`): nothing below it
    /// is read, but it holds its target like a followed junction (ADR 0259).
    unknown: bool,
}

/// A watched folder as step 1 found it.
pub(crate) struct WatchedFolder {
    /// Canonical path as configured.
    pub(crate) path: PathBuf,
    pub(crate) key: String,
    /// `true` if it could be listed.
    pub(crate) available: bool,
    /// `true` if it exists but cannot be read (kind `Io`).
    pub(crate) unreadable: bool,
}

/// The result of listing every watched folder.
pub(crate) struct Survey<'a> {
    settings: &'a Settings,
    cancel: &'a CancellationToken,
    /// Path keys of the watched folders as configured.
    watched: BTreeSet<String>,
    /// Path keys of the resolved watched folders.
    watched_resolved: Vec<String>,
    /// Path keys of the resolved exclusions.
    excluded_resolved: Vec<String>,
    /// Path keys of the targets of followed junctions.
    targets: Vec<String>,
    /// Path keys of the resolved folders entered through a followed junction.
    entered: BTreeSet<String>,
    /// Path keys of the targets held by an entry of unknown kind (ADR 0259): neither
    /// they nor anything in them is entered through another junction in this run.
    held: Vec<String>,
    /// What was seen, by path key of the path through junctions.
    seen: BTreeMap<String, Seen>,
    /// Files to process, each path key once (F7: the canonical path that comes first
    /// byte-wise).
    pub(crate) present: Vec<Found>,
    /// Followed junctions: path through the junction (for watching its target).
    pub(crate) followed: Vec<PathBuf>,
}

impl<'a> Survey<'a> {
    /// Lists every available watched folder, then decides on junctions round by round.
    pub(crate) fn run(
        settings: &'a Settings,
        folders: &[WatchedFolder],
        cancel: &'a CancellationToken,
    ) -> Result<Self> {
        let resolved_keys = |paths: &[PathBuf]| -> Vec<String> {
            paths
                .iter()
                .filter_map(|p| {
                    let resolved = fs::resolve(p).unwrap_or_else(|| p.clone());
                    path_key(&resolved).ok()
                })
                .collect()
        };
        let mut survey = Self {
            settings,
            cancel,
            watched: settings
                .watched_folders
                .iter()
                .filter_map(|f| path_key(f).ok())
                .collect(),
            watched_resolved: resolved_keys(&settings.watched_folders),
            excluded_resolved: resolved_keys(&settings.excluded),
            targets: Vec::new(),
            entered: BTreeSet::new(),
            held: Vec::new(),
            seen: BTreeMap::new(),
            present: Vec::new(),
            followed: Vec::new(),
        };

        // Round 0: the watched folders themselves, without passing a junction.
        let mut found = Vec::new();
        for folder in folders {
            if folder.unreadable || (folder.available && folder.path.to_str().is_none()) {
                // Unreadable, or nothing below it is read (name not valid Unicode).
                survey.seen.insert(folder.key.clone(), Seen::Unreadable);
                continue;
            }
            if !folder.available {
                continue;
            }
            let Some(physical) = fs::resolve(&folder.path) else {
                continue;
            };
            survey.walk(&folder.path, &physical, false, &mut found)?;
        }
        // Round n + 1: the junctions found below a target entered in round n.
        while !found.is_empty() {
            let round = std::mem::take(&mut found);
            survey.decide(round, &mut found)?;
        }

        // F7: of files with the same path key, the canonical path first byte-wise.
        survey.present.sort_by(|a, b| {
            a.key
                .cmp(&b.key)
                .then_with(|| a.path.as_os_str().cmp(b.path.as_os_str()))
        });
        survey
            .present
            .dedup_by(|later, first| later.key == first.key);
        Ok(survey)
    }

    fn check_cancel(&self) -> Result<()> {
        if self.cancel.is_cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }

    /// `true` if, below a followed target, the entry at the resolved `path` is not
    /// entered: it is or lies in a watched folder or an exclusion, or it is a target
    /// entered before.
    fn covered(&self, path: &Path) -> bool {
        let Ok(key) = path_key(path) else {
            return true;
        };
        self.watched_resolved.iter().any(|w| key_within(&key, w))
            || self.excluded_resolved.iter().any(|e| key_within(&key, e))
            || self.targets.contains(&key)
    }

    /// Lists the directory `logical` (at the resolved path `physical`) in depth, by name.
    fn walk(
        &mut self,
        logical: &Path,
        physical: &Path,
        below_target: bool,
        found: &mut Vec<FoundJunction>,
    ) -> Result<()> {
        self.check_cancel()?;
        let key = path_key(logical)?;
        if self.seen.contains_key(&key) {
            return Ok(());
        }
        let mut entries = match fs::list(physical, self.cancel) {
            Ok(entries) => entries,
            Err(_) if self.cancel.is_cancelled() => return Err(Error::Cancelled),
            Err(_) => {
                self.seen.insert(key, Seen::Unreadable);
                return Ok(());
            }
        };
        let physical_key = path_key(physical)?;
        self.seen.insert(key, Seen::Listed);
        if below_target {
            self.entered.insert(physical_key.clone());
        }
        // By name (path key), equal keys byte-wise.
        let mut keyed: Vec<(String, fs::Entry)> = Vec::with_capacity(entries.len());
        for entry in entries.drain(..) {
            let child = logical.join(&entry.name);
            keyed.push((path_key(&child)?, entry));
        }
        keyed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));

        for (child_key, entry) in keyed {
            self.check_cancel()?;
            let child = logical.join(&entry.name);
            if self.watched.contains(&child_key) {
                // A watched folder is read as such, never as an entry below another.
                continue;
            }
            let name = entry.name.to_str();
            // Rules that hold whatever the kind of a link is.
            let passed_over =
                !self.settings.in_scope(&child) || name.is_none() || entry.hidden || entry.system;
            if !passed_over && entry.kind == EntryKind::Unknown {
                // Junction or symbolic link, the check could not tell: like a folder that
                // cannot be read, the documents below it stay. Its target, resolved
                // without opening the entry itself, is decided in the round like that
                // of a junction (ADR 0259).
                self.seen
                    .entry(child_key.clone())
                    .or_insert(Seen::Unreadable);
                found.push(FoundJunction {
                    target: fs::junction_target(&entry.path),
                    path: child,
                    key: child_key,
                    holder: physical_key.clone(),
                    unknown: true,
                });
                continue;
            }
            let skipped = passed_over
                || entry.kind == EntryKind::Symlink
                || (entry.kind == EntryKind::File && name.is_some_and(|n| n.starts_with("~$")))
                || (below_target && entry.kind != EntryKind::Junction && self.covered(&entry.path));
            if skipped {
                self.seen.entry(child_key).or_insert(Seen::Skipped);
                continue;
            }
            match entry.kind {
                EntryKind::File => {
                    self.seen.entry(child_key.clone()).or_insert(Seen::File);
                    if DocumentFormat::from_path(&child).is_some() {
                        self.present.push(Found {
                            path: child,
                            key: child_key,
                            meta: entry.meta,
                        });
                    }
                }
                EntryKind::Dir => self.walk(&child, &entry.path, below_target, found)?,
                EntryKind::Junction => found.push(FoundJunction {
                    target: fs::junction_target(&entry.path),
                    path: child,
                    key: child_key,
                    holder: physical_key.clone(),
                    unknown: false,
                }),
                EntryKind::Symlink | EntryKind::Unknown => {}
            }
        }
        Ok(())
    }

    /// Decides on the junctions of one round and lists the targets it follows; the
    /// junctions found there go to `found`, for the next round.
    fn decide(&mut self, round: Vec<FoundJunction>, found: &mut Vec<FoundJunction>) -> Result<()> {
        let mut remaining: Vec<(String, PathBuf, FoundJunction)> = Vec::new();
        for junction in round {
            let Some(target) = junction.target.clone() else {
                // Missing target: followed, a directory that could not be read. An entry
                // of unknown kind without a target holds nothing.
                self.seen.insert(junction.key, Seen::Unreadable);
                continue;
            };
            let t = path_key(&target)?;
            let skip = self.watched_resolved.iter().any(|w| key_within(&t, w))
                || self.excluded_resolved.iter().any(|e| key_within(&t, e))
                || key_within(&junction.holder, &t)
                || self.entered.contains(&t)
                || self.held.iter().any(|h| key_within(&t, h))
                || fs::is_volume_root(&target);
            if skip {
                // An entry of unknown kind stays a folder that cannot be read.
                if !junction.unknown {
                    self.seen.insert(junction.key, Seen::Skipped);
                }
            } else {
                remaining.push((t, target, junction));
            }
        }
        // Of junctions with the same target, the smallest path key is followed.
        remaining.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.2.key.cmp(&b.2.key)));
        let mut winners: Vec<(String, PathBuf, FoundJunction)> = Vec::new();
        for candidate in remaining {
            if winners.last().is_some_and(|w| w.0 == candidate.0) {
                if !candidate.2.unknown {
                    self.seen.insert(candidate.2.key, Seen::Skipped);
                }
            } else {
                winners.push(candidate);
            }
        }
        // Outer targets first: a target in a folder entered through another junction of
        // the round is not followed.
        winners.sort_by_cached_key(|w| (Path::new(&w.0).components().count(), w.0.clone()));
        for (t, target, junction) in winners {
            if self.entered.contains(&t) || self.held.iter().any(|h| key_within(&t, h)) {
                if !junction.unknown {
                    self.seen.insert(junction.key, Seen::Skipped);
                }
                continue;
            }
            if junction.unknown {
                // Holds its target for this run; nothing below it is read.
                self.targets.push(t.clone());
                self.held.push(t);
                continue;
            }
            self.targets.push(t);
            self.followed.push(junction.path.clone());
            self.walk(&junction.path, &target, true, found)?;
        }
        Ok(())
    }

    /// `true` if the document at `path` is gone (step 3): a watched folder holding it
    /// was listed, and on the way down a skipped entry or the absence of the next part
    /// was seen, with no directory on the way that could not be read.
    pub(crate) fn gone(&self, path: &Path) -> bool {
        let Ok(key) = path_key(path) else {
            return false;
        };
        let Ok(path) = kb_core::canonical_path(path) else {
            return false;
        };
        let components: Vec<Component<'_>> = path.components().collect();
        for root in &self.watched {
            if !(key_within(&key, root) && key != *root)
                || self.seen.get(root) != Some(&Seen::Listed)
            {
                continue;
            }
            let depth = Path::new(root).components().count();
            // A path that is a listed directory now is no file: gone as well.
            let mut gone = true;
            for end in depth + 1..=components.len() {
                let prefix: PathBuf = components[..end].iter().collect();
                let Ok(prefix_key) = path_key(&prefix) else {
                    gone = false;
                    break;
                };
                match self.seen.get(&prefix_key) {
                    Some(Seen::Listed) => {}
                    Some(Seen::Unreadable) => {
                        gone = false;
                        break;
                    }
                    None | Some(Seen::Skipped | Seen::File) => break,
                }
            }
            if gone {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_within_compares_whole_components() {
        let key = |windows: &str| {
            kb_core::mock::fixtures::fixture_path(windows)
                .to_string_lossy()
                .into_owned()
        };
        assert!(key_within(&key(r"c:\w\a"), &key(r"c:\w")));
        assert!(key_within(&key(r"c:\w"), &key(r"c:\w")));
        assert!(!key_within(&key(r"c:\wa"), &key(r"c:\w")));
        assert!(!key_within(&key(r"c:\w"), &key(r"c:\w\a")));
    }
}
