//! `core/duel/match/MatchReferee.kt`: whose move it is, and what the table does by itself. It keeps the roll, the turn,
//! the windows, priority and the chain; bounds each cue, each turn and the match; and says every pass, ended turn and
//! forfeit in the log.
//!
//! Parity lane: `match-referee`.

use crate::board::board_card::DuelPhase;
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction};
use crate::duel::log::DuelGame;
use crate::duel::net::duel_wire;
use crate::duel::record::duel_results::{self, LIMIT};
use crate::duel::search::seat_door::CueKind;
use crate::duel::state::DuelState;
use crate::duel::text::words::seat_name;
use crate::duel::turn_start::TurnStart;

/// `MatchRules`: a match's limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchRules {
    /// `turnCap`: a match past it is a draw by limit, or won by the seat ahead.
    pub turn_cap: i32,
    /// `cueMoves`: moves a cue.
    pub cue_moves: i32,
    /// `cueSteps`: rounds of the model a cue.
    pub cue_steps: i32,
    /// `cueMillis`: how long a cue may take.
    pub cue_millis: i64,
    /// `playCues`: cues a seat may stop its turn at without ending it.
    pub play_cues: i32,
    /// `stalls`: cues without a move before the table ends the turn.
    pub stalls: i32,
    /// `failures`: a session's failures in a row before it forfeits.
    pub failures: i32,
    /// `windows`: what each seat is asked about.
    pub windows: String,
    /// `maxCues`.
    pub max_cues: i32,
    /// `tokenCap`.
    pub token_cap: i64,
    /// `paceMs`.
    pub pace_ms: i64,
    /// `strict`: held to [`super::match_law`].
    pub strict: bool,
    /// `turnCues`: play cues a turn, so no turn lasts for ever.
    pub turn_cues: i32,
}

impl Default for MatchRules {
    fn default() -> Self {
        Self {
            turn_cap: 12,
            cue_moves: 12,
            cue_steps: 10,
            cue_millis: 240_000,
            play_cues: 5,
            stalls: 2,
            failures: 3,
            windows: duel_wire::ACTIVATIONS.to_string(),
            max_cues: 300,
            token_cap: 500_000,
            pace_ms: 350,
            strict: true,
            turn_cues: 40,
        }
    }
}

impl MatchRules {
    /// A game between two of the app's own players, for the ladder and the series: no waiting, no clock a slow device could lose by, and
    /// each asked at every moment a player answers at a real table. Asked on activations alone, they died with their Traps Set.
    #[must_use]
    pub fn of_the_app_s_own(turn_cap: i32) -> Self {
        Self {
            turn_cap,
            pace_ms: 0,
            cue_millis: UNTIMED,
            max_cues: 20_000,
            windows: duel_wire::FULL.to_string(),
            ..Self::default()
        }
    }
}

/// A limit no search could reach, so a slow device never loses a game by its clock.
const UNTIMED: i64 = 24 * 60 * 60 * 1000;

/// `MatchMemo`: what the referee carries from cue to cue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchMemo {
    /// `passedOn`: the chain's length the other seat has passed on.
    pub passed_on: Option<usize>,
    /// `turn`: the turn its counts are of.
    pub turn: i32,
    /// `playCues`: times the turn player stopped without ending its turn.
    pub play_cues: i32,
    /// `stalls`: of those, the ones in a row without a move.
    pub stalls: i32,
    /// `failures`: each seat's in a row.
    pub failures: [i32; 2],
    /// `cues`.
    pub cues: i32,
    /// `tokens`.
    pub tokens: i64,
    /// `read`: where in the log each seat has read to.
    pub read: [Option<usize>; 2],
    /// `turnCues`: every play cue of this turn.
    pub turn_cues: i32,
}

/// `Next.Table`: what the table does by itself, and what it says of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Does {
    /// `seat`.
    pub seat: Option<i32>,
    /// `actions`.
    pub actions: Vec<DuelAction>,
    /// `note`.
    pub note: Option<String>,
}

/// `Next`: what comes next in a match.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// The duel is over.
    Over {
        /// `winner`.
        winner: Option<i32>,
        /// `how`.
        how: &'static str,
    },
    /// A limit is reached, and why.
    Limit(String),
    /// The table moves.
    Table(Does),
    /// A seat is cued.
    Cue {
        /// `seat`.
        seat: i32,
        /// `kind`.
        kind: CueKind,
    },
}

