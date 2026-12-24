//! Every place in the app that still says something of the Kotlin app's is not here yet, by its file and its words
//! (`docs/rust/REMAINING.md`, R8's second step). A slice that brings one takes its line away; a new one needs a line here, and
//! an owner there. When the list is empty the app says it nowhere, which is what the switch waits for.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use neue_core::kotlin::trim;

/// The file under `rust/crates`, and what is said there: the words, or what is handed over in their place.
const SAID: &[(&str, &str)] = &[
    ("neue-android/src/asks.rs", "Choosing a presentation's file"),
    ("neue-app/src/brains.rs", "Starting at login is not in this version yet"),
    ("neue-app/src/crew_tools.rs", "Not started: agents of Ai's own code are not in this version of the app yet"),
    ("neue-app/src/seats.rs", "keeping a key for {} is not in this version yet"),
    ("neue-pages/src/ai/course/replays.rs", "Adding a replay"),
    ("neue-pages/src/ai/course/strip.rs", "Saving a copy of a course"),
    ("neue-pages/src/ai/course/strip.rs", "Studying a course"),
    ("neue-pages/src/ai/course/strip.rs", "The exam of a course"),
    ("neue-pages/src/ai/hands.rs", "Writing a card's effect"),
    ("neue-pages/src/ai/hands.rs", "\\u{201c}{}\\u{201d}"),
    ("neue-pages/src/ai/hands.rs", "what"),
    ("neue-pages/src/ai/lab/pick.rs", "A trial's chapter in your guide"),
    ("neue-pages/src/ai/lab/pick.rs", "Reading two books side by side"),
    ("neue-pages/src/ai/memory/brain.rs", "Sleep, which tidies what it knows, is not in this version yet"),
    ("neue-pages/src/ai/seminar/list.rs", "Learning from a seminar"),
    ("neue-pages/src/ai/seminar/list.rs", "Writing a seminar out"),
    ("neue-pages/src/ai/seminar/start.rs", "Recording a seminar"),
    ("neue-pages/src/ai/state.rs", "Answering is not in this version yet"),
    ("neue-pages/src/ai/trust.rs", "Not in this version yet"),
    ("neue-pages/src/ai/tune.rs", "A lesson of Fine Tuning"),
    ("neue-pages/src/ai/tune.rs", "Studying a course"),
    ("neue-pages/src/ai/voice.rs", "Not in this version yet"),
    ("neue-pages/src/ai/voice.rs", "Speaking is not in this version yet"),
    ("neue-pages/src/effects/coverage.rs", "Having an effect written"),
    ("neue-pages/src/lounge/desk.rs", "TITLE"),
    ("neue-pages/src/lounge/lobby.rs", "Ai at a room's table is not in this version yet"),
    ("neue-pages/src/pages/duel/bar.rs", "what"),
    ("neue-pages/src/pages/duel/combos.rs", "Writing a card's effect"),
    ("neue-pages/src/pages/duel/match_bar.rs", "Reading a player's conversation"),
    ("neue-pages/src/pages/duel/mod.rs", "what"),
    ("neue-pages/src/pages/duel/seat_dialog.rs", "{ai} itself at the table is not in this version yet"),
    ("neue-pages/src/pages/duel/seat_dialog.rs", "{} at the table"),
    ("neue-pages/src/pages/duel/setup.rs", "\\u{201c}{}\\u{201d}"),
    ("neue-pages/src/pages/effects/mod.rs", "Asking Ai about an effect"),
    ("neue-pages/src/pages/format/mod.rs", "The siding guide"),
    ("neue-pages/src/pages/present/bar.rs", "&what"),
    ("neue-pages/src/pages/present/menus.rs", "&what"),
    ("neue-pages/src/pages/present/new.rs", "Building a presentation with {ai}"),
    ("neue-pages/src/pages/present/props/theme.rs", "&what"),
    ("neue-pages/src/pages/present/review.rs", "The player\\u{2019}s guide"),
    ("neue-pages/src/pages/present/review.rs", "The player\\u{2019}s guide"),
    ("neue-pages/src/pages/settings/lounge.rs", "Ai at the tables"),
    (
        "neue-pages/src/pages/settings/operator.rs",
        "It reads and changes nothing: what it may do is not in this version yet",
    ),
    ("neue-pages/src/pages/settings/operator.rs", "Keep Neue running"),
    ("neue-pages/src/pages/settings/operator.rs", "label, help"),
    ("neue-pages/src/pages/settings/rows.rs", ""),
    ("neue-pages/src/pages/settings/rows.rs", "Data folder"),
    ("neue-pages/src/pages/settings/rows.rs", "Drawing"),
    ("neue-pages/src/pages/settings/rows.rs", "High-resolution art"),
    ("neue-pages/src/pages/settings/rows.rs", "Memory at rest"),
    ("neue-pages/src/pages/settings/rows.rs", "Not in this version yet"),
    ("neue-pages/src/pages/settings/rows.rs", "Not in this version yet"),
    ("neue-pages/src/pages/settings/rows/assistant.rs", "Cat mode"),
    ("neue-pages/src/pages/settings/rows/assistant.rs", "Petting sounds"),
    ("neue-pages/src/pages/settings/rows/assistant.rs", "Seminar language"),
    ("neue-pages/src/pages/settings/rows/assistant.rs", "Seminar speech model"),
    ("neue-pages/src/pages/settings/rows/assistant.rs", "Takeover"),
    ("neue-pages/src/pages/settings/rows/assistant.rs", "Who answers"),
    ("neue-pages/src/pages/settings/rows/assistant.rs", "label, &about(label, &name)"),
    ("neue-pages/src/pages/settings/swarm.rs", "Start when you log in"),
    ("neue-pages/src/pages/siding/mod.rs", "The siding guide"),
    ("neue-pages/src/pages/world/mod.rs", "crate::pages::duel::ai_name(app).to_string().as_str()"),
    ("neue-pages/src/reader/page.rs", "A writing pass"),
    ("neue-pages/src/reader/page.rs", "Writing the guide"),
    ("neue-pages/src/reader/reviews.rs", "Updating the guide"),
    ("neue-pages/src/reader/tools.rs", "what"),
    ("neue-pages/src/shell/app.rs", "what"),
    ("neue-pages/src/shell/app.rs", "{what} is not in this version yet"),
    ("neue-pages/src/shell/keys.rs", "\\u{201c}{does}\\u{201d}"),
    ("neue-pages/src/shootout/ablation.rs", "Judging your Shootout hands again"),
    ("neue-pages/src/shootout/asks.rs", "&what"),
    ("neue-pages/src/shootout/asks.rs", "name"),
    ("neue-pages/src/shootout/teach.rs", "A supervised session with Ai"),
    ("neue-pages/src/shootout/teach.rs", "An apprentice session with Ai"),
    ("neue-pages/src/start.rs", "Not in this version yet"),
    ("neue-pages/src/study/tools.rs", "{name} is not in this version of the app yet"),
    (
        "neue-pages/src/tools/code.rs",
        "is a target: the goldfish's targets and the Mapper's presets are not in this version of the app yet",
    ),
    ("neue-pages/src/tools/mod.rs", "{name} is not in this version of the app yet"),
    ("neue-pages/src/viewer.rs", "\\u{201c}Full screen\\u{201d}"),
];

