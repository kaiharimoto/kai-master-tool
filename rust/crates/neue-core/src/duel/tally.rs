//! `core/duel/DuelTally.kt`: what this turn has counted so far, read off the log and never kept: each seat's Normal
//! and Special Summons, the effects it activated by card, and the locks written down.
//!
//! Parity lane: `duel-log`.

use super::Thrown;
use super::action::{DuelAction, Place};
use super::log::DuelGame;
use super::rules::{self, Outcome};
use super::state::{Lock, PileKind, ZoneKind};
use super::text::words::{seat_name, until_words};
use super::verbs::{CardKind, DuelCatalog, kind_of, name_of};
use super::view::DuelSight;
use crate::kotlin;
use crate::kotlinx::Map;

/// `Tally`.
#[derive(Debug, Clone, PartialEq)]
pub struct Tally {
    /// `turn`.
    pub turn: i32,
    /// `normal`: per seat, Normal Summons and Sets of a monster from the hand.
    pub normal: Vec<i32>,
    /// `special`: per seat, every other Summon to the field, tokens included.
    pub special: Vec<i32>,
    /// `activations`: per seat, card name to how many times it went on the chain this turn.
    pub activations: Vec<Map<String, i32>>,
    /// `locks`.
    pub locks: Vec<Lock>,
}

impl Tally {
    /// `summons(seat)`.
    #[must_use]
    pub fn summons(&self, seat: usize) -> i32 {
        self.normal[seat].wrapping_add(self.special[seat])
    }

    /// `words(s)`: one line per seat that did anything, and the locks.
    #[must_use]
    pub fn words(&self, s: &super::state::DuelState) -> Vec<String> {
        let mut out = Vec::new();
        let seats: &[usize] = if s.solo { &[0] } else { &[0, 1] };
        for &i in seats {
            let summons = self.summons(i);
            if summons == 0 && self.activations[i].0.is_empty() {
                continue;
            }
            let mut parts = Vec::new();
            if summons > 0 {
                let plural = if summons == 1 { "" } else { "s" };
                parts
                    .push(format!("{} Normal, {} Special ({summons} Summon{plural})", self.normal[i], self.special[i]));
            }
            if !self.activations[i].0.is_empty() {
                let named: Vec<String> = self.activations[i]
                    .0
                    .iter()
                    .map(|(name, n)| if *n > 1 { format!("{name} \u{d7}{n}") } else { name.clone() })
                    .collect();
                parts.push(named.join(", "));
            }
            let seat = i32::try_from(i).expect("0 or 1");
            out.push(format!("{}: {}", seat_name(s, seat), parts.join(" \u{b7} ")));
        }
        for l in &self.locks {
            out.push(format!(
                "Lock {} ({}): {} \u{2014} {}",
                l.id,
                seat_name(s, l.seat),
                l.text,
                until_words(&l.until)
            ));
        }
        out
    }
}

/// `DuelTally`.
pub struct DuelTally;

impl DuelTally {
    /// `of(game, catalog, viewer)`: the tally as `viewer` may read it, an activation named only when the viewer could
    /// see the card as it went on the chain. Kotlin's `folds`, the page's cache of the log, changes no answer.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn of(game: &DuelGame, catalog: &dyn DuelCatalog, viewer: Option<i32>) -> Result<Tally, Thrown> {
        let s = &game.state;
        let played = game.played();
        // This turn began after the last End Turn.
        let start = played.iter().rposition(|e| matches!(e.action, DuelAction::EndTurn)).map_or(0, |i| i + 1);
        let mut normal = [0_i32; 2];
        let mut special = [0_i32; 2];
        let mut acts: [Vec<(String, i32)>; 2] = [Vec::new(), Vec::new()];
        let mut state = game.state_at(start)?;
        let clamp = |seat: i32| usize::try_from(seat.clamp(0, 1)).expect("0 or 1");
        for e in &played[start..] {
            match &e.action {
                DuelAction::Move(a) => {
                    let from = state.place_of(a.uid);
                    let card = state.card(a.uid);
                    if let (Some(card), Place::Zone(to), Some(from)) = (card, &a.to, &from)
                        && matches!(to.kind, ZoneKind::Monster | ZoneKind::Emz)
                        && !matches!(from, Place::Zone(_))
                    {
                        let seat = clamp(to.seat);
                        let from_hand = from.is_pile(PileKind::Hand);
                        let how = a.how.as_deref();
                        let kind = kind_of(card, catalog);
                        // A card put there face-down counts as a monster whatever it is: left out, the count would tell
                        // it is none.
                        let down = a.pos.is_some_and(|p| !p.face_up());
                        if from_hand
                            && (matches!(how, Some("normal" | "tribute" | "set"))
                                || (how.is_none() && (down || kind == CardKind::Monster)))
                        {
                            normal[seat] = normal[seat].wrapping_add(1);
                        } else if down || matches!(kind, CardKind::Monster | CardKind::ExtraMonster) {
                            special[seat] = special[seat].wrapping_add(1);
                        }
                    }
                }
                DuelAction::Token(a) => {
                    let seat = clamp(a.to.seat);
                    special[seat] = special[seat].wrapping_add(1);
                }
                DuelAction::ChainAdd(a) => {
                    let seen = match (a.uid, viewer) {
                        (Some(uid), Some(viewer)) => {
                            DuelSight::sees(&state, uid, Some(viewer))
                                || match rules::apply(&state, &e.action, e.seat)? {
                                    Outcome::Ok(next) => DuelSight::sees(&next, uid, Some(viewer)),
                                    Outcome::Refused(_) => false,
                                }
                        }
                        _ => true,
                    };
                    let name = if seen {
                        a.uid
                            .and_then(|u| state.card(u))
                            .map(|c| name_of(catalog, c))
                            .or_else(|| (!kotlin::is_blank(&a.note)).then(|| a.note.to_string()))
                    } else {
                        Some("a card".to_string())
                    };
                    if let Some(name) = name {
                        let m = &mut acts[clamp(a.seat)];
                        match m.iter_mut().find(|(k, _)| *k == name) {
                            Some(entry) => entry.1 = entry.1.wrapping_add(1),
                            None => m.push((name, 1)),
                        }
                    }
                }
                _ => {}
            }
            if let Outcome::Ok(next) = rules::apply(&state, &e.action, e.seat)? {
                state = next;
            }
        }
        let [a0, a1] = acts;
        Ok(Tally {
            turn: s.turn,
            normal: normal.to_vec(),
            special: special.to_vec(),
            activations: vec![Map(a0), Map(a1)],
            locks: s.locks.to_vec(),
        })
    }
}
