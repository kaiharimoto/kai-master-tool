//! `core/duel/search/Worlds.kt`: the worlds a search plays in, each a guess at everything a seat cannot see, made
//! from the seat's view alone, weighted by what the other seat did with the cards it guesses.
//!
//! Kotlin copies the fork's cards into a new `java.util.HashMap` (`HashMap(s.cards)`, `Worlds.kt:70` and `:134`)
//! and makes the world's table of that map, so the world's cards are in that map's order, which the engine walks.
//! The copy pre-sizes its table (Java 19 on: the smallest power of two at least `ceil(n / 0.75)`) and puts the
//! fork's cards in in the fork's order; [`hash_map_copy_order`] follows it, exact below nine keys in one bucket.
//!
//! Parity lanes: `search-worlds`, `search-ladder`.

use std::rc::Rc;

use crate::duel::action::Place;
use crate::duel::card_map::Cards;
use crate::duel::effects::fx_engine::{self, FxMove};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::fork::{DuelFork, Source};
use crate::duel::log::{DuelGame, DuelHeader};
use crate::duel::rules::DuelRandom;
use crate::duel::state::{CardInst, DuelState, ZoneKind};
use crate::duel::verbs::{CardKind, DuelCatalog};
use crate::kotlin::random::Random;

use super::seen::Seen;

/// `Prior`: what a seat expects the other to hold.
#[derive(Debug, Clone, PartialEq)]
pub enum Prior {
    /// `Decklist`: their decklist.
    Decklist {
        /// `main`.
        main: Vec<i32>,
        /// `extra`.
        extra: Vec<i32>,
    },
    /// `Field`: the field's lists, a strategy chosen by its share, then one of its lists.
    Field(Vec<Strategy>),
    /// `Interaction`: each hidden card in their hand a card of the map with its chance, or a blank.
    Interaction(Vec<(i32, f64)>),
    /// `Blank`: their hidden cards stay blanks.
    Blank,
}

/// `Prior.Strategy`: a strategy's share and its lists.
#[derive(Debug, Clone, PartialEq)]
pub struct Strategy {
    /// `share`.
    pub share: f64,
    /// `lists`.
    pub lists: Vec<Vec<i32>>,
}

/// `World`: one guess at everything a seat cannot see.
#[derive(Debug, Clone)]
pub struct World {
    /// `k`.
    pub k: i32,
    /// `game`: the fork it was dealt as.
    pub game: DuelGame,
    /// `weight`.
    pub weight: f64,
    /// `heldBack`.
    pub held_back: i32,
    /// `guessed`: the codes it gave the hidden hand, by the hand's place in the seat's view.
    pub guessed: Vec<i32>,
}

/// `HOLD_BACK`: version 0's chance that a player keeps a live answer rather than use it.
pub const HOLD_BACK: f64 = 0.3;

/// The DEF a Set monster is taken for in a world that has no card to guess it by, so that one of them does not hold a whole
/// field off for good (B1035): most that are Set for their DEF have it, and a monster of less ATK still stays its hand.
pub const UNSEEN_DEF: i32 = 1500;

/// `deal(seen, prior, k, kit, hold)`: `k` worlds for the seat that `seen` what it has.
#[must_use]
pub fn deal(seen: &Seen, prior: &Prior, k: i32, kit: &GoldfishKit, hold: f64) -> Vec<World> {
    (0..k).map(|n| one(seen, prior, n, kit, hold)).collect()
}

