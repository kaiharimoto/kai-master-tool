//! `core/crash/CrashEntry.kt`: one crash kept, its fingerprint, and the journal as files.
//!
//! An entry is `<data>/crashes/<yyyyMMdd-HHmmss>.json`, written by the handler that keeps a crash (kind [`CAUGHT`]), by
//! the next launch for an end the app could not catch ([`UNCLEAN`]), and for a crash in native code ([`NATIVE`]).
//!
//! Its fingerprint is read off the trace's text, so a journal from any version reads the same: the exception's class,
//! its first [`crash_fingerprint::FRAMES`] frames in the app's own packages with line numbers and synthetic numbering
//! left out, and the cause chain's root class when it differs. Kotlin's patterns are Java's: `\d` is an ASCII digit and
//! `\s` one of six ASCII spaces, while `trim` is Kotlin's own whitespace.
//!
//! Parity lane: `crash-journal`.

use crate::kotlin;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;
use crate::sync::sha256;

/// `CrashEntry.CAUGHT`: a crash the app caught.
pub const CAUGHT: &str = "caught";
/// `CrashEntry.UNCLEAN`: a launch that ended without saying "closed".
pub const UNCLEAN: &str = "unclean";
/// `CrashEntry.NATIVE`: a crash in native code.
pub const NATIVE: &str = "native";
/// `CrashEntry.GUARD`: the memory guard's word (`docs/PERFORMANCE.md` §1). Not a crash.
pub const GUARD: &str = "guard";

kotlinx_class! {
    /// `CrashEntry`.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct CrashEntry {
        /// [`CAUGHT`], [`UNCLEAN`], [`NATIVE`] or [`GUARD`].
        "kind" => pub kind: String,
        /// When, in milliseconds.
        "at" => pub at: i64,
        /// The version that crashed.
        "version" => pub version: String,
        /// The app, the system, the machine.
        "system" => pub system: String = String::new(),
        /// The launch it ended: the time its log's "started" line was written, when known.
        "session" => pub session: String = String::new(),
        /// The thread.
        "thread" => pub thread: String = String::new(),
        /// The exception's class and message, or what ended it in words.
        "headline" => pub headline: String = String::new(),
        /// The whole trace, a native report, or empty.
        "trace" => pub trace: String = String::new(),
        /// The readable fingerprint.
        "fingerprint" => pub fingerprint: String = String::new(),
        /// A short hash of the fingerprint, what release notes name.
        "id" => pub id: String = String::new(),
        /// The page in view, when it could be read.
        "page" => pub page: String = String::new(),
        /// What ran.
        "running" => pub running: Vec<String> = Vec::new(),
        /// The diagnostic log's last lines.
        "log" => pub log: Vec<String> = Vec::new(),
        /// For [`NATIVE`]: the report's name beside it in `crashes/`.
        "report" => pub report: String = String::new(),
    }
}

/// `CrashFingerprint`: a crash's fingerprint, readable, with a short hash beside it.
pub mod crash_fingerprint {
    use super::{kotlin, sha256};

    /// `FRAMES`: how many of the app's own frames a fingerprint keeps.
    pub const FRAMES: usize = 3;
    /// `OURS`: the app's own packages.
    pub const OURS: &str = "com.kaiharimoto.";

