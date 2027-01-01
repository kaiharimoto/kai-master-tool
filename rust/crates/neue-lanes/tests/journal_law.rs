//! What each reader of a journal does with each kind of its entries (`docs/IMPROVEMENTS.md`, 29).
//!
//! The memory guard once wrote its notes into the crash journal as a kind of their own, and three readers counted every entry as a
//! crash: three notes after an update would have put the version before back. So a new kind is told to every reader here before
//! anything writes it, and a new reader says what it does with each kind there is.
//!
//! Of the crash journal every function that takes its entries has a line, for each of them counted once. Of the three others, which
//! are read all over, those that sort every kind: a `match` on it, or all but some. One that looks for a single kind passes by a new
//! one by itself.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use neue_core::crash::CrashEntry;
use neue_core::crash::crash_entry::{self, crash_journal};
use neue_core::kotlin;

#[path = "../../../shipped.rs"]
mod shipped;

/// A journal: where its kinds are declared, as constants, and those of the constants there that are no kind.
struct Journal {
    name: &'static str,
    declared: &'static str,
    /// The module of the file that holds nothing else, where there is one.
    inside: Option<&'static str>,
    apart: &'static [&'static str],
    /// How another file names one: `crew_log::SPENT`.
    module: &'static str,
    /// Lists of kinds in other files that hold every one.
    whole: &'static [(&'static str, &'static str)],
    readers: &'static [Reader],
}

/// A reader: the function, the kinds it names, and what it does with the others, each of them told.
struct Reader {
    file: &'static str,
    function: &'static str,
    names: &'static [&'static str],
    rest: &'static [&'static str],
    how: &'static str,
}

const fn reader(
    file: &'static str,
    function: &'static str,
    names: &'static [&'static str],
    rest: &'static [&'static str],
    how: &'static str,
) -> Reader {
    Reader { file, function, names, rest, how }
}

/// What counts crashes, and so asks for them and not for the entries.
const COUNT: [(&str, &str); 9] = [
    ("neue-host/src/guard.rs", "restarted"),
    ("neue-host/src/crash.rs", "crashes"),
    ("neue-host/src/crash.rs", "at_launch"),
    ("neue-host/src/crash.rs", "loop_trace"),
    ("neue-app/src/versions.rs", "puts_back"),
    ("neue-core/src/operator/operator_digest.rs", "health"),
    ("neue-operator/src/center.rs", "tell_launch"),
    ("neue-operator/src/tools/records.rs", "digest"),
    ("neue-operator/src/tools/records.rs", "measures"),
];
/// The crash journal's kinds that are a crash. What counts crashes asks `crash_journal::crashes`, which lets these through.
const A_CRASH: [&str; 3] = [crash_entry::CAUGHT, crash_entry::UNCLEAN, crash_entry::NATIVE];

