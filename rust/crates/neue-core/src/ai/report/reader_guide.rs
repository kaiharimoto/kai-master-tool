//! `core/ai/report/ReaderGuide.kt`: a deck's guide written for people, structured. The book (`GuideBook`) is made of
//! its parts: a role and its cards, a line and its steps, a matchup's siding, how two cards find each other.
//!
//! Parity lane: `guide-book`.

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

kotlinx_class! {
    /// `ReaderGuide.Lesson`: a maxim that sticks, the card it is about, one number that proves it, and why.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Lesson {
        /// The maxim.
        "maxim" => pub maxim: String,
        /// The card it is about.
        "card" => pub card: String = String::new(),
        /// The number that proves it.
        "number" => pub number: String = String::new(),
        /// What the number is.
        "numberLabel" => pub number_label: String = String::new(),
        /// Why.
        "why" => pub why: String = String::new(),
        /// The picture that proves it: `odds`, `turn:N`, `line:N`, `engine`.
        "show" => pub show: String = String::new(),
    }
}

kotlinx_class! {
    /// `ReaderGuide.Edge`: one card finds another ("adds", "summons", "sets").
    #[derive(Debug, Clone, PartialEq)]
    pub struct Edge {
        /// The card that finds.
        "from" => pub from: String,
        /// The card found.
        "to" => pub to: String,
        /// How.
        "verb" => pub verb: String = String::new(),
    }
}

kotlinx_class! {
    /// `ReaderGuide.Role`: a group of cards doing one job.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Role {
        /// Its name.
        "name" => pub name: String,
        /// Its cards.
        "cards" => pub cards: Vec<RoleCard>,
    }
}

kotlinx_class! {
    /// `ReaderGuide.RoleCard`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RoleCard {
        /// The card, as printed.
        "card" => pub card: String,
        /// What it is for.
        "note" => pub note: String = String::new(),
        /// How many the deck runs; 0 when it is not said.
        "copies" => pub copies: i32 = 0,
    }
}

kotlinx_class! {
    /// `ReaderGuide.Line`: a combo or a turn, step by step, and the board it ends on.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Line {
        /// Its name.
        "name" => pub name: String,
        /// A word on it.
        "note" => pub note: String = String::new(),
        /// Its steps.
        "steps" => pub steps: Vec<Step>,
        /// What it ends on face up.
        "endBoard" => pub end_board: Vec<String> = Vec::new(),
        /// What it ends on set face down.
        "endSet" => pub end_set: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// `ReaderGuide.Step`: what a card does, when, what stops it and what to do then.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Step {
        /// The card.
        "card" => pub card: String,
        /// What it does.
        "action" => pub action: String,
        /// When: "Your Main Phase 1", "Their Main Phase 1".
        "phase" => pub phase: String = String::new(),
        /// The cards that stop it here.
        "stoppedBy" => pub stopped_by: Vec<String> = Vec::new(),
        /// What to do then.
        "ifStopped" => pub if_stopped: String = String::new(),
    }
}

kotlinx_class! {
    /// `ReaderGuide.Choke`: what stops the deck, and how to play around it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Choke {
        /// The card.
        "card" => pub card: String = String::new(),
        /// How to play around it.
        "text" => pub text: String,
    }
}

kotlinx_class! {
    /// `ReaderGuide.Side`: one matchup's siding.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Side {
        /// The matchup.
        "matchup" => pub matchup: String,
        /// What comes in, a name a copy.
        "sideIn" => pub side_in: Vec<String> = Vec::new(),
        /// What goes out.
        "sideOut" => pub side_out: Vec<String> = Vec::new(),
        /// Why.
        "why" => pub why: String = String::new(),
        /// The card of theirs that decides the game.
        "theirChoke" => pub their_choke: String = String::new(),
        /// Your plan, in one line.
        "plan" => pub plan: String = String::new(),
    }
}

