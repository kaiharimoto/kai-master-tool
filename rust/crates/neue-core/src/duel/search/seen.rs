//! `core/duel/search/Seen.kt`: everything a search for a seat is handed, and nothing more. The seat's view and its own
//! decklist, the engine's state cut to the cards it can see, and the table as it saw it at each of the other seat's
//! passes this turn; never the duel. Its seed is the view's own fingerprint, never the duel's.
//!
//! The playbook's lines (`Seen.lines`, `PlaybookOrder.live`) read Ai's data, which is R6: a seat here is handed none,
//! as every default player is.
//!
//! Parity lanes: `search-worlds`, `search-ladder`.

use crate::duel::action::DuelAction;
use crate::duel::ai::brief;
use crate::duel::effects::fx_fold;
use crate::duel::effects::fx_state::FxState;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::fork::{DuelFork, Source};
use crate::duel::log::{DuelCodec, DuelGame, DuelHeader};
use crate::duel::state::DuelState;
use crate::duel::view::{DuelSight, DuelView};
use crate::kotlinx;
use crate::sync::sha256;

/// `Seen.Moment`: the table as the seat saw it at one of the other seat's passes.
#[derive(Debug, Clone)]
pub struct Moment {
    /// `view`.
    pub view: DuelView,
    /// `fx`.
    pub fx: FxState,
}

/// `Seen`.
#[derive(Debug, Clone)]
pub struct Seen {
    /// `seat`.
    pub seat: i32,
    /// `source`.
    pub source: Source,
    /// `fx`.
    pub fx: FxState,
    /// `passes`.
    pub passes: Vec<Moment>,
    /// `seed`.
    pub seed: i64,
}

impl Seen {
    /// `view`.
    #[must_use]
    pub fn view(&self) -> &DuelView {
        &self.source.view
    }

    /// `Seen.of(game, seat, kit, knows)`: what `seat` has seen of `game`, read with `knows`.
    ///
    /// # Panics
    ///
    /// A table the view cannot be made of, where Kotlin throws.
    #[must_use]
    pub fn of(game: &DuelGame, seat: i32, kit: &GoldfishKit, knows: &str) -> Self {
        let src = DuelFork::source(game, seat, knows).expect("a view of the table");
        // The duel's seed is its secret: the fork's header keeps none of it.
        let source = Source { header: DuelHeader { seed: 0, start: None, ..src.header.clone() }, ..src };
        let viewer = brief::viewer(knows, seat);
        let fx =
            cut(&fx_fold::fold(&game.header, game.played(), &kit.book, &kit.facts, &game.state), &game.state, viewer);
        let them = 1 - seat;
        let played = game.played();
        let start = played.iter().rposition(|e| e.action == DuelAction::EndTurn).map_or(0, |i| i + 1);
        let mut passes = Vec::new();
        for i in start..played.len() {
            let DuelAction::Answer(a) = &played[i].action else { continue };
            if a.seat != them || a.respond {
                continue;
            }
            let before = game.state_at(i).expect("a log the physics reads");
            passes.push(Moment {
                view: DuelView::of(&before, viewer, game.header.seed).expect("a view of the table"),
                fx: cut(&fx_fold::fold(&game.header, &played[..i], &kit.book, &kit.facts, &before), &before, viewer),
            });
        }
        let seed = fingerprint(&source.view);
        Self { seat, source, fx, passes, seed }
    }
}

/// `Seen.cut(fx, s, viewer)`: `fx` with every card `viewer` cannot see on `s` left out.
#[must_use]
pub fn cut(fx: &FxState, s: &DuelState, viewer: Option<i32>) -> FxState {
    if viewer.is_none() {
        return fx.clone();
    }
    let sees = |u: i32| s.card(u).is_none() || DuelSight::sees(s, u, viewer);
    let mut out = fx.clone();
    out.uses.retain(|x| sees(x.uid));
    out.summoned.retain(|u, _| sees(*u));
    out.sent.retain(|u| sees(*u));
    out.set_cards.retain(|u| sees(*u));
    out.deeds.retain(|x| sees(x.uid));
    out.pending.retain(|x| sees(x.uid));
    out.levels.retain(|x| sees(x.uid));
    out.negated.retain(|x| sees(x.uid));
    out.proper.retain(|u| sees(*u));
    out.lives.retain(|u, _| sees(*u));
    for l in &mut out.links {
        for (_, us) in &mut l.bound {
            us.retain(|u| sees(*u));
        }
    }
    out
}

/// `Seen.fingerprint(view)`: the first 16 hex digits of the view's file's SHA-256, as a seed.
///
/// # Panics
///
/// A view that cannot be written, which Kotlin always writes.
#[must_use]
pub fn fingerprint(view: &DuelView) -> i64 {
    let text = kotlinx::encode(view, &DuelCodec::JSON).expect("a view writes");
    let hex = sha256::hex_text(&text);
    u64::from_str_radix(&hex[..16], 16).expect("hex digits").cast_signed()
}
