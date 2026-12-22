//! Locations, `get_document`, `list_documents` and read only (J13, J16 to J18).

mod common;

use std::path::Path;

use common::*;
use kb_core::{
    Anchor, BoundingBox, CancellationToken, CellRange, Document, DocumentFormat, DocumentRecord,
    DocumentStatus, Element, ElementKind, ErrorKind, SearchRequest, Table, UiLanguage,
};
use kb_mcp::location;
use serde_json::{Value, json};

fn page(page: u32) -> Anchor {
    Anchor::Page {
        page,
        bbox: BoundingBox {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        },
    }
}

fn slide(slide: u32, in_notes: bool) -> Anchor {
    Anchor::Slide { slide, in_notes }
}

fn sheet(name: &str, start_row: u32, start_col: u32, end_row: u32, end_col: u32) -> Anchor {
    Anchor::Sheet {
        sheet: name.into(),
        range: CellRange {
            start_row,
            start_col,
            end_row,
            end_col,
        },
    }
}

#[test]
fn j13_locations_in_both_languages() {
    let cases: Vec<(Vec<Anchor>, &str, &str)> = vec![
        (vec![page(3)], "S. 3", "p. 3"),
        (vec![page(3), page(4), page(5)], "S. 3–5", "p. 3–5"),
        (vec![page(3), page(5)], "S. 3, S. 5", "p. 3, p. 5"),
        (
            vec![page(2), page(3), page(7)],
            "S. 2–3, S. 7",
            "p. 2–3, p. 7",
        ),
        (vec![page(4), page(4)], "S. 4", "p. 4"),
        (vec![slide(2, false)], "Folie 2", "Slide 2"),
        (vec![slide(2, true)], "Folie 2 (Notizen)", "Slide 2 (notes)"),
        (
            vec![slide(2, false), slide(2, true)],
            "Folie 2, Folie 2 (Notizen)",
            "Slide 2, Slide 2 (notes)",
        ),
        (
            vec![sheet("Budget", 2, 1, 4, 3)],
            "Blatt „Budget“, B3:D5",
            "Sheet \"Budget\", B3:D5",
        ),
        (
            vec![sheet("Budget", 2, 1, 2, 1)],
            "Blatt „Budget“, B3",
            "Sheet \"Budget\", B3",
        ),
        (
            vec![sheet("Q", 0, 26, 9, 701)],
            "Blatt „Q“, AA1:ZZ10",
            "Sheet \"Q\", AA1:ZZ10",
        ),
        (
            vec![sheet("Q", 0, 25, 0, 25)],
            "Blatt „Q“, Z1",
            "Sheet \"Q\", Z1",
        ),
        (
            vec![sheet("Plan \"2026\"", 0, 0, 1, 1)],
            "Blatt „Plan \"2026\"“, A1:B2",
            "Sheet \"Plan \"2026\"\", A1:B2",
        ),
        (
            vec![Anchor::Paragraph { element: 0 }],
            "Absatz 1",
            "Paragraph 1",
        ),
        (
            vec![
                Anchor::Paragraph { element: 4 },
                Anchor::Paragraph { element: 4 },
            ],
            "Absatz 5",
            "Paragraph 5",
        ),
        (
            vec![page(1), Anchor::Paragraph { element: 2 }],
            "S. 1, Absatz 3",
            "p. 1, Paragraph 3",
        ),
    ];
    for (anchors, german, english) in cases {
        assert_eq!(
            location(&anchors, UiLanguage::German),
            german,
            "{anchors:?}"
        );
        assert_eq!(
            location(&anchors, UiLanguage::English),
            english,
            "{anchors:?}"
        );
    }
    for chunk in kb_core::mock::fixtures::chunks() {
        for language in [UiLanguage::German, UiLanguage::English] {
            assert!(!location(&chunk.provenance.anchors, language).is_empty());
        }
    }
}

#[tokio::test]
async fn j13_locations_over_mcp_follow_the_language() {
    for language in [UiLanguage::German, UiLanguage::English] {
        let kit = Options::new().language(language).build().await;
        let (mut client, _task) = connect(&kit.server);
        let result = checked_tool(
            &mut client,
            "search",
            json!({"query": "Prüfung Gerät Budget Folie", "limit": 20}),
        )
        .await;
        let hits = result["structuredContent"]["hits"].as_array().unwrap();
        assert!(!hits.is_empty());
        let facade = kit
            .kb
            .search(
                &SearchRequest::new("Prüfung Gerät Budget Folie", 20),
                CancellationToken::new(),
            )
            .await
            .unwrap();
        for (hit, want) in hits.iter().zip(&facade) {
            let expected = location(&want.chunk.provenance.anchors, language);
            assert!(!expected.is_empty());
            assert_eq!(hit["location"], expected);
            assert!(text(&result).contains(&expected));
        }
    }
}

