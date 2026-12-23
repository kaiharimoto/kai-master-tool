//! `core/duel/lounge/RoomAi.kt`: whose move it is at a room's table where Ai holds a seat or both, and what the table does
//! by itself, only ever for an Ai seat: a person's move is theirs to make, at their pace. A pass on a chain is read off the
//! log, so a person's counts as Ai's does.
//!
//! Parity lane: `lounge-table`.

use crate::board::board_card::DuelPhase;
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction};
use crate::duel::log::DuelGame;
use crate::duel::matches::match_referee::MatchRules;
use crate::duel::record::duel_results;
use crate::duel::search::seat_door::CueKind;
use crate::duel::text::words::seat_name;
use crate::duel::turn_start::TurnStart;

/// `RoomAiTurn.Next.Table`: what the table does for Ai's seat, and what it says of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Does {
    /// `seat`.
    pub seat: i32,
    /// `actions`.
    pub actions: Vec<DuelAction>,
    /// `note`.
    pub note: Option<String>,
}

/// `RoomAiTurn.Next`.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// `Wait`: a person's move, or nothing to do.
    Wait,
    /// `Over`: the duel has ended on the table.
    Over {
        /// `winner`.
        winner: Option<i32>,
        /// `how`.
        how: &'static str,
    },
    /// `Table`.
    Table(Does),
    /// `Cue`: Ai's seat is cued.
    Cue {
        /// `seat`.
        seat: i32,
        /// `kind`.
        kind: CueKind,
    },
}

/// `RoomAiMemo`: what Ai's play at a room remembers between cues.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoomAiMemo {
    /// `turn`: the one its counts are of.
    pub turn: i32,
    /// `playCues`.
    pub play_cues: i32,
    /// `stalls`.
    pub stalls: i32,
    /// `turnCues`.
    pub turn_cues: i32,
    /// `failures`: each seat's in a row.
    pub failures: [i32; 2],
    /// `tokens`: read and written by Ai at this table, both seats.
    pub tokens: i64,
    /// `read`: the log's length at each seat's last cue.
    pub read: [Option<usize>; 2],
}

/// `RoomAiTurn.Cued`: what a cue came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cued {
    /// `seat`.
    pub seat: i32,
    /// `kind`.
    pub kind: CueKind,
    /// `moves`: the table moves Ai made in it.
    pub moves: usize,
    /// `failed`: an error, a timeout.
    pub failed: Option<String>,
    /// `tokens`.
    pub tokens: i64,
}

fn does(seat: i32, action: DuelAction, note: Option<String>) -> Does {
    Does { seat, actions: vec![action], note }
}

fn concedes(seat: i32, note: String) -> Does {
    does(seat, DuelAction::Concede(action::Concede { seat }), Some(note))
}

fn passes(seat: i32, name: &str) -> Does {
    does(seat, DuelAction::Answer(action::Answer { seat, respond: false }), Some(format!("{name} passed.")))
}

/// `RoomAiTurn.next(g, ai, memo, rules)`: `ai` the seats Ai holds.
///
/// # Errors
///
/// A seat the table does not hold.
pub fn next(g: &DuelGame, ai: &[i32], memo: &RoomAiMemo, rules: &MatchRules) -> Result<Next, Thrown> {
    let s = &g.state;
    let cue = |seat, kind| Ok(if ai.contains(&seat) { Next::Cue { seat, kind } } else { Next::Wait });
    let table = |t| Ok(Next::Table(t));
    if let Some((winner, how)) = duel_results::ending(s) {
        return Ok(Next::Over { winner, how });
    }
    if ai.is_empty() {
        return Ok(Next::Wait);
    }
    if let Some(o) = s.opening.as_ref().filter(|o| !o.decided()) {
        if let Some(winner) = o.winner {
            return cue(winner, CueKind::Choose);
        }
        // Ai throws as soon as it may; a person throws their own.
        let Some(seat) = ai.iter().copied().filter(|seat| o.waits_on(*seat)).min() else { return Ok(Next::Wait) };
        let roll = action::OpeningRoll { seat, values: Vec::new(), toss: None };
        return table(does(seat, DuelAction::OpeningRoll(roll), None));
    }
    if let Some(w) = &s.window {
        return cue(w.responder, CueKind::Respond);
    }
    if s.proposal.is_some() {
        return cue(s.active, CueKind::Answer);
    }
    if let Some(top) = s.chain.last() {
        return if passed_on_top(g) {
            cue(top.seat, CueKind::Resolve)
        } else {
            cue(1_i32.wrapping_sub(top.seat), CueKind::Chain)
        };
    }
    if !ai.contains(&s.active) {
        return Ok(Next::Wait);
    }
    // No Ai turn lasts for ever: past its cues the table ends it, at a moment nothing waits on anyone.
    if memo.turn == s.turn && memo.turn_cues >= rules.turn_cues && s.phase != DuelPhase::Draw {
        let note = format!("{} had {} cues this turn: the table ends it.", seat_name(s, s.active), memo.turn_cues);
        return table(does(s.active, DuelAction::EndTurn, Some(note)));
    }
    if let Some(a) = TurnStart::next(g)? {
        return table(does(s.active, a, None));
    }
    if s.phase == DuelPhase::Draw && s.turn > 1 && !TurnStart::drew_this_turn(g) && s.seat(s.active)?.deck.is_empty() {
        let note = format!("{} cannot draw for its turn: it loses the duel (decked out).", seat_name(s, s.active));
        return table(concedes(s.active, note));
    }
    cue(s.active, CueKind::Play)
}

