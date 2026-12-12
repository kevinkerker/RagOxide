//! `watch` over real folders with shortened times (H34 to H41).
#![cfg(windows)]

mod common;

use std::fs;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::*;
use kb_core::*;
use kb_ingest::FileIngestor;

const QUIET: Duration = Duration::from_millis(200);
const LIMIT: Duration = Duration::from_secs(15);

fn quick(i: FileIngestor) -> FileIngestor {
    i.with_quiet_period(QUIET)
        .with_folder_check_interval(Duration::from_millis(500))
}

fn hash_of(lib: &Lib, rel: &str) -> String {
    content_hash(fs::File::open(lib.p(rel)).unwrap()).unwrap()
}

fn has_hash(lib: &Lib, rel: &str) -> bool {
    lib.is_indexed(rel) && lib.record(rel).and_then(|r| r.content_hash) == Some(hash_of(lib, rel))
}

fn removed_event(lib: &Lib, rel: &str) -> bool {
    matches!(lib.last_status(rel), Some(FileStatus::Removed { .. }))
}

/// H34: the first pass, then new, changed, deleted, renamed files and a deleted
/// subfolder, with running counters.
#[test]
fn h34_watch_keeps_the_library_in_step() {
    let lib = Lib::build(|p| p.parser = Arc::new(FormatParser::new()), quick);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.files(&["W\\Sub\\a.md", "W\\Sub\\b.md", "W\\alt.md"]);
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| {
        l.library().len() == 10
            && l.records()
                .iter()
                .all(|r| matches!(r.status, DocumentStatus::Indexed { .. }))
    }));

    let start = Instant::now();
    lib.file("W\\neu.pdf");
    assert!(lib.wait_for(LIMIT, |l| l.is_indexed("W\\neu.pdf")));
    let delay = start.elapsed();
    assert!(delay <= QUIET + Duration::from_secs(5), "{delay:?}");
    println!("H34 new file indexed after {delay:?} (quiet period {QUIET:?})");

    lib.modify("W\\faq.html");
    assert!(lib.wait_for(LIMIT, |l| has_hash(l, "W\\faq.html")));
    lib.remove("W\\notizen.md");
    assert!(lib.wait_for(LIMIT, |l| l.record("W\\notizen.md").is_none()));
    assert!(removed_event(&lib, "W\\notizen.md"));
    lib.remove("W\\Sub");
    assert!(lib.wait_for(LIMIT, |l| l.record("W\\Sub\\a.md").is_none()
        && l.record("W\\Sub\\b.md").is_none()));
    fs::rename(lib.p("W\\alt.md"), lib.p("W\\umbenannt.md")).unwrap();
    assert!(lib.wait_for(LIMIT, |l| l.record("W\\alt.md").is_none()
        && l.is_indexed("W\\umbenannt.md")));
    assert!(removed_event(&lib, "W\\alt.md"));
    assert!(matches!(
        lib.last_status("W\\umbenannt.md"),
        Some(FileStatus::Indexed { .. })
    ));

    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
    let events = lib.events();
    check_progress(&events, None, false, false).unwrap();
    assert!(
        events.last().unwrap().total > 10,
        "total grows with new files"
    );
}

/// H35: a file created or changed while the first pass runs is read without a restart.
#[test]
fn h35_changes_during_the_first_pass_are_not_lost() {
    let tracker = Arc::new(Tracker::default());
    let lib = Lib::build(|p| tracker.wrap(p), quick);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    tracker.close();
    let watching = lib.start_watch();
    assert!(
        lib.wait_for(LIMIT, |_| tracker.active() > 0),
        "first pass held"
    );
    lib.file("W\\Neu\\faq.html");
    lib.modify("W\\budget.xlsx");
    std::thread::sleep(Duration::from_millis(300));
    tracker.open();
    assert!(lib.wait_for(LIMIT, |l| l.is_indexed("W\\Neu\\faq.html")
        && has_hash(l, "W\\budget.xlsx")));
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}

