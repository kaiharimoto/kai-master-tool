//! A deck's, a web's and a group's name goes into Ai's words by `named()`, which is one line, and never as it is stored: what a file or another
//! device brought is kept as it came (B1449). Read out of the source of what answers Ai's tools, its studies, its effects and its lab, so that
//! a new place there cannot forget it; a page may show a name as it is stored, and what a page hands to Ai is held by `names_told` alone. What
//! is told in the core (a memory's title, a duel's guide, a match's prompt, a course's briefs) puts it on one line there.

use std::path::{Path, PathBuf};

/// Where Ai is told of them.
const TOLD: [&str; 4] =
    ["neue-pages/src/tools", "neue-pages/src/study", "neue-pages/src/effects", "neue-pages/src/lab"];
/// What reads the name as it is stored, a line each, and why it may.
const STORED: [(&str, &str); 3] = [
    // Read to be put in quotation marks.
    (
        "tools/duel.rs",
        "for name in r.seats.iter_mut().flat_map(|s| [&mut s.name, &mut s.deck_name]).filter(|n| !kotlin::is_blank(n)) {",
    ),
    // Ai's new name, on one line already, in its place.
    ("tools/edits.rs", "if state.name != name {"),
    ("tools/edits.rs", "state.name.clone_from(&name);"),
];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("tests.rs") {
            out.push(path);
        }
    }
}

/// Whether `line` reads the name of a deck, a web or a group as it is stored.
fn raw(line: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let read = |field: &str, whole: bool| {
        line.match_indices(field).any(|(at, _)| {
            let after = line[at + field.len()..].chars().next();
            let inside = whole && line[..at].ends_with(word) || after.is_some_and(|c| word(c) || c == '(');
            !inside
        })
    };
    let own = ["entry", "builder", "state", "web", "w", "group", "g", "deck", "of"];
    own.iter().any(|of| read(&format!("{of}.name"), true))
        || [".deck_name", ".against_name"].iter().any(|f| read(f, false))
}

#[test]
fn a_name_is_told_on_one_line() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for folder in TOLD {
        sources(&crates.join(folder), &mut files);
    }
    assert!(files.len() > 40, "{} files", files.len());
    // What of that is another thing's name.
    let other = [
        // On one line since it was taken in: a conversation's, Shootout's and the lab's; and only asked whether there is one.
        "stood.deck_name",
        "(on.path(), on.deck_name, on.opponent_name)",
        "snap.deck_name",
        "p.deck_name",
        "kotlin::is_blank(&s.deck_name)",
        // Handed in as `named()` gave it, and a package of Ai's code.
        "o.put(\"name\", Element::string(of.name));",
        "name: of.name,",
        "equals_ignore_case(&g.name",
        "&|g| &g.name",
        "Element::string(g.name.as_str())",
        "g.name, because(",
    ];
    let (mut wrong, mut seen) = (Vec::new(), Vec::new());
    for file in files {
        let text = std::fs::read_to_string(&file).expect("read");
        let own = file.to_string_lossy().replace('\\', "/");
        for line in text.lines().map(neue_core::kotlin::trim).filter(|l| !l.starts_with("//") && raw(l)) {
            if let Some(at) = STORED.iter().position(|(of, words)| own.ends_with(of) && *words == line) {
                seen.push(at);
            } else if !other.iter().any(|words| line.contains(words)) && !line.contains("one_line::joined") {
                wrong.push(format!("{own}: {line}"));
            }
        }
    }
    assert!(wrong.is_empty(), "say it by named():\n{}", wrong.join("\n"));
    seen.sort_unstable();
    assert_eq!(seen, [0, 1, 2], "an allowance nothing needs is taken out");
}
