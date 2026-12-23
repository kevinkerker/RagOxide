//! Hidden, system and lock files, files only available online, junctions and symbolic
//! links over the real file system (H43 to H45, the counterparts of K49 to K54).

mod common;

#[cfg(windows)]
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;
#[cfg(windows)]
use std::sync::Arc;
#[cfg(windows)]
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(windows)]
use std::time::Duration;

use common::*;
use kb_core::*;

fn lib() -> Lib {
    Lib::new()
}

/// The library keys of `rels`, sorted.
#[cfg(windows)]
fn lib_keys(lib: &Lib, rels: &[&str]) -> Vec<String> {
    lib.keys(rels)
}

// ---------------------------------------------------------------- H43 (ADR 0173)

/// H43 (1), K49 (1): hidden, system and lock files and folders are passed over.
#[test]
fn h43_1_hidden_system_and_lock_files_are_passed_over() {
    let lib = lib();
    // Hidden and system exist only on Windows; elsewhere only the lock file is checked.
    #[cfg(windows)]
    let skipped = [
        "W\\notizen.md",
        "W\\Versteckt\\faq.html",
        "W\\System\\schulung.pptx",
        "W\\~$budget.xlsx",
    ];
    #[cfg(not(windows))]
    let skipped = ["W\\~$budget.xlsx"];
    let others = [
        "W\\budget.xlsx",
        "W\\onboarding.docx",
        "W\\pruefordnung.pdf",
        "W\\wartung-scan.png",
    ];
    lib.files(&skipped);
    lib.files(&others);
    #[cfg(windows)]
    {
        lib.attrib("W\\notizen.md", &["+H"]);
        lib.attrib("W\\Versteckt", &["+H"]);
        lib.attrib("W\\System", &["+S"]);
    }
    lib.set_watched(&["W"]);
    let run = lib.sync();
    let mentioned = run.mentioned();
    for rel in skipped {
        assert!(!lib.library().contains(&lib.key(rel)), "{rel}");
        assert!(!mentioned.contains(&lib.key(rel)), "{rel}");
    }
    for rel in others {
        assert!(indexed(run.status(&lib.p(rel))), "{rel}");
    }
    assert_eq!(run.results.len(), others.len());
}

/// H43 (2), K49 (2): a hidden and a system watched folder, and one below a hidden
/// folder, are read normally.
#[cfg(windows)]
#[test]
fn h43_2_hidden_or_system_watched_folders_are_read() {
    let lib = lib();
    lib.files(&[
        "Versteckt\\notizen.md",
        "System\\faq.html",
        "Geheim\\Ablage\\budget.xlsx",
    ]);
    lib.attrib("Versteckt", &["+H"]);
    lib.attrib("System", &["+S", "+H"]);
    lib.attrib("Geheim", &["+H"]);
    lib.set_watched(&["Versteckt", "System", "Geheim\\Ablage"]);
    let run = lib.sync();
    assert_eq!(run.available().len(), 3, "{:?}", run.scope);
    assert_eq!(run.results.len(), 3);
    assert!(run.all_indexed(), "{:?}", run.results);
}

/// H43 (3), K53 (1), K53 (2), K49 (3): a file made hidden and a folder made system lose
/// their documents; a file made visible again comes back.
#[cfg(windows)]
#[test]
fn h43_3_files_made_hidden_or_system_are_removed_and_come_back_when_visible() {
    let lib = lib();
    lib.files(&[
        "W\\pruefordnung.pdf",
        "W\\Sub\\notizen.md",
        "W\\Sub\\Tief\\faq.html",
        "W\\budget.xlsx",
    ]);
    lib.set_watched(&["W"]);
    lib.sync();
    let id = lib.record("W\\pruefordnung.pdf").unwrap().id;
    assert!(!lib.hits_of(&id).is_empty());
    lib.attrib("W\\pruefordnung.pdf", &["+H"]);
    lib.attrib("W\\Sub", &["+S"]);
    let run = lib.sync();
    assert_eq!(
        run.removed(),
        lib_keys(
            &lib,
            &[
                "W\\pruefordnung.pdf",
                "W\\Sub\\notizen.md",
                "W\\Sub\\Tief\\faq.html"
            ]
        )
    );
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\budget.xlsx"]));
    assert!(lib.content(&id).is_none());
    assert!(lib.hits_of(&id).is_empty());
    assert!(lib.p("W\\pruefordnung.pdf").exists());

    lib.attrib("W\\pruefordnung.pdf", &["-H"]);
    let run = lib.sync();
    assert!(indexed(run.status(&lib.p("W\\pruefordnung.pdf"))));
}

/// K53 (7): a folder made hidden and unreadable loses its documents.
#[cfg(windows)]
#[test]
fn h43_a_folder_made_hidden_and_unreadable_loses_its_documents() {
    let lib = lib();
    lib.files(&["W\\Sub\\notizen.md", "W\\budget.xlsx"]);
    lib.set_watched(&["W"]);
    lib.sync();
    lib.attrib("W\\Sub", &["+H"]);
    lib.deny("W\\Sub");
    let run = lib.sync();
    assert_eq!(run.removed(), lib_keys(&lib, &["W\\Sub\\notizen.md"]));
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\budget.xlsx"]));
}

/// K53 (9): the exclusion of an existing hidden file stays.
#[cfg(windows)]
#[test]
fn h43_the_exclusion_of_an_existing_hidden_file_stays() {
    let lib = lib();
    lib.files(&["W\\notizen.md", "W\\budget.xlsx"]);
    lib.attrib("W\\notizen.md", &["+H"]);
    lib.set_watched(&["W"]);
    lib.exclude("W\\notizen.md");
    let run = lib.sync();
    assert_eq!(lib.excluded(), vec![lib.p("W\\notizen.md")]);
    assert!(
        !run.scope
            .iter()
            .any(|e| matches!(e, ScopeEvent::ExclusionRemoved { .. }))
    );
}

