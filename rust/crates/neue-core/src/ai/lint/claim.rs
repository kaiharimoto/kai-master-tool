//! What is held to a deck's rules: whatever Ai writes, as one shape, whichever door it comes in by.

use crate::ai::distinct;
use crate::ai::playbook::matchup_words;
use crate::ai::playbook::playbook::{Going, Kind, Play};
use crate::kotlin;
use crate::kotlinx_class;
use crate::siding::deck_siding::Turn;

/// Going first, as a rule and a claim say it. Nothing is said of either.
pub const FIRST: &str = "first";
/// Going second.
pub const SECOND: &str = "second";

kotlinx_class! {
    /// A siding plan in it.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Move {
        /// [`FIRST`], [`SECOND`] or nothing.
        "going" => pub going: String = String::new(),
        /// The cards that go out, by name.
        "out" => pub out: Vec<String> = Vec::new(),
        /// The cards that come in.
        "in" => pub into: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// Something Ai wrote, or the person said.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Claim {
        /// Its words, a field or a paragraph each.
        "texts" => pub texts: Vec<String> = Vec::new(),
        /// The cards it says it is about.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// The deck across, by name.
        "against" => pub against: String = String::new(),
        /// The same by its id in the library.
        "againstId" => pub against_id: String = String::new(),
        /// The turn all of it is for.
        "going" => pub going: String = String::new(),
        /// Its siding plans.
        "plans" => pub plans: Vec<Move> = Vec::new(),
        /// What it names as its sources.
        "sources" => pub sources: Vec<String> = Vec::new(),
        /// Whether a ruling that was looked up stands behind it: said by the app, never by the one who wrote it.
        "ruled" => pub ruled: bool = false,
        /// Whether a run of the engine proves it as it stands: the app's word too.
        "ran" => pub ran: bool = false,
        /// Whether it says what an opponent plays.
        "theirs" => pub theirs: bool = false,
    }
}

/// How a turn is written here.
#[must_use]
pub fn turn(turn: Option<Turn>) -> &'static str {
    match turn {
        Some(Turn::First) => FIRST,
        Some(Turn::Second) => SECOND,
        None => "",
    }
}

/// An entry of the playbook, or one about to be. `ruled`: whether the app saw a ruling looked up for it.
#[must_use]
pub fn of_play(p: &Play, ruled: bool) -> Claim {
    let steps = p.steps.iter().map(|s| format!("{}: {}. {}", s.card, s.action, s.result));
    let own = [&p.title, &p.body, &p.situation, &p.choice, &p.why, &p.end_board].into_iter().cloned();
    let texts: Vec<String> = own.chain(steps).chain(p.through.iter().chain(&p.weak_to).cloned()).collect();
    let plans = if p.kind == Kind::Matchup { matchup_words::plans(&texts.join("\n")) } else { Vec::new() };
    let going = match p.going {
        Going::First => FIRST,
        Going::Second => SECOND,
        Going::Either => "",
    };
    let plan = |w: &matchup_words::Written| Move {
        going: if w.turn.is_some() { turn(w.turn) } else { going }.to_string(),
        out: w.out.clone(),
        into: w.into.clone(),
    };
    Claim {
        plans: plans.iter().map(plan).collect(),
        texts: texts.into_iter().filter(|t| !kotlin::is_blank(t)).collect(),
        cards: p.all_cards(),
        against: p.against.clone(),
        against_id: p.against_id.clone(),
        going: going.to_string(),
        sources: p.sources.iter().map(|s| s.ref_.clone()).collect(),
        ruled,
        ran: p.checked(),
        theirs: matchup_words::about_them(p),
    }
}

/// A siding plan, with the reason written beside it.
#[must_use]
pub fn of_plan((against_id, against): (&str, &str), plan: Move, why: &str) -> Claim {
    Claim {
        texts: Some(why).filter(|w| !kotlin::is_blank(w)).map(String::from).into_iter().collect(),
        cards: distinct(plan.out.iter().chain(&plan.into).cloned()),
        against: against.to_string(),
        against_id: against_id.to_string(),
        going: plan.going.clone(),
        plans: vec![plan],
        ..Claim::default()
    }
}

/// Words alone: a paragraph of a guide, or what the person said.
#[must_use]
pub fn of_words(texts: Vec<String>, cards: Vec<String>) -> Claim {
    Claim { texts, cards, ..Claim::default() }
}