/// Fetches the whole text of `id` section by section with `max_chars` 1000 and checks
/// the sections; returns the joined text.
async fn sections(client: &mut Client, id: &str, start: Option<u64>) -> String {
    let mut parts = Vec::new();
    let mut next = Some(start.unwrap_or(0));
    while let Some(start) = next {
        let result = checked_tool(
            client,
            "get_document",
            json!({"document_id": id, "start_element": start, "max_chars": 1000}),
        )
        .await;
        let structured = &result["structuredContent"];
        assert_eq!(result["isError"], false, "{result}");
        assert_eq!(structured["start_element"], start);
        let text = structured["text"].as_str().unwrap().to_owned();
        let following = structured["next_element"].as_u64();
        if text.chars().count() > 1000 {
            // Only a single element may exceed the limit.
            assert!(!text.contains("\n\n"), "section over the limit: {text}");
        }
        if let Some(n) = following {
            assert!(n > start);
        }
        parts.push(text);
        next = following;
    }
    parts.join("\n\n")
}

#[tokio::test]
async fn j16_sections_join_to_the_whole_text_for_every_fixture() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    for (name, document) in kb_core::mock::fixtures::documents() {
        let id = format!(
            "doc-{}",
            Path::new(&name).file_stem().unwrap().to_str().unwrap()
        );
        let whole = checked_tool(
            &mut client,
            "get_document",
            json!({"document_id": id, "max_chars": 100000}),
        )
        .await;
        let structured = &whole["structuredContent"];
        assert_eq!(structured["next_element"], Value::Null, "{name}");
        assert_eq!(structured["resource_uri"], kb_mcp::document_uri(&id));
        assert_eq!(structured["file_name"], name);
        assert_eq!(structured["elements_total"], document.elements.len());
        assert_eq!(structured["status"]["type"], "indexed");
        assert_eq!(structured["outdated"], false);
        let joined = sections(&mut client, &id, None).await;
        assert_eq!(joined, structured["text"].as_str().unwrap(), "{name}");
        // Tables come character for character, furniture is left out.
        for element in &document.elements {
            match &element.kind {
                ElementKind::Table(_) => assert!(joined.contains(&element.text)),
                ElementKind::Furniture => assert!(!joined.contains(&element.text)),
                _ => {}
            }
        }
    }
}

fn element(kind: ElementKind, text: &str, anchors: Vec<Anchor>) -> Element {
    Element {
        kind,
        text: text.into(),
        anchors,
    }
}

fn table() -> ElementKind {
    ElementKind::Table(Table {
        num_rows: 2,
        num_cols: 2,
        cells: Vec::new(),
    })
}

fn heading(level: u8) -> ElementKind {
    ElementKind::Heading { level }
}

/// Own documents: a PDF with every element kind, a PPTX with notes, an XLSX with a
/// quoted sheet name and a DOCX.
fn own_documents() -> Vec<Document> {
    let pdf = document(
        "bericht.pdf",
        DocumentFormat::Pdf,
        vec![
            element(heading(0), "Titel", vec![page(1)]),
            element(ElementKind::Text, "Absatz eins", vec![page(1)]),
            element(ElementKind::Furniture, "Kopfzeile Seite", vec![page(2)]),
            element(heading(6), "Tief", vec![page(2)]),
            element(heading(9), "Tiefer", vec![page(2)]),
            element(
                table(),
                "| a | b |\n| --- | --- |\n| 1 | 2 |",
                vec![page(2)],
            ),
            element(
                ElementKind::Text,
                "Inhalt mit <!-- page 9 --> darin",
                vec![page(3)],
            ),
            element(
                ElementKind::Text,
                "# keine Überschrift\nzweite Zeile",
                vec![page(3)],
            ),
            element(ElementKind::ListItem, "Punkt", vec![page(3)]),
            element(ElementKind::Picture, "", vec![page(3)]),
            element(ElementKind::Caption, "Bild 1", vec![page(4)]),
            element(heading(1), "Eins", vec![page(4)]),
        ],
    );
    let pptx = document(
        "vortrag.pptx",
        DocumentFormat::Pptx,
        vec![
            element(heading(1), "Folientitel", vec![slide(1, false)]),
            element(ElementKind::Text, "Inhalt der Folie", vec![slide(1, false)]),
            element(ElementKind::Text, "Notiz zur Folie", vec![slide(1, true)]),
            element(ElementKind::Text, "Zweite Folie", vec![slide(2, false)]),
        ],
    );
    let xlsx = document(
        "zahlen.xlsx",
        DocumentFormat::Xlsx,
        vec![
            element(
                table(),
                "| x |\n| --- |\n| 1 |",
                vec![sheet("Plan \"A\"", 0, 0, 2, 0)],
            ),
            element(
                table(),
                "| y |\n| --- |\n| 2 |",
                vec![sheet("Rest", 0, 0, 2, 0)],
            ),
        ],
    );
    let docx = document(
        "brief.docx",
        DocumentFormat::Docx,
        vec![
            element(heading(1), "Brief", vec![Anchor::Paragraph { element: 0 }]),
            element(
                ElementKind::Text,
                "Text des Briefs",
                vec![Anchor::Paragraph { element: 1 }],
            ),
        ],
    );
    vec![pdf, pptx, xlsx, docx]
}

