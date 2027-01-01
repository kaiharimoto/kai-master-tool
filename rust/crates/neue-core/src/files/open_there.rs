//! Which computers have a data folder on a share open, as the folder itself says it (B1601, `docs/rust/handoff/r68a/opening-on-a-share.md`):
//! a small file for each computer, renewed by a clock while Neue is open there. And what a person is told by them. Rust alone: Kotlin's app
//! knows the lock and nothing of these.

use crate::ai::web::one_line;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::prep::dates;

/// How often an open Neue renews its own, in milliseconds.
pub const RENEWED_EVERY_MS: i64 = 20_000;
/// So many renewals of another computer's are waited for before it is taken to be closed, or asleep.
pub const WATCHED: u32 = 3;
/// Two that were open at once for longer than this each had a copy of its own. Two computers' clocks are seldom as far apart.
const CROSSED_MS: i64 = 600_000;
/// A file of a computer that closed is let go of after this.
const FORGOTTEN_MS: i64 = 30 * 86_400_000;
/// How many backups the computer keeps of the folder, and of how many earlier days the last one.
const NEWEST: usize = 5;
const DAYS: usize = 7;

/// One computer's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenThere {
    /// A made-up word for the computer: two of one name are two.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// A made-up word for this opening.
    pub run: String,
    /// When Neue was opened there, by its own clock, and when it last renewed this.
    pub opened: i64,
    /// The same.
    pub renewed: i64,
    /// Whether it was closed there, and not ended.
    pub closed: bool,
}

impl OpenThere {
    /// As it is written.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = Object::default();
        for (key, value) in [("id", &self.id), ("name", &self.name), ("run", &self.run)] {
            out.put(key, Element::string(value.as_str()));
        }
        for (key, value) in [("opened", self.opened), ("renewed", self.renewed)] {
            out.put(key, Element::literal(value.to_string()));
        }
        out.put("closed", Element::literal(self.closed.to_string()));
        json::to_text(&Element::Object(out))
    }

    /// Read back; none where it is no such file, or only half of one.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let of = json::parse_strict(text).ok()?;
        let of = of.as_object()?;
        let words = |key: &str| of.get(key).and_then(Element::content).map(str::to_string);
        let at = |key: &str| of.get(key).and_then(Element::long_or_null);
        Some(OpenThere {
            id: words("id").filter(|id| is_id(id))?,
            name: words("name")?,
            run: words("run")?,
            opened: at("opened")?,
            renewed: at("renewed")?,
            closed: words("closed")? == "true",
        })
    }

    /// What its file is called.
    #[must_use]
    pub fn file(&self) -> String {
        file(&self.id)
    }

    /// The same once it was closed long ago: nobody asks for it any more.
    #[must_use]
    pub fn is_forgotten(&self, now: i64) -> bool {
        self.closed && now.saturating_sub(self.renewed) > FORGOTTEN_MS
    }

    /// What the computer is called, as it stands in a sentence. The name came out of a file somebody else may have written.
    fn called(&self) -> String {
        if kotlin::is_blank(&self.name) { "another computer".to_string() } else { one_line::quoted(&self.name, 60) }
    }
}

/// What the file of the computer `id` is called.
#[must_use]
pub fn file(id: &str) -> String {
    format!("{id}.json")
}

/// Whether `id` may be a computer's: it names a file.
#[must_use]
pub fn is_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// Since when and until when `mine` and `theirs` were both open, where that was for too long to be two clocks that differ: then the lock kept
/// neither out, for each had a copy of the folder.
#[must_use]
pub fn both_open(mine: &OpenThere, theirs: &OpenThere) -> Option<(i64, i64)> {
    let (from, to) = (mine.opened.max(theirs.opened), mine.renewed.min(theirs.renewed));
    (to.saturating_sub(from) > CROSSED_MS).then_some((from, to))
}

/// A moment as this computer's person reads it.
#[derive(Debug, Clone, Copy)]
pub struct Here {
    /// Now.
    pub now: i64,
    /// How many minutes the zone is ahead of UTC.
    pub ahead: i32,
}

impl Here {
    fn says(self, at: i64) -> String {
        dates::short(at, self.ahead, Some(self.now))
    }
}

/// Another computer has the lock: `by` is its file, where one says so.
#[must_use]
pub fn taken(by: Option<&OpenThere>, here: Here) -> String {
    let whose = by.map_or("another computer".to_string(), OpenThere::called);
    let since = by.map_or(String::new(), |by| format!(" since {}", here.says(by.opened)));
    format!(
        "Neue is open on {whose}{since}, with this same folder on your network drive. Close it there first, then open Neue here. \
         Nothing was changed."
    )
}

