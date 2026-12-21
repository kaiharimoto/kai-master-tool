//! The answers the engine and the search keep, each held to the same answer worked out afresh, as Kotlin's
//! memo-against-old tests hold its own: over the tables of many walks, each a deal or a reference table played on by
//! moves and answers picked at random.
//!
//! What is kept, and from what: a table's place index and its cards' hashes from the table before it, a card's print for
//! every table that shares its position, a table's hash for its equality, a run's standing in its library, and the
//! order of two texts for the texts.

use std::rc::Rc;

use crate::kotlin::{self, random::Random};
use crate::kotlinx::{Map, Set, Typed};

use crate::board::board_card::CardPosition;

use super::action::Place;
use super::effects::card_script::{LevelChange, ProcKind};
use super::effects::fx_engine::{self, Chooser, Decision, Done, FxMove, FxPlay};
use super::effects::fx_ref;
use super::effects::fx_state::{FxState, FxTable};
use super::effects::goldfish::table_key::TableKey;
use super::mapper::board_library::{BoardLibrary, Standing};
use super::mapper::map_deal::MapDeal;
use super::mapper::map_line::MapLine;
use super::mapper::map_search;
use super::mapper::map_work::MapPlan;
use super::rules;
use super::search::battle_plan::state_hash;
use super::search::ladder::bench;
use super::state::DuelState;

/// Any legal answer to each choice, and whether it reads the choice's words.
struct Dice {
    random: Random,
    words: bool,
}

impl Dice {
    fn below(&mut self, n: usize) -> i32 {
        self.random.next_int_until(i32::try_from(n).expect("a few"))
    }
}

impl Chooser for Dice {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        match d {
            Decision::Cards(c) => {
                let n = i32::try_from(c.among.len()).expect("a few");
                let all: Vec<i32> = self.random.shuffled(&(0..n).collect::<Vec<_>>());
                let most = c.max.min(n);
                let take = if c.min < most { self.random.next_int_range(c.min, most + 1) } else { c.min.min(n) };
                all.into_iter().take(usize::try_from(take).expect("not below 0")).collect()
            }
            Decision::Order { triggers, .. } => {
                let n = i32::try_from(triggers.len()).expect("a few");
                self.random.shuffled(&(0..n).collect::<Vec<_>>())
            }
            Decision::YesNo { .. } => vec![self.below(2)],
            Decision::Zone { among, .. } => vec![self.below(among.len())],
            Decision::Position { among, .. } => vec![self.below(among.len())],
            Decision::Option { among, .. } | Decision::Declare { among, .. } => vec![self.below(among.len())],
        }
    }

    fn reads_words(&self) -> bool {
        self.words
    }
}

fn played(t: &FxTable, done: Done) -> FxTable {
    FxTable { state: done.state, fx: Rc::new(done.fx), ..t.clone() }
}

/// The tables the walks begin on: the reference table two players share, and hands of each bench deck.
fn starts() -> Vec<FxTable> {
    let kit = bench::kit();
    let mut out: Vec<FxTable> = (1..=6).map(|seed| fx_ref::full(seed).1).collect();
    for d in bench::decks() {
        for seed in 1..=4 {
            let hand: Vec<i32> = Random::new(seed).shuffled(&d.main).into_iter().take(5).collect();
            out.push(MapDeal::new(hand, true, seed, Vec::new()).table(&d.main, &d.extra, &kit).expect("a deal"));
        }
    }
    out
}

/// Every table of the walks and the one it was made from, `each` reading them.
fn walk(each: &mut dyn FnMut(&FxTable, &FxTable)) -> usize {
    let mut tables = 0;
    for (i, start) in starts().into_iter().enumerate() {
        let i = i64::try_from(i).expect("a few");
        for go in 0..8 {
            let mut dice = Dice { random: Random::new(i * 100 + go), words: false };
            let mut t = start.clone();
            for _ in 0..50 {
                let seat = fx_engine::next(&t);
                let moves: Vec<FxMove> = fx_engine::moves(&t, seat);
                if moves.is_empty() {
                    break;
                }
                let at = usize::try_from(dice.below(moves.len())).expect("not below 0");
                let FxPlay::Done(done) = fx_engine::play(&t, seat, &moves[at], &mut dice) else { continue };
                let next = played(&t, done);
                each(&t, &next);
                tables += 1;
                t = next;
            }
        }
    }
    tables
}

/// The same table with nothing kept of the tables before it.
fn afresh(t: &FxTable) -> FxTable {
    FxTable { state: Rc::new(DuelState::clone(&t.state)), ..t.clone() }
}

