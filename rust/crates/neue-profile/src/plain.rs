//! What a system says of its own faults in a person's words (B1750): "No such file or directory (os error 2)" is the program talking. Those a
//! person is likeliest to meet have words of ours, asked for wherever a note or a dialog joins one to a sentence; the log keeps the system's.

/// What most often goes wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A file or a folder that is not there.
    Gone,
    /// The system does not let the app.
    Refused,
    /// A disk, or a quota, without room.
    Full,
    /// Something that another program has.
    Taken,
    /// No way to any network.
    Offline,
    /// An address that nobody knows: one written wrong, or looked up without a network.
    Unfound,
    /// A file larger than the disk or the system takes.
    Large,
}

/// What each is said with by Linux, the Mac and Android, by Windows in English, by the library's database and by Rust itself.
const SAID: &[(&str, Cause)] = &[
    ("No such file or directory", Cause::Gone),
    ("The system cannot find the file specified", Cause::Gone),
    ("The system cannot find the path specified", Cause::Gone),
    ("entity not found", Cause::Gone),
    ("Permission denied", Cause::Refused),
    ("permission denied", Cause::Refused),
    ("Operation not permitted", Cause::Refused),
    ("Read-only file system", Cause::Refused),
    ("Access is denied", Cause::Refused),
    ("attempt to write a readonly database", Cause::Refused),
    ("No space left on device", Cause::Full),
    ("Disk quota exceeded", Cause::Full),
    ("Disc quota exceeded", Cause::Full),
    ("There is not enough space on the disk", Cause::Full),
    ("database or disk is full", Cause::Full),
    ("no storage space", Cause::Full),
    ("The process cannot access the file because it is being used by another process", Cause::Taken),
    ("The process cannot access the file because another process has locked a portion of the file", Cause::Taken),
    ("Device or resource busy", Cause::Taken),
    ("Resource busy", Cause::Taken),
    ("Text file busy", Cause::Taken),
    ("database is locked", Cause::Taken),
    ("Network is unreachable", Cause::Offline),
    ("Network is down", Cause::Offline),
    ("No route to host", Cause::Offline),
    ("A socket operation was attempted to an unreachable network", Cause::Offline),
    ("A socket operation was attempted to an unreachable host", Cause::Offline),
    // No answer is a hall without a network; a no may as well be an address written wrong.
    ("failed to lookup address information: Temporary failure in name resolution", Cause::Offline),
    ("failed to lookup address information: Name or service not known", Cause::Unfound),
    ("failed to lookup address information: nodename nor servname provided, or not known", Cause::Unfound),
    ("failed to lookup address information", Cause::Unfound),
    ("No such host is known", Cause::Unfound),
    ("File too large", Cause::Large),
    ("The file size exceeds the limit allowed and cannot be saved", Cause::Large),
];

/// Windows' numbers, whose words are in the person's own language, each with the English ones above.
const WINDOWS: &[(i32, &str)] = &[
    (2, "The system cannot find the file specified"),
    (3, "The system cannot find the path specified"),
    (5, "Access is denied"),
    (32, "The process cannot access the file because it is being used by another process"),
    (33, "The process cannot access the file because another process has locked a portion of the file"),
    (39, "There is not enough space on the disk"),
    (112, "There is not enough space on the disk"),
    (223, "The file size exceeds the limit allowed and cannot be saved"),
    (1295, "There is not enough space on the disk"),
    (10051, "A socket operation was attempted to an unreachable network"),
    (11001, "No such host is known"),
    (10065, "A socket operation was attempted to an unreachable host"),
];

/// What Rust puts a system's number in, after its words.
const NUMBER: &str = " (os error ";

/// The English words of Windows' own number `number`.
pub(crate) fn of_windows(number: i32) -> Option<&'static str> {
    WINDOWS.iter().find(|(n, _)| *n == number).map(|(_, words)| *words)
}

impl Cause {
    /// What went wrong in `said`, the system's words alone or in a sentence of ours; none of anything but these.
    #[must_use]
    pub fn of(said: &str) -> Option<Self> {
        first(said).map(|(_, _, cause)| cause)
    }

