//! `cargo xtask stores [--check]`: every store the Kotlin app keeps, found by reading its source, and what the Rust app
//! does with each (`docs/release/STORES.md`, `docs/rust/R8.md`).
//!
//! The finder reads every Kotlin file the app ships, its comments taken out, for the names of files (a string that ends in
//! one of [`ENDINGS`]) and for whatever is put after the data folder (`File(Platform.dataDir, …)`). Each must have its place in
//! `stores.txt`, under a store or under a reason it is none, and each place there must still be in the source: a store
//! Kotlin gains or loses fails the check until somebody says what it is. What a store's line says of the Rust side names a
//! file and words in it, and those are looked for too.
//!
//! What it cannot see: a name put together at run time from parts none of which looks like a file's, and a folder reached
//! only through another object's constant. The folders are cross-checked against the ones a backup, a sync and
//! `InboundPath.DEVICE_FOLDERS` name ([`FOLDER_LISTS`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use neue_core::kotlin;

use crate::args::{Args, Takes};
use crate::repository;

const PLACES: &str = include_str!("stores.txt");
const PAGE: &str = "docs/release/STORES.md";

/// The source the app ships, under `app/`.
const SOURCES: [&str; 6] =
    ["core/src/commonMain", "neue/src", "table/src", "builder/src", "androidApp/src/main", "core/src/jvmMain"];

/// The endings of the files the app reads and writes.
const ENDINGS: [&str; 31] = [
    "json",
    "jsonl",
    "md",
    "txt",
    "db",
    "wav",
    "jpg",
    "jpeg",
    "png",
    "webp",
    "zip",
    "bin",
    "mkv",
    "frames",
    "onnx",
    "keys",
    "lock",
    "log",
    "ydkx",
    "ydk",
    "nmtbackup",
    "mp4",
    "js",
    "py",
    "cmd",
    "sh",
    "vbs",
    "xml",
    "plist",
    "pt",
    "html",
];

/// Where Kotlin lists whole folders of the data folder: each folder named there has a store.
const FOLDER_LISTS: [(&str, &str, &str); 1] = [(
    "core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/sync/InboundPath.kt",
    "DEVICE_FOLDERS = setOf(",
    "\n        \"guide-art\")",
)];

/// What the Rust app does with a store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    None,
    Format,
    Opened,
    Rebuilt,
    Device,
}

impl State {
    fn read(word: &str) -> Option<Self> {
        Some(match word {
            "none" => Self::None,
            "format" => Self::Format,
            "opened" => Self::Opened,
            "rebuilt" => Self::Rebuilt,
            "device" => Self::Device,
            _ => return None,
        })
    }

    fn title(self) -> &'static str {
        match self {
            Self::None => "The Rust app cannot read these yet",
            Self::Format => "The format is ported, and nothing in the app opens the file yet",
            Self::Opened => "The Rust app opens these",
            Self::Rebuilt => "Made again when missing",
            Self::Device => "This device's own workings, nothing to move",
        }
    }
}

struct Store {
    path: String,
    holds: String,
    state: State,
    /// A file under `rust/crates` and words in it.
    proof: Option<(String, String)>,
}

/// A name Kotlin gives a file: the Kotlin file, and the name as the finder writes it.
type Named = (String, String);

struct Places {
    stores: Vec<Store>,
    /// Where each name is placed; more than once is a mistake.
    named: BTreeMap<Named, usize>,
}

