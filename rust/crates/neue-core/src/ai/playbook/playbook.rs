//! `core/ai/playbook/Playbook.kt`: what Ai knows about how a deck is played, as data: a line card by card, a decision, a
//! card's role, a matchup, a principle, a ruling, each with where it was learned. Kept as `ai/playbooks/<deck>.json`:
//! kai's stored data, read by every shape an older build wrote.
//!
//! "Verified" is what a run proved and nothing else: [`Play::trust`] reads a verified nothing checked as inferred, and
//! [`Play::checked`] holds a run to the entry it ran ([`line_print`]).
//!
//! Parity lane: `ai-playbook`.

use crate::ai::memory::ai_memory;
use crate::ai::web::one_line;
use crate::ai::{distinct, units};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::{kotlinx_class, kotlinx_enum};

kotlinx_class! {
    /// `Playbook`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Playbook {
        /// The deck it is of.
        "deckId" => pub deck_id: String,
        /// Its entries.
        "entries" => pub entries: Vec<Play> = Vec::new(),
        /// The next entry's number: ids are never reused.
        "next" => pub next: i32 = 1,
        /// Where an entry Sleep merged away lives now: its id to its successor's.
        "forwards" => pub forwards: Map<String, String> = Map::default(),
    }
}

impl Playbook {
    /// `Playbook(deckId)`: an empty one.
    #[must_use]
    pub fn new(deck_id: &str) -> Self {
        Self { deck_id: deck_id.to_string(), entries: Vec::new(), next: 1, forwards: Map::default() }
    }

    /// `entry(id)`: the entry `id` names, case and the space round it aside.
    #[must_use]
    pub fn entry(&self, id: &str) -> Option<&Play> {
        let wanted = kotlin::trim(id);
        self.entries.iter().find(|e| kotlin::equals_ignore_case(&e.id, wanted))
    }

    /// `forward(id)`: the id that holds `id` now, followed to the end; a loop is stopped, never followed.
    #[must_use]
    pub fn forward(&self, id: &str) -> String {
        let mut at = id.to_string();
        let mut seen: Vec<String> = Vec::new();
        loop {
            let Some((_, next)) = self.forwards.0.iter().find(|(k, _)| *k == at) else { return at };
            if seen.contains(&at) {
                return at;
            }
            seen.push(std::mem::replace(&mut at, next.clone()));
        }
    }

    /// `with(play)`: `play` in place of the entry with its id.
    #[must_use]
    pub fn with(&self, play: &Play) -> Self {
        Self {
            entries: self.entries.iter().map(|e| if e.id == play.id { play.clone() } else { e.clone() }).collect(),
            ..self.clone()
        }
    }

    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.entries.len()
    }
}

kotlinx_enum! {
    /// `Play.Kind`.
    pub enum Kind {
        /// A line, card by card.
        Line = "LINE",
        /// A situation, a choice and why.
        Decision = "DECISION",
        /// A card's role.
        Card = "CARD",
        /// A deck it is against.
        Matchup = "MATCHUP",
        /// A principle.
        Principle = "PRINCIPLE",
        /// A ruling.
        Ruling = "RULING",
    }
}

impl Kind {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Decision => "decision",
            Self::Card => "card",
            Self::Matchup => "matchup",
            Self::Principle => "principle",
            Self::Ruling => "ruling",
        }
    }

    /// `Kind.of(word)`: by its word or its name, case and the space round it aside.
    #[must_use]
    pub fn of(word: Option<&str>) -> Option<Self> {
        let wanted = kotlin::trim(word?);
        Self::ENTRIES.iter().copied().find(|k| {
            kotlin::equals_ignore_case(k.word(), wanted) || kotlin::equals_ignore_case(k.serial_name(), wanted)
        })
    }
}

kotlinx_enum! {
    /// `Play.Going`.
    pub enum Going {
        /// Going first.
        First = "FIRST",
        /// Going second.
        Second = "SECOND",
        /// Either.
        Either = "EITHER",
    }
}

impl Going {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Second => "second",
            Self::Either => "either",
        }
    }

    /// `Going.of(word)`: either, for a word that is none.
    #[must_use]
    pub fn of(word: Option<&str>) -> Self {
        let wanted = word.map(kotlin::trim);
        let found = Self::ENTRIES.iter().copied();
        found
            .into_iter()
            .find(|g| wanted.is_some_and(|w| kotlin::equals_ignore_case(g.word(), w)))
            .unwrap_or(Self::Either)
    }
}

kotlinx_enum! {
    /// `Play.Confidence`: how Ai knows it.
    pub enum Confidence {
        /// The author said so.
        Stated = "STATED",
        /// A replay showed it.
        Shown = "SHOWN",
        /// Ai worked it out.
        Inferred = "INFERRED",
        /// The engine or a tool proved it.
        Verified = "VERIFIED",
    }
}

