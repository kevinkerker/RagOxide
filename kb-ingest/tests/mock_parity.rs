//! The same sequence over the `MockIngestor` and over this crate gives the same
//! library (H49).
#![cfg(windows)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::*;
use kb_core::mock::*;
use kb_core::*;

/// One side of the comparison: a knowledge base, its store and index, and how its
/// paths map to file names.
struct Side {
    kb: Arc<KnowledgeBase>,
    store: Arc<dyn Store>,
    index: Arc<MockIndex>,
    embedder: Arc<dyn Embedder>,
    folder: PathBuf,
    rt: tokio::runtime::Runtime,
}

impl Side {
    fn name(&self, path: &Path) -> String {
        path.strip_prefix(&self.folder)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| format!("outside: {}", path.display()))
    }

    fn sync(&self, mode: SyncMode) -> Vec<String> {
        let results = self
            .rt
            .block_on(self.kb.sync(
                Arc::new(|_| {}),
                Arc::new(|_| {}),
                mode,
                CancellationToken::new(),
            ))
            .unwrap();
        let mut lines: Vec<String> = results
            .iter()
            .map(|r| format!("{} {}", self.name(&r.path), status(&r.status)))
            .collect();
        lines.sort();
        lines
    }

    /// Records, contents, chunks per document and settings, with id, folder, hash, size
    /// and time masked.
    fn library(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for record in self.rt.block_on(self.store.documents()).unwrap() {
            let name = self.name(&record.path);
            let document_status = match &record.status {
                DocumentStatus::Indexed { chunks } => format!("indexed {chunks}"),
                DocumentStatus::Queued => "queued".into(),
                DocumentStatus::Failed { kind, .. } => format!("failed {kind:?}"),
            };
            lines.push(format!(
                "record {name} {:?} {:?} {document_status} hash={} size={} time={}",
                record.format,
                record.title,
                record.content_hash.is_some(),
                record.size_bytes.is_some(),
                record.modified_at.is_some(),
            ));
            let content = self.rt.block_on(self.store.content(&record.id)).unwrap();
            if let Some(mut document) = content {
                assert_eq!(document.source.document_id, record.id);
                assert_eq!(document.source.content_hash.len(), 64);
                document.source = SourceFile {
                    document_id: DocumentId::new("x"),
                    path: PathBuf::new(),
                    name: document.source.name,
                    content_hash: String::new(),
                };
                lines.push(format!("content {name} {document:?}"));
            }
            let request = SearchRequest {
                text: "Prüfung Gerät Wartung Budget".into(),
                limit: u32::MAX,
                documents: Some(vec![record.id.clone()]),
                mode: SearchMode::Vector,
            };
            let embedding = self
                .rt
                .block_on(self.embedder.embed_query(&request.text))
                .unwrap();
            let mut chunks: Vec<String> = self
                .rt
                .block_on(self.index.search(&request, &embedding))
                .unwrap()
                .into_iter()
                .map(|h| {
                    let ordinal = h.chunk.id.as_str().rsplit('#').next().unwrap().to_owned();
                    format!(
                        "chunk {name} #{ordinal} {:?} {:?}",
                        h.chunk.text, h.chunk.provenance.heading_path
                    )
                })
                .collect();
            chunks.sort();
            lines.extend(chunks);
        }
        let settings = self.rt.block_on(self.store.settings()).unwrap();
        lines.push(format!(
            "watched {:?} excluded {:?}",
            settings
                .watched_folders
                .iter()
                .map(|p| p == &self.folder)
                .collect::<Vec<_>>(),
            settings
                .excluded
                .iter()
                .map(|p| self.name(p))
                .collect::<Vec<_>>()
        ));
        lines.sort();
        lines
    }
}

fn status(status: &FileStatus) -> String {
    match status {
        FileStatus::Indexed { chunks, .. } => format!("indexed {chunks}"),
        FileStatus::Unchanged { .. } => "unchanged".into(),
        FileStatus::Removed { .. } => "removed".into(),
        FileStatus::Failed { kind, .. } => format!("failed {kind:?}"),
        other => format!("{other:?}"),
    }
}

