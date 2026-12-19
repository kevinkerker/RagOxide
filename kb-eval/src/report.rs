//! The result of a run (`run.json`, ADR 0231), its metrics (F-N9) and `summary.md`.
//!
//! Metrics are computed from the per-question records alone, so that `compare` can
//! compute them again over the questions two runs share.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use kb_core::{
    Anchor, AnswerLevel, HardwareTier, ModelRole, PipelineConfig, SearchMode, UiLanguage,
};
use serde::{Deserialize, Serialize};

use crate::metrics::{Rate, Spread, Stats, Times};

/// Version of the format of `run.json`. `compare` rejects any other.
pub const RESULT_SCHEMA_VERSION: u32 = 1;

/// The k of hit rate@k besides `rerank_candidates` (F-N9).
pub const HIT_KS: [u32; 4] = [1, 5, 8, 10];

/// Target of hit rate@10 for gate 3, percent (ADR 0007, ADR 0235).
pub const HIT_TARGET_PERCENT: u64 = 90;

/// Target of "citation on evidence" for gate 3, percent (ADR 0237).
pub const CITATION_TARGET_PERCENT: u64 = 95;

/// An error with its category (`ErrorKind` in snake case, or `io`, `catalog`, ...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorRecord {
    /// Category.
    pub category: String,
    /// Message, without absolute paths, user or computer names.
    pub message: String,
}

/// One model as the wiring describes it (F-N12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDescription {
    /// What it is used for.
    pub role: ModelRole,
    /// Its id, as the model file names it.
    pub id: String,
    /// Revision, if the wiring knows one.
    pub revision: Option<String>,
}

/// What the wiring tells about the knowledge base it built.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wiring {
    /// `true` if built from the mocks (Phase 1); the summary then says that the values
    /// say nothing about the app.
    pub mock: bool,
    /// The models.
    pub models: Vec<ModelDescription>,
    /// SHA-256 of the model file the wiring used (I-2), if any.
    pub models_file_sha256: Option<String>,
    /// Hardware tier; target values only apply on `Supported` (ADR 0056).
    pub hardware_tier: HardwareTier,
    /// `true` if the answerer has a reranker (decides the search plan, N22).
    pub reranker: bool,
    /// Name of a build that differs in something outside `PipelineConfig` and the model
    /// file, such as a prompt or a fusion constant (ADR 0233, W3).
    pub build_label: Option<String>,
}

/// Processor, memory and load of the computer, without its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemInfo {
    /// Processor brand string.
    pub processor: String,
    /// Logical processors.
    pub threads: usize,
    /// Total memory in bytes.
    pub memory_bytes: u64,
    /// Processor load of the whole computer before the run, percent (ADR 0187).
    pub load_before_percent: f64,
    /// Over how long the load was measured, milliseconds.
    pub load_window_ms: u64,
}

/// Run data (F-N12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunInfo {
    /// Version of `kb-eval`.
    pub program_version: String,
    /// Commit of the working tree, or `unknown`.
    pub commit: String,
    /// `true` if the working tree has changes, `None` if unknown.
    pub worktree_modified: Option<bool>,
    /// SHA-256 of `questions.toml`.
    pub catalog_sha256: String,
    /// SHA-256 of `manifest.toml`.
    pub manifest_sha256: String,
    /// The wiring, with its models.
    pub wiring: Option<Wiring>,
    /// Name of the variant of a `--plan`, if any.
    pub variant: Option<String>,
    /// The complete configuration.
    pub pipeline_config: PipelineConfig,
    /// Answer level of the answer pass.
    pub level: AnswerLevel,
    /// `ui_language` of the data folder.
    pub ui_language: UiLanguage,
    /// Search modes, each with a pass of its own.
    pub modes: Vec<SearchMode>,
    /// `true` with an answer pass.
    pub answers: bool,
    /// Repeats of the answer pass.
    pub repeat: u32,
    /// Start, UTC, RFC 3339.
    pub started_utc: String,
    /// End, UTC, RFC 3339.
    pub ended_utc: String,
    /// Computer.
    pub system: SystemInfo,
}

/// Check of one corpus file against the manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileCheckRecord {
    /// Manifest id.
    pub id: String,
    /// `true` if the SHA-256 matches.
    pub sha256_ok: bool,
}

/// End state of one corpus file after ingesting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IngestFileRecord {
    /// Manifest id.
    pub id: String,
    /// `indexed`, `unchanged`, `removed`, `failed` or `missing` (no result for it).
    pub state: String,
    /// Chunks, for `indexed`.
    pub chunks: Option<u32>,
    /// The error, for `failed`.
    pub error: Option<ErrorRecord>,
}

