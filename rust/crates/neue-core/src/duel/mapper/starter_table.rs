//! `core/duel/mapper/StarterTable.kt`: every engine card alone, and every pair of them, mapped beside the deck's own
//! cards that do nothing, the library's beginning and the answer to which cards start the deck.
//!
//! `runOn` spreads the same maps over workers, as the settings' crew does here ([`super::map_work`]): the same rows and
//! library however many there are. Its file is [`super::mapper_files::StarterRun`].
//!
//! Parity lane: `mapper-library`.

use crate::duel::mapper::map_work::Crew;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::duel::effects::card_script::{Kind, Proc, Where};
use crate::duel::effects::goldfish::end_board;
use crate::duel::effects::goldfish::hands;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::hand::{self, HandConstraint, HandQuery};
use crate::kotlinx_class;

use super::board_library::BoardLibrary;
use super::board_read::BoardCards;
use super::map_deal::MapDeal;
use super::map_search::{self, MovePrior};
use super::map_work::{self, MapDone, MapPlan};

/// `StarterTable.ORDER_SEEDS`: deck orders a starter is mapped over when a script reads the order.
pub const ORDER_SEEDS: i32 = 3;

kotlinx_class! {
    /// `StarterTable.Row`: one starter mapped.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Row {
        /// `cards`, sorted.
        "cards" => pub cards: Vec<i32> = Vec::new(),
        /// `ends`: the boards it reaches, by key, in the order met.
        "ends" => pub ends: Vec<String> = Vec::new(),
        /// `complete`.
        "complete" => pub complete: bool = true,
        /// `moves`.
        "moves" => pub moves: i32 = 0,
        /// `odds`: the chance of opening it.
        "odds" => pub odds: f64 = 0.0,
        /// `together`: for a pair, the boards neither card reaches alone.
        "together" => pub together: Vec<String> = Vec::new(),
        /// `fodder`.
        "fodder" => pub fodder: Vec<i32> = Vec::new(),
        /// `seeds`: the deck orders it was mapped over.
        "seeds" => pub seeds: i32 = 1,
    }
}

/// `StarterTable.Result`: the table and the library it grew.
#[derive(Debug, Clone)]
pub struct Table {
    /// `rows`.
    pub rows: Vec<Row>,
    /// `library`.
    pub library: BoardLibrary,
}

fn canonical(main: &[i32], kit: &GoldfishKit) -> Vec<i32> {
    main.iter().map(|c| kit.canonical(*c)).collect()
}

/// `engine(main, kit)`: the deck's engine cards, those with a trusted script that start something, sorted.
#[must_use]
pub fn engine(main: &[i32], kit: &GoldfishKit) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for c in canonical(main, kit) {
        if !out.contains(&c) && kit.book.has(c) && !answer_only(c, kit) {
            out.push(c);
        }
    }
    out.sort_unstable();
    out
}

/// `answerOnly(code, kit)`: every effect answers the other player and none is used from the field.
#[must_use]
pub fn answer_only(code: i32, kit: &GoldfishKit) -> bool {
    let Some(s) = kit.book.script(code) else { return false };
    if s.summon.as_ref().is_some_and(|sm| sm.procs.iter().any(|p| matches!(p, Proc::Inherent(_)))) {
        return false;
    }
    !s.effects.is_empty()
        && s.effects.iter().all(|e| {
            e.kind != Kind::Ignition
                && !e.from.0.contains(&Where::MonsterZone)
                && !e.from.0.contains(&Where::FieldZone)
                && end_board::answers(e)
        })
}

/// `fodder(starter, main, kit, first)`: the deck's inert cards dealt beside `starter`, as many as the hand has room
/// for, lowest passcode first.
#[must_use]
pub fn fodder(starter: &[i32], main: &[i32], kit: &GoldfishKit, first: bool) -> Vec<i32> {
    let mut left = canonical(main, kit);
    for c in starter {
        if let Some(i) = left.iter().position(|x| x == c) {
            left.remove(i);
        }
    }
    let room = hands::size(first).saturating_sub(starter.len());
    let mut inert: Vec<i32> = left.into_iter().filter(|c| kit.inert(*c)).collect();
    inert.sort_unstable();
    inert.truncate(room);
    inert
}

