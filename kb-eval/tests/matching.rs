//! Matching hits against catalogue locations (N19), found and rank (N20), and the
//! evaluation of large answers (N38).

mod common;

use std::time::Instant;

use common::*;
use kb_core::{Anchor, CellRange, Chunk};
use kb_eval::matching::{
    CorpusDocuments, ExpectedAnchor, Location, Place, TRACKED_CHANGES_DOCUMENT,
    TRACKED_CHANGES_STANDS_FOR, fold, parse_a1,
};
use kb_eval::passes::ranks;
use kb_eval::report::{AnswerRecord, AnswerTimes, PlaceRecord, QuestionInfo, answer_metrics};

fn folder() -> std::path::PathBuf {
    testdata().join("documents")
}

fn corpus_documents(ids: &[&str]) -> CorpusDocuments {
    CorpusDocuments::new(&folder(), ids.iter().copied())
}

fn location(document: &str, anchor: ExpectedAnchor) -> Location {
    Location {
        document: document.into(),
        anchor,
    }
}

fn headings(items: &[&str]) -> ExpectedAnchor {
    ExpectedAnchor::Headings(items.iter().map(|h| fold(h)).collect())
}

fn cells(sheet: &str, a1: &str) -> ExpectedAnchor {
    ExpectedAnchor::Cells {
        sheet: sheet.into(),
        range: parse_a1(a1).unwrap(),
    }
}

/// Whether `chunk` (a file in `folder`) matches `location`, and through 9E.
fn check(docs: &CorpusDocuments, chunk: &Chunk, location: &Location) -> Option<bool> {
    let document = docs.document_of(&chunk.provenance.source.path);
    Place::new(document, &chunk.provenance)
        .matches(location)
        .map(|m| m.via_tracked_changes)
}

fn range(start_row: u32, start_col: u32, end_row: u32, end_col: u32) -> CellRange {
    CellRange {
        start_row,
        start_col,
        end_row,
        end_col,
    }
}