/// The order a `java.util.HashMap` made as a copy of a map holding `keys` in that order iterates them (Java 19 and
/// on): its table pre-sized to the smallest power of two at least `ceil(n / 0.75)`, then each key put in turn, a
/// bucket of a table under 64 reaching nine doubling it, the table doubling past three quarters full.
#[must_use]
pub(crate) fn hash_map_copy_order(keys: &[i32]) -> Vec<i32> {
    let spread = |key: i32| key ^ ((key.cast_unsigned() >> 16).cast_signed());
    let slot =
        |key: i32, capacity: usize| usize::try_from(spread(key).cast_unsigned()).expect("32 bits") & (capacity - 1);
    let n = keys.len();
    if n == 0 {
        return Vec::new();
    }
    // ceil(n / 0.75) as Java's double arithmetic has it: n * 4 / 3, rounded up.
    let wanted = (n * 4).div_ceil(3);
    let mut capacity = wanted.next_power_of_two().max(1);
    let mut buckets: Vec<Vec<i32>> = vec![Vec::new(); capacity];
    let mut size = 0_usize;
    let resize = |buckets: &mut Vec<Vec<i32>>, capacity: &mut usize| {
        *capacity *= 2;
        let mut grown: Vec<Vec<i32>> = vec![Vec::new(); *capacity];
        for key in buckets.iter().flatten() {
            grown[slot(*key, *capacity)].push(*key);
        }
        *buckets = grown;
    };
    for key in keys {
        if buckets.iter().flatten().any(|k| k == key) {
            continue;
        }
        let at = slot(*key, capacity);
        let before = buckets[at].len();
        buckets[at].push(*key);
        if before >= 8 && capacity < 64 {
            resize(&mut buckets, &mut capacity);
        }
        size += 1;
        if size > capacity * 3 / 4 {
            resize(&mut buckets, &mut capacity);
        }
    }
    buckets.into_iter().flatten().collect()
}

/// `HashMap(s.cards)` with some cards changed: the copy's order, each card its changed self.
fn copied(s: &DuelState, changed: &[(i32, CardInst)]) -> Rc<Cards> {
    let order = hash_map_copy_order(s.cards.uids());
    let entries: Vec<(i32, CardInst)> = order
        .iter()
        .map(|u| {
            let card = changed
                .iter()
                .rev()
                .find(|(k, _)| k == u)
                .map_or_else(|| (**s.card(*u).expect("a card of the map")).clone(), |(_, c)| c.clone());
            (*u, card)
        })
        .collect();
    Rc::new(Cards::plain(entries))
}

