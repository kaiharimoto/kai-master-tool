//! What a friend's page in the browser may not reach (`docs/rust/LOUNGE-PAGE.md`, "What is not in it").
//!
//! The Lounge's page is the app's own crate, and the compiler leaves out of it only what begins with `crate::GUESTS_ALONE`. A
//! part the window asks at every input and which does not ask that first is sent to every friend, with all it leads to: Ai at
//! the table alone had made the page nearly twice its limit. The ordinary build cannot see that, for there the constant is false, so
//! these read the source: what the window calls is shut to a guest or named here with why a friend comes to it.
//!
//! They are the early word and not the last: they read names, so a function brought in and called by its bare name, one handed on
//! as a value and a type's own are past them. `cargo xtask guest` reads what the linker keeps, which no way of writing hides.

use std::fs;
use std::path::{Path, PathBuf};

const SHUT: &str = "if crate::GUESTS_ALONE {";

/// The functions gone through at every input, by file, whoever's window it is.
const ALWAYS: &[(&str, &str)] = &[
    ("shell/mod.rs", "fn input("),
    ("shell/mod.rs", "fn act("),
    ("shell/mod.rs", "fn hears("),
    ("shell/mod.rs", "fn follow("),
    ("shell/mod.rs", "fn settle("),
];

/// What they call that a friend does come to, and why.
const FRIENDS: &[(&str, &str)] = &[
    ("lounge::guest::follow", "the friend's own page"),
    ("pages::duel::net::hear", "the table between two, which is what the page is for"),
    ("shell::pointer::flat", "where a field lies in the window"),
    ("shell::choosing::copy", "words chosen in the room's talk"),
    ("shell::choosing::turned", "the same, let go"),
    ("shell::choosing::written", "the same, let go as something is typed"),
    ("shell::notes::tick", "a passing note's time"),
];

/// Where what a friend never comes to begins at the table, which they do come to: each asks first, by file.
const DOORS: &[(&str, &str)] = &[
    ("ai/joined.rs", "fn answers("),
    ("lounge/desk.rs", "fn open("),
    ("pages/duel/combos.rs", "fn open("),
    ("pages/duel/library.rs", "fn open("),
    ("pages/duel/match_dialog.rs", "fn open("),
    ("pages/duel/records.rs", "fn log_to_prep("),
    ("pages/duel/reviews.rs", "fn hear_the_review("),
    ("pages/duel/reviews.rs", "fn review(&mut self, "),
    ("pages/duel/search_seat.rs", "fn hear_the_search("),
    ("pages/duel/search_seat.rs", "fn poke_the_search("),
    ("pages/duel/solve.rs", "fn open("),
    ("pages/duel/solve.rs", "fn solve(&mut self, "),
    ("pages/mapper/puzzles.rs", "fn save("),
    ("shell/app.rs", "fn follow_rules("),
];

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-pages/src")
}

fn read(file: &str) -> String {
    fs::read_to_string(source().join(file)).unwrap_or_else(|why| panic!("{file}: {why}"))
}

/// What stands between the braces of the function `head` begins, its comments left out; none where the file has no such one.
fn body(text: &str, head: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let begins = |line: &&str| {
        let line = line.trim_start_matches([' ', '\n']);
        let at = line.find(head);
        at.is_some_and(|at| line[..at].chars().all(|c| "(): abcdefghijklmnopqrstuvwxyz".contains(c)))
    };
    let first = lines.iter().position(begins)?;
    let indent = lines[first].len() - lines[first].trim_start_matches([' ', '\n']).len();
    let end = format!("{}}}", " ".repeat(indent));
    let open = first + lines[first..].iter().position(|line| line.trim_end_matches(' ').ends_with('{'))?;
    let inside = lines[open + 1..].iter().take_while(|line| **line != end);
    let kept: Vec<&str> =
        inside.filter(|line| !line.trim_start_matches([' ', '\n']).starts_with("//")).copied().collect();
    Some(kept.join("\n"))
}

/// Whether the first thing it does is to ask whether a guest is alone here.
fn shut(body: &str) -> bool {
    let first = body.trim_start_matches([' ', '\n']);
    first.starts_with(SHUT) || first.starts_with("if crate::GUESTS_ALONE || ")
}

/// The free functions `body` calls by a path of modules, each as the crate has it: `stage::tick` by the file's own `use`.
fn called(text: &str, body: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in body.match_indices('(') {
        let name = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == ':';
        let begins = body[..at].rfind(|c| !name(c)).map_or(0, |i| i + 1);
        let path = &body[begins..at];
        let before = body[..begins].chars().last().unwrap_or(' ');
        if !path.contains("::") || path.starts_with(':') || before.is_alphanumeric() || path.starts_with("std::") {
            continue;
        }
        let whole = path.strip_prefix("crate::").map_or_else(|| used(text, path), str::to_string);
        if !found.contains(&whole) {
            found.push(whole);
        }
    }
    found
}

