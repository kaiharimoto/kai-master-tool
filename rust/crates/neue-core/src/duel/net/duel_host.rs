//! `core/duel/net/DuelHost.kt`, borrowed: a move made at a table whose other seat may be asked to respond ([`act`]), and
//! the log's lines as one seat saw them ([`lines`]). Reading a guest's moves, its view and its words are the network's
//! slice.
//!
//! Parity lane: `duel-table`.

use std::rc::Rc;

use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::script_book::ScriptBook;
use crate::duel::log::{Acted, DuelGame};
use crate::duel::provenance::Provenance;
use crate::duel::rules::{self, Outcome};
use crate::duel::shortcuts::NO_SHORTCUTS;
use crate::duel::state::{DuelState, ResponseWindow};
use crate::duel::text::words::{self, seat_name};
use crate::duel::verbs::DuelCatalog;

use super::duel_wire::{self, Line};

/// `DuelHost.act`'s settings, each as Kotlin's default.
#[derive(Default)]
pub struct How<'a> {
    /// `windows`: what each seat is asked about, by seat; an absent one is off.
    pub windows: [Option<&'a str>; 2],
    /// `force`: past a window of the mover's own.
    pub force: bool,
    /// `at`.
    pub at: i64,
    /// `by`.
    pub by: Option<&'a Provenance>,
    /// `fx`: the engine's tags.
    pub fx: &'a [Option<FxTag>],
    /// `engine`: a move the engine made at a table on this computer; elsewhere its tags are refused.
    pub engine: bool,
}

fn refused(game: &DuelGame, why: String) -> Acted {
    Acted { game: game.clone(), problem: Some(why) }
}

/// `it::class.simpleName`.
fn simple_name(a: &DuelAction) -> String {
    let said = format!("{a:?}");
    said.split(['(', ' ']).next().unwrap_or_default().to_string()
}

/// `DuelHost.act(…)`: the moves of `seat` committed, with a window opened for the other where its setting asks.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn act(game: &DuelGame, seat: i32, actions: &[DuelAction], how: &How<'_>) -> Result<Acted, Thrown> {
    if !how.engine && how.fx.iter().any(Option::is_some) {
        return Ok(refused(game, NO_SHORTCUTS.to_string()));
    }
    let table_moves = actions.iter().any(|a| !a.social() && !matches!(a, DuelAction::Answer(_)));
    let window = game.state.window.as_ref();
    if let Some(w) = window.filter(|w| w.opener == seat && table_moves && !how.force) {
        let who = seat_name(&game.state, w.responder);
        return Ok(refused(game, format!("Waiting for {who} to respond or pass")));
    }
    let r = game.act(actions, Some(seat), how.at, false, how.by, if how.engine { how.fx } else { &[] })?;
    if r.problem.is_some() {
        return Ok(r);
    }
    let mut s: DuelState = (*r.game.state).clone();
    if window.is_some_and(|w| w.responder == seat && table_moves) {
        s.window = None;
    }
    let other = 1_i32.wrapping_sub(seat);
    let setting = usize::try_from(other).ok().and_then(|i| how.windows.get(i).copied().flatten());
    if !s.solo && duel_wire::opens(actions, setting.unwrap_or(duel_wire::OFF)) {
        s.window = Some(ResponseWindow {
            opener: seat,
            responder: other,
            entry: i32::try_from(r.game.cursor).expect("a log").wrapping_sub(1),
            what: actions.iter().find(|a| !a.social()).map(simple_name).unwrap_or_default(),
        });
    }
    let state = Rc::new(s);
    state.made_from(&r.game.state);
    Ok(Acted { game: DuelGame { state, ..r.game }, problem: None })
}

/// `DuelHost.lines(game, from, seat, catalog)`: the log from entry `from`, in words, as `seat` saw it.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn lines(game: &DuelGame, from: usize, seat: Option<i32>, catalog: &dyn DuelCatalog) -> Result<Vec<Line>, Thrown> {
    if from >= game.cursor {
        return Ok(Vec::new());
    }
    let book = ScriptBook::empty();
    let mut s = game.state_at(from)?;
    let mut out = Vec::with_capacity(game.cursor - from);
    for e in &game.entries[from..game.cursor] {
        let after = match rules::apply(&s, &e.action, e.seat)? {
            Outcome::Ok(next) => next,
            Outcome::Refused(_) => s.clone(),
        };
        out.push(Line {
            i: e.i,
            text: words::say(&s, &after, e, seat, catalog, &book)?,
            seat: e.seat,
            chat: matches!(e.action, DuelAction::Chat(_)),
            turn: after.turn,
            at: e.at,
        });
        s = after;
    }
    Ok(out)
}