// ---------------------------------------------------------------- H43-mac (ADR 0313, 0314)

/// Extensions of the packages (ADR 0314), as listed in the README.
#[cfg(target_os = "macos")]
const PACKAGES: [&str; 16] = [
    "app",
    "bundle",
    "framework",
    "plugin",
    "kext",
    "photoslibrary",
    "musiclibrary",
    "tvlibrary",
    "fcpbundle",
    "logicx",
    "pages",
    "numbers",
    "key",
    "rtfd",
    "xcodeproj",
    "xcworkspace",
];

/// H43-mac (1), K49-mac (1): names with a leading dot, entries with `UF_HIDDEN`, a
/// package of every listed extension and a lock file are passed over; folders with
/// similar names and a file in a folder with a package extension as part of a longer
/// name are read.
#[cfg(target_os = "macos")]
#[test]
fn h43_mac_1_dot_names_hidden_flags_and_packages_are_passed_over() {
    let lib = lib();
    let mut skipped: Vec<String> = [
        "W\\.notizen.md",
        "W\\.git\\faq.html",
        "W\\.DS_Store",
        "W\\Versteckt\\schulung.pptx",
        "W\\Sub\\budget.xlsx",
        "W\\~$budget.xlsx",
        "W\\Fotos.PHOTOSLIBRARY\\originals\\wartung-scan.png",
        "W\\Vortrag.Key\\onboarding.docx",
    ]
    .map(String::from)
    .to_vec();
    for ext in PACKAGES {
        skipped.push(format!("W\\Paket.{ext}\\Contents\\faq.html"));
    }
    // Counter-checks: not a listed extension, the extension not at the end, the
    // extension alone as a name.
    let others = [
        "W\\budget.xlsx",
        "W\\pruefordnung.pdf",
        "W\\Projekt.apps\\notizen.md",
        "W\\Projekt.app.alt\\onboarding.docx",
        "W\\app\\schulung.pptx",
        "W\\Sub\\faq.html",
    ];
    for rel in skipped.iter().map(String::as_str).chain(others) {
        lib.file(rel);
    }
    lib.chflags("W\\Versteckt", "hidden");
    lib.chflags("W\\Sub\\budget.xlsx", "hidden");
    lib.set_watched(&["W"]);
    let run = lib.sync();
    let mentioned = run.mentioned();
    for rel in &skipped {
        assert!(!lib.library().contains(&lib.key(rel)), "{rel}");
        assert!(!mentioned.contains(&lib.key(rel)), "{rel}");
    }
    for rel in others {
        assert!(indexed(run.status(&lib.p(rel))), "{rel}: {:?}", run.results);
    }
    assert_eq!(run.results.len(), others.len(), "{:?}", run.results);
    assert_eq!(lib.library(), lib.keys(&others));
}

/// H43-mac (2), K49-mac (2): watched folders that begin with a dot, carry `UF_HIDDEN`,
/// are a package or lie below a dot folder are read normally.
#[cfg(target_os = "macos")]
#[test]
fn h43_mac_2_hidden_dot_and_package_watched_folders_are_read() {
    let lib = lib();
    lib.files(&[
        ".versteckt\\notizen.md",
        "Markiert\\faq.html",
        "Fotos.photoslibrary\\budget.xlsx",
        ".git\\Ablage\\schulung.pptx",
    ]);
    lib.chflags("Markiert", "hidden");
    lib.set_watched(&[
        ".versteckt",
        "Markiert",
        "Fotos.photoslibrary",
        ".git\\Ablage",
    ]);
    let run = lib.sync();
    assert_eq!(run.available().len(), 4, "{:?}", run.scope);
    assert!(run.unavailable().is_empty(), "{:?}", run.scope);
    assert_eq!(run.results.len(), 4, "{:?}", run.results);
    assert!(run.all_indexed(), "{:?}", run.results);
}

/// H43-mac (3), K53 (1), K49-mac (3, 4): a file and a folder that get `UF_HIDDEN` lose
/// their documents; without the flag they come back.
#[cfg(target_os = "macos")]
#[test]
fn h43_mac_3_entries_made_hidden_are_removed_and_come_back_when_visible() {
    let lib = lib();
    lib.files(&[
        "W\\pruefordnung.pdf",
        "W\\Sub\\notizen.md",
        "W\\Sub\\Tief\\faq.html",
        "W\\budget.xlsx",
    ]);
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    let id = lib.record("W\\pruefordnung.pdf").unwrap().id;
    assert!(!lib.hits_of(&id).is_empty());
    lib.chflags("W\\pruefordnung.pdf", "hidden");
    lib.chflags("W\\Sub", "hidden");
    let run = lib.sync();
    assert_eq!(
        run.removed(),
        lib.keys(&[
            "W\\pruefordnung.pdf",
            "W\\Sub\\notizen.md",
            "W\\Sub\\Tief\\faq.html"
        ])
    );
    assert_eq!(lib.library(), lib.keys(&["W\\budget.xlsx"]));
    assert!(lib.content(&id).is_none());
    assert!(lib.hits_of(&id).is_empty());
    assert!(lib.p("W\\pruefordnung.pdf").exists());

    lib.chflags("W\\pruefordnung.pdf", "nohidden");
    lib.chflags("W\\Sub", "nohidden");
    let run = lib.sync();
    assert_eq!(run.results.len(), 4, "{:?}", run.results);
    assert!(indexed(run.status(&lib.p("W\\pruefordnung.pdf"))));
    assert!(indexed(run.status(&lib.p("W\\Sub\\Tief\\faq.html"))));
}

