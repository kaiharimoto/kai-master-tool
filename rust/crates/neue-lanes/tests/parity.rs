//! The port against Kotlin's answers, and the comparison against changed ones.
//!
//! Reads `fixtures/parity` at the repository's root, or the folder `NEUE_PARITY_FIXTURES` names, which is how a
//! wrong port's copy is run on the real fixtures. CI holds the port to a fresh export from the Kotlin tree at the
//! same commit another way: `cargo xtask parity --fresh`.

use std::collections::BTreeSet;

use neue_lanes::{LANES, controls, run_all, run_lanes};
use neue_parity::{dir, verify};

#[test]
fn rust_answers_as_kotlin_does() {
    let report =
        run_all(&dir()).unwrap_or_else(|error| panic!("the fixtures in {} are not whole: {error}", dir().display()));
    println!("{}", report.summary());
    assert!(report.passed(), "{}\n{}", report.summary(), report.failures());
}

#[test]
fn every_case_of_every_lane_was_compared() {
    let manifest = verify(&dir()).expect("the fixtures are whole");
    let report = run_all(&dir()).expect("the fixtures are whole");
    let ran: BTreeSet<&str> = report.outcomes.iter().map(|o| o.lane.as_str()).collect();
    let held: BTreeSet<&str> = manifest.lanes.keys().map(String::as_str).collect();
    let runners: BTreeSet<&str> = LANES.iter().map(|lane| lane.name).collect();
    assert_eq!(ran, held, "the lanes that ran are the lanes the fixtures hold");
    assert_eq!(runners, held, "and the lanes that have a runner");
    assert_eq!(runners.len(), LANES.len(), "no lane has two runners");
    for outcome in &report.outcomes {
        assert_eq!(outcome.compared, manifest.lanes[&outcome.lane].cases, "lane {}", outcome.lane);
    }
    assert_eq!(report.compared(), manifest.total_cases());
    assert!(report.compared() >= LANES.iter().map(|lane| lane.at_least).sum::<usize>());
}

#[test]
fn a_changed_answer_is_noticed_every_time() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let report = controls(&dir(), scratch.path()).expect("the controls ran");
    println!("{}", report.summary());
    assert!(report.passed(), "{}\n{}", report.summary(), report.missed.join("\n"));
    // A lane of two cases has no middle one of its own.
    let manifest = verify(&dir()).expect("the fixtures are whole");
    let changed: usize = manifest.lanes.values().map(|lane| lane.cases.min(3)).sum();
    assert_eq!(report.folders, changed, "the first, the middle and the last case of every lane, each once");
}

#[test]
fn a_lane_named_answers_only_itself_and_an_unknown_one_is_refused() {
    let manifest = verify(&dir()).expect("the fixtures are whole");
    let (first, last) = (LANES[0].name, LANES[LANES.len() - 1].name);
    let report = run_lanes(&dir(), Some(&[first, last])).expect("the fixtures are whole");
    let ran: Vec<&str> = report.outcomes.iter().map(|o| o.lane.as_str()).collect();
    assert_eq!(ran, [first, last], "only the lanes named ran, in LANES' order");
    assert_eq!(report.compared(), manifest.lanes[first].cases + manifest.lanes[last].cases);
    assert!(report.passed(), "{}", report.failures());
    let unknown = run_lanes(&dir(), Some(&["no-such-lane"])).expect("the fixtures are whole");
    assert!(!unknown.passed(), "a lane that does not exist is never passed");
}
