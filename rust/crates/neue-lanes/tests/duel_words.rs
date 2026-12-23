//! Every sentence the duel page's own files say of replays, records, a review, a solved turn, a table of two devices and the
//! search at the table is Kotlin's, to the letter, or stands in the list of what is said here alone. A word slipped is caught
//! without a test for each of them.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use neue_core::kotlin::{is_whitespace_char, trim, trim_start};

/// The files whose sentences are held, under `neue-pages/src`.
const FILES: [&str; 17] = [
    "pages/duel/replays.rs",
    "pages/duel/replay_bar.rs",
    "pages/duel/library.rs",
    "pages/duel/charts.rs",
    "pages/duel/records.rs",
    "pages/duel/solve.rs",
    "pages/duel/reviews.rs",
    "pages/duel/lessons.rs",
    "pages/duel/net.rs",
    "pages/duel/online.rs",
    "pages/duel/search_seat.rs",
    "pages/duel/seat_dialog.rs",
    "pages/duel/setup.rs",
    "pages/duel/store.rs",
    "effects.rs",
    "work.rs",
    "playbooks.rs",
];

/// What this app says and Kotlin does not: a file left as it is, a write that failed, a thread that died, what is not here yet,
/// and a stranger's or another duel's moves refused. Each hole of a sentence is `{}`.
const OWN: [&str; 37] = [
    "Fine: {} points of win chance given up at most",
    "That replay could not be deleted: {}",
    "its log does not write",
    "The replay could not be kept: {}",
    "{} in duel/{} cannot be read by this version ({}). Each file is left as it is.",
    "Some replays",
    "Some results",
    "This duel's result is not kept: duel/{} holds one this version cannot read, and is left as it is.",
    "The duel's result could not be kept: {}",
    "The duel's result could not be taken back: {}",
    "the duel does not read",
    "There is nothing to solve here.",
    "The line could not be opened: {}",
    "the replay does not read",
    "the search failed at one of its decisions",
    "This replay's review cannot be read by this version, and is left as it is, in duel/{}.",
    "The review could not be kept: {}",
    "A player could not be let in: {}",
    "Nobody else can join this table: {}",
    "The host has put another duel on the table",
    "The other player was not sent the table: {}",
    "no such port",
    "The table could not be looked for: {}",
    "Your seat could not be kept, should the app close: {}",
    "The host sent a table that cannot be drawn: {}",
    "The search was stopped.",
    "Search's move puts a choice to you, which the Shortcut window asks: it is not in this version yet, so the move is left \
     unmade.",
    "It does not write.",
    "The table does not stand still.",
    "The search could not be asked: {}",
    "It does not read.",
    "{} itself at the table is not in this version yet. Search plays the seat without it.",
    "Combos are not in this version yet.",
    "Its source has changed since it was compiled, which this version does not do yet.",
    "a guest's hello",
    "it ended without a word",
    "no thread could be started: {}",
    "The playbook could not be written: {}",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Every Kotlin file under `folder`, one after another.
fn kotlin(folder: &Path, into: &mut String) {
    for found in fs::read_dir(folder).expect("a folder") {
        let path = found.expect("a file").path();
        if path.is_dir() {
            kotlin(&path, into);
        } else if path.extension().is_some_and(|e| e == "kt") {
            into.push_str(&fs::read_to_string(&path).expect("a source"));
            into.push('\n');
        }
    }
}

/// A character written by its number, `digits` of base sixteen.
fn numbered(digits: &str) -> Option<char> {
    char::from_u32(u32::from_str_radix(digits, 16).ok()?)
}

/// Kotlin's sources with each sentence broken over lines made whole, and each character by its number the character itself.
fn whole(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find(['"', '\\']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("\\u") {
            match after.get(..4).and_then(numbered) {
                Some(c) => {
                    out.push(c);
                    rest = &after[4..];
                }
                None => rest = after,
            }
            continue;
        }
        if let Some(after) = rest.strip_prefix('"')
            && let Some(joined) = trim_start(after).strip_prefix('+').and_then(|s| trim_start(s).strip_prefix('"'))
        {
            rest = joined;
            continue;
        }
        out.push_str(&rest[..1]);
        rest = &rest[1..];
    }
    out + rest
}

/// The words of every string of a Rust source, its tests and its comments left out, each hole `{}`.
fn said(source: &str) -> Vec<String> {
    let source = source.split("#[cfg(test)]").next().unwrap_or_default();
    let code: Vec<&str> = source.lines().filter(|l| !trim_start(l).starts_with("//")).collect();
    let code = code.join("\n");
    let mut out = Vec::new();
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            // A character of its own, a quote among them.
            if chars.next_if_eq(&'\\').is_some() || chars.peek() == Some(&'"') {
                chars.next();
            }
            continue;
        }
        if c != '"' {
            continue;
        }
        let mut words = String::new();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('\n') => while chars.next_if(|c| is_whitespace_char(*c)).is_some() {},
                    Some('u') => {
                        let digits: String = chars.by_ref().take_while(|c| *c != '}').filter(|c| *c != '{').collect();
                        words.extend(numbered(&digits));
                    }
                    Some('n') => words.push('\n'),
                    Some(other) => words.push(other),
                    None => break,
                },
                '{' => {
                    while chars.next_if(|c| *c != '}').is_some() {}
                    words.push('{');
                }
                c => words.push(c),
            }
        }
        out.push(words);
    }
    out
}

#[test]
fn every_sentence_is_kotlins_or_is_known_to_be_our_own() {
    let mut theirs = String::new();
    for folder in ["app/neue/src/sharedMain", "app/table/src", "app/core/src/commonMain"] {
        kotlin(&root().join(folder), &mut theirs);
    }
    let theirs = whole(&theirs);
    let mut own: BTreeSet<&str> = OWN.into_iter().collect();
    let (mut strange, mut count) = (Vec::new(), 0);
    for file in FILES {
        let source = fs::read_to_string(root().join("rust/crates/neue-pages/src").join(file)).expect("a source");
        for words in said(&source).into_iter().filter(|w| trim(w).contains(' ')) {
            count += 1;
            let parts = words.split("{}").filter(|part| !trim(part).is_empty());
            if parts.into_iter().any(|part| !theirs.contains(part))
                && !own.remove(words.as_str())
                && !OWN.contains(&words.as_str())
            {
                strange.push(format!("{file}: {words:?}"));
            }
        }
    }
    assert!(strange.is_empty(), "neither Kotlin's nor listed:\n{}", strange.join("\n"));
    assert!(own.is_empty(), "listed and said no more, or Kotlin's now: {own:#?}");
    assert!(count > 200, "only {count} sentences were found");
}

#[test]
fn a_sentence_is_read_as_it_is_said() {
    let source = "// \"a note of its own\"\nlet a = 'x'; let q = '\"';\nsay(\"One \\u{b7} two \\\n     three {why:.1}.\");\nr#\"raw words\"#";
    assert_eq!(said(source), ["One \u{b7} two three {}.", "raw words"]);
    assert_eq!(whole("a(\"One \\u00b7 \" +\n    \"two\")"), "a(\"One \u{b7} two\")");
}