    /// `Print`: the readable fingerprint and its id.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Print {
        /// The readable fingerprint.
        pub key: String,
        /// Its hash's first ten hexadecimal digits.
        pub id: String,
    }

    /// `of(key)`.
    #[must_use]
    pub fn of(key: &str) -> Print {
        let mut id = sha256::hex_text(key);
        id.truncate(10);
        Print { key: key.to_string(), id }
    }

    /// The trace had no class at all: Kotlin's `real.last()` throws `NoSuchElementException`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct NoClass;

    /// `ofTrace(trace)`, `trace` as `Throwable.stackTraceToString()` writes it.
    ///
    /// # Errors
    ///
    /// No line of the trace names a class, where Kotlin throws.
    pub fn of_trace(trace: &str) -> Result<Print, NoClass> {
        let lines = kotlin::lines(trace);
        let top = class_name(lines.first().copied().unwrap_or_default());
        let mut blocks: Vec<(String, Vec<&str>)> = vec![(top.clone(), Vec::new())];
        for line in lines.iter().skip(1) {
            let t = kotlin::trim(line);
            if let Some(cause) = t.strip_prefix("Caused by: ") {
                blocks.push((class_name(cause), Vec::new()));
            } else if t.starts_with("Suppressed: ") {
                // A suppressed trace is not this crash's.
                blocks.push((String::new(), Vec::new()));
            } else if let Some(frame) = t.strip_prefix("at ")
                && let Some(last) = blocks.last_mut()
                && !last.0.is_empty()
            {
                last.1.push(frame);
            }
        }
        let real: Vec<&(String, Vec<&str>)> = blocks.iter().filter(|(class, _)| !class.is_empty()).collect();
        let (Some(first), Some(last)) = (real.first(), real.last()) else { return Err(NoClass) };
        let root = &last.0;
        // Our frames in the thrown exception; if it has none (thrown deep in a library), the root cause's.
        let ours = |block: &(String, Vec<&str>)| -> Vec<String> {
            block.1.iter().filter(|f| f.starts_with(OURS)).map(|f| (*f).to_string()).collect()
        };
        let mut mine = ours(first);
        if mine.is_empty() {
            mine = ours(last);
        }
        let frames: Vec<String> = mine.iter().take(FRAMES).map(|f| frame(f)).collect();
        let mut key = if top.is_empty() { "unknown".to_string() } else { top.clone() };
        if !frames.is_empty() {
            key.push_str(" @ ");
            key.push_str(&frames.join(" > "));
        }
        if *root != top {
            key.push_str(" \u{2190} ");
            key.push_str(root);
        }
        Ok(of(&key))
    }

    /// `UNCLEAN`: an end the app could not catch, one fingerprint for them all.
    #[must_use]
    pub fn unclean() -> Print {
        of("unclean end (no \"closed\" in the log)")
    }

    /// `ofNative(report)`: a native crash's report, by its problematic frame, offsets left out.
    #[must_use]
    pub fn of_native(report: &str) -> Print {
        let lines = kotlin::lines(report);
        // `indexOfFirst` is -1 when there is none, and `getOrNull(0)` is then the first line.
        let at = lines.iter().position(|l| l.starts_with("# Problematic frame:")).map_or(0, |i| i + 1);
        let frame = lines.get(at).map(|l| kotlin::trim(l.strip_prefix('#').unwrap_or(l))).unwrap_or_default();
        let clean = kotlin::trim(&java_spaces(&without_offsets(frame))).to_string();
        let what = lines
            .iter()
            .find(|l| {
                l.starts_with("#  ")
                    && (l.contains("SIGSEGV")
                        || l.contains("EXCEPTION_")
                        || l.contains("SIGBUS")
                        || l.contains("SIGILL"))
            })
            .map(|l| {
                let before = l.find(" (").map_or(*l, |i| &l[..i]);
                kotlin::trim(before.strip_prefix('#').unwrap_or(before)).to_string()
            })
            .unwrap_or_default();
        let what = if what.is_empty() { "crash" } else { &what };
        let clean = if clean.is_empty() { "unknown frame" } else { &clean };
        of(&format!("native {what} @ {clean}"))
    }

    /// `className`: `a.b.C: message` is `a.b.C`.
    fn class_name(header: &str) -> String {
        let t = kotlin::trim(header);
        let t = t.find(": ").map_or(t, |i| &t[..i]);
        let t = t.find(' ').map_or(t, |i| &t[..i]);
        kotlin::trim(t).to_string()
    }

    /// `frame`: `com.x.Y.m(Y.kt:12)` is `com.x.Y.m(Y.kt)`; `Y$1`, `lambda$3` and `$lambda$0` are `$n`. Java's `\d` is
    /// an ASCII digit.
    fn frame(f: &str) -> String {
        // `:\d+\)` → `)`.
        let bytes = f.as_bytes();
        let mut lines = String::with_capacity(f.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b':' {
                let digits = bytes[i + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
                if digits > 0 && bytes.get(i + 1 + digits) == Some(&b')') {
                    lines.push(')');
                    i += digits + 2;
                    continue;
                }
            }
            let next = next_char(f, i);
            lines.push_str(&f[i..next]);
            i = next;
        }
        // `\$\d+` → `$n`.
        let bytes = lines.as_bytes();
        let mut out = String::with_capacity(lines.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'$' {
                let run = bytes[i + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
                if run > 0 {
                    out.push_str("$n");
                    i += run + 1;
                    continue;
                }
            }
            let next = next_char(&lines, i);
            out.push_str(&lines[i..next]);
            i = next;
        }
        out
    }

    /// Where the character at byte `i` of `text` ends.
    fn next_char(text: &str, i: usize) -> usize {
        text[i..].chars().next().map_or(text.len(), |c| i + c.len_utf8())
    }

    /// `\+0x[0-9a-fA-F]+` taken out.
    fn without_offsets(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find("+0x") {
            let digits = rest[at + 3..].bytes().take_while(u8::is_ascii_hexdigit).count();
            if digits > 0 {
                out.push_str(&rest[..at]);
                rest = &rest[at + 3 + digits..];
            } else {
                out.push_str(&rest[..=at]);
                rest = &rest[at + 1..];
            }
        }
        out.push_str(rest);
        out
    }

    /// `\s+` → one space: Java's `\s`, a space, a tab, a line end, a vertical tab, a form feed or a return.
    fn java_spaces(text: &str) -> String {
        let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
        let mut out = String::with_capacity(text.len());
        let mut in_run = false;
        for c in text.chars() {
            if space(c) {
                if !in_run {
                    out.push(' ');
                }
                in_run = true;
            } else {
                out.push(c);
                in_run = false;
            }
        }
        out
    }
}

/// `CrashJournal`: the journal as files, names, the cap, the launch's checks.
pub mod crash_journal {
    use super::{Config, CrashEntry, GUARD, kotlin, kotlinx};

    /// `FOLDER`.
    pub const FOLDER: &str = "crashes";
    /// `KEEP`: the newest entries kept.
    pub const KEEP: usize = 200;
    /// `KEEP_REPORTS`: native reports kept beside the journal.
    pub const KEEP_REPORTS: usize = 20;
    /// `LOG_LINES`: the log's last lines an entry keeps.
    pub const LOG_LINES: usize = 200;

    /// `CrashJournal.json`: unknown keys ignored, defaults and nulls left out, pretty.
    pub const JSON: Config = Config {
        ignore_unknown_keys: true,
        encode_defaults: false,
        explicit_nulls: false,
        pretty_print: true,
        ..Config::DEFAULT
    };

    /// `encode(e)`. An entry holds no float, so it always writes.
    #[must_use]
    pub fn encode(entry: &CrashEntry) -> String {
        kotlinx::encode(entry, &JSON).unwrap_or_default()
    }

    /// `decode(text)`: none for a text that is not an entry.
    #[must_use]
    pub fn decode(text: &str) -> Option<CrashEntry> {
        kotlinx::decode(text, &JSON).ok()
    }

    /// `crashes(entries)`: every kind but the memory guard's, which is never a crash.
    #[must_use]
    pub fn crashes(entries: Vec<CrashEntry>) -> Vec<CrashEntry> {
        entries.into_iter().filter(|e| e.kind != GUARD).collect()
    }

    /// `name(stamp, taken)`: `20261204-153012.json`, then `-2`, `-3`… while `taken` says a name is used.
    pub fn name(stamp: &str, taken: impl Fn(&str) -> bool) -> String {
        let mut name = format!("{stamp}.json");
        let mut i = 2;
        while taken(&name) {
            name = format!("{stamp}-{i}.json");
            i += 1;
        }
        name
    }

    /// `isEntry(name)`: a `.json` whose first character is a digit of any script.
    #[must_use]
    #[allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin's `endsWith(".json")`: case for case.
    pub fn is_entry(name: &str) -> bool {
        name.ends_with(".json") && name.encode_utf16().next().is_some_and(kotlin::is_digit)
    }

    /// `overflow(names)`: of the names in the folder, the entries past the newest [`KEEP`] and the reports past the
    /// newest [`KEEP_REPORTS`], to delete.
    #[must_use]
    pub fn overflow(names: &[String]) -> Vec<String> {
        let newest = |keep: fn(&str) -> bool| {
            let mut kept: Vec<&String> = names.iter().filter(|n| keep(n)).collect();
            kept.sort_by(|a, b| kotlin::compare(b, a));
            kept
        };
        let entries = newest(is_entry);
        let reports = newest(|n| n.starts_with("hs_err"));
        entries.into_iter().skip(KEEP).chain(reports.into_iter().skip(KEEP_REPORTS)).cloned().collect()
    }

    /// `LastRun`: the last launch as its log tells it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LastRun {
        /// When it started: its "started" line's stamp.
        pub session: String,
        /// Whether it said "closed".
        pub closed: bool,
        /// Its last lines.
        pub lines: Vec<String>,
    }

    /// `yyyy-MM-dd HH:mm:ss` and its two spaces, in UTF-16 units.
    const STAMP: usize = 21;

    /// Whether a log line's words, after its stamp and any whitespace, begin with `word`: `drop(STAMP).trimStart()
    /// .startsWith(word)`, counted in UTF-16 units as Kotlin counts.
    fn says(line: &str, word: &str) -> bool {
        let mut units = line.encode_utf16().skip(STAMP).skip_while(|u| kotlin::is_whitespace(*u)).peekable();
        word.encode_utf16().all(|w| units.next() == Some(w))
    }

    /// The first `n` UTF-16 units of `text`, half of a pair written as `?`, as the JVM writes it.
    fn take_units(text: &str, n: usize) -> String {
        let units: Vec<u16> = text.encode_utf16().take(n).collect();
        char::decode_utf16(units).map(|c| c.unwrap_or('?')).collect()
    }

    /// `lastRun(log)`: the last run in a diagnostic log (`yyyy-MM-dd HH:mm:ss  text` a line), or none when it has none.
    #[must_use]
    pub fn last_run(log: &str) -> Option<LastRun> {
        let lines: Vec<&str> = kotlin::lines(log).into_iter().filter(|l| !kotlin::is_blank(l)).collect();
        let start = lines.iter().rposition(|l| says(l, "started \u{b7}"))?;
        let run = &lines[start..];
        let closed = run.iter().skip(1).any(|l| says(l, "closed"));
        let kept = run.iter().skip(run.len().saturating_sub(LOG_LINES)).map(|l| (*l).to_string()).collect();
        Some(LastRun { session: kotlin::trim(&take_units(lines[start], STAMP - 2)).to_string(), closed, lines: kept })
    }

    /// `owesUnclean(last, sessions)`: whether the launch after `last` owes an [`super::UNCLEAN`] entry: it did not
    /// close, and no entry covers it.
    #[must_use]
    pub fn owes_unclean(last: Option<&LastRun>, sessions: &[String]) -> bool {
        last.is_some_and(|last| !last.closed && !sessions.contains(&last.session))
    }
}