/// `stores.txt` read.
fn places(text: &str) -> Result<Places, String> {
    let mut stores = Vec::new();
    let mut placed = BTreeMap::new();
    let mut under = false;
    for (at, line) in text.lines().enumerate() {
        let wrong = |why: &str| format!("stores.txt:{}: {why}: {line}", at + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(names) = line.strip_prefix("  ") {
            if !under {
                return Err(wrong("names under nothing"));
            }
            let (file, names) = names.split_once(" : ").ok_or_else(|| wrong("no file"))?;
            for name in names_in(names) {
                if placed.insert((file.to_string(), name.clone()), at + 1).is_some() {
                    return Err(wrong(&format!("{name} is placed twice")));
                }
            }
            continue;
        }
        under = true;
        if line.starts_with("- ") {
            continue;
        }
        let parts: Vec<&str> = line.split(" | ").map(kotlin::trim).collect();
        let (path, holds, state) = match parts.as_slice() {
            [path, holds, state] | [path, holds, state, _] => (*path, *holds, *state),
            _ => return Err(wrong("not a store")),
        };
        let state = State::read(state).ok_or_else(|| wrong("no such state"))?;
        let proof = match parts.get(3) {
            Some(proof) => {
                let (file, words) = proof.split_once(" :: ").ok_or_else(|| wrong("a proof is `<file> :: <words>`"))?;
                Some((file.to_string(), words.to_string()))
            }
            None => None,
        };
        if proof.is_some() != matches!(state, State::Opened | State::Format) {
            return Err(wrong("`opened` and `format` name a proof, and nothing else does"));
        }
        stores.push(Store { path: path.to_string(), holds: holds.to_string(), state, proof });
    }
    Ok(Places { stores, named: placed })
}

/// The names on a line: apart by spaces, but an `@` name runs to the next one, since what follows a data folder in Kotlin
/// may hold spaces.
fn names_in(line: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for word in line.split(' ').filter(|word| !word.is_empty()) {
        let goes_on = names.last().is_some_and(|last| last.starts_with('@') && open(last));
        match names.last_mut() {
            Some(last) if goes_on => {
                last.push(' ');
                last.push_str(word);
            }
            _ => names.push(word.to_string()),
        }
    }
    names
}

/// Whether an `@` name goes on: it ends in a comma, or stands at an operator.
fn open(name: &str) -> bool {
    name.ends_with(',') || name.ends_with('+') || (name.ends_with('"') && name.ends_with("/\""))
}

/// `source` without its comments, its strings kept.
fn bare(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("/*") {
            let end = rest.find("*/").map_or(rest.len(), |at| at + 2);
            rest = &rest[end..];
        } else if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
        } else if rest.starts_with("\"\"\"") {
            let end = rest[3..].find("\"\"\"").map_or(rest.len(), |at| at + 6);
            out.push_str("\"\"");
            rest = &rest[end..];
        } else if c == '"' {
            let end = string_end(rest);
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        } else if rest.starts_with("'\"'") {
            out.push_str("' '");
            rest = &rest[3..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// Where the string `text` begins with ends, past its closing quote; a template's own strings are inside it.
fn string_end(text: &str) -> usize {
    let bytes = text.as_bytes();
    let (mut at, mut depth) = (1, 0_usize);
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'$' if bytes.get(at + 1) == Some(&b'{') => {
                depth += 1;
                at += 1;
            }
            b'}' if depth > 0 => depth -= 1,
            b'"' if depth == 0 => return at + 1,
            b'\n' => return at,
            _ => {}
        }
        at += 1;
    }
    text.len()
}

/// A string's words with each template's part as `*`.
fn starred(words: &str) -> String {
    let mut out = String::new();
    let mut rest = words;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let end = if after.starts_with('{') {
            let mut depth = 0_usize;
            after
                .char_indices()
                .find_map(|(i, c)| {
                    depth = match c {
                        '{' => depth + 1,
                        '}' => depth - 1,
                        _ => depth,
                    };
                    (depth == 0).then_some(i + 1)
                })
                .unwrap_or(after.len())
        } else {
            after.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(after.len())
        };
        out.push('*');
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// Whether `name` is a file's, by its ending.
fn a_file(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '*' | '.' | '/' | '-');
    let ends =
        |(before, end): (&str, &str)| ENDINGS.contains(&end) && !before.is_empty() && !before.ends_with(['/', '-']);
    name.len() <= 70 && name.chars().all(plain) && name.rsplit_once('.').is_some_and(ends)
}

/// The names of files in `source`, and what it puts after the data folder.
fn names(source: &str) -> BTreeSet<String> {
    let text = bare(source);
    let mut found = BTreeSet::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find('"') {
        let end = string_end(&rest[at..]);
        let whole = &rest[at..at + end];
        let name = starred(whole.trim_matches('"'));
        if a_file(&name) {
            found.insert(name);
        }
        rest = &rest[at + end..];
    }
    let folders = ["Platform.dataDir,", "dataDir,", "s.dataDir,", "data,"];
    for (at, _) in text.match_indices("File(") {
        let inside = &text[at + 5..];
        let Some(folder) = folders.iter().find(|folder| inside.starts_with(*folder)) else { continue };
        let name = kotlin::trim_start(&inside[folder.len()..]);
        let end = name.find([')', '\n', '{']).unwrap_or(name.len());
        // A template's brace is part of the name.
        let end =
            if name.starts_with('"') { string_end(name).max(end.min(name.find(')').unwrap_or(end))) } else { end };
        found.insert(format!("@{}", kotlin::trim_end(&name[..end])));
    }
    found
}

/// Every Kotlin file under `folder`, by the short name `stores.txt` uses.
fn kotlin(folder: &Path, out: &mut Vec<(String, String)>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .collect::<Result<_, _>>()
        .map_err(|e| format!("{}: {e}", folder.display()))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with("Test") {
                kotlin(&path, out)?;
            }
        } else if path.extension().is_some_and(|end| end == "kt") {
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let whole = path.to_string_lossy().replace('\\', "/");
            let short = whole.rsplit_once("/com/kaiharimoto/").map_or(whole.as_str(), |(_, short)| short);
            out.push((short.replacen("mastertool/core/", "core/", 1), text));
        }
    }
    Ok(())
}

