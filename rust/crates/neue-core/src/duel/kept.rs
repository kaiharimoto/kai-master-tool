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

use crate::board::board_card::{CardPosition, DuelPhase};

use super::action::{self, DuelAction, Move, Place, Zone};
use super::dice::{throw::DieStart, toss::Toss};
use super::effects::card_script::{LevelChange, ProcKind};
use super::effects::fx_engine::{self, Chooser, Decision, Done, FxMove, FxPlay};
use super::effects::fx_ref;
use super::effects::fx_state::{FxState, FxTable};
use super::effects::goldfish::table_key::TableKey;
use super::mapper::board_library::{BoardLibrary, Standing, starter_order};
use super::mapper::board_read::BoardTraits;
use super::mapper::map_deal::MapDeal;
use super::mapper::map_line::MapLine;
use super::mapper::map_search;
use super::mapper::map_work::{MapEnd, MapPlan};
use super::opening::Opening;
use super::rules;
use super::search::battle_plan::state_hash;
use super::search::ladder::bench;
use super::state::{
    Arrow, Attack, ChainLink, Chance, DuelState, Lock, PileKind, Proposal, ResponseWindow, SeatState, ZoneKind,
};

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
    let mut decks = 0;
    let tables = walk(&mut |before, next| {
        for ordered in [false, true] {
            // As a search asks: the table before is keyed, then the one made from it. A table keeps the hashes of its last
            // key alone, so each way of reading the Deck begins on tables that have none.
            let (before, next) = (afresh(before), afresh(next));
            let _ = TableKey::new(&before, ordered).key();
            next.state.made_from(&before.state);
            let kept = TableKey::new(&next, ordered).key();
            assert_eq!(kept, TableKey::new(&afresh(&next), ordered).key());
            assert_eq!(kept, TableKey::new(&next, ordered).key(), "a table keyed twice");
        }
        let decked = |t: &FxTable| t.state.seats.iter().map(|s| s.deck.len()).collect::<Vec<_>>();
        decks += u32::from(decked(before) != decked(next));
    });
    assert!(tables > 1_000 && decks > 100, "{tables} tables, {decks} of them with a card in or out of a Deck");
}

/// A shuffled Deck, no card of it touched: the key that reads its order is another, and the one that does not is the
/// same.
#[test]
fn a_hash_is_not_kept_past_a_deck_put_in_another_order() {
    let mut shuffled = 0;
    for t in starts() {
        let order: Vec<i32> = t.state.seats[0].deck.iter().rev().copied().collect();
        let codes = |u: &[i32]| u.iter().map(|u| t.code(*u)).collect::<Vec<_>>();
        if codes(&order) == codes(&t.state.seats[0].deck) {
            continue;
        }
        for ordered in [false, true] {
            let t = afresh(&t);
            // Its cards a table of the rules' own, as every table past the first is.
            let t = changed(&t, |s| rules::with_card(s, order[0], |_| ()).expect("a card of the Deck"), |_| ());
            let before = TableKey::new(&t, ordered).key();
            let turned = |s: &mut DuelState| {
                Rc::make_mut(&mut Rc::make_mut(&mut s.seats)[0]).deck = Rc::new(order.clone());
            };
            let next = changed(&t, turned, |_| ());
            let kept = TableKey::new(&next, ordered).key();
            assert_eq!(kept, TableKey::new(&afresh(&next), ordered).key());
            assert_eq!(kept == before, !ordered);
            shuffled += 1;
        }
    }
    assert!(shuffled > 20, "{shuffled} Decks shuffled");
}

/// Two copies are one choice exactly when their tokens are the same text, which is what Kotlin tells them apart by.
#[test]
fn what_a_token_is_written_from_tells_cards_apart_as_the_token_does() {
    let (mut n, mut apart) = (0, 0);
    let held = |t: &FxTable| {
        for ordered in [false, true] {
            let key = TableKey::new(t, ordered);
            let told: Vec<_> =
                t.state.cards.uids().iter().filter_map(|u| Some((key.told(*u)?, key.token(*u)))).collect();
            for (i, (a, x)) in told.iter().enumerate() {
                for (b, y) in &told[..i] {
                    assert_eq!(a == b, x == y, "{x} and {y}");
                }
            }
        }
    };
    walk(&mut |_, t| {
        n += 1;
        if n % 25 != 0 {
            return;
        }
        held(t);
        // One of a pile's cards turned, its copies left as they were.
        let turned = t.state.seats.iter().flat_map(|s| s.deck.iter().chain(s.gy.iter())).copied().step_by(7);
        for uid in turned.take(3) {
            let other = |c: CardPosition| {
                if c == CardPosition::FaceUpAtk { CardPosition::FaceDownDef } else { CardPosition::FaceUpAtk }
            };
            held(&changed(t, |s| rules::with_card(s, uid, |c| c.pos = other(c.pos)).expect("a card"), |_| ()));
            apart += 1;
        }
    });
    assert!(apart > 50, "{apart} cards turned");
}