/// The lock is ours, and another computer's file moves all the same.
#[must_use]
pub fn moves(theirs: &OpenThere) -> String {
    format!(
        "Neue is open on {} now, with this same folder on your network drive, and the drive let this computer have it too. Two at once \
         would lose work, so Neue did not open. Close it there first. Nothing was changed.",
        theirs.called()
    )
}

/// The lock is ours, and another computer's file, which was not closed, stands still: what is asked. Its two answers are [`STAYS`] and
/// [`OPENS`].
#[must_use]
pub fn stands_still(theirs: &OpenThere, here: Here) -> String {
    format!(
        "Neue was left open on {} with this same folder on your network drive. It last wrote there on {}.\n\nIf it is still open there, \
         close it first, or what is done on one of the two can be lost. A copy of your data was just made on this computer.",
        theirs.called(),
        here.says(theirs.renewed)
    )
}

/// What stands over that question.
#[must_use]
pub fn is_still_open(theirs: &OpenThere) -> String {
    format!("Is Neue still open on {}?", theirs.called())
}

/// The answer that stands ready.
pub const STAYS: &str = "Do not open";
/// The other one.
pub const OPENS: &str = "It is closed or asleep there";

/// This computer and another were both open from the first to the second moment, each with a copy of the folder of its own.
#[must_use]
pub fn were_both_open(theirs: &OpenThere, (from, to): (i64, i64), here: Here) -> String {
    format!(
        "Neue was open on this computer and on {} at the same time, from {} to {}. Each had a copy of the network folder, and only one \
         of the two libraries was kept. If something is missing, look in Backups & restore, also on that computer.",
        theirs.called(),
        here.says(from),
        here.says(to)
    )
}

/// The folder could not be locked at all.
pub const NO_LOCK: &str = "Neue could not hold its folder on the network drive for itself, so it did not open. Nothing was changed. Ask \
                           whoever looks after the drive whether it lets programs lock files.";

/// The copy on this computer could not be made.
#[must_use]
pub fn no_copy(why: &str) -> String {
    format!(
        "Your data is on a network drive, and Neue keeps a copy of it on this computer before it opens there. That copy could not be \
         made, so Neue did not open. Nothing was changed. It says: {why}"
    )
}

/// This computer's own file could not be written there.
#[must_use]
pub fn no_file(why: &str) -> String {
    format!(
        "Neue could not write in its folder on the network drive, so it did not open. Nothing of yours was changed. It says: {why}"
    )
}

/// What the window says while the copy on this computer is made.
#[must_use]
pub fn copies() -> [String; 3] {
    [
        "Making a copy of your data on this computer",
        "Your data is on a network drive, so Neue keeps a copy of it here before it opens.",
        "Nothing of yours is changed meanwhile. Close this window to stop.",
    ]
    .map(str::to_string)
}

/// What it says while another computer's file is watched.
#[must_use]
pub fn watches(theirs: &OpenThere) -> [String; 3] {
    [
        format!("Seeing whether Neue is still open on {}", theirs.called()),
        "It was left open there with this same folder on your network drive. This takes a minute.".to_string(),
        "Nothing of yours is changed meanwhile. Close this window to stop.".to_string(),
    ]
}

/// A moment as it stands in the name of a copy on this computer: `20270103-141000`.
#[must_use]
pub fn stamp(at: i64, ahead: i32) -> String {
    let here = at.saturating_add(i64::from(ahead) * 60_000);
    let s = here.rem_euclid(86_400_000) / 1_000;
    let day = dates::iso(here.div_euclid(86_400_000)).replace('-', "");
    format!("{day}-{:02}{:02}{:02}", s / 3_600, s % 3_600 / 60, s % 60)
}

/// Which of the copies on this computer are let go of, by their names, which begin with the moment each was made: `20270103-141000`. The
/// newest stay, the last of each of some earlier days, and whatever `never` names.
#[must_use]
pub fn let_go(names: &[String], never: &[String]) -> Vec<String> {
    let mut all: Vec<&String> = names.iter().collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    let day = |name: &str| name.get(..8).unwrap_or(name).to_string();
    let (newest, older) = all.split_at(NEWEST.min(all.len()));
    let mut days: Vec<String> = newest.iter().map(|name| day(name)).collect();
    days.dedup();
    let had = days.len();
    let mut out = Vec::new();
    for name in older {
        let of = day(name);
        let last_of_its_day = !days.contains(&of) && days.len() < had + DAYS;
        if last_of_its_day {
            days.push(of);
        } else if !never.contains(name) {
            out.push((*name).clone());
        }
    }
    out
}