#[allow(clippy::too_many_lines)] // Kotlin's `one`, a world dealt in one function as it is there.
fn one(seen: &Seen, prior: &Prior, n: i32, kit: &GoldfishKit, hold: f64) -> World {
    let src = &seen.source;
    let mut random = DuelRandom::for_roll(seen.seed, n);
    let fork = DuelFork::table(src, random.next_long(), &format!("world-{n}"));
    let them = 1 - src.seat;
    let s = fork.state.clone();
    let mut changed: Vec<(i32, CardInst)> = Vec::new();
    let card_now = |changed: &Vec<(i32, CardInst)>, u: i32| -> CardInst {
        changed
            .iter()
            .rev()
            .find(|(k, _)| *k == u)
            .map_or_else(|| (**s.card(u).expect("a card of the map")).clone(), |(_, c)| c.clone())
    };
    let hidden: Vec<i32> = s
        .cards
        .values()
        .filter(|c| c.owner == them && c.code == DuelFork::UNKNOWN && !c.token)
        .map(|c| c.uid)
        .collect();
    let kind_of = |code: i32| kit.catalog.info(code).map(|i| i.kind);
    let them_side = s.seat(them).expect("two seats").clone();
    let in_hand: Vec<i32> = them_side.hand.iter().copied().filter(|u| hidden.contains(u)).collect();
    match resolve(prior, &mut random) {
        Prior::Decklist { main, extra } => {
            let mut pool = main.clone();
            // What they have shown is theirs in every world: out of the pool once each.
            let mut shown: Vec<&Rc<CardInst>> = s
                .cards
                .values()
                .filter(|c| c.owner == them && c.code != DuelFork::UNKNOWN && !c.token && !c.extra_deck)
                .collect();
            shown.sort_by_key(|c| c.uid);
            for c in shown {
                if let Some(at) = pool.iter().position(|x| *x == c.code) {
                    pool.remove(at);
                }
            }
            let mut pool = random.shuffled(&pool);
            let take = |pool: &mut Vec<i32>, fits: &dyn Fn(i32) -> bool| -> Option<i32> {
                pool.iter().position(|c| fits(*c)).map(|i| pool.remove(i))
            };
            // A face-down card in a Spell & Trap Zone is a Spell or Trap; one in a Monster Zone is a monster.
            let mut sorted_hidden = hidden.clone();
            sorted_hidden.sort_unstable();
            for u in sorted_hidden {
                let Some(Place::Zone(at)) = s.place_of(u) else { continue };
                let code = match at.kind {
                    ZoneKind::Spell | ZoneKind::Field => take(&mut pool, &|c| {
                        matches!(kind_of(c), Some(CardKind::Spell | CardKind::Trap | CardKind::FieldSpell))
                    }),
                    ZoneKind::Monster => take(&mut pool, &|c| kind_of(c) == Some(CardKind::Monster)),
                    ZoneKind::Emz => None,
                };
                let Some(code) = code else { continue };
                let card = CardInst { code, ..card_now(&changed, u) };
                changed.push((u, card));
            }
            for u in &in_hand {
                if let Some(code) = take(&mut pool, &|_| true) {
                    let card = CardInst { code, ..card_now(&changed, *u) };
                    changed.push((*u, card));
                }
            }
            for u in them_side.deck.iter() {
                if hidden.contains(u)
                    && let Some(code) = take(&mut pool, &|_| true)
                {
                    let card = CardInst { code, ..card_now(&changed, *u) };
                    changed.push((*u, card));
                }
            }
            let mut extras = extra.clone();
            let mut shown: Vec<&Rc<CardInst>> =
                s.cards.values().filter(|c| c.owner == them && c.code != DuelFork::UNKNOWN && c.extra_deck).collect();
            shown.sort_by_key(|c| c.uid);
            for c in shown {
                if let Some(at) = extras.iter().position(|x| *x == c.code) {
                    extras.remove(at);
                }
            }
            let mut extras = random.shuffled(&extras);
            for u in them_side.extra.iter() {
                if hidden.contains(u) && !extras.is_empty() {
                    let code = extras.remove(0);
                    let card = CardInst { code, extra_deck: true, ..card_now(&changed, *u) };
                    changed.push((*u, card));
                }
            }
        }
        Prior::Interaction(chance) => {
            let mut entries: Vec<(i32, f64)> = chance.iter().copied().filter(|(_, p)| *p > 0.0).collect();
            entries.sort_by_key(|(k, _)| *k);
            let total = entries.iter().fold(0.0, |a, (_, p)| a + p);
            let scale = if total > 1.0 { 1.0 / total } else { 1.0 };
            for u in &in_hand {
                let mut r = random.next_double();
                let code = entries.iter().find(|(_, p)| {
                    r -= p * scale;
                    r < 0.0
                });
                let Some((code, _)) = code else { continue };
                let card = CardInst { code: *code, ..card_now(&changed, *u) };
                changed.push((*u, card));
            }
        }
        _ => {}
    }
    for u in &hidden {
        let set = matches!(s.place_of(*u), Some(Place::Zone(z)) if z.kind == ZoneKind::Monster);
        let card = card_now(&changed, *u);
        if set && card.code == DuelFork::UNKNOWN {
            changed.push((*u, CardInst { def: Some(UNSEEN_DEF), ..card }));
        }
    }
    let state = Rc::new(DuelState { cards: copied(&s, &changed), ..(*s).clone() });
    let dealt = DuelGame {
        header: DuelHeader { start: Some((*state).clone()), ..fork.header.clone() },
        entries: Vec::new(),
        cursor: 0,
        state: state.clone(),
        floor: 0,
    };
    let guessed: Vec<i32> =
        them_side.hand.iter().map(|u| state.card(*u).map_or(DuelFork::UNKNOWN, |c| c.code)).collect();
    let passes = held_back(seen, &guessed, kit);
    let mut weight = 1.0;
    for _ in 0..passes {
        weight *= hold;
    }
    World { k: n, game: dealt, weight, held_back: passes, guessed }
}

