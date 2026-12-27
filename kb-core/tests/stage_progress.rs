//! Fassung 15 (ADR 0328): amounts of the running stages, the progress of a parse and the
//! size of the file in the ingestion events.

use std::path::Path;
use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use kb_core::mock::*;
use kb_core::*;

#[test]
fn k74_running_stages_without_amount_keep_their_json() {
    // Events and results written before Fassung 15 still read.
    for (json, expected) in [
        (
            r#"{"type":"parsing"}"#,
            FileStatus::Parsing { progress: None },
        ),
        (
            r#"{"type":"chunking"}"#,
            FileStatus::Chunking { progress: None },
        ),
        (
            r#"{"type":"embedding"}"#,
            FileStatus::Embedding { progress: None },
        ),
        (
            r#"{"type":"indexing"}"#,
            FileStatus::Indexing { progress: None },
        ),
    ] {
        let status: FileStatus = serde_json::from_str(json).unwrap();
        assert_eq!(status, expected);
    }
    let event: IngestEvent = serde_json::from_str(
        r#"{"path":"/Ablage/a.pdf","status":{"type":"queued"},"completed":0,"total":1}"#,
    )
    .unwrap();
    assert_eq!(event.size_bytes, None);
}

#[test]
fn k74_amounts_in_json() {
    let status = FileStatus::Parsing {
        progress: StageProgress::new(3, 22_654, ProgressUnit::Pages),
    };
    assert_eq!(
        serde_json::to_value(&status).unwrap(),
        serde_json::json!({
            "type": "parsing",
            "progress": { "done": 3, "total": 22_654, "unit": "pages" }
        })
    );
    let status = FileStatus::Embedding {
        progress: StageProgress::new(12, 900, ProgressUnit::Chunks),
    };
    assert_eq!(
        serde_json::to_value(&status).unwrap()["progress"]["unit"],
        "chunks"
    );
    assert_eq!(
        serde_json::to_value(FileStatus::Chunking { progress: None }).unwrap(),
        serde_json::json!({ "type": "chunking", "progress": null })
    );
}

#[test]
fn k74_stage_progress_caps_done_and_refuses_an_empty_total() {
    let capped = StageProgress::new(12, 10, ProgressUnit::Pages).unwrap();
    assert_eq!((capped.done, capped.total), (10, 10));
    assert_eq!(StageProgress::new(0, 0, ProgressUnit::Chunks), None);
    let status = FileStatus::Embedding {
        progress: StageProgress::new(1, 2, ProgressUnit::Chunks),
    };
    assert_eq!(status.progress().map(|p| p.done), Some(1));
    assert_eq!(FileStatus::Queued.progress(), None);
    assert!(!status.is_terminal());
}

/// Reports the pages 1 to 3 of 3 and then parses with the mock parser.
struct PagedParser(MockParser);

#[async_trait]
impl Parser for PagedParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        self.0.parse(source, cancel).await
    }

    async fn parse_with_progress(
        &self,
        source: &SourceFile,
        cancel: CancellationToken,
        progress: StageProgressCallback,
    ) -> Result<Document> {
        if source.path.extension().is_some_and(|e| e == "pdf") {
            for page in 1..=3 {
                progress(StageProgress::new(page, 3, ProgressUnit::Pages).unwrap());
            }
        }
        self.0.parse(source, cancel).await
    }
}

#[test]
fn k75_the_default_reports_nothing_and_parses_like_parse() {
    block_on(async {
        let parser = MockParser::new();
        let path = Path::new(MockFiles::FIXTURE_FOLDER).join("pruefordnung.pdf");
        let source = SourceFile::new(DocumentId::new("doc-pruefordnung"), &path, "ab").unwrap();
        let reports = Arc::new(Mutex::new(0));
        let counter = Arc::clone(&reports);
        let with = parser
            .parse_with_progress(
                &source,
                CancellationToken::new(),
                Arc::new(move |_| *counter.lock().unwrap() += 1),
            )
            .await
            .unwrap();
        let without = parser
            .parse(&source, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(with, without);
        assert_eq!(*reports.lock().unwrap(), 0);
    });
}

#[test]
fn k76_the_mock_ingestor_forwards_pages_and_sizes() {
    block_on(async {
        let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::new(64));
        let index: Arc<dyn Index> = Arc::new(MockIndex::new(embedder.space(), 0.5));
        let store = Arc::new(MockStore::new());
        let files = Arc::new(MockFiles::fixtures());
        let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
        let ingestor = Arc::new(MockIngestor::new(
            Arc::new(PagedParser(MockParser::new())),
            Arc::new(MockChunker::new(Arc::clone(&tokens), 400)),
            Arc::clone(&embedder),
            Arc::clone(&index),
            Arc::clone(&store) as Arc<dyn Store>,
            Arc::clone(&files),
        ));
        let answerer = Arc::new(MockAnswerer::new(
            embedder,
            index,
            None,
            Arc::new(MockGenerator::new("")) as Arc<dyn Generator>,
            PipelineConfig::default(),
        ));
        let kb = KnowledgeBase::new(ingestor, answerer, Arc::clone(&store) as Arc<dyn Store>);
        kb.add_folder(Path::new(MockFiles::FIXTURE_FOLDER))
            .await
            .unwrap();
        let events = Arc::new(Mutex::new(Vec::<IngestEvent>::new()));
        let sink = Arc::clone(&events);
        kb.sync(
            Arc::new(move |e| sink.lock().unwrap().push(e)),
            Arc::new(|_| {}),
            SyncMode::Normal,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        let events = events.lock().unwrap().clone();
        let pdf: Vec<&IngestEvent> = events
            .iter()
            .filter(|e| e.path.ends_with("pruefordnung.pdf"))
            .collect();
        let pages: Vec<Option<(u32, u32)>> = pdf
            .iter()
            .filter(|e| matches!(e.status, FileStatus::Parsing { .. }))
            .map(|e| e.status.progress().map(|p| (p.done, p.total)))
            .collect();
        assert_eq!(pages, [None, Some((1, 3)), Some((2, 3)), Some((3, 3))]);
        // Every event of a listed file carries its size.
        assert!(events.iter().all(|e| e.size_bytes.is_some()), "{events:?}");
        // Other formats report no pages.
        assert!(
            events
                .iter()
                .all(|e| e.path.ends_with("pruefordnung.pdf") || e.status.progress().is_none())
        );
    });
}
