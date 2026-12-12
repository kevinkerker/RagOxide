//! Text forms: locations (F-J7), document text (F-J5), resource addresses (F-J16) and
//! list cursors.

use std::path::Path;

use kb_core::{Anchor, Document, DocumentFormat, ElementKind, UiLanguage};
use sha2::{Digest, Sha256};

/// Prefix of a document address.
const URI_PREFIX: &str = "ragoxide://document/";

/// The address of a document: `ragoxide://document/{id}`, the id percent-encoded after
/// RFC 3986 except for the unreserved characters (F-J16).
pub fn document_uri(id: &str) -> String {
    let mut uri = String::with_capacity(URI_PREFIX.len() + id.len());
    uri.push_str(URI_PREFIX);
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// The document id of an address, `None` for another scheme or path, a query, a
/// fragment, an empty id, a character that should have been encoded, a broken
/// percent-encoding or bytes that are no UTF-8.
pub fn parse_document_uri(uri: &str) -> Option<String> {
    let encoded = uri.strip_prefix(URI_PREFIX)?;
    if encoded.is_empty() {
        return None;
    }
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'%' {
            let hex = bytes.get(i + 1..i + 3)?;
            let text = std::str::from_utf8(hex).ok()?;
            decoded.push(u8::from_str_radix(text, 16).ok()?);
            i += 3;
        } else if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            decoded.push(byte);
            i += 1;
        } else {
            return None;
        }
    }
    String::from_utf8(decoded).ok()
}

/// The file name (last component) of a path, without any folder.
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Column letters in A1 notation: 0 is `A`, 25 `Z`, 26 `AA`.
pub(crate) fn column_letters(column: u32) -> String {
    let mut n = u64::from(column) + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rem = ((n - 1) % 26) as u8;
        letters.push(char::from(b'A' + rem));
        n = (n - 1) / 26;
    }
    letters.iter().rev().collect()
}

/// The location of a chunk from its anchors in the language of the user interface
/// (F-J7): pages (consecutive ones joined), slides, sheet ranges in A1 notation and
/// paragraphs, in the order of the anchors, each only once, joined by ", ".
pub fn location(anchors: &[Anchor], language: UiLanguage) -> String {
    let german = language == UiLanguage::German;
    let mut parts: Vec<String> = Vec::new();
    let push = |part: String, parts: &mut Vec<String>| {
        if !parts.contains(&part) {
            parts.push(part);
        }
    };
    let mut i = 0;
    while i < anchors.len() {
        match &anchors[i] {
            Anchor::Page { .. } => {
                // A run of page anchors: distinct pages in order, consecutive ones joined.
                let mut pages: Vec<u32> = Vec::new();
                while let Some(Anchor::Page { page, .. }) = anchors.get(i) {
                    if !pages.contains(page) {
                        pages.push(*page);
                    }
                    i += 1;
                }
                let prefix = if german { "S." } else { "p." };
                let mut start = 0;
                while start < pages.len() {
                    let mut end = start;
                    while end + 1 < pages.len() && pages[end + 1] == pages[end].saturating_add(1) {
                        end += 1;
                    }
                    let part = if end == start {
                        format!("{prefix} {}", pages[start])
                    } else {
                        format!("{prefix} {}\u{2013}{}", pages[start], pages[end])
                    };
                    push(part, &mut parts);
                    start = end + 1;
                }
                continue;
            }
            Anchor::Slide { slide, in_notes } => {
                let part = match (german, in_notes) {
                    (true, false) => format!("Folie {slide}"),
                    (true, true) => format!("Folie {slide} (Notizen)"),
                    (false, false) => format!("Slide {slide}"),
                    (false, true) => format!("Slide {slide} (notes)"),
                };
                push(part, &mut parts);
            }
            Anchor::Sheet { sheet, range } => {
                let start = format!(
                    "{}{}",
                    column_letters(range.start_col),
                    u64::from(range.start_row) + 1
                );
                let cells = if range.start_row == range.end_row && range.start_col == range.end_col
                {
                    start
                } else {
                    format!(
                        "{start}:{}{}",
                        column_letters(range.end_col),
                        u64::from(range.end_row) + 1
                    )
                };
                let part = if german {
                    format!("Blatt \u{201E}{sheet}\u{201C}, {cells}")
                } else {
                    format!("Sheet \"{sheet}\", {cells}")
                };
                push(part, &mut parts);
            }
            Anchor::Paragraph { element } => {
                let n = u64::from(*element) + 1;
                let part = if german {
                    format!("Absatz {n}")
                } else {
                    format!("Paragraph {n}")
                };
                push(part, &mut parts);
            }
        }
        i += 1;
    }
    parts.join(", ")
}

