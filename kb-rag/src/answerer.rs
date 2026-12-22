//! The [`Answerer`] of the app: search, rerank, prompt within the budget, answer call,
//! citation check, all in the sequence of case A or B at [`AnswerEvent`].

use std::collections::VecDeque;
use std::future::Future;
use std::sync::Arc;

use futures::future::{self, Either};
use futures::{StreamExt, stream};
use kb_core::{
    Answer, AnswerEvent, AnswerLevel, AnswerOutcome, AnswerPhase, AnswerStream, Answerer,
    CancellationToken, ChatTurn, Embedder, Error, ErrorKind, GenerationEvent, GenerationRequest,
    GenerationStream, Generator, Index, Message, PipelineConfig, Reranker, Result, Role, SearchHit,
    SearchRequest, UiLanguage, async_trait,
};

use crate::citations::CitationCheck;
use crate::prompt::{
    ANSWER_INSTRUCTION, ELLIPSIS, REWRITE_INSTRUCTION, TEMPLATE_RESERVE_TOKENS, counted_text,
    user_message,
};
use crate::queue::{Ticket, TurnQueue};

/// Answer text without a relevant source, German (as the mock answerer, F-I11).
pub const NO_SOURCES_DE: &str = "Keine passenden Quellen gefunden.";

/// Answer text without a relevant source, English (as the mock answerer, F-I11).
pub const NO_SOURCES_EN: &str = "No relevant sources found.";

/// Message of the `Failed` answer when not even a shortened first source fits the
/// prompt budget (F-I5).
pub const NO_SOURCE_FITS: &str = "no source fits the prompt budget";

/// Most counting calls spent on shortening the first source (ADR 0198).
const MAX_SHORTENING_COUNTS: u32 = 20;

/// Retrieval and answering with citations (package I), built from the components of
/// the app.
///
/// Clones share one answer queue, as does every `Arc` around one value; two values
/// built with [`RagAnswerer::new`] have separate queues. The app and the MCP server must
/// therefore ask through the same value (ADR 0062).
#[derive(Clone)]
pub struct RagAnswerer {
    shared: Arc<Shared>,
}

struct Shared {
    embedder: Arc<dyn Embedder>,
    index: Arc<dyn Index>,
    reranker: Option<Arc<dyn Reranker>>,
    generator: Arc<dyn Generator>,
    config: PipelineConfig,
    queue: Arc<TurnQueue>,
}

impl RagAnswerer {
    /// Answerer over the given components; `reranker` is `None` for a tier without one.
    ///
    /// Fails with [`Error::Config`] if `config` does not pass
    /// [`PipelineConfig::validate`], if `max_sources` is 0, or if `min_relevance` or
    /// `min_similarity` is not finite.
    pub fn new(
        embedder: Arc<dyn Embedder>,
        index: Arc<dyn Index>,
        reranker: Option<Arc<dyn Reranker>>,
        generator: Arc<dyn Generator>,
        config: PipelineConfig,
    ) -> Result<Self> {
        config.validate()?;
        if config.max_sources == 0 {
            return Err(Error::Config("max_sources is 0".into()));
        }
        if !config.min_relevance.is_finite() {
            return Err(Error::Config("min_relevance is not finite".into()));
        }
        if !config.min_similarity.is_finite() {
            return Err(Error::Config("min_similarity is not finite".into()));
        }
        Ok(Self {
            shared: Arc::new(Shared {
                embedder,
                index,
                reranker,
                generator,
                config,
                queue: Arc::default(),
            }),
        })
    }
}

/// Runs `work` until it ends or `cancel` is cancelled, whichever comes first.
async fn or_cancel<T>(
    cancel: &CancellationToken,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let cancelled = cancel.cancelled();
    futures::pin_mut!(work, cancelled);
    match future::select(work, cancelled).await {
        Either::Left((result, _)) => result,
        Either::Right(_) => Err(Error::Cancelled),
    }
}

/// The invalid inputs of every search: empty query text and `limit` 0.
fn check_request(request: &SearchRequest) -> Result<()> {
    if request.text.trim().is_empty() {
        return Err(Error::InvalidInput("empty query".into()));
    }
    if request.limit == 0 {
        return Err(Error::InvalidInput("limit is 0".into()));
    }
    Ok(())
}

