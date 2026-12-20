//! Wording of the prompts (F-I4, F-I7, ADR 0195) and how the answer prompt is built.
//!
//! This module is the only place of the instruction texts; `README.md` quotes them
//! word for word. Phase 2 tunes them with `kb-eval`; every later change comes with a
//! measured value in an ADR.

use kb_core::SearchHit;

/// System message of every answer call: rules after the pattern of citation engines,
/// the language rule and an example with two example sources and an example answer.
/// The example sources carry no header of the form `[n] <file> | <path>`.
pub const ANSWER_INSTRUCTION: &str = "\
You answer questions using only the numbered sources in the user's message.

Rules:
1. Use only information from the sources, not your own knowledge.
2. Support every statement with the number of its source in square brackets, for \
example [1]. If a statement draws on several sources, write each number in its own \
brackets, for example [1][3].
3. If none of the sources helps to answer the question, say so in one sentence and \
write no number in brackets.
4. Answer in the language of the question.

Example (for illustration only, not part of the sources):
Example source 1: The lighthouse on the island is 42 metres tall.
Example source 2: The lighthouse was built in 1872 and still works today.
Example question: How tall is the lighthouse, and when was it built?
Example answer: The lighthouse is 42 metres tall [1] and was built in 1872 [2].";

/// System message of the rewriting call for a follow-up question (no example).
pub const REWRITE_INSTRUCTION: &str = "\
Rewrite the last user message as a standalone question that can be understood \
without the conversation before it. Use the conversation only to resolve references \
such as pronouns or omitted subjects. Keep the language of the last user message. \
Output only the rewritten question, without introduction, quotes or answer.";

/// Tokens of `prompt_token_budget` kept free for the chat template (ADR 0204): the
/// answer prompt is counted against `prompt_token_budget - TEMPLATE_RESERVE_TOKENS`.
pub const TEMPLATE_RESERVE_TOKENS: u32 = 128;

/// Appended to a shortened first source (ADR 0198).
pub(crate) const ELLIPSIS: char = '\u{2026}';

/// The user message: the numbered sources, then the question. `first_text` replaces
/// the text of the first source (a shortened one); every other chunk text goes in
/// unchanged.
pub(crate) fn user_message(question: &str, hits: &[SearchHit], first_text: Option<&str>) -> String {
    let mut message = String::from("Sources:\n");
    for (i, hit) in hits.iter().enumerate() {
        let provenance = &hit.chunk.provenance;
        let text = match (i, first_text) {
            (0, Some(text)) => text,
            _ => hit.chunk.text.as_str(),
        };
        message.push_str(&format!(
            "\n[{}] {} | {}\n{text}\n",
            i + 1,
            provenance.source.name,
            provenance.heading_path.join(" > "),
        ));
    }
    message.push_str("\nQuestion: ");
    message.push_str(question);
    message
}

/// The text whose tokens count against the budget: instruction and user message.
pub(crate) fn counted_text(user: &str) -> String {
    format!("{ANSWER_INSTRUCTION}\n{user}")
}