fn record(document: &Document, status: DocumentStatus) -> DocumentRecord {
    DocumentRecord {
        id: document.source.document_id.clone(),
        path: document.source.path.clone(),
        format: document.format,
        title: document.title.clone(),
        content_hash: Some(document.source.content_hash.clone()),
        size_bytes: Some(1000),
        modified_at: None,
        status,
    }
}

/// A kit whose library is the own documents plus a failed one, a queued one without
/// content and a queued one with the content of an earlier version.
async fn own_kit() -> Kit {
    let kit = Options::new().build().await;
    let documents = own_documents();
    let mut records: Vec<DocumentRecord> = documents
        .iter()
        .map(|d| record(d, DocumentStatus::Indexed { chunks: 1 }))
        .collect();
    let failed = document("kaputt.pdf", DocumentFormat::Pdf, Vec::new());
    records.push(record(
        &failed,
        DocumentStatus::Failed {
            kind: ErrorKind::Parse,
            message: format!(r"parser error: {FOLDER}\kaputt.pdf"),
        },
    ));
    let waiting = document("neu.md", DocumentFormat::Markdown, Vec::new());
    records.push(record(&waiting, DocumentStatus::Queued));
    let mut changed = document(
        "alt.md",
        DocumentFormat::Markdown,
        vec![element(ElementKind::Text, "Frühere Fassung", vec![])],
    );
    changed.title = Some("Alte Notiz".into());
    records.push(record(&changed, DocumentStatus::Queued));
    let mut contents = documents;
    contents.push(changed);
    kit.store.set_listing(records, contents);
    kit
}

const EXPECTED_PDF: &str = "<!-- page 1 -->\n# Titel\n\nAbsatz eins\n\n<!-- page 2 -->\n###### Tief\n\n\
###### Tiefer\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n<!-- page 3 -->\nInhalt mit <\\!-- page 9 --> darin\
\n\n\\# keine Überschrift\nzweite Zeile\n\n- Punkt\n\n<!-- page 4 -->\nBild 1\n\n# Eins";

const EXPECTED_PPTX: &str = "<!-- slide 1 -->\n# Folientitel\n\nInhalt der Folie\n\n<!-- slide 1 notes -->\n\
Notiz zur Folie\n\n<!-- slide 2 -->\nZweite Folie";

const EXPECTED_XLSX: &str = "<!-- sheet \"Plan \\\"A\\\"\" -->\n| x |\n| --- |\n| 1 |\n\n<!-- sheet \"Rest\" -->\n| y |\n| --- |\n| 2 |";

const EXPECTED_DOCX: &str = "# Brief\n\nText des Briefs";

