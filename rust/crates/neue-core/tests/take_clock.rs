//! Kotlin's `RecordTest.aPauseStopsTheTakesClock` transcribed, and five clocks turned by hand with what Kotlin's
//! `TakeClock` answered at every step (R7.7a).
//!
//! The `seminars` lane asks it through a seminar's recorder, which runs on it; none asks it by name, as the exporter's
//! source may not hold the word its name ends in. The Kotlin lines it was read from are pinned in
//! `neue-lanes/tests/present_pins.rs`.

use neue_core::present::record::take_clock::TakeClock;

#[test]
fn a_pause_stops_the_takes_clock() {
    let mut now = 1_000;
    let mut clock = TakeClock::default();
    assert_eq!(clock.elapsed(now), 0);
    clock.start(now);
    now += 5_000;
    assert_eq!(clock.elapsed(now), 5_000);
    clock.pause(now);
    now += 60_000;
    assert_eq!(clock.elapsed(now), 5_000, "nothing passes while paused");
    assert!(clock.paused());
    clock.resume(now);
    now += 2_500;
    assert_eq!(clock.elapsed(now), 7_500);
    clock.pause(now);
    clock.pause(now);
    now += 10;
    clock.resume(now);
    clock.resume(now);
    assert_eq!(clock.elapsed(now), 7_500, "pausing twice is pausing once");
}

/// Each script, a moment and what is done at it, and after each step what Kotlin said: ms of take, started, paused,
/// running.
const TURNED: &[(&str, &[&str])] = &[
    (
        "100 look, 100 start, 150 look, 200 pause, 260 look, 300 resume, 350 look, 360 start, 400 look",
        &[
            "0 false false false",
            "0 true false true",
            "50 true false true",
            "100 true true false",
            "100 true true false",
            "100 true false true",
            "150 true false true",
            "160 true false true",
            "200 true false true",
        ],
    ),
    (
        "5 pause, 6 resume, 7 look, 10 start, 20 resume, 30 pause, 40 pause, 50 look, 60 resume, 70 pause, 90 resume, 95 look",
        &[
            "0 false false false",
            "0 false false false",
            "0 false false false",
            "0 true false true",
            "10 true false true",
            "20 true true false",
            "20 true true false",
            "20 true true false",
            "20 true false true",
            "30 true true false",
            "30 true false true",
            "35 true false true",
        ],
    ),
    (
        "100 start, 50 look, 40 pause, 30 look, 90 resume, 200 look",
        &[
            "0 true false true",
            "0 true false true",
            "0 true true false",
            "0 true true false",
            "0 true false true",
            "50 true false true",
        ],
    ),
    (
        "0 start, 0 pause, 10 look, 20 resume, 30 look",
        &["0 true false true", "0 true true false", "0 true true false", "0 true false true", "10 true false true"],
    ),
    (
        "-5 start, 10 look, 20 start, 25 look",
        &["0 false false false", "0 false false false", "0 true false true", "5 true false true"],
    ),
];

#[test]
fn it_answers_as_kotlins_at_every_step() {
    for (script, said) in TURNED {
        let mut clock = TakeClock::default();
        let answers: Vec<String> = script
            .split(", ")
            .map(|step| {
                let (at, what) = step.split_once(' ').expect("a step");
                let now = at.parse().expect("a moment");
                match what {
                    "start" => clock.start(now),
                    "pause" => clock.pause(now),
                    "resume" => clock.resume(now),
                    _ => {}
                }
                format!("{} {} {} {}", clock.elapsed(now), clock.started(), clock.paused(), clock.running())
            })
            .collect();
        assert_eq!(answers, *said, "{script}");
    }
}
