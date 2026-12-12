//! Cutting text at token boundaries (F-C4, F-C5).
//!
//! Every cut works on the text, at the end of a token, and the result is encoded again.
//! So the model always sees the encoding of the cut text, and an input over the limit
//! gives the same result as the cut text given directly.

use tokenizers::{EncodeInput, Encoding, Tokenizer};

pub(crate) type EncodeResult<T> = std::result::Result<T, tokenizers::Error>;

/// Encodes a single text or a pair.
pub(crate) fn encode<'s>(
    tokenizer: &Tokenizer,
    input: impl Into<EncodeInput<'s>>,
    special: bool,
) -> EncodeResult<Encoding> {
    tokenizer.encode(input, special)
}

/// The largest char boundary of `text` at or below `index`.
fn floor_boundary(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// The largest char boundary of `text` strictly below `index` (0 stays 0).
fn below(text: &str, index: usize) -> usize {
    if index == 0 {
        return 0;
    }
    floor_boundary(text, index - 1)
}

/// The longest start of `text`, cut at the end of a token, that has at most `max`
/// tokens without special tokens.
pub(crate) fn cut_to_tokens(tokenizer: &Tokenizer, text: &str, max: usize) -> EncodeResult<String> {
    let mut encoding = encode(tokenizer, text, false)?;
    if encoding.len() <= max {
        return Ok(text.to_owned());
    }
    let mut end = text.len();
    loop {
        let kept = encoding.len().min(max);
        let next = if kept == 0 {
            0
        } else {
            floor_boundary(text, encoding.get_offsets()[kept - 1].1)
        };
        // Always shrink, so the loop ends even if offsets do not move.
        end = if next < end { next } else { below(text, end) };
        encoding = encode(tokenizer, &text[..end], false)?;
        if encoding.len() <= max {
            return Ok(text[..end].to_owned());
        }
    }
}

/// Cuts `text`, which starts at byte `start` of the sequence `sequence` of an encoding
/// built by `build`, at its end until the encoding has at most `max` tokens. Returns the
/// kept part of `text` and its encoding.
pub(crate) fn fit_text<F>(
    text: &str,
    start: usize,
    sequence: usize,
    max: usize,
    build: F,
) -> EncodeResult<(&str, Encoding)>
where
    F: Fn(&str) -> EncodeResult<Encoding>,
{
    let mut encoding = build(text)?;
    let mut end = text.len();
    while encoding.len() > max {
        let over = encoding.len() - max;
        let sequence_ids = encoding.get_sequence_ids();
        let special = encoding.get_special_tokens_mask();
        // Tokens that cover text (not prefix, title or heading), in order.
        let text_tokens: Vec<usize> = (0..encoding.len())
            .filter(|&i| {
                special[i] == 0
                    && sequence_ids[i] == Some(sequence)
                    && encoding.get_offsets()[i].1 > start
            })
            .collect();
        let next = if text_tokens.len() <= over {
            0
        } else {
            let last_kept = text_tokens[text_tokens.len() - over - 1];
            floor_boundary(
                text,
                encoding.get_offsets()[last_kept].1.saturating_sub(start),
            )
        };
        end = if next < end { next } else { below(text, end) };
        encoding = build(&text[..end])?;
        if end == 0 {
            break;
        }
    }
    Ok((&text[..end], encoding))
}