/// `RoomAiTurn.passedOnTop(g)`: whether the player who did not make the newest link has passed on it, or the chain is
/// already resolving.
#[must_use]
pub fn passed_on_top(g: &DuelGame) -> bool {
    let Some(top) = g.state.chain.last() else { return false };
    let other = 1_i32.wrapping_sub(top.seat);
    let since = g.entries.get(g.floor..g.cursor).unwrap_or_default();
    let said = |a: &DuelAction| match a {
        DuelAction::Answer(x) if x.seat == other && !x.respond => Some(true),
        DuelAction::ChainAdd(_) => Some(false),
        DuelAction::ChainResolve => Some(true),
        _ => None,
    };
    since.iter().rev().find_map(|e| said(&e.action)).unwrap_or(false)
}

/// `RoomAiTurn.after(before, after, cued, memo, rules)`: the memo after a cue, and what the table does for Ai's seat because
/// of how it went.
#[must_use]
pub fn after(
    before: &DuelGame,
    after: &DuelGame,
    cued: &Cued,
    memo: &RoomAiMemo,
    rules: &MatchRules,
) -> (RoomAiMemo, Option<Does>) {
    let (was, s) = (&before.state, &after.state);
    let seat = cued.seat;
    let name = seat_name(s, seat);
    let mut m = memo.clone();
    m.tokens = m.tokens.wrapping_add(cued.tokens);
    let mut failures = 0;
    if let Some(i) = usize::try_from(seat).ok().filter(|i| *i < 2) {
        m.failures[i] = if cued.failed.is_some() { m.failures[i].wrapping_add(1) } else { 0 };
        m.read[i] = Some(after.cursor);
        failures = m.failures[i];
    }
    if s.turn != m.turn {
        (m.turn, m.play_cues, m.stalls, m.turn_cues) = (s.turn, 0, 0, 0);
    }
    if cued.kind == CueKind::Play && s.turn == was.turn {
        m.turn_cues = m.turn_cues.wrapping_add(1);
    }
    if duel_results::ending(s).is_some() {
        return (m, None);
    }
    if let Some(why) = cued.failed.as_ref().filter(|_| failures >= rules.failures) {
        let note = format!("{name}'s Ai failed {failures} times in a row ({why}): it concedes.");
        return (m, Some(concedes(seat, note)));
    }
    let stands = s.chain.len() == was.chain.len() && !s.chain.is_empty();
    let made = match cued.kind {
        CueKind::Choose => s.opening.as_ref().filter(|o| !o.decided()).map(|_| {
            let first = DuelAction::GoFirst(action::GoFirst { seat, first: true });
            does(seat, first, Some(format!("{name} made no choice: it goes first, the default.")))
        }),
        CueKind::Respond => s.window.as_ref().filter(|w| w.responder == seat).map(|_| passes(seat, &name)),
        // Neither chained nor passed: a pass, so the person's link can resolve.
        CueKind::Chain => (stands && s.window.is_none() && !passed_on_top(after)).then(|| passes(seat, &name)),
        CueKind::Resolve => (stands && s.chain.last().is_some_and(|top| top.seat == seat)).then(|| {
            let note = format!("{name} did not resolve its link: the table resolves it.");
            does(seat, DuelAction::ChainResolve, Some(note))
        }),
        CueKind::Answer => s.proposal.as_ref().map(|_| {
            let no = DuelAction::Decline(action::Decline { seat: s.active });
            does(s.active, no, Some(format!("{name} did not answer: declined.")))
        }),
        CueKind::Play => {
            let interrupted = s.window.is_some() || !s.chain.is_empty() || s.proposal.is_some();
            if s.turn != was.turn || s.active != seat || interrupted {
                None
            } else {
                m.play_cues = m.play_cues.wrapping_add(1);
                m.stalls = if cued.moves == 0 { m.stalls.wrapping_add(1) } else { 0 };
                let why = if m.stalls >= rules.stalls {
                    Some(format!("{name} made no move for {} cues", m.stalls))
                } else if m.play_cues >= rules.play_cues {
                    Some(format!("{name} stopped {} times without ending its turn", m.play_cues))
                } else {
                    None
                };
                why.map(|why| does(seat, DuelAction::EndTurn, Some(format!("{why}: the table ends its turn."))))
            }
        }
    };
    (m, made)
}
