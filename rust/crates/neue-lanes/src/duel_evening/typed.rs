//! A match of Ai against Ai where every move is typed: each seat reads what `duel_moves` lists and plays some of it through
//! `duel_act`, as a model does, with no engine to refuse it. What of the game's rules the table then lets by is the judge's to
//! say: a Normal Summon too many, a Trap on the turn it was Set, a monster with no Tributes.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::chat::{ToolUse, Usage};
use neue_core::duel::log::DuelGame;
use neue_core::duel::matches::ai_match::{AiMatch, CueResult, Cut, MatchPlayer, Player};
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::{self, MatchTable, Reaches};
use neue_core::duel::net::duel_wire;
use neue_core::duel::record::duel_results::Engine;
use neue_core::duel::record::hand_count::HandCount;
use neue_core::duel::search::ladder::bench;
use neue_core::json::{Element, Object};

use super::{Dice, decks, judge, seats_of};

/// What of the menu is played: a Summon, a Set, an activation or an attack, and the phases.
const PLAYED: [&str; 6] = ["s", "e", "a", "m1", "bp", "m2"];
/// How many moves a seat makes in one cue.
const MOVES: usize = 7;

struct Typist(Dice);

fn call(tools: &mut dyn ToolRunner, name: &str, key: &str, value: Element) -> String {
    let mut input = Object::default();
    input.push(key, value);
    let call = ToolUse { id: "t".into(), name: name.into(), input, extra: None, extra_from: String::new() };
    tools.run(&call).expect("a table that holds").content
}

fn act(tools: &mut dyn ToolRunner, op: &str) -> String {
    call(tools, "duel_act", "ops", Element::Array(vec![Element::string(op)]))
}

impl Typist {
    /// One of the moves listed, as `duel_act` takes it.
    fn one(&mut self, tools: &mut dyn ToolRunner) -> Option<String> {
        let menu = call(tools, "duel_moves", "limit", Element::Primitive { content: "600".into(), is_string: false });
        let ops: Vec<&str> = menu.split('`').skip(1).step_by(2).collect();
        let ops: Vec<&str> =
            ops.into_iter().filter(|op| op.split(' ').next().is_some_and(|w| PLAYED.contains(&w))).collect();
        if ops.is_empty() {
            return None;
        }
        Some(ops[self.0.below(ops.len())].to_string())
    }
}

impl MatchPlayer for Typist {
    fn cue(&mut self, told: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut> {
        if told.contains("\u{b7} choose]") {
            act(tools, "go first");
        } else if told.contains("\u{b7} resolve]") {
            act(tools, "resolve");
        } else if told.contains("\u{b7} play]") {
            for _ in 0..self.0.below(MOVES) {
                let Some(op) = self.one(tools) else { break };
                if act(tools, &op).contains("Stop here") {
                    return Ok(CueResult::default());
                }
            }
            act(tools, "end");
        } else if self.0.below(3) == 0
            && let Some(op) = self.one(tools)
        {
            act(tools, &op);
        }
        Ok(CueResult { tokens: 1, failed: None, usage: Usage::default() })
    }
}

/// The match of this number: how many moves it holds, what of it breaks a rule of the game, and what its record counts.
///
/// # Panics
///
/// Where a table does not stand.
#[must_use]
pub fn judged(n: i32) -> (usize, Vec<String>, HandCount) {
    let kit = bench::kit();
    let mut dice = Dice(u64::try_from(i64::from(n) * 1_000_003).expect("a seed"));
    let facts = kit.facts.clone();
    let decks = decks(&mut dice, &|c| facts.get(c).is_some_and(|f| f.extra_deck()));
    let header = match_table::header(&format!("typed-{n}"), i64::from(n) * 7_919, &seats_of(&decks), 0);
    let game = DuelGame::start(&header, 0).expect("a duel dealt");
    let rules =
        MatchRules { turn_cap: 30, pace_ms: 0, windows: duel_wire::ACTIVATIONS.to_string(), ..MatchRules::default() };
    let table = MatchTable::new(game, Rc::new(kit.catalog.clone()), rules, Reaches::default());
    let mut typist = || {
        Player::Told(
            Box::new(Typist(Dice(u64::try_from(dice.below(1_000_000)).expect("a seed")))) as Box<dyn MatchPlayer>
        )
    };
    let players = vec![typist(), typist()];
    let engines = vec![Engine::default(), Engine::default()];
    let mut run = AiMatch::new(table, players, engines, Rc::new(RefCell::new(|_: &str| {})), None);
    let end = run.run().expect("a table that holds").expect("nobody stops it");
    let seats = end.result.map(|r| r.seats).unwrap_or_default();
    let counted = seats.iter().filter_map(|s| s.by_hand.as_ref()).fold(HandCount::default(), |all, c| all.and(c));
    let g = &run.table.game;
    (g.cursor, judge::judged(&g.record("", None, None, 0), g.floor, &kit), counted)
}
