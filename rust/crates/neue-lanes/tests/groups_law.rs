//! One question of one deck has one answer: the groups a deck was saved with are read for a count by one road, which lays them over every printing the
//! deck holds and tells the count which names are cards (`neue-pages/src/saved_groups.rs`, B1795 to B1797).

use std::fs;
use std::path::{Path, PathBuf};

/// What reads the groups as they were saved, or makes a count of a question by itself.
const READS: &[&str] = &["deck_groups_codec::read(", "Over {", "known: None"];

/// The files of the pages and of the host that may, each with why.
const MAY: &[(&str, &str)] = &[
    ("neue-pages/src/saved_groups.rs", "the road itself"),
    (
        "neue-pages/src/edits.rs",
        "a deck put on the builder, which lays its groups over the printings as they come to it",
    ),
    ("neue-pages/src/library.rs", "whether two decks were saved with the same: nothing is counted"),
    ("neue-host/src/builder.rs", "the deck the app opens on, put on the builder as in edits.rs"),
];

/// Others' `Over`, which is no question's.
const OTHERS: &[&str] = &["neue-pages/src/world/runs.rs", "neue-pages/src/lab/mod.rs", "neue-pages/src/study/"];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn saved_groups_are_counted_by_one_road() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = Vec::new();
    for name in
        ["neue-pages", "neue-host", "neue-app", "neue-android", "neue-guest", "neue-runs", "neue-ai", "neue-operator"]
    {
        sources(&crates.join(name).join("src"), &mut all);
    }
    assert!(all.len() > 400, "{} files", all.len());
    let mut met = vec![false; MAY.len()];
    let mut wrong = Vec::new();
    for path in all {
        let name = path.strip_prefix(&crates).expect("one of ours").to_string_lossy().replace('\\', "/");
        let text = fs::read_to_string(&path).expect("its words");
        let question = text.contains("goal_count") && !OTHERS.iter().any(|other| name.starts_with(other));
        let reads = |word: &&&str| text.contains(**word) && (word.starts_with("deck_groups") || question);
        let found: Vec<_> = READS.iter().filter(reads).collect();
        if found.is_empty() {
            continue;
        }
        match MAY.iter().position(|(may, _)| *may == name) {
            Some(at) => met[at] = true,
            None => wrong.push(format!("{name}: {found:?}")),
        }
    }
    assert!(wrong.is_empty(), "read through neue_pages' saved_groups instead: {wrong:#?}");
    let gone: Vec<_> = MAY.iter().zip(&met).filter(|(_, met)| !**met).map(|((name, _), _)| name).collect();
    assert!(gone.is_empty(), "these do so no more, and need no leave: {gone:?}");
}
