//! Hidden stays hidden over a network: whole duels are played through a Lounge room's table, each move sent by the refs its
//! seat was given, and after every one each viewer's message is read for what that viewer has never been shown: a card's
//! name or passcode, its number at the table, which is its place in the deck, and the duel's seed.
//!
//! The same duels are played again with the cards a viewer never saw put the other way about, and the viewer is sent the
//! same bytes; so is the answer to every move a guest may try on a card it cannot see. The words players put in the log are
//! blanked: Kotlin passes on what a person types.

mod hidden;

use std::collections::HashSet;
use std::rc::Rc;

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{self, DuelAction, Pile, Place, Zone};
use neue_core::duel::log::{DuelGame, DuelRecord};
use neue_core::duel::lounge::lounge_talk;
use neue_core::duel::lounge::lounge_wire::{self, LoungeWire, Table};
use neue_core::duel::lounge::room_table::{RoomTable, Viewer};
use neue_core::duel::net::duel_wire::{ALWAYS, Intent, Update, Wire};
use neue_core::duel::net::{duel_host, duel_mirror};
use neue_core::duel::opening::Opening;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::view::{DuelSight, DuelView, ViewCard};
use neue_core::kotlin::random::Random;

use hidden::{Named, counted, ever_seen, logs, swapped};

/// A seed no other number of a message reads as.
const SEED: i64 = 7_318_520_946_137;

/// The made-up duels, each with a seed of its own.
fn seeded() -> Vec<DuelRecord> {
    let mut all = logs();
    for (r, k) in all.iter_mut().zip(0..) {
        r.header.seed = SEED + k;
    }
    all
}

/// The message as it leaves for the browser.
fn sent(u: &Update) -> String {
    lounge_wire::encode(&LoungeWire::Table(Table { wire: Wire::Update(u.clone()) })).expect("writes")
}

/// Every made-up passcode a text holds, alone or in a card's name.
fn passcodes(text: &str) -> HashSet<i32> {
    let numbers = text.split(|c: char| !c.is_ascii_digit());
    numbers.filter_map(|n| n.parse().ok()).filter(|n| (900_000_001..900_001_000).contains(n)).collect()
}

fn refs_of(c: &ViewCard, out: &mut Vec<i32>) {
    out.push(c.reference);
    c.under.iter().for_each(|u| refs_of(u, out));
}

/// Every number a view gives a card.
fn refs(v: &DuelView) -> Vec<i32> {
    let mut out = Vec::new();
    for s in &v.seats {
        let piles = [&s.hand, &s.extra, &s.gy, &s.banished].into_iter().flatten();
        let field = s.monsters.iter().chain(&s.spells).chain([&s.field]).flatten();
        let known = s.deck_known.0.iter().map(|(_, c)| c);
        piles.chain(field).chain(known).for_each(|c| refs_of(c, &mut out));
    }
    v.emz.iter().flatten().for_each(|c| refs_of(c, &mut out));
    v.chain.iter().for_each(|l| out.extend(l.uid.iter().chain(&l.targets)));
    v.arrows.iter().for_each(|a| out.extend(a.from.iter().chain(&a.to)));
    v.attacks.iter().for_each(|a| out.extend([a.attacker].iter().chain(&a.target)));
    out
}

/// The log's moves, played at a room's table; one that does not fit there any more is passed over.
fn played(r: &DuelRecord, watch: &mut dyn FnMut(&RoomTable, usize)) {
    let g = DuelGame::of(r).expect("a duel");
    let mut t = RoomTable::new(DuelGame { cursor: 0, state: g.state_at(0).expect("a log"), floor: 0, ..g.clone() });
    t.game.entries.clear();
    t = t.set_windows(0, ALWAYS);
    for (k, e) in g.entries.iter().enumerate() {
        let from = t.game.cursor;
        match (e.seat, k % 13) {
            // A seat's own move, by the numbers it was given, past any window the table opened.
            (Some(seat @ 0..=1), n) if n != 12 => {
                let action = as_sent(&t, seat, &e.action);
                let intent = Intent::new(0, vec![action], true);
                t = t.intent(seat, &intent, 5, &Provenance::default(), None).expect("a table").table;
                if n == 6 {
                    t = t.ask_take_back(seat).answer_take_back(1 - seat, true).expect("a table").table;
                }
            }
            _ => {
                let made = t.game.act(std::slice::from_ref(&e.action), e.seat, 5, false, None, &[]).expect("a table");
                t.game = made.game;
            }
        }
        watch(&t, from);
    }
}