/// What is wrong between the places and the source, a line each.
fn wrong(places: &Places, sources: &[(String, String)]) -> Vec<String> {
    let mut found: BTreeSet<Named> = BTreeSet::new();
    for (file, text) in sources {
        found.extend(names(text).into_iter().map(|name| (file.clone(), name)));
    }
    let mut lines = Vec::new();
    for (file, name) in &found {
        if !places.named.contains_key(&(file.clone(), name.clone())) {
            lines.push(format!("{file} names {name}, and stores.txt does not say what that is"));
        }
    }
    for ((file, name), at) in &places.named {
        if !found.contains(&(file.clone(), name.clone())) {
            lines.push(format!("stores.txt:{at}: {file} no longer names {name}"));
        }
    }
    lines
}

/// The page made from the places.
fn page(stores: &[Store]) -> String {
    let count = |state| stores.iter().filter(|store| store.state == state).count();
    let mut out = String::from(
        "# Every store the Kotlin app keeps\n\n\
         Written by `cargo xtask stores` from the Kotlin source and `rust/crates/xtask/src/stores.txt`. Do not edit it by hand.\n\
         `cargo xtask stores --check` fails when Kotlin gains or loses a file nobody has placed, and when what a row says of\n\
         the Rust side is no longer there. A path is under the app's data folder, `*` is a deck's, a conversation's or\n\
         another thing's own id.\n\n\
         **Before the switch, the first two tables are empty, or each row left in them is carried untouched and said so**\n\
         ([R8](../rust/R8.md), step 2).\n\n",
    );
    let states = [State::None, State::Format, State::Opened, State::Rebuilt, State::Device];
    out.push_str("| | Stores |\n| --- | ---: |\n");
    for state in states {
        out.push_str(&format!("| {} | {} |\n", state.title(), count(state)));
    }
    for state in states {
        out.push_str(&format!("\n## {}\n\n", state.title()));
        let proven = matches!(state, State::Opened | State::Format);
        out.push_str(if proven {
            "| Path | What it holds | In Rust |\n| --- | --- | --- |\n"
        } else {
            "| Path | What it holds |\n| --- | --- |\n"
        });
        for store in stores.iter().filter(|store| store.state == state) {
            out.push_str(&format!("| `{}` | {} |", store.path, store.holds));
            if let Some((file, _)) = &store.proof {
                out.push_str(&format!(" `{file}` |"));
            }
            out.push('\n');
        }
    }
    out
}

