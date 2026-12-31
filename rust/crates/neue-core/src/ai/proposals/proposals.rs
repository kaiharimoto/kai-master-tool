//! `core/ai/proposals/Proposals.kt`: a change Ai proposes to a deck, with why, the evidence it rests on and what it should
//! do. Kept in `ai/proposals/<deck>.json`: kai's stored data, read by every shape an older build wrote. It changes
//! nothing until the person applies it, and an applied one is held to the games played since at the version it made.
//!
//! Parity lane: `ai-proposals`.

use crate::ai::memory::ai_memory;
use crate::ai::{double_to_long, long_to_double};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::prep::matchup_ledger::{self, Difference};
use crate::prep::prep_model;
use crate::prep::test_stats::Rate;
use crate::stored::generated::TestGame;

/// `Proposal.VERSION`.
pub const VERSION: i32 = 1;
/// `Proposal.OPEN`.
pub const OPEN: &str = "open";
/// `Proposal.APPLIED`.
pub const APPLIED: &str = "applied";
/// `Proposal.DECLINED`.
pub const DECLINED: &str = "declined";

kotlinx_class! {
    /// `Proposal`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Proposal {
        /// Its id.
        "id" => pub id: String,
        /// The deck it is for.
        "deckId" => pub deck_id: String = String::new(),
        /// What it is called.
        "title" => pub title: String = String::new(),
        /// What to change.
        "ops" => pub ops: Vec<ProposalOp> = Vec::new(),
        /// Why.
        "why" => pub why: String = String::new(),
        /// What it rests on, in words.
        "evidence" => pub evidence: Vec<String> = Vec::new(),
        /// What it should do.
        "expect" => pub expect: Vec<Expect> = Vec::new(),
        /// When it was made.
        "at" => pub at: i64 = 0,
        /// [`OPEN`], [`APPLIED`] or [`DECLINED`].
        "state" => pub state: String = OPEN.to_string(),
        /// When the person decided.
        "decidedAt" => pub decided_at: Option<i64> = None,
        /// The deck's print before the change.
        "fromPrint" => pub from_print: Option<String> = None,
        /// And after it, when applied.
        "toPrint" => pub to_print: Option<String> = None,
        /// The shape's version.
        "version" => pub version: i32 = VERSION,
        /// What the person has said no to about its cards. Kotlin knows no such field: it reads past it, and writes the proposal without it.
        "beside" => pub beside: Option<Beside> = None,
    }
}

kotlinx_class! {
    /// The person's noes that a proposal's card shows beside it (`questions::cards`): nothing is refused for them.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Beside {
        /// The questions they said no to, by their ids in the deck's tray.
        "noes" => pub noes: Vec<String> = Vec::new(),
        /// Ai's word on how this is another. Empty where it gave none, which is shown.
        "unlike" => pub unlike: String = String::new(),
        /// One of them is to this very change, and it was proposed all the same in answer to a turn of the person's. **No more than that**: what they
        /// asked for in it code does not know, and the card does not say.
        "inAnswer" => pub in_answer: bool = false,
    }
}

kotlinx_class! {
    /// `ProposalOp`: one edit, as `edit_deck` takes it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ProposalOp {
        /// add, remove, set or move.
        "op" => pub op: String,
        /// The card.
        "card" => pub card: String,
        /// How many.
        "count" => pub count: Option<i32> = None,
        /// Where.
        "section" => pub section: Option<String> = None,
        /// Where to.
        "toSection" => pub to_section: Option<String> = None,
    }
}

kotlinx_class! {
    /// `Expect`: what a change should do.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Expect {
        /// What is measured.
        "metric" => pub metric: String,
        /// Before the change.
        "before" => pub before: Option<f64> = None,
        /// After it.
        "after" => pub after: Option<f64> = None,
        /// The low end of its range.
        "low" => pub low: Option<f64> = None,
        /// The high end.
        "high" => pub high: Option<f64> = None,
        /// "%", or the unit in words.
        "unit" => pub unit: String = "%".to_string(),
        /// What measured it: one of [`KINDS`].
        "kind" => pub kind: Option<String> = None,
        /// The comparison it was read from.
        "run" => pub run: Option<String> = None,
        /// What stands behind it: seed pairs, hands or games.
        "n" => pub n: Option<i32> = None,
    }
}

