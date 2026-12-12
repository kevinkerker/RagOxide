//! Search pass (ADR 0235, N22) and answer pass (F-N7, ADR 0232).

use std::collections::BTreeMap;
use std::time::Instant;

use futures::StreamExt as _;
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerOutcome, CancellationToken, Chunk, Error, ErrorKind,
    KnowledgeBase, SearchMode, SearchRequest,
};

use crate::catalog::Question;
use crate::fsutil::Scrubber;
use crate::matching::{CorpusDocuments, Place};
use crate::report::{
    AnswerRecord, AnswerTimes, CallRecord, ErrorRecord, PartRank, PlaceRecord,
    SearchQuestionRecord, hit_ks,
};

/// Name of an error kind as in JSON (`model_missing`, ...).
pub fn kind_name(kind: ErrorKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("{kind:?}"))
}

/// Matches chunks against the catalogue and turns them into records.
pub(crate) struct Judge<'a> {
    pub(crate) corpus: &'a CorpusDocuments,
    pub(crate) scrubber: &'a Scrubber,
}

impl Judge<'_> {
    /// The record of `chunk` at `number`, matched against `question`.
    pub(crate) fn place(
        &self,
        number: u32,
        chunk: &Chunk,
        scores: Option<(f32, Option<f32>, Option<f32>)>,
        question: &Question,
    ) -> PlaceRecord {
        let provenance = &chunk.provenance;
        let document = self.corpus.document_of(&provenance.source.path);
        let place = Place::new(document, provenance);
        let mut parts = Vec::new();
        let mut via = false;
        let mut direct = false;
        for evidence in &question.evidence {
            if let Some(m) = place.matches(&evidence.location) {
                if !parts.contains(&evidence.part) {
                    parts.push(evidence.part);
                }
                if m.via_tracked_changes {
                    via = true;
                } else {
                    direct = true;
                }
            }
        }
        parts.sort_unstable();
        let near_miss = question
            .near_misses
            .iter()
            .any(|n| place.matches(n).is_some());
        PlaceRecord {
            number,
            chunk_id: self.scrubber.scrub(chunk.id.as_str()),
            document: document.map(str::to_owned),
            other_file: document.is_none().then(|| {
                self.scrubber
                    .scrub(&CorpusDocuments::stem(&provenance.source.path))
            }),
            anchors: provenance.anchors.clone(),
            heading_path: provenance.heading_path.clone(),
            retrieval_score: scores.map(|s| s.0),
            vector_score: scores.and_then(|s| s.1),
            rerank_score: scores.and_then(|s| s.2),
            evidence_parts: parts,
            near_miss,
            via_tracked_changes: via && !direct,
        }
    }
}

/// One search call of the plan: `limit` and the k it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedCall {
    /// `limit` of the request.
    pub limit: u32,
    /// The k whose values come from this call.
    pub ks: Vec<u32>,
}

/// The calls per question (ADR 0235, N22). With a reranker, every k up to
/// `rerank_candidates` comes from one call with the largest of them as `limit` (the
/// candidates are the same `max(limit, rerank_candidates)`, `traits.rs:501-505`); every
/// other k, and every k without a reranker, gets a call of its own.
pub fn search_plan(rerank_candidates: u32, reranker: bool) -> Vec<PlannedCall> {
    let ks = hit_ks(rerank_candidates);
    let mut calls = Vec::new();
    if reranker {
        let shared: Vec<u32> = ks
            .iter()
            .copied()
            .filter(|k| *k <= rerank_candidates)
            .collect();
        if let Some(&limit) = shared.last() {
            calls.push(PlannedCall { limit, ks: shared });
        }
        for &k in ks.iter().filter(|k| **k > rerank_candidates) {
            calls.push(PlannedCall {
                limit: k,
                ks: vec![k],
            });
        }
    } else {
        for &k in &ks {
            calls.push(PlannedCall {
                limit: k,
                ks: vec![k],
            });
        }
    }
    calls
}

/// Ranks per part and of the question in a list (1-based): the question's rank is that
/// of its worst part, `None` if a part has no hit.
pub fn ranks(places: &[PlaceRecord], parts: &[u32]) -> (Vec<PartRank>, Option<u32>) {
    let part_ranks: Vec<PartRank> = parts
        .iter()
        .map(|&part| PartRank {
            part,
            rank: places
                .iter()
                .position(|p| p.evidence_parts.contains(&part))
                .and_then(|i| u32::try_from(i + 1).ok()),
        })
        .collect();
    let rank = if part_ranks.is_empty() {
        None
    } else {
        part_ranks
            .iter()
            .map(|p| p.rank)
            .collect::<Option<Vec<u32>>>()
            .and_then(|r| r.into_iter().max())
    };
    (part_ranks, rank)
}