/// The command.
pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("stores", args, &[("--check", Takes::Nothing)])?;
    let check = args.has("--check");
    let places = places(PLACES)?;
    let app = repository().join("app");
    let mut sources = Vec::new();
    for source in SOURCES {
        let folder = app.join(source);
        if folder.is_dir() {
            kotlin(&folder, &mut sources)?;
        }
    }
    let mut lines = wrong(&places, &sources);
    for store in &places.stores {
        let Some((file, words)) = &store.proof else { continue };
        let text = fs::read_to_string(repository().join("rust/crates").join(file));
        if !text.is_ok_and(|text| text.contains(words.as_str())) {
            lines.push(format!("{}: {file} does not hold {words:?}", store.path));
        }
    }
    for (file, start, end) in FOLDER_LISTS {
        let text = fs::read_to_string(app.join(file)).map_err(|e| format!("{file}: {e}"))?;
        let from = text.find(start).ok_or_else(|| format!("{file}: no {start}"))?;
        let list = &text[from..from + text[from..].find(end).ok_or_else(|| format!("{file}: no {end}"))? + end.len()];
        for folder in list.split('"').skip(1).step_by(2) {
            if !places.stores.iter().any(|store| store.path.split(", ").any(|p| p.starts_with(&format!("{folder}/")))) {
                lines.push(format!("{file} lists the folder {folder}, and stores.txt has no store in it"));
            }
        }
    }
    if !lines.is_empty() {
        return Err(lines.join("\n"));
    }
    let made = page(&places.stores);
    let path = repository().join(PAGE);
    if check {
        let kept = fs::read_to_string(&path).map_err(|e| format!("{PAGE}: {e}"))?.replace("\r\n", "\n");
        if kept != made {
            return Err(format!("{PAGE} is not what `cargo xtask stores` writes"));
        }
    } else {
        fs::write(&path, made).map_err(|e| format!("{PAGE}: {e}"))?;
    }
    println!("{} stores, {} names in {} Kotlin files placed", places.stores.len(), places.named.len(), sources.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_s_name_and_what_follows_the_data_folder_are_found_and_a_comment_s_are_not() {
        let source = r#"
            /** `old.json` in "gone.json". */
            // "also-gone.json"
            val a = "kept/${it.id}/x.json"; val b = "$name.md"; val c = "a sentence with x.json in it"
            val d = File(Platform.dataDir, "voice/${model.file}"); val e = File(s.dataDir, Paths.of(deck, id))
            val f = File(dataDir, FOLDER); val g = "https://a.example/x.json"; val h = '"'; val i = "last.txt"
        "#;
        let found: Vec<String> = names(source).into_iter().collect();
        assert_eq!(
            found,
            ["*.md", "@\"voice/${model.file}\"", "@FOLDER", "@Paths.of(deck, id", "kept/*/x.json", "last.txt"]
        );
    }

    #[test]
    fn a_name_nobody_placed_and_a_place_nobody_names_are_both_said() {
        let places = places("a.json | A | none\n  core/A.kt : a.json gone.json\n").expect("read");
        let sources = [("core/A.kt".to_string(), r#"val a = "a.json"; val n = "new.json""#.to_string())];
        assert_eq!(
            wrong(&places, &sources),
            [
                "core/A.kt names new.json, and stores.txt does not say what that is",
                "stores.txt:2: core/A.kt no longer names gone.json"
            ]
        );
    }

    #[test]
    fn a_store_said_to_be_read_names_its_proof_and_a_name_is_placed_once() {
        assert!(places("a | A | opened\n").is_err());
        assert!(places("a | A | none | x.rs :: y\n").is_err());
        assert!(places("a | A | none\n  A.kt : a.json\nb | B | none\n  A.kt : a.json\n").is_err());
        assert!(places("  A.kt : a.json\n").is_err());
        assert!(places("a | A | somewhere\n").is_err());
    }

    #[test]
    fn the_app_s_own_list_is_whole() {
        run(&["--check".to_string()]).unwrap_or_else(|why| panic!("{why}"));
    }
}
