//! `LogLawTest`: the app's log is what people send with a report, so what is written there names nothing a person named: no
//! deck, web, event, course or card, nobody at a table, no phone (B1040). An id says which one it was.

use std::fs;
use std::path::{Path, PathBuf};

#[path = "../../../shipped.rs"]
mod shipped;

/// What a call that writes to the log begins with, up to its bracket.
const WRITES: &[&str] = &[".event(", "crashes::event(", ".says(", ".desk.log(", "(self.log)(", "(self.say)(", " say("];

/// What is put into the words of one, by its name alone.
const PUT: &[&str] =
    &["{name}", "{title}", "{deck}", "{peer}", "{phone}", "{hostname}", "{device}", "{who}", "{nick}", "{file}"];

/// What a person gives the name or the title of.
const THEIRS: &[&str] = &[
    "deck",
    "web",
    "event",
    "course",
    "seminar",
    "device",
    "phone",
    "player",
    "peer",
    "guest",
    "seat",
    "member",
    "room",
    "card",
    "presentation",
    "world",
    "request",
    "entry",
    "builder",
    "opponent",
    "campaign",
    "stored",
    "skill",
];

/// The files where the name in the words is the app's own.
const OWN: &[(&str, &str)] = &[
    // A seminar's file, by its id.
    ("neue-pages/src/seminars/files.rs", "{name}"),
    // The operator's own files, and the tool that was called.
    ("neue-operator/src/center.rs", "{name}"),
    ("neue-operator/src/operate/mod.rs", "{name}"),
];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder of sources").map(|e| e.expect("an entry").path()) {
        if entry.is_dir() {
            sources(&entry, out);
        } else if entry.extension().is_some_and(|e| e == "rs") {
            out.push(entry);
        }
    }
}

/// The words of the call whose bracket opens at the end of `head`, up to the one that closes it.
fn call(text: &str) -> &str {
    let mut open = 1;
    for (at, c) in text.char_indices() {
        match c {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        if open == 0 {
            return &text[..at];
        }
    }
    text
}

/// What of a call names something a person named.
fn named(call: &str) -> Option<String> {
    let put = PUT.iter().find(|put| call.contains(**put)).map(ToString::to_string);
    put.or_else(|| {
        let given = |of: &&&str| {
            let of = format!("{of}.");
            ["name", "title", "nick"].iter().any(|what| call.contains(&format!("{of}{what}")))
        };
        THEIRS.iter().find(given).map(ToString::to_string)
    })
}

fn breaches(text: &str) -> Vec<String> {
    let calls = WRITES.iter().flat_map(|head| text.split(head).skip(1).map(call));
    calls.filter_map(named).collect()
}

#[test]
fn the_log_names_nothing_a_person_named() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (mut files, mut found, mut read) = (Vec::new(), Vec::new(), 0);
    for of in
        ["neue-ai", "neue-app", "neue-host", "neue-net", "neue-operator", "neue-pages", "neue-runs", "neue-android"]
    {
        sources(&crates.join(of).join("src"), &mut files);
    }
    for file in shipped::without_tests(files) {
        let text = fs::read_to_string(&file).expect("a source");
        // What a file's own tests write goes to no log.
        let text = shipped::own(&text);
        // What the window says to a screen reader goes to none either.
        let text = text.replace("app.says(", "app.spoken(");
        let place = file.strip_prefix(&crates).expect("a crate's").to_string_lossy().replace('\\', "/");
        read += WRITES.iter().map(|head| text.matches(head).count()).sum::<usize>();
        let allowed = |what: &String| OWN.iter().any(|(at, own)| *at == place && own == what);
        found.extend(breaches(&text).into_iter().filter(|what| !allowed(what)).map(|what| format!("{place}: {what}")));
    }
    assert!(read > 60, "{read} calls read");
    assert!(found.is_empty(), "say which one by its id:\n{}", found.join("\n"));
}

#[test]
fn a_name_is_seen() {
    assert_eq!(breaches(r#"self.desk.log(&format!("Remote: {name}: paired"));"#).len(), 1);
    assert_eq!(breaches(r#"crashes::event(&format!("training on {} ({})", deck.name, id(1)));"#).len(), 1);
    assert_eq!(breaches(r#"self.event(&format!("study: {line}")); let title = deck.name;"#).len(), 0);
}
