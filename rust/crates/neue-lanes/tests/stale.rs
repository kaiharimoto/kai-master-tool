//! Every wrong port still names one place in the code.
//!
//! A slice's own gate tries the wrong ports of the lanes it reaches, not all of them, which take the CI's eight
//! machines. Code it adds to a file it shares can hold another lane's words a second time, and that wrong port is then
//! refused as stale only there. Read as text, every one of them is asked here in a moment.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use neue_core::kotlin;
use neue_lanes::{LANES, mutants};

#[test]
fn every_wrong_port_names_one_place() {
    let rust = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut read: BTreeMap<&str, String> = BTreeMap::new();
    let mut wrong = Vec::new();
    for mutant in mutants::all() {
        let text = read.entry(mutant.file).or_insert_with(|| {
            fs::read_to_string(rust.join(mutant.file)).unwrap_or_else(|why| panic!("{}: {why}", mutant.file))
        });
        let places = text.matches(mutant.from).count();
        if places != 1 {
            wrong.push(format!("{} · {}: in {} {places} times", mutant.lane, mutant.what, mutant.file));
        }
    }
    assert!(wrong.is_empty(), "wrong ports that name no one place:\n{}", wrong.join("\n"));
    assert!(read.len() > 20, "the wrong ports of {} files", read.len());
}

#[test]
fn every_lane_names_wrong_ports_it_must_catch() {
    for lane in LANES {
        let count = mutants::all().filter(|mutant| mutant.lane == lane.name).count();
        assert!(count >= 2, "lane {} lists {count} wrong ports: a lane says what it was written to refuse", lane.name);
    }
    for mutant in mutants::all() {
        assert!(LANES.iter().any(|lane| lane.name == mutant.lane), "{}: no such lane", mutant.lane);
        assert_ne!(mutant.from, mutant.to, "{}", mutant.what);
    }
}

/// `src` is built once, as what the tests ask, and never as a program of tests (`[lib] test = false`): a test written there
/// would never run, and nobody would be told.
#[test]
fn no_test_is_written_where_none_is_run() {
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let (mut read, mut wrong) = (0, Vec::new());
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("a folder of the lanes").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                read += 1;
                let text = fs::read_to_string(&path).expect("a source of the lanes");
                if text.lines().any(|line| kotlin::trim(line) == "#[test]") {
                    wrong.push(path);
                }
            }
        }
    }
    assert!(read > 100, "the sources of the lanes: {read}");
    assert!(wrong.is_empty(), "write it in neue-lanes/tests, where it runs: {wrong:?}");
}