/// A move as a seat's page sends it: the cards it was never shown by their veils.
fn as_sent(t: &RoomTable, seat: i32, a: &DuelAction) -> DuelAction {
    let s = &t.game.state;
    let number = |uid: i32| {
        let seen = neue_core::duel::view::DuelSight::sees(s, uid, Some(seat));
        if seen || !s.cards.contains(uid) { uid } else { veil(t, uid) }
    };
    match a {
        DuelAction::Move(m) => DuelAction::Move(action::Move { uid: number(m.uid), ..m.clone() }),
        DuelAction::Position(p) => DuelAction::Position(action::Position { uid: number(p.uid), ..p.clone() }),
        other => other.clone(),
    }
}

/// The number a card goes by for whoever may not see it.
fn veiled(s: &DuelState, secret: i64, uid: i32) -> i32 {
    let turned = s.epoch.0.iter().find(|(u, _)| *u == uid).map_or(0, |(_, n)| *n);
    DuelView::veil(secret, uid, turned)
}

fn veil(t: &RoomTable, uid: i32) -> i32 {
    veiled(&t.game.state, t.secret(), uid)
}

const VIEWERS: [Viewer; 3] = [Viewer::Seat(0), Viewer::Seat(1), Viewer::Watcher { public_only: true }];

#[test]
fn no_message_tells_a_viewer_of_a_card_it_was_never_shown() {
    let (mut read, mut hid) = (0, 0);
    for (k, r) in seeded().iter().enumerate() {
        let seed = r.header.seed.to_string();
        played(r, &mut |t, from| {
            for viewer in VIEWERS {
                let sight = viewer.sight().expect("not everything");
                let u = t.update(viewer, from, &Named).expect("a table");
                let whole = t.update(viewer, 0, &Named).expect("a table");
                let shown = ever_seen(&t.game, sight);
                let cards = &t.game.state.cards;
                let codes: HashSet<i32> = shown.iter().filter_map(|uid| cards.get(*uid)).map(|c| c.code).collect();
                for text in [sent(&u), sent(&whole)] {
                    let told = passcodes(&text);
                    let more: Vec<&i32> = told.difference(&codes).collect();
                    assert!(more.is_empty(), "duel {k}, {viewer:?}: told of {more:?}: {text}");
                    assert!(!text.contains(&seed), "duel {k}, {viewer:?}: told the seed");
                }
                for n in refs(&u.view) {
                    assert!(n < 0 || shown.contains(&n), "duel {k}, {viewer:?}: given card {n}, never shown");
                }
                read += 1;
                hid += usize::from(shown.len() < cards.len());
            }
            let all = t.update(Viewer::Watcher { public_only: false }, 0, &Named).expect("a table");
            assert!(!sent(&all).contains(&seed), "duel {k}: a watcher told the seed");
        });
    }
    assert!(read > 4_000 && hid > 4_000, "{read} messages read, {hid} with something to hide");
}

/// What a viewer is sent all through a duel, and what it is told when it asks Ai.
fn all_told(r: &DuelRecord, viewer: Viewer) -> Vec<String> {
    let sight = viewer.sight().expect("not everything");
    let mut out = Vec::new();
    played(r, &mut |t, from| {
        out.push(sent(&t.update(viewer, from, &Named).expect("a table")));
        if from % 9 == 0 {
            let cue = lounge_talk::cue("One", "why?", Some(&t.game), sight, &Named);
            out.push(cue.map_or_else(|_| "threw".to_string(), |said| counted(&said)));
        }
    });
    out
}

