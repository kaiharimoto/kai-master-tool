//! The crash journal written (`:neue`'s `platform/CrashJournalWriter.kt`, `K.md` §3½): `<data>/crashes/<stamp>.json`, the
//! newest [`crash_journal::KEEP`], through the preview's own folder. `:neue` is out of the parity exporter's reach, so
//! this is held by its tests, which transcribe `CrashJournalWriterTest`'s, and by the Kotlin lines it was read from,
//! pinned in `neue-lanes/tests/crash_pins.rs`.
//!
//! **Safe from a crash's handler.** Nothing here throws or panics on what it reads, and nothing waits but the bounded
//! [`CrashScene`]: a scene that hangs or panics costs the entry its scene, never the entry.
//!
//! An entry's name is the person's own time, as Kotlin's is. Where it is not Kotlin's: a name says no order, since for some
//! months it was UTC's, so a full journal lets go of what is oldest by its entries' own moments; and a report's place is a
//! [`ReportPlace`] the caller hands in, never a path, since a file outside the preview's folder is never opened through the
//! wall.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use neue_core::crash::CrashEntry;
use neue_core::crash::crash_again;
use neue_core::crash::crash_entry::{self, crash_fingerprint, crash_journal};
use neue_core::files::key_scrub;
use neue_core::kotlin;
use neue_core::operator::unattended;
use neue_pages::menus::Ask;
use neue_pages::shell::Note;
use neue_profile::DataRoot;

use crate::guard;
use crate::log::{Stamps, Zone};
use crate::{crash_report, log};

/// What the app was in the middle of, for a crash's entry (`CrashScene`): the page in view and what ran. A crash's
/// handler asks it on a thread of its own and waits at most [`CrashScene::WAIT`].
#[derive(Clone)]
pub struct CrashScene {
    /// The page in view.
    pub page: Arc<dyn Fn() -> String + Send + Sync>,
    /// What ran.
    pub running: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
}

impl Default for CrashScene {
    fn default() -> Self {
        Self { page: Arc::new(String::new), running: Arc::new(Vec::new) }
    }
}

/// The name of the thread a scene is read on: a panic there is the scene's, never a crash of the app's.
pub const SCENE_THREAD: &str = "the crash's scene";

impl CrashScene {
    /// `WAIT_MS`.
    pub const WAIT: Duration = Duration::from_millis(500);

    /// The page and what ran, read with a bound; empty where they could not be.
    pub fn read(&self) -> (String, Vec<String>) {
        let (sender, receiver) = mpsc::channel();
        let scene = self.clone();
        let spawned = thread::Builder::new().name(SCENE_THREAD.to_string()).spawn(move || {
            let page = catch_unwind(AssertUnwindSafe(|| (scene.page)())).unwrap_or_default();
            let running = catch_unwind(AssertUnwindSafe(|| (scene.running)())).unwrap_or_default();
            let _ = sender.send((page, running));
        });
        if spawned.is_err() {
            return (String::new(), Vec::new());
        }
        receiver.recv_timeout(Self::WAIT).unwrap_or_default()
    }
}

/// The app as an entry names it, and the person's clock.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    /// The app's version.
    pub version: &'a str,
    /// The app and the machine in a line.
    pub system: &'a str,
    /// How far the person's clock is ahead of UTC.
    pub zone: Zone,
}

/// A crash the app caught: what Kotlin reads off a `Throwable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caught {
    /// The whole trace, as `Throwable.stackTraceToString()` writes it.
    pub trace: String,
    /// The exception's class and message.
    pub headline: String,
    /// The thread it was thrown on.
    pub thread: String,
}

/// A place a runtime leaves its native reports in: the names there, a report's words and when it was written, and
/// taking one away once it is kept.
pub trait ReportPlace {
    /// The files there.
    fn names(&self) -> Vec<String>;
    /// A file's words, if it reads.
    fn read(&self, name: &str) -> Option<String>;
    /// When a file was last written, in epoch milliseconds.
    fn modified(&self, name: &str) -> i64;
    /// Takes a file away.
    fn remove(&self, name: &str);
}

/// Only reports of this app: the runtime's report names the command it ran (`APP_MARK`).
const APP_MARK: &str = "kaiharimoto";

/// The most of a native report an entry keeps (`TRACE_CAP`), in UTF-16 units.
const TRACE_CAP: usize = 60_000;

/// The most of a headline an entry keeps, in UTF-16 units.
const HEADLINE_CAP: usize = 500;

/// Now, in epoch milliseconds.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// The first `n` UTF-16 units of `text` (`take(n)`), half of a pair written as `?`.
fn take_units(text: &str, n: usize) -> String {
    char::decode_utf16(text.encode_utf16().take(n)).map(|c| c.unwrap_or('?')).collect()
}

