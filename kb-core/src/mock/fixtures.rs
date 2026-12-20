//! Fixed test data from `kb-core/testdata/`, embedded at compile time.
//!
//! - `documents.json`: seven parsed documents keyed by file name, one per format:
//!   `pruefordnung.pdf` (German, two pages, a paragraph across the page break, a table
//!   with cell boxes, page header and footer), `wartung-scan.png` (German, image with
//!   boxes in pixels and a paragraph continued in the next column of the same page), `onboarding.docx` (English), `faq.html` (English), `notizen.md`
//!   (German), `schulung.pptx` (German, slide anchors, a picture without text, notes
//!   of slide 2 with an anchor in the notes) and
//!   `budget.xlsx` (English, a table starting at B3, no headings). Together they cover
//!   every [`Anchor`](crate::Anchor) variant. Sources are `C:\Ablage\<file name>` with
//!   the hash from [`placeholder_hash`](super::placeholder_hash); no real files exist.
//!   The functions return the paths in the form of the current platform
//!   ([`fixture_path`]); the raw JSON keeps the Windows form.
//! - `chunks.json`: the chunks `MockChunker::default()` produces from them.
//! - `hits.json`: reranked hits of the mock pipeline for [`HITS_QUERY`]; the second
//!   one comes from the notes of slide 2.
//!
//! The functions panic if a fixture does not match the types; the tests of `kb-core`
//! make sure it does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use unicode_normalization::UnicodeNormalization;

use super::{hash_of_key, placeholder_hash};
use crate::{Chunk, Document, SearchHit};

/// Raw content of `testdata/documents.json`.
pub const DOCUMENTS_JSON: &str = include_str!("../../testdata/documents.json");
/// Raw content of `testdata/chunks.json`.
pub const CHUNKS_JSON: &str = include_str!("../../testdata/chunks.json");
/// Raw content of `testdata/hits.json`.
pub const HITS_JSON: &str = include_str!("../../testdata/hits.json");

/// Query that produced `hits.json`.
pub const HITS_QUERY: &str = "Wie oft wird ein Gerät geprüft?";

/// Parsed example documents keyed by file name.
pub fn documents() -> BTreeMap<String, Document> {
    load(
        DOCUMENTS_JSON,
        "testdata/documents.json matches the Document type",
    )
}

/// Example chunks of all example documents, in file name order.
pub fn chunks() -> Vec<Chunk> {
    load(CHUNKS_JSON, "testdata/chunks.json matches the Chunk type")
}

/// Example search hits for [`HITS_QUERY`], best first, with rerank scores.
pub fn hits() -> Vec<SearchHit> {
    load(HITS_JSON, "testdata/hits.json matches the SearchHit type")
}

/// A path of the test data, written in Windows form, as an absolute path of the current
/// platform. Unchanged on Windows. Elsewhere the drive `C:` becomes the root, another
/// drive `D:` becomes `/Volumes/D`, and `\` becomes `/`: `C:\Ablage\notizen.md` is
/// `/Ablage/notizen.md`, `D:\Projekte` is `/Volumes/D/Projekte`. Text without a drive
/// letter only gets its separators replaced.
pub fn fixture_path(windows: &str) -> PathBuf {
    PathBuf::from(platform_form(windows))
}

fn platform_form(windows: &str) -> String {
    if cfg!(windows) {
        return windows.to_owned();
    }
    let path = match drive(windows) {
        Some((b'C', "")) => "/".to_owned(),
        Some((b'C', rest)) => rest.to_owned(),
        Some((letter, rest)) => format!("/Volumes/{}{rest}", char::from(letter)),
        None => windows.to_owned(),
    };
    path.replace('\\', "/")
}

/// Upper-case drive letter and the text after `X:`, if `text` starts with a drive.
fn drive(text: &str) -> Option<(u8, &str)> {
    match text.as_bytes() {
        [letter, b':', rest @ ..]
            if letter.is_ascii_alphabetic()
                && matches!(rest.first(), None | Some(b'\\' | b'/')) =>
        {
            Some((letter.to_ascii_uppercase(), &text[2..]))
        }
        _ => None,
    }
}

/// Parses a fixture with every string that starts with a drive letter in the form of
/// the current platform, and every [`placeholder_hash`] of such a path replaced by the
/// one of the new path.
fn load<T: DeserializeOwned>(json: &str, expectation: &str) -> T {
    let mut value: serde_json::Value = serde_json::from_str(json).expect(expectation);
    if !cfg!(windows) {
        let mut hashes = BTreeMap::new();
        platform_paths(&mut value, &mut hashes);
        replace_strings(&mut value, &hashes);
    }
    serde_json::from_value(value).expect(expectation)
}

/// Rewrites the paths and records the old and new placeholder hash of each.
fn platform_paths(value: &mut serde_json::Value, hashes: &mut BTreeMap<String, String>) {
    match value {
        serde_json::Value::String(text) if drive(text).is_some() => {
            let platform = platform_form(text);
            if let Some((old, new)) = hashes_of(text, &platform) {
                hashes.insert(old, new);
            }
            *text = platform;
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(|v| platform_paths(v, hashes)),
        serde_json::Value::Object(fields) => {
            fields.values_mut().for_each(|v| platform_paths(v, hashes));
        }
        _ => {}
    }
}

/// Placeholder hash of a fixture path in Windows form, whose path key is its text in
/// NFC and lower case (the fixtures hold canonical paths), and of its platform form.
fn hashes_of(windows: &str, platform: &str) -> Option<(String, String)> {
    let key: String = windows.nfc().collect::<String>().to_lowercase();
    let new = placeholder_hash(Path::new(platform)).ok()?;
    Some((hash_of_key(&key), new))
}

fn replace_strings(value: &mut serde_json::Value, replacements: &BTreeMap<String, String>) {
    match value {
        serde_json::Value::String(text) => {
            if let Some(new) = replacements.get(text.as_str()) {
                text.clone_from(new);
            }
        }
        serde_json::Value::Array(items) => items
            .iter_mut()
            .for_each(|v| replace_strings(v, replacements)),
        serde_json::Value::Object(fields) => {
            fields
                .values_mut()
                .for_each(|v| replace_strings(v, replacements));
        }
        _ => {}
    }
}
