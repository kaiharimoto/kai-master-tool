//! Whoever says how often a deck won reads the one ledger (`neue_pages::prep::ledgers`): a duel of the Lounge's is in it, and one against
//! Ai or with one person at both seats stands beside the people's. Prep's own document has neither, and four places once counted that and
//! said another number than Prep (B1803). Read out of the source, so that a new place cannot.

use std::path::{Path, PathBuf};

/// Where games are counted or shown.
const CRATES: [&str; 7] =
    ["neue-pages", "neue-operator", "neue-runs", "neue-ai", "neue-host", "neue-app", "neue-android"];

/// Who touches the document's own games, how often, and why none of it is a deck's rate.
const OWN: [(&str, usize, &str); 13] = [
    (
        "neue-pages/src/prep.rs",
        3,
        "whether they changed, and which rounds were played, each then called from the ledger",
    ),
    ("neue-pages/src/prep/ledgers.rs", 2, "the ledger itself"),
    ("neue-pages/src/ai/weak/mod.rs", 1, "handed to what gathers them with the records, as the ledger does"),
    ("neue-pages/src/ai/trust.rs", 1, "how a round Ai called went"),
    ("neue-pages/src/tools/predict.rs", 2, "how a round Ai called went"),
    ("neue-pages/src/tools/prep.rs", 2, "the event's rounds, and whose names are in the answer"),
    ("neue-pages/src/present/module_data.rs", 1, "the event's rounds"),
    ("neue-pages/src/pages/prep/day.rs", 5, "the event's rounds, and one game changed by hand"),
    ("neue-pages/src/pages/prep/mod.rs", 1, "whether a game is still there"),
    ("neue-pages/src/pages/prep/practice.rs", 2, "the list of what was logged, each to be changed or taken away"),
    ("neue-pages/src/pages/prep/plan.rs", 1, "whether a deck of the field has anything to lose"),
    ("neue-pages/src/pages/duel/records.rs", 1, "the one game this duel was logged as"),
    ("neue-pages/src/pages/duel/net_games.rs", 1, "the match's own games, to be taken back"),
];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.file_stem().is_some_and(|name| name.to_string_lossy().ends_with("tests")) {
            continue;
        }
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// How often `text` reads the games of Prep's document, over as many lines as it is written on.
fn reads(text: &str) -> usize {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").replace(" .", ".");
    let text = text.split("#[cfg(test)]").next().unwrap_or_default();
    ["doc().games", "doc.games"].iter().map(|of| text.matches(of).count()).sum()
}

#[test]
fn a_deck_s_games_are_counted_from_the_one_ledger() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for name in CRATES {
        sources(&crates.join(name).join("src"), &mut files);
    }
    assert!(files.len() > 400, "{} files", files.len());
    let mut met = Vec::new();
    for path in &files {
        let n = reads(&std::fs::read_to_string(path).expect("read"));
        if n > 0 {
            let name = path.strip_prefix(&crates).expect("inside").to_string_lossy().replace('\\', "/");
            met.push((name, n));
        }
    }
    met.sort();
    let mut kept: Vec<(String, usize)> = OWN.iter().map(|(name, n, _)| ((*name).to_string(), *n)).collect();
    kept.sort();
    assert_eq!(
        met, kept,
        "count a deck's games with `Prep::ledger`, or away from the window with `Ledgers`; what counts none stands in OWN with its reason"
    );
    assert_eq!(reads("let n = prep.doc()\n    .games\n    .len(); doc.games"), 2);
}
