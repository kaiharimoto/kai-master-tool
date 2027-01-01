//! `core/shootout/bench/ShootoutWriteUp.kt`: the results written into the deck's guide, from the computed numbers only,
//! each line with its proof, and writing again replacing the same target's.

use super::shootout_patterns::{self, lift_words, rate_words};
use super::shootout_results::{CALL_ALPHA, ShootoutResults, at};
use super::shootout_words as words;
use crate::ai::evidence::ledger::{Proof, Proven, Status};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::shootout::model::ratings::Estimate;
use crate::shootout::model::trial::Stratum;
use crate::shootout::whole;

/// `TOOL`: the evidence ledger's name for Shootout's numbers.
pub const TOOL: &str = "shootout";
/// `CARDS`: at most this many, the clearest calls.
pub const CARDS: usize = 6;

/// `WriteUpEntry`: one line for the guide, and the proof of its numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct WriteUpEntry {
    /// The line.
    pub text: String,
    /// Its proof.
    pub proof: Proof,
}

impl WriteUpEntry {
    /// `proven(now)`: computed, so checked.
    #[must_use]
    pub fn proven(&self, now: i64) -> Proven {
        Proven {
            entry: self.text.clone(),
            proofs: vec![self.proof.clone()],
            status: Status::Checked,
            checked_at: now,
            note: String::new(),
        }
    }
}

/// `mark(opponent)`: the words every line of a target ends with.
#[must_use]
pub fn mark(opponent: Option<&str>) -> String {
    match opponent {
        Some(o) => format!("(Shootout, against {o})"),
        None => "(Shootout, the deck alone)".to_string(),
    }
}

/// `isOurs(entry, opponent)`.
#[must_use]
pub fn is_ours(entry: &str, opponent: Option<&str>) -> bool {
    kotlin::trim_end(entry).ends_with(&mark(opponent))
}

/// What was read, and when: `entries`' arguments beside the results.
#[derive(Clone, Copy)]
pub struct About<'a> {
    /// The opponent's name.
    pub opponent: Option<&'a str>,
    /// A card's name.
    pub name: &'a dyn Fn(i32) -> String,
    /// The deck's id.
    pub deck: &'a str,
    /// The opponent deck's.
    pub opponent_deck: Option<&'a str>,
    /// The deck's print.
    pub print: &'a str,
    /// When.
    pub at: i64,
}

/// `entries(…)`: only what the results call.
#[must_use]
pub fn entries(r: &ShootoutResults, about: &About<'_>) -> Vec<WriteUpEntry> {
    let alone = about.opponent.is_none();
    let tail = mark(about.opponent);
    let mut said = matchup(r, alone);
    said.extend(cards(r, about));
    said.extend(patterns(r, alone));
    said.extend(plans(r, about));
    let entry = |s: Said| {
        let mut input = Object::default();
        input.put("deck", Element::string(about.deck));
        if let Some(id) = about.opponent_deck {
            input.put("opponent", Element::string(id));
        }
        input.put("number", Element::string(s.what));
        input.put("hands", Element::literal(r.fitted.to_string()));
        let proof = Proof {
            tool: TOOL.to_string(),
            input: json::to_text(&Element::Object(input)),
            excerpt: s.excerpt,
            at: about.at,
            deck: about.print.to_string(),
            library: String::new(),
            code: String::new(),
        };
        WriteUpEntry { text: format!("{} {tail}", s.text), proof }
    };
    said.into_iter().map(entry).collect()
}

/// One line: its words, the number it states and the words its proof keeps.
struct Said {
    text: String,
    what: String,
    excerpt: String,
}

impl Said {
    fn new(text: String, what: String, excerpt: String) -> Self {
        Self { text, what, excerpt }
    }
}

/// The win rates and the roll.
fn matchup(r: &ShootoutResults, alone: bool) -> Vec<Said> {
    let mut out = Vec::new();
    if !r.win_rates.is_empty() {
        let each: Vec<String> = r
            .strata
            .iter()
            .filter_map(|s| at(&r.win_rates, *s).map(|e| (s, e)))
            .map(|(s, e)| {
                let (low, high) = e.range95();
                format!("{}% {} (95 %: {} to {})", whole(e.value), words::place(*s), whole(low), whole(high))
            })
            .collect();
        let rates = each.join("; ");
        let what = if alone { "A real hand does what the deck wants" } else { "The matchup is won" };
        out.push(Said::new(
            format!(
                "Game plan: {what} {rates}, over real hands by their real odds, from {} of your judged hands.",
                r.fitted
            ),
            "win-rates".to_string(),
            rates,
        ));
    }
    if let Some(roll) = r.roll().filter(|roll| roll.choice().is_some()) {
        let said = words::roll(&roll);
        out.push(Said::new(format!("Game plan: {said}."), "roll".to_string(), said));
    }
    out
}