impl Confidence {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Stated => "stated",
            Self::Shown => "shown",
            Self::Inferred => "inferred",
            Self::Verified => "verified",
        }
    }

    /// `Confidence.of(word)`: the confidence it says; a word that is none of them claims nothing, so it is Ai's own inference
    /// (B1398).
    #[must_use]
    pub fn of(word: Option<&str>) -> Self {
        let wanted = word.map(kotlin::trim);
        let found = Self::ENTRIES.iter().copied();
        found
            .into_iter()
            .find(|c| wanted.is_some_and(|w| kotlin::equals_ignore_case(c.word(), w)))
            .unwrap_or(Self::Inferred)
    }
}

kotlinx_class! {
    /// `Play`: one entry.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Play {
        /// Its id, `line-7`.
        "id" => pub id: String,
        /// What it is.
        "kind" => pub kind: Kind,
        /// What a player calls it.
        "title" => pub title: String,
        /// The whole of it, in Ai's words.
        "body" => pub body: String = String::new(),
        /// Every card it is about, by exact name.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// A line: the cards the hand must hold to start it.
        "needs" => pub needs: Vec<String> = Vec::new(),
        /// A line: its steps, in order.
        "steps" => pub steps: Vec<Step> = Vec::new(),
        /// A line: the board it ends on.
        "endBoard" => pub end_board: String = String::new(),
        /// A line: the interruptions it plays through.
        "through" => pub through: Vec<String> = Vec::new(),
        /// What stops it.
        "weakTo" => pub weak_to: Vec<String> = Vec::new(),
        /// A decision: when it comes up.
        "situation" => pub situation: String = String::new(),
        /// A decision: what to do.
        "choice" => pub choice: String = String::new(),
        /// Why.
        "why" => pub why: String = String::new(),
        /// A matchup: the deck it is against.
        "against" => pub against: String = String::new(),
        /// The turn it is for.
        "going" => pub going: Going = Going::Either,
        /// Where it was learned.
        "sources" => pub sources: Vec<Source> = Vec::new(),
        /// How Ai says it knows it.
        "confidence" => pub confidence: Confidence = Confidence::Stated,
        /// When it was last written.
        "updatedAt" => pub updated_at: i64 = 0,
        /// The library deck [`Self::against`] means, by id.
        "againstId" => pub against_id: String = String::new(),
        /// The run that proved it: only a tool sets it.
        "check" => pub check: Option<Check> = None,
    }
}

impl Play {
    /// `Play(id, kind, title)`: everything else at its default.
    #[must_use]
    pub fn new(id: &str, kind: Kind, title: &str) -> Self {
        Self {
            id: id.to_string(),
            kind,
            title: title.to_string(),
            body: String::new(),
            cards: Vec::new(),
            needs: Vec::new(),
            steps: Vec::new(),
            end_board: String::new(),
            through: Vec::new(),
            weak_to: Vec::new(),
            situation: String::new(),
            choice: String::new(),
            why: String::new(),
            against: String::new(),
            going: Going::Either,
            sources: Vec::new(),
            confidence: Confidence::Stated,
            updated_at: 0,
            against_id: String::new(),
            check: None,
        }
    }

    /// `trust`: how sure an entry really is. A verified nothing checked is read as inferred.
    #[must_use]
    pub fn trust(&self) -> Confidence {
        if self.unchecked() { Confidence::Inferred } else { self.confidence }
    }

    /// `checked`: whether the run proves the entry as it stands. A run of before the print proves any kind but a decision.
    #[must_use]
    pub fn checked(&self) -> bool {
        self.check
            .as_ref()
            .is_some_and(|c| (kotlin::is_blank(&c.entry) && self.kind != Kind::Decision) || c.entry == line_print(self))
    }

    /// `unchecked`: whether the entry claims verified without the run behind it.
    #[must_use]
    pub fn unchecked(&self) -> bool {
        self.confidence == Confidence::Verified && !self.checked()
    }

    /// It with every field but its body on one line, as it is given out: one that is stored or came by a sync may hold a line end where a
    /// newer one is let in without.
    #[must_use]
    pub fn on_lines(&self) -> Self {
        let one = |text: &String| one_line::joined(text);
        let all = |list: &[String]| list.iter().map(one).collect();
        let step = |s: &Step| Step { card: one(&s.card), action: one(&s.action), result: one(&s.result) };
        Self {
            title: one(&self.title),
            cards: all(&self.cards),
            needs: all(&self.needs),
            steps: self.steps.iter().map(step).collect(),
            end_board: one(&self.end_board),
            through: all(&self.through),
            weak_to: all(&self.weak_to),
            situation: one(&self.situation),
            choice: one(&self.choice),
            why: one(&self.why),
            against: one(&self.against),
            sources: self.sources.iter().map(|s| Source { ref_: one(&s.ref_), note: one(&s.note) }).collect(),
            ..self.clone()
        }
    }