#[test]
fn format_rules_table() {
    let docs = corpus_documents(&[
        "pruefordnung",
        "wartung-scan",
        "schulung",
        "budget",
        "onboarding",
        "faq",
        "notizen",
    ]);
    let yes = Some(false);
    let no = None;
    let sheet_chunk = |name: &str, r: CellRange| {
        chunk(
            "budget.xlsx",
            0,
            vec![Anchor::Sheet {
                sheet: name.into(),
                range: r,
            }],
            &[],
        )
    };
    let cases: Vec<(&str, Chunk, Location, Option<bool>)> = vec![
        // PDF and images over the page, also a chunk on two pages.
        (
            "pdf page",
            chunk("pruefordnung.pdf", 0, vec![page(2)], &[]),
            location("pruefordnung", ExpectedAnchor::Page(2)),
            yes,
        ),
        (
            "pdf two pages",
            chunk("pruefordnung.pdf", 1, vec![page(1), page(2)], &[]),
            location("pruefordnung", ExpectedAnchor::Page(2)),
            yes,
        ),
        (
            "pdf other page",
            chunk("pruefordnung.pdf", 0, vec![page(1)], &[]),
            location("pruefordnung", ExpectedAnchor::Page(2)),
            no,
        ),
        (
            "image page",
            chunk("wartung-scan.png", 0, vec![page(1)], &[]),
            location("wartung-scan", ExpectedAnchor::Page(1)),
            yes,
        ),
        // PPTX: slide; in_notes only with a hit in the notes.
        (
            "slide",
            chunk("schulung.pptx", 0, vec![slide(2, false)], &[]),
            location(
                "schulung",
                ExpectedAnchor::Slide {
                    slide: 2,
                    in_notes: false,
                },
            ),
            yes,
        ),
        (
            "slide, hit in notes",
            chunk("schulung.pptx", 0, vec![slide(2, true)], &[]),
            location(
                "schulung",
                ExpectedAnchor::Slide {
                    slide: 2,
                    in_notes: false,
                },
            ),
            yes,
        ),
        (
            "in_notes, hit in notes",
            chunk("schulung.pptx", 0, vec![slide(3, true)], &[]),
            location(
                "schulung",
                ExpectedAnchor::Slide {
                    slide: 3,
                    in_notes: true,
                },
            ),
            yes,
        ),
        (
            "in_notes, hit on the slide",
            chunk("schulung.pptx", 0, vec![slide(3, false)], &[]),
            location(
                "schulung",
                ExpectedAnchor::Slide {
                    slide: 3,
                    in_notes: true,
                },
            ),
            no,
        ),
        (
            "other slide",
            chunk("schulung.pptx", 0, vec![slide(1, false)], &[]),
            location(
                "schulung",
                ExpectedAnchor::Slide {
                    slide: 2,
                    in_notes: false,
                },
            ),
            no,
        ),
        // XLSX: same sheet, overlapping range.
        (
            "B3 against {2,1,2,1}",
            sheet_chunk("Budget", range(2, 1, 2, 1)),
            location("budget", cells("Budget", "B3")),
            yes,
        ),
        (
            "B3:D5 touched at D5",
            sheet_chunk("Budget", range(4, 3, 9, 9)),
            location("budget", cells("Budget", "B3:D5")),
            yes,
        ),
        (
            "AA10 against column 26",
            sheet_chunk("Budget", range(9, 26, 9, 26)),
            location("budget", cells("Budget", "AA10")),
            yes,
        ),
        (
            "other sheet",
            sheet_chunk("Notes", range(2, 1, 2, 1)),
            location("budget", cells("Budget", "B3")),
            no,
        ),
        (
            "adjacent range",
            sheet_chunk("Budget", range(5, 1, 6, 3)),
            location("budget", cells("Budget", "B3:D5")),
            no,
        ),
        (
            "adjacent column",
            sheet_chunk("Budget", range(2, 4, 4, 5)),
            location("budget", cells("Budget", "B3:D5")),
            no,
        ),
        // DOCX, HTML, Markdown: heading path.
        (
            "headings with title and numbering",
            chunk(
                "onboarding.docx",
                0,
                vec![paragraph(4)],
                &["Onboarding Guide", "8 First  Day"],
            ),
            location("onboarding", headings(&["first day"])),
            yes,
        ),
        (
            "headings normalised",
            chunk(
                "notizen.md",
                0,
                vec![paragraph(1)],
                &["Notizen zur Pru\u{308}\u{ad}fung | Teil"],
            ),
            location("notizen", headings(&["NOTIZEN ZUR PRÜFUNG TEIL"])),
            yes,
        ),
        (
            "headings in order",
            chunk(
                "faq.html",
                0,
                vec![paragraph(2)],
                &["FAQ", "Opening Hours", "Weekend"],
            ),
            location("faq", headings(&["opening hours", "weekend"])),
            yes,
        ),
        (
            "headings reversed",
            chunk(
                "faq.html",
                0,
                vec![paragraph(2)],
                &["FAQ", "Opening Hours", "Weekend"],
            ),
            location("faq", headings(&["weekend", "opening hours"])),
            no,
        ),
        (
            "headings without paragraph anchor",
            chunk("faq.html", 0, vec![page(1)], &["Opening Hours"]),
            location("faq", headings(&["opening hours"])),
            no,
        ),
        // Another document never matches.
        (
            "other document",
            chunk("faq.html", 0, vec![paragraph(2)], &["Opening Hours"]),
            location("onboarding", headings(&["opening hours"])),
            no,
        ),
        (
            "other anchor variant",
            chunk("schulung.pptx", 0, vec![page(2)], &[]),
            location(
                "schulung",
                ExpectedAnchor::Slide {
                    slide: 2,
                    in_notes: false,
                },
            ),
            no,
        ),
    ];
    for (name, chunk, location, expected) in cases {
        assert_eq!(check(&docs, &chunk, &location), expected, "{name}");
    }
}

#[test]
fn only_files_below_the_corpus_folder_belong_to_it() {
    let docs = corpus_documents(&["pruefordnung"]);
    let inside = chunk("pruefordnung.pdf", 0, vec![page(2)], &[]);
    let location = location("pruefordnung", ExpectedAnchor::Page(2));
    assert_eq!(check(&docs, &inside, &location), Some(false));
    // Same name in another folder: no match.
    let elsewhere = chunk_in(&testdata(), "pruefordnung.pdf", 0, vec![page(2)], &[]);
    assert_eq!(check(&docs, &elsewhere, &location), None);
    let other_tree = chunk_in(
        &kb_core::mock::fixtures::fixture_path(r"C:\Ablage"),
        "pruefordnung.pdf",
        0,
        vec![page(2)],
        &[],
    );
    assert_eq!(check(&docs, &other_tree, &location), None);
    // Case and NFC as path_key compares them.
    let upper = chunk("PRUEFORDNUNG.PDF", 0, vec![page(2)], &[]);
    assert_eq!(check(&docs, &upper, &location), Some(false));
    // A file without a manifest entry.
    let unknown = chunk("notizen.md", 0, vec![page(2)], &[]);
    assert_eq!(docs.document_of(&unknown.provenance.source.path), None);
}