const CRASHES: Journal = Journal {
    name: "the crash journal",
    declared: "neue-core/src/crash/crash_entry.rs",
    inside: None,
    apart: &["OURS", "FOLDER"],
    module: "crash_entry",
    whole: &[],
    readers: &[
        reader(
            "neue-core/src/crash/crash_entry.rs",
            "crashes",
            &["GUARD"],
            &["CAUGHT", "UNCLEAN", "NATIVE"],
            "the guard's word is no crash and is left out; the others are crashes",
        ),
        reader(
            "neue-core/src/crash/crash_again.rs",
            "again",
            &["GUARD"],
            &["CAUGHT", "UNCLEAN", "NATIVE"],
            "crashes alone are counted as coming back; never the guard's word",
        ),
        reader(
            "neue-operator/src/tools/records.rs",
            "pattern",
            &["GUARD"],
            &["CAUGHT", "UNCLEAN", "NATIVE"],
            "how often a crash came: the guard's word is none",
        ),
        reader(
            "neue-core/src/crash/crash_again.rs",
            "side_by_side",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "shows the entries of one kind of crash it is handed, as they are",
        ),
        reader(
            "neue-host/src/crash.rs",
            "again",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "as the core's `again`",
        ),
        reader(
            "neue-core/src/operator/operator_digest.rs",
            "of",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "begins with the crashes of its window, by `crashes`",
        ),
        reader(
            "neue-core/src/operator/operator_digest.rs",
            "crashes",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "the core's `crashes`, of its window",
        ),
        reader(
            "neue-host/src/crash.rs",
            "crashes",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "as the core's `crashes`",
        ),
        reader(
            "neue-host/src/crash.rs",
            "entries",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "reads them all: whoever asks for it has a line here",
        ),
        reader(
            "neue-host/src/crash.rs",
            "prune",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "asks when each was, whatever it is: the oldest go",
        ),
        reader(
            "neue-host/src/crash.rs",
            "at_launch",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "a run any crash was kept for owes no unclean end; the guard's word does not answer for one",
        ),
        reader(
            "neue-host/src/crash.rs",
            "loop_trace",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "two runs that crashed at start, whatever way; never the guard's",
        ),
        reader(
            "neue-host/src/guard.rs",
            "restarted",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "when the last crash was, by which a deck's copy is as it was left or older, by `crashes`",
        ),
        reader(
            "neue-host/src/guard.rs",
            "new",
            &["GUARD"],
            &["CAUGHT", "UNCLEAN", "NATIVE"],
            "its own restarts, so that it does not begin the app again and again; no other",
        ),
        reader(
            "neue-app/src/versions.rs",
            "puts_back",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "crashes alone put the version before back; never the guard's",
        ),
        reader(
            "neue-android/src/crashes.rs",
            "journal_said",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "says how many entries there are and the newest's kind, and calls none a crash",
        ),
        reader(
            "neue-core/src/operator/operator_digest.rs",
            "health",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "crashes alone, a count a kind",
        ),
        reader(
            "neue-operator/src/center.rs",
            "tell_launch",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "crashes alone are told to Claude's inbox as one",
        ),
        reader(
            "neue-operator/src/tools/records.rs",
            "entries",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "reads them all: whoever asks for it has a line here",
        ),
        reader(
            "neue-operator/src/tools/records.rs",
            "digest",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "crashes alone",
        ),
        reader(
            "neue-operator/src/tools/records.rs",
            "measures",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "crashes alone, to a launch of each release",
        ),
        reader(
            "neue-operator/src/tools/records.rs",
            "crashes",
            &[],
            &["CAUGHT", "UNCLEAN", "NATIVE", "GUARD"],
            "shows them all, each with its kind",
        ),
        reader(
            "neue-operator/src/tools/records.rs",
            "crash_list",
            &["GUARD"],
            &["CAUGHT", "UNCLEAN", "NATIVE"],
            "a line a fingerprint for them all; the guard's are counted apart from the crashes",
        ),
    ],
};

