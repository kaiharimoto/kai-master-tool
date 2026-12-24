//! What the pages are handed by the app that opens them: every way to a device, a network or a model that `neue-pages` does not
//! have for itself, and which of the two shells gives it. One that only a test gives works in every test and never in the app.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use neue_core::kotlin::trim;

/// Who gives it: a shell itself, or `neue-runs` for both, whose own ways in stand in the list below.
const DESK: &str = "neue-app";
const PHONE: &str = "neue-android";
const RUNS: &str = "neue-runs";

/// Where a seam stands under `neue-pages/src`, how it is called, who calls it, and why whoever does not does not.
const SEAMS: &[(&str, &str, &[&str], &str)] = &[
    ("ai/crews/mod.rs", "sleeps_by(", &[], "Sleep comes with the crews, on both; this is a test's way to it alone"),
    ("ai/exams.rs", ".asked_by(Box::new(Desk", &[RUNS], ""),
    ("ai/setup.rs", "ai.reaches(", &[RUNS], ""),
    ("ai/state.rs", "ai.runs_on(", &[RUNS], ""),
    ("art_library.rs", "host.opens_art(", &[DESK, PHONE], "`Host::opens_art` opens it for both"),
    ("banlists.rs", "banlists::fetched_by(", &[DESK, PHONE], ""),
    ("feel.rs", "feel::played_by(", &[PHONE], "a computer is not felt"),
    ("field.rs", "field::fetched_by(", &[DESK, PHONE], ""),
    ("field.rs", "field::paced_by(", &[], "the pause between two pages, for a test that cannot wait"),
    ("lab/mod.rs", "lab::opened_by(", &[DESK], "its trials ask the command-line apps, which a phone has not"),
    ("lounge/center.rs", "center::opened_by(", &[DESK], "a phone opens no door"),
    ("mapper/training.rs", "training::train_over(", &[DESK], "it is trained by the computer's own Python"),
    ("offline.rs", "offline::worked_by(", &[DESK, PHONE], ""),
    ("operator.rs", "operator::stands(", &[DESK], "Claude works at a computer"),
    ("pages/duel/net.rs", "net::table_over(", &[DESK, PHONE], ""),
    (
        "pages/duel/voice.rs",
        "voice.given(",
        &[],
        "the table takes the pages' own sound (`sound_over`) once it is there",
    ),
    ("present/takes.rs", "takes::recorded_with(", &[DESK, PHONE], ""),
    ("present/takes.rs", "takes::timed_by(", &[], "a clock of a test's own"),
    ("present/takes.rs", "takes::roomed_by(", &[], "a disk of a test's own; without it the real one is asked"),
    ("remote.rs", "remote::desk_by(", &[DESK], "the desk's end of it"),
    ("remote.rs", "remote::phone_by(", &[PHONE], "the phone's end of it"),
    ("seminars/mod.rs", "seminars::opened_by(", &[DESK, PHONE], ""),
    ("shot.rs", "shot::fetched_by(", &[DESK, PHONE], ""),
    ("site.rs", "site::reached_by(", &[DESK, PHONE], ""),
    ("sound.rs", "sound::sound_over(", &[DESK, PHONE], ""),
    ("study/mod.rs", "study::opened_by(", &[DESK, PHONE], ""),
    ("sync/centre.rs", "sync::reached_by(", &[DESK, PHONE], ""),
    ("tools/mod.rs", "host.join(", &[RUNS], "the crews' tools and the helpers"),
    ("tools/outside.rs", "tools::read_by(", &[RUNS], ""),
    ("updates.rs", "updates::fetched_by(", &[DESK, PHONE], ""),
    ("updates.rs", "updates::installers_by(", &[DESK, PHONE], ""),
];

/// What is put in its place without a call, and the ways into `neue-runs` that both shells go by.
const PLACED: &[(&str, &[&str])] = &[
    ("app.models = Some(", &[RUNS]),
    ("Connections, _| to.0 = Some(", &[RUNS]),
    ("page::Made {", &[RUNS]),
    ("host.app.memory = Some(", &[DESK, PHONE]),
    ("talk::answers(", &[DESK, PHONE]),
    ("seats::sit(", &[DESK, PHONE]),
];

