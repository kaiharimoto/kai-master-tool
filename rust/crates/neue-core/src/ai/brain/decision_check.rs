//! `core/ai/brain/DecisionCheck.kt`: a decision entry judged by the misplay finder at moments the app's code finds, never
//! moments Ai picks: how its choice fared at each, and the state they give it.
//!
//! Parity lanes: `ai-line-check`, and `misplay-review` for the moments and what is weighed at each.

use std::sync::LazyLock;

use crate::ai::playbook::playbook::{Going, Play};
use crate::duel::Thrown;
use crate::duel::ai::duel_position;
use crate::duel::coach::decisions::{self, Decision};
use crate::duel::coach::misplay_rate::judged as is_judged;
use crate::duel::coach::review::Judged;
use crate::duel::coach::win_chance;
use crate::duel::log::{DuelGame, DuelRecord};
use crate::duel::text::command::{self, Parsed};
use crate::duel::verbs::DuelCatalog;
use crate::kotlin;
use crate::kotlin::random::Random;
use crate::kotlin::regex::Regex;

use super::brain_items::BrainState;

/// `DecisionCheck.MOST`: the most moments judged.
pub const MOST: usize = 8;
/// `DecisionCheck.FEWEST`: fewer moments, or fewer judged, and the entry cannot be checked.
pub const FEWEST: usize = 3;

/// `DecisionCheck.Moment`: a decision of the deck's own seat in a replay.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moment {
    /// `replay`.
    pub replay: String,
    /// `at`.
    pub at: usize,
    /// `seat`.
    pub seat: i32,
}

/// `DecisionCheck.Outcome`: how the choice fared at a moment: within an inaccuracy, a miss on a complete search, or
/// neither, not judged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// `moment`.
    pub moment: Moment,
    /// `within`.
    pub within: bool,
    /// `missed`.
    pub missed: bool,
    /// `why`: why it was not judged.
    pub why: String,
}

/// `DecisionCheck.Reading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// `state`.
    pub state: BrainState,
    /// `why`.
    pub why: String,
    /// `found`.
    pub found: usize,
    /// `judged`.
    pub judged: usize,
    /// `within`.
    pub within: usize,
}

/// `DecisionCheck.always(p)`: "always" or "never" asks every judged moment; anything else asks most.
#[must_use]
pub fn always(p: &Play) -> bool {
    static ALWAYS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(always|never|every time)\b", true));
    ALWAYS.contains_match_in(&format!("{} {} {} {}", p.title, p.body, p.choice, p.why))
}

/// `DecisionCheck.verdict(always, found, outcomes)`: the entry's state from its outcomes over `found` moments.
#[must_use]
pub fn verdict(always: bool, found: usize, outcomes: &[Outcome]) -> Reading {
    let judged = outcomes.iter().filter(|o| o.within || o.missed).count();
    let within = outcomes.iter().filter(|o| o.within).count();
    let missed = outcomes.iter().filter(|o| o.missed).count();
    let words = format!("within an inaccuracy at {within} of {judged} moments judged");
    let (state, why) = if found < FEWEST {
        let s = if found == 1 { "" } else { "s" };
        (BrainState::Uncheckable, format!("{found} moment{s} seen in your replays"))
    } else if judged < FEWEST {
        (BrainState::Uncheckable, format!("{judged} of {found} moments could be judged"))
    } else if always && missed > 0 {
        (BrainState::Contradicted, format!("{words}; it says always"))
    } else if always || within * 2 > judged {
        (BrainState::Measured, words)
    } else if missed * 2 >= judged {
        (BrainState::Contradicted, format!("{words}; most of the time it was not"))
    } else {
        (BrainState::Uncheckable, words)
    };
    Reading { state, why, found, judged, within }
}

/// The words of a moment its choice does not read at.
const NOT_A_MOVE: &str = "its choice is not a move there";

