//! `core/duel/DuelFork.kt`: a fork of the duel in play for a script's sandbox table, the position as one seat sees it
//! and nothing more: built from that seat's [`DuelView`] and its own decklist, every card it could not see an unknown
//! one, both Decks shuffled by the fork's seed with their known positions kept.
//!
//! Kotlin keeps the fork's cards in a `java.util.HashMap` (`DuelFork.kt:52`), so its table holds them, and its file
//! names them, in that map's order: by bucket, not by when they were placed. [`hash_map_order`] puts them in that
//! order, the map's growth followed step by step; a bucket of nine or more uids in a table of 64 or more, which the
//! JDK turns into a tree, is the one order it does not follow (no fork's uids come near one).
//!
//! Parity lane: `duel-view`.

use std::collections::HashMap;
use std::rc::Rc;

use crate::kotlin::random::Random;

use super::Thrown;
use super::ai::brief;
use super::card_map::Cards;
use super::log::{DuelGame, DuelHeader, SeatSetup};
use super::state::{Attack, CardInst, ChainLink, DuelState, SEAT_UIDS, SeatState, TOKEN_UIDS};
use super::view::{DuelView, ViewCard};

/// `DuelFork.Source`: the seat's view of the live duel, its own decklist, and how the live duel began.
#[derive(Debug, Clone)]
pub struct Source {
    /// `view`.
    pub view: DuelView,
    /// `header`: the live header with only the forking seat's decklist kept (both with full knowledge).
    pub header: DuelHeader,
    /// `seat`.
    pub seat: i32,
    /// `knows`.
    pub knows: String,
}

/// `DuelFork`.
pub struct DuelFork;

/// `PLACEHOLDERS`: fork uids start this far into each seat's range.
const PLACEHOLDERS: i32 = 600;

/// The fork being built: what each ref became, the cards, each seat's next free uid, and the own cards still unknown.
struct Building {
    seat: i32,
    known: HashMap<i32, i32>,
    cards: Vec<(i32, CardInst)>,
    free: [i32; 2],
    unknown_own: Vec<i32>,
}

impl Building {
    fn slot(owner: i32) -> usize {
        usize::try_from(owner.clamp(0, 1)).expect("0 or 1")
    }

    fn put(&mut self, u: i32, card: CardInst) {
        match self.cards.iter_mut().find(|(k, _)| *k == u) {
            Some(entry) => entry.1 = card,
            None => self.cards.push((u, card)),
        }
    }

    fn uid(&mut self, c: &ViewCard) -> i32 {
        if let Some(u) = self.known.get(&c.reference) {
            return *u;
        }
        let u = if c.reference > 0 {
            c.reference
        } else {
            let f = &mut self.free[Self::slot(c.owner)];
            let u = *f;
            *f = f.wrapping_add(1);
            u
        };
        self.known.insert(c.reference, u);
        u
    }

    fn card(&mut self, c: &ViewCard) -> i32 {
        let u = self.uid(c);
        let under: Vec<i32> = c.under.iter().map(|m| self.card(m)).collect();
        self.put(
            u,
            CardInst {
                uid: u,
                code: c.code.unwrap_or(DuelFork::UNKNOWN),
                owner: c.owner,
                controller: c.controller,
                pos: c.pos,
                counters: c.counters.clone(),
                token: c.token,
                name: c.name.clone(),
                under,
                atk: c.atk,
                def: c.def,
                extra_deck: c.extra_deck,
            },
        );
        if c.code.is_none() && c.owner == self.seat && !c.token {
            self.unknown_own.push(u);
        }
        u
    }

    fn unknown(&mut self, owner: i32) -> i32 {
        let f = &mut self.free[Self::slot(owner)];
        let u = *f;
        *f = f.wrapping_add(1);
        self.put(u, CardInst::new(u, DuelFork::UNKNOWN, owner));
        if owner == self.seat {
            self.unknown_own.push(u);
        }
        u
    }

    fn all(&mut self, cards: &[ViewCard]) -> Vec<i32> {
        cards.iter().map(|c| self.card(c)).collect()
    }

    fn zones(&mut self, cards: &[Option<ViewCard>]) -> Vec<Option<i32>> {
        cards.iter().map(|c| c.as_ref().map(|c| self.card(c))).collect()
    }
}

impl DuelFork {
    /// `UNKNOWN`: the passcode of a card the forking seat could not see.
    pub const UNKNOWN: i32 = 0;