/// H36: a running watch keeps its scope; after a restart excluded documents go and
/// included ones come back.
#[test]
fn h36_a_running_watch_keeps_its_scope_until_restarted() {
    let lib = Lib::build(|_| {}, quick);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.file("Neu\\faq.html");
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.library().len() == 7));
    lib.rt
        .block_on(lib.kb.exclude(&lib.p("W\\faq.html")))
        .unwrap();
    lib.rt.block_on(lib.kb.add_folder(&lib.p("Neu"))).unwrap();
    lib.modify("W\\faq.html");
    assert!(
        lib.wait_for(LIMIT, |l| has_hash(l, "W\\faq.html")),
        "old scope"
    );
    std::thread::sleep(Duration::from_millis(800));
    assert!(lib.record("W\\faq.html").is_some());
    assert!(lib.record("Neu\\faq.html").is_none());
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();

    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.record("W\\faq.html").is_none()
        && l.is_indexed("Neu\\faq.html")));
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
    lib.rt
        .block_on(lib.kb.include(&lib.p("W\\faq.html")))
        .unwrap();
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.is_indexed("W\\faq.html")));
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}

fn folder_event(lib: &Lib, rel: &str, available: bool) -> usize {
    let path = lib.p(rel);
    lib.scope_events()
        .iter()
        .filter(|e| match e {
            ScopeEvent::FolderAvailable { folder } => available && *folder == path,
            ScopeEvent::FolderUnavailable { folder, .. } => !available && *folder == path,
            ScopeEvent::ExclusionRemoved { .. } => false,
        })
        .count()
}

/// H37: an unavailable folder is read once it appears; a folder that vanishes is
/// reported at the next check, keeps its documents and comes back without re-reading.
#[test]
fn h37_folders_are_checked_again_regularly() {
    let tracker = Arc::new(Tracker::default());
    let lib = Lib::build(|p| tracker.wrap(p), quick);
    lib.files(&["B\\faq.html", "B\\notizen.md"]);
    lib.set_watched(&["A", "B"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.library().len() == 2));
    assert_eq!(folder_event(&lib, "A", false), 1);
    lib.file("A\\budget.xlsx");
    let start = Instant::now();
    assert!(lib.wait_for(LIMIT, |l| l.is_indexed("A\\budget.xlsx")));
    assert_eq!(folder_event(&lib, "A", true), 1);
    println!("H37 folder available and read after {:?}", start.elapsed());

    let parses = tracker.total_parses();
    fs::rename(lib.p("B"), lib.p("B-weg")).unwrap();
    assert!(lib.wait_for(LIMIT, |l| folder_event(l, "B", false) == 1));
    assert!(lib.record("B\\faq.html").is_some() && lib.record("B\\notizen.md").is_some());
    fs::rename(lib.p("B-weg"), lib.p("B")).unwrap();
    assert!(lib.wait_for(LIMIT, |l| folder_event(l, "B", true) == 2));
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(tracker.total_parses(), parses, "nothing read again");
    assert!(lib.is_indexed("B\\faq.html") && lib.is_indexed("B\\notizen.md"));
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}

/// H34, H09: the first pass of `watch` includes step 2: a stale exclusion is dropped
/// from the settings and reported.
#[test]
fn h34_the_first_pass_of_watch_drops_stale_exclusions() {
    let lib = Lib::build(|_| {}, quick);
    lib.file("W\\faq.html");
    lib.set_watched(&["W"]);
    lib.exclude("W\\fehlt.md");
    lib.exclude("W\\faq.html");
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.excluded() == vec![l.p("W\\faq.html")]));
    let gone = lib.p("W\\fehlt.md");
    assert!(
        lib.scope_events()
            .iter()
            .any(|e| matches!(e, ScopeEvent::ExclusionRemoved { path } if *path == gone))
    );
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}