#[test]
fn a_viewer_is_sent_the_same_whatever_it_cannot_see() {
    let mut dealt = 0;
    for (k, r) in seeded().iter().enumerate() {
        for viewer in VIEWERS {
            // What the viewer sees as this table plays it, and in the log as it was.
            let mut shown = HashSet::new();
            played(r, &mut |t, _| shown.extend(ever_seen(&t.game, viewer.sight().expect("not everything"))));
            let dice = i64::try_from(k).expect("a seed");
            let Some(other) = swapped(r, &shown, &mut Random::new(dice)) else { continue };
            let (one, two) = (all_told(r, viewer), all_told(&other, viewer));
            assert_eq!(one.len(), two.len());
            for (i, (a, b)) in one.iter().zip(&two).enumerate() {
                assert_eq!(a, b, "duel {k}, {viewer:?}, message {i}");
            }
            dealt += 1;
        }
    }
    assert!(dealt > 90, "{dealt} duels dealt otherwise");
}

/// Everything a guest may try on a card by one number.
fn tried(seat: i32, n: i32) -> Vec<DuelAction> {
    let zone = Zone { seat, kind: ZoneKind::Monster, index: 4 };
    let to = |to: Place, pos| DuelAction::Move(action::Move { uid: n, to, pos, how: None, over: false });
    let pile = |seat, kind| Place::Pile(Pile { seat, kind, at: None });
    let up = Some(CardPosition::FaceUpAtk);
    vec![
        to(Place::Zone(zone), up),
        to(pile(seat, PileKind::Hand), None),
        to(pile(1 - seat, PileKind::Gy), None),
        to(pile(1 - seat, PileKind::Banished), up),
        DuelAction::Position(action::Position { uid: n, pos: CardPosition::FaceUpAtk }),
        DuelAction::Reveal(action::Reveal { seat, uids: vec![n], to: None }),
        DuelAction::Target(action::Target { seat, from: None, to: vec![n], on: true }),
        DuelAction::Attack(action::Attack { seat, attacker: n, target: Some(n) }),
    ]
}

#[test]
fn a_refusal_says_nothing_of_the_card_it_is_about() {
    let mut asked = 0;
    for (k, r) in seeded().iter().enumerate() {
        let g = DuelGame::of(r).expect("a duel");
        for seat in [0, 1] {
            let shown = ever_seen(&g, seat);
            let Some(other) = swapped(r, &shown, &mut Random::new(3)) else { continue };
            let other = DuelGame::of(&other).expect("the same moves on other cards");
            let secret = r.header.seed;
            for uid in g.state.cards.values().map(|c| c.uid).filter(|uid| !shown.contains(uid)) {
                let hidden = veiled(&g.state, secret, uid);
                for n in [uid, hidden] {
                    for a in tried(seat, n) {
                        let a = [a];
                        let one = duel_host::resolve(&g.state, seat, secret, &a, None);
                        let two = duel_host::resolve(&other.state, seat, secret, &a, None);
                        assert_eq!(one, two, "duel {k}, seat {seat}, {a:?}");
                        // By its own number, a card never shown is out of reach altogether.
                        assert!(n < 0 || one.is_err(), "duel {k}, seat {seat}, reached {a:?}");
                        asked += 1;
                    }
                }
            }
        }
    }
    assert!(asked > 10_000, "{asked} moves tried");
}

