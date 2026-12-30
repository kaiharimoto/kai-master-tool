//! The morning reports on two devices (IMPROVEMENTS 129): each writes files of its own, and both devices have them all.

use super::*;
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::report::night::own::Own;
use neue_core::ai::report::night::report::{self as night, Report};
use neue_core::ai::report::night::taking::{self, Crew, Here, Records};

/// A night of `device`'s, made in the moment `at`, and its file.
fn a_night(device: &Device, on: &str, at: i64) -> (String, String) {
    let log = vec![CrewEntry { seq: 1, ..CrewEntry::new(at - 1, crew_log::ROOT, crew_log::ROOT_BUSY) }];
    let logs = vec![("log-1.jsonl".to_string(), Some(log))];
    let crew =
        Crew { conversation: format!("crew-of-{on}"), logs, live: true, writes: Some(Vec::new()), ..Crew::default() };
    let all = Records { crews: vec![crew], traces: Some(Vec::new()), ..Records::default() };
    let (report, _): (Report, _) = taking::take(&all, "", None, &Here { on, name: on, now: at, begun: 1 });
    let (path, text) = (format!("ai/{}", report.path()), night::encode(&report).expect("written"));
    device.write(&path, &text);
    (path, text)
}

#[test]
fn two_devices_nights_of_one_moment_are_both_on_both_and_neither_is_the_others() {
    let pair = Pair::new();
    pair.settle();
    let one = a_night(&pair.desk, "desk", 50);
    let two = a_night(&pair.phone, "phone", 50);
    pair.settle();
    for device in [&pair.desk, &pair.phone] {
        for (path, text) in [&one, &two] {
            assert_eq!(device.read(path).as_ref(), Some(text));
            let read = night::read(path.strip_prefix("ai/").expect("Ai's"), text).expect("a report");
            assert_eq!(read.runs.len(), 1);
            // Whatever it says of itself, only what a device remembers having written is its own.
            assert!(!Own::default().is_mine(&read.path(), text));
        }
    }
    // One that is deleted is gone on both, and the other stands.
    pair.phone.root.remove_file(&one.0).expect("gone");
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    assert_eq!((pair.desk.read(&one.0), pair.desk.read(&two.0)), (None, Some(two.1)));
}