const CREWS: Journal = Journal {
    name: "a crew's log",
    declared: "neue-core/src/ai/crew/crew_log.rs",
    inside: None,
    apart: &[
        "ROOT",
        "PERSON",
        "SUPERVISOR",
        "ASKED",
        "GOING_ON",
        "STOPPED",
        "CLOSED",
        "OVER",
        "DONE",
        "FAILED",
        "CANCELLED",
        "FOLDER",
    ],
    module: "crew_log",
    // A log with a kind that is not in it is never cleared.
    whole: &[("neue-core/src/ai/crew/crew_clearing.rs", "KINDS")],
    readers: &[
        reader(
            "neue-core/src/ai/crew/crew_clock.rs",
            "last_alive",
            &["RESUMED"],
            &[
                "SPAWNED",
                "SPENT",
                "PROFILE",
                "BUDGET",
                "ANSWERED",
                "STARTED",
                "PROGRESS",
                "NOTE",
                "REPORT",
                "ENDED",
                "CLAIMED",
                "CONFLICT",
                "RELEASED",
                "PART",
                "ALIVE",
                "TRANSCRIPT_FULL",
                "ROOT_BUSY",
                "ROOT_IDLE",
                "ROOT_WAITING",
                "ROOT_WOKE",
                "WAITING",
            ],
            "a sign of life, unless it closes what an app that ended left open; one taken up again is none",
        ),
        reader(
            "neue-core/src/ai/crew/crew_fold.rs",
            "fold",
            &["SPAWNED", "SPENT", "PROFILE", "BUDGET", "ANSWERED"],
            &[
                "STARTED",
                "PROGRESS",
                "NOTE",
                "REPORT",
                "ENDED",
                "CLAIMED",
                "CONFLICT",
                "RELEASED",
                "RESUMED",
                "PART",
                "ALIVE",
                "TRANSCRIPT_FULL",
                "ROOT_BUSY",
                "ROOT_IDLE",
                "ROOT_WAITING",
                "ROOT_WOKE",
                "WAITING",
            ],
            "nothing for the crew; a task's go on to `told`",
        ),
        reader(
            "neue-core/src/ai/crew/crew_fold.rs",
            "told",
            &[
                "STARTED",
                "PROGRESS",
                "SPENT",
                "REPORT",
                "ENDED",
                "CLAIMED",
                "CONFLICT",
                "RESUMED",
                "PART",
                "TRANSCRIPT_FULL",
                "WAITING",
                "ANSWERED",
            ],
            &[
                "SPAWNED",
                "NOTE",
                "RELEASED",
                "PROFILE",
                "BUDGET",
                "ALIVE",
                "ROOT_BUSY",
                "ROOT_IDLE",
                "ROOT_WAITING",
                "ROOT_WOKE",
            ],
            "changes nothing of the task",
        ),
        reader(
            "neue-core/src/ai/crew/crew_clock.rs",
            "counted",
            &[
                "STARTED",
                "ENDED",
                "BUDGET",
                "RESUMED",
                "ROOT_BUSY",
                "ROOT_IDLE",
                "ROOT_WAITING",
                "ROOT_WOKE",
                "WAITING",
                "ANSWERED",
            ],
            &[
                "SPAWNED",
                "PROGRESS",
                "NOTE",
                "SPENT",
                "REPORT",
                "CLAIMED",
                "CONFLICT",
                "RELEASED",
                "PROFILE",
                "PART",
                "ALIVE",
                "TRANSCRIPT_FULL",
            ],
            "begins and ends no work, and is a sign that the app was there",
        ),
        reader(
            "neue-ai/src/crews/running.rs",
            "written",
            &["SPAWNED", "ENDED", "RESUMED"],
            &[
                "STARTED",
                "PROGRESS",
                "NOTE",
                "SPENT",
                "REPORT",
                "CLAIMED",
                "CONFLICT",
                "RELEASED",
                "PROFILE",
                "BUDGET",
                "PART",
                "ALIVE",
                "TRANSCRIPT_FULL",
                "ROOT_BUSY",
                "ROOT_IDLE",
                "ROOT_WAITING",
                "ROOT_WOKE",
                "WAITING",
                "ANSWERED",
            ],
            "written to the file as every one is; who holds claims stays as it was",
        ),
    ],
};

const INBOX: Journal = Journal {
    name: "Claude's inbox",
    declared: "neue-core/src/operator/operator_inbox.rs",
    inside: None,
    apart: &["TURN_WORDS", "AI_FROM", "FILE", "AI_FILE", "READERS", "READER"],
    module: "operator_inbox",
    whole: &[],
    readers: &[reader(
        "neue-core/src/operator/operator_lock.rs",
        "holds",
        &["AI_TURN", "AI_TURN_END"],
        &[
            "CREW_ENDED",
            "TASK_ENDED",
            "QUESTION",
            "CRASH",
            "UPDATE",
            "NOTICE",
            "CAMPAIGN",
            "GOAL",
            "AI_DONE",
            "AI_STUCK",
            "AI_DECISION",
            "AI_DISAGREE",
            "AI_FINDING",
            "AI_REPLY",
        ],
        "Ai's hold until they are read; the app's own hold nothing, by who they are from",
    )],
};