/// A field prior's list chosen by share, then uniformly; any other prior as it is.
fn resolve(prior: &Prior, random: &mut Random) -> Prior {
    let Prior::Field(strategies) = prior else { return prior.clone() };
    let strategies: Vec<&Strategy> = strategies.iter().filter(|s| s.share > 0.0 && !s.lists.is_empty()).collect();
    if strategies.is_empty() {
        return Prior::Blank;
    }
    let mut r = random.next_double() * strategies.iter().fold(0.0, |a, s| a + s.share);
    let pick = strategies
        .iter()
        .find(|s| {
            r -= s.share;
            r < 0.0
        })
        .copied()
        .unwrap_or_else(|| strategies[strategies.len() - 1]);
    let i = random.next_int_until(i32::try_from(pick.lists.len()).expect("a few lists"));
    Prior::Decklist { main: pick.lists[usize::try_from(i).expect("not below 0")].clone(), extra: Vec::new() }
}

/// `heldBack(seen, guessed, kit)`: how many of the other seat's passes this turn a card `guessed` for its hand could
/// have been used at.
#[must_use]
pub fn held_back(seen: &Seen, guessed: &[i32], kit: &GoldfishKit) -> i32 {
    if !guessed.iter().any(|g| *g != DuelFork::UNKNOWN) {
        return 0;
    }
    let them = 1 - seen.seat;
    let Some(their_view) = usize::try_from(them).ok().and_then(|i| seen.view().seats.get(i)) else { return 0 };
    let mut code: Vec<(i32, i32)> = Vec::new();
    for (c, g) in their_view.hand.iter().zip(guessed.iter()) {
        match code.iter_mut().find(|(r, _)| *r == c.reference) {
            Some(e) => e.1 = *g,
            None => code.push((c.reference, *g)),
        }
    }
    let mut n = 0;
    for (i, m) in seen.passes.iter().enumerate() {
        let past = DuelFork::table(&Source { view: m.view.clone(), ..seen.source.clone() }, 0, &format!("held-{i}"));
        let hand = past.state.seat(them).expect("two seats").hand.clone();
        let mut changed: Vec<(i32, CardInst)> = Vec::new();
        let mut any = false;
        let view_hand =
            usize::try_from(them).ok().and_then(|i| m.view.seats.get(i)).map(|s| s.hand.clone()).unwrap_or_default();
        for (j, c) in view_hand.iter().enumerate() {
            let Some(g) =
                code.iter().find(|(r, _)| *r == c.reference).map(|(_, g)| *g).filter(|g| *g != DuelFork::UNKNOWN)
            else {
                continue;
            };
            let Some(u) = hand.get(j).copied() else { continue };
            let base = changed
                .iter()
                .rev()
                .find(|(k, _)| *k == u)
                .map_or_else(|| (**past.state.card(u).expect("a card of the map")).clone(), |(_, c)| c.clone());
            changed.push((u, CardInst { code: g, ..base }));
            any = true;
        }
        if !any {
            continue;
        }
        let state = Rc::new(DuelState { cards: copied(&past.state, &changed), ..(*past.state).clone() });
        let t = FxTable {
            state,
            fx: Rc::new(m.fx.clone()),
            book: kit.book.clone(),
            facts: kit.facts.clone(),
            seed: seen.seed,
        };
        let usable = fx_engine::moves(&t, them).into_iter().any(|mv| {
            matches!(mv, FxMove::Activate { uid, .. }
                if hand.contains(&uid)
                    && t.state.card(uid).is_none_or(|c| c.code != DuelFork::UNKNOWN)
                    && !kit.inert_uid(uid, &t))
        });
        if usable {
            n += 1;
        }
    }
    n
}
