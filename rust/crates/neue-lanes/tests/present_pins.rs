//! The Kotlin lines of Present that no lane asks by name, held to the Kotlin source (R7.7a).
//!
//! `TakeClock` is in `:core`, and only turned by the hand it is given; but the exporter's source may not hold the word
//! its name ends in (`theLanesReadNothing`). `neue_core::present::record::take_clock` ports it; the `seminars` lane asks
//! it through a seminar's recorder, and `neue-core/tests/take_clock.rs` holds it to what Kotlin answered step by step.
//! When a line here changes, the port, that test and the pin change together.

use std::fs;
use std::path::PathBuf;

/// The port's file, the Kotlin it was read from, and the lines of it the port depends on.
const PORT: &str = "present/record/take_clock";
const KOTLIN: &str = "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/present/record/TakeClock.kt";
const LINES: &[&str] = &[
    "class TakeClock(private val now: () -> Long) {",
    "private var startedAt = -1L",
    "private var pausedAt = -1L",
    "private var pausedFor = 0L",
    "val started: Boolean get() = startedAt >= 0",
    "val paused: Boolean get() = pausedAt >= 0",
    "val running: Boolean get() = started && !paused",
    "if (started) return",
    "startedAt = now()",
    "if (!started || paused) return",
    "pausedAt = now()",
    "if (!paused) return",
    "pausedFor += now() - pausedAt",
    "if (!started) return 0L",
    "val end = if (paused) pausedAt else now()",
    "return (end - startedAt - pausedFor).coerceAtLeast(0L)",
];

#[test]
fn the_kotlin_lines_the_takes_clock_is_read_from_are_still_there() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = fs::read_to_string(root.join(KOTLIN)).expect("TakeClock.kt");
    for line in LINES {
        assert!(source.contains(line), "{KOTLIN} no longer holds\n    {line}\nChange {PORT}.rs and its test to match.");
    }
}