/// What the cards called are worth.
fn cards(r: &ShootoutResults, about: &About<'_>) -> Vec<Said> {
    let mut out = Vec::new();
    let mut called: Vec<i32> = Vec::new();
    for call in r.calls(CALL_ALPHA) {
        if called.contains(&call.card) || called.len() == CARDS {
            continue;
        }
        called.push(call.card);
        let e = &call.estimate;
        let cell = r.cards.iter().find(|c| c.card == call.card).and_then(|c| at(&c.cells, call.stratum));
        let range = format!("95 %: {}", words::ends(e));
        let about_points = whole(e.value.abs());
        let worth = if call.gains() {
            format!("is worth about +{about_points} points")
        } else {
            format!("costs about {about_points} points")
        };
        out.push(Said::new(
            format!(
                "Card roles: [[{}]] {worth} of win chance per copy in the opening hand {} ({range}), against the card \
                 the deck would deal instead, from {} hands.",
                (about.name)(call.card),
                words::place(call.stratum),
                cell.map_or(0, |c| c.trials)
            ),
            format!("card:{}:{}", call.card, call.stratum.name()),
            format!("{} ({range})", words::points(e.value)),
        ));
    }
    out
}

/// Two opening patterns a situation.
fn patterns(r: &ShootoutResults, alone: bool) -> Vec<Said> {
    let mut out = Vec::new();
    let patterns = shootout_patterns::called(&r.patterns, CALL_ALPHA);
    for s in &r.strata {
        let mut mine: Vec<_> = r
            .patterns
            .iter()
            .filter(|row| patterns.iter().any(|(key, at)| *key == row.pattern.key && at == s))
            .filter_map(|row| row.cell(*s).map(|c| (&row.pattern, c)))
            .collect();
        mine.sort_by(|a, b| b.1.lift.value.abs().total_cmp(&a.1.lift.value.abs()));
        for (p, c) in mine.into_iter().take(2) {
            let said = format!("{}, {}", rate_words(&c.rate), lift_words(c, alone));
            let wins = if alone { "do what the deck wants" } else { "win" };
            out.push(Said::new(
                format!(
                    "Game plan: {}, opening hands of “{}” {wins} {said}; {} of hands are, by their first five cards.",
                    first_upper(words::place(*s)),
                    p.words,
                    words::percent(c.share)
                ),
                format!("pattern:{}:{}", p.key, s.name()),
                said,
            ));
        }
    }
    out
}

/// The siding plans.
fn plans(r: &ShootoutResults, about: &About<'_>) -> Vec<Said> {
    let mut out = Vec::new();
    for plan in &r.plans {
        let turn = turn(plan.stratum);
        if let Some(e) = plan.yours.filter(Estimate::excludes_zero) {
            let adds = if e.value > 0.0 { "adds" } else { "costs" };
            out.push(Said::new(
                format!(
                    "Side deck: Your plan {turn} {adds} {} on the hands it leaves you, against keeping game one's deck.",
                    points(&e)
                ),
                format!("plan:mine:{}", plan.stratum.name()),
                points(&e),
            ));
        }
        if let Some(e) = plan.theirs.filter(Estimate::excludes_zero) {
            let costs = if e.value < 0.0 { "costs you" } else { "gives you" };
            out.push(Said::new(
                format!(
                    "Side deck: {}'s plan, you {turn}, {costs} {}, against their game one's deck.",
                    about.opponent.unwrap_or("Their"),
                    points(&e)
                ),
                format!("plan:theirs:{}", plan.stratum.name()),
                points(&e),
            ));
        }
    }
    out
}

fn first_upper(text: &str) -> String {
    let (first, rest) = text.split_at(1);
    format!("{}{rest}", first.to_ascii_uppercase())
}

fn turn(s: Stratum) -> &'static str {
    if s.going_first() { "going first" } else { "going second" }
}

fn points(e: &Estimate) -> String {
    format!("{} points (95 %: {})", whole(e.value.abs()), words::ends(e))
}
