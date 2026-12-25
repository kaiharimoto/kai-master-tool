//! `core/duel/search/Seen.kt`: everything a search for a seat is handed, and nothing more. The seat's view and its own
//! decklist, the engine's state cut to the cards it can see, and the table as it saw it at each of the other seat's
//! passes this turn, with the lines of its own playbook its hand can start; never the duel. Its seed is the view's own fingerprint, never the duel's.
//!
//! Parity lanes: `search-worlds`, `search-ladder`.

use std::collections::BTreeMap;

use crate::board::board_card::DuelPhase;
use crate::duel::action::{DuelAction, Place, Zone};
use crate::duel::ai::brief;
use crate::duel::effects::fx_fold;
use crate::duel::effects::fx_state::{FxLink, FxState};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::fork::{DuelFork, Source};
use crate::duel::log::{DuelCodec, DuelGame, DuelHeader};
use crate::duel::state::DuelState;
use crate::duel::view::{DuelSight, DuelView};
use crate::duel::word::Word;
use crate::kotlinx;
use crate::sync::sha256;

use super::playbook_order::{self, LineHint};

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
    /// `lines`: its own deck's playbook lines its hand this turn can start; none unless a table hands it any.
    pub lines: Vec<LineHint>,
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
        Self::with_lines(game, seat, kit, knows, &[])
    }

    /// `of(game, seat, kit, knows, lines)`: the same, `lines` its own playbook's.
    ///
    /// # Panics
    ///
    /// As [`Self::of`].
    #[must_use]
    pub fn with_lines(game: &DuelGame, seat: i32, kit: &GoldfishKit, knows: &str, lines: &[LineHint]) -> Self {
        let src = DuelFork::source(game, seat, knows).expect("a view of the table");
        // The duel's seed is its secret: the fork's header keeps none of it.
        let source = Source { header: DuelHeader { seed: 0, start: None, ..src.header.clone() }, ..src };
        let viewer = brief::viewer(knows, seat);
        let engine = fx_fold::fold(&game.header, game.played(), &kit.book, &kit.facts, &game.state);
        let fx = shown(&engine, &game.state, viewer, &source);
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
            let view = DuelView::of(&before, viewer, game.header.seed).expect("a view of the table");
            let engine = fx_fold::fold(&game.header, &played[..i], &kit.book, &kit.facts, &before);
            let fx = shown(&engine, &before, viewer, &Source { view: view.clone(), ..source.clone() });
            passes.push(Moment { view, fx });
        }
        let seed = fingerprint(&source.view);
        let lines = if lines.is_empty() || game.state.active != seat {
            Vec::new()
        } else {
            playbook_order::live(lines, &turn_hand(game, seat, start), &|c| kit.canonical(c))
        };
        Self { seat, source, fx, passes, seed, lines }
    }
}

/// The hand a turn's plays began from, a copy drawn since counted too: which lines the turn could start does not change
/// as its cards are played.
fn turn_hand(game: &DuelGame, seat: i32, start: usize) -> Vec<i32> {
    let hand = |s: &DuelState| -> Vec<i32> {
        let held = &s.seat(seat).expect("a seat of the table").hand;
        held.iter().filter(|u| DuelSight::sees(s, **u, Some(seat))).filter_map(|u| s.card(*u).map(|c| c.code)).collect()
    };
    let began = (start..=game.cursor)
        .map(|i| if i == game.cursor { game.state.clone() } else { game.state_at(i).expect("a log the physics reads") })
        .find(|s| s.active == seat && s.phase == DuelPhase::Main1);
    let mut out = began.map(|s| hand(&s)).unwrap_or_default();
    let mut left = out.clone();
    for code in hand(&game.state) {
        match left.iter().position(|c| *c == code) {
            Some(i) => {
                left.swap_remove(i);
            }
            None => out.push(code),
        }
    }
    out
}

/// [`cut`], and what anybody at the table sees of the cards `viewer` cannot name, told of them as the worlds dealt from
/// `source` number them: that one lying face-down was Set this turn (B13), and that one is on the chain, whatever it is (B97).
fn shown(fx: &FxState, s: &DuelState, viewer: Option<i32>, source: &Source) -> FxState {
    let mut out = cut(fx, s, viewer);
    if viewer.is_none() {
        return out;
    }
    let hidden = |u: &&i32| s.card(**u).is_some() && !DuelSight::sees(s, **u, viewer);
    let set: Vec<Zone> = fx.set_cards.iter().filter(hidden).filter_map(|u| zone_of(s, *u)).collect();
    let chained: Vec<i32> = fx.links.iter().filter(|l| hidden(&&l.uid)).map(|l| l.link).collect();
    if !set.is_empty() || !chained.is_empty() {
        let dealt = DuelFork::table(source, 0, "").state;
        for l in out.links.iter_mut().filter(|l| chained.contains(&l.link)) {
            let at = usize::try_from(l.link - 1).ok().and_then(|i| dealt.chain.get(i));
            *l = unnamed(l, at.and_then(|c| c.uid).unwrap_or(0));
        }
        out.set_cards.extend(
            dealt.cards.uids().iter().copied().filter(|u| zone_of(&dealt, *u).is_some_and(|z| set.contains(&z))),
        );
    }
    out
}

/// A link made with a card still face-down to the seat: whose it is and where in the chain, and nothing of the card.
fn unnamed(l: &FxLink, uid: i32) -> FxLink {
    FxLink {
        link: l.link,
        seat: l.seat,
        uid,
        card: DuelFork::UNKNOWN,
        effect: Word::default(),
        speed: 2,
        bound: Vec::new().into(),
        effect_negated: l.effect_negated,
        script: Word::default(),
        verified: false,
        lives: BTreeMap::new(),
        declared: Vec::new().into(),
        life: 0,
    }
}

fn zone_of(s: &DuelState, uid: i32) -> Option<Zone> {
    if let Some(Place::Zone(z)) = s.place_of(uid) { Some(z) } else { None }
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