/// Ingesting the corpus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IngestRecord {
    /// `fresh` (new data folder), `synced` (data folder reused, synchronised) or
    /// `reused` (same ingest as the previous variant, not synchronised again).
    pub mode: String,
    /// Duration of `add_folder` and `sync`, milliseconds.
    pub duration_ms: f64,
    /// Per manifest document.
    pub files: Vec<IngestFileRecord>,
    /// Results for files that are no manifest document.
    pub other_files: usize,
    /// `true` if the ingest ran to its end.
    pub complete: bool,
}

/// The corpus: file check and ingest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorpusRecord {
    /// Check against the manifest.
    pub files: Vec<FileCheckRecord>,
    /// Ingest, if it started.
    pub ingest: Option<IngestRecord>,
}

/// A question as the metrics need it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestionInfo {
    /// `id`.
    pub id: String,
    /// The question text from the catalogue (part of the repository, no chunk text), for
    /// a spot check whether citations back the answer (F-N10).
    #[serde(default)]
    pub question: String,
    /// SHA-256 of its table in the catalogue (canonical JSON).
    pub content_sha256: String,
    /// `language`.
    pub language: String,
    /// `kind`.
    pub kind: String,
    /// `features`.
    pub features: Vec<String>,
    /// `answerable`.
    pub answerable: bool,
    /// The parts of the answer.
    pub parts: Vec<u32>,
    /// Documents of its evidence that are not `indexed` or `unchanged` after the ingest.
    pub evidence_not_indexed: Vec<String>,
}

/// A hit, source or citation, matched against the catalogue. No chunk text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaceRecord {
    /// Rank in the hit list or marker number of the source (1-based); for a citation
    /// its number from the contract.
    pub number: u32,
    /// Chunk id.
    pub chunk_id: String,
    /// Manifest id of its document, `None` outside the corpus.
    pub document: Option<String>,
    /// File name without extension for a file that is no manifest document.
    pub other_file: Option<String>,
    /// Anchors.
    pub anchors: Vec<Anchor>,
    /// Heading path.
    pub heading_path: Vec<String>,
    /// Scores, for hits and sources.
    pub retrieval_score: Option<f32>,
    /// Vector score.
    pub vector_score: Option<f32>,
    /// Rerank score.
    pub rerank_score: Option<f32>,
    /// Parts of this question whose evidence it matches.
    pub evidence_parts: Vec<u32>,
    /// `true` if it matches a near miss of this question.
    pub near_miss: bool,
    /// `true` if it matched only through 9E standing for Nr. 8 (ADR 0236).
    pub via_tracked_changes: bool,
}

impl PlaceRecord {
    /// `true` if it matches evidence of its question (any part).
    pub fn on_evidence(&self) -> bool {
        !self.evidence_parts.is_empty()
    }
}

/// One search call of a question.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallRecord {
    /// `limit` of the request.
    pub limit: u32,
    /// The k whose values come from this call.
    pub ks: Vec<u32>,
    /// Duration, milliseconds.
    pub duration_ms: f64,
    /// Number of hits returned.
    pub hits: usize,
}

/// Rank of one part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartRank {
    /// Part.
    pub part: u32,
    /// Smallest rank of a hit on its evidence in the main list, `None` if none.
    pub rank: Option<u32>,
}

/// The search pass of one question in one mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchQuestionRecord {
    /// Question id.
    pub id: String,
    /// Error of a search call; the question then counts as not found.
    pub error: Option<ErrorRecord>,
    /// The calls.
    pub calls: Vec<CallRecord>,
    /// Ranks per part in the main list (the call that gives @10).
    pub parts: Vec<PartRank>,
    /// Rank of the question: the largest part rank, `None` if a part is missing.
    pub rank: Option<u32>,
    /// Found under the first k, per k, each from the call for that k.
    pub found: BTreeMap<u32, bool>,
    /// The main list.
    pub hits: Vec<PlaceRecord>,
}

/// Hit rates and MRR of a group of questions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitMetrics {
    /// Hit rate@k over the answerable questions of the group.
    pub hit_at: BTreeMap<u32, Rate>,
    /// MRR@10: mean of 1/rank, 0 without a find under ten.
    pub mrr_at_10: Option<f64>,
}

/// Metrics of a search pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchMetrics {
    /// All answerable questions.
    pub all: HitMetrics,
    /// Per language.
    pub by_language: BTreeMap<String, HitMetrics>,
    /// Per kind.
    pub by_kind: BTreeMap<String, HitMetrics>,
    /// Per feature.
    pub by_feature: BTreeMap<String, HitMetrics>,
    /// Questions whose search failed.
    pub failed_questions: Vec<String>,
}

