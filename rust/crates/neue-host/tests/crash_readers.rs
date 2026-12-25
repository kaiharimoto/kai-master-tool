//! Everything that reads the crash journal, and what each makes of each kind of entry (IMPROVEMENTS 29).
//!
//! The memory guard's notes were once written into the journal as a new kind, and three readers counted each of them as a
//! crash: three notes after an update would have rolled it back. So a kind that is added fails here until its row says
//! what every reader makes of it, and a new reader fails here until it is on the list, with a column of its own.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::crash::crash_entry::{CAUGHT, GUARD, NATIVE, UNCLEAN, crash_journal};
use neue_core::crash::{CrashEntry, crash_pattern};
use neue_core::kotlin;
use neue_host::{crash, log};
use neue_profile::DataRoot;

/// What a reader makes of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum As {
    /// A crash, like any other.
    Crash,
    /// Nothing: it is as if the entry were not there.
    Nothing,
}

/// A kind this build has never heard of, as a newer one may have written: a crash until someone says it is not.
const UNKNOWN: &str = "a kind of a later build";

/// Each kind, and what every counting reader makes of it. A new kind gets a row, and thought for each of [`COUNTING`].
const KINDS: &[(&str, As)] = &[
    (CAUGHT, As::Crash),
    (UNCLEAN, As::Crash),
    (NATIVE, As::Crash),
    // The memory guard's word is not a crash.
    (GUARD, As::Nothing),
    (UNKNOWN, As::Crash),
];

/// Whether three entries of one kind, from three launches just now, are crashes to a reader.
type Counts = fn(&str) -> bool;

/// The readers that count crashes: where each is, and how it is asked. A new one gets a row.
const COUNTING: &[(&str, &str, Counts)] = &[
    ("neue-core/src/crash/crash_entry.rs", "crashes", |kind| !crash_journal::crashes(three(kind)).is_empty()),
    ("neue-core/src/crash/crash_pattern.rs", "patterns", |kind| {
        !crash_pattern::patterns(&three(kind), log::began).is_empty()
    }),
    ("neue-host/src/crash.rs", "crashes", |kind| !crash::crashes(&journal(kind).1).is_empty()),
    ("neue-host/src/crash.rs", "repeat", |kind| crash::repeat(&journal(kind).1, VERSION).is_some()),
    ("neue-host/src/crash.rs", "loop_trace", |kind| {
        let last = last_run(&three(kind)[2]);
        crash::loop_trace(&journal(kind).1, Some(&last)).is_some()
    }),
    // A launch that never closed owes an entry unless a crash of it is kept.
    ("neue-host/src/crash.rs", "at_launch", |kind| {
        let (_dir, root) = journal(kind);
        crash::at_launch(&root, Some(&last_run(&three(kind)[2])), VERSION, "Linux", &[]);
        crash::entries(&root).len() == 3
    }),
];

/// The readers that hand every entry on, or show it by its kind, and so count nothing.
const SHOWING: &[(&str, &str)] = &[
    ("neue-host/src/crash.rs", "entries"),
    // The Android log's line names the newest entry's kind.
    ("neue-android/src/crashes.rs", "journal_said"),
    // The restarts the memory guard itself made: its own kind and no other.
    ("neue-host/src/guard.rs", "new"),
    ("neue-operator/src/tools/records.rs", "entries"),
    // Claude's list shows every entry, and says the memory guard's apart from the crashes.
    ("neue-operator/src/tools/records.rs", "crash_list"),
    // Whether a file of a data folder reads.
    ("neue-store/src/files.rs", "lines"),
];

/// The readers that count what `crash_journal::crashes` leaves of the entries, by whose row above they are held.
const LEFT: &[(&str, &str)] = &[
    ("neue-app/src/versions.rs", "puts_back"),
    ("neue-core/src/operator/operator_digest.rs", "health"),
    ("neue-operator/src/center.rs", "tell_launch"),
    ("neue-operator/src/tools/records.rs", "digest"),
    ("neue-operator/src/tools/records.rs", "measures"),
];

const VERSION: &str = "1.2.18";
const MINUTE: i64 = 60_000;

/// Three launches of the last three hours, each ended a second after it began, by an entry of this kind.
fn three(kind: &str) -> Vec<CrashEntry> {
    // Read once: asked twice, a launch must have the same start.
    static NOW: LazyLock<i64> = LazyLock::new(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("a time").as_secs();
        i64::try_from(now).expect("a time") * 1_000
    });
    let now = *NOW;
    let entry = |i: i64| {
        let began = now - (3 - i) * 60 * MINUTE;
        CrashEntry {
            kind: kind.to_string(),
            at: began + 1_000,
            version: VERSION.to_string(),
            session: stamp(began),
            headline: "it ended".to_string(),
            id: "one".to_string(),
            ..CrashEntry::default()
        }
    };
    (0..3).map(entry).collect()
}

/// `yyyy-MM-dd HH:mm:ss`, found by reading stamps back: the host keeps its own writer to itself.
fn stamp(ms: i64) -> String {
    let (day, rest) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000) / 1_000);
    let time = format!("{:02}:{:02}:{:02}", rest / 3_600, rest / 60 % 60, rest % 60);
    let days = (2020..2100).flat_map(|y| (1..=12).flat_map(move |m| (1..=31).map(move |d| (y, m, d))));
    let same =
        |(y, m, d): &(i32, i32, i32)| log::began(&format!("{y:04}-{m:02}-{d:02} 00:00:00")) == Some(day * 86_400_000);
    let (y, m, d) = days.into_iter().find(same).expect("a day of this century");
    format!("{y:04}-{m:02}-{d:02} {time}")
}