/// The scores of the reranker if there is one per chunk and each lies in `[0, 1]`.
fn checked_scores(scores: Vec<f32>, chunks: usize) -> Result<Vec<f32>> {
    if scores.len() != chunks {
        return Err(Error::Model(format!(
            "reranker returned {} scores for {chunks} chunks",
            scores.len()
        )));
    }
    if !scores.iter().all(|s| (0.0..=1.0).contains(s)) {
        return Err(Error::Model(
            "reranker returned a score that is not finite or outside [0, 1]".into(),
        ));
    }
    Ok(scores)
}

/// The outcome of an answer that ended with `error`.
fn outcome_of(error: &Error) -> AnswerOutcome {
    match error {
        Error::Cancelled => AnswerOutcome::Cancelled,
        error => AnswerOutcome::Failed {
            kind: error.kind(),
            message: error.to_string(),
        },
    }
}

impl Shared {
    /// Search and rerank without the input checks. With `fallback` (in `ask`), a
    /// failing reranker gives the first `request.limit` index hits in index order
    /// without `rerank_score` (ADR 0201); `Cancelled` stays an error.
    async fn ranked(
        &self,
        request: &SearchRequest,
        cancel: &CancellationToken,
        fallback: bool,
    ) -> Result<Vec<SearchHit>> {
        let embedding = self.embedder.embed_query(&request.text).await?;
        let Some(reranker) = &self.reranker else {
            return self.index.search(request, &embedding).await;
        };
        let candidates = SearchRequest {
            limit: request.limit.max(self.config.rerank_candidates),
            ..request.clone()
        };
        let mut hits = self.index.search(&candidates, &embedding).await?;
        if hits.is_empty() {
            return Ok(hits);
        }
        let chunks: Vec<_> = hits.iter().map(|h| h.chunk.clone()).collect();
        let scores = reranker
            .rerank(&request.text, &chunks, cancel.clone())
            .await
            .and_then(|scores| checked_scores(scores, chunks.len()));
        let scores = match scores {
            Ok(scores) => scores,
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(_) if fallback => {
                hits.truncate(request.limit as usize);
                for hit in &mut hits {
                    hit.rerank_score = None;
                }
                return Ok(hits);
            }
            Err(error) => return Err(error),
        };
        for (hit, score) in hits.iter_mut().zip(scores) {
            hit.rerank_score = Some(score);
        }
        // Stable: equal scores keep the index order.
        hits.sort_by(|a, b| {
            b.rerank_score
                .unwrap_or(0.0)
                .total_cmp(&a.rerank_score.unwrap_or(0.0))
        });
        hits.truncate(request.limit as usize);
        Ok(hits)
    }

    /// Relevance (F-I3): a reranked hit by `min_relevance`, any other (no reranker, or
    /// the fallback) by `min_similarity`; without `vector_score` not relevant.
    fn is_relevant(&self, hit: &SearchHit) -> bool {
        match (self.reranker.is_some(), hit.rerank_score, hit.vector_score) {
            (true, Some(score), _) => score >= self.config.min_relevance,
            (_, _, Some(similarity)) => similarity >= self.config.min_similarity,
            _ => false,
        }
    }

    /// The relevant hits of the search for `question` (F-I2, F-I3).
    async fn relevant(&self, question: &str, cancel: &CancellationToken) -> Result<Vec<SearchHit>> {
        let request = SearchRequest::new(question, self.config.max_sources);
        check_request(&request)?;
        let hits = self.ranked(&request, cancel, true).await?;
        Ok(hits.into_iter().filter(|h| self.is_relevant(h)).collect())
    }

    /// The history for rewriting (F-I7): the newest whole turns within
    /// `rewrite_history_tokens`, chronological. Empty if not even the newest turn fits
    /// or if the question itself is longer than `rewrite_history_tokens` (ADR 0199).
    async fn rewrite_history(
        &self,
        level: AnswerLevel,
        question: &str,
        history: &[ChatTurn],
    ) -> Result<Vec<ChatTurn>> {
        let limit = self.config.rewrite_history_tokens as usize;
        let mut selected = Vec::new();
        let mut used = 0_usize;
        for turn in history.iter().rev() {
            let text = format!("{}\n{}", turn.question, turn.answer.text);
            let tokens = self.generator.count_tokens(level, &text).await?;
            if used.saturating_add(tokens) > limit {
                break;
            }
            used += tokens;
            selected.push(turn.clone());
        }
        if selected.is_empty() {
            return Ok(selected);
        }
        if self.generator.count_tokens(level, question).await? > limit {
            return Ok(Vec::new());
        }
        selected.reverse();
        Ok(selected)
    }