/// `moments(p, deck, records, catalog, seed)`: where the deck's seat decided with every card the entry names in its sight;
/// past [`MOST`], a seeded choice of them, never Ai's.
///
/// # Errors
///
/// A record the table does not read.
pub fn moments(
    p: &Play,
    deck: &str,
    records: &[(String, DuelRecord)],
    catalog: &dyn DuelCatalog,
    seed: i64,
) -> Result<Vec<Moment>, Thrown> {
    let named: Vec<String> =
        p.cards.iter().map(|c| kotlin::lowercase(kotlin::trim(c))).filter(|c| !c.is_empty()).collect();
    let mut by_id: Vec<&(String, DuelRecord)> = records.iter().collect();
    by_id.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
    let mut all = Vec::new();
    for (id, record) in by_id {
        let seats = &record.header.seats;
        let Some(at) = seats.iter().position(|s| s.deck_id.as_deref() == Some(deck)) else { continue };
        if record.header.solo {
            continue;
        }
        let other = 1_usize.checked_sub(at).and_then(|i| seats.get(i)).and_then(|s| s.deck_id.as_deref());
        if !kotlin::is_blank(&p.against_id) && other != Some(p.against_id.as_str()) {
            continue;
        }
        let seat = i32::try_from(at).expect("a seat of two");
        let game = DuelGame::of(record)?;
        for d in decisions::of(&game).into_iter().filter(|d| d.seat == seat) {
            let pos = duel_position::of(&*game.state_at(d.at)?, seat, Some(seat), catalog, None);
            let asked = match p.going {
                Going::First => pos.first == Some(true),
                Going::Second => pos.first == Some(false),
                Going::Either => true,
            };
            let in_sight: Vec<String> =
                [&pos.hand, &pos.mine, &pos.theirs].into_iter().flatten().map(|c| kotlin::lowercase(c)).collect();
            if asked && named.iter().all(|c| in_sight.contains(c)) {
                all.push(Moment { replay: id.clone(), at: d.at, seat });
            }
        }
    }
    if all.len() > MOST {
        all = Random::new(seed).shuffled(&all);
        all.truncate(MOST);
        all.sort_by(|a, b| kotlin::compare(&a.replay, &b.replay).then(a.at.cmp(&b.at)));
    }
    Ok(all)
}

/// `choiceAt(p, m, record, catalog)`: the entry's choice read as a typed move at a moment; none where it is no move there.
///
/// # Errors
///
/// A record the table does not read.
pub fn choice_at(
    p: &Play,
    m: &Moment,
    record: &DuelRecord,
    catalog: &dyn DuelCatalog,
) -> Result<Option<Decision>, Thrown> {
    let before = DuelGame::of(record)?.state_at(m.at)?;
    let actions = match command::parse(&p.choice, &before, m.seat, catalog, record.header.seed, false)? {
        Parsed::Actions(moves) => moves.actions,
        Parsed::Many { parts, .. } => parts.into_iter().flat_map(|part| part.actions).collect(),
        _ => return Ok(None),
    };
    let tags = vec![None; actions.len()];
    Ok((!actions.is_empty()).then_some(Decision { seat: m.seat, at: m.at, end: m.at, by: None, actions, tags }))
}

/// `outcome(m, j)`: within an inaccuracy, a miss only on a complete search, else not judged.
#[must_use]
pub fn outcome(m: &Moment, j: Option<&Judged>) -> Outcome {
    let not = |why: &str| Outcome { moment: m.clone(), why: why.to_string(), ..Outcome::default() };
    let Some(j) = j else { return not(NOT_A_MOVE) };
    if !is_judged(j) {
        not(j.why.as_deref().unwrap_or_default())
    } else if win_chance::mark(j.drop).is_none() {
        Outcome { within: true, ..not("") }
    } else if j.complete {
        Outcome { missed: true, ..not("") }
    } else {
        not("the search was cut short there")
    }
}

/// `run(p, deck, records, catalog, seed, judge, cancelled)`: the entry's state from the app's own search at its moments.
///
/// # Errors
///
/// A record the table does not read, or what `judge` throws.
pub fn run(
    p: &Play,
    deck: &str,
    records: &[(String, DuelRecord)],
    catalog: &dyn DuelCatalog,
    seed: i64,
    judge: &mut dyn FnMut(&DuelGame, &Decision) -> Result<Judged, Thrown>,
    cancelled: &dyn Fn() -> bool,
) -> Result<Reading, Thrown> {
    let found = moments(p, deck, records, catalog, seed)?;
    let mut outcomes = Vec::new();
    for m in &found {
        if cancelled() {
            break;
        }
        // Of two records of one id the last stands, as in a map.
        let record = &records.iter().rev().find(|(id, _)| *id == m.replay).expect("the moment's own record").1;
        let judged = match choice_at(p, m, record, catalog)? {
            Some(d) => Some(judge(&DuelGame::of(record)?, &d)?),
            None => None,
        };
        outcomes.push(outcome(m, judged.as_ref()));
    }
    // Said only when every moment was looked at: a check that was stopped has not read the others (B103).
    if !found.is_empty() && outcomes.len() == found.len() && outcomes.iter().all(|o| o.why == NOT_A_MOVE) {
        let why =
            "its choice does not read as a move at any moment (write it as a typed move, e.g. \"s h2 m3\")".to_string();
        return Ok(Reading { state: BrainState::Uncheckable, why, found: found.len(), judged: 0, within: 0 });
    }
    Ok(verdict(always(p), found.len(), &outcomes))
}
