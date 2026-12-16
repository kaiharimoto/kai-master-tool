//! `core/duel/search/Carry.kt`: a world's choices inside a move, made again on the real table by what they mean. A
//! choice of cards is carried by the cards' codes and places, a zone, a position, an option or a name by its value,
//! and anything that does not carry by the first answer the decision allows. Only the seat's own choices are carried.
//!
//! Parity lane: `search-ladder` (through the players).

use crate::duel::effects::fx_engine::{self, CANCEL, Chooser, Decision};
use crate::duel::effects::fx_state::FxTable;

use super::deciders;
use super::turn_search::TurnStep;

/// `Carry`: the seat's choices in a world's move, each with its answer.
#[derive(Debug, Clone)]
pub struct Carry {
    asked: Vec<(Decision, Vec<i32>)>,
    world: FxTable,
    next: usize,
}

impl Carry {
    /// `Carry.of(world, seat, step)`: the move played again on the world with its answers, each decision kept with its
    /// answer, the other seat's left out.
    #[must_use]
    pub fn of(world: &FxTable, seat: i32, step: &TurnStep) -> Self {
        struct Noting<'a> {
            answers: &'a [Vec<i32>],
            i: usize,
            world: &'a FxTable,
            mover: i32,
            seat: i32,
            asked: Vec<(Decision, Vec<i32>)>,
        }
        impl Chooser for Noting<'_> {
            fn choose(&mut self, d: &Decision) -> Vec<i32> {
                let a = self.answers.get(self.i).cloned().unwrap_or_else(|| CANCEL.to_vec());
                self.i += 1;
                if deciders::of(d, &self.world.state, self.mover) == self.seat {
                    self.asked.push((d.clone(), a.clone()));
                }
                a
            }
        }
        let TurnStep::Move { seat: mover, mv, answers, .. } = step else { return Self::none(world) };
        let mut noting = Noting { answers, i: 0, world, mover: *mover, seat, asked: Vec::new() };
        let _ = fx_engine::play(world, *mover, mv, &mut noting);
        Self { asked: noting.asked, world: world.clone(), next: 0 }
    }

    /// `Carry.none(world)`: no world's choices to carry, every choice the first the decision allows.
    #[must_use]
    pub fn none(world: &FxTable) -> Self {
        Self { asked: Vec::new(), world: world.clone(), next: 0 }
    }

    /// `rewind()`: back to the move's first choice.
    pub fn rewind(&mut self) {
        self.next = 0;
    }

    /// `choose(d, cards)`: the seat's next choice on the real table, `cards` the codes it may see (none where hidden).
    pub fn choose(&mut self, d: &Decision, cards: &[Option<i32>]) -> Vec<i32> {
        let at = self.next;
        self.next += 1;
        let Some((w, a)) = self.asked.get(at) else { return deciders::first(d) };
        self.carried(d, cards, w, a).unwrap_or_else(|| deciders::first(d))
    }

    #[allow(clippy::many_single_char_names)] // Kotlin's own short names: the decision, the world's, its answer.
    fn carried(&self, d: &Decision, cards: &[Option<i32>], w: &Decision, a: &[i32]) -> Option<Vec<i32>> {
        let n = |i: usize| i32::try_from(i).expect("a list the size of an Int");
        let get = |i: i32| usize::try_from(i).ok();
        let single = || if a.len() == 1 { Some(a[0]) } else { None };
        match (d, w) {
            (Decision::Cards(d), Decision::Cards(w)) => {
                let mut used: Vec<usize> = Vec::new();
                let mut out: Vec<i32> = Vec::new();
                for i in a {
                    let Some(u) = get(*i).and_then(|i| w.among.get(i)).copied() else { continue };
                    let code = self.world.state.card(u).map(|c| c.code);
                    let place = get(*i).and_then(|i| w.from.get(i)).copied().flatten();
                    let card_at = |j: usize| cards.get(j).copied().flatten();
                    let from_at = |j: usize| d.from.get(j).copied().flatten();
                    // The same card in the same place; else the same card; else the same place.
                    let j = (0..d.among.len())
                        .find(|j| !used.contains(j) && code.is_some() && card_at(*j) == code && from_at(*j) == place)
                        .or_else(|| {
                            (0..d.among.len()).find(|j| !used.contains(j) && code.is_some() && card_at(*j) == code)
                        })
                        .or_else(|| {
                            (0..d.among.len()).find(|j| !used.contains(j) && place.is_some() && from_at(*j) == place)
                        });
                    if let Some(j) = j {
                        used.push(j);
                        out.push(n(j));
                    }
                }
                let size = n(out.len());
                (d.min..=d.max).contains(&size).then_some(out)
            }
            (Decision::Zone { among: da, .. }, Decision::Zone { among: wa, .. }) => single()
                .and_then(|i| get(i).and_then(|i| wa.get(i)))
                .and_then(|z| da.iter().position(|x| x == z))
                .map(|p| vec![n(p)]),
            (Decision::Position { among: da, .. }, Decision::Position { among: wa, .. }) => single()
                .and_then(|i| get(i).and_then(|i| wa.get(i)))
                .and_then(|p| da.iter().position(|x| x == p))
                .map(|p| vec![n(p)]),
            (Decision::Option { among: da, .. }, Decision::Option { among: wa, .. })
            | (Decision::Declare { among: da, .. }, Decision::Declare { among: wa, .. }) => single()
                .and_then(|i| get(i).and_then(|i| wa.get(i)))
                .and_then(|o| da.iter().position(|x| x == o))
                .map(|p| vec![n(p)]),
            (Decision::YesNo { .. }, Decision::YesNo { .. }) => Some(a.to_vec()),
            _ => None,
        }
    }
}