/// A search pass in one mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchPass {
    /// Mode.
    pub mode: SearchMode,
    /// The calls per question: limit and the k they give (N22).
    pub plan: Vec<CallRecord>,
    /// Per question, in catalogue order.
    pub questions: Vec<SearchQuestionRecord>,
    /// Metrics.
    pub metrics: SearchMetrics,
    /// Duration of the search calls; the first call of the run is the cold start.
    pub times: Times,
    /// `true` if every question was searched.
    pub complete: bool,
}

/// Times of one answer, milliseconds from the call of `ask`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AnswerTimes {
    /// Until `Sources`.
    pub sources_ms: Option<f64>,
    /// Until the first `Delta`.
    pub first_delta_ms: Option<f64>,
    /// Until `Done`.
    pub done_ms: Option<f64>,
}

/// The answer to one question in one repeat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerRecord {
    /// Question id.
    pub id: String,
    /// Error before the stream or inside it (not an outcome `failed`).
    pub error: Option<ErrorRecord>,
    /// Event kinds in order; consecutive deltas are one `delta`.
    pub events: Vec<String>,
    /// `Sources`, in marker order.
    pub sources: Vec<PlaceRecord>,
    /// `Done.text`, the checked text.
    pub text: String,
    /// The citations of `Done`.
    pub citations: Vec<PlaceRecord>,
    /// `complete`, `cancelled` or `failed`; `None` without `Done`.
    pub outcome: Option<String>,
    /// Kind and message of an outcome `failed`.
    pub failure: Option<ErrorRecord>,
    /// `Done.no_sources`.
    pub no_sources: bool,
    /// Times.
    pub times: AnswerTimes,
}

impl AnswerRecord {
    fn complete(&self) -> bool {
        self.outcome.as_deref() == Some("complete")
    }

    /// Whether every part of `info` has a source on its evidence.
    pub fn evidence_in_sources(&self, info: &QuestionInfo) -> bool {
        info.answerable
            && info
                .parts
                .iter()
                .all(|p| self.sources.iter().any(|s| s.evidence_parts.contains(p)))
    }
}

/// Counts of the outcomes.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Outcomes {
    /// `complete`.
    pub complete: u64,
    /// `cancelled`.
    pub cancelled: u64,
    /// `failed`, per kind.
    pub failed: BTreeMap<String, u64>,
    /// Errors before or inside the stream, per category.
    pub errors: BTreeMap<String, u64>,
    /// `no_sources`.
    pub no_sources: u64,
}

/// The unanswerable questions (ADR 0234). No target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnanswerableMetrics {
    /// Ids.
    pub questions: Vec<String>,
    /// Right: `no_sources`, or complete without citation.
    pub correct: Rate,
    /// A near miss was among the sources.
    pub near_miss_in_sources: Rate,
    /// A near miss was cited.
    pub near_miss_cited: Rate,
}

/// Metrics of one answer pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerMetrics {
    /// Answerable questions whose evidence (every part) is in `Sources`.
    pub evidence_in_sources: Rate,
    /// Answerable questions whose answer is complete with at least one citation.
    pub answers_with_citation: Rate,
    /// Citations of complete answers.
    pub citations: u64,
    /// Citations of complete answers (all questions) whose chunk matches evidence of
    /// the same question (ADR 0227, ADR 0237).
    pub citation_on_evidence: Rate,
    /// Outcomes.
    pub outcomes: Outcomes,
    /// The unanswerable questions.
    pub unanswerable: UnanswerableMetrics,
}

/// One repeat of the answer pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerRepeat {
    /// 1-based.
    pub repeat: u32,
    /// Per question, in catalogue order.
    pub questions: Vec<AnswerRecord>,
    /// Metrics.
    pub metrics: AnswerMetrics,
    /// `true` if every question was asked.
    pub complete: bool,
}

/// The repeats taken together (ADR 0232).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PooledAnswers {
    /// "Citation on evidence" over all citations of all repeats, one denominator.
    pub citation_on_evidence: Rate,
    /// The same per repeat.
    pub citation_on_evidence_per_repeat: Vec<Rate>,
    /// Mean, minimum and maximum over the repeats, per metric (percent, or a count).
    pub spread: BTreeMap<String, Spread>,
}

/// Answer times over all repeats; the first answer of the run is the cold start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerTimeStats {
    /// Until `Sources`.
    pub sources: Times,
    /// Until the first `Delta`.
    pub first_delta: Times,
    /// Until `Done`.
    pub done: Times,
}

