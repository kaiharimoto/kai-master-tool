//! What the app was doing, written down (`:neue`'s `platform/DiagnosticLog.kt`): `<data>/logs/neue.log`, a line a moment
//! that matters, so the next launch can tell a run that ended as a program should from one that did not. A log that stops
//! with no "closed" was ended from outside, or crashed.
//!
//! Plain text, the app's own words, never a deck, a key or anything a page said: it is written to be sent. What reads as
//! a key or a login is left out of a line as it is written ([`key_scrub`]).
//!
//! Where it is not Kotlin's: a stamp is UTC's, as the crash journal's is ([`crate::crash`]); and this computer's folders are
//! taken out of a line as it is written, where Kotlin takes them out only of the file that is sent. So is whatever stands in
//! quotes ([`unquoted`]). What is written every minute is [`crate::health`]'s.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::crash::crash_entry::crash_journal::{self, LastRun};
use neue_core::files::key_scrub;
use neue_core::files::path_scrub::PathScrub;
use neue_core::kotlin;
use neue_pages::library::civil;
use neue_profile::DataRoot;

/// The log's folder, the log, and the one before it.
const FOLDER: &str = "logs";
const FILE: &str = "logs/neue.log";
const BEFORE: &str = "logs/neue.1.log";
/// A file past this many bytes is put aside for a new one (`LIMIT`).
const LIMIT: u64 = 2 * 1024 * 1024;
/// The most of one line, in UTF-16 units (`event`).
const LINE: usize = 600;

/// `words` with nothing left between double quotes. Rust says what went wrong with the very text it went wrong on, a deck's
/// name or a message, and always in quotes: an error's `Debug`, an `expect`, both sides of an `assert_eq`. A quote that is
/// never closed takes the rest with it.
pub fn unquoted(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut chars = words.chars();
    while let Some(c) = chars.next() {
        out.push(c);
        if c != '"' {
            continue;
        }
        let mut held = false;
        loop {
            match chars.next() {
                // What a backslash stands before is still inside, a quote too.
                Some('\\') => _ = chars.next(),
                Some('"') => break,
                Some(_) => {}
                None => return out + "\u{2026}",
            }
            held = true;
        }
        out.push_str(if held { "\u{2026}\"" } else { "\"" });
    }
    out
}

/// Now, in epoch milliseconds.
pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// `yyyy-MM-dd HH:mm:ss` for `ms`, in UTC.
pub(crate) fn stamp(ms: i64) -> String {
    let seconds = ms.div_euclid(1_000);
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let (year, month, day) = civil(days);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3_600, rest % 3_600 / 60, rest % 60)
}