#[test]
fn tracked_changes_count_like_their_original() {
    let docs = corpus_documents(&[TRACKED_CHANGES_STANDS_FOR, TRACKED_CHANGES_DOCUMENT, "faq"]);
    let file = format!("{TRACKED_CHANGES_DOCUMENT}.docx");
    let original = format!("{TRACKED_CHANGES_STANDS_FOR}.docx");
    let evidence = location(TRACKED_CHANGES_STANDS_FOR, headings(&["§ 3 Nutzung"]));
    let in_9e = chunk(
        &file,
        0,
        vec![paragraph(5)],
        &["Mustervertrag", "§ 3 Nutzung"],
    );
    assert_eq!(
        check(&docs, &in_9e, &evidence),
        Some(true),
        "9E counts, marked"
    );
    let in_8 = chunk(
        &original,
        0,
        vec![paragraph(5)],
        &["Mustervertrag", "§ 3 Nutzung"],
    );
    assert_eq!(
        check(&docs, &in_8, &evidence),
        Some(false),
        "Nr. 8 itself, not marked"
    );
    let other_anchor = chunk(
        &file,
        0,
        vec![paragraph(5)],
        &["Mustervertrag", "§ 4 Haftung"],
    );
    assert_eq!(check(&docs, &other_anchor, &evidence), None);
    let other_document = chunk(
        "faq.html",
        0,
        vec![paragraph(5)],
        &["Mustervertrag", "§ 3 Nutzung"],
    );
    assert_eq!(check(&docs, &other_document, &evidence), None);
    // 9E does not stand for anything else, and nothing stands for 9E.
    let faq = location("faq", headings(&["§ 3 Nutzung"]));
    assert_eq!(check(&docs, &in_9e, &faq), None);
    let evidence_in_9e = location(TRACKED_CHANGES_DOCUMENT, headings(&["§ 3 Nutzung"]));
    assert_eq!(check(&docs, &in_8, &evidence_in_9e), None);
}

fn place(number: u32, parts: &[u32]) -> PlaceRecord {
    PlaceRecord {
        number,
        chunk_id: format!("c#{number}"),
        document: Some("d".into()),
        other_file: None,
        anchors: Vec::new(),
        heading_path: Vec::new(),
        retrieval_score: None,
        vector_score: None,
        rerank_score: None,
        evidence_parts: parts.to_vec(),
        near_miss: false,
        via_tracked_changes: false,
    }
}

#[test]
fn found_needs_every_part_and_the_rank_is_the_worst_part() {
    // Part 1 on rank 2, part 2 on rank 7.
    let mut list: Vec<PlaceRecord> = (1..=10).map(|n| place(n, &[])).collect();
    list[1] = place(2, &[1]);
    list[6] = place(7, &[2]);
    let (parts, rank) = ranks(&list, &[1, 2]);
    assert_eq!(
        parts.iter().map(|p| p.rank).collect::<Vec<_>>(),
        [Some(2), Some(7)]
    );
    assert_eq!(rank, Some(7));
    let found = |k: u32| rank.is_some_and(|r| r <= k);
    assert!(found(10) && found(8) && found(7));
    assert!(!found(5));
    // One part missing: not found.
    let (_, rank) = ranks(&list[..6], &[1, 2]);
    assert_eq!(rank, None);
    // Alternatives of one part: either is enough, the first counts.
    let mut alternatives: Vec<PlaceRecord> = (1..=5).map(|n| place(n, &[])).collect();
    alternatives[3] = place(4, &[1]);
    assert_eq!(ranks(&alternatives, &[1]).1, Some(4));
    alternatives[1] = place(2, &[1]);
    assert_eq!(ranks(&alternatives, &[1]).1, Some(2));
    // An unanswerable question has no rank.
    assert_eq!(ranks(&alternatives, &[]).1, None);
}