/// Result of a pass: the records, and whether it was cancelled before its end.
pub(crate) struct PassResult<T> {
    pub(crate) records: Vec<T>,
    pub(crate) durations: Vec<f64>,
    pub(crate) cancelled: bool,
}

fn error_record(error: &Error, scrubber: &Scrubber) -> ErrorRecord {
    ErrorRecord {
        category: kind_name(error.kind()),
        message: scrubber.scrub(&error.to_string()),
    }
}

fn elapsed_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// The search pass in `mode` over all questions in catalogue order.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn search_pass(
    knowledge_base: &KnowledgeBase,
    questions: &[Question],
    mode: SearchMode,
    plan: &[PlannedCall],
    judge: &Judge<'_>,
    cancel: &CancellationToken,
    progress: &dyn Fn(String),
) -> PassResult<SearchQuestionRecord> {
    let started = Instant::now();
    let mut records = Vec::with_capacity(questions.len());
    let mut durations = Vec::new();
    let mode_name = serde_json::to_value(mode)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    for (index, question) in questions.iter().enumerate() {
        if cancel.is_cancelled() {
            return PassResult {
                records,
                durations,
                cancelled: true,
            };
        }
        progress(format!(
            "search {mode_name}: question {} of {} ({}), {:.1} s\n",
            index + 1,
            questions.len(),
            question.id,
            started.elapsed().as_secs_f64()
        ));
        let parts = question.parts();
        let mut record = SearchQuestionRecord {
            id: question.id.clone(),
            error: None,
            calls: Vec::new(),
            parts: parts
                .iter()
                .map(|&part| PartRank { part, rank: None })
                .collect(),
            rank: None,
            found: BTreeMap::new(),
            hits: Vec::new(),
        };
        let mut question_durations = Vec::new();
        for call in plan {
            let request = SearchRequest {
                text: question.text.clone(),
                limit: call.limit,
                documents: None,
                mode,
            };
            let start = Instant::now();
            let result = knowledge_base.search(&request, cancel.clone()).await;
            let duration = elapsed_ms(start);
            let hits = match result {
                Ok(hits) => hits,
                Err(Error::Cancelled) => {
                    return PassResult {
                        records,
                        durations,
                        cancelled: true,
                    };
                }
                Err(error) => {
                    record.error = Some(error_record(&error, judge.scrubber));
                    break;
                }
            };
            question_durations.push(duration);
            let places: Vec<PlaceRecord> = hits
                .iter()
                .enumerate()
                .map(|(i, hit)| {
                    judge.place(
                        u32::try_from(i + 1).unwrap_or(u32::MAX),
                        &hit.chunk,
                        Some((hit.retrieval_score, hit.vector_score, hit.rerank_score)),
                        question,
                    )
                })
                .collect();
            let (part_ranks, rank) = ranks(&places, &parts);
            for &k in &call.ks {
                record.found.insert(k, rank.is_some_and(|r| r <= k));
            }
            record.calls.push(CallRecord {
                limit: call.limit,
                ks: call.ks.clone(),
                duration_ms: duration,
                hits: places.len(),
            });
            if call.ks.contains(&10) {
                record.parts = part_ranks;
                record.rank = rank;
                record.hits = places;
            }
        }
        if record.error.is_some() {
            record.found.clear();
            record.rank = None;
        }
        durations.extend(question_durations);
        records.push(record);
    }
    PassResult {
        records,
        durations,
        cancelled: false,
    }
}