/// When a run began, read back from its "started" line's stamp; none for words that are no stamp.
pub fn began(session: &str) -> Option<i64> {
    let bytes = session.as_bytes();
    let marks = [(4, b'-'), (7, b'-'), (10, b' '), (13, b':'), (16, b':')];
    if bytes.len() != 19 || marks.iter().any(|&(at, mark)| bytes[at] != mark) {
        return None;
    }
    let number = |from: usize, to: usize| {
        let digits = &bytes[from..to];
        digits.iter().all(u8::is_ascii_digit).then(|| digits.iter().fold(0i64, |n, d| n * 10 + i64::from(d - b'0')))
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    // Days from the epoch, as `civil` counts them back: the year begun in March, so a leap day is its last.
    let march = if month > 2 { year } else { year - 1 };
    let (era, of_era) = (march.div_euclid(400), march.rem_euclid(400));
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    // A day the month does not have is no stamp.
    (stamp(days * 86_400_000).starts_with(&session[..10]))
        .then_some((days * 86_400 + hour * 3_600 + minute * 60 + second) * 1_000)
}

/// The log of this run.
#[derive(Clone)]
pub struct Log {
    root: Arc<DataRoot>,
    /// This run's "started" stamp, as its line has it: a crash's entry names the run it ended.
    pub session: String,
    /// The run before this one as its log told it, read before this one wrote a line.
    pub previous: Option<LastRun>,
    /// This computer's folders, taken out of every line.
    scrub: Arc<PathScrub>,
    /// One line at a time.
    writing: Arc<Mutex<()>>,
}

impl Log {
    /// `started()`: the run before read, and this one's first line written: `about` is the app and the system in a line.
    pub fn started(root: Arc<DataRoot>, about: &str) -> Self {
        let read = |name: &str| root.read(name).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let last = |name: &str| read(name).and_then(|text| crash_journal::last_run(&text));
        let previous = last(FILE).or_else(|| last(BEFORE));
        let at = now();
        let scrub = Arc::new(neue_store::diagnostics::scrub(&root));
        let log = Log { root, session: stamp(at), previous, scrub, writing: Arc::default() };
        log.write(at, &format!("started \u{b7} {about}"));
        log
    }

    /// The folder it is kept in.
    pub(crate) fn root(&self) -> Arc<DataRoot> {
        Arc::clone(&self.root)
    }

    /// One thing that happened, now, on one line. Never fails and never panics: a crash's handler says its own here.
    pub fn event(&self, words: &str) {
        self.write(now(), &key_scrub::line(&self.scrub.scrub(&unquoted(words)), LINE));
    }

    /// The log's last lines, as many as a crash's entry keeps.
    pub fn last_lines(&self) -> Vec<String> {
        let text = self.root.read(FILE).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let lines: Vec<String> =
            kotlin::lines(&text).into_iter().filter(|line| !line.is_empty()).map(str::to_string).collect();
        lines[lines.len().saturating_sub(crash_journal::LOG_LINES)..].to_vec()
    }

    fn write(&self, at: i64, line: &str) {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        if self.root.create_dir(FOLDER).is_err() {
            return;
        }
        if self.root.size(FILE).is_ok_and(|size| size > LIMIT) {
            let aside = self.root.read(FILE).and_then(|text| self.root.write(BEFORE, &text));
            // One that cannot be put aside is added to still.
            let _ = aside.and_then(|()| self.root.remove_file(FILE));
        }
        // A line that cannot be written is passed over; the next is tried.
        let _ = self.root.append(FILE, format!("{}  {line}\n", stamp(at)).as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> (tempfile::TempDir, Arc<DataRoot>) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("the preview's folder");
        (dir, Arc::new(root))
    }

    #[test]
    fn a_stamp_is_read_back_as_the_moment_it_was_and_nothing_else_is_one() {
        for ms in [0, 951_782_400_000, 951_868_799_000, 1_709_208_000_000, 1_797_893_759_000, 4_107_542_399_000] {
            assert_eq!(began(&stamp(ms)), Some(ms), "{}", stamp(ms));
        }
        assert_eq!(stamp(1_797_893_759_999), "2026-12-21 22:55:59");
        for wrong in [
            "",
            "2026-12-21",
            "2026-12-21T22:55:59",
            "2026-13-21 22:55:59",
            "2026-02-30 22:55:59",
            "2026-12-21 24:55:59",
            "2026-12-21 22:55:5x",
            "2026-12-21 22:55:590",
            "\u{e9}026-12-21 22:55:5",
        ] {
            assert_eq!(began(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_next_run_reads_how_the_last_one_ended() {
        let (_dir, root) = root();
        let first = Log::started(root.clone(), "Neue (Rust preview) 0.0.1");
        assert_eq!(first.previous, None, "nothing ran before");
        first.event("the card pool: 3 cards\nand no more");
        first.event("closed");
        let second = Log::started(root.clone(), "Neue (Rust preview) 0.0.1");
        let last = second.previous.clone().expect("a run");
        assert!(last.closed);
        assert_eq!(last.session, first.session);
        assert_eq!(last.lines.len(), 3, "a line a moment: {:?}", last.lines);
        assert!(last.lines[1].ends_with("  the card pool: 3 cards and no more"));
        // The second never says it closed.
        let third = Log::started(root, "Neue (Rust preview) 0.0.1");
        assert!(!third.previous.as_ref().expect("a run").closed);
        assert_eq!(third.last_lines().len(), 5);
    }

    /// A log written whole at every line is another file each time, and by the end of a day a megabyte a line.
    #[cfg(unix)]
    #[test]
    fn a_line_is_added_to_the_log_and_the_rest_of_it_is_not_written_again() {
        use std::os::unix::fs::MetadataExt as _;
        let (_dir, root) = root();
        let log = Log::started(root.clone(), "one");
        let of = || std::fs::metadata(root.file_path(FILE).expect("its path")).expect("the log");
        let (file, size) = (of().ino(), of().len());
        log.event("two");
        assert_eq!((of().ino(), of().len()), (file, size + "2026-12-21 10:00:00  two\n".len() as u64));
    }

    #[test]
    fn a_line_is_kept_without_what_reads_as_a_key() {
        let (_dir, root) = root();
        let log = Log::started(root, "one");
        log.event("no answer from https://page.example/a?key=madeup0123456789&x=1\nJSON input: {\"a\": \"made up\"}");
        let said = log.last_lines().pop().expect("a line");
        assert!(said.ends_with("  no answer from https://page.example/\u{2026} JSON input: <left out>"), "{said}");
        log.event("asked with api_key=madeup0123456789abcdef and went on");
        let said = log.last_lines().pop().expect("a line");
        assert!(said.ends_with("  asked with api_key=<left out> and went on"), "{said}");
    }

    #[test]
    fn a_long_event_is_cut_and_stays_on_one_line() {
        let (_dir, root) = root();
        let log = Log::started(root, "one");
        log.event(&"a\nb".repeat(400));
        let last = log.last_lines().pop().expect("a line");
        assert_eq!(last.len(), "2026-12-21 10:00:00  ".len() + LINE, "{last}");
        assert!(last.ends_with("a ba ba b"), "{last}");
    }

    /// What went wrong names files, and a folder is named for its owner more often than not.
    #[test]
    fn this_computers_folders_are_not_in_a_line() {
        let (_dir, root) = root();
        let log = Log::started(root.clone(), "one");
        let place = root.describe();
        log.event(&format!("the art library: {place}/art/1.jpg: no space \u{b7} https://site.example/@ada/course"));
        let last = log.last_lines().pop().expect("a line");
        assert!(
            last.ends_with("  the art library: <data>/art/1.jpg: no space \u{b7} https://site.example/\u{2026}"),
            "{last}"
        );
    }

    /// Everything here is what this build's own standard library says of a text it could not take.
    #[test]
    fn what_rust_quotes_of_a_text_is_not_in_a_line() {
        for (said, kept) in [
            (r#"the deck: "a private word""#, "the deck: \"\u{2026}\""),
            (
                "assertion `left == right` failed\n  left: \"a private word\"\n right: \"\"",
                "assertion `left == right` failed   left: \"\u{2026}\"  right: \"\"",
            ),
            (
                r#"Custom { kind: Other, error: "a \"private\" word \\" } at 3"#,
                "Custom { kind: Other, error: \"\u{2026}\" } at 3",
            ),
            (r#"Err: "a private word, cut sho"#, "Err: \"\u{2026}"),
            (r#"Err: "a private word \"#, "Err: \"\u{2026}"),
            ("called `Option::unwrap()` on a `None` value", "called `Option::unwrap()` on a `None` value"),
        ] {
            let (_dir, root) = root();
            let log = Log::started(root, "one");
            log.event(said);
            let last = log.last_lines().pop().expect("a line");
            assert_eq!(&last[21..], kept, "{said}");
        }
        assert_eq!(unquoted(""), "");
        assert_eq!(unquoted(r#"""#), "\"\u{2026}");
    }

    #[test]
    fn a_log_past_its_size_is_put_aside_and_the_run_before_is_still_known() {
        let (_dir, root) = root();
        root.create_dir(FOLDER).expect("a folder");
        let before = format!(
            "2026-12-21 10:00:00  started \u{b7} one\n{}\n",
            "x".repeat(usize::try_from(LIMIT).expect("small"))
        );
        root.write(FILE, before.as_bytes()).expect("written");
        let log = Log::started(root.clone(), "two");
        assert_eq!(log.previous.as_ref().expect("a run").session, "2026-12-21 10:00:00");
        assert_eq!(root.read(BEFORE).expect("put aside").len(), before.len());
        assert!(root.read(FILE).expect("a new one").len() < 100);
        // A new log holding no run: the one before it is asked.
        root.write(FILE, b"").expect("emptied");
        assert_eq!(Log::started(root, "three").previous.expect("a run").session, "2026-12-21 10:00:00");
    }
}