const CAMPAIGNS: Journal = Journal {
    name: "a campaign's log",
    declared: "neue-core/src/ai/swarm/campaign_log.rs",
    inside: Some("kinds"),
    apart: &[],
    module: "kinds",
    whole: &[],
    readers: &[
        reader(
            "neue-core/src/ai/swarm/campaign_log.rs",
            "fold",
            &[
                "CYCLE_BEGAN",
                "UNIT_QUEUED",
                "UNIT_BEGAN",
                "UNIT_ENDED",
                "REQUEUED",
                "HANDOVER",
                "PAUSED",
                "RESUMED",
                "STOPPED",
                "SPENT",
                "WARNED",
            ],
            &[
                "MADE",
                "BOARD",
                "PARTS",
                "PLANNED",
                "ADMITTED",
                "REFUSED",
                "GATE_DECLARED",
                "GATE_VERDICT",
                "EXAM_SAT",
                "STEER",
                "RATED",
                "FAILED",
                "SPOT",
                "REVIEW_WAITS",
                "REVIEW_OVER",
                "RESTS",
                "WAKES",
            ],
            "changes nothing of the campaign's state: each has its own reader",
        ),
        reader(
            "neue-ai/src/swarm/campaigns.rs",
            "append",
            &["PAUSED", "RESUMED", "STOPPED"],
            &[
                "CYCLE_BEGAN",
                "UNIT_QUEUED",
                "UNIT_BEGAN",
                "UNIT_ENDED",
                "REQUEUED",
                "HANDOVER",
                "SPENT",
                "WARNED",
                "BOARD",
                "PARTS",
                "PLANNED",
                "ADMITTED",
                "REFUSED",
                "GATE_DECLARED",
                "GATE_VERDICT",
                "EXAM_SAT",
                "RATED",
                "FAILED",
                "SPOT",
                "REVIEW_WAITS",
                "REVIEW_OVER",
                "RESTS",
                "WAKES",
                "MADE",
                "STEER",
            ],
            "written as they are; only a pause and a stop are told of besides",
        ),
        reader(
            "neue-core/src/operator/campaign_seat.rs",
            "decisions",
            &["MADE", "PAUSED", "RESUMED", "STOPPED", "STEER"],
            &[
                "CYCLE_BEGAN",
                "UNIT_QUEUED",
                "UNIT_BEGAN",
                "UNIT_ENDED",
                "REQUEUED",
                "HANDOVER",
                "SPENT",
                "WARNED",
                "BOARD",
                "PARTS",
                "PLANNED",
                "ADMITTED",
                "REFUSED",
                "GATE_DECLARED",
                "GATE_VERDICT",
                "EXAM_SAT",
                "RATED",
                "FAILED",
                "SPOT",
                "REVIEW_WAITS",
                "REVIEW_OVER",
                "RESTS",
                "WAKES",
            ],
            "no decision of the person's or of Claude's, but what the campaign did",
        ),
    ],
};

const JOURNALS: [&Journal; 4] = [&CRASHES, &CREWS, &INBOX, &CAMPAIGNS];

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if !path.file_name().is_some_and(|n| n.to_string_lossy().ends_with("tests")) {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs")
            && !path.file_stem().is_some_and(|n| n.to_string_lossy().ends_with("tests"))
        {
            out.push(path);
        }
    }
}

/// What ships of every crate, by its path from `crates/`: this one and the workshop's do not.
fn shipped() -> Vec<(String, String)> {
    let crates = crates();
    let mut out = Vec::new();
    for entry in fs::read_dir(&crates).expect("the crates").flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        if name == "neue-lanes" || name == "xtask" || !path.join("src").is_dir() {
            continue;
        }
        let mut files = Vec::new();
        sources(&path.join("src"), &mut files);
        for file in files {
            let of = file.strip_prefix(&crates).expect("inside").to_string_lossy().replace('\\', "/");
            let text = fs::read_to_string(&file).expect("a source").replace("\r\n", "\n");
            out.push((of, shipped::own(&text)));
        }
    }
    assert!(out.len() > 500, "{} files", out.len());
    out
}

fn letter(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `word` stands in `text` by itself, `before` it.
fn has(text: &str, before: &str, word: &str) -> bool {
    let whole = format!("{before}{word}");
    text.match_indices(&whole).any(|(at, _)| {
        let ends = !text[at + whole.len()..].starts_with(letter);
        let begins =
            before.starts_with('.') || !text[..at].ends_with(|c: char| letter(c) || (before.is_empty() && c == ':'));
        ends && begins
    })
}

/// Each function of a source with its lines, less their remarks.
fn functions(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let code = kotlin::trim_start(line);
        let indent = &line[..line.len() - code.len()];
        let Some((head, after)) = code.split_once("fn ") else { continue };
        if !head.split_whitespace().all(|w| w.starts_with("pub") || ["const", "async", "crate)"].contains(&w)) {
            continue;
        }
        let name: String = after.chars().take_while(|c| letter(*c)).collect();
        let Some(opens) = lines[at..].iter().position(|l| l.ends_with(['{', '}', ';'])) else { continue };
        let opens = at + opens;
        if name.is_empty() || lines[opens].ends_with(';') {
            continue;
        }
        let shuts = format!("{indent}}}");
        let ends = if lines[opens].ends_with('}') {
            opens
        } else {
            opens + lines[opens..].iter().position(|l| *l == shuts).unwrap_or(0)
        };
        let body: Vec<&str> =
            lines[at..=ends].iter().filter(|l| !kotlin::trim_start(l).starts_with("//")).copied().collect();
        out.push((name, body.join("\n")));
    }
    out
}