fn does(seat: i32, action: DuelAction, note: Option<String>) -> Does {
    Does { seat: Some(seat), actions: vec![action], note }
}

fn concede(seat: i32, note: String) -> Does {
    does(seat, DuelAction::Concede(action::Concede { seat }), Some(note))
}

/// `next(g, memo, rules)`.
///
/// # Errors
///
/// A seat the table does not hold.
pub fn next(g: &DuelGame, memo: &MatchMemo, rules: &MatchRules) -> Result<Next, Thrown> {
    let s = &g.state;
    let table = |t: Does| Ok(Next::Table(t));
    let cue = |seat, kind| Ok(Next::Cue { seat, kind });
    if let Some((winner, how)) = duel_results::ending(s) {
        return Ok(Next::Over { winner, how });
    }
    if s.turn > rules.turn_cap {
        let cap = rules.turn_cap;
        return Ok(Next::Limit(format!("turn {} reached: the match is capped at {cap} turns", s.turn)));
    }
    if memo.tokens >= rules.token_cap {
        return Ok(Next::Limit(format!("the token budget of {} is spent", rules.token_cap)));
    }
    if memo.cues >= rules.max_cues {
        return Ok(Next::Limit(format!("{} cues given, the most a match takes", rules.max_cues)));
    }
    if let Some(o) = s.opening.as_ref().filter(|o| !o.decided()) {
        if let Some(winner) = o.winner {
            return cue(winner, CueKind::Choose);
        }
        let seat = [0, 1].into_iter().find(|i| o.waits_on(*i)).ok_or(Thrown::NO_SUCH_ELEMENT)?;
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
        return if memo.passed_on == Some(s.chain.len()) {
            cue(top.seat, CueKind::Resolve)
        } else {
            cue(1_i32.wrapping_sub(top.seat), CueKind::Chain)
        };
    }
    if memo.turn == s.turn && memo.turn_cues >= rules.turn_cues && s.phase != DuelPhase::Draw {
        let note = format!("{} had {} cues this turn: the table ends it.", seat_name(s, s.active), memo.turn_cues);
        return table(does(s.active, DuelAction::EndTurn, Some(note)));
    }
    if let Some(a) = TurnStart::next(g)? {
        return table(does(s.active, a, None));
    }
    if s.phase == DuelPhase::Draw && s.turn > 1 && !TurnStart::drew_this_turn(g) && s.seat(s.active)?.deck.is_empty() {
        let note = format!("{} cannot draw for its turn: it loses the duel (decked out).", seat_name(s, s.active));
        return table(concede(s.active, note));
    }
    cue(s.active, CueKind::Play)
}

/// `Cued`: a cue that has ended, and what came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cued {
    /// `seat`.
    pub seat: i32,
    /// `kind`.
    pub kind: CueKind,
    /// `moves`: the seat made, words apart.
    pub moves: usize,
    /// `failed`: why its session failed.
    pub failed: Option<String>,
    /// `tokens`.
    pub tokens: i64,
}

/// `RESOLVE_FOR`: the table resolves the link for the seat.
pub const RESOLVE_FOR: &str = "resolve";