/// The answer pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerPass {
    /// Level.
    pub level: AnswerLevel,
    /// The repeats.
    pub repeats: Vec<AnswerRepeat>,
    /// Taken together.
    pub pooled: PooledAnswers,
    /// Times.
    pub times: AnswerTimeStats,
}

/// `run.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunResult {
    /// [`RESULT_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// `false` if the run was cancelled or ended early.
    pub complete: bool,
    /// The error that ended the run early, if any.
    pub error: Option<ErrorRecord>,
    /// The fixed mapping of 9E to Nr. 8 (ADR 0236).
    pub tracked_changes_counts_as: BTreeMap<String, String>,
    /// Run data.
    pub info: RunInfo,
    /// Corpus.
    pub corpus: CorpusRecord,
    /// The questions.
    pub questions: Vec<QuestionInfo>,
    /// Search passes, one per mode.
    pub search: Vec<SearchPass>,
    /// The answer pass, with `--answers`.
    pub answers: Option<AnswerPass>,
}

fn hit_metrics(
    infos: &[&QuestionInfo],
    records: &BTreeMap<&str, &SearchQuestionRecord>,
    ks: &[u32],
) -> HitMetrics {
    let answerable: Vec<&&QuestionInfo> = infos.iter().filter(|q| q.answerable).collect();
    let total = answerable.len() as u64;
    let mut hit_at = BTreeMap::new();
    for &k in ks {
        let found = answerable
            .iter()
            .filter(|q| {
                records
                    .get(q.id.as_str())
                    .and_then(|r| r.found.get(&k))
                    .copied()
                    .unwrap_or(false)
            })
            .count() as u64;
        let rate = if k == 10 {
            Rate::with_target(found, total, HIT_TARGET_PERCENT)
        } else {
            Rate::new(found, total)
        };
        hit_at.insert(k, rate);
    }
    let mrr_at_10 = (total > 0).then(|| {
        answerable
            .iter()
            .map(|q| match records.get(q.id.as_str()).and_then(|r| r.rank) {
                Some(rank) if rank <= 10 => 1.0 / f64::from(rank),
                _ => 0.0,
            })
            .sum::<f64>()
            / total as f64
    });
    HitMetrics { hit_at, mrr_at_10 }
}

/// The k of a pass: 1, 5, 8, 10 and `rerank_candidates`, ascending, each once.
pub fn hit_ks(rerank_candidates: u32) -> Vec<u32> {
    let mut ks: Vec<u32> = HIT_KS.to_vec();
    ks.push(rerank_candidates.max(1));
    ks.sort_unstable();
    ks.dedup();
    ks
}

/// Metrics of a search pass over `infos` (F-N9). Records of other questions are
/// ignored; a question without a record counts as not found.
pub fn search_metrics(
    infos: &[QuestionInfo],
    records: &[SearchQuestionRecord],
    ks: &[u32],
) -> SearchMetrics {
    let by_id: BTreeMap<&str, &SearchQuestionRecord> =
        records.iter().map(|r| (r.id.as_str(), r)).collect();
    let all: Vec<&QuestionInfo> = infos.iter().collect();
    let group = |key: &dyn Fn(&QuestionInfo) -> Vec<String>| {
        let mut groups: BTreeMap<String, Vec<&QuestionInfo>> = BTreeMap::new();
        for q in infos.iter().filter(|q| q.answerable) {
            for name in key(q) {
                groups.entry(name).or_default().push(q);
            }
        }
        groups
            .into_iter()
            .map(|(name, qs)| (name, hit_metrics(&qs, &by_id, ks)))
            .collect::<BTreeMap<_, _>>()
    };
    SearchMetrics {
        all: hit_metrics(&all, &by_id, ks),
        by_language: group(&|q| vec![q.language.clone()]),
        by_kind: group(&|q| vec![q.kind.clone()]),
        by_feature: group(&|q| q.features.clone()),
        failed_questions: infos
            .iter()
            .filter(|q| by_id.get(q.id.as_str()).is_some_and(|r| r.error.is_some()))
            .map(|q| q.id.clone())
            .collect(),
    }
}