/// K49-mac (3, 4): a folder renamed to a package loses its documents, renamed back it
/// is read again.
#[cfg(target_os = "macos")]
#[test]
fn h43_mac_a_folder_renamed_to_a_package_and_back() {
    let lib = lib();
    lib.files(&["W\\Bericht\\notizen.md", "W\\budget.xlsx"]);
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    std::fs::rename(lib.p("W\\Bericht"), lib.p("W\\Bericht.rtfd")).unwrap();
    let run = lib.sync();
    assert_eq!(run.removed(), lib.keys(&["W\\Bericht\\notizen.md"]));
    assert!(
        run.results
            .iter()
            .all(|r| !r.path.starts_with(lib.p("W\\Bericht.rtfd")))
    );
    assert_eq!(lib.library(), lib.keys(&["W\\budget.xlsx"]));
    std::fs::rename(lib.p("W\\Bericht.rtfd"), lib.p("W\\Bericht")).unwrap();
    let run = lib.sync();
    assert!(indexed(run.status(&lib.p("W\\Bericht\\notizen.md"))));
}

/// K53 (9) on macOS: the exclusion of an existing dot file stays.
#[cfg(target_os = "macos")]
#[test]
fn h43_mac_the_exclusion_of_an_existing_dot_file_stays() {
    let lib = lib();
    lib.files(&["W\\.notizen.md", "W\\budget.xlsx"]);
    lib.set_watched(&["W"]);
    lib.exclude("W\\.notizen.md");
    let run = lib.sync();
    assert_eq!(lib.excluded(), vec![lib.p("W\\.notizen.md")]);
    assert!(
        !run.scope
            .iter()
            .any(|e| matches!(e, ScopeEvent::ExclusionRemoved { .. }))
    );
}

// ---------------------------------------------------------------- H44 (ADR 0174, 0191)

fn online_failure(status: Option<&FileStatus>) -> bool {
    matches!(status, Some(FileStatus::Failed { kind: ErrorKind::Io, message })
        if message.contains("file content is only available online"))
}

/// H44, H44-mac: a new file only available online is not read and fails with `Io`, in every run.
#[test]
fn h44_a_new_file_only_available_online_is_not_read() {
    let lib = lib();
    lib.files(&["W\\pruefordnung.pdf", "W\\faq.html"]);
    lib.set_online("W\\pruefordnung.pdf", true);
    lib.set_watched(&["W"]);
    for _ in 0..2 {
        let hashed = lib.ingestor.hashed_files();
        let run = lib.sync();
        assert!(
            online_failure(run.status(&lib.p("W\\pruefordnung.pdf"))),
            "{:?}",
            run.results
        );
        // Only faq.html was hashed, and only in the first run.
        assert!(lib.ingestor.hashed_files() - hashed <= 1);
    }
    assert_eq!(lib.ingestor.hashed_files(), 1);
}

/// H44, H44-mac, K54: an indexed file that is now only online stays `Unchanged` without hashing,
/// in a normal and a full run; changed, it fails with `Io` also in a full run.
#[test]
fn h44_an_indexed_file_now_only_online_is_unchanged_until_it_changes() {
    let lib = lib();
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    let online = lib.p("W\\pruefordnung.pdf");
    lib.set_online("W\\pruefordnung.pdf", true);

    let hashed = lib.ingestor.hashed_files();
    let run = lib.sync();
    assert!(unchanged(run.status(&online)));
    assert_eq!(lib.ingestor.hashed_files(), hashed);

    let run = lib.sync_with(SyncMode::Full);
    assert!(unchanged(run.status(&online)), "{:?}", run.results);
    assert_eq!(
        lib.ingestor.hashed_files() - hashed,
        6,
        "all but the online file"
    );

    lib.set_online("W\\pruefordnung.pdf", false);
    lib.modify("W\\pruefordnung.pdf");
    lib.set_online("W\\pruefordnung.pdf", true);
    let hashed = lib.ingestor.hashed_files();
    let run = lib.sync_with(SyncMode::Full);
    assert!(online_failure(run.status(&online)), "{:?}", run.results);
    assert_eq!(lib.ingestor.hashed_files() - hashed, 6);
    let id = lib.record("W\\pruefordnung.pdf").unwrap().id;
    assert!(lib.hits_of(&id).is_empty());
}

/// H44, H44-mac, K54 (4): a failed or queued file only available online is no exception.
#[test]
fn h44_a_failed_or_queued_file_only_available_online_fails_with_io() {
    for status in [
        DocumentStatus::Failed {
            kind: ErrorKind::Parse,
            message: "broken".into(),
        },
        DocumentStatus::Queued,
    ] {
        let lib = lib();
        lib.files(&["W\\pruefordnung.pdf", "W\\faq.html"]);
        lib.set_watched(&["W"]);
        lib.sync();
        let mut record = lib.record("W\\pruefordnung.pdf").unwrap();
        record.status = status.clone();
        record.content_hash = None;
        lib.rt.block_on(lib.store.upsert_document(&record)).unwrap();
        lib.set_online("W\\pruefordnung.pdf", true);
        let hashed = lib.ingestor.hashed_files();
        let run = lib.sync_with(SyncMode::Full);
        assert!(
            online_failure(run.status(&lib.p("W\\pruefordnung.pdf"))),
            "{status:?}"
        );
        assert_eq!(lib.ingestor.hashed_files() - hashed, 1, "{status:?}");
    }
}

// ---------------------------------------------------------------- H45 (ADR 0175, 0188 to 0194)

/// H45 (1), K50 (1): files behind a junction keep the path through it.
#[cfg(windows)]
#[test]
fn h45_01_files_behind_a_junction_keep_the_path_through_it() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\X\\Sub\\faq.html"]);
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["W\\j\\notizen.md", "W\\j\\Sub\\faq.html"])
    );
    assert!(run.all_indexed(), "{:?}", run.results);
    assert!(
        run.results
            .iter()
            .all(|r| r.path.starts_with(lib.p("W\\j")))
    );
}