/// A source line `[n] <file>, <location> – <heading path>`; the location and the dash
/// part are left out when empty (ADR 0211).
pub(crate) fn source_line(label: &str, file: &str, location: &str, heading: &[String]) -> String {
    let mut line = format!("[{label}] {file}");
    if !location.is_empty() {
        line.push_str(", ");
        line.push_str(location);
    }
    if !heading.is_empty() {
        line.push_str(" \u{2013} ");
        line.push_str(&heading.join(" > "));
    }
    line
}

/// Where an element starts, for the marker lines of paged formats.
#[derive(Debug, Clone, PartialEq)]
enum Place {
    Page(u32),
    Slide(u32, bool),
    Sheet(String),
}

fn place(format: DocumentFormat, anchors: &[Anchor]) -> Option<Place> {
    anchors.iter().find_map(|anchor| match (format, anchor) {
        (DocumentFormat::Pdf | DocumentFormat::Image, Anchor::Page { page, .. }) => {
            Some(Place::Page(*page))
        }
        (DocumentFormat::Pptx, Anchor::Slide { slide, in_notes }) => {
            Some(Place::Slide(*slide, *in_notes))
        }
        (DocumentFormat::Xlsx, Anchor::Sheet { sheet, .. }) => Some(Place::Sheet(sheet.clone())),
        _ => None,
    })
}

fn marker(place: &Place) -> String {
    match place {
        Place::Page(n) => format!("<!-- page {n} -->"),
        Place::Slide(n, false) => format!("<!-- slide {n} -->"),
        Place::Slide(n, true) => format!("<!-- slide {n} notes -->"),
        Place::Sheet(name) => format!("<!-- sheet \"{}\" -->", name.replace('"', "\\\"")),
    }
}

