//! What this device remembers of the reports it wrote, `ai/run/nights.json`: in no sync and no backup. By it alone a report goes on where the
//! last one stopped, and a change may be undone from one: a file that came from elsewhere can say what it likes, and sets nothing going.

use super::report::{self, CHANGED, CREW, Line, Report, SWARM};
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The file under `<data>/ai/`.
pub const PATH: &str = "run/nights.json";
/// The most reports it remembers having written, and the most it remembers having shown.
pub const MOST: usize = 500;

kotlinx_class! {
    /// How far one record was told.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Mark {
        /// The number of its last entry told.
        "n" => pub n: i32,
        /// Of those after it, none from before this is told: it was not read as they were written, and how many there are was not known.
        "from" => pub from: i64 = i64::MIN,
        /// The numbers of those told as changed that could still be taken back then.
        "told" => pub told: Vec<i32> = Vec::new(),
    }
}

kotlinx_class! {
    /// How far a deck was told.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Reach {
        /// When its last report was made.
        "to" => pub to: i64 = 0,
        /// How far each record was told, by its own name ([`super::taking`]).
        "marks" => pub marks: Map<String, Mark> = Map(Vec::new()),
        /// The answers and the dropped questions of its tray that were told or stood before, each by its question and its moment; none where the
        /// tray was not there. They have no numbers, and one given on another device comes here later than it was given.
        "settled" => pub settled: Option<Vec<String>> = None,
    }
}

kotlinx_class! {
    /// One report this device wrote.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Wrote {
        /// Its file.
        "path" => pub path: String,
        /// The print of what was written.
        "print" => pub print: String,
    }
}

kotlinx_class! {
    /// All it remembers.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Own {
        /// Each deck's, by its id; under an empty one what belongs to none.
        "decks" => pub decks: Map<String, Reach> = Map(Vec::new()),
        /// What it wrote, the oldest first.
        "written" => pub written: Vec<Wrote> = Vec::new(),
        /// The files the person has been shown here, whoever wrote them.
        "seen" => pub seen: Vec<String> = Vec::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// None where it says nothing this version can read: whoever writes must not take that for an empty one.
#[must_use]
pub fn read(text: &str) -> Option<Own> {
    kotlinx::decode(text, &JSON).ok()
}

/// As it is written.
///
/// # Errors
///
/// Never, for what these classes hold.
pub fn encode(own: &Own) -> Result<String, Failure> {
    kotlinx::encode(own, &JSON)
}

fn last<T>(mut all: Vec<T>) -> Vec<T> {
    all.split_off(all.len().saturating_sub(MOST))
}

impl Own {
    /// How far `deck` was told; none before its first report here.
    #[must_use]
    pub fn reach(&self, deck: &str) -> Option<&Reach> {
        self.decks.0.iter().find(|(d, _)| d == deck).map(|(_, reach)| reach)
    }

    /// With `report`, written as `text`, which told its deck as far as `reach`. It is kept **before** the file is written: a night cut off
    /// between the two is one report too few and is seen to be, where the other way round it would be told twice.
    #[must_use]
    pub fn wrote(&self, report: &Report, text: &str, reach: Reach) -> Self {
        let mut next = self.clone();
        next.decks.0.retain(|(d, _)| *d != report.deck);
        next.decks.0.push((report.deck.clone(), reach));
        next.written.push(Wrote { path: report.path(), print: sha256::hex_text(text) });
        next.written = last(next.written);
        next
    }

    /// With the reports at `paths` shown to the person.
    #[must_use]
    pub fn saw(&self, paths: &[String]) -> Self {
        let mut next = self.clone();
        next.seen.retain(|p| !paths.contains(p));
        next.seen.extend(paths.iter().cloned());
        next.seen = last(next.seen);
        next
    }

    /// Without what was kept for `deck`, which was deleted.
    #[must_use]
    pub fn without(&self, deck: &str) -> Self {
        let of = format!("{}/", report::dir(deck));
        let mut next = self.clone();
        next.decks.0.retain(|(d, _)| d != deck);
        next.written.retain(|w| !w.path.starts_with(&of));
        next.seen.retain(|p| !p.starts_with(&of));
        next
    }

    /// Whether this device wrote `text` at `path`, letter for letter.
    #[must_use]
    pub fn is_mine(&self, path: &str, text: &str) -> bool {
        let print = sha256::hex_text(text);
        self.written.iter().any(|w| w.path == path && w.print == print)
    }

    /// Whether Undo may stand beside `line` of the report at `path`, which reads `text`. The store it is from then does it, by its own rule, and
    /// shows its own words of what is taken back.
    #[must_use]
    pub fn may_undo(&self, path: &str, text: &str, line: &Line) -> bool {
        line.part == CHANGED
            && line.from.n > 0
            && [CREW, SWARM].contains(&line.from.kind.as_str())
            && self.is_mine(path, text)
    }

    /// Those of `paths` the person has not been shown here.
    #[must_use]
    pub fn unseen<'a>(&self, paths: &'a [String]) -> Vec<&'a String> {
        paths.iter().filter(|p| !self.seen.contains(p)).collect()
    }
}