kotlinx_class! {
    /// `ReaderGuide`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ReaderGuide {
        /// The deck.
        "deckName" => pub deck_name: String,
        /// Who played it and where.
        "subtitle" => pub subtitle: String = String::new(),
        /// What the deck does and why it wins.
        "pitch" => pub pitch: String,
        /// The deck by job.
        "roles" => pub roles: Vec<Role> = Vec::new(),
        /// The plan going first.
        "goingFirst" => pub going_first: Vec<String> = Vec::new(),
        /// The plan going second.
        "goingSecond" => pub going_second: Vec<String> = Vec::new(),
        /// Its lines.
        "lines" => pub lines: Vec<Line> = Vec::new(),
        /// What stops it.
        "chokePoints" => pub choke_points: Vec<Choke> = Vec::new(),
        /// How it sides.
        "siding" => pub siding: Vec<Side> = Vec::new(),
        /// Tips.
        "tips" => pub tips: Vec<String> = Vec::new(),
        /// Where it comes from.
        "sources" => pub sources: Vec<String> = Vec::new(),
        /// When it was written.
        "updatedAt" => pub updated_at: i64 = 0,
        /// Which version of Ai's notes it was written from.
        "notesHash" => pub notes_hash: String = String::new(),
        /// The one sentence to remember.
        "bigIdea" => pub big_idea: String = String::new(),
        /// Three lessons.
        "lessons" => pub lessons: Vec<Lesson> = Vec::new(),
        /// How the engine's cards find each other.
        "connections" => pub connections: Vec<Edge> = Vec::new(),
        /// "Before you pass".
        "checklist" => pub checklist: Vec<String> = Vec::new(),
    }
}

/// `ReaderGuide.json`: how a guide is read.
const JSON: Config = Config { ignore_unknown_keys: true, is_lenient: true, ..Config::DEFAULT };

/// `ReaderGuide.write`'s own configuration.
const WRITTEN: Config = Config { pretty_print: true, ..Config::DEFAULT };

/// Each name once, first mention first, the blank ones left out.
pub(crate) fn distinct(names: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// The names that are not blank, each once.
pub(crate) fn named_once(mut names: Vec<String>) -> Vec<String> {
    names.retain(|n| !kotlin::is_blank(n));
    distinct(names)
}

impl ReaderGuide {
    /// `cards()`: every card the guide names, first mention first.
    #[must_use]
    pub fn cards(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for r in &self.roles {
            out.extend(r.cards.iter().map(|c| c.card.clone()));
        }
        for l in &self.lines {
            for s in &l.steps {
                out.push(s.card.clone());
                out.extend(s.stopped_by.iter().cloned());
            }
            out.extend(l.end_board.iter().cloned());
            out.extend(l.end_set.iter().cloned());
        }
        out.extend(self.choke_points.iter().filter(|c| !kotlin::is_blank(&c.card)).map(|c| c.card.clone()));
        for s in &self.siding {
            out.extend(s.side_in.iter().cloned());
            out.extend(s.side_out.iter().cloned());
            out.push(s.their_choke.clone());
        }
        out.extend(self.lessons.iter().map(|l| l.card.clone()));
        for e in &self.connections {
            out.push(e.from.clone());
            out.push(e.to.clone());
        }
        named_once(out)
    }

    /// `isEmpty`: no pitch, no roles and no lines.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        kotlin::is_blank(&self.pitch) && self.roles.is_empty() && self.lines.is_empty()
    }
}

/// `ReaderGuide.read(text)`: the guide, or none for nothing, blank or a file that does not read.
#[must_use]
pub fn read(text: Option<&str>) -> Option<ReaderGuide> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &JSON).ok())
}

/// `ReaderGuide.write(guide)`.
///
/// # Errors
///
/// None that a guide can hold: it has no floats.
pub fn write(guide: &ReaderGuide) -> Result<String, Failure> {
    kotlinx::encode(guide, &WRITTEN)
}

/// `ReaderGuide.hashOf(notes)`: a short fingerprint of Ai's notes, over the trimmed text's UTF-16 units, in base 36.
#[must_use]
pub fn hash_of(notes: &str) -> String {
    let mut h = 1_469_598_103_934_665_603_i64.cast_unsigned();
    for unit in kotlin::trim(notes).encode_utf16() {
        h = (h ^ u64::from(unit)).wrapping_mul(1_099_511_628_211);
    }
    let mut digits: Vec<char> = Vec::new();
    loop {
        digits.push(u32::try_from(h % 36).ok().and_then(|d| char::from_digit(d, 36)).unwrap_or('0'));
        h /= 36;
        if h == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}