/// Masks content so that it is not read as a marker or heading: `<!--` becomes
/// `<\!--`, and with `lines` every line that starts with `#` gets a leading `\`.
fn mask(text: &str, lines: bool) -> String {
    let text = text.replace("<!--", "<\\!--");
    if !lines {
        return text;
    }
    text.split('\n')
        .map(|line| {
            if line.starts_with('#') {
                format!("\\{line}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The block of element `index`, without marker; `None` for furniture and pictures
/// without text.
fn element_block(document: &Document, index: usize) -> Option<String> {
    let element = &document.elements[index];
    match &element.kind {
        ElementKind::Furniture => None,
        ElementKind::Heading { level } => {
            let level = usize::from((*level).clamp(1, 6));
            Some(format!("{} {}", "#".repeat(level), element.text))
        }
        ElementKind::ListItem => Some(format!("- {}", mask(&element.text, true))),
        ElementKind::Table(_) => Some(mask(&element.text, false)),
        ElementKind::Picture if element.text.is_empty() => None,
        ElementKind::Text | ElementKind::Caption | ElementKind::Picture => {
            Some(mask(&element.text, true))
        }
    }
}

/// The places of all elements before `start` decide whether the first rendered element
/// of a section gets a marker, so that sections joined with a blank line equal the
/// whole text.
fn place_before(document: &Document, start: usize) -> Option<Place> {
    let mut last = None;
    for element in &document.elements[..start.min(document.elements.len())] {
        let rendered = match element.kind {
            ElementKind::Furniture => false,
            ElementKind::Picture => !element.text.is_empty(),
            _ => true,
        };
        if rendered && let Some(p) = place(document.format, &element.anchors) {
            last = Some(p);
        }
    }
    last
}

/// A rendered section of a document.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Section {
    /// The text: blocks separated by a blank line.
    pub text: String,
    /// First element not in the section, `None` at the end.
    pub next: Option<usize>,
}

/// Renders whole elements from `start` while the text stays within `max_chars`
/// characters (Unicode scalar values); at least one rendered element always comes
/// (F-J5, F-J16).
pub(crate) fn section(document: &Document, start: usize, max_chars: usize) -> Section {
    let mut previous = place_before(document, start);
    let mut text = String::new();
    let mut chars = 0usize;
    let mut blocks = 0usize;
    let mut index = start;
    while index < document.elements.len() {
        let Some(body) = element_block(document, index) else {
            index += 1;
            continue;
        };
        let here = place(document.format, &document.elements[index].anchors);
        let mut block = String::new();
        if let Some(p) = &here
            && previous.as_ref() != Some(p)
        {
            block.push_str(&marker(p));
            block.push('\n');
        }
        block.push_str(&body);
        let separator = if blocks == 0 { 0 } else { 2 };
        let block_chars = block.chars().count();
        if blocks > 0 && chars + separator + block_chars > max_chars {
            return Section {
                text,
                next: Some(index),
            };
        }
        if blocks > 0 {
            text.push_str("\n\n");
        }
        text.push_str(&block);
        chars += separator + block_chars;
        blocks += 1;
        if here.is_some() {
            previous = here;
        }
        index += 1;
    }
    Section { text, next: None }
}

/// The opaque cursor of `resources/list` for the entry at `offset`. It carries a check
/// value so that an invented, cut or changed cursor is recognised; it holds no path.
pub(crate) fn cursor(offset: usize) -> String {
    format!("p{offset}.{}", cursor_check(offset))
}

/// The offset of a cursor made by [`cursor`], `None` for any other text.
pub(crate) fn parse_cursor(cursor: &str) -> Option<usize> {
    let rest = cursor.strip_prefix('p')?;
    let (offset, check) = rest.split_once('.')?;
    if offset.is_empty() || !offset.bytes().all(|b| b.is_ascii_digit()) || offset.len() > 18 {
        return None;
    }
    let offset: usize = offset.parse().ok()?;
    (check == cursor_check(offset)).then_some(offset)
}

fn cursor_check(offset: usize) -> String {
    let digest = Sha256::digest(format!("ragoxide resources/list cursor {offset}").as_bytes());
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris_round_trip() {
        for id in ["doc-a", "a b/c%d?e#f", "Prüfplan", "", "~._-"] {
            let uri = document_uri(id);
            if id.is_empty() {
                assert_eq!(parse_document_uri(&uri), None);
            } else {
                assert_eq!(parse_document_uri(&uri).as_deref(), Some(id), "{uri}");
            }
        }
        assert_eq!(document_uri("a b"), "ragoxide://document/a%20b");
        for bad in [
            "ragoxide://document/%zz",
            "ragoxide://document/%4",
            "ragoxide://document/a?b",
            "ragoxide://document/a#b",
            "ragoxide://document/a/b",
            "ragoxide://chunk/a",
            "https://example.org/a",
            "ragoxide://document/%FF",
        ] {
            assert_eq!(parse_document_uri(bad), None, "{bad}");
        }
    }

    #[test]
    fn columns() {
        assert_eq!(column_letters(0), "A");
        assert_eq!(column_letters(25), "Z");
        assert_eq!(column_letters(26), "AA");
        assert_eq!(column_letters(701), "ZZ");
        assert_eq!(column_letters(702), "AAA");
    }

    #[test]
    fn cursors() {
        assert_eq!(parse_cursor(&cursor(200)), Some(200));
        assert_eq!(parse_cursor("p200.0000"), None);
        let c = cursor(400);
        assert_eq!(parse_cursor(&c[..c.len() - 1]), None);
        assert_eq!(parse_cursor(&c.replace("400", "600")), None);
    }
}