/// What a seam is handed: something that acts, by its own type or by a name for one.
const HANDED: [&str; 9] = [
    "Arc<dyn ",
    "Box<dyn ",
    ": Fetch",
    ": Begin",
    ": Network",
    ": Room",
    ": Steady",
    ": fn(Haptic)",
    "<installers::Fetch>",
];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder of sources") {
        let path = entry.expect("a file").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !name.ends_with("tests.rs") {
            out.push(path);
        }
    }
}

/// `text` without its comments and without the tests at its end, each run of blanks one.
fn code(text: &str) -> String {
    // A module of tests in a file of its own ends nothing.
    let tests = |at: &usize| text[*at..].lines().nth(1).is_some_and(|line| line.ends_with('{'));
    let own = text.match_indices("#[cfg(test)]\nmod ").map(|(at, _)| at).find(tests).map_or(text, |at| &text[..at]);
    let lines = own.lines().map(trim).filter(|line| !line.starts_with("//"));
    lines.collect::<Vec<_>>().join(" ")
}

/// Every file of `name`'s own code, by its place under `src`.
fn files(name: &str) -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name).join("src");
    let mut found = Vec::new();
    sources(&src, &mut found);
    found.sort();
    let read = |path: &PathBuf| {
        let place = path.strip_prefix(&src).expect("under src").to_string_lossy().replace('\\', "/");
        (place, code(&std::fs::read_to_string(path).expect("a source file")))
    };
    found.iter().map(read).collect()
}

/// The public functions of `code` that are handed something and keep it.
fn seams(code: &str) -> Vec<String> {
    let found = code.split("pub fn ").skip(1).filter_map(|rest| {
        let (name, rest) = rest.split_once('(')?;
        let takes = &rest[..rest.find('{').unwrap_or(rest.len())];
        let keeps = takes.contains("app: &mut App") || takes.starts_with("&mut self") || takes.contains("fn(Haptic)");
        // What is played on a speaker keeps none.
        (keeps && HANDED.iter().any(|h| takes.contains(h)) && !takes.contains("dyn Speaker>, at")).then(|| name.into())
    });
    found.collect()
}

#[test]
fn every_seam_of_the_pages_is_in_the_list_and_none_is_there_that_is_gone() {
    let mut there = BTreeSet::new();
    for (place, code) in files("neue-pages") {
        there.extend(seams(&code).into_iter().map(|name| (place.clone(), name)));
    }
    let called = |needle: &str| {
        let name = needle.split_once('(').map_or(needle, |(name, _)| name);
        name.rsplit([':', '.']).next().unwrap_or(name).to_string()
    };
    let listed = SEAMS.iter().map(|(place, needle, _, _)| {
        // The host opens the library of pictures by its own way.
        let name = if *place == "art_library.rs" { "opened_by".to_string() } else { called(needle) };
        ((*place).to_string(), name)
    });
    assert_eq!(there, listed.collect::<BTreeSet<_>>());
}

#[test]
fn each_is_given_by_the_shells_that_are_said_to_and_by_no_other() {
    let crates = [DESK, PHONE, RUNS].map(|name| (name, files(name)));
    let gives = |needle: &str| -> Vec<&str> {
        let has = crates.iter().filter(|(_, files)| files.iter().any(|(_, code)| code.contains(needle)));
        has.map(|(name, _)| *name).collect()
    };
    for (place, needle, by, why) in SEAMS {
        assert_eq!(gives(needle), *by, "{place}: {needle}");
        let everywhere = *by == [DESK, PHONE] || *by == [RUNS];
        assert!(everywhere || !why.is_empty(), "{place}: {needle} is not given everywhere, and nothing says why");
    }
    for (needle, by) in PLACED {
        assert_eq!(gives(needle), *by, "{needle}");
    }
}