/// A token gone from one side and another come on the other: as many cards, in other places among them.
#[test]
fn nothing_is_kept_by_position_where_the_positions_moved() {
    let on = |t: &FxTable, a: DuelAction| {
        let rules::Outcome::Ok(state) = rules::apply(&t.state, &a, None).expect("the table's own cards") else {
            panic!("refused: {a:?}")
        };
        FxTable { state, ..t.clone() }
    };
    let token = |seat, index, name: &str| {
        DuelAction::Token(action::Token {
            seat,
            to: Zone { seat, kind: ZoneKind::Monster, index },
            pos: CardPosition::FaceUpDef,
            code: 0,
            name: name.to_string(),
            atk: Some(0),
            def: Some(0),
            uid: None,
        })
    };
    let mut tried = 0;
    for t in starts() {
        let free = |seat: usize| t.state.seats[seat].monsters.iter().filter(|m| m.is_none()).count();
        if free(0) < 5 || free(1) < 5 {
            continue;
        }
        let uid = t.state.next_uid;
        let two = on(&on(&t, token(0, 0, "One")), token(1, 4, "Two"));
        // Marked, so that the two tables beside each other are both the rules' own.
        let kept = |s: &mut DuelState| rules::with_card(s, uid + 1, |_| ()).expect("the other token");
        let before = changed(&two, kept, |_| ());
        let _ = (TableKey::new(&before, false).key(), before.state.spots());
        let gone = Move { uid, to: Place::pile(0, PileKind::Gy, None), pos: None, how: None, over: false };
        let next = on(&on(&before, DuelAction::Move(gone)), token(0, 2, "Three"));
        let next = changed(&next, kept, |_| ());
        assert_eq!(before.state.cards.len(), next.state.cards.len());
        assert_ne!(before.state.cards.position(uid + 1), next.state.cards.position(uid + 1));
        assert!(!before.state.cards.same_positions(&next.state.cards));
        let _ = next.state.spots();
        for u in next.state.cards.uids() {
            assert_eq!(next.state.place_of(*u), afresh(&next).state.place_of(*u));
        }
        assert_eq!(TableKey::new(&next, false).key(), TableKey::new(&afresh(&next), false).key());
        tried += 1;
    }
    assert!(tried > 10, "{tried} tables");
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

/// A change made to a table.
type Change<'c> = Box<dyn Fn(&mut DuelState) + 'c>;

/// The search puts a table with the ones it met by this equality, so each property is asked: a table with any one of
/// them changed is another.
#[test]
fn a_table_with_any_property_changed_is_another() {
    let t = &*starts()[0].state.clone();
    let uid = t.cards.uids()[0];
    let first = |s: &mut DuelState, f: fn(&mut SeatState)| f(Rc::make_mut(&mut Rc::make_mut(&mut s.seats)[0]));
    let toss = Toss { start: DieStart::default(), reach: None };
    let changes: Vec<(&str, Change<'_>)> = vec![
        ("cards", Box::new(|s| rules::with_card(s, uid, |c| c.atk = Some(77)).expect("a card"))),
        ("a seat's life points", Box::new(move |s| first(s, |x| x.lp += 1))),
        ("a seat's name", Box::new(move |s| first(s, |x| x.name.push('x')))),
        ("a seat's hand", Box::new(move |s| first(s, |x| _ = Rc::make_mut(&mut x.hand).pop()))),
        ("a seat's Deck", Box::new(move |s| first(s, |x| Rc::make_mut(&mut x.deck).reverse()))),
        ("emz", Box::new(|s| Rc::make_mut(&mut s.emz)[0] = Some(77))),
        ("turn", Box::new(|s| s.turn += 1)),
        ("active", Box::new(|s| s.active = 1 - s.active)),
        ("phase", Box::new(|s| s.phase = DuelPhase::End)),
        (
            "chain",
            Box::new(|s| {
                let link = ChainLink { seat: 0, uid: None, note: "x".into(), targets: Vec::new(), negated: false };
                Rc::make_mut(&mut s.chain).push(link);
            }),
        ),
        ("arrows", Box::new(|s| Rc::make_mut(&mut s.arrows).push(Arrow { seat: 0, from: None, to: vec![uid] }))),
        ("seen", Box::new(|s| Rc::make_mut(&mut s.seen).0.push((7_777, Rc::new(Set(vec![0])))))),
        ("epoch", Box::new(|s| Rc::make_mut(&mut s.epoch).0.push((7_777, 1)))),
        (
            "window",
            Box::new(|s| s.window = Some(ResponseWindow { opener: 0, responder: 1, entry: 3, what: String::new() })),
        ),
        ("thinking", Box::new(|s| Rc::make_mut(&mut s.thinking).0.push(1))),
        ("conceded", Box::new(|s| s.conceded = Some(1))),
        ("solo", Box::new(|s| s.solo = !s.solo)),
        ("next_uid", Box::new(|s| s.next_uid += 1)),
        ("last_lock", Box::new(|s| s.last_lock += 1)),
        ("proposal", Box::new(|s| s.proposal = Some(Proposal { seat: 0, phase: None, end: true }))),
        (
            "locks",
            Box::new(|s| {
                let lock = Lock { id: 1, seat: 0, text: "x".to_string(), until: "turn".to_string() };
                Rc::make_mut(&mut s.locks).push(lock);
            }),
        ),
        ("resolved", Box::new(|s| Rc::make_mut(&mut s.resolved).push(uid))),
        ("attacks", Box::new(|s| Rc::make_mut(&mut s.attacks).push(Attack { seat: 0, attacker: uid, target: None }))),
        ("opening", Box::new(|s| s.opening = Some(Opening::default()))),
        ("chance", Box::new(move |s| Rc::make_mut(&mut s.chance).push(Chance { seat: 0, coin: true, value: 1, toss }))),
    ];
    assert!(t.same(&DuelState::clone(t)));
    for (what, change) in &changes {
        let mut other = DuelState::clone(t);
        change(&mut other);
        assert!(!t.same(&other) && !other.same(t), "{what}");
    }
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
    let (mut taken_in_all, mut judged_again) = (0, 0);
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
        // Boards it holds, met again and judged otherwise: better, worse, and better again once worse.
        let live: Vec<MapEnd> = plan
            .map(
                &MapDeal::new(
                    {
                        let mut h = lib.boards[0].lines[0].deal.hand.clone();
                        h.sort_unstable();
                        h
                    },
                    true,
                    1,
                    Vec::new(),
                ),
                Rc::new(|| false),
            )
            .ends
            .into_iter()
            .filter(|e| lib.by_key(&e.key).is_some_and(|b| !b.stale))
            .collect();
        for (i, by) in [3, -2, 5].into_iter().enumerate() {
            let Some(e) = live.get(i % live.len().max(1)) else { break };
            let traits = BoardTraits { interruptions: e.traits.interruptions + by, ..e.traits.clone() };
            let again = [MapEnd { traits, ..e.clone() }];
            lib =
                lib.add(&MapDeal::new(e.line.deal.hand.clone(), true, 1, Vec::new()), &again, 2, 0).expect("its side");
            standing.took(&lib, &again);
            assert!(standing.stands_as(&Standing::of(&lib, true)), "a board judged {by} otherwise");
            judged_again += 1;
        }
        let lines: Vec<&MapLine> = lib.boards.iter().flat_map(|b| &b.lines).take(120).collect();
        for a in &lines {
            for b in &lines {
                assert_eq!(a.text_order(b), kotlin::compare(&a.text(), &b.text()));
            }
        }
    }
    assert!(taken_in_all > 50 && judged_again > 5, "{taken_in_all} boards, {judged_again} judged again");
}

#[test]
fn starters_are_in_the_order_of_their_texts() {
    let text = |v: &Vec<i32>| v.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    let cards = [1, 9, 12, 123, 1_234, 900_000_001];
    let mut all: Vec<Vec<i32>> = vec![Vec::new()];
    for a in cards {
        all.push(vec![a]);
        for b in cards {
            all.push(vec![a, b]);
            all.extend(cards.map(|c| vec![a, b, c]));
        }
    }
    for a in &all {
        for b in &all {
            let whole = a.len().cmp(&b.len()).then_with(|| kotlin::compare(&text(a), &text(b)));
            assert_eq!(starter_order(a, b), whole, "{a:?} and {b:?}");
        }
    }
}