/// `after(before, after, cued, memo, rules)`: what a cue leaves for the table to do, and the memo it leaves.
#[must_use]
pub fn after(
    before: &DuelGame,
    after: &DuelGame,
    cued: &Cued,
    memo: &MatchMemo,
    rules: &MatchRules,
) -> (MatchMemo, Vec<Does>) {
    let (was, s) = (&before.state, &after.state);
    let seat = cued.seat;
    let name = seat_name(s, seat);
    let mut m = memo.clone();
    m.cues = m.cues.wrapping_add(1);
    m.tokens = m.tokens.wrapping_add(cued.tokens);
    if let Some(i) = usize::try_from(seat).ok().filter(|i| *i < 2) {
        m.failures[i] = if cued.failed.is_some() { m.failures[i].wrapping_add(1) } else { 0 };
        m.read[i] = Some(after.cursor);
    }
    let failures = usize::try_from(seat).ok().and_then(|i| m.failures.get(i)).copied().unwrap_or(0);
    if s.turn != m.turn {
        (m.turn, m.play_cues, m.stalls, m.turn_cues) = (s.turn, 0, 0, 0);
    }
    if cued.kind == CueKind::Play && s.turn == was.turn {
        m.turn_cues = m.turn_cues.wrapping_add(1);
    }
    if duel_results::ending(s).is_some() {
        return (m, Vec::new());
    }
    if let Some(why) = cued.failed.as_ref().filter(|_| failures >= rules.failures) {
        let note = format!("{name}'s session failed {failures} times in a row ({why}): it forfeits.");
        return (m, vec![concede(seat, note)]);
    }
    let mut out = Vec::new();
    let links = s.chain.len();
    let links_before = was.chain.len();
    match cued.kind {
        CueKind::Choose => {
            if s.opening.as_ref().is_some_and(|o| !o.decided()) {
                let first = DuelAction::GoFirst(action::GoFirst { seat, first: true });
                out.push(does(seat, first, Some(format!("{name} made no choice: it goes first, the default."))));
            }
        }
        CueKind::Respond => {
            if s.window.as_ref().is_some_and(|w| w.responder == seat) {
                let pass = DuelAction::Answer(action::Answer { seat, respond: false });
                out.push(does(seat, pass, Some(format!("{name} passed."))));
            }
            // Passing on the window of an activation passes on its link: nobody is asked twice.
            if links != links_before {
                m.passed_on = None;
            } else if s.chain.last().is_some_and(|top| top.seat != seat) {
                m.passed_on = Some(links);
            }
        }
        CueKind::Chain => {
            m.passed_on = (s.window.is_none() && links == links_before && links > 0).then_some(links);
        }
        CueKind::Resolve => {
            // By what was done, never by how long the chain is: a trigger may go on as the last link resolves (B230).
            let made = after.played().get(before.cursor..).unwrap_or_default();
            let linked = made.iter().rposition(|e| matches!(e.action, DuelAction::ChainAdd(_)));
            let resolved = made.iter().rposition(|e| e.action == DuelAction::ChainResolve);
            if links > links_before || (links > 0 && linked > resolved) {
                m.passed_on = None;
            } else if links == links_before && links > 0 {
                out.push(Does { seat: Some(seat), actions: Vec::new(), note: Some(RESOLVE_FOR.to_string()) });
            } else {
                m.passed_on = (links > 0).then_some(links);
            }
        }
        CueKind::Answer => {
            if s.proposal.is_some() {
                let no = DuelAction::Decline(action::Decline { seat: s.active });
                out.push(does(s.active, no, Some(format!("{name} did not answer: declined."))));
            }
        }
        CueKind::Play => {
            let interrupted = s.window.is_some() || links > 0 || s.proposal.is_some();
            if s.turn == was.turn && s.active == seat && !interrupted {
                m.play_cues = m.play_cues.wrapping_add(1);
                m.stalls = if cued.moves == 0 { m.stalls.wrapping_add(1) } else { 0 };
                let why = if m.stalls >= rules.stalls {
                    Some(format!("{name} made no move for {} cues", m.stalls))
                } else if m.play_cues >= rules.play_cues {
                    Some(format!("{name} stopped {} times without ending its turn", m.play_cues))
                } else {
                    None
                };
                out.extend(
                    why.map(|why| does(seat, DuelAction::EndTurn, Some(format!("{why}: the table ends its turn.")))),
                );
            }
        }
    }
    if links == 0 {
        m.passed_on = None;
    }
    (m, out)
}

/// `limit(s)`: a match its limits ended, won on life points by the seat ahead, a draw when level.
#[must_use]
pub fn limit(s: &DuelState) -> (Option<i32>, &'static str) {
    let ahead = match s.seats.as_slice() {
        [a, b, ..] if a.lp != b.lp => Some(i32::from(a.lp < b.lp)),
        _ => None,
    };
    (ahead, LIMIT)
}

/// `limitWords(s, why)`.
#[must_use]
pub fn limit_words(s: &DuelState, why: &str) -> String {
    let lp = |i: usize| s.seats.get(i).map_or(0, |x| x.lp);
    match limit(s).0 {
        None => format!("A draw by limit: {why}."),
        Some(ahead) => {
            let (won, lost) = if ahead == 0 { (lp(0), lp(1)) } else { (lp(1), lp(0)) };
            format!("{} wins on life points at the limit ({won} to {lost}): {why}.", seat_name(s, ahead))
        }
    }
}