    /// `source(game, seat, knows)`: the other seat's decklist dropped unless `knows` is full.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws building the view.
    pub fn source(game: &DuelGame, seat: i32, knows: &str) -> Result<Source, Thrown> {
        let viewer = brief::viewer(knows, seat);
        let view = DuelView::of(&game.state, viewer, game.header.seed)?;
        let seats = game
            .header
            .seats
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if viewer.is_none() || i32::try_from(i).ok() == Some(seat) {
                    s.clone()
                } else {
                    SeatSetup { main: Vec::new(), extra: Vec::new(), ..s.clone() }
                }
            })
            .collect();
        Ok(Source { view, header: DuelHeader { seats, ..game.header.clone() }, seat, knows: knows.to_string() })
    }

    /// `table(src, seed, id)`: the fork as a table of its own, its Decks shuffled by `seed`, a new duel's `id`.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn table(src: &Source, seed: i64, id: &str) -> DuelGame {
        let v = &src.view;
        let mut b = Building {
            seat: src.seat,
            known: HashMap::new(),
            cards: Vec::new(),
            free: [1 + PLACEHOLDERS, 1 + SEAT_UIDS + PLACEHOLDERS],
            unknown_own: Vec::new(),
        };
        let mut random = Random::new(seed);
        let mut seats = Vec::with_capacity(v.seats.len());
        for (i, sv) in v.seats.iter().enumerate() {
            let hand = b.all(&sv.hand);
            let extra = b.all(&sv.extra);
            let gy = b.all(&sv.gy);
            let banished = b.all(&sv.banished);
            let monsters = b.zones(&sv.monsters);
            let spells = b.zones(&sv.spells);
            let field = sv.field.as_ref().map(|c| b.card(c));
            // The Deck: its known positions kept, the rest shuffled (unknown cards, filled below for the seat's own).
            let fixed: Vec<(i32, i32)> = sv.deck_known.0.iter().map(|(k, c)| (*k, b.card(c))).collect();
            let owner = i32::try_from(i).expect("a seat");
            let free: Vec<i32> =
                (0..sv.deck).filter(|k| !fixed.iter().any(|(f, _)| f == k)).map(|_| b.unknown(owner)).collect();
            let mut rest = random.shuffled(&free).into_iter();
            let deck: Vec<i32> = (0..sv.deck)
                .map(|k| {
                    fixed.iter().find(|(f, _)| *f == k).map_or_else(|| rest.next().expect("one a place"), |(_, u)| *u)
                })
                .collect();
            seats.push(Rc::new(SeatState {
                name: sv.name.clone(),
                lp: sv.lp,
                hand: Rc::new(hand),
                deck: Rc::new(deck),
                extra: Rc::new(extra),
                gy: Rc::new(gy),
                banished: Rc::new(banished),
                monsters: Rc::new(monsters),
                spells: Rc::new(spells),
                field,
            }));
        }
        let emz = b.zones(&v.emz);
        // The seat's own unseen cards from its decklist, less every own Main Deck card it sees.
        let mut list: Vec<i32> = usize::try_from(src.seat)
            .ok()
            .and_then(|i| src.header.seats.get(i))
            .map(|s| s.main.clone())
            .unwrap_or_default();
        for (_, c) in &b.cards {
            if c.owner == src.seat
                && c.code != Self::UNKNOWN
                && !c.token
                && !c.extra_deck
                && let Some(at) = list.iter().position(|code| *code == c.code)
            {
                list.remove(at);
            }
        }
        let fill = random.shuffled(&list);
        for (k, u) in b.unknown_own.clone().iter().enumerate() {
            if let Some(code) = fill.get(k)
                && let Some(entry) = b.cards.iter_mut().find(|(key, _)| key == u)
            {
                entry.1.code = *code;
            }
        }
        let order = hash_map_order(&b.cards.iter().map(|(k, _)| *k).collect::<Vec<_>>());
        let cards: Vec<(i32, CardInst)> =
            order.iter().map(|k| b.cards.iter().find(|(key, _)| key == k).cloned().expect("a placed uid")).collect();
        let known = &b.known;
        let rf = |r: i32| known.get(&r).copied().unwrap_or(r);
        let highest = b.cards.iter().map(|(k, _)| *k).max().unwrap_or(0);
        let state = DuelState {
            cards: Rc::new(Cards::plain(cards)),
            seats: Rc::new(seats),
            emz: Rc::new(emz),
            turn: v.turn,
            active: v.active,
            phase: v.phase,
            chain: Rc::new(
                v.chain
                    .iter()
                    .map(|l| ChainLink {
                        uid: l.uid.map(rf),
                        targets: l.targets.iter().map(|t| rf(*t)).collect(),
                        ..l.clone()
                    })
                    .collect(),
            ),
            solo: v.solo,
            proposal: v.proposal.clone(),
            locks: Rc::new(v.locks.clone()),
            last_lock: v.locks.iter().map(|l| l.id).max().unwrap_or(0),
            resolved: Rc::new(v.resolved.iter().map(|r| rf(*r)).collect()),
            attacks: Rc::new(
                v.attacks
                    .iter()
                    .map(|a| Attack { attacker: rf(a.attacker), target: a.target.map(rf), ..a.clone() })
                    .collect(),
            ),
            opening: v.opening.clone(),
            next_uid: TOKEN_UIDS.max(highest.wrapping_add(1)),
            ..DuelState::default()
        };
        let header = DuelHeader {
            id: id.to_string(),
            seed,
            seats: src
                .header
                .seats
                .iter()
                .map(|s| SeatSetup { main: Vec::new(), extra: Vec::new(), ..s.clone() })
                .collect(),
            first: src.header.first,
            start: Some(state.clone()),
            ..src.header.clone()
        };
        DuelGame { header, entries: Vec::new(), cursor: 0, state: Rc::new(state), floor: 0 }
    }
}

/// The order a `java.util.HashMap<Int, …>` made with no size, filled with `keys` in turn, iterates them: by bucket, a
/// bucket's keys in the order they came. The table starts at 16, doubles past three quarters full, and doubles too
/// when a bucket of a table under 64 reaches nine keys; a resize keeps each bucket's order.
#[must_use]
pub fn hash_map_order(keys: &[i32]) -> Vec<i32> {
    let spread = |key: i32| key ^ ((key.cast_unsigned() >> 16).cast_signed());
    let slot =
        |key: i32, capacity: usize| usize::try_from(spread(key).cast_unsigned()).expect("32 bits") & (capacity - 1);
    let mut capacity = 16_usize;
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
        if size > capacity / 4 * 3 {
            resize(&mut buckets, &mut capacity);
        }
    }
    buckets.into_iter().flatten().collect()
}
