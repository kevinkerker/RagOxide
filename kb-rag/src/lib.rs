//! Question to answer: retrieval, reranking, prompt, streaming, citation check
//! (package I, implements [`kb_core::Answerer`]).
//!
//! [`RagAnswerer`] answers a question from the user's own documents: it rewrites a
//! follow-up question, searches, reranks the hits, builds the prompt with numbered
//! sources within the token budget, lets the answer model of the chosen level write and
//! streams phases, text and an answer whose citations all refer to delivered sources.
//! Without a relevant source it does not call the answer model, and answers run one
//! after another in a queue. It never stores anything; the facade
//! [`kb_core::KnowledgeBase`] does. The library depends only on `kb-core`.

mod answerer;
mod citations;
mod prompt;
mod queue;

pub use answerer::{NO_SOURCE_FITS, NO_SOURCES_DE, NO_SOURCES_EN, RagAnswerer};
pub use prompt::{ANSWER_INSTRUCTION, REWRITE_INSTRUCTION, TEMPLATE_RESERVE_TOKENS};
