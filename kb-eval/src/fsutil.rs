//! Atomic writing of results and removing personal data from texts.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Writes `bytes` to `path` atomically: into a temporary file in the same folder, then
/// renamed over `path`. After an error or a cancel the old file or the new one is there
/// in full, never a part (F-N5).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_with(path, bytes, |file, bytes| file.write_all(bytes))
}

/// [`write_atomic`] with the writing step given, so that a test can let it fail
/// half-way. The temporary file is removed when `write` fails.
pub fn write_atomic_with(
    path: &Path,
    bytes: &[u8],
    write: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = folder.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = File::create(&temp)?;
        write(&mut file, bytes)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Replaces known folders, the user and computer name, and any remaining drive path in
/// texts that go into a result (F-N12: no absolute paths, user or computer names).
#[derive(Debug, Clone, Default)]
pub struct Scrubber {
    roots: Vec<(String, String)>,
    names: Vec<(String, String)>,
}

impl Scrubber {
    /// A scrubber for the folders `roots` (each with the placeholder that replaces it)
    /// and the user and computer name from the environment.
    pub fn new(roots: &[(PathBuf, &str)]) -> Self {
        let mut list = Vec::new();
        for (path, placeholder) in roots {
            let text = path.to_string_lossy().into_owned();
            if text.len() < 3 {
                continue;
            }
            list.push((text.replace('/', "\\"), (*placeholder).to_owned()));
            list.push((text.replace('\\', "/"), (*placeholder).to_owned()));
        }
        list.sort_by_key(|(text, _)| std::cmp::Reverse(text.len()));
        let mut names = Vec::new();
        for (variable, placeholder) in [
            ("USERNAME", "<user>"),
            ("COMPUTERNAME", "<computer>"),
            ("USER", "<user>"),
        ] {
            if let Ok(value) = std::env::var(variable)
                && value.chars().count() >= 3
            {
                names.push((value, placeholder.to_owned()));
            }
        }
        Self { roots: list, names }
    }

    /// `text` without the folders, names and drive paths.
    pub fn scrub(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (needle, placeholder) in self.roots.iter().chain(self.names.iter()) {
            out = replace_ignore_ascii_case(&out, needle, placeholder);
        }
        strip_drives(&out)
    }
}

/// Replaces every occurrence of `needle`, ignoring ASCII case.
fn replace_ignore_ascii_case(text: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    let hay = text.to_ascii_lowercase();
    let pattern = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut from = 0;
    while let Some(found) = hay[from..].find(&pattern) {
        let start = from + found;
        let end = start + pattern.len();
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            from = start + 1;
            while from < hay.len() && !hay.is_char_boundary(from) {
                from += 1;
            }
            continue;
        }
        out.push_str(&text[last..start]);
        out.push_str(with);
        last = end;
        from = end;
    }
    out.push_str(&text[last..]);
    out
}

/// Replaces `X:\` and `X:/` (a drive letter after a non-letter) with `<drive>\`.
fn strip_drives(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts_drive = c.is_ascii_alphabetic()
            && (i == 0 || !chars[i - 1].is_alphanumeric())
            && chars.get(i + 1) == Some(&':')
            && matches!(chars.get(i + 2), Some('\\' | '/'));
        if starts_drive {
            out.push_str("<drive>\\");
            i += 3;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrubs_folders_and_drives() {
        let s = Scrubber::new(&[(PathBuf::from(r"D:\Data\Corpus\documents"), "<corpus>")]);
        assert_eq!(
            s.scrub(r"no mock document for d:\data\corpus\documents\a.pdf"),
            r"no mock document for <corpus>\a.pdf"
        );
        assert_eq!(
            s.scrub(r"cannot open E:\x and f:/y"),
            r"cannot open <drive>\x and <drive>\y"
        );
        assert_eq!(s.scrub("ratio 3:1 a:b"), "ratio 3:1 a:b");
        assert!(!s.scrub(r"\\?\C:\Users\x").contains(":\\"));
    }

    #[test]
    fn atomic_write_keeps_the_old_file_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run.json");
        write_atomic(&path, b"old complete").unwrap();
        let error = write_atomic_with(&path, b"new content that breaks", |file, bytes| {
            file.write_all(&bytes[..5])?;
            Err(io::Error::other("cancelled half-way"))
        });
        assert!(error.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old complete");
        // No temporary file is left behind.
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        write_atomic(&path, b"new complete").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new complete");
    }
}