/// H45 (2), K50 (2): a junction to an ancestor of its own folder is not entered, below
/// a watched folder and in the target of another junction.
#[cfg(windows)]
#[test]
fn h45_02_a_junction_to_its_own_ancestor_is_not_entered() {
    let lib = lib();
    lib.files(&["Daten\\W\\Sub\\notizen.md", "Daten\\extra\\faq.html"]);
    lib.junction("Daten\\W\\Sub\\hoch", "Daten");
    lib.set_watched(&["Daten\\W"]);
    lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["Daten\\W\\Sub\\notizen.md"])
    );

    let lib = self::lib();
    lib.files(&["D\\X\\Y\\notizen.md", "D\\X\\faq.html"]);
    lib.junction("W\\a", "D\\X\\Y");
    lib.junction("D\\X\\Y\\hoch", "D\\X");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\a\\notizen.md"]));
}

/// H45 (3), K50 (3): a junction to a subfolder of a watched folder is not entered.
#[cfg(windows)]
#[test]
fn h45_03_a_junction_into_a_watched_folder_is_not_entered() {
    let lib = lib();
    lib.files(&["W\\Sub\\notizen.md"]);
    lib.junction("W\\j", "W\\Sub");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\Sub\\notizen.md"]));
}

/// H45 (4), K50 (4): of two junctions to one target the smallest path key is entered,
/// although the walk finds the other one first.
#[cfg(windows)]
#[test]
fn h45_04_of_two_junctions_to_one_target_the_smallest_path_key_wins() {
    let lib = lib();
    lib.files(&["D\\T\\notizen.md"]);
    lib.junction("W\\Projekt\\A", "D\\T");
    lib.junction("W\\Projekt A", "D\\T");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\Projekt A\\notizen.md"]));
}

/// The volume GUID path of drive C: (`mountvol C: /L`), as a mounted drive is linked.
#[cfg(windows)]
fn volume_of_c() -> PathBuf {
    let output = Command::new("mountvol")
        .args(["C:", "/L"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    PathBuf::from(text.trim())
}

/// H45 (5), K50 (5): a junction to a drive root and a mounted volume (a junction to a
/// volume GUID path, as `mountvol` links a drive) are not entered.
#[cfg(windows)]
#[test]
fn h45_05_a_drive_root_and_a_mounted_volume_are_not_entered() {
    let volume = volume_of_c();
    assert!(
        volume.to_string_lossy().starts_with(r"\\?\Volume{"),
        "{volume:?}"
    );
    let lib = lib();
    lib.file("W\\notizen.md");
    lib.junction("W\\laufwerk", r"C:\");
    lib.junction("W\\eingehaengt", volume.to_str().unwrap());
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\notizen.md"]));
    assert_eq!(run.results.len(), 1);
    // The links themselves go before the test folder is removed.
    std::fs::remove_dir(lib.p("W\\laufwerk")).unwrap();
    std::fs::remove_dir(lib.p("W\\eingehaengt")).unwrap();
}

/// H45 (6), K50 (6): symbolic links to a folder and to a file are not followed.
#[test]
fn h45_06_symbolic_links_are_not_followed() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\Y\\faq.html"]);
    assert!(
        lib.symlink_dir("W\\ordner", "D\\X"),
        "developer mode needed"
    );
    assert!(lib.symlink_file("W\\faq.html", "D\\Y\\faq.html"));
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert!(lib.library().is_empty(), "{:?}", lib.library());
    assert!(run.results.is_empty() && run.events.is_empty());
}

/// H45 (7), K53 (3): a junction replaced by a symbolic link loses its documents.
#[cfg(windows)]
#[test]
fn h45_07_a_junction_replaced_by_a_symbolic_link_loses_its_documents() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md"]);
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\j\\notizen.md"]));
    lib.remove("W\\j");
    assert!(lib.symlink_dir("W\\j", "D\\X"), "developer mode needed");
    let run = lib.sync();
    assert_eq!(run.removed(), lib_keys(&lib, &["W\\j\\notizen.md"]));
    assert!(lib.library().is_empty());
}

/// H45 (8), K50 (7), K53 (8): documents below a missing or unreadable target stay, and no
/// folder is reported unavailable.
#[cfg(windows)]
#[test]
fn h45_08_documents_below_a_missing_or_unreadable_target_stay() {
    let lib = lib();
    lib.files(&["D\\X\\faq.html", "D\\Y\\notizen.md", "W\\Sub\\budget.xlsx"]);
    lib.junction("W\\fehlt", "D\\X");
    lib.junction("W\\fern", "D\\Y");
    lib.set_watched(&["W"]);
    lib.sync();
    let before = lib.library();
    assert_eq!(before.len(), 3);
    lib.remove("D\\X");
    lib.deny("D\\Y");
    lib.attrib("W\\Sub\\budget.xlsx", &["+H"]);
    lib.deny("W\\Sub");
    let run = lib.sync();
    assert_eq!(lib.library(), before);
    assert!(run.results.is_empty(), "{:?}", run.results);
    assert!(run.unavailable().is_empty(), "{:?}", run.scope);
}

/// H45 (9): `watch` reads a change behind a junction without a restart, with the path
/// through the junction.
#[cfg(windows)]
#[test]
fn h45_09_watch_reads_changes_behind_a_junction() {
    let lib = Lib::build(|_| {}, |i| i.with_quiet_period(Duration::from_millis(200)));
    lib.files(&["D\\X\\notizen.md"]);
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(lib.wait_for(Duration::from_secs(10), |l| {
        l.is_indexed("W\\j\\notizen.md")
    }));
    let old = lib.record("W\\j\\notizen.md").unwrap().content_hash;
    lib.modify("D\\X\\notizen.md");
    lib.file("D\\X\\faq.html");
    assert!(lib.wait_for(Duration::from_secs(10), |l| {
        l.record("W\\j\\notizen.md").unwrap().content_hash != old && l.is_indexed("W\\j\\faq.html")
    }));
    let event = lib
        .events()
        .into_iter()
        .rev()
        .find(|e| e.status.is_terminal() && e.path.ends_with("faq.html"))
        .unwrap();
    assert_eq!(event.path, lib.p("W\\j\\faq.html"));
    assert_eq!(
        lib.record("W\\j\\faq.html").unwrap().path,
        lib.p("W\\j\\faq.html")
    );
    assert!(lib.record("D\\X\\faq.html").is_none());
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}

/// H45 (10), K50 (8): a watched folder that is a junction or a symbolic link is read;
/// one whose target is missing is not found.
#[cfg(windows)]
#[test]
fn h45_10_a_watched_folder_that_is_a_junction_or_link_is_read() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\Y\\faq.html"]);
    lib.junction("Verbindung", "D\\X");
    assert!(lib.symlink_dir("Verweis", "D\\Y"), "developer mode needed");
    lib.junction("Kaputt", "D\\Fehlt-noch");
    lib.dir("D\\AuchWeg");
    assert!(lib.symlink_dir("Weg", "D\\AuchWeg"));
    lib.remove("D\\AuchWeg");
    lib.set_watched(&["Verbindung", "Verweis", "Kaputt", "Weg"]);
    let run = lib.sync();
    assert_eq!(run.available().len(), 2, "{:?}", run.scope);
    assert_eq!(
        run.unavailable(),
        vec![ErrorKind::NotFound, ErrorKind::NotFound]
    );
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["Verbindung\\notizen.md", "Verweis\\faq.html"])
    );
    assert!(run.all_indexed(), "{:?}", run.results);
}

