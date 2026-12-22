//! Citation check of an answer (F-I6): the rules of the contract at [`kb_core::Answer`],
//! with the same result as the check of the mock answerer, in time linear in the text.
//!
//! The check runs incrementally: every text piece of the answer model is pushed as it
//! arrives, so a long answer never blocks the executor at its end. Only the text from
//! the last `[` without a closing `]` is kept open; everything before it is final.

use std::collections::BTreeSet;

use kb_core::{Citation, SearchHit};

/// Incremental citation check against the `sources` sources of the prompt.
#[derive(Debug)]
pub(crate) struct CitationCheck {
    /// Number of sources in the prompt; markers above it are removed.
    sources: usize,
    /// Checked text so far.
    text: String,
    /// The text from the last `[` without a closing `]` on, including the `[`.
    open: Option<String>,
    /// Numbers cited in `text`.
    cited: BTreeSet<u32>,
}

impl CitationCheck {
    /// A check for a prompt with `sources` sources.
    pub(crate) fn new(sources: usize) -> Self {
        Self {
            sources,
            text: String::new(),
            open: None,
            cited: BTreeSet::new(),
        }
    }

    /// Appends the next piece of raw answer text.
    pub(crate) fn push(&mut self, piece: &str) {
        let mut rest = piece;
        loop {
            let Some(open) = &mut self.open else {
                match rest.find('[') {
                    None => {
                        self.text.push_str(rest);
                        return;
                    }
                    Some(at) => {
                        self.text.push_str(&rest[..at]);
                        self.open = Some(String::from("["));
                        rest = &rest[at + 1..];
                        continue;
                    }
                }
            };
            let Some(at) = rest.find(['[', ']']) else {
                open.push_str(rest);
                return;
            };
            open.push_str(&rest[..at]);
            let bracket = rest.as_bytes()[at];
            rest = &rest[at + 1..];
            let open = self.open.take().unwrap_or_default();
            if bracket == b'[' {
                // A `[` inside a pair: the outer `[` and what follows it stay text.
                self.text.push_str(&open);
                self.open = Some(String::from("["));
            } else {
                self.close(&open);
            }
        }
    }

    /// Handles the pair `open` + `]`: a valid marker list becomes single markers of
    /// delivered sources, anything else stays text.
    fn close(&mut self, open: &str) {
        let inner = &open[1..];
        let Some(numbers) = marker_numbers(inner, self.sources) else {
            self.text.push_str(open);
            self.text.push(']');
            return;
        };
        let mut in_pair = BTreeSet::new();
        for n in numbers {
            if (1..=self.sources).contains(&(n as usize)) && in_pair.insert(n) {
                self.text.push('[');
                self.text.push_str(&n.to_string());
                self.text.push(']');
                self.cited.insert(n);
            }
        }
    }

    /// Ends the check. An incomplete answer (`complete == false`) first loses a marker
    /// cut off at its end. Returns the checked text and one citation per cited number,
    /// ascending, with the chunk from `prompt_hits[number - 1]`.
    pub(crate) fn finish(
        mut self,
        complete: bool,
        prompt_hits: &[SearchHit],
    ) -> (String, Vec<Citation>) {
        if let Some(open) = self.open.take() {
            let cut_off = !complete && open[1..].chars().all(is_marker_char);
            if !cut_off {
                self.text.push_str(&open);
            }
        }
        let citations = self
            .cited
            .into_iter()
            .filter_map(|number| {
                prompt_hits.get(number as usize - 1).map(|hit| Citation {
                    number,
                    chunk: hit.chunk.clone(),
                })
            })
            .collect();
        (self.text, citations)
    }
}

/// Characters of a marker cut off at the end of an incomplete text.
fn is_marker_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, ',' | '-' | '\u{2013}' | ' ')
}

/// Numbers listed in one pair of brackets: `1`, `1, 2`, `1-3` or `1–3`, combined with
/// commas, whitespace around every number trimmed. `None` if `inner` is anything else.
/// Ranges end at `max` (or at their start if that is larger), because larger numbers are
/// removed anyway.
fn marker_numbers(inner: &str, max: usize) -> Option<Vec<u32>> {
    let max = u32::try_from(max).unwrap_or(u32::MAX);
    let mut numbers = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        let (from, to) = match item.split_once(['-', '\u{2013}']) {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (item, item),
        };
        let from = parse_number(from)?;
        let to = parse_number(to)?;
        if from > to {
            return None;
        }
        numbers.extend(from..=to.min(max.max(from)));
    }
    Some(numbers)
}

/// A non-empty run of ASCII digits that fits into `u32`.
fn parse_number(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(raw: &str, sources: usize, complete: bool) -> (String, Vec<u32>) {
        let hits = kb_core_hits(sources);
        let mut check = CitationCheck::new(sources);
        check.push(raw);
        let (text, citations) = check.finish(complete, &hits);
        (text, citations.into_iter().map(|c| c.number).collect())
    }

    fn kb_core_hits(n: usize) -> Vec<SearchHit> {
        let hit = kb_core::mock::fixtures::hits().remove(0);
        vec![hit; n]
    }

    #[test]
    fn pieces_give_the_same_result_as_one_text() {
        let raw = "a [1, 2] b [[3]] c [x] d [2-4] e [1";
        let whole = check(raw, 3, false);
        let mut check = CitationCheck::new(3);
        for c in raw.chars() {
            check.push(&c.to_string());
        }
        let (text, citations) = check.finish(false, &kb_core_hits(3));
        assert_eq!(
            whole,
            (text, citations.into_iter().map(|c| c.number).collect())
        );
        assert_eq!(whole.0, "a [1][2] b [[3]] c [x] d [2][3] e ");
    }

    #[test]
    fn a_cut_marker_stays_in_a_complete_answer() {
        assert_eq!(check("x [1,", 3, true).0, "x [1,");
        assert_eq!(check("x [1,", 3, false).0, "x ");
        assert_eq!(check("x [a", 3, false).0, "x [a");
    }
}