/// F9, H37: a watched folder deleted and created anew between two folder checks (so
/// that no check sees it missing) is watched again, and a file created in it is read
/// without waiting for the hourly comparison.
#[test]
fn h37_a_folder_deleted_and_created_anew_is_watched_again() {
    let lib = Lib::build(
        |_| {},
        |i| {
            i.with_quiet_period(QUIET)
                .with_folder_check_interval(Duration::from_secs(2))
        },
    );
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.library().len() == 2));
    fs::remove_dir_all(lib.p("W")).unwrap();
    fs::create_dir(lib.p("W")).unwrap();
    // The reports of the deletion lead to a pass over the new, empty folder. Only what is
    // written after that pass shows whether the new folder is watched: the folder stays
    // available at every check, so without a new watch only the rescan would find it.
    assert!(lib.wait_for(LIMIT, |l| l.library().is_empty()));
    std::thread::sleep(QUIET * 3);
    lib.file("W\\budget.xlsx");
    let start = Instant::now();
    assert!(lib.wait_for(LIMIT, |l| l.is_indexed("W\\budget.xlsx")));
    println!(
        "H37 file in a folder created anew read after {:?}",
        start.elapsed()
    );
    assert!(lib.wait_for(LIMIT, |l| l.library() == l.keys(&["W\\budget.xlsx"])));
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}

/// F9, H37: a watched folder deleted, and after a pause created anew with a file in it,
/// is compared as soon as `watch` sets up its new watch, not only at the next folder
/// check (R12 and R15 of the review). The folder check keeps its default of 60 s, so it
/// never runs during the test; a report from the other watched folder makes `watch`
/// look at its watches again.
#[test]
fn h37_a_folder_created_anew_with_a_file_is_compared_when_watched_again() {
    let lib = Lib::build(|_| {}, |i| i.with_quiet_period(QUIET));
    lib.files(&["W\\faq.html", "V\\notizen.md"]);
    lib.set_watched(&["W", "V"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.library().len() == 2));
    fs::remove_dir_all(lib.p("W")).unwrap();
    // The reports of the deletion lead to a pass while the folder is missing.
    std::thread::sleep(Duration::from_millis(1500));
    lib.file("W\\budget.xlsx");
    lib.file("V\\onboarding.docx");
    assert!(lib.wait_for(LIMIT, |l| l.is_indexed("V\\onboarding.docx")));
    let start = Instant::now();
    assert!(lib.wait_for(LIMIT, |l| l.is_indexed("W\\budget.xlsx")));
    println!(
        "H37 file in a folder created anew after a pause read {:?} after the other report",
        start.elapsed()
    );
    assert!(lib.wait_for(LIMIT, |l| !l.library().contains(&l.key("W\\faq.html"))));
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}

/// H38: 5,000 files copied into a watched folder at once are all read, none twice.
/// Slow (creating and reading the files takes some seconds). Over a [`FastStore`]: the
/// linear search of the `MockStore` would dominate.
#[test]
fn h38_five_thousand_files_at_once_are_all_read_slow() {
    let lib = Lib::build_fast(
        |p| p.parser = Arc::new(FormatParser::new()),
        |i| i.with_quiet_period(Duration::from_millis(300)),
    );
    lib.dir("W");
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    for i in 0..5000 {
        fs::write(lib.p(&format!("W\\datei-{i}.md")), b"x").unwrap();
    }
    println!("H38 5,000 files written in {:?}", start.elapsed());
    assert!(lib.wait_for(Duration::from_secs(180), |l| {
        l.records()
            .iter()
            .filter(|r| matches!(r.status, DocumentStatus::Indexed { .. }))
            .count()
            == 5000
    }));
    println!("H38 5,000 files read after {:?}", start.elapsed());
    let keys = lib.library();
    let mut unique = keys.clone();
    unique.dedup();
    assert_eq!(unique.len(), 5000);
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}