/// Metrics of one answer pass over `infos` (F-N9, ADR 0234).
pub fn answer_metrics(infos: &[QuestionInfo], records: &[AnswerRecord]) -> AnswerMetrics {
    let by_id: BTreeMap<&str, &AnswerRecord> = records.iter().map(|r| (r.id.as_str(), r)).collect();
    let answerable: Vec<&QuestionInfo> = infos.iter().filter(|q| q.answerable).collect();
    let n_answerable = answerable.len() as u64;
    let evidence_in_sources = answerable
        .iter()
        .filter(|q| {
            by_id
                .get(q.id.as_str())
                .is_some_and(|r| r.evidence_in_sources(q))
        })
        .count() as u64;
    let with_citation = answerable
        .iter()
        .filter(|q| {
            by_id
                .get(q.id.as_str())
                .is_some_and(|r| r.complete() && !r.citations.is_empty())
        })
        .count() as u64;
    let mut citations = 0_u64;
    let mut on_evidence = 0_u64;
    let mut outcomes = Outcomes::default();
    for q in infos {
        let Some(r) = by_id.get(q.id.as_str()) else {
            continue;
        };
        if let Some(e) = &r.error {
            *outcomes.errors.entry(e.category.clone()).or_default() += 1;
        }
        match r.outcome.as_deref() {
            Some("complete") => {
                outcomes.complete += 1;
                citations += r.citations.len() as u64;
                // Citations of unanswerable questions are in the denominator and never
                // match: they carry no evidence parts (ADR 0234).
                on_evidence += r.citations.iter().filter(|c| c.on_evidence()).count() as u64;
            }
            Some("cancelled") => outcomes.cancelled += 1,
            Some("failed") => {
                let kind = r
                    .failure
                    .as_ref()
                    .map_or_else(|| "unknown".to_owned(), |f| f.category.clone());
                *outcomes.failed.entry(kind).or_default() += 1;
            }
            _ => {}
        }
        if r.no_sources {
            outcomes.no_sources += 1;
        }
    }
    let unanswerable: Vec<&QuestionInfo> = infos.iter().filter(|q| !q.answerable).collect();
    let n_unanswerable = unanswerable.len() as u64;
    let count = |f: &dyn Fn(&AnswerRecord) -> bool| {
        unanswerable
            .iter()
            .filter(|q| by_id.get(q.id.as_str()).is_some_and(|r| f(r)))
            .count() as u64
    };
    AnswerMetrics {
        evidence_in_sources: Rate::new(evidence_in_sources, n_answerable),
        answers_with_citation: Rate::new(with_citation, n_answerable),
        citations,
        citation_on_evidence: Rate::with_target(on_evidence, citations, CITATION_TARGET_PERCENT),
        outcomes,
        unanswerable: UnanswerableMetrics {
            questions: unanswerable.iter().map(|q| q.id.clone()).collect(),
            correct: Rate::new(
                count(&|r| r.complete() && (r.no_sources || r.citations.is_empty())),
                n_unanswerable,
            ),
            near_miss_in_sources: Rate::new(
                count(&|r| r.sources.iter().any(|s| s.near_miss)),
                n_unanswerable,
            ),
            near_miss_cited: Rate::new(
                count(&|r| r.citations.iter().any(|c| c.near_miss)),
                n_unanswerable,
            ),
        },
    }
}

/// The repeats taken together (ADR 0232).
pub fn pool(repeats: &[AnswerMetrics]) -> PooledAnswers {
    let found: u64 = repeats.iter().map(|m| m.citation_on_evidence.found).sum();
    let total: u64 = repeats.iter().map(|m| m.citation_on_evidence.total).sum();
    let mut spread = BTreeMap::new();
    let mut put = |name: &str, values: Vec<Option<f64>>| {
        let values: Vec<f64> = values.into_iter().flatten().collect();
        if let Some(s) = Spread::of(&values) {
            spread.insert(name.to_owned(), s);
        }
    };
    put(
        "evidence_in_sources_percent",
        repeats
            .iter()
            .map(|m| m.evidence_in_sources.percent)
            .collect(),
    );
    put(
        "answers_with_citation_percent",
        repeats
            .iter()
            .map(|m| m.answers_with_citation.percent)
            .collect(),
    );
    put(
        "citations",
        repeats.iter().map(|m| Some(m.citations as f64)).collect(),
    );
    put(
        "citation_on_evidence_percent",
        repeats
            .iter()
            .map(|m| m.citation_on_evidence.percent)
            .collect(),
    );
    put(
        "unanswerable_correct_percent",
        repeats
            .iter()
            .map(|m| m.unanswerable.correct.percent)
            .collect(),
    );
    put(
        "near_miss_in_sources_percent",
        repeats
            .iter()
            .map(|m| m.unanswerable.near_miss_in_sources.percent)
            .collect(),
    );
    put(
        "near_miss_cited_percent",
        repeats
            .iter()
            .map(|m| m.unanswerable.near_miss_cited.percent)
            .collect(),
    );
    PooledAnswers {
        citation_on_evidence: Rate::with_target(found, total, CITATION_TARGET_PERCENT),
        citation_on_evidence_per_repeat: repeats
            .iter()
            .map(|m| m.citation_on_evidence.clone())
            .collect(),
        spread,
    }
}