/// The methods of its own that `body` calls.
fn own(body: &str) -> Vec<&str> {
    let name = |c: char| c.is_ascii_lowercase() || c == '_';
    let after = body.split("self.").skip(1).filter_map(|rest| rest.split_once('('));
    after.map(|(called, _)| called).filter(|called| called.chars().all(name)).collect()
}

/// `path` from the crate's root: its first module as the file's `use` says, or one that lies beside the file.
fn used(text: &str, path: &str) -> String {
    let (first, rest) = path.split_once("::").unwrap_or((path, ""));
    let line = text.lines().filter_map(|line| line.strip_prefix("use crate::")).find_map(|line| {
        let line = line.trim_end_matches(';');
        let (over, names) =
            line.split_once("::{").map_or(("", ""), |(over, names)| (over, names.trim_end_matches('}')));
        if names.split(", ").any(|name| name == first || name == "self" && over.ends_with(first)) {
            return Some(if over.ends_with(first) { over.to_string() } else { format!("{over}::{first}") });
        }
        (line == first || line.ends_with(&format!("::{first}"))).then(|| line.to_string())
    });
    format!("{}::{rest}", line.unwrap_or_else(|| format!("shell::{first}")))
}

fn is_free(line: &str, name: &str) -> bool {
    !line.starts_with([' ', '/']) && line.contains(&format!("fn {name}("))
}

/// The body of the crate's function at `path`, by the file its modules say.
fn at(path: &str) -> Option<String> {
    let (modules, name) = path.rsplit_once("::")?;
    let folder = modules.replace("::", "/");
    // One a module only hands on lies in a file beside it.
    let beside = fs::read_dir(source().join(&folder)).into_iter().flatten().flatten();
    let beside = beside.filter_map(|file| Some(format!("{folder}/{}", file.file_name().to_str()?)));
    let own = [format!("{folder}.rs"), format!("{folder}/mod.rs")];
    let mut files = own.into_iter().chain(beside).filter(|file| source().join(file).is_file());
    files.find_map(|file| {
        // A method of the same name stands indented in its `impl`.
        let free: String = read(&file).split_inclusive('\n').skip_while(|line| !is_free(line, name)).collect();
        body(&free, &format!("fn {name}("))
    })
}

#[test]
fn what_the_window_asks_at_every_input_is_shut_to_a_guest() {
    let (mut open, mut met, mut counted) = (Vec::new(), Vec::new(), 0);
    let mut always: Vec<(&str, String)> = ALWAYS.iter().map(|(file, head)| (*file, (*head).to_string())).collect();
    let mut next = 0;
    while let Some((file, head)) = always.get(next).cloned() {
        next += 1;
        let text = read(file);
        let inside = body(&text, &head).unwrap_or_else(|| panic!("{file} has no {head}"));
        // What it hands on to a method beside it is gone through as often.
        for own in own(&inside) {
            let head = format!("fn {own}(");
            if body(&text, &head).is_some() && !always.iter().any(|(_, known)| *known == head) {
                always.push((file, head));
            }
        }
        for path in called(&text, &inside) {
            counted += 1;
            if FRIENDS.iter().any(|(friend, _)| *friend == path) {
                met.push(path);
            } else if !at(&path).is_some_and(|body| shut(&body)) {
                open.push(format!("{path}, called by {head} in {file}"));
            }
        }
    }
    assert!(counted > 15, "only {counted} calls were found: the test no longer reads what it should");
    assert!(
        open.is_empty(),
        "these are sent to every friend's browser. Begin each with `{SHUT}`, or name it in FRIENDS with why:\n{}",
        open.join("\n")
    );
    let gone: Vec<&str> = FRIENDS.iter().map(|(name, _)| *name).filter(|name| !met.iter().any(|m| m == name)).collect();
    assert!(gone.is_empty(), "named in FRIENDS and no longer called: {gone:?}");
}

/// The parts a friend has none of: Ai's, and the workshops of the person whose app it is.
const APART: &[&str] = &[
    "ai", "effects", "lab", "mapper", "present", "reader", "seminars", "shootout", "site", "study", "sync", "tools",
    "world",
];