#[tokio::test]
async fn j16_rendering_markers_masking_and_starts() {
    let kit = own_kit().await;
    let (mut client, _task) = connect(&kit.server);
    for (id, expected) in [
        ("doc-bericht", EXPECTED_PDF),
        ("doc-vortrag", EXPECTED_PPTX),
        ("doc-zahlen", EXPECTED_XLSX),
        ("doc-brief", EXPECTED_DOCX),
    ] {
        let result = checked_tool(&mut client, "get_document", json!({"document_id": id})).await;
        assert_eq!(result["structuredContent"]["text"], expected, "{id}");
        assert_eq!(text(&result), expected, "{id}");
        let joined = sections(&mut client, id, None).await;
        assert_eq!(joined, expected);
        assert!(links(&result).is_empty());
    }
    // Small sections of the PDF join to the same text.
    let mut parts = Vec::new();
    let mut next = Some(0u64);
    while let Some(start) = next {
        let result = checked_tool(
            &mut client,
            "get_document",
            json!({"document_id": "doc-bericht", "start_element": start, "max_chars": 1000}),
        )
        .await;
        parts.push(
            result["structuredContent"]["text"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
        next = result["structuredContent"]["next_element"].as_u64();
    }
    assert_eq!(parts.join("\n\n"), EXPECTED_PDF);

    for (arguments, starts_with) in [
        (
            json!({"document_id": "doc-bericht", "page": 3}),
            "<!-- page 3 -->\nInhalt mit",
        ),
        (
            json!({"document_id": "doc-bericht", "page": 2}),
            "<!-- page 2 -->\n###### Tief",
        ),
        (
            json!({"document_id": "doc-vortrag", "slide": 2}),
            "<!-- slide 2 -->\nZweite Folie",
        ),
        (
            json!({"document_id": "doc-zahlen", "sheet": "Rest"}),
            "<!-- sheet \"Rest\" -->",
        ),
        (
            json!({"document_id": "doc-zahlen", "sheet": "Plan \"A\""}),
            "<!-- sheet \"Plan",
        ),
        (
            json!({"document_id": "doc-brief", "start_element": 1}),
            "Text des Briefs",
        ),
    ] {
        let result = checked_tool(&mut client, "get_document", arguments.clone()).await;
        let text = result["structuredContent"]["text"].as_str().unwrap();
        assert!(text.starts_with(starts_with), "{arguments}: {text}");
    }
    let result = checked_tool(
        &mut client,
        "get_document",
        json!({"document_id": "doc-vortrag", "slide": 1}),
    )
    .await;
    assert_eq!(result["structuredContent"]["start_element"], 0);

    // Errors.
    for (arguments, kind) in [
        (json!({"document_id": "doc-unbekannt"}), "not_found"),
        (json!({"document_id": "doc-kaputt"}), "not_found"),
        (json!({"document_id": "doc-neu"}), "not_found"),
        (
            json!({"document_id": "doc-bericht", "start_element": 12}),
            "invalid_input",
        ),
        (
            json!({"document_id": "doc-brief", "page": 1}),
            "invalid_input",
        ),
        (
            json!({"document_id": "doc-bericht", "page": 99}),
            "invalid_input",
        ),
        (
            json!({"document_id": "doc-zahlen", "sheet": "Fehlt"}),
            "invalid_input",
        ),
        (
            json!({"document_id": "doc-bericht", "slide": 1}),
            "invalid_input",
        ),
        (
            json!({"document_id": "doc-bericht", "start_element": 0, "page": 1}),
            "invalid_input",
        ),
        (
            json!({"document_id": "doc-bericht", "max_chars": 999}),
            "invalid_input",
        ),
        (
            json!({"document_id": "doc-bericht", "max_chars": 100001}),
            "invalid_input",
        ),
        (json!({"document_id": 5}), "invalid_input"),
    ] {
        let result = checked_tool(&mut client, "get_document", arguments.clone()).await;
        assert_eq!(error_kind(&result), kind, "{arguments}");
    }
    let result = checked_tool(
        &mut client,
        "get_document",
        json!({"document_id": "doc-kaputt"}),
    )
    .await;
    assert!(
        result["structuredContent"]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("failed")
    );
    let result = checked_tool(
        &mut client,
        "get_document",
        json!({"document_id": "doc-neu"}),
    )
    .await;
    assert!(
        result["structuredContent"]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("queued")
    );
    // Queued with the content of an earlier version.
    let result = checked_tool(
        &mut client,
        "get_document",
        json!({"document_id": "doc-alt"}),
    )
    .await;
    let structured = &result["structuredContent"];
    assert_eq!(structured["status"], json!({"type": "queued"}));
    assert_eq!(structured["outdated"], true);
    assert_eq!(structured["text"], "Frühere Fassung");
    assert_eq!(structured["title"], "Alte Notiz");
}

#[tokio::test]
async fn j16_citation_paragraph_starts_at_its_element() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let documents = kb_core::mock::fixtures::documents();
    let mut checked = 0;
    for chunk in kb_core::mock::fixtures::chunks() {
        for anchor in &chunk.provenance.anchors {
            let Anchor::Paragraph { element } = anchor else {
                continue;
            };
            let id = chunk.document_id().as_str();
            let document = documents.get(&chunk.provenance.source.name).unwrap();
            let wanted = &document.elements[*element as usize];
            let result = checked_tool(
                &mut client,
                "get_document",
                json!({"document_id": id, "start_element": element}),
            )
            .await;
            let text = result["structuredContent"]["text"].as_str().unwrap();
            let first_line = wanted.text.lines().next().unwrap_or_default();
            assert!(text.contains(first_line), "{id} {element}");
            let before_block = text.split("\n\n").next().unwrap();
            assert!(
                before_block.contains(first_line),
                "{id} {element}: {before_block}"
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[tokio::test]
async fn j17_list_documents_pages_and_statuses() {
    let kit = Options::new().build().await;
    let records = many_records(2500);
    kit.store.set_listing(records.clone(), Vec::new());
    let (mut client, _task) = connect(&kit.server);
    let mut seen = Vec::new();
    for offset in [0, 1000, 2000] {
        let result = checked_tool(
            &mut client,
            "list_documents",
            json!({"offset": offset, "limit": 1000}),
        )
        .await;
        let structured = &result["structuredContent"];
        assert_eq!(structured["total"], 2500);
        assert_eq!(structured["offset"], offset);
        seen.extend(structured["documents"].as_array().unwrap().clone());
        assert!(links(&result).is_empty());
    }
    assert_eq!(seen.len(), 2500);
    for (entry, record) in seen.iter().zip(&records) {
        assert_eq!(entry["document_id"], record.id.as_str());
        assert_eq!(
            entry["resource_uri"],
            kb_mcp::document_uri(record.id.as_str())
        );
        assert_eq!(
            entry["file_name"],
            record.path.file_name().unwrap().to_str().unwrap()
        );
        assert_eq!(entry["format"], "pdf");
        assert_eq!(entry["title"], json!(record.title));
        let status = match &record.status {
            DocumentStatus::Indexed { chunks } => json!({"type": "indexed", "chunks": chunks}),
            DocumentStatus::Queued => json!({"type": "queued"}),
            DocumentStatus::Failed { .. } => json!({"type": "failed", "kind": "parse"}),
        };
        assert_eq!(entry["status"], status);
        assert!(!entry.to_string().contains(FOLDER_MARK));
        assert!(!entry.to_string().contains("parser error"));
    }
    let result = checked_tool(&mut client, "list_documents", json!({})).await;
    let documents = result["structuredContent"]["documents"].as_array().unwrap();
    assert_eq!(documents.len(), 200);
    assert_eq!(documents[0]["document_id"], "doc-00000");
    assert!(!text(&result).contains(FOLDER_MARK));
    let result = checked_tool(&mut client, "list_documents", json!({"offset": 5000})).await;
    assert_eq!(result["isError"], false);
    assert_eq!(result["structuredContent"]["documents"], json!([]));
    for limit in [0, 1001] {
        let result = checked_tool(&mut client, "list_documents", json!({"limit": limit})).await;
        assert_eq!(error_kind(&result), "invalid_input");
    }
    let result = checked_tool(&mut client, "list_documents", json!({"offset": -1})).await;
    assert_eq!(error_kind(&result), "invalid_input");
}

#[tokio::test]
async fn j18_read_only_under_repeated_calls() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    for _ in 0..5 {
        for (tool, arguments) in [
            ("search", json!({"query": "Prüfplan"})),
            ("search", json!({"query": ""})),
            ("ask", json!({"question": "Wie oft wird geprüft?"})),
            ("ask", json!({"question": "Wie oft?", "level": "slow"})),
            ("get_document", json!({"document_id": "doc-notizen"})),
            (
                "get_document",
                json!({"document_id": "doc-notizen", "max_chars": 5}),
            ),
            ("list_documents", json!({})),
            ("list_documents", json!({"limit": 0})),
        ] {
            let result = checked_tool(&mut client, tool, arguments).await;
            assert!(result["structuredContent"].is_object());
        }
        for (method, params) in [
            ("resources/list", json!({})),
            ("resources/list", json!({"cursor": "nope"})),
            (
                "resources/read",
                json!({"uri": "ragoxide://document/doc-notizen"}),
            ),
            ("resources/read", json!({"uri": "https://example.invalid/"})),
        ] {
            client.request(method, params).await;
        }
    }
    assert_eq!(kit.store.writes(), 0);
    assert_eq!(kit.ingestor.calls(), 0);
}