#[test]
fn a_key_from_kept_hashes_is_the_key_worked_out_afresh() {
    let tables = walk(&mut |before, next| {
        for ordered in [false, true] {
            // As a search asks: the table before is keyed, then the one made from it.
            let _ = TableKey::new(before, ordered).key();
            let kept = TableKey::new(next, ordered).key();
            assert_eq!(kept, TableKey::new(&afresh(next), ordered).key());
            assert_eq!(kept, TableKey::new(next, ordered).key(), "a table keyed twice");
        }
    });
    assert!(tables > 1_000, "{tables} tables");
}

/// `t` made into the table after it by `state` and `fx` alone: its cards' hashes handed on as a move hands them.
fn changed(t: &FxTable, state: impl Fn(&mut DuelState), fx: impl Fn(&mut FxState)) -> FxTable {
    let (mut s, mut f) = (DuelState::clone(&t.state), FxState::clone(&t.fx));
    state(&mut s);
    fx(&mut f);
    let s = Rc::new(s);
    s.made_from(&t.state);
    FxTable { state: s, fx: Rc::new(f), ..t.clone() }
}

#[test]
fn a_hash_is_not_kept_past_what_its_words_read() {
    let mut tried = [0; 4];
    let mut held = |kind: usize, before: &FxTable, next: &FxTable| {
        let _ = TableKey::new(before, false).key();
        let kept = TableKey::new(next, false).key();
        assert_eq!(kept, TableKey::new(&afresh(next), false).key());
        assert_ne!(kept, TableKey::new(before, false).key(), "a change the key reads");
        tried[kind] += 1;
    };
    let mut n = 0;
    walk(&mut |_, t| {
        let same = |_: &mut DuelState| ();
        n += 1;
        for (i, c) in t.state.cards.values().enumerate().filter(|(_, c)| !c.token) {
            let uid = c.uid;
            let lies_under = matches!(t.state.place_of(uid), Some(Place::Under(_)));
            // A few cards of each table, and every material, of which there are few.
            if (n + i) % 40 != 0 && !lies_under {
                continue;
            }
            // The card as it stood, marked otherwise.
            if !t.fx.sent.contains(&uid) {
                held(0, t, &changed(t, same, |f| _ = f.sent.insert(uid)));
            }
            if !t.fx.set_cards.contains(&uid) {
                held(0, t, &changed(t, same, |f| _ = f.set_cards.insert(uid)));
            }
            if !t.fx.proper.contains(&uid) {
                held(0, t, &changed(t, same, |f| _ = f.proper.insert(uid)));
            }
            if !t.fx.summoned.contains_key(&uid) {
                held(0, t, &changed(t, same, |f| _ = f.summoned.insert(uid, ProcKind::Flip)));
            }
            // Its Level changed on the field, then the change over.
            if matches!(t.state.place_of(uid), Some(Place::Zone(_))) && t.level(uid).is_some() {
                let life = t.fx.life(uid);
                let change = LevelChange { uid, life, to: Some(77), by: None, until: "turn".to_string() };
                let raised = changed(t, same, |f| f.levels.push(change.clone()));
                held(1, t, &raised);
                held(2, &raised, &changed(&raised, same, |f| _ = f.levels.pop()));
            }
            // The card it lies under turned, itself untouched.
            if let Some(Place::Under(u)) = t.state.place_of(uid) {
                let turned = |s: &mut DuelState| {
                    rules::with_card(s, u.host, |h| h.pos = CardPosition::FaceDownAtk).expect("a host");
                };
                held(3, t, &changed(t, turned, |_| ()));
            }
        }
    });
    assert!(tried.iter().all(|n| *n > 20), "{tried:?} tried");
}

#[test]
fn a_place_from_the_carried_index_is_where_the_card_stands() {
    let mut under = 0;
    let tables = walk(&mut |_, next| {
        // The first two asks of a table walk it, so the kept answer is what every ask past them reads.
        let fresh = |uid: i32| afresh(next).state.place_of(uid);
        for uid in next.state.cards.uids() {
            let _ = (next.state.place_of(*uid), next.state.place_of(*uid));
            let kept = next.state.place_of(*uid);
            assert_eq!(kept, fresh(*uid));
            under += u32::from(matches!(kept, Some(Place::Under(_))));
        }
    });
    assert!(tables > 1_000 && under > 0, "{tables} tables, {under} materials");
}

#[test]
fn a_print_kept_with_its_position_is_what_the_book_and_the_facts_say() {
    walk(&mut |_, next| {
        for c in next.state.cards.values() {
            if c.token {
                continue;
            }
            assert_eq!(next.code(c.uid), Some(next.book.canonical(c.code)));
            assert_eq!(next.card(c.uid), next.facts.get(c.code));
            assert_eq!(next.script(c.uid).map(|s| s.card), next.book.script(c.code).map(|s| s.card));
        }
        let watch = next.state.cards.values().filter(|c| !c.token && next.book.watches(c.code));
        let mut watchers: Vec<i32> = watch.map(|c| c.uid).collect();
        watchers.sort_unstable();
        let printed = next.state.cards.printed(&next.book, &next.facts).expect("one book and one pool");
        assert_eq!(printed.watchers, watchers);
    });
}