/// What the table calls of those, and is not shut itself: by file, and what keeps a friend from coming to it.
const BEHIND: &[(&str, &[&str], &str)] = &[
    ("at_table.rs", &["ai::recheck::marked", "ai::recheck::said"], "Ai at the table, which `mind` shuts"),
    ("at_table.rs", &["tools::brain::read", "tools::files::read", "tools::learn::table_view"], "the same"),
    ("bar.rs", &["ai::hearing::fetched"], "a number read of what is held, and a friend holds none"),
    ("combos.rs", &["effects::asks::blocked"], "the dialog of combos, which `open` shuts"),
    ("effects.rs", &["effects::entry", "effects::kept"], "files read, and a friend has no folder"),
    ("library.rs", &["ai::marked"], "the dialog of replays, which `open` shuts"),
    (
        "matches.rs",
        &["ai::crews::seats", "effects::kit", "tools::learn::table_view"],
        "a match of Ai's, whose dialog is shut",
    ),
    ("reviews.rs", &["ai::ladder::versions"], "a review, which `review` shuts"),
    (
        "search_seat.rs",
        &["ai::playbook_series::read_by", "ai::playbook_series::table_lines", "effects::kit"],
        "the search",
    ),
    ("solve.rs", &["effects::kit"], "a turn solved, which `solve` shuts"),
    ("store.rs", &["tools::unknown"], "words about a file read, and a friend has no folder"),
    ("store.rs", &["sync::app_in"], "a test's app, and its tests alone ask for it"),
    (
        "voice.rs",
        &["ai::hearing::mic_taken", "ai::hearing::model"],
        "a setting, and a microphone a friend's page has none of",
    ),
];

/// A press, a key or a menu leads to them as well as a tick does, and one dialog of Ai's opens all the others.
#[test]
fn what_the_shell_and_the_table_ask_of_the_rest_is_shut_to_a_guest() {
    let (mut open, mut met) = (Vec::new(), Vec::new());
    let mut counted = 0;
    for folder in ["shell", "pages/duel"] {
        for file in fs::read_dir(source().join(folder)).expect("a folder of sources") {
            let file = file.expect("a file").path();
            let text = fs::read_to_string(&file).expect("its words");
            let name = file.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            for path in called(&text, &text) {
                if !APART.iter().any(|part| path.starts_with(&format!("{part}::"))) {
                    continue;
                }
                counted += 1;
                let named = BEHIND.iter().any(|(of, paths, _)| *of == name && paths.contains(&path.as_str()));
                if named {
                    met.push((name.to_string(), path));
                } else if !at(&path).is_some_and(|body| shut(&body)) {
                    open.push(format!("{path}, called in {folder}/{name}"));
                }
            }
        }
    }
    assert!(counted > 30, "only {counted} calls were found: the test no longer reads what it should");
    let known = BEHIND.iter().flat_map(|(of, paths, _)| paths.iter().map(move |path| (*of, *path)));
    let gone: Vec<_> = known.filter(|(of, path)| !met.iter().any(|(m, p)| m == of && p == path)).collect();
    assert!(gone.is_empty(), "named in BEHIND and no longer called: {gone:?}");
    assert!(
        open.is_empty(),
        "a friend's page may come to these. Begin each with `{SHUT}`, or name it in BEHIND:\n{}",
        open.join("\n")
    );
}

#[test]
fn the_doors_at_the_table_are_shut_to_a_guest() {
    for (file, head) in DOORS {
        let inside = body(&read(file), head).unwrap_or_else(|| panic!("{file} has no {head}"));
        assert!(shut(&inside), "{head} in {file} does not begin with `{SHUT}`");
    }
    let table = read("pages/duel/at_table.rs");
    assert!(shut(&body(&table, "fn mind(").expect("Ai at the table is minded")), "Ai is minded at a guest's table");
    let sits = body(&table, "fn ai_at_table(").expect("whether Ai is at the table");
    assert!(
        sits.trim_start_matches([' ', '\n']).starts_with("!crate::GUESTS_ALONE && "),
        "Ai may sit at a guest's table"
    );
}

/// The reader itself: a call it could not see would let the next door stand open.
#[test]
fn calls_are_read_as_they_are_written() {
    let text = "use crate::chessy::stage;\nuse crate::zen::{self, Zen};\nuse crate::ai::{panel, talk};\n";
    let inside = "x |= crate::a::b::f(app) | stage::tick(app);\nzen::on(Some(1)); talk::says(app); notes::tick(app);\n\
                  app.with(|h: &mut Host| h.go()); Outcome::done();\n";
    let all = called(text, inside);
    assert_eq!(all, ["a::b::f", "chessy::stage::tick", "zen::on", "ai::talk::says", "shell::notes::tick"]);
    assert_eq!(own("let a = self.answer(app);\n self.hands.go(1); self.on = 2;"), ["answer"]);
    let text = "/// It hears.\npub(crate) fn hear(\n    app: &mut App,\n) -> bool {\n    // Why.\n    if crate::GUESTS_ALONE {\n        \
                return false;\n    }\n    true\n}\n\nfn heard() {\n    go();\n}\n";
    assert!(shut(&body(text, "fn hear(").expect("read")));
    assert!(!shut(&body(text, "fn heard(").expect("read")));
    assert!(body(text, "fn hea(").is_none());
}
