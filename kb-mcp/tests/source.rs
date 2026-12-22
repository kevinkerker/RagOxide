//! J48 (a) as a test: the code searches of the criterion over the files of the package.
//!
//! The words searched for are put together at run time, so that this file does not
//! match its own searches.

use std::path::{Path, PathBuf};

/// The one module that may hold unchecked code (F-J17, ADR 0207).
const MODULE: &str = "src/pipe_security.rs";

fn keyword() -> String {
    ["un", "safe"].concat()
}

/// Every file below `dir`, as paths relative to the package with `/`.
fn files(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
    for entry in std::fs::read_dir(dir).expect("read the package") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            files(&path, root, out);
        } else {
            let relative = path
                .strip_prefix(root)
                .expect("inside the package")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((relative, path));
        }
    }
}

fn package_files() -> Vec<(String, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    files(root, root, &mut out);
    assert!(out.iter().any(|(name, _)| name == MODULE));
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Lines of `text` with `word` as a whole word (like `rg "\bword\b"`).
fn lines_with_word(text: &str, word: &str) -> Vec<usize> {
    let mut hits = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let found = line.match_indices(word).any(|(at, _)| {
            let before = line[..at].chars().next_back();
            let after = line[at + word.len()..].chars().next();
            !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
        });
        if found {
            hits.push(number + 1);
        }
    }
    hits
}

/// Lines of every file of the package that contain `text` (like `rg -n text kb-mcp`).
fn lines_containing(text: &str) -> Vec<(String, String)> {
    let mut hits = Vec::new();
    for (name, path) in package_files() {
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        for line in content.lines() {
            if line.contains(text) {
                hits.push((name.clone(), line.trim().to_owned()));
            }
        }
    }
    hits
}

#[test]
fn j48_keyword_only_in_the_module() {
    let word = keyword();
    let mut outside = Vec::new();
    for (name, path) in package_files() {
        if !name.ends_with(".rs") || name == MODULE {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read a source file");
        for line in lines_with_word(&text, &word) {
            outside.push(format!("{name}:{line}"));
        }
    }
    assert!(
        outside.is_empty(),
        "the keyword outside {MODULE}: {outside:?}"
    );
}

#[test]
fn j48_lint_lines_only_at_the_top_of_the_module() {
    let word = keyword();
    let allow = format!("#![allow({word}_code)]");
    let deny = format!("#![deny(clippy::undocumented_{word}_blocks)]");
    assert_eq!(
        lines_containing(&format!("{word}_code")),
        [(MODULE.to_owned(), allow.clone())]
    );
    assert_eq!(
        lines_containing(&format!("undocumented_{word}_blocks")),
        [(MODULE.to_owned(), deny.clone())]
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let module = std::fs::read_to_string(root.join(MODULE)).expect("read the module");
    let code: Vec<&str> = module
        .lines()
        .filter(|line| !line.starts_with("//!"))
        .collect();
    assert_eq!(code.first().copied(), Some(allow.as_str()));
    assert_eq!(code.get(1).copied(), Some(deny.as_str()));
    // The workspace keeps the lint at `deny`.
    let workspace = std::fs::read_to_string(root.join("../Cargo.toml")).expect("workspace");
    assert!(
        workspace.lines().any(|line| {
            let setting = line.split('#').next().unwrap_or_default();
            setting.replace(' ', "") == format!("{word}_code=\"deny\"")
        }),
        "the workspace lint is not deny"
    );
}

#[test]
fn j48_every_block_has_a_safety_comment_and_nothing_else_is_marked() {
    let word = keyword();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let module = std::fs::read_to_string(root.join(MODULE)).expect("read the module");
    let lines: Vec<&str> = module.lines().collect();
    let mut blocks = 0;
    for number in lines_with_word(&module, &word) {
        let line = lines[number - 1].trim();
        if line.starts_with("//") {
            continue;
        }
        assert!(
            !line.contains(&format!("{word} fn")) && !line.contains(&format!("{word} impl")),
            "line {number}: only blocks are allowed"
        );
        assert!(
            line.contains(&format!("{word} {{")),
            "line {number}: {line}"
        );
        blocks += 1;
        // The comment block right above the statement names the safety conditions.
        let comment: Vec<&str> = lines[..number - 1]
            .iter()
            .rev()
            .map(|l| l.trim())
            .take_while(|l| l.starts_with("//"))
            .collect();
        assert!(
            comment.iter().any(|l| l.starts_with("// SAFETY:")),
            "line {number}: block without a SAFETY comment"
        );
    }
    assert_eq!(blocks, 13, "the report describes 13 blocks");
    // The module is compiled only on Windows.
    let lib = std::fs::read_to_string(root.join("src/lib.rs")).expect("read lib.rs");
    let lib: Vec<&str> = lib.lines().map(str::trim).collect();
    let at = lib
        .iter()
        .position(|l| *l == "pub mod pipe_security;")
        .expect("the module is declared");
    assert_eq!(lib[at - 1], "#[cfg(windows)]");
}
