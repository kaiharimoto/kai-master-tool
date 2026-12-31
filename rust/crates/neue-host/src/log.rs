//! What the app was doing, written down (`:neue`'s `platform/DiagnosticLog.kt`): `<data>/logs/neue.log`, a line a moment
//! that matters, so the next launch can tell a run that ended as a program should from one that did not. A log that stops
//! with no "closed" was ended from outside, or crashed.
//!
//! Plain text, the app's own words, never a deck, a key or anything a page said: it is written to be sent. What reads as
//! a key or a login is left out of a line as it is written ([`key_scrub`]).
//!
//! A stamp is the person's own time, as Kotlin's is. For some months this app wrote UTC's, and those lines are still in the
//! files: which of the two a stamp is, is told by the version that wrote it and whose it was ([`Stamps`]), never by its look.
//!
//! Where it is not Kotlin's: this computer's folders are taken out of a line as it is written, where Kotlin takes them out only
//! of the file that is sent. So is whatever stands in quotes ([`unquoted`]). And the last run's lines begin with the one that
//! says what it was, however long it ran. What is written every minute is [`crate::health`]'s.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::crash::CrashEntry;
use neue_core::crash::crash_entry::crash_journal::{self, LastRun};
use neue_core::files::key_scrub;
use neue_core::files::path_scrub::PathScrub;
use neue_core::kotlin;
use neue_pages::library::civil;
use neue_profile::DataRoot;

use crate::crash;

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

/// How far a clock is ahead of UTC at a moment, both in milliseconds.
pub type Zone = fn(i64) -> i64;

/// The first version whose stamps are the person's own time: the first released with this.
const LOCAL_SINCE: (u32, u32, u32) = (2, 1, 0);
/// The Rust app's first versions beside Kotlin's, whose own numbers never came so far.
const BESIDE: (u32, u32, u32) = (1, 90, 0);

/// Whether what `version` wrote is stamped in UTC: the Rust app's own versions before [`LOCAL_SINCE`]. Kotlin's never were, and a
/// build that has no number is somebody's own, made today.
fn in_utc(version: &str) -> bool {
    let mut parts = version.splitn(3, '.').map(|part| part.parse::<u32>().ok());
    let mut next = || parts.next().flatten();
    let (Some(major), Some(minor), Some(patch)) = (next(), next(), next()) else { return false };
    let version = (major, minor, patch);
    let preview = major == 0 && version != (0, 0, 0);
    preview || (BESIDE..LOCAL_SINCE).contains(&version)
}

/// How the stamps of one version are read, on this computer.
#[derive(Clone, Copy)]
pub struct Stamps {
    utc: bool,
    zone: Zone,
}

/// What Kotlin's app says of its memory in a run's first line and in every minute's; this one has no heap to speak of. The way back
/// from the first version of this app is Kotlin's app under a number among this one's.
const KOTLINS: &str = "memory heap ";

impl Stamps {
    fn of(version: &str, kotlins: bool, zone: Zone) -> Self {
        Self { utc: in_utc(version) && !kotlins, zone }
    }

    /// As the run wrote them that began with `start`.
    #[must_use]
    pub fn of_run(start: &str, zone: Zone) -> Self {
        Self::of(&crash::version_named(start).unwrap_or_default(), start.contains(KOTLINS), zone)
    }

    /// As the run wrote them that `entry` is of.
    #[must_use]
    pub fn of_entry(entry: &CrashEntry, zone: Zone) -> Self {
        // A crash soon after a start has the last lines of the run before in its log, which may be another app's: its own begin
        // with the last start there, or are all of them where that is further back.
        let own = entry.log.iter().rposition(|line| starts(line)).unwrap_or(0);
        let kotlins =
            entry.system.contains("\u{b7} Java ") || entry.log[own..].iter().any(|line| line.contains(KOTLINS));
        Self::of(&entry.version, kotlins, zone)
    }