fn last_run(entry: &CrashEntry) -> crash_journal::LastRun {
    crash_journal::LastRun { session: entry.session.clone(), closed: false, lines: Vec::new() }
}

/// A folder whose journal holds [`three`].
fn journal(kind: &str) -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    for entry in &three(kind) {
        crash::write(&root, entry);
    }
    (dir, root)
}

#[test]
fn every_reader_makes_of_every_kind_what_its_row_says() {
    for (kind, expected) in KINDS {
        for (file, name, counts) in COUNTING {
            let made = if counts(kind) { As::Crash } else { As::Nothing };
            assert_eq!(made, *expected, "{file}'s {name} of an entry of the kind {kind:?}");
        }
    }
}

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn every_kind_there_is_has_a_row() {
    let text = fs::read_to_string(crates().join("neue-core/src/crash/crash_entry.rs")).expect("the kinds");
    // The kinds are the words declared outside any module of the file.
    let kinds: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("pub const ")?.split_once(": &str = \"")?.1.strip_suffix("\";"))
        .collect();
    let rows: Vec<&str> = KINDS.iter().map(|(kind, _)| *kind).filter(|k| *k != UNKNOWN).collect();
    assert_eq!(kinds, rows, "a kind of journal entry with no row in KINDS, or a row of no kind");
}

/// Every `.rs` under `dir`, but for tests and the parity lanes, which ask every function there is.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a folder") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if path.is_dir() {
            if !["tests", "target", "neue-lanes"].contains(&name.as_str()) {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Whether a line of code reads the journal's entries; `near` for a file that names the entry's type.
fn reads(line: &str, near: bool) -> bool {
    let whole = [
        "self::entries(",
        "self::crashes(",
        "crash::entries(",
        "crash::crashes(",
        "crash_journal::crashes(",
        "crash_journal::decode(",
    ];
    let bare = |call: &str| {
        line.match_indices(call).any(|(at, _)| {
            let before = &line[..at];
            !before.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | ':')) && !before.ends_with("fn ")
        })
    };
    let handed = ["&[CrashEntry]", "Vec<CrashEntry>)"].iter().any(|t| line.contains(t));
    whole.iter().any(|call| line.contains(call))
        || line.contains("crash_pattern::patterns(")
        || near && (bare("entries(") || bare("crashes("))
        || line.contains("fn ") && handed
}

/// The functions of `text` that read the journal's entries.
fn readers(text: &str) -> Vec<String> {
    let text = text.split("\nmod tests {").next().unwrap_or_default();
    let near = text.contains("CrashEntry");
    let mut out: Vec<String> = Vec::new();
    let mut inside = String::new();
    for line in text.lines().filter(|l| !kotlin::trim_start(l).starts_with("//")) {
        if let Some((before, after)) = line.split_once("fn ")
            && (kotlin::is_blank(before) || kotlin::trim_start(before).starts_with("pub"))
        {
            inside = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        }
        if reads(line, near) && !out.contains(&inside) {
            out.push(inside.clone());
        }
    }
    out
}

#[test]
fn every_reader_there_is_is_on_the_list() {
    let mut files = Vec::new();
    sources(&crates(), &mut files);
    let mut found: Vec<(String, String)> = Vec::new();
    for path in files {
        let text = fs::read_to_string(&path).expect("a source");
        let below = path.strip_prefix(crates()).expect("below the crates");
        let name = below.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        found.extend(readers(&text.replace("\r\n", "\n")).into_iter().map(|r| (name.clone(), r)));
    }
    let mut listed: Vec<(String, String)> = COUNTING
        .iter()
        .map(|(file, name, _)| (*file, *name))
        .chain(SHOWING.iter().chain(LEFT).copied())
        .map(|(file, name)| (file.to_string(), name.to_string()))
        .collect();
    found.sort();
    listed.sort();
    assert_eq!(
        found, listed,
        "a reader of the crash journal in none of COUNTING, LEFT and SHOWING, or one that is gone"
    );
}

/// Each of [`LEFT`] reads the entries through `crashes` alone.
#[test]
fn what_counts_what_is_left_asks_for_nothing_else() {
    for (file, name) in LEFT {
        let text = fs::read_to_string(crates().join(file)).expect("a source");
        let from = text
            .lines()
            .position(|line| line.contains(&format!("fn {name}(")))
            .unwrap_or_else(|| panic!("{file} has no {name}"));
        let deep = text.lines().nth(from).map_or(0, |line| line.len() - kotlin::trim_start(line).len());
        let ends = format!("{}}}", " ".repeat(deep));
        let body = text.lines().skip(from).take_while(|line| *line != ends).collect::<Vec<_>>().join("\n");
        let all = body.matches("entries(&").count() + body.matches("crash::entries(").count();
        let wrapped = body.matches("crashes(Self::entries(&").count();
        assert!(body.contains("crashes(") && all == wrapped, "{file}'s {name}:\n{body}");
    }
}

#[test]
fn the_scan_finds_a_reader_however_it_asks() {
    let one = |body: &str| readers(&format!("use neue_core::crash::CrashEntry;\n{body}"));
    assert_eq!(one("pub fn a(root: &DataRoot) {\n    let all = entries(root);\n}"), ["a"]);
    assert_eq!(one("fn b(all: &[CrashEntry]) -> usize {\n    all.len()\n}"), ["b"]);
    assert_eq!(readers("fn c() {\n    for e in neue_host::crash::crashes(&root) {}\n}"), ["c"]);
    assert!(one("fn d(o: &Object) {\n    o.entries();\n    // entries(root)\n}").is_empty());
    assert!(one("fn e() {}\nmod tests {\n    fn f() { entries(root); }\n}").is_empty());
}
