//! The log: what it gives back at a start, and what it drops.

use std::path::Path;
use tbjob::hook::Hook;
use tbjob::journal::Journal;
use tbjob::record::Record;
use tbjob::stretch::Stretch;
use tbjob::trigger::Trigger;

#[test]
fn old_entries_are_dropped_and_unfinished_runs_are_returned() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("journal.log");
    let _ = std::fs::remove_file(&path);
    let day = 86_400_000;
    let now = 100 * day;
    let trigger = |time| Trigger::new("A", Hook::Activated, time, Stretch { start: time, end: None });
    let journal = Journal::new(&path);
    journal
        .add(&[
            Record::of(now - 31 * day, "start", Some(1), &trigger(1000)),
            Record::of(now - day, "start", Some(2), &trigger(2000)),
            Record::of(now - day, "start", Some(3), &trigger(3000)),
            Record::about(now - day, "exit", 3, "A", "0"),
            Record::of(now - day, "start", Some(4), &trigger(4000)),
            Record::about(now - day, "interrupted", 4, "A", ""),
        ])
        .unwrap();
    // a line cut off by a crash is passed over
    std::fs::write(&path, std::fs::read_to_string(&path).unwrap() + "{\"at\":").unwrap();
    let (seen, unfinished) = journal.open(now).unwrap();
    assert!(!seen.contains(&("a".to_string(), Hook::Activated, 1000)));
    assert!(seen.contains(&("a".to_string(), Hook::Activated, 3000)));
    assert_eq!(unfinished.iter().map(|u| u.run).collect::<Vec<_>>(), [2, 4]);
    assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 5);
}