/// `starters(main, kit, pairs)`: every one-card starter, then every pair (a card with itself only with two copies).
#[must_use]
pub fn starters(main: &[i32], kit: &GoldfishKit, pairs: bool) -> Vec<Vec<i32>> {
    let e = engine(main, kit);
    let canon = canonical(main, kit);
    let copies = |c: i32| canon.iter().filter(|x| **x == c).count();
    let mut out: Vec<Vec<i32>> = e.iter().map(|c| vec![*c]).collect();
    if pairs {
        for i in 0..e.len() {
            for j in i..e.len() {
                if i == j && copies(e[i]) < 2 {
                    continue;
                }
                out.push(vec![e[i], e[j]]);
            }
        }
    }
    out
}

/// `odds(cards, main, handSize, kit)`: the chance an opening hand of `hand_size` holds `cards`.
#[must_use]
pub fn odds(cards: &[i32], main: &[i32], hand_size: i32, kit: &GoldfishKit) -> f64 {
    let canon = canonical(main, kit);
    let mut need: Vec<(i32, i32)> = Vec::new();
    for c in cards {
        match need.iter_mut().find(|(k, _)| k == c) {
            Some(n) => n.1 += 1,
            None => need.push((*c, 1)),
        }
    }
    let sizes: BTreeMap<String, i32> = need
        .iter()
        .map(|(c, _)| (c.to_string(), i32::try_from(canon.iter().filter(|x| *x == c).count()).expect("a few")))
        .collect();
    let query = HandQuery {
        constraints: need
            .iter()
            .map(|(c, n)| HandConstraint { group_key: c.to_string(), min: *n, max: hand_size })
            .collect(),
    };
    hand::probability(&sizes, i32::try_from(canon.len()).expect("a deck"), hand_size, &query)
}

/// `StarterTable.run`'s settings beyond the deck, as Kotlin's parameters take them.
#[derive(Clone)]
pub struct Settings {
    /// `first`.
    pub first: bool,
    /// `seed`.
    pub seed: i64,
    /// `budget`.
    pub budget: i32,
    /// `pairs`.
    pub pairs: bool,
    /// `withFodder`.
    pub with_fodder: bool,
    /// `seeds`.
    pub seeds: i32,
    /// `run`: none for the library's runs plus one.
    pub run: Option<i32>,
    /// `prior`.
    pub prior: Rc<dyn MovePrior>,
    /// `at`.
    pub at: i64,
    /// `cancelled`.
    pub cancelled: Rc<dyn Fn() -> bool>,
    /// `workers`: who maps. No answer is another for it.
    pub crew: Crew,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            first: true,
            seed: 1,
            budget: map_search::DEFAULT_BUDGET,
            pairs: true,
            with_fodder: true,
            seeds: ORDER_SEEDS,
            run: None,
            prior: map_search::none(),
            at: 0,
            cancelled: Rc::new(|| false),
            crew: Crew::default(),
        }
    }
}

/// `run(main, extra, kit, library, …)`: every starter mapped into the library, one after another in [`starters`]'
/// order; the rows so far when cancelled, the one it stopped in incomplete.
///
/// # Errors
///
/// A library going the other way that already holds boards, where Kotlin's `require` throws.
pub fn run(
    main: &[i32],
    extra: &[i32],
    kit: &GoldfishKit,
    library: &BoardLibrary,
    set: &Settings,
) -> Result<Table, String> {
    run_telling(main, extra, kit, library, set, &mut |_, _| {})
}