const CRATES: [&str; 5] = ["neue-ai", "neue-android", "neue-app", "neue-host", "neue-pages"];

/// What says it: the app's own way of saying so, called with what is missing.
const CALLS: [&str; 5] = ["app.missing(", " not_here(", "(not_here(", "tools::not_here(", "self.not_here("];

/// The words themselves, in a sentence of its own.
const WORDS: [&str; 2] = ["not in this version", "Not in this version"];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder of sources") {
        let path = entry.expect("a file").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("tests.rs") {
            out.push(path);
        }
    }
}

/// `text` without its comments and without the tests at its end, each run of blanks one.
fn code(text: &str) -> String {
    let own = text.split("#[cfg(test)]\nmod ").next().unwrap_or(text);
    let lines = own.lines().map(trim).filter(|line| !line.starts_with("//"));
    lines.collect::<Vec<_>>().join(" ")
}

/// The first string from `at` on that begins before the call ends, without what frames it; else what is handed over.
fn handed(code: &str, at: usize) -> String {
    let rest = &code[at..];
    let mut depth = 1;
    let end = rest.char_indices().find(|(_, c)| {
        depth += i32::from(*c == '(') - i32::from(*c == ')');
        depth == 0
    });
    let whole = &rest[..end.map_or(rest.len(), |(at, _)| at)];
    let first = whole.split_once('"').and_then(|(_, said)| said.split_once('"')).map(|(said, _)| said);
    trim(first.unwrap_or(whole)).to_string()
}