/// Answer times over all repeats. The cold start is the first answer of the run that
/// reached the answer model (the first with a `Delta`): only it loads the model. An
/// answer before it without a `Delta` (`no_sources`, a failure, a cancel) counts as
/// warm, and without any `Delta` there is no cold start.
pub fn answer_times(repeats: &[AnswerRepeat]) -> AnswerTimeStats {
    let all: Vec<&AnswerRecord> = repeats.iter().flat_map(|r| r.questions.iter()).collect();
    let cold = all.iter().position(|r| r.times.first_delta_ms.is_some());
    let times = |f: &dyn Fn(&AnswerTimes) -> Option<f64>| {
        let rest: Vec<f64> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != cold)
            .filter_map(|(_, r)| f(&r.times))
            .collect();
        Times {
            cold_ms: cold.and_then(|i| f(&all[i].times)),
            rest_ms: Stats::of(&rest),
        }
    };
    AnswerTimeStats {
        sources: times(&|t| t.sources_ms),
        first_delta: times(&|t| t.first_delta_ms),
        done: times(&|t| t.done_ms),
    }
}

/// The serde name of a unit variant (`fast`, `hybrid`, ...).
pub fn serde_name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn ms(v: Option<f64>) -> String {
    v.map_or_else(|| "-".to_owned(), |v| format!("{v:.0} ms"))
}

fn times_line(name: &str, t: &Times) -> String {
    format!(
        "| {name} | {} | {} | {} | {} | {} |\n",
        ms(t.cold_ms),
        t.rest_ms.count,
        ms(t.rest_ms.median),
        ms(t.rest_ms.p90),
        ms(t.rest_ms.max)
    )
}

