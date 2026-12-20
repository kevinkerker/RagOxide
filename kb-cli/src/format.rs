//! Text forms of contract values for the human-readable output.

use kb_core::{Anchor, AnswerPhase, CellRange, ErrorKind, FileStatus, Provenance};

/// Column letters of a 0-based column index: 0 is `A`, 25 is `Z`, 26 is `AA`.
pub fn column_letters(column: u32) -> String {
    let mut letters = Vec::new();
    let mut n = u64::from(column) + 1;
    while n > 0 {
        let rest = (n - 1) % 26;
        letters.push(char::from(b'A' + rest as u8));
        n = (n - 1) / 26;
    }
    letters.iter().rev().collect()
}

/// A1 form of a 0-based, inclusive cell range: `B3` for one cell, `B3:D5` otherwise.
pub fn a1_range(range: &CellRange) -> String {
    let start = format!(
        "{}{}",
        column_letters(range.start_col),
        u64::from(range.start_row) + 1
    );
    if range.start_row == range.end_row && range.start_col == range.end_col {
        return start;
    }
    format!(
        "{start}:{}{}",
        column_letters(range.end_col),
        u64::from(range.end_row) + 1
    )
}

/// One anchor as text: `page 2`, `slide 2 (notes)`, `sheet Budget B3:D5`, `paragraph 4`
/// (the 0-based element index of the contract).
pub fn anchor(anchor: &Anchor) -> String {
    match anchor {
        Anchor::Page { page, .. } => format!("page {page}"),
        Anchor::Slide {
            slide,
            in_notes: true,
        } => format!("slide {slide} (notes)"),
        Anchor::Slide { slide, .. } => format!("slide {slide}"),
        Anchor::Sheet { sheet, range } => format!("sheet {sheet} {}", a1_range(range)),
        Anchor::Paragraph { element } => format!("paragraph {element}"),
    }
}

/// The location of a chunk: its anchors as text, each once, in their order.
pub fn location(provenance: &Provenance) -> String {
    let mut parts: Vec<String> = Vec::new();
    for a in &provenance.anchors {
        let text = anchor(a);
        if !parts.contains(&text) {
            parts.push(text);
        }
    }
    parts.join(", ")
}

/// The snake_case name of an error kind, as in the serde form.
pub fn kind_name(kind: ErrorKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("{kind:?}"))
}

/// The snake_case name of an answer phase, with spaces.
pub fn phase_name(phase: AnswerPhase) -> &'static str {
    match phase {
        AnswerPhase::Waiting => "waiting",
        AnswerPhase::Searching => "searching",
        AnswerPhase::StartingModel => "starting model",
        AnswerPhase::ReadingSources => "reading sources",
        AnswerPhase::Writing => "writing",
    }
}

/// A score with four decimals, `-` if absent.
pub fn score(value: Option<f32>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| format!("{v:.4}"))
}

/// The first `max` characters of `text` on one line: control characters (line breaks,
/// tabs, direction marks are not among them) become spaces.
pub fn excerpt(text: &str, max: usize) -> String {
    text.chars()
        .take(max)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The text line of a terminal file state, `None` for a stage.
pub fn file_line(path: &std::path::Path, status: &FileStatus) -> Option<String> {
    let path = path.display();
    Some(match status {
        FileStatus::Indexed { chunks, .. } => format!("indexed    {path} ({chunks} chunks)"),
        FileStatus::Unchanged { .. } => format!("unchanged  {path}"),
        FileStatus::Removed { .. } => format!("removed    {path}"),
        FileStatus::Failed { kind, message } => {
            format!(
                "failed     {path}: {}: {}",
                kind_name(*kind),
                one_line(message)
            )
        }
        _ => return None,
    })
}

/// A message on one line.
pub fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_bijective_base_26() {
        assert_eq!(column_letters(0), "A");
        assert_eq!(column_letters(1), "B");
        assert_eq!(column_letters(25), "Z");
        assert_eq!(column_letters(26), "AA");
        assert_eq!(column_letters(27), "AB");
        assert_eq!(column_letters(701), "ZZ");
        assert_eq!(column_letters(702), "AAA");
    }

    #[test]
    fn ranges_use_a1_with_one_based_rows() {
        let range = CellRange {
            start_row: 2,
            start_col: 1,
            end_row: 4,
            end_col: 3,
        };
        assert_eq!(a1_range(&range), "B3:D5");
        let cell = CellRange {
            start_row: 9,
            start_col: 26,
            end_row: 9,
            end_col: 26,
        };
        assert_eq!(a1_range(&cell), "AA10");
    }

    #[test]
    fn excerpt_counts_characters_not_bytes() {
        let text = "äöü".repeat(100);
        assert_eq!(excerpt(&text, 200).chars().count(), 200);
        assert_eq!(excerpt("a\nb", 10), "a b");
    }
}