#[test]
fn unanswerable_questions_are_not_in_the_hit_rate() {
    let info = |id: &str, answerable: bool| QuestionInfo {
        id: id.into(),
        question: String::new(),
        content_sha256: String::new(),
        language: "de".into(),
        kind: if answerable { "fact" } else { "unanswerable" }.into(),
        features: Vec::new(),
        answerable,
        parts: if answerable { vec![1] } else { Vec::new() },
        evidence_not_indexed: Vec::new(),
    };
    let infos = vec![info("a", true), info("b", false)];
    let record = |id: &str, found: bool| kb_eval::report::SearchQuestionRecord {
        id: id.into(),
        error: None,
        calls: Vec::new(),
        parts: Vec::new(),
        rank: found.then_some(1),
        found: [(10, found)].into_iter().collect(),
        hits: Vec::new(),
    };
    let m = kb_eval::report::search_metrics(&infos, &[record("a", true), record("b", true)], &[10]);
    assert_eq!((m.all.hit_at[&10].found, m.all.hit_at[&10].total), (1, 1));
}

fn answer(citations: usize, text_len: usize) -> (QuestionInfo, Vec<Chunk>, String) {
    let info = QuestionInfo {
        id: "de-01".into(),
        question: String::new(),
        content_sha256: String::new(),
        language: "de".into(),
        kind: "fact".into(),
        features: Vec::new(),
        answerable: true,
        parts: vec![1],
        evidence_not_indexed: Vec::new(),
    };
    let chunks = (0..citations)
        .map(|i| {
            chunk(
                "pruefordnung.pdf",
                i as u32,
                vec![page(1 + (i % 3) as u32)],
                &["Prüfordnung"],
            )
        })
        .collect();
    let mut text = String::with_capacity(text_len);
    let mut n = 0;
    while text.len() < text_len {
        n += 1;
        text.push_str(&format!("Satz [{}]. ", n % 20_000 + 1));
    }
    (info, chunks, text)
}

/// The evaluation of one answer: every citation matched, then the metrics.
fn evaluate(info: &QuestionInfo, chunks: &[Chunk], text: &str) -> u64 {
    let docs = corpus_documents(&["pruefordnung"]);
    let evidence = location("pruefordnung", ExpectedAnchor::Page(2));
    let citations: Vec<PlaceRecord> = chunks
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut p = place(i as u32 + 1, &[]);
            if check(&docs, c, &evidence).is_some() {
                p.evidence_parts = vec![1];
            }
            p
        })
        .collect();
    let record = AnswerRecord {
        id: info.id.clone(),
        error: None,
        events: vec!["done".into()],
        sources: citations.clone(),
        text: text.to_owned(),
        citations,
        outcome: Some("complete".into()),
        failure: None,
        no_sources: false,
        times: AnswerTimes::default(),
    };
    answer_metrics(std::slice::from_ref(info), &[record])
        .citation_on_evidence
        .found
}

#[test]
fn large_answers_are_evaluated_in_linear_time() {
    // 1 MB of text with 20,000 markers and as many citations, and a tenth of it.
    let (info, big_chunks, big_text) = answer(20_000, 1_000_000);
    let (_, small_chunks, small_text) = answer(2_000, 100_000);
    let time = |chunks: &[Chunk], text: &str| {
        let start = Instant::now();
        let found = evaluate(&info, chunks, text);
        (start.elapsed().as_secs_f64(), found)
    };
    let _ = time(&small_chunks, &small_text);
    let (small, small_found) = time(&small_chunks, &small_text);
    let (big, big_found) = time(&big_chunks, &big_text);
    assert_eq!(small_found, 667);
    assert_eq!(big_found, 6_667);
    let factor = big / small.max(1e-6);
    eprintln!("N38: evaluation 100 KB {small:.4} s, 1 MB {big:.4} s, factor {factor:.1}");
    assert!(factor <= 20.0, "factor {factor}");
}

#[test]
fn a_heading_path_of_a_thousand_elements_does_not_panic() {
    let docs = corpus_documents(&["faq"]);
    let long: Vec<String> = (0..1_000)
        .map(|i| format!("Heading {i} \u{202e}\u{0}"))
        .collect();
    let refs: Vec<&str> = long.iter().map(String::as_str).collect();
    let hit = chunk("faq.html", 0, vec![paragraph(1)], &refs);
    let expected = location(
        "faq",
        ExpectedAnchor::Headings(long.iter().map(|h| fold(h)).collect()),
    );
    assert_eq!(check(&docs, &hit, &expected), Some(false));
    let missing = location("faq", headings(&["Heading 999", "Heading 1"]));
    assert_eq!(check(&docs, &hit, &missing), None);
}