/// `summary.md`: the metrics of a run, without chunk texts or answer texts.
pub fn summary(result: &RunResult) -> String {
    let mut s = String::new();
    let mock = result.info.wiring.as_ref().is_some_and(|w| w.mock);
    if mock {
        s.push_str(
            "Built with the mocks of kb-core (Phase 1): the values say nothing about the app.\n\n",
        );
    }
    let _ = writeln!(s, "# kb-eval run\n");
    if !result.complete {
        s.push_str("**Incomplete run** (cancelled or ended early).\n\n");
    }
    if let Some(e) = &result.error {
        let _ = writeln!(s, "Error: {}: {}\n", e.category, e.message);
    }
    let info = &result.info;
    let _ = writeln!(s, "## Run data\n");
    let _ = writeln!(s, "- program version: {}", info.program_version);
    let _ = writeln!(
        s,
        "- commit: {} (working tree modified: {})",
        info.commit,
        info.worktree_modified
            .map_or_else(|| "unknown".to_owned(), |m| m.to_string())
    );
    if let Some(v) = &info.variant {
        let _ = writeln!(s, "- variant: {v}");
    }
    let _ = writeln!(s, "- questions.toml sha256: {}", info.catalog_sha256);
    let _ = writeln!(s, "- manifest.toml sha256: {}", info.manifest_sha256);
    if let Some(w) = &info.wiring {
        let _ = writeln!(
            s,
            "- model file sha256: {}",
            w.models_file_sha256.as_deref().unwrap_or("-")
        );
        for m in &w.models {
            let _ = writeln!(
                s,
                "- model {}: {}{}",
                serde_json::to_value(m.role)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                m.id,
                m.revision
                    .as_ref()
                    .map(|r| format!(" ({r})"))
                    .unwrap_or_default()
            );
        }
        let _ = writeln!(
            s,
            "- hardware tier: {}; reranker: {}; build label: {}",
            serde_json::to_value(w.hardware_tier)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
            w.reranker,
            w.build_label.as_deref().unwrap_or("-")
        );
    }
    let _ = writeln!(
        s,
        "- level: {}; ui_language: {}; repeat: {}",
        serde_name(&info.level),
        serde_json::to_value(info.ui_language)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default(),
        info.repeat
    );
    let _ = writeln!(
        s,
        "- pipeline config: `{}`",
        serde_json::to_string(&info.pipeline_config).unwrap_or_default()
    );
    let _ = writeln!(
        s,
        "- start {} / end {} (UTC)",
        info.started_utc, info.ended_utc
    );
    let _ = writeln!(
        s,
        "- processor: {}; threads: {}; memory: {} MiB; load before the run: {:.0} % over {} ms\n",
        info.system.processor,
        info.system.threads,
        info.system.memory_bytes / (1024 * 1024),
        info.system.load_before_percent,
        info.system.load_window_ms
    );

    if let Some(ingest) = &result.corpus.ingest {
        let _ = writeln!(s, "## Ingest\n");
        let mut states: BTreeMap<&str, usize> = BTreeMap::new();
        for f in &ingest.files {
            *states.entry(f.state.as_str()).or_default() += 1;
        }
        let _ = writeln!(
            s,
            "{} ({:.0} ms): {}\n",
            ingest.mode,
            ingest.duration_ms,
            states
                .iter()
                .map(|(k, v)| format!("{k} {v}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        for f in ingest.files.iter().filter(|f| f.state == "failed") {
            if let Some(e) = &f.error {
                let _ = writeln!(s, "- {}: {}: {}", f.id, e.category, e.message);
            }
        }
        s.push('\n');
    }

    for pass in &result.search {
        let _ = writeln!(
            s,
            "## Search, mode {}\n",
            serde_json::to_value(pass.mode)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default()
        );
        let _ = writeln!(
            s,
            "Calls per question: {}\n",
            pass.plan
                .iter()
                .map(|c| format!("limit {} for k {:?}", c.limit, c.ks))
                .collect::<Vec<_>>()
                .join("; ")
        );
        let m = &pass.metrics.all;
        for (k, rate) in &m.hit_at {
            let _ = writeln!(s, "- hit rate@{k}: {}", rate.describe());
        }
        let _ = writeln!(
            s,
            "- MRR@10: {}",
            m.mrr_at_10.map_or("-".into(), |v| format!("{v:.3}"))
        );
        let groups = [
            ("language", &pass.metrics.by_language),
            ("kind", &pass.metrics.by_kind),
            ("feature", &pass.metrics.by_feature),
        ];
        for (title, group) in groups {
            if group.is_empty() {
                continue;
            }
            let _ = writeln!(
                s,
                "\n| {title} | n | @1 | @5 | @10 | MRR@10 |\n|---|---|---|---|---|---|"
            );
            for (name, g) in group {
                let get = |k: u32| g.hit_at.get(&k);
                let _ = writeln!(
                    s,
                    "| {name} | {} | {} | {} | {} | {} |",
                    get(10).map_or(0, |r| r.total),
                    get(1).map_or("-".into(), |r| format!("{}/{}", r.found, r.total)),
                    get(5).map_or("-".into(), |r| format!("{}/{}", r.found, r.total)),
                    get(10).map_or("-".into(), |r| format!("{}/{}", r.found, r.total)),
                    g.mrr_at_10.map_or("-".into(), |v| format!("{v:.3}"))
                );
            }
        }
        if !pass.metrics.failed_questions.is_empty() {
            let _ = writeln!(
                s,
                "\nFailed searches: {}",
                pass.metrics.failed_questions.join(", ")
            );
        }
        let _ = writeln!(s, "\n| question | rank | parts |\n|---|---|---|");
        for q in &pass.questions {
            let _ = writeln!(
                s,
                "| {} | {} | {} |",
                q.id,
                q.rank.map_or("-".into(), |r| r.to_string()),
                q.parts
                    .iter()
                    .map(|p| format!(
                        "{}: {}",
                        p.part,
                        p.rank.map_or("-".into(), |r| r.to_string())
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        let _ = writeln!(
            s,
            "\n| times | cold | n | median | p90 | max |\n|---|---|---|---|---|---|"
        );
        s.push_str(&times_line("search call", &pass.times));
        s.push('\n');
    }

    if let Some(answers) = &result.answers {
        let _ = writeln!(s, "## Answers, level {}\n", serde_name(&answers.level));
        let p = &answers.pooled;
        let _ = writeln!(
            s,
            "- citation on evidence, all repeats: {}",
            p.citation_on_evidence.describe()
        );
        for (name, sp) in &p.spread {
            let _ = writeln!(
                s,
                "- {name}: mean {:.1}, min {:.1}, max {:.1}",
                sp.mean, sp.min, sp.max
            );
        }
        for r in &answers.repeats {
            let m = &r.metrics;
            let _ = writeln!(s, "\n### Repeat {}\n", r.repeat);
            let _ = writeln!(
                s,
                "- evidence in sources: {}",
                m.evidence_in_sources.describe()
            );
            let _ = writeln!(
                s,
                "- answers with a citation: {}",
                m.answers_with_citation.describe()
            );
            let _ = writeln!(s, "- citations: {}", m.citations);
            let _ = writeln!(
                s,
                "- citation on evidence: {}",
                m.citation_on_evidence.describe()
            );
            let _ = writeln!(
                s,
                "- outcomes: complete {}, cancelled {}, failed {:?}, errors {:?}, no_sources {}",
                m.outcomes.complete,
                m.outcomes.cancelled,
                m.outcomes.failed,
                m.outcomes.errors,
                m.outcomes.no_sources
            );
            let _ = writeln!(
                s,
                "- unanswerable ({}): correct {}; near miss in sources {}; near miss cited {}",
                m.unanswerable.questions.join(", "),
                m.unanswerable.correct.describe(),
                m.unanswerable.near_miss_in_sources.describe(),
                m.unanswerable.near_miss_cited.describe()
            );
        }
        let _ = writeln!(
            s,
            "\n| times | cold | n | median | p90 | max |\n|---|---|---|---|---|---|"
        );
        s.push_str(&times_line("until sources", &answers.times.sources));
        s.push_str(&times_line("until first delta", &answers.times.first_delta));
        s.push_str(&times_line("until done", &answers.times.done));
        s.push('\n');
    }
    let _ = writeln!(
        s,
        "Percentages with numerator and denominator; the Wilson interval assumes independent \
         cases, which citations of one answer and repeats of a question are not."
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: &str, parts: Vec<u32>) -> QuestionInfo {
        QuestionInfo {
            id: id.into(),
            question: String::new(),
            content_sha256: String::new(),
            language: "de".into(),
            kind: "multi_part".into(),
            features: Vec::new(),
            answerable: true,
            parts,
            evidence_not_indexed: Vec::new(),
        }
    }

    fn place(parts: Vec<u32>) -> PlaceRecord {
        PlaceRecord {
            number: 1,
            chunk_id: "c".into(),
            document: Some("d".into()),
            other_file: None,
            anchors: Vec::new(),
            heading_path: Vec::new(),
            retrieval_score: None,
            vector_score: None,
            rerank_score: None,
            evidence_parts: parts,
            near_miss: false,
            via_tracked_changes: false,
        }
    }

    fn answer(id: &str, sources: Vec<PlaceRecord>, times: AnswerTimes) -> AnswerRecord {
        AnswerRecord {
            id: id.into(),
            error: None,
            events: Vec::new(),
            sources,
            text: String::new(),
            citations: Vec::new(),
            outcome: Some("complete".into()),
            failure: None,
            no_sources: false,
            times,
        }
    }

    #[test]
    fn evidence_in_sources_needs_every_part() {
        let infos = vec![info("one-part", vec![1, 2]), info("both", vec![1, 2])];
        let records = vec![
            answer("one-part", vec![place(vec![1])], AnswerTimes::default()),
            answer(
                "both",
                vec![place(vec![2]), place(vec![1])],
                AnswerTimes::default(),
            ),
        ];
        assert!(!records[0].evidence_in_sources(&infos[0]));
        assert!(records[1].evidence_in_sources(&infos[1]));
        let m = answer_metrics(&infos, &records);
        assert_eq!(
            (m.evidence_in_sources.found, m.evidence_in_sources.total),
            (1, 2)
        );
    }

    #[test]
    fn the_cold_start_is_the_first_answer_with_a_delta() {
        let t = |sources: f64, delta: Option<f64>| AnswerTimes {
            sources_ms: Some(sources),
            first_delta_ms: delta,
            done_ms: Some(sources + delta.unwrap_or(0.0)),
        };
        let repeat = AnswerRepeat {
            repeat: 1,
            questions: vec![
                answer("no-sources", Vec::new(), t(10.0, None)),
                answer("loads", Vec::new(), t(20.0, Some(900.0))),
                answer("warm", Vec::new(), t(30.0, Some(100.0))),
            ],
            metrics: answer_metrics(&[], &[]),
            complete: true,
        };
        let times = answer_times(std::slice::from_ref(&repeat));
        assert_eq!(times.first_delta.cold_ms, Some(900.0));
        assert_eq!(times.first_delta.rest_ms.max, Some(100.0));
        assert_eq!(times.sources.cold_ms, Some(20.0));
        assert_eq!(times.sources.rest_ms.count, 2);
        // Without any delta there is no cold start.
        let mut none = repeat;
        none.questions.truncate(1);
        let times = answer_times(&[none]);
        assert_eq!(times.first_delta.cold_ms, None);
        assert_eq!(times.sources.cold_ms, None);
        assert_eq!(times.sources.rest_ms.count, 1);
    }
}