    /// `allCards`: every card the entry touches, each once: what it is about, what it needs, what its steps use.
    #[must_use]
    pub fn all_cards(&self) -> Vec<String> {
        let all = self.cards.iter().chain(&self.needs).chain(self.steps.iter().map(|s| &s.card));
        distinct(all.filter(|c| !kotlin::is_blank(c)).map(|c| kotlin::trim(c).to_string()))
    }
}

kotlinx_class! {
    /// `Step`: one of a line's steps.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Step {
        /// The card that acts.
        "card" => pub card: String,
        /// What is done with it.
        "action" => pub action: String,
        /// What the step leaves.
        "result" => pub result: String = String::new(),
    }
}

kotlinx_class! {
    /// `Check`: a run that proved an entry. Set by the app, never by the model.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Check {
        /// The tool that ran it.
        "tool" => pub tool: String,
        /// When.
        "at" => pub at: i64,
        /// Its seed, when it had one.
        "seed" => pub seed: Option<i64> = None,
        /// What it found, in words.
        "note" => pub note: String = String::new(),
        /// The entry's print when it ran ([`line_print`]).
        "entry" => pub entry: String = String::new(),
        /// The deck's print when it ran.
        "deck" => pub deck: String = String::new(),
        /// The effects' print when it ran.
        "library" => pub library: String = String::new(),
        /// Whether it ran going first.
        "first" => pub first: Option<bool> = None,
        /// The cards whose scripts the run used.
        "cards" => pub cards: Vec<i32> = Vec::new(),
    }
}

/// `Check.ENGINE`.
pub const ENGINE: &str = "engine";
/// `Check.MAPPER`.
pub const MAPPER: &str = "mapper";
/// `Check.GOLDFISH`.
pub const GOLDFISH: &str = "goldfish";

kotlinx_class! {
    /// `Source`: where an entry was learned.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Source {
        /// A chapter's section, a replay's game and turn, the person, Ai's own study.
        "ref" => pub ref_: String,
        /// A note on it.
        "note" => pub note: String = String::new(),
    }
}

/// `LinePrint`'s `n`: lower case, every run of the pattern's white space one space.
fn spaced_out(s: &str) -> String {
    kotlin::lowercase(s)
        .split([' ', '\t', '\n', '\u{b}', '\u{c}', '\r'])
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `LinePrint.of(p)`: what a run proves of an entry, as one short print: its needs, its steps' cards and actions, its end
/// board and its going, case and spacing aside; a decision's situation and choice too.
#[must_use]
pub fn line_print(p: &Play) -> String {
    let mut canon = format!("{}|", p.kind.word());
    let mut needs: Vec<String> = p.needs.iter().map(|n| spaced_out(n)).collect();
    needs.sort_by(|a, b| kotlin::compare(a, b));
    for need in needs {
        canon.push_str(&need);
        canon.push(';');
    }
    canon.push('|');
    for s in &p.steps {
        canon.push_str(&spaced_out(&s.card));
        canon.push('>');
        canon.push_str(&spaced_out(&s.action));
        canon.push(';');
    }
    canon.push('|');
    canon.push_str(&spaced_out(&p.end_board));
    canon.push('|');
    canon.push_str(p.going.word());
    if p.kind == Kind::Decision {
        canon.push('|');
        canon.push_str(&spaced_out(&p.situation));
        canon.push('|');
        canon.push_str(&spaced_out(&p.choice));
    }
    // FNV-1a, 64 bits, over the text's UTF-16 units.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for unit in units(&canon) {
        h = (h ^ u64::from(unit)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// `PlaybookPaths.DIR`.
pub const DIR: &str = "playbooks";

/// `PlaybookPaths.of(deckId)`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("{DIR}/{}.json", ai_memory::safe_id(deck_id))
}

/// `PlaybookCodec.json`: unknown keys skipped, defaults left out, lenient, a value it does not know read as the
/// default, four spaces a level.
const JSON: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    pretty_print: true,
    ..Config::DEFAULT
};

/// `PlaybookCodec.read(text, deckId)`: the playbook `text` holds; an empty one when there is none yet, none when it
/// cannot be read, which is never written over.
#[must_use]
pub fn read(text: Option<&str>, deck_id: &str) -> Option<Playbook> {
    match text {
        Some(t) if !kotlin::is_blank(t) => kotlinx::decode(t, &JSON).ok(),
        _ => Some(Playbook::new(deck_id)),
    }
}

/// `PlaybookCodec.write(book)`.
///
/// # Errors
///
/// None that a playbook can hold: it has no floats.
pub fn write(book: &Playbook) -> Result<String, Failure> {
    kotlinx::encode(book, &JSON)
}
