//! `core/duel/coach/Review.kt`'s `Review.judge`: one decision weighed by the search from the deciding seat's own view, what
//! was played read among the ways the search weighs there, and what it gave up of the chance of winning.
//!
//! Kotlin's review suspends between decisions; here a caller stops one through `cancelled`.
//!
//! Parity lane: `misplay-review`.

use std::rc::Rc;

use crate::ai;
use crate::duel::Thrown;
use crate::duel::ai::brief;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::{fx_fold, fx_rules};
use crate::duel::log::DuelGame;
use crate::duel::search::regret::{self, Ask, Weighed, jcompare};
use crate::duel::search::search_player::Strength;
use crate::duel::search::search_version::{self, SearchVersion};
use crate::duel::search::seen::Seen;
use crate::duel::search::turn_search::Root;
use crate::duel::search::turn_value::TurnValue;
use crate::duel::search::worlds::Prior;
use crate::duel::state::DuelState;

use super::decisions::{self, Decision};
use super::review::{Judged, Way};
use super::win_chance;

/// `Review.MAX_WAYS`.
pub const MAX_WAYS: usize = 4;

/// What `judge` weighs with, and how it says a way.
pub struct Judge<'a> {
    /// `kit`.
    pub kit: &'a GoldfishKit,
    /// `prior`.
    pub prior: &'a Prior,
    /// `version`.
    pub version: &'a SearchVersion,
    /// `strength`.
    pub strength: Strength,
    /// `words(root, table, seat)`.
    pub words: &'a dyn Fn(&Root, &DuelState, i32) -> String,
    /// `lineWords(decision)`.
    pub line_words: &'a dyn Fn(&regret::Decision) -> Vec<String>,
    /// `cancelled`.
    pub cancelled: Rc<dyn Fn() -> bool>,
}

/// `Regret.Weighed.expected(f)`: the mean of `f` over its worlds, not `f` of their mean.
fn expected(w: &Weighed, f: fn(f64) -> f64) -> f64 {
    let weight: f64 = w.values.iter().map(|(wt, _)| wt).sum();
    if w.values.is_empty() || weight <= 0.0 {
        f(w.mean)
    } else {
        w.values.iter().map(|(wt, v)| wt * f(*v)).sum::<f64>() / weight
    }
}

/// `judge(game, d, …)`: a decision judged, or why it could not be: what was not judged is never counted.
///
/// # Errors
///
/// A log the table does not read.
pub fn judge(game: &DuelGame, d: &Decision, with: &Judge<'_>) -> Result<Judged, Thrown> {
    let judged = weigh(game, d, with)?;
    let by = d.by.as_ref();
    Ok(Judged { engine: by.and_then(|b| b.engine.clone()), knows: by.and_then(|b| b.ai_knows.clone()), ..judged })
}

fn weigh(game: &DuelGame, d: &Decision, with: &Judge<'_>) -> Result<Judged, Thrown> {
    let s = game.state_at(d.at)?;
    let blank = Judged {
        at: i32::try_from(d.at).expect("a log"),
        seat: d.seat,
        by: d.by.as_ref().map(|b| b.by.clone()),
        played: String::new(),
        best: String::new(),
        line: Vec::new(),
        drop: 0.0,
        regret: 0.0,
        mark: None,
        worlds: 0,
        complete: true,
        why: None,
        turn: 0,
        phase: String::new(),
        ways: Vec::new(),
        engine: None,
        knows: None,
    };
    let not = |why: &str| Ok(Judged { why: Some(why.to_string()), ..blank.clone() });
    let before = DuelGame { cursor: d.at, state: s.clone(), floor: game.floor.min(d.at), ..game.clone() };
    if s.solo {
        return not("a one-player table");
    }
    if s.before_turn_one() {
        return not("before the first turn");
    }
    let kit = with.kit;
    let t = FxTable {
        state: s.clone(),
        fx: Rc::new(fx_fold::fold(&before.header, before.played(), &kit.book, &kit.facts, &s)),
        book: kit.book.clone(),
        facts: kit.facts.clone(),
        seed: before.header.seed,
    }
    .current();
    if d.seat != s.active && s.chain.is_empty() && !fx_rules::open(&t) {
        return not("not a moment the search weighs");
    }
    // The deciding seat's own view: a decision is judged by what its player could see.
    let ask = Ask {
        value: TurnValue::new(with.version.weights),
        cancelled: with.cancelled.clone(),
        chance: with.version.chance,
        hold: with.version.hold,
        canonical: with.version.ties == search_version::CANONICAL,
        // The search Sets all it can before it ends a turn; who ended theirs with a card still to Set is weighed at that.
        bare: decisions::matches(d, &Root::End(Vec::new()), &s),
        ..Ask::new(with.strength.worlds(), with.strength.moves())
    };
    let r = regret::decide(&Seen::of(&before, d.seat, kit, brief::SELF), with.prior, kit, &ask);
    let Some(choice) = &r.choice else { return not("the search could value no way here") };
    // Read charitably: of the ways the move played may be, the one that gives up least.
    let matching = r.all.iter().filter(|w| decisions::matches(d, &w.root, &s));
    let Some(played) = matching.min_by(|a, b| jcompare(a.regret, b.regret)) else {
        return not("the move played is not one of the ways the search weighs");
    };
    let mine = d.seat == s.active;
    let chance = |w: &Weighed| {
        let turn_players = expected(w, win_chance::of);
        if mine { turn_players } else { 1.0 - turn_players }
    };
    let best = chance(choice);
    let lost = |w: &Weighed| f64::from(ai::round_to_int(((best - chance(w)) * 100.0).max(0.0) * 10.0)) / 10.0;
    let rounded = lost(played);
    let said = |root: &Root| (with.words)(root, &s, d.seat);
    let (played_words, best_words) = (said(&played.root), said(&choice.root));
    let mut others: Vec<&Weighed> = r
        .all
        .iter()
        .filter(|w| w.root != choice.root && w.root != played.root && w.worlds.wrapping_mul(2) >= choice.worlds)
        .collect();
    others.sort_by(|a, b| jcompare(chance(b), chance(a)));
    let mut ways: Vec<Way> = Vec::new();
    let first = [(best_words.clone(), 0.0), (played_words.clone(), rounded)];
    for (words, drop) in first.into_iter().chain(others.iter().map(|w| (said(&w.root), lost(w)))) {
        if !ways.iter().any(|w| w.words == words) {
            ways.push(Way { words, drop });
        }
    }
    ways.truncate(MAX_WAYS);
    Ok(Judged {
        played: played_words,
        best: best_words,
        line: if played.root == choice.root { Vec::new() } else { (with.line_words)(&r) },
        drop: rounded,
        regret: f64::from(ai::round_to_int(played.regret * 100.0)) / 100.0,
        mark: win_chance::mark(rounded).map(|m| win_chance::name(m).to_string()),
        worlds: played.worlds,
        complete: r.complete,
        turn: s.turn,
        phase: s.phase.label().to_string(),
        ways,
        ..blank
    })
}
