//! What of a crash somebody may send (`docs/release/CRASHES.md`). A crash's trace, kept whole on the person's own computer, can
//! hold a deck's name, a folder with their name in it or what they had typed: a panic says its words, and the words are often
//! the data. So a report is **made of what is known to be the app's**, never of the trace with things taken out:
//!
//! - the app and the system in a line, and the crash's name, by which a release says it is fixed;
//! - the kind of error, and its words only where they are one of the standard library's own ([`SAID`]);
//! - the functions of the app and of its libraries it was in, by name, file and line; a native frame loses its folder.
//!
//! A line that is none of these is left out. Nothing here sends: what is made is shown, and the person sends it or does not.
//! The APK's screen, which may stand where this library cannot load, makes the same in `CrashReport.java`, held to this by
//! `tests/crash_report.rs`.

use neue_core::crash::crash_entry::crash_fingerprint;
use neue_core::kotlin;

/// The words of a panic that are the standard library's and hold nothing of anybody's: every number in them is `N`.
const SAID: [&str; 18] = [
    "called `Option::unwrap()` on a `None` value",
    "index out of bounds: the len is N but the index is N",
    "range start index N out of range for slice of length N",
    "range end index N out of range for slice of length N",
    "slice index starts at N but ends at N",
    "attempt to add with overflow",
    "attempt to subtract with overflow",
    "attempt to multiply with overflow",
    "attempt to negate with overflow",
    "attempt to divide by zero",
    "attempt to divide with overflow",
    "attempt to calculate the remainder with a divisor of zero",
    "RefCell already borrowed",
    "RefCell already mutably borrowed",
    "already borrowed: BorrowMutError",
    "already mutably borrowed: BorrowError",
    "capacity overflow",
    "explicit panic",
];

/// What stands for words that are not the standard library's.
const KEPT: &str = "(its words stay on this device)";

/// What the APK says of a native end before its signal and its frames.
const NATIVE: &str = "The app ended in native code";

/// The packages a frame may be of: the app's, and what it is built on.
const PACKAGES: [&str; 11] = [
    crash_fingerprint::OURS,
    "rs.neue.",
    "java.",
    "javax.",
    "jdk.",
    "sun.",
    "kotlin.",
    "kotlinx.",
    "android.",
    "androidx.",
    "com.android.",
];

/// The most frames a report keeps, and the longest a line of it is.
const FRAMES: usize = 60;
const LINE: usize = 240;

/// The report of a kept crash (`crash.txt`, `last-crash.txt`: the system's line, an empty one, the trace; or a trace alone).
#[must_use]
pub fn of(kept: &str) -> String {
    let (system, trace) = match kept.split_once("\n\n") {
        Some((head, rest)) if kotlin::trim(head).starts_with("Neue") && !head.contains('\n') => (Some(head), rest),
        _ => (None, kept),
    };
    let mut out = String::new();
    if let Some(system) = system {
        out.push_str(&short(kotlin::trim(system)));
        out.push_str("\n\n");
    }
    let mut frames = 0;
    for (n, line) in trace.split('\n').enumerate() {
        let line = kotlin::trim(line);
        let said = if n == 0 {
            Some(headline(line))
        } else if let Some(cause) = line.strip_prefix("Caused by: ") {
            Some(format!("Caused by: {}", headline(cause)))
        } else {
            let frame = line.strip_prefix("at ").and_then(managed).or_else(|| native(line));
            frame.filter(|_| {
                frames += 1;
                frames <= FRAMES
            })
        };
        if let Some(said) = said {
            out.push_str(&short(&said));
            out.push('\n');
        }
    }
    out
}

/// The same with the crash's name under the system's line, as the journal and a release's notes have it.
#[must_use]
pub fn named(kept: &str) -> String {
    let report = of(kept);
    let trace = report.split_once("\n\n").map_or(report.as_str(), |(_, trace)| trace);
    match crash_fingerprint::of_trace(trace) {
        Ok(print) => format!("Crash {}\n{report}", print.id),
        Err(_) => report,
    }
}

fn short(line: &str) -> String {
    line.chars().take(LINE).collect()
}

/// `words` with every number in them `N`.
fn numberless(words: &str) -> String {
    let mut out = String::new();
    for c in words.chars() {
        if !c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('N') {
            out.push('N');
        }
    }
    out
}

/// An error's first line: its kind, and its words where they are nobody's.
fn headline(line: &str) -> String {
    let (kind, words) = line.split_once(": ").unwrap_or((line, ""));
    let named = !kind.is_empty() && kind.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$'));
    if kind == "panic" {
        let words = kotlin::trim(words);
        let unwrapped = "called `Result::unwrap()` on an `Err` value";
        return if SAID.contains(&numberless(words).as_str()) {
            line.to_string()
        } else if words.starts_with(unwrapped) {
            format!("panic: {unwrapped} {KEPT}")
        } else {
            format!("panic: {KEPT}")
        };
    }
    // A class is in a package; one word alone may be anybody's.
    match (named && kind.contains('.'), words.is_empty()) {
        (true, true) => kind.to_string(),
        (true, false) => format!("{kind}: {KEPT}"),
        (false, _) if line.starts_with(NATIVE) => NATIVE.to_string(),
        (false, _) => format!("an error {KEPT}"),
    }
}

/// A frame as a runtime writes it, of the packages known.
fn managed(frame: &str) -> Option<String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_.$<>:{}()-/ ".contains(c);
    let of = frame.strip_prefix("java.base/").unwrap_or(frame);
    (PACKAGES.iter().any(|package| of.starts_with(package)) && frame.chars().all(plain))
        .then(|| format!("  at {frame}"))
}

/// A line of a native crash's: the signal, or a frame without its library's folder.
fn native(line: &str) -> Option<String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_.$<>:()+#=- ".contains(c);
    if line.starts_with("signal: ") {
        return line.chars().all(plain).then(|| format!("  {line}"));
    }
    let (at, place) = line.strip_prefix('#')?.split_once("  ")?;
    // The function follows the library's name, and may hold a slash of its own only in a name that is not the app's.
    let (library, function) = place.split_once(" (").unwrap_or((place, ""));
    let library = library.rsplit('/').next().unwrap_or(library);
    let said =
        if function.is_empty() { format!("  #{at} {library}") } else { format!("  #{at} {library} ({function}") };
    said.chars().all(plain).then_some(said)
}