    /// The moment `stamp` was; none for words that are no stamp. An hour that a clock went through twice is the later one of the
    /// two that is not after `by`.
    #[must_use]
    pub fn moment(self, stamp: &str, by: i64) -> Option<i64> {
        const DAY: i64 = 86_400_000;
        let read = began(stamp)?;
        if self.utc {
            return Some(read);
        }
        let there = [read + DAY, read - DAY].map(|about| read - (self.zone)(about));
        let true_ones = || there.into_iter().filter(|at| at + (self.zone)(*at) == read);
        true_ones().filter(|at| *at <= by).max().or_else(|| true_ones().min()).or(Some(there[1]))
    }

    /// A line, or a stamp alone, in the person's time.
    #[must_use]
    pub fn here(self, line: &str) -> String {
        let Some((at, rest)) = line.split_at_checked(19).filter(|_| self.utc) else { return line.to_string() };
        began(at).map_or_else(|| line.to_string(), |at| stamp(at + (self.zone)(at)) + rest)
    }

    fn write(self, at: i64) -> String {
        stamp(if self.utc { at } else { at + (self.zone)(at) })
    }
}

/// Whether a line is a run's first.
fn starts(line: &str) -> bool {
    line.get(19..).is_some_and(|said| kotlin::trim(said).starts_with("started \u{b7}"))
}

/// The first line of the last run that `text` has the start of.
#[must_use]
pub fn last_start(text: &str) -> Option<&str> {
    kotlin::lines(text).into_iter().rfind(|line| starts(line))
}

/// `text` of a log with every stamp in the person's time. `before` is the first line of the run whose lines stand above its first
/// start; where that is not known they stay as they are.
#[must_use]
pub fn all_here(text: &str, before: Option<&str>, zone: Zone) -> String {
    let mut stamps = before.map(|start| Stamps::of_run(start, zone));
    let mut out = Vec::new();
    for line in kotlin::lines(text) {
        if starts(line) {
            stamps = Some(Stamps::of_run(line, zone));
        }
        out.push(stamps.map_or_else(|| line.to_string(), |stamps| stamps.here(line)));
    }
    out.join("\n")
}

/// The log's last lines that `entry` keeps, in the person's time: each run's by its own first line, and those above the first as
/// they are, unless they are the entry's own.
#[must_use]
pub fn entry_here(entry: &CrashEntry, zone: Zone) -> String {
    let lines = entry.log.join("\n");
    if entry.log.iter().any(|line| starts(line)) {
        return all_here(&lines, None, zone);
    }
    let stamps = Stamps::of_entry(entry, zone);
    entry.log.iter().map(|line| stamps.here(line)).collect::<Vec<_>>().join("\n")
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
    /// How its lines are stamped.
    stamps: Stamps,
    /// One line at a time.
    writing: Arc<Mutex<()>>,
}

impl Log {
    /// `started()`: the run before read, and this one's first line written: `about` is the app and the system in a line, and
    /// `zone` the person's.
    pub fn started(root: Arc<DataRoot>, about: &str, zone: Zone) -> Self {
        let read = |name: &str| root.read(name).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let last = |name: &str| read(name).and_then(|text| last_run(&text));
        let previous = last(FILE).or_else(|| last(BEFORE));
        let at = now();
        let scrub = Arc::new(neue_store::diagnostics::scrub(&root));
        // By its own version, whatever that is: a line is read as it was written.
        let stamps = Stamps::of_run(about, zone);
        let log = Log { root, session: stamps.write(at), previous, scrub, stamps, writing: Arc::default() };
        log.write(at, &format!("started \u{b7} {about}"));
        log
    }

    /// The folder it is kept in.
    pub(crate) fn root(&self) -> Arc<DataRoot> {
        Arc::clone(&self.root)
    }