/// `caught(data, error, version, system, session, log)`: a crash the app caught kept, with the scene and the log's
/// last [`crash_journal::LOG_LINES`] lines. Never fails: a crash that cannot be kept is not kept.
pub fn caught(root: &DataRoot, error: &Caught, here: Here<'_>, session: &str, log: &[String], scene: &CrashScene) {
    let trace = key_scrub::scrub(&error.trace);
    let Ok(print) = crash_fingerprint::of_trace(&trace) else { return };
    let (page, running) = scene.read();
    let entry = CrashEntry {
        kind: crash_entry::CAUGHT.to_string(),
        at: now(),
        version: here.version.to_string(),
        system: here.system.to_string(),
        session: session.to_string(),
        thread: error.thread.clone(),
        headline: take_units(&key_scrub::scrub(&error.headline), HEADLINE_CAP),
        trace,
        fingerprint: print.key,
        id: print.id,
        page,
        running,
        log: log.iter().skip(log.len().saturating_sub(crash_journal::LOG_LINES)).cloned().collect(),
        report: String::new(),
    };
    write(root, &entry, here.zone);
}

/// `atLaunch(data, last, version, system, places)`: an [`crash_entry::UNCLEAN`] entry for a last run that never said
/// "closed" and that no entry covers; the native reports left in `places` adopted, their environment taken out; the
/// journal cut to its newest.
pub fn at_launch(root: &DataRoot, last: Option<&crash_journal::LastRun>, here: Here<'_>, places: &[&dyn ReportPlace]) {
    let sessions: Vec<String> = crashes(root).into_iter().map(|e| e.session).collect();
    if let Some(last) = last
        && crash_journal::owes_unclean(Some(last), &sessions)
    {
        let print = crash_fingerprint::unclean();
        let version = version_of(&last.lines).unwrap_or_else(|| here.version.to_string());
        write(
            root,
            &CrashEntry {
                kind: crash_entry::UNCLEAN.to_string(),
                at: now(),
                system: here.system.to_string(),
                session: last.session.clone(),
                headline: format!(
                    "The launch of {} ended without \"closed\": the system ended it, or it crashed in native code.",
                    Stamps::of_run(last.lines.first().map_or("", String::as_str), here.zone).here(&last.session)
                ),
                fingerprint: print.key,
                id: print.id,
                log: last.lines.clone(),
                version,
                ..CrashEntry::default()
            },
            here.zone,
        );
    }
    adopt_reports(root, places, last.map_or("", |l| l.session.as_str()), here);
    prune(root);
}

/// `hs_err_pid*.log` in `places` not adopted already, moved into the journal with an entry.
#[allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin's `endsWith(".log")`: case for case.
fn adopt_reports(root: &DataRoot, places: &[&dyn ReportPlace], session: &str, here: Here<'_>) {
    let known: Vec<String> = names(root).into_iter().filter(|n| n.starts_with("hs_err")).collect();
    for place in places {
        for name in place.names() {
            if !(name.starts_with("hs_err_pid") && name.ends_with(".log")) || known.contains(&name) {
                continue;
            }
            let Some(text) = place.read(&name) else { continue };
            if !text.contains(APP_MARK) {
                continue;
            }
            let clean = scrub(&text);
            if root.create_dir(crash_journal::FOLDER).is_err()
                || root.write(&format!("{}/{name}", crash_journal::FOLDER), clean.as_bytes()).is_err()
            {
                continue;
            }
            place.remove(&name);
            let print = crash_fingerprint::of_native(&clean);
            write(
                root,
                &CrashEntry {
                    kind: crash_entry::NATIVE.to_string(),
                    at: place.modified(&name),
                    version: here.version.to_string(),
                    system: here.system.to_string(),
                    session: session.to_string(),
                    headline: format!("The Java runtime crashed in native code: its report is crashes/{name}"),
                    trace: take_units(&clean, TRACE_CAP),
                    fingerprint: print.key,
                    id: print.id,
                    report: name,
                    ..CrashEntry::default()
                },
                here.zone,
            );
        }
    }
}

/// `crashes(data)`: the entries that are crashes; what counts crashes reads this, never [`entries`].
pub fn crashes(root: &DataRoot) -> Vec<CrashEntry> {
    crash_journal::crashes(entries(root))
}

/// The file a crash leaves for the next launch (`Platform.crashFile`), and what it is kept as once that has read it.
pub const CRASH_FILE: &str = "crash.txt";
/// The last crash's trace, kept (`last-crash.txt`).
pub const LAST_CRASH: &str = "last-crash.txt";