/// Asks one question without a chat and records the stream. `None` if it was cancelled
/// (the question is then not part of the result).
pub(crate) async fn answer_question(
    knowledge_base: &KnowledgeBase,
    question: &Question,
    level: AnswerLevel,
    judge: &Judge<'_>,
    cancel: &CancellationToken,
) -> Option<AnswerRecord> {
    let mut record = AnswerRecord {
        id: question.id.clone(),
        error: None,
        events: Vec::new(),
        sources: Vec::new(),
        text: String::new(),
        citations: Vec::new(),
        outcome: None,
        failure: None,
        no_sources: false,
        times: AnswerTimes::default(),
    };
    let start = Instant::now();
    let mut stream = match knowledge_base
        .ask(&question.text, None, level, cancel.clone())
        .await
    {
        Ok(stream) => stream,
        Err(Error::Cancelled) => return None,
        Err(error) => {
            record.error = Some(error_record(&error, judge.scrubber));
            return Some(record);
        }
    };
    let mut done = false;
    while let Some(item) = stream.next().await {
        let event = match item {
            Ok(event) => event,
            Err(Error::Cancelled) => return None,
            Err(error) => {
                record.error = Some(error_record(&error, judge.scrubber));
                break;
            }
        };
        match event {
            AnswerEvent::Status { phase, .. } => {
                let name = serde_json::to_value(phase)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                record.events.push(format!("status:{name}"));
            }
            AnswerEvent::Sources { hits } => {
                record.times.sources_ms.get_or_insert(elapsed_ms(start));
                record.events.push("sources".into());
                record.sources = hits
                    .iter()
                    .enumerate()
                    .map(|(i, hit)| {
                        judge.place(
                            u32::try_from(i + 1).unwrap_or(u32::MAX),
                            &hit.chunk,
                            Some((hit.retrieval_score, hit.vector_score, hit.rerank_score)),
                            question,
                        )
                    })
                    .collect();
            }
            AnswerEvent::Delta { .. } => {
                record.times.first_delta_ms.get_or_insert(elapsed_ms(start));
                if record.events.last().map(String::as_str) != Some("delta") {
                    record.events.push("delta".into());
                }
            }
            AnswerEvent::Done { answer } => {
                record.times.done_ms = Some(elapsed_ms(start));
                record.events.push("done".into());
                record.text = answer.text;
                record.no_sources = answer.no_sources;
                record.citations = answer
                    .citations
                    .iter()
                    .map(|c| judge.place(c.number, &c.chunk, None, question))
                    .collect();
                record.outcome = Some(
                    match &answer.outcome {
                        AnswerOutcome::Complete => "complete",
                        AnswerOutcome::Cancelled => "cancelled",
                        AnswerOutcome::Failed { .. } => "failed",
                    }
                    .to_owned(),
                );
                if let AnswerOutcome::Failed { kind, message } = &answer.outcome {
                    record.failure = Some(ErrorRecord {
                        category: kind_name(*kind),
                        message: judge.scrubber.scrub(message),
                    });
                }
                done = true;
                if answer.outcome == AnswerOutcome::Cancelled && cancel.is_cancelled() {
                    return None;
                }
                break;
            }
        }
    }
    if !done && record.error.is_none() {
        if cancel.is_cancelled() {
            return None;
        }
        record.error = Some(ErrorRecord {
            category: "internal".into(),
            message: "the answer stream ended without done".into(),
        });
    }
    Some(record)
}

/// The answer pass over all questions in catalogue order, strictly one after another.
pub(crate) async fn answer_pass(
    knowledge_base: &KnowledgeBase,
    questions: &[Question],
    level: AnswerLevel,
    judge: &Judge<'_>,
    cancel: &CancellationToken,
    progress: &dyn Fn(String),
    label: &str,
) -> PassResult<AnswerRecord> {
    let started = Instant::now();
    let mut records = Vec::with_capacity(questions.len());
    for (index, question) in questions.iter().enumerate() {
        if cancel.is_cancelled() {
            return PassResult {
                records,
                durations: Vec::new(),
                cancelled: true,
            };
        }
        progress(format!(
            "answers{label}: question {} of {} ({}), {:.1} s\n",
            index + 1,
            questions.len(),
            question.id,
            started.elapsed().as_secs_f64()
        ));
        match answer_question(knowledge_base, question, level, judge, cancel).await {
            Some(record) => records.push(record),
            None => {
                return PassResult {
                    records,
                    durations: Vec::new(),
                    cancelled: true,
                };
            }
        }
    }
    PassResult {
        records,
        durations: Vec::new(),
        cancelled: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(plan: &[PlannedCall]) -> Vec<(u32, Vec<u32>)> {
        plan.iter().map(|c| (c.limit, c.ks.clone())).collect()
    }

    #[test]
    fn plan_follows_n22() {
        assert_eq!(
            limits(&search_plan(20, true)),
            vec![(20, vec![1, 5, 8, 10, 20])]
        );
        assert_eq!(
            limits(&search_plan(10, true)),
            vec![(10, vec![1, 5, 8, 10])]
        );
        assert_eq!(
            limits(&search_plan(5, true)),
            vec![(5, vec![1, 5]), (8, vec![8]), (10, vec![10])]
        );
        assert_eq!(
            limits(&search_plan(20, false)),
            vec![
                (1, vec![1]),
                (5, vec![5]),
                (8, vec![8]),
                (10, vec![10]),
                (20, vec![20])
            ]
        );
    }
}