/// [`run`], told after each starter mapped in every order: how many are, of how many.
///
/// # Errors
///
/// As [`run`].
pub fn run_telling(
    main: &[i32],
    extra: &[i32],
    kit: &GoldfishKit,
    library: &BoardLibrary,
    set: &Settings,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Table, String> {
    let canon_main = canonical(main, kit);
    let plan = MapPlan::new(
        canon_main.clone(),
        canonical(extra, kit),
        kit,
        set.budget,
        map_search::DEFAULT_DEPTH,
        set.prior.clone(),
    );
    let list = starters(&canon_main, kit, set.pairs);
    let orders = if plan.ordered { set.seeds.max(1) } else { 1 };
    let fodders: Vec<Vec<i32>> = list
        .iter()
        .map(|s| if set.with_fodder { fodder(s, &canon_main, kit, set.first) } else { Vec::new() })
        .collect();
    let hand = i32::try_from(hands::size(set.first)).expect("a hand");
    let odds: Vec<f64> = list.iter().map(|s| odds(s, &canon_main, hand, kit)).collect();
    let mut deals: Vec<MapDeal> = Vec::new();
    for (i, s) in list.iter().enumerate() {
        for o in 0..orders {
            deals.push(MapDeal::new(s.clone(), set.first, set.seed.wrapping_add(i64::from(o)), fodders[i].clone()));
        }
    }
    let per = usize::try_from(orders).expect("a few orders");
    let dones = map_work::all(&plan, &set.crew, &deals, &set.cancelled, &mut |n| {
        if n % per == 0 {
            progress(n / per, list.len());
        }
    });
    let run = set.run.unwrap_or_else(|| library.runs.wrapping_add(1));
    fold(&list, &fodders, &odds, orders, &dones, library, set.first, run, set.at)
}

#[allow(clippy::too_many_arguments)]
fn fold(
    list: &[Vec<i32>],
    fodders: &[Vec<i32>],
    odds: &[f64],
    orders: i32,
    dones: &[Option<MapDone>],
    library: &BoardLibrary,
    first: bool,
    run: i32,
    at: i64,
) -> Result<Table, String> {
    let mut lib = library.clone();
    if lib.boards.is_empty() && lib.first != first {
        lib = BoardLibrary { first, ..lib };
    }
    let per = usize::try_from(orders).expect("a few orders");
    let mut rows: Vec<Row> = Vec::new();
    let mut alone: Vec<(i32, Vec<BoardCards>)> = Vec::new();
    for (i, cards) in list.iter().enumerate() {
        let mine = &dones[i * per..(i + 1) * per];
        if mine.iter().all(Option::is_none) {
            break;
        }
        let mut keys: Vec<String> = Vec::new();
        let mut boards: Vec<(String, BoardCards)> = Vec::new();
        let mut complete = true;
        let mut moves: i32 = 0;
        for d in mine {
            let Some(d) = d else {
                complete = false;
                continue;
            };
            for e in &d.ends {
                if !keys.contains(&e.key) {
                    keys.push(e.key.clone());
                }
                match boards.iter_mut().find(|(k, _)| *k == e.key) {
                    Some(b) => b.1 = e.cards.clone(),
                    None => boards.push((e.key.clone(), e.cards.clone())),
                }
            }
            complete = complete && d.complete;
            moves = moves.wrapping_add(d.moves);
        }
        if cards.len() == 1 {
            let mut set: Vec<BoardCards> = Vec::new();
            for (_, b) in &boards {
                if !set.contains(b) {
                    set.push(b.clone());
                }
            }
            match alone.iter_mut().find(|(c, _)| *c == cards[0]) {
                Some(a) => a.1 = set,
                None => alone.push((cards[0], set)),
            }
        }
        let made_alone = |a: i32, other: i32, b: &BoardCards| -> bool {
            let own: &[BoardCards] = alone.iter().find(|(c, _)| *c == a).map_or(&[], |(_, s)| s.as_slice());
            if own.contains(b) {
                return true;
            }
            let Some(at) = b.hand.iter().position(|c| *c == other) else { return false };
            let mut rest = b.hand.clone();
            rest.remove(at);
            own.contains(&BoardCards { hand: rest, ..b.clone() })
        };
        let together: Vec<String> = if cards.len() == 2 {
            keys.iter()
                .filter(|k| {
                    let b = &boards.iter().find(|(x, _)| x == *k).expect("a board met").1;
                    !made_alone(cards[0], cards[1], b) && !made_alone(cards[1], cards[0], b)
                })
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let done: Vec<&MapDone> = mine.iter().flatten().collect();
        let own: Vec<String> = if together.is_empty() {
            Vec::new()
        } else {
            let theirs: Vec<_> =
                done.iter().flat_map(|d| d.ends.iter().filter(|e| together.contains(&e.key)).cloned()).collect();
            lib.admits(&theirs, false).into_iter().map(|e| e.key).collect()
        };
        for d in &done {
            let mut taken = lib.admits(&d.ends, true);
            taken.extend(d.ends.iter().filter(|e| own.contains(&e.key)).cloned());
            let mut unique = Vec::new();
            for e in taken {
                if !unique.iter().any(|u: &super::map_work::MapEnd| u.key == e.key) {
                    unique.push(e);
                }
            }
            lib = lib.add(&d.deal, &unique, run, at)?;
        }
        rows.push(Row {
            cards: cards.clone(),
            ends: keys,
            complete,
            moves,
            odds: odds[i],
            together,
            fodder: fodders[i].clone(),
            seeds: orders,
        });
    }
    Ok(Table { rows, library: lib })
}