    /// The rewriting call (F-I7): the result trimmed, or the question if it is empty.
    async fn rewrite(
        &self,
        level: AnswerLevel,
        question: &str,
        history: &[ChatTurn],
        cancel: &CancellationToken,
    ) -> Result<String> {
        let mut messages = vec![Message {
            role: Role::System,
            content: REWRITE_INSTRUCTION.into(),
        }];
        for turn in history {
            messages.push(Message {
                role: Role::User,
                content: turn.question.clone(),
            });
            messages.push(Message {
                role: Role::Assistant,
                content: turn.answer.text.clone(),
            });
        }
        messages.push(Message {
            role: Role::User,
            content: question.to_owned(),
        });
        let request = GenerationRequest {
            level,
            messages,
            max_tokens: Some(self.config.max_answer_tokens),
            temperature: None,
        };
        let mut generation = self.generator.generate(request, cancel.clone()).await?;
        let mut text = String::new();
        while let Some(item) = generation.next().await {
            if let GenerationEvent::Text(piece) = item? {
                text.push_str(&piece);
            }
        }
        let rewritten = text.trim();
        Ok(if rewritten.is_empty() {
            question.to_owned()
        } else {
            rewritten.to_owned()
        })
    }

    /// Fits the sources into the budget (F-I5): the leading sources whose prompt stays
    /// within `prompt_token_budget - 128`; if not even the first fits, the first one
    /// shortened at its end. `None` if no non-empty start of the first source fits.
    /// Returns the sources in the prompt and the user message.
    async fn fit(
        &self,
        level: AnswerLevel,
        question: &str,
        hits: &[SearchHit],
    ) -> Result<Option<(Vec<SearchHit>, String)>> {
        let limit = self
            .config
            .prompt_token_budget
            .saturating_sub(TEMPLATE_RESERVE_TOKENS) as usize;
        let mut fitting: Option<(usize, String)> = None;
        for k in 1..=hits.len() {
            let user = user_message(question, &hits[..k], None);
            let tokens = self
                .generator
                .count_tokens(level, &counted_text(&user))
                .await?;
            if tokens > limit {
                break;
            }
            fitting = Some((k, user));
        }
        if let Some((k, user)) = fitting {
            return Ok(Some((hits[..k].to_vec(), user)));
        }
        let Some(first) = hits.first() else {
            return Ok(None);
        };
        Ok(self
            .shortened(level, question, first, limit)
            .await?
            .map(|user| (vec![first.clone()], user)))
    }

    /// The user message with the longest start of the first source (plus "…") that
    /// fits `limit`, found by binary search over the character boundaries with at most
    /// [`MAX_SHORTENING_COUNTS`] counting calls (ADR 0198).
    async fn shortened(
        &self,
        level: AnswerLevel,
        question: &str,
        first: &SearchHit,
        limit: usize,
    ) -> Result<Option<String>> {
        let text = &first.chunk.text;
        let boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).skip(1).collect();
        // Proper, non-empty starts: `boundaries[i]` ends the start of i + 1 characters.
        let (mut low, mut high) = (0_usize, boundaries.len());
        let mut best = None;
        let mut counts = 0;
        while low < high && counts < MAX_SHORTENING_COUNTS {
            let middle = low + (high - low) / 2;
            let mut start = text[..boundaries[middle]].to_owned();
            start.push(ELLIPSIS);
            let user = user_message(question, std::slice::from_ref(first), Some(&start));
            counts += 1;
            let tokens = self
                .generator
                .count_tokens(level, &counted_text(&user))
                .await?;
            if tokens > limit {
                high = middle;
            } else {
                best = Some(user);
                low = middle + 1;
            }
        }
        Ok(best)
    }
}