/// `Expect.SERIES`.
pub const SERIES: &str = "series";
/// `Expect.GOLDFISH`.
pub const GOLDFISH: &str = "goldfish";
/// `Expect.SHOOTOUT`.
pub const SHOOTOUT: &str = "shootout";
/// `Expect.GAMES`.
pub const GAMES: &str = "games";
/// `Expect.EXACT`.
pub const EXACT: &str = "exact";
/// `Expect.KINDS`.
pub const KINDS: &[&str] = &[SERIES, GOLDFISH, SHOOTOUT, GAMES, EXACT];

kotlinx_class! {
    /// `ProposalBook`: a deck's proposals, newest last.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ProposalBook {
        /// The deck.
        "deckId" => pub deck_id: String = String::new(),
        /// Its proposals.
        "proposals" => pub proposals: Vec<Proposal> = Vec::new(),
    }
}

impl ProposalBook {
    /// `put(p)`: `p` in place of the one with its id, last.
    #[must_use]
    pub fn put(&self, p: Proposal) -> Self {
        let mut proposals: Vec<Proposal> = self.proposals.iter().filter(|x| x.id != p.id).cloned().collect();
        proposals.push(p);
        Self { deck_id: self.deck_id.clone(), proposals }
    }

    /// `byId(id)`.
    #[must_use]
    pub fn by_id(&self, id: &str) -> Option<&Proposal> {
        self.proposals.iter().find(|p| p.id == id)
    }
}

/// `ProposalPaths.FOLDER`.
pub const FOLDER: &str = "proposals";

/// `ProposalPaths.of(deckId)`: the file under `<data>/ai/`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    let safe = ai_memory::safe_id(deck_id);
    format!("{FOLDER}/{}.json", if kotlin::is_blank(&safe) { "deck" } else { &safe })
}

/// `ProposalCodec.json`.
const JSON: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    pretty_print: true,
    ..Config::DEFAULT
};

/// `ProposalCodec.encode(b)`.
///
/// # Errors
///
/// An expectation that is not finite.
pub fn encode(b: &ProposalBook) -> Result<String, Failure> {
    kotlinx::encode(b, &JSON)
}

/// `ProposalCodec.decode(text)`: a broken or missing file reads as an empty book.
#[must_use]
pub fn decode(text: Option<&str>) -> ProposalBook {
    text.and_then(read_book).unwrap_or_else(|| ProposalBook { deck_id: String::new(), proposals: Vec::new() })
}

/// `ProposalCodec.read(text)`: none where it says nothing this version can read, for whoever must not take that for an empty
/// book.
#[must_use]
pub fn read_book(text: &str) -> Option<ProposalBook> {
    kotlinx::decode(text, &JSON).ok()
}

/// `Proposals.MARK`: the line that carries a proposal in `deck_propose`'s result.
pub const MARK: &str = "Proposal card: ";

/// `Proposals.embed(p)`.
///
/// # Errors
///
/// An expectation that is not finite.
pub fn embed(p: &Proposal) -> Result<String, Failure> {
    Ok(format!("{MARK}{}", kotlinx::encode(p, &JSON)?.replace('\n', "")))
}

/// `Proposals.read(content)`: the proposal a tool result carries, or none: its last.
#[must_use]
pub fn read(content: &str) -> Option<Proposal> {
    let line = kotlin::lines(content).into_iter().rev().find_map(|line| line.strip_prefix(MARK))?;
    kotlinx::decode(line, &JSON).ok()
}