#[test]
fn equal_tables_hash_alike_and_the_rest_seldom_do() {
    let (mut met, mut same): (Vec<Rc<DuelState>>, u32) = (Vec::new(), 0);
    walk(&mut |_, next| {
        let s = &next.state;
        // The same table with its maps filled in another order, which Kotlin's equality does not read.
        let mut turned = DuelState::clone(s);
        turned.seen = Rc::new(Map(s.seen.0.iter().rev().map(|(u, v)| (*u, Rc::new(turn(v)))).collect()));
        turned.epoch = Rc::new(Map(s.epoch.0.iter().rev().copied().collect()));
        assert!(Typed::same(&**s, &turned) && state_hash(s) == state_hash(&turned));
        met.push(s.clone());
    });
    let hashes: Vec<u64> = met.iter().map(|s| state_hash(s)).collect();
    for i in 0..met.len() {
        for j in 0..i {
            let equal = met[i].same(&met[j]);
            assert!(!equal || hashes[i] == hashes[j]);
            same += u32::from(!equal && hashes[i] == hashes[j]);
        }
    }
    assert!(
        usize::try_from(same).expect("a few") * 20 < met.len(),
        "{same} pairs of {} tables under one hash",
        met.len()
    );
}

fn turn(v: &Set<i32>) -> Set<i32> {
    Set(v.0.iter().rev().copied().collect())
}

#[test]
fn a_chooser_that_reads_no_words_makes_the_same_play() {
    let mut choices = 0;
    walk(&mut |before, _| {
        let seat = fx_engine::next(before);
        for (i, m) in fx_engine::moves(before, seat).iter().enumerate() {
            let play = |words| {
                let random = Random::new(i64::try_from(i).expect("a few"));
                fx_engine::play(before, seat, m, &mut Dice { random, words })
            };
            match (play(true), play(false)) {
                (FxPlay::Done(a), FxPlay::Done(b)) => {
                    assert!(a.actions == b.actions && a.tags == b.tags && a.fx == b.fx && a.events == b.events);
                    assert!(a.state.same(&b.state));
                    choices += 1;
                }
                (FxPlay::Refused(a), FxPlay::Refused(b)) => assert_eq!(a, b),
                (a, b) => assert!(matches!((a, b), (FxPlay::Cancelled, FxPlay::Cancelled))),
            }
        }
    });
    assert!(choices > 1_000);
}

#[test]
fn a_run_s_standing_in_its_library_is_what_the_library_says() {
    let kit = bench::kit();
    let mut taken_in_all = 0;
    for d in bench::decks() {
        let plan = MapPlan::new(d.main.clone(), d.extra.clone(), &kit, 400, 60, map_search::none());
        let mut lib = BoardLibrary { deck: "a deck".to_string(), ..BoardLibrary::default() };
        let mut standing = Standing::of(&lib, true);
        // The third and fourth hands are dealt again once the scripts have moved.
        for (go, seed) in [1, 2, 3, 4, 3, 4, 5, 6].into_iter().enumerate() {
            let mut hand: Vec<i32> = Random::new(seed).shuffled(&d.main).into_iter().take(5).collect();
            hand.sort_unstable();
            let done = plan.map(&MapDeal::new(hand, true, 1, Vec::new()), Rc::new(|| false));
            if go == 4 {
                // The deck changed under the library: every board of it is stale, and one met again is live again.
                lib = lib.rebased("a deck", "other scripts");
                standing = Standing::of(&lib, true);
            }
            let taken = standing.admits(&done.ends);
            assert_eq!(taken, lib.admits(&done.ends, true));
            for e in &done.ends {
                assert_eq!(standing.knows(&e.key), lib.by_key(&e.key).is_some());
            }
            taken_in_all += taken.len();
            lib = lib.add(&done.deal, &taken, 1, 0).expect("the library's side");
            standing.took(&lib, &taken);
            assert!(standing.stands_as(&Standing::of(&lib, true)));
            assert!(lib.boards.is_sorted_by(|a, b| kotlin::compare(&a.key, &b.key).is_lt()));
        }
        let lines: Vec<&MapLine> = lib.boards.iter().flat_map(|b| &b.lines).take(120).collect();
        for a in &lines {
            for b in &lines {
                assert_eq!(a.text_order(b), kotlin::compare(&a.text(), &b.text()));
            }
        }
    }
    assert!(taken_in_all > 50, "{taken_in_all} boards");
}
