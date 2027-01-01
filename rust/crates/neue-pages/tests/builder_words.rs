//! What the builder's tools say, held to the Kotlin they were read from: every sentence, caption and tip written in these
//! modules is written so in Kotlin's own files, a value's place in it aside. A letter dropped in the copying is found here;
//! where and when each is said is the other tests'.

use std::fs;
use std::path::PathBuf;

use neue_core::kotlin as rules;

#[path = "../../../shipped.rs"]
mod shipped;

/// The Kotlin files the words are looked for in.
const KOTLIN: &[&str] = &[
    "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/builder",
    "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/builder",
    "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/cards",
    "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue",
    "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue",
    "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/kit",
    "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/search",
    "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/model",
    "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/deck",
    "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/input",
];

/// The modules whose words these are.
const RUST: &[&str] = &[
    "card_menu",
    "filters",
    "finder",
    "inspector",
    "lists",
    "panel",
    "phone_preview",
    "questions",
    "sets",
    "slides",
    "studio",
    "viewer",
];

/// What is said here and not there: a value stands where Kotlin's words have a dot in them, a search on a thread of its own
/// can stop, an action with no page here yet is named in the note that says so, a menu's caption is the kit's, what Kotlin calls
/// the inspector is called the card's details to a person, a card's picture is asked for again here alone (B1580), and what stands in
/// columns or is only a colour is put in words for a screen reader (B1612).
const OURS: &[&str] = &[
    "% going first,",
    "% going second",
    "Asking for it",
    "Choose the group",
    "Get picture again",
    "Hide the card's details",
    "of 6",
    "on the card picked",
    "The rules in force \u{b7}",
    "The search for cards like it stopped:",
    "This picture is your own",
    "\u{201c}Full screen\u{201d}",
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// `text` as it is read, its escapes undone.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let code = |s: &str| u32::from_str_radix(s, 16).ok().and_then(char::from_u32);
        if let Some(braced) = rest.strip_prefix("u{") {
            let end = braced.find('}').expect("an escape's end");
            out.extend(code(&braced[..end]));
            rest = &braced[end + 1..];
        } else if let Some(c) = rest.strip_prefix('u').and_then(|r| r.get(..4)).and_then(code) {
            out.push(c);
            rest = &rest[5..];
        } else if rest.starts_with('\n') {
            // A line carried on over the next: Kotlin's are not broken.
            rest = rules::trim_start(rest);
        } else {
            out.extend(rest.chars().next().filter(|c| *c == '"' || *c == '\\' || *c == '$'));
            rest = rest.get(1..).unwrap_or("");
        }
    }
    out + rest
}

/// The string literals of a Rust file but for its tests and comments.
fn literals(source: &str) -> Vec<String> {
    let code = shipped::own(source);
    let code: String = code.lines().filter(|l| !rules::trim_start(l).starts_with("//")).collect::<Vec<_>>().join("\n");
    let mut out = Vec::new();
    let mut open: Option<String> = None;
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        match (&mut open, c) {
            (Some(text), '\\') => {
                text.push('\\');
                text.extend(chars.next());
            }
            (Some(_), '"') => out.extend(open.take()),
            (Some(text), c) => text.push(c),
            (None, '\'') if chars.peek() == Some(&'"') => {
                chars.next();
            }
            (None, '"') => open = Some(String::new()),
            (None, _) => {}
        }
    }
    out
}

/// The words of a literal between the values put in it.
fn between(literal: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut inside = false;
    // An escape's own braces are no value's.
    for c in plain(literal).chars() {
        match c {
            '{' => {
                inside = true;
                parts.push(String::new());
            }
            '}' => inside = false,
            c if !inside => parts.last_mut().expect("a part").push(c),
            _ => {}
        }
    }
    parts
}

/// Whether `text` holds `words` whole: not a part of a longer word.
fn holds(text: &str, words: &str) -> bool {
    text.match_indices(words).any(|(at, _)| {
        let edge = |outside: Option<char>, inside: Option<char>| {
            !(outside.is_some_and(char::is_alphanumeric) && inside.is_some_and(char::is_alphanumeric))
        };
        edge(text[..at].chars().next_back(), words.chars().next())
            && edge(text[at + words.len()..].chars().next(), words.chars().next_back())
    })
}

#[test]
fn every_word_the_builder_s_tools_say_is_kotlin_s() {
    let mut kotlin = String::new();
    for folder in KOTLIN {
        for file in fs::read_dir(repository().join(folder)).unwrap_or_else(|e| panic!("{folder}: {e}")) {
            let path = file.expect("a file").path();
            if path.extension().is_some_and(|e| e == "kt") {
                kotlin.push_str(&fs::read_to_string(&path).expect("its source"));
            }
        }
    }
    let kotlin = plain(&kotlin);
    let (mut wrong, mut held) = (Vec::new(), 0);
    for module in RUST {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("src/{module}.rs"));
        let source = fs::read_to_string(&file).expect("its source");
        for literal in literals(&source) {
            for part in between(&literal) {
                let words = rules::trim(&part);
                // A name of a control's, or a value of the pool's, is no words.
                let said = words.contains(' ') || words.starts_with(char::is_uppercase);
                if !said || words.chars().filter(|c| c.is_alphabetic()).count() < 2 || OURS.contains(&words) {
                    continue;
                }
                held += 1;
                if !holds(&kotlin, words) {
                    wrong.push(format!("{module}: {words:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "said here and not in Kotlin:\n{}", wrong.join("\n"));
    assert!(held > 250, "{held} words read");
}