#[async_trait]
impl Answerer for RagAnswerer {
    async fn search(
        &self,
        request: &SearchRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<SearchHit>> {
        check_request(request)?;
        or_cancel(&cancel, self.shared.ranked(request, &cancel, false)).await
    }

    async fn ask(
        &self,
        question: &str,
        history: &[ChatTurn],
        level: AnswerLevel,
        language: UiLanguage,
        cancel: CancellationToken,
    ) -> Result<AnswerStream> {
        if question.trim().is_empty() {
            return Err(Error::InvalidInput("empty question".into()));
        }
        self.shared.generator.check_level(level)?;
        // Joins the queue now, so the order follows the calls, not the first poll.
        let ticket = TurnQueue::join(&self.shared.queue);
        let run = Run {
            shared: Arc::clone(&self.shared),
            level,
            language,
            question: question.to_owned(),
            history: history.to_vec(),
            cancel,
            ticket: Some(ticket),
            outbox: VecDeque::new(),
            step: Step::Queued,
        };
        Ok(stream::unfold(run, |mut run| async move {
            let event = run.next_event().await?;
            Some((Ok(event), run))
        })
        .boxed())
    }
}

/// Where an answer stands.
enum Step {
    /// Not polled yet.
    Queued,
    /// `Waiting` sent; waits for the turn.
    Waiting,
    /// Holds the turn; sends the first status of its case.
    Begin,
    /// Case B, `StartingModel` sent: counts the history.
    History,
    /// `Searching` sent: rewrites (case B with `history`) and searches.
    Retrieve { history: Vec<ChatTurn> },
    /// `Sources` sent: counts the prompt.
    Count {
        hits: Vec<SearchHit>,
        question: String,
    },
    /// Starts the answer call.
    Generate {
        prompt_hits: Vec<SearchHit>,
        user: String,
    },
    /// Streams the answer call.
    Stream {
        generation: GenerationStream,
        check: CitationCheck,
        prompt_hits: Vec<SearchHit>,
    },
    /// `Done` queued or sent.
    Ended,
}

/// One answer: its inputs, its place in the queue and its step.
struct Run {
    shared: Arc<Shared>,
    level: AnswerLevel,
    language: UiLanguage,
    question: String,
    history: Vec<ChatTurn>,
    cancel: CancellationToken,
    ticket: Option<Ticket>,
    outbox: VecDeque<AnswerEvent>,
    step: Step,
}

fn status(phase: AnswerPhase) -> AnswerEvent {
    AnswerEvent::Status {
        phase,
        progress: None,
    }
}

impl Run {
    /// The next event, `None` after `Done`. The turn passes on when `Done` is handed
    /// out (or when the stream is dropped).
    async fn next_event(&mut self) -> Option<AnswerEvent> {
        loop {
            if let Some(event) = self.outbox.pop_front() {
                if matches!(event, AnswerEvent::Done { .. }) {
                    self.ticket = None;
                }
                return Some(event);
            }
            match std::mem::replace(&mut self.step, Step::Ended) {
                Step::Ended => return None,
                step => self.advance(step).await,
            }
        }
    }