/// H45 (11), K50 (9), K53 (5): a watched folder in a target is read only under its own
/// path; registered later, its documents move there.
#[cfg(windows)]
#[test]
fn h45_11_a_watched_folder_in_a_target_is_read_under_its_own_path() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\X\\Sub\\faq.html"]);
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["W\\j\\notizen.md", "W\\j\\Sub\\faq.html"])
    );
    lib.set_watched(&["W", "D\\X\\Sub"]);
    let run = lib.sync();
    assert_eq!(run.removed(), lib_keys(&lib, &["W\\j\\Sub\\faq.html"]));
    assert!(indexed(run.status(&lib.p("D\\X\\Sub\\faq.html"))));
    assert!(unchanged(run.status(&lib.p("W\\j\\notizen.md"))));
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["D\\X\\Sub\\faq.html", "W\\j\\notizen.md"])
    );
}

/// H45 (12), K50 (10): a target in an exclusion is not entered.
#[cfg(windows)]
#[test]
fn h45_12_a_target_in_an_exclusion_is_not_entered() {
    let lib = lib();
    lib.files(&["W\\notizen.md", "D\\X\\faq.html"]);
    lib.junction("W\\ausgeschlossen", "D\\X");
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    lib.exclude("W\\ausgeschlossen");
    lib.sync();
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\notizen.md"]));
}

/// H45 (13), K50 (11): of nested targets in one round the outer one is entered, although
/// the walk finds the inner one first; every file once.
#[cfg(windows)]
#[test]
fn h45_13_of_nested_targets_the_outer_one_is_entered() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\X\\Y\\faq.html"]);
    lib.junction("W\\a", "D\\X\\Y");
    lib.junction("W\\b", "D\\X");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["W\\b\\notizen.md", "W\\b\\Y\\faq.html"])
    );
}

/// H45 (14), K50 (12), K53 (6): an exclusion through one junction applies under another
/// that is entered, and removes documents read there before.
#[cfg(windows)]
#[test]
fn h45_14_an_exclusion_through_one_junction_applies_under_another() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\X\\geheim\\faq.html"]);
    lib.junction("W\\a", "D\\X");
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["W\\a\\geheim\\faq.html", "W\\a\\notizen.md"])
    );
    lib.exclude("W\\j\\geheim");
    let run = lib.sync();
    assert_eq!(run.removed(), lib_keys(&lib, &["W\\a\\geheim\\faq.html"]));
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\a\\notizen.md"]));
    assert_eq!(
        lib.excluded(),
        vec![lib.p("W\\j\\geheim")],
        "the exclusion stays"
    );
}

/// H45 (15), K50 (13): the attributes of the junction itself count; the clarification
/// of K50: a target below a passed-over folder of an entered target is entered by the
/// other rules, also deeper and below an unreadable folder.
#[cfg(windows)]
#[test]
fn h45_15_the_attributes_of_the_junction_itself_count() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md"]);
    lib.junction("W\\Anwendungsdaten", "D\\X");
    lib.attrib("W\\Anwendungsdaten", &["+H", "+S"]);
    lib.set_watched(&["W"]);
    lib.sync();
    assert!(lib.library().is_empty(), "{:?}", lib.library());

    let lib = self::lib();
    lib.files(&[
        "D\\X\\notizen.md",
        "D\\X\\versteckt\\faq.html",
        "D\\X\\versteckt\\tief\\budget.xlsx",
        "D\\X\\gesperrt\\tief\\schulung.pptx",
    ]);
    lib.attrib("D\\X\\versteckt", &["+H"]);
    lib.junction("W\\a", "D\\X");
    lib.junction("D\\X\\sichtbar", "D\\X\\versteckt");
    lib.junction("D\\X\\tiefer", "D\\X\\versteckt\\tief");
    lib.junction("D\\X\\hinter", "D\\X\\gesperrt\\tief");
    lib.deny("D\\X\\gesperrt");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(
            &lib,
            &[
                "W\\a\\hinter\\schulung.pptx",
                "W\\a\\notizen.md",
                "W\\a\\sichtbar\\faq.html",
                "W\\a\\sichtbar\\tief\\budget.xlsx",
            ]
        )
    );
}

