//! `core/duel/mapper/MapMoves.kt`: what the Mapper's searches and the turn's search try from a table, so they never
//! disagree on which moves are one move or how a turn is ended.
//!
//! Parity lane: `search-moves`.

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::card_script::CardType;
use crate::duel::effects::fx_engine::{self, FxMove};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::goldfish::table_key::TableKey;
use crate::duel::rules;
use crate::duel::state::ZoneKind;
use crate::duel::word::Word;
use crate::kotlin;

use super::map_search::SET_CHOICES;

/// `SetChoices`: each way's Set cards and the table they make; `cut` past [`SET_CHOICES`].
#[derive(Debug, Clone)]
pub struct SetChoices {
    /// `ways`.
    pub ways: Vec<(Vec<i32>, FxTable)>,
    /// `cut`.
    pub cut: bool,
}

/// `distinct(t, seat, open, ordered)`: `seat`'s moves on `t`, one a card and kind (copies are one), in a fixed order:
/// resolve, pass, procedures, Normal Summons, activations, Sets, and the End Phase, offered from every open table and
/// from no other.
#[must_use]
pub fn distinct(t: &FxTable, seat: i32, open: bool, ordered: bool) -> Vec<FxMove> {
    let key = TableKey::new(t, ordered);
    let mut out: Vec<(String, FxMove)> = Vec::new();
    for m in fx_engine::moves(t, seat) {
        let k = match &m {
            FxMove::Activate { uid, effect } => {
                let mut k = "4a".to_string();
                key.write_token(*uid, &mut k);
                k.push(':');
                k.push_str(effect);
                k
            }
            FxMove::NormalSummon { uid, set } => {
                let mut k = if *set { "5n" } else { "3n" }.to_string();
                key.write_token(*uid, &mut k);
                k
            }
            FxMove::Procedure { uid, proc } => format!("2p{}:{proc}", key.token(*uid)),
            FxMove::Phase(to) => {
                if *to == DuelPhase::End {
                    "6f".to_string()
                } else {
                    continue;
                }
            }
            FxMove::Pass => "1x".to_string(),
            FxMove::Resolve => "0r".to_string(),
        };
        if matches!(m, FxMove::Phase(_)) && !open {
            continue;
        }
        if !out.iter().any(|(o, _)| *o == k) {
            out.push((k, m));
        }
    }
    out.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
    out.into_iter().map(|(_, m)| m).collect()
}

/// `setChoices(t, kit, seat)`: every Trap and Quick-Play Spell the engine knows in `seat`'s hand, Set into the free
/// Spell & Trap Zones (by card, then uid). With more of them than zones, one way for each distinct choice of cards, at
/// most [`SET_CHOICES`]. With none, `t` as it is.
///
/// # Panics
///
/// A seat the table does not have, where Kotlin throws.
#[must_use]
pub fn set_choices(t: &FxTable, kit: &GoldfishKit, seat: i32) -> SetChoices {
    fn walk(by_card: &[Vec<i32>], i: usize, left: usize, acc: &[i32], out: &mut Vec<Vec<i32>>) {
        if out.len() > SET_CHOICES {
            return;
        }
        if left == 0 {
            out.push(acc.to_vec());
            return;
        }
        if i == by_card.len() {
            return;
        }
        for k in (0..=left.min(by_card[i].len())).rev() {
            let mut next = acc.to_vec();
            next.extend_from_slice(&by_card[i][..k]);
            walk(by_card, i + 1, left - k, &next, out);
        }
    }
    let free = t.state.free_zones(seat, ZoneKind::Spell).expect("a seat of the table");
    let hand = t.state.seat(seat).expect("a seat of the table").hand.clone();
    let mut settable: Vec<i32> = hand
        .iter()
        .copied()
        .filter(|u| {
            let Some(c) = t.card(*u) else { return false };
            !kit.inert_uid(*u, t)
                && (c.type_ == CardType::Trap || (c.type_ == CardType::Spell && c.is_spell_sub("Quick-Play")))
        })
        .collect();
    let card = |u: i32| kit.canonical(t.code(u).unwrap_or(0));
    settable.sort_by(|a, b| card(*a).cmp(&card(*b)).then(a.cmp(b)));
    if settable.is_empty() || free.is_empty() {
        return SetChoices { ways: vec![(Vec::new(), t.clone())], cut: false };
    }
    let mut cut = false;
    let picks: Vec<Vec<i32>> = if settable.len() <= free.len() {
        vec![settable]
    } else {
        let mut groups: Vec<(i32, Vec<i32>)> = Vec::new();
        for u in &settable {
            let c = card(*u);
            match groups.iter_mut().find(|(k, _)| *k == c) {
                Some(g) => g.1.push(*u),
                None => groups.push((c, vec![*u])),
            }
        }
        let by_card: Vec<Vec<i32>> = groups.into_iter().map(|(_, g)| g).collect();
        let mut out: Vec<Vec<i32>> = Vec::new();
        walk(&by_card, 0, free.len(), &[], &mut out);
        if out.len() > SET_CHOICES {
            cut = true;
        }
        out.truncate(SET_CHOICES);
        out
    };
    let mut ways: Vec<(Vec<i32>, FxTable)> = Vec::new();
    for pick in picks {
        let moves: Vec<DuelAction> = pick
            .iter()
            .enumerate()
            .map(|(i, u)| {
                DuelAction::Move(action::Move {
                    uid: *u,
                    to: Place::Zone(free[i]),
                    pos: Some(CardPosition::FaceDownDef),
                    how: Some(Word::Known("set")),
                    over: false,
                })
            })
            .collect();
        let way = match rules::apply_all(&t.state, &moves, Some(seat)).expect("moves the physics reads") {
            Err(_) => (Vec::new(), t.clone()),
            Ok(state) => {
                let mut fx = (*t.fx).clone();
                fx.set_cards.extend(pick.iter().copied());
                (pick, FxTable { state, fx: Rc::new(fx), ..t.clone() })
            }
        };
        if !ways.iter().any(|(p, _)| *p == way.0) {
            ways.push(way);
        }
    }
    SetChoices { ways, cut }
}