/// Everything `code` says is not here, in its order.
fn said(code: &str) -> Vec<String> {
    let mut found: Vec<(usize, String)> = Vec::new();
    for call in CALLS {
        for (at, _) in code.match_indices(call) {
            // Its own definition is told by its words, below.
            if !code[..=at].ends_with("fn ") {
                found.push((at, handed(code, at + call.len())));
            }
        }
    }
    for words in WORDS {
        for (at, _) in code.match_indices(words) {
            let quote = code[..at].rfind('"').map_or(0, |at| at + 1);
            let from = code[quote..at].rfind(". ").map_or(quote, |dot| quote + dot + 2);
            let to = code[at..].find(['"', '.']).map_or(code.len(), |end| at + end);
            found.push((at, code[from..to].to_string()));
        }
    }
    found.sort();
    found.dedup();
    found.into_iter().map(|(_, words)| words).collect()
}

#[test]
fn what_is_not_here_yet_is_said_nowhere_else() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().expect("the crates");
    let mut files = Vec::new();
    for name in CRATES {
        sources(&crates.join(name).join("src"), &mut files);
    }
    files.sort();
    assert!(files.len() > 300, "read {} files", files.len());
    let mut left: BTreeMap<(String, String), i32> = BTreeMap::new();
    for (file, words) in SAID {
        *left.entry(((*file).to_string(), (*words).to_string())).or_default() -= 1;
    }
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file");
        let name = file.strip_prefix(&crates).expect("under the crates").to_string_lossy().replace('\\', "/");
        for words in said(&code(&text)) {
            *left.entry((name.clone(), words)).or_default() += 1;
        }
    }
    let told = |new: bool| {
        let of = left.iter().filter(|(_, n)| if new { **n > 0 } else { **n < 0 });
        of.map(|((file, words), n)| format!("    ({file:?}, {words:?}), // {}", n.abs())).collect::<Vec<_>>().join("\n")
    };
    let (new, gone) = (told(true), told(false));
    assert!(
        new.is_empty(),
        "said and not in the list: do it, or give it a line here and an owner in REMAINING.md\n{new}"
    );
    assert!(gone.is_empty(), "in the list and said no more: take the line away\n{gone}");
}

#[test]
fn it_is_found_however_it_is_said() {
    let text = "// app.missing(\"a comment\")\nx => app.missing(\"One\"),\napp.note(not_here(\"Two\"));\nself.not_here(\n    \"Three\",\n    \"help\",\n);\nlet s = \"Four is not in this version yet.\";\napp.missing(&what);\nfn not_here(what: &str) {}\n#[cfg(test)]\nmod tests {\n app.missing(\"in a test\") }";
    assert_eq!(said(&code(text)), ["One", "Two", "Three", "Four is not in this version yet", "&what"]);
}