/// H45 (16), K50 (14): a file only available online is no link; it is handled by H44.
#[cfg(windows)]
#[test]
fn h45_16_a_file_only_available_online_is_no_link() {
    let lib = lib();
    lib.file("W\\notizen.md");
    lib.attrib("W\\notizen.md", &["+O"]);
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert!(matches!(
        run.status(&lib.p("W\\notizen.md")),
        Some(FileStatus::Failed {
            kind: ErrorKind::Io,
            ..
        })
    ));
}

/// H45 (17), K50 (15): a loop over three junctions ends and reads everything once.
#[cfg(windows)]
#[test]
fn h45_17_a_loop_over_three_junctions_reads_everything_once() {
    let lib = lib();
    lib.files(&["D\\X\\Y\\notizen.md", "D\\Z\\faq.html", "D\\X\\budget.xlsx"]);
    lib.junction("W\\a", "D\\X\\Y");
    lib.junction("D\\X\\Y\\b", "D\\Z");
    lib.junction("D\\Z\\c", "D\\X");
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(
            &lib,
            &[
                "W\\a\\b\\c\\budget.xlsx",
                "W\\a\\b\\faq.html",
                "W\\a\\notizen.md",
            ]
        )
    );
    assert_eq!(run.results.len(), 3);
}

/// Four junctions across: `to_p_in` leads to `P\in`, in it `to_q` to `Q`; `to_q_in`
/// leads to `Q\in`, in it `to_p` to `P`.
#[cfg(windows)]
fn across(to_p_in: &str, to_q_in: &str, to_q: &str, to_p: &str) -> (Lib, Vec<String>) {
    let lib = lib();
    lib.files(&[
        "D\\P\\in\\notizen.md",
        "D\\P\\faq.html",
        "D\\Q\\in\\budget.xlsx",
        "D\\Q\\schulung.pptx",
    ]);
    lib.junction(&format!("W\\{to_p_in}"), "D\\P\\in");
    lib.junction(&format!("D\\P\\in\\{to_q}"), "D\\Q");
    lib.junction(&format!("W\\{to_q_in}"), "D\\Q\\in");
    lib.junction(&format!("D\\Q\\in\\{to_p}"), "D\\P");
    lib.set_watched(&["W"]);
    lib.sync();
    let library = lib.library();
    (lib, library)
}

/// H45 (18), K50 (16): four junctions across give exactly one result in any order.
#[cfg(windows)]
#[test]
fn h45_18_four_junctions_across_give_one_result_in_any_order() {
    let (lib, library) = across("a", "b", "x", "y");
    assert_eq!(
        library,
        lib_keys(
            &lib,
            &[
                "W\\a\\notizen.md",
                "W\\b\\budget.xlsx",
                "W\\a\\x\\schulung.pptx",
                "W\\b\\y\\faq.html",
            ]
        )
    );
    let (lib, library) = across("b", "a", "y", "x");
    assert_eq!(
        library,
        lib_keys(
            &lib,
            &[
                "W\\b\\notizen.md",
                "W\\a\\budget.xlsx",
                "W\\b\\y\\schulung.pptx",
                "W\\a\\x\\faq.html",
            ]
        )
    );
}

/// K53 (4): a junction now pointing into a watched folder loses its documents.
#[cfg(windows)]
#[test]
fn h45_a_junction_now_pointing_into_a_watched_folder_loses_its_documents() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "W\\Sub\\notizen.md"]);
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["W\\Sub\\notizen.md", "W\\j\\notizen.md"])
    );
    lib.remove("W\\j");
    lib.junction("W\\j", "W\\Sub");
    let run = lib.sync();
    assert_eq!(run.removed(), lib_keys(&lib, &["W\\j\\notizen.md"]));
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\Sub\\notizen.md"]));
}

/// K50 rule (1): an unreadable target is compared by its resolved path.
#[cfg(windows)]
#[test]
fn h45_rule_1_an_unreadable_target_is_compared_by_its_resolved_path() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md"]);
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\j\\notizen.md"]));
    lib.set_watched(&["W", "D\\X"]);
    lib.deny("D\\X");
    let run = lib.sync();
    assert_eq!(run.removed(), lib_keys(&lib, &["W\\j\\notizen.md"]));
    assert!(lib.library().is_empty(), "{:?}", lib.library());
}

/// K50 rule (2): an unreadable target is compared with the resolved exclusions.
#[cfg(windows)]
#[test]
fn h45_rule_2_an_unreadable_target_is_compared_with_resolved_exclusions() {
    let lib = lib();
    lib.files(&["D\\X\\Sub\\faq.html", "W\\notizen.md"]);
    lib.junction("W\\j", "D\\X\\Sub");
    lib.set_watched(&["W"]);
    lib.sync();
    assert_eq!(
        lib.library(),
        lib_keys(&lib, &["W\\j\\faq.html", "W\\notizen.md"])
    );
    lib.junction("W\\e", "D\\X");
    lib.exclude("W\\e");
    lib.deny("D\\X\\Sub");
    let run = lib.sync();
    assert_eq!(run.removed(), lib_keys(&lib, &["W\\j\\faq.html"]));
    assert_eq!(lib.library(), lib_keys(&lib, &["W\\notizen.md"]));
    assert_eq!(lib.excluded(), vec![lib.p("W\\e")]);
}

/// K51 (2): a watched folder whose path is not valid Unicode is available but not read.
#[cfg(windows)]
#[test]
fn h45_a_watched_folder_whose_path_is_not_valid_unicode_is_not_read() {
    use std::os::windows::ffi::OsStringExt;
    let lib = lib();
    let mut wide: Vec<u16> = "Ablage".encode_utf16().collect();
    wide.push(0xD800);
    let folder = lib.root.join(std::ffi::OsString::from_wide(&wide));
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("notizen.md"), b"x").unwrap();
    let watched = vec![folder];
    lib.update(move |s| s.watched_folders = watched);
    let run = lib.sync();
    assert!(lib.library().is_empty());
    assert!(run.results.is_empty());
}