/// What a guest is told of its own Deck, and what comes of a card named out of it, are the same whatever order the cards nobody
/// knows the place of lie in.
#[test]
fn an_open_deck_says_nothing_of_its_order() {
    let mut asked = 0;
    for (k, r) in seeded().iter().enumerate() {
        let mut dice = Random::new(i64::try_from(k).expect("a seed"));
        played(r, &mut |t, from| {
            if from % 7 != 0 {
                return;
            }
            for seat in [0, 1] {
                let at = usize::try_from(seat).expect("a seat");
                let other = shuffled(&t.game.state, at, &mut dice);
                let told = duel_host::deck(&t.game.state, seat, &Named);
                assert_eq!(told, duel_host::deck(&other, seat, &Named), "duel {k}, at {from}");
                for i in 0..told.len() {
                    let uid = duel_mirror::name_ref(seat, i32::try_from(i).expect("a place"));
                    let to = Place::Pile(Pile { seat, kind: PileKind::Hand, at: None });
                    let a = [DuelAction::Move(action::Move { uid, to, pos: None, how: None, over: false })];
                    let made = |s: &DuelState| duel_host::resolve(s, seat, t.secret(), &a, Some(&told));
                    assert_eq!(made(&t.game.state), made(&other), "duel {k}, at {from}: {i}");
                    assert!(made(&other).is_ok());
                    asked += 1;
                }
            }
        });
    }
    assert!(asked > 4_000, "{asked} cards named");
}

/// Two moves in one message, one of them a card named out of the Deck: what the guest sees after both, and what they are
/// refused with, are the same whatever order the Deck lay in.
#[test]
fn a_message_that_names_a_card_says_nothing_of_the_order_by_another_move() {
    let (mut asked, mut made) = (0, 0);
    for (k, r) in seeded().iter().enumerate() {
        let mut dice = Random::new(i64::try_from(k).expect("a seed"));
        played(r, &mut |t, from| {
            if from % 29 != 0 {
                return;
            }
            for seat in [0, 1] {
                let told = duel_host::deck(&t.game.state, seat, &Named);
                let mut twin = t.clone();
                let at = usize::try_from(seat).expect("a seat");
                twin.game.state = Rc::new(shuffled(&t.game.state, at, &mut dice));
                let hand = Place::Pile(Pile { seat, kind: PileKind::Hand, at: None });
                let gy = Place::Pile(Pile { seat, kind: PileKind::Gy, at: None });
                let to = |uid, to| DuelAction::Move(action::Move { uid, to, pos: None, how: None, over: false });
                let shows = |uid| DuelAction::Reveal(action::Reveal { seat, uids: vec![uid], to: None });
                let own = t.game.state.seats[at].hand.first().copied();
                let mut others = vec![to(duel_mirror::deck_ref(seat, 3), gy), shows(duel_mirror::deck_ref(seat, 5))];
                for place in [None, Some(0), Some(-1), Some(1), Some(5), Some(99)] {
                    let deck = Place::Pile(Pile { seat, kind: PileKind::Deck, at: place });
                    others.extend(own.map(|uid| to(uid, deck)));
                    others.push(to(duel_mirror::name_ref(seat, 1), deck));
                }
                for i in (0..told.len()).step_by(5) {
                    let named = to(duel_mirror::name_ref(seat, i32::try_from(i).expect("a place")), hand);
                    for other in &others {
                        for pair in [[named.clone(), other.clone()], [other.clone(), named.clone()]] {
                            let after = |t: &RoomTable| {
                                let mut w = Intent::new(1, pair.to_vec(), true);
                                w.deck = Some(told.clone());
                                let by = Provenance { by: Provenance::GUEST.into(), ..Provenance::default() };
                                let done = t.intent(seat, &w, 0, &by, Some(&Named)).expect("an answer");
                                let seen = done.table.update(Viewer::Seat(seat), 0, &Named).expect("a table");
                                (done.refused, sent(&seen))
                            };
                            let (one, two) = (after(t), after(&twin));
                            assert_eq!(one, two, "duel {k}, at {from}, seat {seat}: {pair:?}");
                            asked += 1;
                            made += usize::from(one.0.is_none());
                        }
                    }
                }
            }
        });
    }
    assert!(asked > 2_000 && made > 500, "{asked} pairs, {made} made");
}