/// A crash as its file keeps it: what the app is in a line (`system`), then the trace, less what reads as a key.
pub fn kept(system: &str, trace: &str) -> String {
    format!("{system}\n\n{}", key_scrub::scrub(trace))
}

/// `Platform.writeCrash`: a crash's trace left for the next launch, under what the app is in a line (`system`).
pub fn leave(root: &DataRoot, system: &str, trace: &str) {
    let _ = root.write(CRASH_FILE, kept(system, trace).as_bytes());
}

/// What the person is told as the app starts after the run `last`, where its crash is one that keeps coming back ([`crash_again::again`]).
/// `zone` is how far a moment there is ahead of UTC.
pub fn again(root: &DataRoot, last: &crash_journal::LastRun, zone: Zone) -> Option<String> {
    let of = crash_again::again(&entries(root), &last.session)?;
    Some(format!(
        "Neue has closed by itself {} times since {}, the same way each time. Settings \u{203a} App & support \u{203a} Diagnostics & performance saves a file that can be sent.",
        of.times,
        // To the minute.
        log::stamp(of.since + zone(of.since)).get(..16).unwrap_or_default()
    ))
}

/// The trace the last launch left, if it crashed, kept under its other name from now on (`Main.kt`'s `previousCrash`).
pub fn previous(root: &DataRoot) -> Option<String> {
    let bytes = root.read(CRASH_FILE).ok()?;
    let _ = root.write(LAST_CRASH, &bytes);
    let _ = root.remove_file(CRASH_FILE);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// `crashLoopTrace()`: the newest crash's trace when the last two runs each crashed at start, else none: the window itself
/// is what crashes, so a note in it would never be drawn. `last` is the run before this one, as its log told it, and
/// `zone` the person's.
pub fn loop_trace(root: &DataRoot, last: Option<&crash_journal::LastRun>, zone: Zone) -> Option<String> {
    let entries = crashes(root);
    let runs: Vec<(i64, i64)> = entries.iter().filter_map(|e| Some((began(e, &e.session, zone)?, e.at))).collect();
    // The run before this one is known by its own entry, which was stamped with it; one that has none crashed at no start.
    let previous = last.and_then(|last| {
        let its = entries.iter().filter(|e| e.session == last.session).min_by_key(|e| e.at)?;
        began(its, &its.session, zone)
    });
    if !unattended::crash_loop(&runs, previous) {
        return None;
    }
    let newest = entries.into_iter().max_by_key(|e| e.at)?;
    Some(if kotlin::is_blank(&newest.trace) { newest.headline } else { newest.trace })
}

/// `crashNote(trace)`: the note a crash last time leaves, its headline said, with a report to copy. Kotlin copies the trace
/// itself; what is copied here is what somebody may be sent ([`crash_report`]), and the whole trace stays in its file.
pub fn note(trace: &str) -> Note {
    let mut words = kotlin::lines(trace).into_iter().map(kotlin::trim).filter(|line| !line.is_empty());
    let headline = words.nth(1).map_or_else(|| "an error".to_string(), |line| take_units(line, 160));
    let said = format!(
        "Neue closed after an error last time: {headline}. The trace is in last-crash.txt and the crash journal."
    );
    let report = crash_report::named(trace);
    Note::new(said).lasting(20_000).staying().with("Copy report", move |app| {
        app.asked.push(Ask::Copy { text: report.clone(), said: String::new() });
    })
}

/// The names in the journal's folder; none when it is not there.
fn names(root: &DataRoot) -> Vec<String> {
    root.list(crash_journal::FOLDER).unwrap_or_default()
}

/// `entries(data)`: every entry in the journal that reads.
pub fn entries(root: &DataRoot) -> Vec<CrashEntry> {
    names(root)
        .into_iter()
        .filter(|n| crash_journal::is_entry(n))
        .filter_map(|n| root.read(&format!("{}/{n}", crash_journal::FOLDER)).ok())
        .filter_map(|bytes| crash_journal::decode(&String::from_utf8_lossy(&bytes)))
        .collect()
}

/// The moment `stamp` was, which `entry` holds: its session, or what one of its log's lines begins with.
#[must_use]
pub fn began(entry: &CrashEntry, stamp: &str, zone: Zone) -> Option<i64> {
    Stamps::of_entry(entry, zone).moment(stamp, entry.at)
}

/// `write(data, e)`: an entry kept under a name of its own, and the journal cut to its newest. `zone` is the person's.
pub fn write(root: &DataRoot, entry: &CrashEntry, zone: Zone) {
    if root.create_dir(crash_journal::FOLDER).is_err() {
        return;
    }
    let taken = names(root);
    let name = crash_journal::name(&guard::stamps(now(), zone(now())).0, |n| taken.iter().any(|t| t == n));
    let _ = root.write(&format!("{}/{name}", crash_journal::FOLDER), crash_journal::encode(entry).as_bytes());
    prune(root);
}

/// The entries past the newest kept and the reports past theirs, taken away. Which entry is the oldest its own moment says: a name
/// was UTC's once, and a person's clock is set back.
fn prune(root: &DataRoot) {
    let path = |name: &str| format!("{}/{name}", crash_journal::FOLDER);
    let names = names(root);
    let (entries, reports): (Vec<String>, Vec<String>) =
        crash_journal::overflow(&names).into_iter().partition(|name| crash_journal::is_entry(name));
    let mut oldest: Vec<(i64, &String)> = Vec::new();
    if !entries.is_empty() {
        let at = |name: &String| {
            let kept = root.read(&path(name)).ok()?;
            Some(crash_journal::decode(&String::from_utf8_lossy(&kept))?.at)
        };
        oldest.extend(names.iter().filter(|name| crash_journal::is_entry(name)).map(|n| (at(n).unwrap_or(0), n)));
        oldest.sort();
    }
    for name in oldest.into_iter().take(entries.len()).map(|(_, name)| name).chain(&reports) {
        let _ = root.remove_file(&path(name));
    }
}

/// `versionOf(lines)`: the version a run's log names in its "started" line (`Neue Master Tool 1.2.16 · …`), as
/// `Neue Master Tool (\S+)` finds it: Java's `\S`, anything but its six spaces. The preview's own log has its own name.
pub(crate) fn version_of(lines: &[String]) -> Option<String> {
    version_named(lines.first()?)
}

/// The version that a "started" line names, or what it says of the app.
pub(crate) fn version_named(first: &str) -> Option<String> {
    version_after("Neue Master Tool ", first).or_else(|| version_after("Neue (Rust preview) ", first))
}

fn version_after(name: &str, first: &str) -> Option<String> {
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    let mut from = 0;
    while let Some(at) = first[from..].find(name) {
        let rest = &first[from + at + name.len()..];
        let word: String = rest.chars().take_while(|c| !space(*c)).collect();
        if !word.is_empty() {
            return Some(word);
        }
        from += at + 1;
    }
    None
}

/// `HsErr.scrub`: a native crash's report with its environment taken out, since keys live there.
#[must_use]
pub fn scrub(report: &str) -> String {
    let mut out = String::with_capacity(report.len());
    let mut skipping = false;
    for line in kotlin::lines(report) {
        if line.starts_with("Environment Variables:") {
            skipping = true;
            out.push_str("Environment Variables: [taken out]\n");
            continue;
        }
        if skipping {
            if kotlin::is_blank(line) || (!line.starts_with(' ') && line.contains(':') && !line.contains('=')) {
                skipping = false;
            } else {
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    //! `CrashJournalWriterTest`, transcribed: a caught crash, an unclean end once, native reports without their
    //! environment, 200 kept.

    use super::*;

    const UTC: Here<'static> = Here { version: "1.2.16", system: "sys", zone: |_| 0 };
    use crate::quick::quick;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    fn root() -> (tempfile::TempDir, DataRoot) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("the preview's folder");
        (dir, root)
    }

    /// `IllegalStateException("boom")` as the JVM writes it, thrown in the app's own code.
    fn boom() -> Caught {
        Caught {
            trace: "java.lang.IllegalStateException: boom\n\tat com.kaiharimoto.neue.platform.CrashJournalWriterTest.a(CrashJournalWriterTest.kt:30)\n"
                .to_string(),
            headline: "java.lang.IllegalStateException: boom".to_string(),
            thread: "Test worker".to_string(),
        }
    }

    #[test]
    fn a_caught_crash_is_kept_with_what_ran_and_the_log() {
        let (_dir, root) = root();
        let scene = CrashScene {
            page: Arc::new(|| "Builder".to_string()),
            running: Arc::new(|| vec!["crew c1: t2 (writer) working".to_string()]),
        };
        let log: Vec<String> = (1..=300).map(|i| format!("line {i}")).collect();
        let error = boom();
        caught(
            &root,
            &error,
            Here { system: "Neue Master Tool 1.2.16 \u{b7} Linux", ..UTC },
            "2026-12-04 01:00:00",
            &log,
            &scene,
        );
        let all = entries(&root);
        let [e] = all.as_slice() else { panic!("one entry: {all:?}") };
        assert_eq!(e.kind, crash_entry::CAUGHT);
        assert_eq!((e.version.as_str(), e.session.as_str()), ("1.2.16", "2026-12-04 01:00:00"));
        assert_eq!((e.system.as_str(), e.thread.as_str()), ("Neue Master Tool 1.2.16 \u{b7} Linux", "Test worker"));
        assert!((now() - 60_000..=now()).contains(&e.at), "when it was: {}", e.at);
        assert_eq!(e.page, "Builder");
        assert_eq!(e.running, ["crew c1: t2 (writer) working"]);
        assert_eq!(e.log.len(), 200);
        assert_eq!(e.log.last().map(String::as_str), Some("line 300"));
        assert_eq!(e.id, crash_fingerprint::of_trace(&error.trace).expect("a class").id);
        assert!(e.fingerprint.starts_with("java.lang.IllegalStateException @ com.kaiharimoto."), "{}", e.fingerprint);
    }

    #[test]
    fn a_crash_is_kept_without_the_text_a_reader_quotes_and_with_its_frames() {
        let (_dir, root) = root();
        let headline = "java.lang.IllegalStateException: JSON input: {\"sync:x\":\"madeup0123456789\"}";
        let rest = "a second line\n\tat com.kaiharimoto.neue.A.b(A.kt:3)\n\tat com.kaiharimoto.neue.A.c(A.kt:9)\n";
        let error = Caught { trace: format!("{headline}\n{rest}"), headline: headline.to_string(), ..boom() };
        caught(&root, &error, UTC, "", &[], &CrashScene::default());
        leave(&root, "sys", &error.trace);
        let said = "java.lang.IllegalStateException: JSON input: <left out>";
        let frames = "\n\tat com.kaiharimoto.neue.A.b(A.kt:3)\n\tat com.kaiharimoto.neue.A.c(A.kt:9)\n";
        let all = entries(&root);
        let [e] = all.as_slice() else { panic!("one entry: {all:?}") };
        assert_eq!((e.headline.as_str(), e.trace.clone()), (said, format!("{said}{frames}")));
        assert_eq!(previous(&root), Some(format!("sys\n\n{said}{frames}")));
    }

    #[test]
    fn a_scene_that_hangs_or_throws_never_costs_the_entry() {
        quick(Duration::from_secs(3), || {
            let (_dir, root) = root();
            let scene = CrashScene {
                page: Arc::new(|| {
                    thread::sleep(Duration::from_secs(5));
                    "never".to_string()
                }),
                running: Arc::new(|| panic!("broken")),
            };
            let began = Instant::now();
            caught(&root, &boom(), UTC, "", &[], &scene);
            let took = began.elapsed();
            let all = entries(&root);
            let [e] = all.as_slice() else { panic!("one entry: {all:?}") };
            assert_eq!(e.page, "");
            assert!(e.running.is_empty());
            // And a scene that only panics: its words are lost, the entry is not.
            let (_dir, other) = super::tests::root();
            let broken = CrashScene { page: Arc::new(|| panic!("broken")), running: Arc::new(Vec::new) };
            caught(&other, &boom(), UTC, "", &[], &broken);
            assert_eq!(entries(&other).len(), 1);
            took
        });
    }

    #[test]
    fn an_unclean_end_is_written_once_at_launch() {
        let (_dir, root) = root();
        let last = crash_journal::last_run(
            "2026-12-04 01:00:00  started \u{b7} Neue Master Tool 1.2.15 \u{b7} Windows 11\n2026-12-04 01:01:00  memory heap 9 MB \u{b7} study: chapter 4\n",
        );
        at_launch(&root, last.as_ref(), UTC, &[]);
        at_launch(&root, last.as_ref(), UTC, &[]);
        let all = entries(&root);
        let [e] = all.as_slice() else { panic!("one entry: {all:?}") };
        assert_eq!(e.kind, crash_entry::UNCLEAN);
        assert_eq!(e.version, "1.2.15", "the version the log named, not this launch's");
        assert_eq!(e.session, "2026-12-04 01:00:00");
        assert!(e.log.iter().any(|l| l.contains("chapter 4")));
        assert_eq!((e.system.as_str(), e.id.as_str()), ("sys", crash_fingerprint::unclean().id.as_str()));
        assert_eq!(e.fingerprint, crash_fingerprint::unclean().key);
        assert!(e.headline.starts_with("The launch of 2026-12-04 01:00:00 ended without"), "{}", e.headline);
        assert!((now() - 60_000..=now()).contains(&e.at), "when it was seen: {}", e.at);
        // A run that closed owes nothing.
        let (_dir, other) = super::tests::root();
        let closed =
            crash_journal::last_run("2026-12-04 01:00:00  started \u{b7} x\n2026-12-04 02:00:00  closed \u{b7} y\n");
        at_launch(&other, closed.as_ref(), UTC, &[]);
        assert!(entries(&other).is_empty());
    }

    /// A folder outside the preview's, as the runtime's working folder is: read and emptied with the file system's
    /// own calls, as the desk's `File` does.
    struct Folder(PathBuf);

    impl ReportPlace for Folder {
        fn names(&self) -> Vec<String> {
            fs::read_dir(&self.0)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .filter(|e| e.path().is_file())
                        .filter_map(|e| e.file_name().into_string().ok())
                        .collect()
                })
                .unwrap_or_default()
        }
        fn read(&self, name: &str) -> Option<String> {
            fs::read_to_string(self.0.join(name)).ok()
        }
        fn modified(&self, name: &str) -> i64 {
            fs::metadata(self.0.join(name))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        }
        fn remove(&self, name: &str) {
            let _ = fs::remove_file(self.0.join(name));
        }
    }

    #[test]
    fn a_native_report_is_adopted_without_its_environment() {
        let (dir, root) = root();
        let place: &Path = &dir.path().join("cwd");
        fs::create_dir_all(place).expect("the working folder");
        fs::write(
            place.join("hs_err_pid4242.log"),
            "#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x1\n# Problematic frame:\n# C  [skiko.dll+0x1a]  draw+0x4\n\n\
             java_command: com.kaiharimoto.neue.MainKt\n\nEnvironment Variables:\nANTHROPIC_API_KEY=sk-ant-PLANTED\nPATH=C:\\x\n\nSystem:\nOS: Windows\n",
        )
        .expect("a report");
        fs::write(
            place.join("hs_err_pid7.log"),
            "# Problematic frame:\n# C  [other.dll]\njava_command: org.other.App\n",
        )
        .expect("another program's report");
        at_launch(&root, None, UTC, &[&Folder(place.to_path_buf())]);
        let all = entries(&root);
        let [e] = all.as_slice() else { panic!("one entry: {all:?}") };
        assert_eq!(e.kind, crash_entry::NATIVE);
        assert_eq!(e.report, "hs_err_pid4242.log");
        let kept = String::from_utf8(root.read("crashes/hs_err_pid4242.log").expect("kept")).expect("words");
        assert!(!kept.contains("sk-ant-PLANTED") && !e.trace.contains("sk-ant-PLANTED"));
        assert!(kept.contains("OS: Windows"), "{kept}");
        assert!(!place.join("hs_err_pid4242.log").exists(), "moved, not copied");
        assert!(place.join("hs_err_pid7.log").exists(), "another program's report is left alone");
    }

    /// The environment goes, up to an empty line or one that begins as a heading does, and nothing else does. A value of several lines
    /// with such a line in it would end it there, as in Kotlin's.
    #[test]
    fn an_environment_is_taken_out_up_to_what_comes_after_it() {
        let after = "Signal Handlers:\n   SIGSEGV: here\n";
        for (env, rest) in [
            ("ONE=made-up-key\nTWO=made-up: key\n  made-up: folded\nmade-up, folded again\n", after),
            ("ONE=made-up-key\n", "\nSystem:\nA=b\n"),
            ("ONE=made-up-key\n", " \t\nSystem: made here\n"),
        ] {
            let report = format!("# A crash\nKEPT=1\n\nEnvironment Variables:\n{env}{rest}");
            let said = scrub(report.trim_end_matches('\n'));
            assert_eq!(said, format!("# A crash\nKEPT=1\n\nEnvironment Variables: [taken out]\n{rest}"));
        }
    }

    /// Nothing but a runtime's own report is read as one or taken away, and one that is kept already is not kept again.
    #[test]
    fn only_a_runtimes_own_report_is_taken_and_once() {
        let (dir, root) = root();
        let place: &Path = &dir.path().join("cwd");
        fs::create_dir_all(place).expect("the working folder");
        let report = "# Problematic frame:\n# C  [lamp.dll+0x1a]\njava_command: com.kaiharimoto.neue.MainKt\n";
        let names = ["hs_err_pid1.log", "hs_err_pid1.txt", "notes about kaiharimoto.log", "hs_err_pid1.log.old"];
        for name in names {
            fs::write(place.join(name), report).expect("written");
        }
        let last =
            crash_journal::last_run("2026-12-04 01:00:00  started \u{b7} x\n2026-12-04 02:00:00  closed \u{b7} y\n");
        for _ in 0..2 {
            at_launch(
                &root,
                last.as_ref(),
                Here { version: "1.2.16", system: "sys", zone: |_| 0 },
                &[&Folder(place.to_path_buf())],
            );
            let all = entries(&root);
            let [e] = all.as_slice() else { panic!("one entry: {all:?}") };
            assert_eq!((e.version.as_str(), e.system.as_str()), ("1.2.16", "sys"));
            assert_eq!((e.session.as_str(), e.trace.as_str()), ("2026-12-04 01:00:00", scrub(report).as_str()));
            assert!(e.headline.ends_with("its report is crashes/hs_err_pid1.log"), "{}", e.headline);
            let print = crash_fingerprint::of_native(&scrub(report));
            assert_eq!((&e.fingerprint, &e.id), (&print.key, &print.id));
            for name in &names[1..] {
                assert!(place.join(name).exists(), "{name} is left alone");
            }
            // One that could not be taken away the first time stands there still.
            fs::write(place.join(names[0]), report).expect("written");
        }
    }

    #[test]
    fn the_newest_200_are_kept() {
        let (_dir, root) = root();
        root.create_dir(crash_journal::FOLDER).expect("the journal's folder");
        for i in 1..=205 {
            let entry = CrashEntry { kind: "caught".into(), at: i, version: "1.2.16".into(), ..CrashEntry::default() };
            root.write(&format!("crashes/20261201-{i:06}.json"), crash_journal::encode(&entry).as_bytes())
                .expect("written");
        }
        write(
            &root,
            &CrashEntry { kind: "caught".into(), at: 999, version: "1.2.16".into(), ..CrashEntry::default() },
            |_| 0,
        );
        assert_eq!(names(&root).iter().filter(|n| crash_journal::is_entry(n)).count(), 200);
        assert!(root.read("crashes/20261201-000001.json").is_err(), "the oldest go first");
    }

    #[test]
    fn a_runs_first_line_names_its_version() {
        assert_eq!(version_of(&["x \u{b7} Neue Master Tool 1.2.16 \u{b7} y".to_string()]).as_deref(), Some("1.2.16"));
        assert_eq!(version_of(&["Neue Master Tool  1.2".to_string()]), None);
        let ours = format!("started \u{b7} {}", neue_pages::updates::system("0.0.7"));
        assert_eq!(version_of(&[ours]).as_deref(), Some("0.0.7"), "the preview's own log");
        assert_eq!(version_of(&[]), None);
    }

    /// A crash of the run that began at `began`, `after` milliseconds into it, saying `headline`.
    fn crashed(root: &DataRoot, began: i64, after: i64, headline: &str, trace: &str) {
        let at = began + after;
        let entry = CrashEntry {
            at,
            session: log::stamp(began),
            headline: headline.to_string(),
            trace: trace.to_string(),
            ..an_entry()
        };
        write(root, &entry, |_| 0);
    }

    /// An entry to vary.
    fn an_entry() -> CrashEntry {
        let (_dir, root) = root();
        caught(&root, &boom(), Here { version: "0.0.1", ..UTC }, "", &[], &CrashScene::default());
        entries(&root).remove(0)
    }

    fn last(began: i64) -> crash_journal::LastRun {
        crash_journal::LastRun { session: log::stamp(began), lines: Vec::new(), closed: false }
    }

    /// Any moment, in whole seconds as a log's stamps are.
    const DAY: i64 = 1_790_000_000_000;

    /// Improvement 24: the third end of a kind in a day is told of as the app starts after it, and not as it starts after a close.
    #[test]
    fn an_end_that_keeps_coming_is_told_of_at_the_third() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let said = [1, 2, 3].map(|n| {
            let session = format!("2026-12-07 0{n}:00:00");
            let last = crash_journal::LastRun { session, closed: false, lines: Vec::new() };
            at_launch(&root, Some(&last), Here { version: "0.0.0", ..UTC }, &[]);
            again(&root, &last, |_| 0)
        });
        assert!(said[0].is_none() && said[1].is_none(), "{said:?}");
        assert!(said[2].as_ref().is_some_and(|said| said.contains("closed by itself 3 times since 2")), "{said:?}");
        let closed = crash_journal::LastRun { session: "2026-12-07 04:00:00".into(), closed: true, lines: Vec::new() };
        at_launch(&root, Some(&closed), Here { version: "0.0.0", ..UTC }, &[]);
        assert_eq!(again(&root, &closed, |_| 0), None);
    }

    #[test]
    fn two_runs_that_each_crashed_as_they_started_bring_the_report_and_nothing_less_does() {
        let (_dir, root) = root();
        assert_eq!(loop_trace(&root, Some(&last(DAY)), |_| 0), None, "no crash yet");
        crashed(&root, DAY, 3_000, "first", "the first trace");
        assert_eq!(loop_trace(&root, Some(&last(DAY)), |_| 0), None, "one crash is a note's");
        crashed(&root, DAY + 60_000, 3_000, "second", "the second trace");
        assert_eq!(loop_trace(&root, Some(&last(DAY + 60_000)), |_| 0).as_deref(), Some("the second trace"));
        assert_eq!(loop_trace(&root, Some(&last(DAY + 90_000)), |_| 0), None, "a run since closed as it should");
        assert_eq!(loop_trace(&root, None, |_| 0), None);
        crashed(&root, DAY + 120_000, 90_000, "third", "the third trace");
        assert_eq!(loop_trace(&root, Some(&last(DAY + 120_000)), |_| 0), None, "it ran a while before it ended");
    }

    #[test]
    fn a_crash_with_no_trace_is_shown_by_its_headline() {
        let (_dir, root) = root();
        crashed(&root, DAY, 0, "first", "a trace");
        crashed(&root, DAY + 60_000, 20_000, "it was killed", "  \n ");
        assert_eq!(loop_trace(&root, Some(&last(DAY + 60_000)), |_| 0).as_deref(), Some("it was killed"));
    }

    #[test]
    fn what_a_crash_left_is_said_once_and_kept_where_the_note_says() {
        let (_dir, root) = root();
        assert_eq!(previous(&root), None);
        leave(&root, "the system", "the trace");
        assert_eq!(previous(&root).as_deref(), Some("the system\n\nthe trace"));
        assert_eq!(previous(&root), None, "said once");
        let kept = root.read(LAST_CRASH).expect("kept");
        assert_eq!(String::from_utf8_lossy(&kept), "the system\n\nthe trace");
        leave(&root, "the system", "another");
        assert_eq!(previous(&root).as_deref(), Some("the system\n\nanother"), "over the last one");
    }

    /// Five hours behind, as a desk in America is.
    const BEHIND: Zone = |_| -5 * 3_600_000;

    #[test]
    fn an_entrys_name_is_the_persons_own_time() {
        let (_dir, root) = root();
        write(&root, &CrashEntry { at: now(), ..CrashEntry::default() }, BEHIND);
        let here = guard::stamps(now(), BEHIND(0)).0;
        // To the hour, and the minute may turn.
        assert!(names(&root)[0] <= format!("{here}.json"), "{:?} {here}", names(&root));
        assert!(names(&root)[0] >= format!("{}.json", guard::stamps(now() - 60_000, BEHIND(0)).0));
    }

    /// The hours after the change: whoever is behind UTC has names in the journal that are later than now.
    #[test]
    fn a_full_journal_lets_go_of_the_oldest_crash_whatever_it_is_called() {
        let (_dir, root) = root();
        for n in 0..i64::try_from(crash_journal::KEEP).expect("small") {
            write(&root, &CrashEntry { at: DAY + n, ..CrashEntry::default() }, |_| 0);
        }
        write(&root, &CrashEntry { at: DAY + 1_000, headline: "the newest".into(), ..CrashEntry::default() }, BEHIND);
        let kept = entries(&root);
        assert_eq!(kept.len(), crash_journal::KEEP);
        assert!(kept.iter().any(|e| e.headline == "the newest"), "it is named hours before the others");
        assert!(kept.iter().all(|e| e.at != DAY), "and the oldest went");
    }

    /// The run before was UTC's and this one is not, or both are, or neither.
    #[test]
    fn two_runs_that_crashed_as_they_started_are_known_whatever_their_stamps_are() {
        for versions in [["1.4.0", "1.90.2"], ["1.90.2", "1.90.2"], ["2.0.0", "2.1.0"], ["2.1.0", "2.1.0"]] {
            let (_dir, root) = root();
            let mut session = String::new();
            for (n, version) in (0..).zip(versions) {
                let began = DAY + n * 60_000;
                let utc = matches!(version, "1.90.2" | "2.0.0");
                session = log::stamp(if utc { began } else { began + BEHIND(began) });
                let entry = CrashEntry {
                    at: began + 3_000,
                    version: version.into(),
                    session: session.clone(),
                    headline: version.into(),
                    ..CrashEntry::default()
                };
                write(&root, &entry, BEHIND);
            }
            let last = crash_journal::LastRun { session, lines: Vec::new(), closed: false };
            assert_eq!(loop_trace(&root, Some(&last), BEHIND).as_deref(), Some(versions[1]), "{versions:?}");
        }
    }

    #[test]
    fn the_run_that_never_closed_is_named_by_the_persons_time() {
        let (_dir, root) = root();
        let lines = vec!["2026-12-24 17:00:00  started \u{b7} Neue Master Tool 2.0.0 \u{b7} here".to_string()];
        let last = crash_journal::LastRun { session: "2026-12-24 17:00:00".into(), closed: false, lines };
        at_launch(&root, Some(&last), Here { version: "2.1.0", zone: BEHIND, ..UTC }, &[]);
        let entry = entries(&root).remove(0);
        assert!(entry.headline.starts_with("The launch of 2026-12-24 12:00:00 ended"), "{}", entry.headline);
        assert_eq!((entry.version.as_str(), entry.session.as_str()), ("2.0.0", "2026-12-24 17:00:00"), "its own");
    }
}