    /// The person's zone, as it was begun with.
    pub(crate) fn zone(&self) -> Zone {
        self.stamps.zone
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
        let _ = self.root.append(FILE, format!("{}  {line}\n", self.stamps.write(at)).as_bytes());
    }
}

/// The last run in `text`. Of a long one only the last lines are kept, and the first of them is then its start, which says what
/// version it was.
fn last_run(text: &str) -> Option<LastRun> {
    let mut run = crash_journal::last_run(text)?;
    let start = last_start(text)?;
    if let Some(first) = run.lines.first_mut().filter(|first| *first != start) {
        *first = start.to_string();
    }
    Some(run)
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
        let first = Log::started(root.clone(), "Neue (Rust preview) 0.0.1", |_| 0);
        assert_eq!(first.previous, None, "nothing ran before");
        first.event("the card pool: 3 cards\nand no more");
        first.event("closed");
        let second = Log::started(root.clone(), "Neue (Rust preview) 0.0.1", |_| 0);
        let last = second.previous.clone().expect("a run");
        assert!(last.closed);
        assert_eq!(last.session, first.session);
        assert_eq!(last.lines.len(), 3, "a line a moment: {:?}", last.lines);
        assert!(last.lines[1].ends_with("  the card pool: 3 cards and no more"));
        // The second never says it closed.
        let third = Log::started(root, "Neue (Rust preview) 0.0.1", |_| 0);
        assert!(!third.previous.as_ref().expect("a run").closed);
        assert_eq!(third.last_lines().len(), 5);
    }

    /// A log written whole at every line is another file each time, and by the end of a day a megabyte a line.
    #[cfg(unix)]
    #[test]
    fn a_line_is_added_to_the_log_and_the_rest_of_it_is_not_written_again() {
        use std::os::unix::fs::MetadataExt as _;
        let (_dir, root) = root();
        let log = Log::started(root.clone(), "one", |_| 0);
        let of = || std::fs::metadata(root.file_path(FILE).expect("its path")).expect("the log");
        let (file, size) = (of().ino(), of().len());
        log.event("two");
        assert_eq!((of().ino(), of().len()), (file, size + "2026-12-21 10:00:00  two\n".len() as u64));
    }

    #[test]
    fn a_line_is_kept_without_what_reads_as_a_key() {
        let (_dir, root) = root();
        let log = Log::started(root, "one", |_| 0);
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
        let log = Log::started(root, "one", |_| 0);
        log.event(&"a\nb".repeat(400));
        let last = log.last_lines().pop().expect("a line");
        assert_eq!(last.len(), "2026-12-21 10:00:00  ".len() + LINE, "{last}");
        assert!(last.ends_with("a ba ba b"), "{last}");
    }

    /// What went wrong names files, and a folder is named for its owner more often than not.
    #[test]
    fn this_computers_folders_are_not_in_a_line() {
        let (_dir, root) = root();
        let log = Log::started(root.clone(), "one", |_| 0);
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
            let log = Log::started(root, "one", |_| 0);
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
        let log = Log::started(root.clone(), "two", |_| 0);
        assert_eq!(log.previous.as_ref().expect("a run").session, "2026-12-21 10:00:00");
        assert_eq!(root.read(BEFORE).expect("put aside").len(), before.len());
        assert!(root.read(FILE).expect("a new one").len() < 100);
        // A new log holding no run: the one before it is asked.
        root.write(FILE, b"").expect("emptied");
        assert_eq!(Log::started(root, "three", |_| 0).previous.expect("a run").session, "2026-12-21 10:00:00");
    }

    const HOUR: i64 = 3_600_000;
    /// A made-up place with summer time: five hours behind UTC, and four from 8 March 2026, 07:00 UTC, to 1 November, 06:00 UTC.
    const PLACE: Zone = |at| if (1_772_953_200_000..1_793_512_800_000).contains(&at) { -4 * HOUR } else { -5 * HOUR };

    #[test]
    fn whose_stamps_are_utcs_is_told_by_the_version() {
        for utc in ["0.0.7", "0.12.0", "1.90.0", "1.90.3", "2.0.0", "2.0.1", "2.0.99"] {
            assert!(in_utc(utc), "{utc}");
        }
        for here in ["1.3.9", "1.4.99", "1.89.9", "2.1.0", "2.1.1", "3.0.0", "0.0.0", "", "2.0", "2.0.0-made-up"] {
            assert!(!in_utc(here), "{here}");
        }
    }

    #[test]
    fn a_stamp_is_the_moment_it_was_in_summer_and_in_winter_and_over_the_change() {
        let new = Stamps::of("2.1.0", false, PLACE);
        let read = |stamp: &str, by: i64| new.moment(stamp, by).map(super::stamp);
        assert_eq!(read("2026-01-10 08:00:00", i64::MAX).as_deref(), Some("2026-01-10 13:00:00"));
        assert_eq!(read("2026-07-10 08:00:00", i64::MAX).as_deref(), Some("2026-07-10 12:00:00"));
        // The hour gone through twice: the later one, unless that is after what it belongs to.
        assert_eq!(read("2026-11-01 01:30:00", i64::MAX).as_deref(), Some("2026-11-01 06:30:00"));
        assert_eq!(read("2026-11-01 01:30:00", 1_793_512_800_000).as_deref(), Some("2026-11-01 05:30:00"));
        for at in [1_772_953_199_000, 1_772_953_200_000, 1_793_512_799_000, 1_793_512_800_000, 1_793_516_400_000] {
            assert_eq!(new.moment(&new.write(at), at), Some(at), "{at}");
        }
        assert_eq!(new.moment("no stamp", 0), None);
        assert_eq!(Stamps::of("1.90.3", false, PLACE).moment("1970-01-01 00:00:01", 0), Some(1_000), "as it stands");
    }

    #[test]
    fn a_line_is_the_persons_own_time() {
        let (_dir, root) = root();
        let from = now();
        let log = Log::started(root, "Neue Master Tool 2.1.0 \u{b7} here", |_| -5 * HOUR);
        log.event("said");
        let to = now();
        for line in log.last_lines() {
            let at = began(&line[..19]).expect("a stamp") + 5 * HOUR;
            assert!((from - 1_000..=to).contains(&at), "{line}");
        }
        assert_eq!(log.session, log.last_lines()[0][..19]);
    }

    /// Weeks of UTC stand in the log, and Kotlin's lines before them.
    #[test]
    fn a_log_of_three_kinds_of_run_is_read_in_one_time() {
        let text = "2026-12-20 11:59:00  above\n\
                    2026-12-20 12:00:00  started \u{b7} Neue Master Tool 1.3.9 \u{b7} one\n\
                    2026-12-20 12:01:00  closed\n\
                    2026-12-21 02:00:00  started \u{b7} Neue (Rust preview) 1.90.3 \u{b7} two\n\
                    2026-12-21 02:01:00  said\nno stamp\n\
                    2026-12-21 03:00:00  started \u{b7} Neue Master Tool 2.0.0 \u{b7} three\n\
                    2026-12-20 23:00:00  started \u{b7} Neue Master Tool 2.1.0 \u{b7} four";
        let times = |before: Option<&str>| {
            let read = all_here(text, before, PLACE);
            read.lines().map(|line| line.get(8..16).unwrap_or("-").to_string()).collect::<Vec<_>>()
        };
        let rest = ["20 12:00", "20 12:01", "20 21:00", "20 21:01", "-", "20 22:00", "20 23:00"];
        assert_eq!(times(None)[1..], rest);
        assert_eq!(times(None)[0], "20 11:59", "not known: as it is");
        assert_eq!(
            times(Some("2026-12-19 12:00:00  started \u{b7} Neue (Rust preview) 1.90.3 \u{b7} here"))[0],
            "20 06:59"
        );
        assert_eq!(last_start(text).and_then(crash::version_named).as_deref(), Some("2.1.0"));
        assert_eq!(last_start("2026-12-20 12:00:00  said"), None);
    }

    /// Kotlin's app put out again under a number among this one's.
    #[test]
    fn the_way_backs_lines_are_kotlins_whatever_its_number_is() {
        let of = |memory: &str| {
            format!("2026-12-20 12:00:00  started \u{b7} Neue Master Tool 2.0.1 \u{b7} here \u{b7} memory {memory}")
        };
        let (kotlins, ours) =
            (of("heap 90 of 4096 MB"), of(&crate::health::Memory::default().words(crate::health::HERE)));
        assert!(!ours.contains(KOTLINS), "{ours}");
        assert_eq!(all_here(&kotlins, None, PLACE), kotlins);
        assert_eq!(all_here(&ours, None, PLACE)[..19], *"2026-12-20 07:00:00");
        let entry = |system: &str, line: &str| CrashEntry {
            version: "2.0.1".into(),
            system: system.into(),
            log: vec![line.to_string()],
            ..CrashEntry::default()
        };
        assert!(Stamps::of_entry(&entry("Neue Master Tool 2.0.1 \u{b7} here", &ours), PLACE).utc);
        assert!(!Stamps::of_entry(&entry("Neue Master Tool 2.0.1 \u{b7} here \u{b7} Java 21.0.5", "said"), PLACE).utc);
        assert!(!Stamps::of_entry(&entry("Neue Master Tool 2.0.1 \u{b7} Android 15", &kotlins), PLACE).utc);
    }

    /// The first start after the switch crashes, with the Kotlin app's last minutes in the log still.
    #[test]
    fn the_run_before_does_not_say_whose_a_crash_is() {
        let kotlins = "2026-12-20 11:59:00  memory heap 90 of 4096 MB";
        let entry = |before: &[&str], version: &str, about: &str| CrashEntry {
            version: version.into(),
            log: before
                .iter()
                .map(ToString::to_string)
                .chain([format!("2026-12-20 17:00:00  started \u{b7} Neue Master Tool {version} \u{b7} {about}")])
                .chain(["2026-12-20 17:00:01  said".to_string()])
                .collect(),
            ..CrashEntry::default()
        };
        let ours = entry(&[kotlins, "2026-12-20 12:00:00  closed"], "2.0.0", "here");
        assert!(Stamps::of_entry(&ours, PLACE).utc);
        let read = entry_here(&ours, PLACE);
        let times: Vec<_> = read.lines().map(|line| &line[11..19]).collect();
        assert_eq!(times, ["11:59:00", "12:00:00", "12:00:00", "12:00:01"], "one time");
        assert!(!Stamps::of_entry(&entry(&[], "2.0.1", "memory heap 90 of 4096 MB"), PLACE).utc);
        // Its start further back than what is kept: all of it is its own.
        let long = CrashEntry { log: vec!["2026-12-20 17:00:01  said".into()], ..ours };
        assert_eq!(entry_here(&long, PLACE), "2026-12-20 12:00:01  said");
    }

    /// A line is written every minute, so what a run was is hours back before long.
    #[test]
    fn a_long_run_is_still_known_by_its_version() {
        let (_dir, root) = root();
        let first = Log::started(root.clone(), "Neue Master Tool 1.90.3 \u{b7} here", |_| 0);
        for n in 0..300 {
            first.event(&format!("minute {n}"));
        }
        let last = Log::started(root, "Neue Master Tool 2.1.0 \u{b7} here", |_| 0).previous.expect("a run");
        assert_eq!(last.lines.len(), crash_journal::LOG_LINES);
        assert_eq!(crash::version_of(&last.lines).as_deref(), Some("1.90.3"));
        assert!(last.lines[1].ends_with("minute 101") && last.lines[199].ends_with("minute 299"), "{:?}", last.lines);
    }
}