    /// It in words that stand after "could not be read: ".
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Gone => "it is not there any more",
            Self::Refused => "this device does not let Neue use it",
            Self::Full => "the disk is full",
            Self::Taken => "another program is using it",
            Self::Offline => "this device is not online",
            Self::Unfound => "that address was not found: look at it, or at the connection",
            Self::Large => "it is too large",
        }
    }
}

/// The first of them in `said`: where it stands, how long it is, and what it is.
fn first(said: &str) -> Option<(usize, usize, Cause)> {
    let found = SAID.iter().filter_map(|(words, cause)| Some((said.find(words)?, words.len(), *cause)));
    // Of two at one place the longer, which says all of it.
    found.min_by_key(|(at, long, _)| (*at, usize::MAX - long))
}

/// Without the number `said` has at `at`, and the full stop before it, which is Windows'.
fn without_number(said: &str, at: usize) -> Option<String> {
    let rest = said[at..].strip_prefix(NUMBER)?;
    let (number, after) = rest.split_once(')')?;
    number.parse::<i32>().ok()?;
    let before = &said[..at];
    Some(format!("{}{after}", before.strip_suffix('.').unwrap_or(before)))
}

/// `said` with a system's words in it said as a person would, and no number of its faults. What else it says stands as it is.
#[must_use]
pub fn plain(said: &str) -> String {
    let mut words = said.to_string();
    let mut from = 0;
    while let Some(at) = words[from..].find(NUMBER).map(|at| at + from) {
        match without_number(&words, at) {
            Some(without) => words = without,
            None => from = at + NUMBER.len(),
        }
    }
    while let Some((at, long, cause)) = first(&words) {
        let (before, after) = (&words[..at], &words[at + long..]);
        // Of a disk without room it is not worth saying which file found it so.
        let before = before.strip_suffix(" cannot be used: ").filter(|_| cause == Cause::Full).map_or(before, unnamed);
        let begins = before.is_empty() || before.ends_with(". ");
        let (head, tail) = cause.words().split_at(1);
        let head = if begins { head.to_uppercase() } else { head.to_string() };
        words = format!("{before}{head}{tail}{after}");
    }
    words
}

/// `before` without the path in quotation marks that it ends with.
fn unnamed(before: &str) -> &str {
    let inside = before.strip_suffix('"');
    inside.and_then(|inside| inside.rfind('"')).map_or(before, |at| &before[..at])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_said_in_a_persons_words() {
        let of = |said: &str, plainly: &str| assert_eq!(plain(said), plainly);
        of(
            "gone.ydk could not be read: No such file or directory (os error 2)",
            "gone.ydk could not be read: it is not there any more",
        );
        of(
            "The deck was not saved: database or disk is full. It will be tried again.",
            "The deck was not saved: the disk is full. It will be tried again.",
        );
        of(
            "The plan was not saved: \"/home/made up/plans/x.json\" cannot be used: No space left on device",
            "The plan was not saved: the disk is full",
        );
        of(
            "a.ydk could not be saved: The process cannot access the file because it is being used by another process. (os error 32)",
            "a.ydk could not be saved: another program is using it",
        );
        of(
            "It could not be kept: \"x\" cannot be used: Permission denied",
            "It could not be kept: \"x\" cannot be used: this device does not let Neue use it",
        );
        of("It was not asked. Network is unreachable (os error 101).", "It was not asked. This device is not online.");
        of("File too large (os error 27)", "It is too large");
    }

    #[test]
    fn what_is_none_of_them_loses_its_number_alone() {
        assert_eq!(
            plain("x could not be read: Input/output error (os error 5)."),
            "x could not be read: Input/output error."
        );
        for said in
            ["Saved \u{201c}Made-up Dragons\u{201d}.", "Nothing (os errors) of it", "Nothing (os error x) of it", ""]
        {
            assert_eq!(plain(said), said);
        }
        assert_eq!(Cause::of("Input/output error"), None);
    }

    #[test]
    fn none_of_ours_is_taken_for_a_systems_and_every_windows_number_is_known() {
        for (words, cause) in SAID {
            assert_eq!((Cause::of(words), Cause::of(cause.words())), (Some(*cause), None), "{words}");
        }
        assert!(WINDOWS.iter().all(|(_, words)| SAID.iter().any(|(said, _)| said == words)));
    }
}