/// The kinds a journal declares: its file's words, less those that are none.
fn kinds(journal: &Journal, text: &str) -> BTreeSet<String> {
    let text = journal.inside.map_or(text, |module| {
        let (_, after) = text.split_once(&format!("pub mod {module} {{\n")).expect("the kinds' module");
        after.split_once("\n}\n").expect("its end").0
    });
    let mut out: BTreeSet<String> = text
        .lines()
        .filter_map(|l| kotlin::trim_start(l).strip_prefix("pub const ")?.split_once(": &str ="))
        .map(|(name, _)| name.to_string())
        .collect();
    for apart in journal.apart {
        assert!(out.remove(*apart), "{} is declared no more in {}", apart, journal.declared);
    }
    out
}

/// The kinds a function names: as another file does, or by themselves where the file brings them in or declares them.
fn named(journal: &Journal, file: &str, text: &str, body: &str, kinds: &BTreeSet<String>) -> BTreeSet<String> {
    let through = format!("{}::", journal.module);
    let brought: String = text
        .match_indices(&through)
        .filter_map(|(at, _)| {
            let after = &text[at + through.len()..];
            let group = after.strip_prefix('{').and_then(|g| g.split_once('}')).map(|(g, _)| g);
            group.or_else(|| after.split_once(';').map(|(one, _)| one).filter(|one| one.chars().all(letter)))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let bare = |kind: &str| file == journal.declared || has(&brought, "", kind);
    // What it writes is not what it reads.
    let body = &body.lines().filter(|l| !kotlin::trim_start(l).starts_with("kind: ")).collect::<Vec<_>>().join("\n");
    kinds.iter().filter(|k| has(body, &through, k) || (bare(k) && has(body, "", k))).cloned().collect()
}

/// Whether a function takes the crash journal's entries: every way there is to them, in a file that knows of the journal.
fn takes_crashes(text: &str, body: &str) -> bool {
    let knows = ["CrashEntry", "crash_journal", "crash::"].iter().any(|w| text.contains(w));
    let asks = |word: &str| {
        body.match_indices(word).any(|(at, _)| {
            let before = &body[..at];
            !before.ends_with(letter) && !before.ends_with('.')
        })
    };
    knows
        && (["Vec<CrashEntry>", "[CrashEntry]", "[&CrashEntry]", "crash_journal::decode("]
            .iter()
            .any(|w| body.contains(w))
            || asks("crashes(")
            || asks("entries("))
}

/// Whether a function sorts every kind of an entry: by a `match`, or by all but some.
fn sorts(body: &str, module: &str, named: &BTreeSet<String>) -> bool {
    let arm = |kind: &String| [" =>", " |", " if "].iter().any(|after| body.contains(&format!("{kind}{after}")));
    // `is_none_or` asks whether the one entry it found is of a kind.
    let all: String = body.lines().filter(|l| !l.contains(".is_none_or(")).collect::<Vec<_>>().join("\n");
    let but = |kind: &String| ["", &format!("{module}::")].iter().any(|q| has(&all, &format!(".kind != {q}"), kind));
    body.contains(".kind.as_str()") && body.contains("match ") && named.iter().any(arm) || named.iter().any(but)
}

fn set(words: &[&str]) -> BTreeSet<String> {
    words.iter().map(ToString::to_string).collect()
}

#[test]
fn every_reader_of_a_journal_is_told_of_every_kind() {
    let shipped = shipped();
    let text = |file: &str| &shipped.iter().find(|(f, _)| f == file).unwrap_or_else(|| panic!("no {file}")).1;
    let every: Vec<_> = shipped.iter().map(|(file, text)| (file, text, functions(text))).collect();
    let mut wrong = Vec::new();
    for journal in JOURNALS {
        let kinds = kinds(journal, text(journal.declared));
        assert!(kinds.len() >= 4, "{}: {kinds:?}", journal.name);
        for (file, list) in journal.whole {
            let (_, after) = text(file).split_once(&format!("const {list}: ")).expect("the list");
            let list = after.split_once("];").expect("its end").0;
            for kind in kinds.iter().filter(|k| !has(list, &format!("{}::", journal.module), k)) {
                wrong.push(format!("{kind} of {} is not in the list of {file}", journal.name));
            }
        }
        for r in journal.readers {
            let at = format!("{} of {}", r.function, r.file);
            let file = text(r.file);
            let Some((_, body)) = functions(file).into_iter().find(|(name, _)| name == r.function) else {
                wrong.push(format!("{at} is there no more"));
                continue;
            };
            let (names, rest) = (set(r.names), set(r.rest));
            let reads = named(journal, r.file, file, &body, &kinds);
            if reads != names {
                wrong.push(format!("{at} names {reads:?}, and its line says {names:?}"));
            }
            for kind in &kinds {
                match (names.contains(kind), rest.contains(kind)) {
                    (false, false) => wrong.push(format!(
                        "{at} has not been told what to do with {kind} of {}. As it stands: {}. Say so in its line, or mend it",
                        journal.name, r.how
                    )),
                    (true, true) => wrong.push(format!("{at} has {kind} twice")),
                    _ => {}
                }
            }
            for gone in names.union(&rest).filter(|k| !kinds.contains(*k)) {
                wrong.push(format!("{gone}, in the line of {at}, is no kind of {}", journal.name));
            }
        }
        for (file, text, functions) in &every {
            for (function, body) in functions {
                let reads = if std::ptr::eq(journal, JOURNALS[0]) {
                    takes_crashes(text, body)
                } else {
                    body.contains(".kind") && sorts(body, journal.module, &named(journal, file, text, body, &kinds))
                };
                if reads && !journal.readers.iter().any(|r| r.file == *file && r.function == *function) {
                    wrong.push(format!(
                        "{function} of {file} reads {}: say in a line here what it does with each kind",
                        journal.name
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn what_counts_crashes_asks_for_crashes() {
    let shipped = shipped();
    for (file, function) in COUNT {
        assert!(CRASHES.readers.iter().any(|r| (r.file, r.function) == (file, function)), "{function} has a line");
        let (_, text) = shipped.iter().find(|(f, _)| f == file).expect("the source");
        let (_, body) = functions(text).into_iter().find(|(name, _)| name == function).expect("the function");
        let (_, inside) = body.split_once('{').expect("its body");
        assert!(inside.contains("crashes("), "{function} of {file} counts every entry");
    }
}

#[test]
fn only_a_crash_is_counted_as_one() {
    let shipped = shipped();
    let (_, text) = shipped.iter().find(|(f, _)| f == CRASHES.declared).expect("the journal's source");
    let values: Vec<&str> = kinds(&CRASHES, text)
        .iter()
        .map(|kind| {
            let (_, after) = text.split_once(&format!("pub const {kind}: &str = \"")).expect("its word");
            after.split_once('"').expect("its end").0
        })
        .collect();
    let entries = values.iter().map(|k| CrashEntry { kind: (*k).to_string(), ..CrashEntry::default() }).collect();
    let mut let_through: Vec<String> = crash_journal::crashes(entries).into_iter().map(|e| e.kind).collect();
    let_through.sort();
    let mut crashes = A_CRASH.map(String::from).to_vec();
    crashes.sort();
    assert_eq!(let_through, crashes, "a new kind is a crash only if it is put in A_CRASH here");
    // And nothing writes a kind that is not declared.
    for (file, text) in &shipped {
        for (function, body) in functions(text).into_iter().filter(|(_, b)| b.contains("CrashEntry {")) {
            assert!(!body.contains("kind: \""), "{function} of {file} writes a kind that is not declared");
        }
    }
}
