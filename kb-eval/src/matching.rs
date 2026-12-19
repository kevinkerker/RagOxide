//! Matching hits and citations against catalogue locations (F-N8).
//!
//! The rules are those of `corpus/questions.toml`, "Matching rules for a measurement":
//! same document, and by format: the page (PDF and images, every document with
//! [`Anchor::Page`]), the slide (and the notes if the entry says `in_notes`), the sheet
//! with an overlapping cell range, or the heading path. They apply to search hits and to
//! citations alike. Two additions: a hit belongs to a catalogue document only if its file
//! lies below the ingested corpus folder and its file name without extension equals the
//! manifest `id` (compared like [`path_key`]); and a hit in 9E counts like a hit in
//! Nr. 8 under the same anchor rules, marked as such (ADR 0236).

use std::collections::HashMap;
use std::path::Path;

use kb_core::{Anchor, CellRange, Provenance, path_key};
use unicode_normalization::UnicodeNormalization;

/// Manifest `id` of 9E, the contract of Nr. 8 with tracked changes. It carries no
/// evidence of its own; a hit in it counts like a hit in Nr. 8 (ADR 0236).
pub const TRACKED_CHANGES_DOCUMENT: &str =
    "de-zenodo-10409864-mustervertrag-datennutzung-v3-tracked-changes";

/// Manifest `id` of Nr. 8, the document 9E stands for (ADR 0236).
pub const TRACKED_CHANGES_STANDS_FOR: &str = "de-zenodo-10409864-mustervertrag-datennutzung-v3";

/// Normalises text for comparison: Unicode NFC, soft hyphens (U+00AD) removed, `|` as a
/// space, runs of whitespace collapsed to one space, no leading or trailing space.
pub fn normalize(text: &str) -> String {
    let nfc: String = text.nfc().filter(|c| *c != '\u{AD}').collect();
    nfc.replace('|', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Unicode NFC only (sheet names are compared exactly, after NFC).
pub fn normalize_nfc(text: &str) -> String {
    text.nfc().collect()
}

/// [`normalize`], then case-folded: lower case with Unicode rules, and `ß` as `ss` (the
/// full case folding of the catalogue's checker differs from lower case mainly there).
pub fn fold(text: &str) -> String {
    normalize(text).to_lowercase().replace('ß', "ss")
}

/// Parses an A1 cell or range (`B3`, `B3:D5`, `AA10`) into a 0-based, inclusive
/// [`CellRange`]. A reversed range (`D5:B3`) is put in order.
pub fn parse_a1(cells: &str) -> Result<CellRange, String> {
    let (first, second) = match cells.split_once(':') {
        Some((a, b)) => (a, Some(b)),
        None => (cells, None),
    };
    let (row_a, col_a) =
        parse_cell(first).ok_or_else(|| format!("{cells:?} is not an A1 range"))?;
    let (row_b, col_b) = match second {
        Some(b) => parse_cell(b).ok_or_else(|| format!("{cells:?} is not an A1 range"))?,
        None => (row_a, col_a),
    };
    Ok(CellRange {
        start_row: row_a.min(row_b),
        start_col: col_a.min(col_b),
        end_row: row_a.max(row_b),
        end_col: col_a.max(col_b),
    })
}

/// One A1 cell: one to three letters, then a row number from 1. Returns 0-based
/// `(row, column)`.
fn parse_cell(cell: &str) -> Option<(u32, u32)> {
    let letters = cell.bytes().take_while(u8::is_ascii_alphabetic).count();
    let (column, row) = cell.split_at(letters);
    if !(1..=3).contains(&letters)
        || row.is_empty()
        || row.starts_with('0')
        || !row.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let column = column.bytes().fold(0_u32, |n, b| {
        n * 26 + u32::from(b.to_ascii_uppercase() - b'A' + 1)
    });
    let row: u32 = row.parse().ok()?;
    Some((row - 1, column - 1))
}

/// `true` if the two ranges share at least one cell.
pub fn overlaps(a: &CellRange, b: &CellRange) -> bool {
    a.start_row <= b.end_row
        && b.start_row <= a.end_row
        && a.start_col <= b.end_col
        && b.start_col <= a.end_col
}

/// The anchor a catalogue entry expects, by the format of its document.
#[derive(Debug, Clone, PartialEq)]
pub enum ExpectedAnchor {
    /// `page` (PDF and images): the hit's page, or one of its pages.
    Page(u32),
    /// `slide` (PPTX); with `in_notes` the hit must lie in the notes of that slide.
    Slide {
        /// 1-based slide number.
        slide: u32,
        /// `true` if the entry has `in_notes = true`.
        in_notes: bool,
    },
    /// `sheet` and `cells` (XLSX): same sheet and an overlapping range.
    Cells {
        /// Sheet name, NFC.
        sheet: String,
        /// The cells, 0-based.
        range: CellRange,
    },
    /// `heading_path` (DOCX, HTML, Markdown), already [`fold`]ed: every element, in
    /// order, is contained in an element of the hit's heading path.
    Headings(Vec<String>),
}

/// A place in a catalogue document: an evidence or near-miss entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    /// Manifest `id` of the document.
    pub document: String,
    /// What a hit must point to.
    pub anchor: ExpectedAnchor,
}

/// How a hit matched a location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Matched {
    /// `true` if the hit lies in 9E and matched a location in Nr. 8 (ADR 0236).
    pub via_tracked_changes: bool,
}

/// A hit or citation prepared for matching: its catalogue document and folded headings.
#[derive(Debug, Clone)]
pub struct Place<'a> {
    /// Manifest `id` of its document, `None` if it lies outside the corpus folder or
    /// belongs to no manifest document.
    pub document: Option<&'a str>,
    provenance: &'a Provenance,
    headings: Vec<String>,
}