/// `Proposals.opsWords(ops)`: the ops in words.
#[must_use]
pub fn ops_words(ops: &[ProposalOp]) -> String {
    let one = |o: &ProposalOp| {
        let n = o.count.unwrap_or(1);
        let elsewhere = |s: &&str| !kotlin::is_blank(s) && !kotlin::equals_ignore_case(s, "main");
        let place = o.section.as_deref().filter(elsewhere);
        let place = place.map(|s| format!(" ({})", kotlin::lowercase(s))).unwrap_or_default();
        let card = &o.card;
        match o.op.as_str() {
            "add" => format!("+{n} {card}{place}"),
            "remove" => format!("−{n} {card}{place}"),
            "set" => format!("{card} to {n}{place}"),
            "move" => {
                let to = o.to_section.as_deref().map_or_else(|| "another section".to_string(), kotlin::lowercase);
                format!("{card} to {to}")
            }
            op => format!("{op} {card}"),
        }
    };
    ops.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// `Proposals.expectWords(e)`: the unit on both ends of the range, so each end reads as a number.
#[must_use]
pub fn expect_words(e: &Expect) -> String {
    let v = |x: f64| number(x) + &e.unit;
    let moved = [e.before, e.after].into_iter().flatten().map(v).collect::<Vec<_>>().join(" → ");
    let range = match (e.low, e.high) {
        (Some(low), Some(high)) => format!(" ({}–{})", v(low), v(high)),
        _ => String::new(),
    };
    let of = |what: &str| e.n.map(|n| format!(", {n}{what}")).unwrap_or_default();
    let by = match e.kind.as_deref() {
        Some(SERIES) => " — simulated matches".to_string() + &of(" pairs"),
        Some(GOLDFISH) => " — the goldfish".to_string() + &of(" hands"),
        Some(SHOOTOUT) => " — judged hands".to_string() + &of(""),
        Some(GAMES) => " — your games".to_string() + &of(""),
        Some(EXACT) => " — exact odds".to_string(),
        _ => String::new(),
    };
    kotlin::trim(&format!("{}: {moved}{range}{by}", e.metric)).to_string()
}

/// `Proposals.claims(p)`: the proposal's claims as one text, for the evidence ledger to judge: why, and every number of
/// every expectation as a claim of its own.
#[must_use]
pub fn claims(p: &Proposal) -> String {
    let numbers = p.expect.iter().flat_map(expect_claims);
    let all = std::iter::once(p.why.clone()).chain(numbers).filter(|c| !kotlin::is_blank(c));
    all.collect::<Vec<_>>().join("\n")
}

/// `Proposals.expectClaims(e)`: each number of `e` on a line of its own, with its unit.
#[must_use]
pub fn expect_claims(e: &Expect) -> Vec<String> {
    [("before", e.before), ("after", e.after), ("low", e.low), ("high", e.high)]
        .into_iter()
        .filter_map(|(what, x)| x.map(|x| format!("{}, {what}: {}{}", e.metric, number(x), e.unit)))
        .collect()
}

/// A number as an expectation writes it: to a tenth, a whole number without its ".0".
#[allow(clippy::float_cmp)]
fn number(x: f64) -> String {
    let r = (x * 10.0).round_ties_even() / 10.0;
    let whole = double_to_long(r);
    if long_to_double(whole) == r { whole.to_string() } else { kotlin::double_to_string(r) }
}

/// `Proposals.Outcome`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    /// The rate at the version it came from.
    pub before: Rate,
    /// The rate at the one it made.
    pub after: Rate,
    /// The difference, while both have games.
    pub difference: Option<Difference>,
}

/// `Proposals.outcome(p, games)`: an applied proposal held to the games played since; none until either has games.
#[must_use]
pub fn outcome(p: &Proposal, games: &[TestGame]) -> Option<Outcome> {
    let (Some(from), Some(to)) = (&p.from_print, &p.to_print) else { return None };
    if p.state != APPLIED {
        return None;
    }
    let rate = |print: &String| {
        let decided = |g: &&TestGame| g.deck_print.as_ref() == Some(print) && g.result != prep_model::DRAW && marks(g);
        let of = |won: bool| {
            let n = games.iter().filter(decided).filter(|g| !won || g.result == prep_model::WIN).count();
            i32::try_from(n).unwrap_or(i32::MAX)
        };
        Rate { wins: of(true), games: of(false) }
    };
    let (before, after) = (rate(from), rate(to));
    (before.games != 0 || after.games != 0).then(|| Outcome {
        before,
        after,
        difference: matchup_ledger::difference(before, after),
    })
}

/// `Proposals.marks(g)`: whether a game may mark Ai's own suggestions: one against a person that Ai did not log itself.
#[must_use]
pub fn marks(g: &TestGame) -> bool {
    matchup_ledger::people(g) && g.by.as_deref() != Some(prep_model::BY_AI)
}

/// `Proposals.outcomeWords(o)`.
#[must_use]
pub fn outcome_words(o: &Outcome) -> String {
    let moved = o.difference.map(|d| format!("; {}", matchup_ledger::difference_words(d))).unwrap_or_default();
    format!(
        "Since: {}, against {} before{moved}.",
        matchup_ledger::rate_words(o.after),
        matchup_ledger::rate_words(o.before)
    )
}
