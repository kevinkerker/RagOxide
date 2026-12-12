//! H38, F8: a file written in pieces under `watch`. In a test binary of its own, so that
//! no other test of the same process (such as the one with 5,000 files) takes the
//! machine while the pieces are written.
#![cfg(windows)]

mod common;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use common::*;
use kb_core::*;

const LIMIT: Duration = Duration::from_secs(15);

/// H38: a file written in ten pieces over a second is processed once, after the last.
/// The quiet period is 1 s (the default is 2 s): under load the gaps between two pieces
/// reach some hundred milliseconds.
#[test]
fn h38_a_file_written_in_pieces_is_processed_once() {
    let tracker = Arc::new(Tracker::default());
    let lib = Lib::build(
        |p| {
            p.parser = Arc::new(FormatParser::new());
            tracker.wrap(p);
        },
        |i| i.with_quiet_period(Duration::from_secs(1)),
    );
    lib.dir("W");
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    std::thread::sleep(Duration::from_millis(300));
    let path = lib.p("W\\bericht.md");
    for i in 0..10 {
        let mut content = fs::read(&path).unwrap_or_default();
        content.extend_from_slice(format!("Stück {i}\n").as_bytes());
        fs::write(&path, content).unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    let indexed_with_hash = |l: &Lib| {
        l.is_indexed("W\\bericht.md")
            && l.record("W\\bericht.md").and_then(|r| r.content_hash)
                == Some(content_hash(fs::File::open(l.p("W\\bericht.md")).unwrap()).unwrap())
    };
    assert!(lib.wait_for(LIMIT, indexed_with_hash));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(tracker.parses("bericht.md"), 1);
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
}