/// H39: a cancel ends `watch` within a second, also inside a file, with the state after
/// a cancel; a new watch started while the old one ends never works on a file at the
/// same time and makes no second record.
#[test]
fn h39_watch_ends_quickly_and_a_restart_does_not_overlap() {
    let tracker = Arc::new(Tracker::default());
    let lib = Lib::build(|p| tracker.wrap(p), quick);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.library().len() == 7
        && FIXTURES.iter().all(|f| l.is_indexed(&format!("W\\{f}")))));
    tracker.close();
    lib.modify("W\\faq.html");
    assert!(
        lib.wait_for(LIMIT, |_| tracker.active() > 0),
        "inside a file"
    );
    let (result, took) = lib.stop_watch(watching);
    result.unwrap();
    assert!(took <= Duration::from_secs(1), "{took:?}");
    println!("H39 watch ended {took:?} after the cancel");
    let record = lib.record("W\\faq.html").unwrap();
    assert_eq!(record.status, DocumentStatus::Queued);
    assert_eq!(record.content_hash, None);
    assert!(lib.hits_of(&record.id).is_empty());
    tracker.open();

    // Restart as the app does: cancel and start the next one at once.
    tracker.set_delay(Duration::from_millis(50));
    let old = lib.start_watch();
    std::thread::sleep(Duration::from_millis(20));
    old.token.cancel();
    let new = lib.start_watch();
    lib.modify("W\\notizen.md");
    assert!(lib.wait_for(LIMIT, |l| has_hash(l, "W\\faq.html")
        && has_hash(l, "W\\notizen.md")));
    let (result, _) = lib.stop_watch(old);
    result.unwrap();
    let (result, _) = lib.stop_watch(new);
    result.unwrap();
    assert_eq!(tracker.overlaps.load(Ordering::SeqCst), 0);
    assert_eq!(lib.library().len(), 7);
}

/// H40: a failing store ends `watch` with its error; failing files are events and the
/// watch goes on.
#[test]
fn h40_store_errors_end_watch_file_errors_do_not() {
    let hooks = Arc::new(Hooks::default());
    let lib = Lib::build(
        |p| {
            p.parser = Arc::new(FormatParser::new());
            hooks.wrap(p);
        },
        quick,
    );
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.library().len() == 2));
    lib.file("W\\kaputt.md");
    assert!(lib.wait_for(LIMIT, |l| matches!(
        l.last_status("W\\kaputt.md"),
        Some(FileStatus::Failed {
            kind: ErrorKind::Parse,
            ..
        })
    )));
    lib.file("W\\neu.md");
    assert!(
        lib.wait_for(LIMIT, |l| l.is_indexed("W\\neu.md")),
        "still watching"
    );
    assert!(!watching.handle.is_finished());

    hooks.set(|c| match c {
        Call::Upsert(..) => Err(Error::Store("database is locked".into())),
        _ => Ok(()),
    });
    lib.modify("W\\faq.html");
    let result = lib
        .rt
        .block_on(async { tokio::time::timeout(LIMIT, watching.handle).await })
        .expect("watch ends")
        .unwrap();
    assert!(matches!(result, Err(Error::Store(_))), "{result:?}");
}

/// H41: a change without a report is read at the latest by the regular comparison.
#[test]
fn h41_a_change_without_a_report_is_found_by_the_regular_comparison() {
    let lib = Lib::build(
        |_| {},
        |i| quick(i).with_rescan_interval(Duration::from_secs(3)),
    );
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(LIMIT, |l| l.library().len() == 7
        && FIXTURES.iter().all(|f| l.is_indexed(&format!("W\\{f}")))));
    lib.ingestor.pause_reports(true);
    let start = Instant::now();
    lib.modify("W\\faq.html");
    std::thread::sleep(Duration::from_millis(1000));
    lib.ingestor.pause_reports(false);
    assert!(!has_hash(&lib, "W\\faq.html"), "no report, not read yet");
    assert!(lib.wait_for(LIMIT, |l| has_hash(l, "W\\faq.html")));
    println!("H41 change without report read after {:?}", start.elapsed());
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}