impl<'a> Place<'a> {
    /// Prepares the provenance of a hit or citation whose document is `document`.
    pub fn new(document: Option<&'a str>, provenance: &'a Provenance) -> Self {
        Self {
            document,
            provenance,
            headings: provenance.heading_path.iter().map(|h| fold(h)).collect(),
        }
    }

    /// Whether this place matches `location`.
    pub fn matches(&self, location: &Location) -> Option<Matched> {
        let document = self.document?;
        let via_tracked_changes = if document == location.document {
            false
        } else if document == TRACKED_CHANGES_DOCUMENT
            && location.document == TRACKED_CHANGES_STANDS_FOR
        {
            true
        } else {
            return None;
        };
        self.anchor_matches(&location.anchor).then_some(Matched {
            via_tracked_changes,
        })
    }

    fn anchor_matches(&self, expected: &ExpectedAnchor) -> bool {
        let anchors = &self.provenance.anchors;
        match expected {
            ExpectedAnchor::Page(page) => anchors
                .iter()
                .any(|a| matches!(a, Anchor::Page { page: p, .. } if p == page)),
            ExpectedAnchor::Slide { slide, in_notes } => anchors.iter().any(|a| {
                matches!(a, Anchor::Slide { slide: s, in_notes: n } if s == slide && (*n || !in_notes))
            }),
            ExpectedAnchor::Cells { sheet, range } => anchors.iter().any(|a| match a {
                Anchor::Sheet { sheet: s, range: r } => {
                    normalize_nfc(s) == *sheet && overlaps(r, range)
                }
                _ => false,
            }),
            ExpectedAnchor::Headings(expected) => {
                anchors.iter().any(|a| matches!(a, Anchor::Paragraph { .. }))
                    && contains_in_order(&self.headings, expected)
            }
        }
    }
}

/// `true` if every element of `expected`, in order, is contained in a separate element
/// of `actual` (later elements in later ones). Extra elements of `actual` are allowed.
pub fn contains_in_order(actual: &[String], expected: &[String]) -> bool {
    let mut rest = actual.iter();
    expected
        .iter()
        .all(|wanted| rest.any(|element| element.contains(wanted.as_str())))
}

/// Maps the files of hits to manifest ids: only files below the ingested corpus folder
/// whose name without extension equals an `id` (by [`path_key`] rules: NFC, case
/// ignored).
#[derive(Debug, Clone)]
pub struct CorpusDocuments {
    folder_key: String,
    ids: HashMap<String, String>,
}

impl CorpusDocuments {
    /// The documents `ids` in the ingested folder `folder` (absolute).
    pub fn new<'i>(folder: &Path, ids: impl IntoIterator<Item = &'i str>) -> Self {
        Self {
            folder_key: path_key(folder).unwrap_or_default(),
            ids: ids
                .into_iter()
                .map(|id| (id.nfc().collect::<String>().to_lowercase(), id.to_owned()))
                .collect(),
        }
    }

    /// The manifest id of the file at `path`, `None` if it is outside the folder or not
    /// in the manifest.
    pub fn document_of(&self, path: &Path) -> Option<&str> {
        let key = path_key(path).ok()?;
        if self.folder_key.is_empty() || key == self.folder_key {
            return None;
        }
        if !Path::new(&key).starts_with(Path::new(&self.folder_key)) {
            return None;
        }
        let stem = Path::new(&key).file_stem()?.to_str()?;
        self.ids.get(stem).map(String::as_str)
    }

    /// The file name without extension of `path`, for files that are no catalogue
    /// document (never a full path).
    pub fn stem(path: &Path) -> String {
        path.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a1_is_zero_based_and_inclusive() {
        assert_eq!(
            parse_a1("B3:D5").unwrap(),
            CellRange {
                start_row: 2,
                start_col: 1,
                end_row: 4,
                end_col: 3
            }
        );
        assert_eq!(
            parse_a1("AA10").unwrap(),
            CellRange {
                start_row: 9,
                start_col: 26,
                end_row: 9,
                end_col: 26
            }
        );
        assert_eq!(parse_a1("A1").unwrap().start_col, 0);
        assert_eq!(parse_a1("ZZ1").unwrap().start_col, 701);
        assert_eq!(parse_a1("AAA1").unwrap().start_col, 702);
        assert_eq!(parse_a1("D5:B3").unwrap(), parse_a1("B3:D5").unwrap());
        for bad in [
            "", "3", "B", "B0", "B03", "ABCD1", "B3:", "B3:D", "B-3", "B3x",
        ] {
            assert!(parse_a1(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn normalisation_follows_the_catalogue() {
        assert_eq!(normalize("  a\u{AD}b |  c\t\nd "), "ab c d");
        // NFD to NFC.
        assert_eq!(normalize("Pru\u{308}fung"), "Prüfung");
        assert_eq!(fold("Straße GROSS"), "strasse gross");
    }

    #[test]
    fn heading_elements_in_order_and_contained() {
        let actual: Vec<String> = ["guide", "8 first day", "badge"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let expected = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(contains_in_order(&actual, &expected(&["first day"])));
        assert!(contains_in_order(
            &actual,
            &expected(&["first day", "badge"])
        ));
        assert!(!contains_in_order(
            &actual,
            &expected(&["badge", "first day"])
        ));
        assert!(!contains_in_order(&actual, &expected(&["second day"])));
        // Two expected elements need two elements of the hit.
        assert!(!contains_in_order(&actual, &expected(&["first", "day"])));
    }
}
