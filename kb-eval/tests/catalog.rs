//! Reading the catalogue and the manifest (N18) and robustness (N38).

mod common;

use std::path::Path;
use std::time::Instant;

use common::{corpus, temp, testdata};
use kb_eval::catalog::{self, Kind};
use kb_eval::matching::{ExpectedAnchor, fold, parse_a1};

fn manifest() -> catalog::Manifest {
    catalog::load_manifest(&corpus().join("manifest.toml")).unwrap()
}

#[test]
fn the_corpus_catalogue_reads_as_in_the_file() {
    let manifest = manifest();
    assert_eq!(manifest.documents.len(), 19);
    let catalog = catalog::load_catalog(&corpus().join("questions.toml"), &manifest).unwrap();
    assert_eq!(catalog.questions.len(), 50);
    assert_eq!(catalog.answerable(), 44);
    assert_eq!(catalog.evidence_entries(), 72);
    assert_eq!(catalog.near_miss_entries(), 9);

    // Field by field against an independent reading of the TOML.
    let text = std::fs::read_to_string(corpus().join("questions.toml")).unwrap();
    let raw: toml::Table = toml::from_str(&text).unwrap();
    let raw_questions = raw["questions"].as_array().unwrap();
    for (question, raw) in catalog.questions.iter().zip(raw_questions) {
        assert_eq!(question.id, raw["id"].as_str().unwrap());
        assert_eq!(question.language, raw["language"].as_str().unwrap());
        assert_eq!(question.kind.name(), raw["kind"].as_str().unwrap());
        assert_eq!(question.answerable, raw["answerable"].as_bool().unwrap());
        let features: Vec<&str> = raw["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap())
            .collect();
        assert_eq!(question.features, features);
        let entries = raw
            .get("evidence")
            .and_then(|e| e.as_array())
            .cloned()
            .unwrap_or_default();
        assert_eq!(question.evidence.len(), entries.len(), "{}", question.id);
        for (evidence, entry) in question.evidence.iter().zip(&entries) {
            assert_eq!(
                i64::from(evidence.part),
                entry["part"].as_integer().unwrap()
            );
            assert_eq!(
                evidence.location.document,
                entry["document"].as_str().unwrap()
            );
            assert_eq!(evidence.parallel, entry.get("parallel").is_some());
            let expected = if let Some(page) = entry.get("page") {
                ExpectedAnchor::Page(page.as_integer().unwrap() as u32)
            } else if let Some(slide) = entry.get("slide") {
                ExpectedAnchor::Slide {
                    slide: slide.as_integer().unwrap() as u32,
                    in_notes: entry
                        .get("in_notes")
                        .is_some_and(|v| v.as_bool() == Some(true)),
                }
            } else if let Some(sheet) = entry.get("sheet") {
                ExpectedAnchor::Cells {
                    sheet: sheet.as_str().unwrap().to_owned(),
                    range: parse_a1(entry["cells"].as_str().unwrap()).unwrap(),
                }
            } else {
                ExpectedAnchor::Headings(
                    entry["heading_path"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|h| fold(h.as_str().unwrap()))
                        .collect(),
                )
            };
            assert_eq!(evidence.location.anchor, expected, "{}", question.id);
        }
        let parts: std::collections::BTreeSet<i64> = entries
            .iter()
            .map(|e| e["part"].as_integer().unwrap())
            .collect();
        assert_eq!(
            question
                .parts()
                .iter()
                .map(|p| i64::from(*p))
                .collect::<Vec<_>>(),
            parts.into_iter().collect::<Vec<_>>()
        );
    }
    // en-19 carries in_notes (W6).
    let en19 = catalog.questions.iter().find(|q| q.id == "en-19").unwrap();
    assert!(matches!(
        en19.evidence[0].location.anchor,
        ExpectedAnchor::Slide { in_notes: true, .. }
    ));
    assert_eq!(
        catalog
            .questions
            .iter()
            .filter(|q| q.kind == Kind::Unanswerable)
            .count(),
        6
    );
    // The corpus files fit the manifest.
    let checks = catalog::check_corpus(&corpus().join("documents"), &manifest).unwrap();
    assert_eq!(checks.len(), 19);
}

/// A copy of the test catalogue with `edit` applied to the text of `file`.
fn edited(file: &str, edit: impl Fn(&str) -> String) -> tempfile::TempDir {
    let dir = temp();
    std::fs::create_dir_all(dir.path().join("documents")).unwrap();
    for entry in std::fs::read_dir(testdata().join("documents")).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(
            entry.path(),
            dir.path().join("documents").join(entry.file_name()),
        )
        .unwrap();
    }
    for name in ["questions.toml", "manifest.toml"] {
        let text = std::fs::read_to_string(testdata().join(name)).unwrap();
        let text = if name == file { edit(&text) } else { text };
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

fn load(dir: &Path) -> Result<(), catalog::CatalogError> {
    let manifest = catalog::load_manifest(&dir.join("manifest.toml"))?;
    catalog::load_catalog(&dir.join("questions.toml"), &manifest)?;
    catalog::check_corpus(&dir.join("documents"), &manifest)?;
    Ok(())
}

/// File to change, the change, file named in the error, texts the error must contain.
type Case<'a> = (&'a str, Box<dyn Fn(&str) -> String>, &'a str, &'a [&'a str]);

#[test]
fn errors_name_file_question_and_field() {
    assert!(load(edited("questions.toml", str::to_owned).path()).is_ok());
    let cases: Vec<Case<'_>> = vec![
        (
            "questions.toml",
            Box::new(|t: &str| t.replacen("schema_version = 1", "schema_version = 2", 1)),
            "questions.toml",
            &["schema_version 2"],
        ),
        (
            "manifest.toml",
            Box::new(|t: &str| t.replacen("schema_version = 1", "schema_version = 3", 1)),
            "manifest.toml",
            &["schema_version 3"],
        ),
        (
            "questions.toml",
            Box::new(|t: &str| {
                t.replacen(
                    "kind = \"fact\"\n",
                    "kind = \"fact\"\ncolour = \"red\"\n",
                    1,
                )
            }),
            "questions.toml",
            &["question de-01", "unknown field `colour`"],
        ),
        (
            "questions.toml",
            Box::new(|t: &str| t.replacen("page = 2\n", "page = 2\nweight = 1\n", 1)),
            "questions.toml",
            &["question de-01, evidence 1", "unknown field `weight`"],
        ),
        (
            "questions.toml",
            Box::new(|t: &str| {
                t.replacen(
                    "document = \"wartung-scan\"",
                    "document = \"no-such-document\"",
                    1,
                )
            }),
            "questions.toml",
            &[
                "question de-02, evidence 1",
                "field `document`",
                "no-such-document",
            ],
        ),
        (
            "questions.toml",
            Box::new(|t: &str| {
                t.replacen(
                    "document = \"budget\"\nsheet = \"Budget\"\ncells = \"C4\"",
                    "document = \"budget\"\npage = 4",
                    1,
                )
            }),
            "questions.toml",
            &["question en-01, evidence 1", "anchor fields", "budget"],
        ),
        (
            "questions.toml",
            Box::new(|t: &str| t.replacen("cells = \"C4\"", "cells = \"C0\"", 1)),
            "questions.toml",
            &["question en-01, evidence 1", "field `cells`"],
        ),
        (
            "questions.toml",
            Box::new(|t: &str| t.replacen("page = 2\n", "page = 2\nin_notes = true\n", 1)),
            "questions.toml",
            &["question de-01, evidence 1", "field `in_notes`"],
        ),
        (
            "questions.toml",
            Box::new(|t: &str| t.replacen("id = \"de-02\"", "id = \"de-01\"", 1)),
            "questions.toml",
            &["question de-01", "duplicate"],
        ),
        (
            "manifest.toml",
            Box::new(|t: &str| {
                let at = t.find("sha256 = \"").unwrap() + 10;
                format!("{}{}{}", &t[..at], "0".repeat(64), &t[at + 64..])
            }),
            "pruefordnung.pdf",
            &["document pruefordnung", "field `sha256`"],
        ),
    ];
    for (file, edit, error_file, parts) in cases {
        let dir = edited(file, edit);
        let error = load(dir.path()).expect_err(parts[0]);
        assert_eq!(error.file, error_file, "{error}");
        for part in parts {
            assert!(error.to_string().contains(part), "{part}: {error}");
        }
    }
}

#[test]
fn ten_thousand_questions_read_in_five_seconds() {
    let manifest = catalog::load_manifest(&testdata().join("manifest.toml")).unwrap();
    let mut text = String::from("schema_version = 1\n");
    for i in 0..10_000 {
        text.push_str(&format!(
            "\n[[questions]]\nid = \"de-{i:05}\"\nlanguage = \"de\"\nquestion = \"Frage {i}\"\nanswerable = true\nkind = \"fact\"\nfeatures = [\"scan\"]\nanswer = \"a\"\nshared_terms = []\nterm_variants = []\n\n[[questions.evidence]]\npart = 1\ndocument = \"pruefordnung\"\npage = 2\nquote = \"q\"\n"
        ));
    }
    let dir = temp();
    let path = dir.path().join("questions.toml");
    std::fs::write(&path, text).unwrap();
    let start = Instant::now();
    let catalog = catalog::load_catalog(&path, &manifest).unwrap();
    let took = start.elapsed();
    eprintln!("N38: 10,000 questions read in {took:?}");
    assert_eq!(catalog.questions.len(), 10_000);
    assert!(took.as_secs_f64() <= 5.0, "{took:?}");
}

#[test]
fn hostile_question_text_does_not_panic() {
    let manifest = catalog::load_manifest(&testdata().join("manifest.toml")).unwrap();
    let mut question = "\u{0}\u{1}\u{7}\u{1b}[31m\u{202e}\u{200f}abc\u{2066}".to_string();
    while question.len() < 1_000_000 {
        question.push_str("Prüfung ß 😀 \u{202e}\u{0}");
    }
    let escaped = toml::Value::String(question.clone()).to_string();
    let text = format!(
        "schema_version = 1\n\n[[questions]]\nid = \"de-01\"\nlanguage = \"de\"\nquestion = {escaped}\nanswerable = false\nkind = \"unanswerable\"\nfeatures = []\nanswer = \"a\"\nshared_terms = []\nterm_variants = []\n\n[[questions.near_miss]]\ndocument = \"faq\"\nheading_path = [\"x\"]\nquote = \"q\"\nreason = \"r\"\n"
    );
    let catalog = catalog::parse_catalog(&text, "questions.toml", &manifest).unwrap();
    assert_eq!(catalog.questions[0].text, question);
}