    /// Runs one step; queues its events and sets the next step.
    async fn advance(&mut self, step: Step) {
        match step {
            Step::Queued => {
                if self.ticket.as_ref().is_some_and(Ticket::runs) {
                    self.step = Step::Begin;
                } else {
                    self.outbox.push_back(status(AnswerPhase::Waiting));
                    self.step = Step::Waiting;
                }
            }
            Step::Waiting => {
                let waited = match &self.ticket {
                    Some(ticket) => {
                        or_cancel(&self.cancel, async {
                            ticket.turn().await;
                            Ok(())
                        })
                        .await
                    }
                    None => Err(Error::Cancelled),
                };
                match waited {
                    Ok(()) => self.step = Step::Begin,
                    Err(error) => {
                        // Leaves the queue at once; the order of the others stays.
                        self.ticket = None;
                        self.end_before_sources(&error);
                    }
                }
            }
            Step::Begin => {
                if self.history.is_empty() {
                    self.outbox.push_back(status(AnswerPhase::Searching));
                    self.step = Step::Retrieve {
                        history: Vec::new(),
                    };
                } else {
                    self.outbox.push_back(status(AnswerPhase::StartingModel));
                    self.step = Step::History;
                }
            }
            Step::History => {
                let selected = or_cancel(
                    &self.cancel,
                    self.shared
                        .rewrite_history(self.level, &self.question, &self.history),
                )
                .await;
                match selected {
                    Ok(history) => {
                        self.outbox.push_back(status(AnswerPhase::Searching));
                        self.step = Step::Retrieve { history };
                    }
                    Err(error) => self.end_before_sources(&error),
                }
            }
            Step::Retrieve { history } => {
                let shared = &self.shared;
                let (level, question, cancel) = (self.level, &self.question, &self.cancel);
                let retrieved = or_cancel(cancel, async {
                    let search_text = if history.is_empty() {
                        question.clone()
                    } else {
                        shared.rewrite(level, question, &history, cancel).await?
                    };
                    let hits = shared.relevant(&search_text, cancel).await?;
                    Ok((search_text, hits))
                })
                .await;
                match retrieved {
                    Err(error) => self.end_before_sources(&error),
                    Ok((_, hits)) if hits.is_empty() => self.no_sources(),
                    Ok((question, hits)) => {
                        self.outbox
                            .push_back(AnswerEvent::Sources { hits: hits.clone() });
                        if self.history.is_empty() {
                            self.outbox.push_back(status(AnswerPhase::StartingModel));
                        }
                        self.step = Step::Count { hits, question };
                    }
                }
            }
            Step::Count { hits, question } => {
                let fitted =
                    or_cancel(&self.cancel, self.shared.fit(self.level, &question, &hits)).await;
                match fitted {
                    Ok(Some((prompt_hits, user))) => {
                        self.step = Step::Generate { prompt_hits, user };
                    }
                    Ok(None) => self.done(
                        String::new(),
                        Vec::new(),
                        AnswerOutcome::Failed {
                            kind: ErrorKind::InvalidInput,
                            message: NO_SOURCE_FITS.into(),
                        },
                    ),
                    Err(error) => self.done(String::new(), Vec::new(), outcome_of(&error)),
                }
            }
            Step::Generate { prompt_hits, user } => {
                let request = GenerationRequest {
                    level: self.level,
                    messages: vec![
                        Message {
                            role: Role::System,
                            content: ANSWER_INSTRUCTION.into(),
                        },
                        Message {
                            role: Role::User,
                            content: user,
                        },
                    ],
                    max_tokens: Some(self.shared.config.max_answer_tokens),
                    temperature: None,
                };
                let started = or_cancel(
                    &self.cancel,
                    self.shared.generator.generate(request, self.cancel.clone()),
                )
                .await;
                match started {
                    Ok(generation) => {
                        self.step = Step::Stream {
                            generation,
                            check: CitationCheck::new(prompt_hits.len()),
                            prompt_hits,
                        };
                    }
                    Err(error) => self.done(String::new(), Vec::new(), outcome_of(&error)),
                }
            }
            Step::Stream {
                mut generation,
                mut check,
                prompt_hits,
            } => {
                let item = if self.cancel.is_cancelled() {
                    Err(Error::Cancelled)
                } else {
                    let cancelled = self.cancel.cancelled();
                    futures::pin_mut!(cancelled);
                    match future::select(generation.next(), cancelled).await {
                        Either::Left((Some(item), _)) => item.map(Some),
                        Either::Left((None, _)) => Ok(None),
                        Either::Right(_) => Err(Error::Cancelled),
                    }
                };
                match item {
                    Ok(Some(GenerationEvent::Phase {
                        phase: phase @ (AnswerPhase::ReadingSources | AnswerPhase::Writing),
                        progress,
                    })) => {
                        self.outbox
                            .push_back(AnswerEvent::Status { phase, progress });
                    }
                    // The model start is announced by the answerer itself; other phases
                    // are no phases of a generation.
                    Ok(Some(GenerationEvent::Phase { .. })) => {}
                    Ok(Some(GenerationEvent::Text(piece))) => {
                        check.push(&piece);
                        self.outbox.push_back(AnswerEvent::Delta { text: piece });
                    }
                    Ok(None) => {
                        let (text, citations) = check.finish(true, &prompt_hits);
                        self.done(text, citations, AnswerOutcome::Complete);
                        return;
                    }
                    Err(error) => {
                        drop(generation);
                        let (text, citations) = check.finish(false, &prompt_hits);
                        self.done(text, citations, outcome_of(&error));
                        return;
                    }
                }
                self.step = Step::Stream {
                    generation,
                    check,
                    prompt_hits,
                };
            }
            Step::Ended => {}
        }
    }

    /// Queues `Done` with this answer; the step stays `Ended`.
    fn done(&mut self, text: String, citations: Vec<kb_core::Citation>, outcome: AnswerOutcome) {
        self.outbox.push_back(AnswerEvent::Done {
            answer: Answer {
                text,
                citations,
                no_sources: false,
                level: self.level,
                outcome,
            },
        });
    }

    /// An empty `Sources` and `Done` with the outcome of `error`: the end before the
    /// search is done.
    fn end_before_sources(&mut self, error: &Error) {
        self.outbox
            .push_back(AnswerEvent::Sources { hits: Vec::new() });
        self.done(String::new(), Vec::new(), outcome_of(error));
    }

    /// An empty `Sources` and `Done` with the fixed notice (F-I11).
    fn no_sources(&mut self) {
        let text = match self.language {
            UiLanguage::German => NO_SOURCES_DE,
            UiLanguage::English => NO_SOURCES_EN,
        };
        self.outbox
            .push_back(AnswerEvent::Sources { hits: Vec::new() });
        self.outbox.push_back(AnswerEvent::Done {
            answer: Answer {
                text: text.into(),
                citations: Vec::new(),
                no_sources: true,
                level: self.level,
                outcome: AnswerOutcome::Complete,
            },
        });
    }
}