/// K52: a new file never takes over the record of another path.
#[test]
fn h45_a_new_file_never_takes_over_the_record_of_another_path() {
    let lib = lib();
    lib.files(&["A\\pruefordnung.pdf", "B\\pruefordnung.pdf"]);
    lib.set_watched(&["A"]);
    lib.sync();
    let first = lib.record("A\\pruefordnung.pdf").unwrap();
    lib.set_watched(&["A", "B"]);
    let run = lib.sync();
    assert!(indexed(run.status(&lib.p("B\\pruefordnung.pdf"))));
    let second = lib.record("B\\pruefordnung.pdf").unwrap();
    assert_ne!(second.id, first.id);
    assert_eq!(lib.record("A\\pruefordnung.pdf").unwrap(), first);
}

/// The ingestor tells a junction from a symbolic link by the reparse tag: both are
/// `is_symlink` for `DirEntry::file_type`.
#[cfg(windows)]
#[test]
fn h45_junction_and_symbolic_link_look_alike_to_the_standard_library() {
    let lib = lib();
    lib.dir("D\\X");
    lib.junction("W\\j", "D\\X");
    assert!(lib.symlink_dir("W\\s", "D\\X"), "developer mode needed");
    let mut kinds: Vec<(String, bool)> = std::fs::read_dir(lib.p("W"))
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                e.file_type().unwrap().is_symlink(),
            )
        })
        .collect();
    kinds.sort();
    assert_eq!(kinds, vec![("j".into(), true), ("s".into(), true)]);
}

/// Opens the reparse point at `path` itself, with the default sharing, as another
/// program or another run does while it looks at a junction.
#[cfg(windows)]
fn hold_reparse_point(path: &std::path::Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap()
}

/// H45, F13: a junction that another handle holds open is not taken for a symbolic
/// link; its documents stay, and once it is free again the run reads it as before.
#[cfg(windows)]
#[test]
fn h45_a_junction_held_open_by_another_handle_keeps_its_documents() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\X\\Sub\\faq.html"]);
    lib.junction("W\\j", "D\\X");
    lib.file("W\\budget.xlsx");
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    let before = lib.records();
    let held = hold_reparse_point(&lib.p("W\\j"));
    for mode in [SyncMode::Normal, SyncMode::Full] {
        let run = lib.sync_with(mode);
        assert!(run.removed().is_empty(), "{mode:?}: {:?}", run.results);
        assert_eq!(lib.records(), before, "{mode:?}");
        for rel in ["W\\j\\notizen.md", "W\\j\\Sub\\faq.html"] {
            let record = lib.record(rel).unwrap();
            assert!(!lib.hits_of(&record.id).is_empty(), "{mode:?}: {rel}");
            assert!(lib.content(&record.id).is_some(), "{mode:?}: {rel}");
        }
    }
    drop(held);
    let run = lib.sync();
    assert!(run.removed().is_empty());
    assert_eq!(lib.records(), before);
    invariants(&lib, &[]).unwrap();
}

/// H45, H28: two runs at once over twenty junctions, many times over, remove nothing
/// (each run opens every junction to tell its kind).
#[cfg(windows)]
#[test]
fn h45_two_runs_at_once_over_twenty_junctions_remove_nothing() {
    let lib = lib();
    for i in 0..20 {
        lib.file(&format!("D\\X{i}\\notizen.md"));
        lib.junction(&format!("W\\j{i}"), &format!("D\\X{i}"));
    }
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    assert_eq!(lib.library().len(), 20);
    let mut removed = 0;
    for round in 0..40 {
        let second = if round % 2 == 0 {
            SyncMode::Normal
        } else {
            SyncMode::Full
        };
        let ingestor = std::sync::Arc::clone(&lib.ingestor);
        let (a, b) = lib.rt.block_on(async move {
            let progress: ProgressCallback = std::sync::Arc::new(|_| {});
            let scope: ScopeCallback = std::sync::Arc::new(|_| {});
            futures::join!(
                ingestor.sync(
                    std::sync::Arc::clone(&progress),
                    std::sync::Arc::clone(&scope),
                    SyncMode::Normal,
                    CancellationToken::new()
                ),
                ingestor.sync(progress, scope, second, CancellationToken::new()),
            )
        });
        for results in [a.unwrap(), b.unwrap()] {
            removed += results
                .iter()
                .filter(|r| matches!(r.status, FileStatus::Removed { .. }))
                .count();
        }
        assert_eq!(lib.library().len(), 20, "round {round}");
    }
    assert_eq!(removed, 0);
    invariants(&lib, &[]).unwrap();
}

/// Failed attempt (counted from 1) at which the test releases the held junction: the
/// fifth, so that only the sixth and last attempt of the check can succeed.
#[cfg(windows)]
const RELEASED_AT: u32 = 5;

/// H45, F13: a junction held open for a moment (shorter than the retries of the check)
/// is still told apart; the run reads a new file behind it (R8 of the review, B4 of the
/// third review). Ten rounds, each with a new file. The handle is released by a hook at
/// the fifth failed attempt, not after a wait, so the result does not depend on load.
#[cfg(windows)]
#[test]
fn h45_a_junction_held_open_for_a_moment_is_read_after_a_retry() {
    let lib = lib();
    lib.file("D\\X\\notizen.md");
    lib.junction("W\\j", "D\\X");
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    for round in 0..10 {
        let rel = format!("D\\X\\neu-{round}.md");
        lib.file(&rel);
        let mut held = Some(hold_reparse_point(&lib.p("W\\j")));
        let failed = Arc::new(AtomicU32::new(0));
        let counted = Arc::clone(&failed);
        kb_ingest::on_sharing_violation(&lib.p("W\\j"), move |attempt| {
            counted.fetch_add(1, Ordering::SeqCst);
            if attempt + 1 < RELEASED_AT {
                return false;
            }
            held.take();
            true
        });
        let run = lib.sync();
        assert_eq!(failed.load(Ordering::SeqCst), RELEASED_AT, "round {round}");
        let through = lib.p(&format!("W\\j\\neu-{round}.md"));
        // Any result shows the file behind the junction was found in this run (the mock
        // parser knows no document for it).
        assert!(
            run.status(&through).is_some(),
            "round {round}: {:?}",
            run.results
        );
        assert!(run.removed().is_empty(), "round {round}");
    }
    invariants(&lib, &[]).unwrap();
}