fn answerer(embedder: &Arc<dyn Embedder>, index: &Arc<MockIndex>) -> Arc<MockAnswerer> {
    Arc::new(MockAnswerer::new(
        Arc::clone(embedder),
        Arc::clone(index) as Arc<dyn Index>,
        None,
        Arc::new(MockGenerator::new("")),
        PipelineConfig::default(),
    ))
}

/// H49: the sequence of the criterion over both ingestors.
#[test]
fn h49_the_same_sequence_gives_the_same_library_as_the_mock() {
    // The mock side.
    let files = Arc::new(MockFiles::fixtures());
    let (parts, store, index) = mock_parts();
    let mock = MockIngestor::new(
        parts.parser,
        parts.chunker,
        Arc::clone(&parts.embedder),
        Arc::clone(&index) as Arc<dyn Index>,
        Arc::clone(&store),
        Arc::clone(&files),
    );
    let mock = Side {
        kb: Arc::new(KnowledgeBase::new(
            Arc::new(mock),
            answerer(&parts.embedder, &index),
            Arc::clone(&store),
        )),
        store,
        index,
        embedder: parts.embedder,
        folder: PathBuf::from(MockFiles::FIXTURE_FOLDER),
        rt: runtime(),
    };

    // This crate over real files with the same names.
    let lib = Lib::new();
    for f in FIXTURES {
        lib.file(&format!("Ablage\\{f}"));
    }
    let ours = Side {
        kb: Arc::clone(&lib.kb),
        store: Arc::clone(&lib.store),
        index: Arc::clone(&lib.index),
        embedder: Arc::clone(&lib.embedder),
        folder: lib.p("Ablage"),
        rt: runtime(),
    };

    let mut steps: Vec<(&str, Vec<String>, Vec<String>)> = Vec::new();
    let mut step = |label: &'static str, mode: SyncMode| {
        let a = mock.sync(mode);
        let b = ours.sync(mode);
        steps.push((label, a, b));
        assert_eq!(mock.library(), ours.library(), "library after {label}");
    };
    let both = |f: &dyn Fn(&Side, &Path)| {
        f(&mock, &mock.folder);
        f(&ours, &ours.folder);
    };

    both(&|s, folder| {
        s.rt.block_on(s.kb.add_folder(folder)).unwrap();
    });
    step("first sync", SyncMode::Normal);
    let first = ours.library();
    assert_eq!(first.iter().filter(|l| l.starts_with("record ")).count(), 7);
    assert!(first.iter().filter(|l| l.starts_with("chunk ")).count() > 7);
    assert_eq!(
        first.iter().filter(|l| l.starts_with("content ")).count(),
        7
    );

    files.modify(&mock.folder.join("faq.html")).unwrap();
    lib.modify("Ablage\\faq.html");
    step("after a change", SyncMode::Normal);

    both(&|s, folder| {
        s.rt.block_on(s.kb.exclude(&folder.join("budget.xlsx")))
            .unwrap();
    });
    step("after excluding", SyncMode::Normal);

    both(&|s, folder| {
        s.rt.block_on(s.kb.include(&folder.join("budget.xlsx")))
            .unwrap();
    });
    step("after including", SyncMode::Normal);

    files.remove(&mock.folder.join("notizen.md")).unwrap();
    lib.remove("Ablage\\notizen.md");
    step("after deleting", SyncMode::Normal);

    files.add_file(&mock.folder.join("unbekannt.pdf")).unwrap();
    lib.file("Ablage\\unbekannt.pdf");
    step("with an unknown file", SyncMode::Normal);
    step("retry failed", SyncMode::RetryFailed);
    step("full", SyncMode::Full);

    for (label, a, b) in &steps {
        assert_eq!(a, b, "results of {label}");
    }
}