/// Before the opening roll is decided nobody looks at their hand, so a Deck does not say what is missing from it, told or
/// asked; and once the duel is over it says nothing more.
#[test]
fn a_deck_answers_nothing_before_the_roll_or_after_the_end() {
    for r in seeded() {
        let mut s = (*DuelGame::of(&r).expect("a duel").state).clone();
        let told = duel_host::deck(&s, 0, &Named);
        // One player's table has no guest, and no end.
        if told.is_empty() || s.solo {
            continue;
        }
        let mut over = s.clone();
        over.conceded = Some(1);
        s.opening = Some(Opening::default());
        let to = Place::Pile(Pile { seat: 0, kind: PileKind::Hand, at: None });
        let uid = duel_mirror::name_ref(0, 0);
        let one = |s: &DuelState, code: i32| {
            let a = [DuelAction::Move(action::Move { uid, to, pos: None, how: None, over: false })];
            duel_host::resolve(s, 0, r.header.seed, &a, Some(&[code]))
        };
        for s in [&s, &over] {
            assert!(duel_host::deck(s, 0, &Named).is_empty());
            assert!(one(s, told[0]).is_err());
            assert_eq!(one(s, told[0]), one(s, 1), "a card that is there is refused as one that is not");
        }
    }
}

/// A card's number is given by the decklist, which its player wrote, so a move by number beside a card named out of the Deck
/// would tell which of them were drawn: the refusal is one for every card they are not shown, wherever it lies.
#[test]
fn a_number_beside_a_named_card_says_nothing_of_where_it_lies() {
    let mut asked = 0;
    for r in seeded() {
        let mut s = (*DuelGame::of(&r).expect("a duel").state).clone();
        let told = duel_host::deck(&s, 0, &Named);
        if told.is_empty() || s.solo {
            continue;
        }
        let mut over = s.clone();
        over.conceded = Some(1);
        let playing = s.clone();
        s.opening = Some(Opening::default());
        let pile = |kind| Place::Pile(Pile { seat: 0, kind, at: None });
        let to = |uid, kind| DuelAction::Move(action::Move { uid, to: pile(kind), pos: None, how: None, over: false });
        let named = to(duel_mirror::name_ref(0, 0), PileKind::Hand);
        let secret = r.header.seed;
        let own: Vec<i32> = playing.cards.values().filter(|c| c.owner == 0).map(|c| c.uid).collect();
        let ask = |s: &DuelState, pair: [DuelAction; 2]| duel_host::resolve(s, 0, secret, &pair, Some(&told));
        for uid in own {
            for n in [uid, veiled(&playing, secret, uid)] {
                let other = to(n, PileKind::Gy);
                for pair in [[other.clone(), named.clone()], [named.clone(), other.clone()]] {
                    for silent in [&s, &over] {
                        let no = Err("That card is no longer in the deck".to_string());
                        assert_eq!(ask(silent, pair.clone()), no, "{pair:?}");
                    }
                    if !DuelSight::sees(&playing, uid, Some(0)) && playing.seats[0].deck.contains(&uid) {
                        let why =
                            if n > 0 { "That card is not one you can see" } else { "That card has moved out of reach" };
                        assert_eq!(ask(&playing, pair.clone()), Err(why.to_string()), "{pair:?}");
                    }
                    asked += 1;
                }
            }
        }
    }
    assert!(asked > 500, "{asked} pairs");
}

/// The table with a Deck's cards, but for those somebody knows the place of, in another order.
fn shuffled(s: &DuelState, seat: usize, dice: &mut Random) -> DuelState {
    let mut s = s.clone();
    let mut deck = s.seats[seat].deck.to_vec();
    let known = |uid: i32| s.seen.0.iter().any(|(of, seats)| *of == uid && !seats.0.is_empty());
    let free: Vec<usize> = (0..deck.len()).filter(|i| !known(deck[*i])).collect();
    for i in (1..free.len()).rev() {
        let j = usize::try_from(dice.next_int_until(i32::try_from(i + 1).expect("a place"))).expect("a place");
        deck.swap(free[i], free[j]);
    }
    let mut seats = (*s.seats).clone();
    let mut own = (*seats[seat]).clone();
    own.deck = Rc::new(deck);
    seats[seat] = Rc::new(own);
    s.seats = Rc::new(seats);
    s
}