/// Takes away the right to read from the junction or link `path` itself (`/L`), and
/// gives it back when dropped.
#[cfg(windows)]
struct DeniedLink(PathBuf);

#[cfg(windows)]
impl DeniedLink {
    fn new(path: PathBuf) -> Self {
        let output = Command::new("icacls")
            .arg(&path)
            .args(["/deny", &format!("{}:(R)", user()), "/L"])
            .output()
            .unwrap();
        assert!(output.status.success(), "icacls deny /L: {output:?}");
        Self(path)
    }
}

#[cfg(windows)]
impl Drop for DeniedLink {
    fn drop(&mut self) {
        let _ = Command::new("icacls")
            .arg(&self.0)
            .args(["/remove:d", &user(), "/L"])
            .output();
    }
}

/// H45, H12: a junction whose own rights forbid reading it cannot be told apart from a
/// symbolic link; it counts as a folder that cannot be read, and its documents stay
/// (R16 of the review).
#[cfg(windows)]
#[test]
fn h45_a_junction_that_cannot_be_opened_keeps_its_documents() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\X\\Sub\\faq.html"]);
    lib.junction("W\\j", "D\\X");
    lib.file("W\\budget.xlsx");
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    let before = lib.records();
    let denied = DeniedLink::new(lib.p("W\\j"));
    for mode in [SyncMode::Normal, SyncMode::Full] {
        let run = lib.sync_with(mode);
        assert!(run.removed().is_empty(), "{mode:?}: {:?}", run.results);
        assert_eq!(lib.records(), before, "{mode:?}");
    }
    drop(denied);
    let run = lib.sync();
    assert!(run.removed().is_empty());
    assert_eq!(lib.records(), before);
    invariants(&lib, &[]).unwrap();
}

/// H45 (19), ADR 0256, 0259: a junction whose kind cannot be read (another handle holds
/// it open through all six attempts, counted by the test hook) is `Unknown`: nothing
/// below it is read, its documents stay, and it holds its target. Another junction to the
/// same target, or into it, is not entered in this run. Case 1: `W\c` to the same
/// target; case 2: `W\c` to a folder in it. Before the hold, `W\a` (the outer target or
/// the smallest path key) is followed and `W\c` passed over.
#[cfg(windows)]
#[test]
fn h45_19_a_junction_of_unknown_kind_holds_its_target() {
    for other in ["D\\X", "D\\X\\Sub"] {
        let lib = lib();
        lib.files(&["D\\X\\notizen.md", "D\\X\\Sub\\faq.html"]);
        lib.junction("W\\a", "D\\X");
        lib.junction("W\\c", other);
        lib.set_watched(&["W"]);
        assert!(lib.sync().all_indexed());
        let before = lib.library();
        assert_eq!(
            before,
            lib_keys(&lib, &["W\\a\\Sub\\faq.html", "W\\a\\notizen.md"]),
            "{other}"
        );
        lib.file("D\\X\\Sub\\budget.xlsx");
        let held = hold_reparse_point(&lib.p("W\\a"));
        let failed = Arc::new(AtomicU32::new(0));
        let counted = Arc::clone(&failed);
        kb_ingest::on_sharing_violation(&lib.p("W\\a"), move |attempt| {
            counted.fetch_add(1, Ordering::SeqCst);
            attempt + 1 >= 6
        });
        for mode in [SyncMode::Normal, SyncMode::Full] {
            let run = lib.sync_with(mode);
            assert!(
                run.removed().is_empty(),
                "{other}, {mode:?}: {:?}",
                run.results
            );
            assert_eq!(
                lib.library(),
                before,
                "{other}, {mode:?}: {:?}",
                run.results
            );
        }
        drop(held);
        assert_eq!(failed.load(Ordering::SeqCst), 6, "{other}: six attempts");
        // Free again: the normal rules hold.
        let run = lib.sync();
        assert!(run.removed().is_empty(), "{other}: {:?}", run.results);
        assert!(lib.is_indexed("W\\a\\Sub\\budget.xlsx"), "{other}");
        invariants(&lib, &[]).unwrap();
    }
}

/// H45, K53: passing over goes first. A hidden junction is passed over even while
/// another handle holds it open (its kind is then unknown); its documents leave the
/// library (R5 of the review).
#[cfg(windows)]
#[test]
fn h45_a_hidden_junction_held_open_is_passed_over_first() {
    let lib = lib();
    lib.files(&["D\\X\\notizen.md", "D\\X\\Sub\\faq.html"]);
    lib.junction("W\\j", "D\\X");
    lib.file("W\\budget.xlsx");
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    lib.attrib("W\\j", &["+h"]);
    let held = hold_reparse_point(&lib.p("W\\j"));
    let run = lib.sync();
    drop(held);
    assert_eq!(
        run.removed(),
        lib_keys(&lib, &["W\\j\\Sub\\faq.html", "W\\j\\notizen.md"]),
        "{:?}",
        run.results
    );
    assert_eq!(lib.library(), lib.keys(&["W\\budget.xlsx"]));
    invariants(&lib, &[]).unwrap();
}
