//! The duel's table and the pages round it by what a screen reader is told alone: every card says what it is and where it lies
//! and can be pressed, the hands are read in their order, the arrows' place is told, and a dialog takes the reader in and gives
//! them back (`docs/usability/by-ear.md`).
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::table::{Table, onto, zone};
use common::window::Window;
use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{Draw, DuelAction, Move, Place};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_kit::reader::{Does, Said, What};
use neue_pages::builder::Form;
use neue_pages::desk::{Ask, Input};
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;

const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

/// Everything told, in order.
fn told(w: &Window) -> Vec<Said> {
    w.hands.page.said().all().into_iter().cloned().collect()
}

fn names(w: &Window, what: What) -> Vec<String> {
    told(w).into_iter().filter(|said| said.what == what).map(|said| said.name).collect()
}

fn thing(w: &Window, name: &str) -> Said {
    let all = told(w);
    let found = all.iter().find(|said| said.name.starts_with(name) && said.does != Does::Nothing);
    found.cloned().unwrap_or_else(|| panic!("nothing to press called {name:?}: {:?}", names(w, What::Item)))
}

fn ask(w: &mut Window, name: &str, ask: Ask) {
    let said = thing(w, name);
    w.hands.clock += 1_000;
    assert!(w.hands.dispatch(Input::Asked(&said.does, ask)).handled, "{name}");
    w.hands.lay_out();
    w.settled();
}

fn key(w: &mut Window, name: &str) {
    w.hands.clock += 500;
    w.hands.dispatch(Input::Key(name, false, false, false));
    w.hands.lay_out();
    w.settled();
}

/// The name of what the reader is told the keys are on.
fn on(w: &Window) -> Option<String> {
    let name = w.hands.shell.reads_on(&w.hands.app, &w.hands.page)?;
    let is = |does: &Does| matches!(does, Does::Press(own) | Does::Hands(own) if *own == name);
    told(w).into_iter().find(|said| is(&said.does)).map(|said| said.name)
}

/// The cards of the hand as they are told, in the order they are.
fn hand(w: &Window, whose: &str) -> Vec<String> {
    let mark = format!(", in {whose}hand, ");
    names(w, What::Item).into_iter().filter(|name| name.contains(&mark)).collect()
}

#[test]
fn a_hand_is_told_in_its_order_and_played_by_ear() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), PHONE] {
        let mut t = Table::bare(form, size, density);
        ask(&mut t.window, "Test hand", Ask::Press);
        t.still();
        t.pass(50);
        let cards = t.hand(0);
        let n = cards.len();
        let want: Vec<String> =
            cards.iter().enumerate().map(|(i, uid)| format!("{}, in hand, {} of {n}", t.name(*uid), i + 1)).collect();
        assert_eq!(hand(&t.window, ""), want);
        // Pressed, its verbs come right after it, and each is called by its words and not by its key.
        ask(&mut t.window, &want[1], Ask::Press);
        assert_eq!(t.duel().inspected, Some(cards[1]));
        let all = told(&t.window);
        let at = all.iter().position(|said| said.name == want[1]).expect("the card");
        let verbs: Vec<&Said> = all[at + 1..].iter().filter(|said| matches!(said.does, Does::Press(_))).collect();
        assert!(verbs.iter().take(6).any(|said| said.name == "Set"), "{form:?}: {:?}", &all[at..at + 6]);
        ask(&mut t.window, "Set", Ask::Press);
        t.still();
        t.pass(50);
        assert_eq!(hand(&t.window, "").len(), n - 1);
        let set = thing(&t.window, &format!("{}, Set, ", t.name(cards[1])));
        assert!(set.name.contains("Zone "), "{}", set.name);
    }
}

#[test]
fn the_piles_say_what_they_are_and_what_is_in_them() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    ask(&mut t.window, "Test hand", Ask::Press);
    t.still();
    t.pass(50);
    let left = |t: &Table| t.duel().state().expect("a table").seat(0).expect("a seat").deck.len();
    let before = left(&t);
    let deck = thing(&t.window, &format!("Deck, {before}"));
    assert_eq!(deck.also.as_deref(), Some("Draw"));
    assert_eq!(thing(&t.window, "GY, empty").what, What::Item);
    ask(&mut t.window, "Deck, ", Ask::Other);
    t.still();
    t.pass(50);
    assert_eq!(left(&t), before - 1);
    ask(&mut t.window, "Deck, ", Ask::Press);
    assert!(t.duel().strip.is_some());
    assert!(names(&t.window, What::Item).iter().any(|name| name.contains(&format!("in Deck, 1 of {}", before - 1))));
}

#[test]
fn what_one_seat_cannot_see_is_hidden_from_its_ears_too() {
    let mut t = Table::desk();
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.window.settled();
    t.still();
    t.pass(50);
    let me = t.duel().bottom;
    let theirs = t.hand(1 - me);
    let seen = t.duel().viewers(&t.window.hands.app);
    let heard = hand(&t.window, "their ");
    assert_eq!(heard.len(), theirs.len());
    if seen.contains(&(1 - me)) {
        return;
    }
    assert!(heard.iter().all(|name| name.starts_with("A hidden card, ")), "{heard:?}");
}

/// What the other seat draws and Sets is said to one seat with no name of theirs, and sitting at the other seat says the moves
/// there were to nobody again.
#[test]
fn what_is_said_of_the_other_seats_moves_names_none_of_their_cards() {
    let mut t = Table::desk();
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.window.hands.app.listened = true;
    t.window.settled();
    t.still();
    t.pass(5_000);
    let me = t.duel().bottom;
    let them = 1 - me;
    assert_eq!(t.duel().viewers(&t.window.hands.app), [me], "one seat's eyes");
    assert!(said(&t.window).is_empty(), "{:?}", said(&t.window));
    let held = t.hand(them);
    let drew = t.duels(|d, app| d.act(app, &[DuelAction::Draw(Draw { seat: them, n: 1 })], Some(them)));
    assert!(drew);
    t.window.settled();
    let drawn = t.hand(them).into_iter().find(|uid| !held.contains(uid)).expect("a card drawn");
    let set = Move {
        uid: drawn,
        to: zone(them, ZoneKind::Monster, 2),
        pos: Some(CardPosition::FaceDownDef),
        how: Some("set".into()),
        over: false,
    };
    assert!(t.duels(|d, app| d.act(app, &[DuelAction::Move(set)], Some(them))));
    t.window.settled();
    let heard = said(&t.window);
    let name = t.name(drawn);
    assert!(heard.len() == 2 && heard[0].contains(" draws ") && heard[1].contains(" sets "), "{heard:?}");
    assert!(heard.iter().all(|words| !words.contains(&name)), "{name}: {heard:?}");
    t.pass(5_000);
    assert!(said(&t.window).is_empty());
    // The other seat, and back.
    for _ in 0..2 {
        key(&mut t.window, "tab");
        // Whose turn it is to look is told as the cover comes on, and who sits there once it is off.
        let heard = said(&t.window);
        let covered = "\u{2019}s turn to look. Press Enter, or click, when you are the only one here.";
        let [one] = &heard[..] else { panic!("{heard:?}") };
        let next = one.strip_suffix(covered).expect("whose turn it is").to_string();
        t.pass(5_000);
        key(&mut t.window, "enter");
        assert_eq!(said(&t.window), [format!("{next}'s seat")]);
        t.pass(5_000);
    }
}

/// What is said to a listener that their keys are not on.
fn said(w: &Window) -> Vec<String> {
    w.hands.app.aloud.said().into_iter().map(|said| said.name).collect()
}

#[test]
fn the_arrows_on_the_table_are_told() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    ask(&mut t.window, "Test hand", Ask::Press);
    t.still();
    t.pass(50);
    assert_eq!(on(&t.window), None, "what was pressed is gone with the empty table");
    key(&mut t.window, "down");
    let first = on(&t.window).expect("a place");
    assert!(first.contains(", in hand, "), "{first}");
    key(&mut t.window, "right");
    let second = on(&t.window).expect("a place");
    assert!(second != first && second.contains(", in hand, "), "{second}");
    key(&mut t.window, "up");
    let zone = on(&t.window).expect("a place");
    assert!(zone.ends_with(", empty"), "{zone}");
    // The box a move is typed in has the keys as it opens, and not the place the arrows were at.
    key(&mut t.window, "slash");
    assert_eq!(on(&t.window).as_deref(), Some("Type a move, or ask"));
    key(&mut t.window, "escape");
    assert_eq!(on(&t.window), Some(zone));
    key(&mut t.window, "down");
    key(&mut t.window, "enter");
    let verb = on(&t.window).expect("a verb");
    assert!(!verb.contains(", in hand, "), "{verb}");
}

#[test]
fn a_dialog_takes_the_reader_in_and_gives_them_back() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Format);
    let first = w.ids()[0].clone();
    w.hands.app.with(|webs: &mut neue_pages::webs::Webs, app| webs.side(app, &first, None));
    w.settled();
    ask(&mut w, "New opponent", Ask::Press);
    assert!(w.hands.app.dialog_open());
    assert_eq!(on(&w), None, "and so the dialog itself");
    key(&mut w, "tab");
    assert!(on(&w).is_some_and(|name| name != "New opponent"));
    key(&mut w, "tab");
    key(&mut w, "escape");
    while w.hands.app.dialog_open() {
        key(&mut w, "escape");
    }
    assert_eq!(on(&w).as_deref(), Some("New opponent"));
}

#[test]
fn prep_s_fields_are_called_by_what_stands_over_them() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    common::demo::prep(&mut w.hands.app);
    w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Plan);
    w.go(PageId::Prep);
    w.settled();
    let fields = names(&w, What::Field);
    for name in ["Event", "Date", "Players", "Decklist due", "Check-in", "Match win against the rest, percent"] {
        assert!(fields.iter().any(|own| own == name), "{name}: {fields:?}");
    }
    let heads = names(&w, What::Heading);
    assert!(heads.len() >= 4, "{heads:?}");
    // Each way out of the log says which game it takes out.
    w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Practice);
    w.settled();
    let mut out: Vec<String> = names(&w, What::Button).into_iter().filter(|name| name.starts_with("Remove")).collect();
    assert!(out.len() > 3 && out.iter().all(|name| name.len() > "Remove ".len()), "{out:?}");
    let all = out.len();
    out.sort();
    out.dedup();
    assert!(out.len() * 2 > all, "{out:?}");
    // And each switch of the day is in a group called by what it is of.
    w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Day);
    w.settled();
    let page = w.hands.page.said();
    let all = page.all();
    let groups: Vec<_> =
        all.iter().filter(|s| s.what == What::List && s.inside.iter().any(|i| i.name == "Done")).collect();
    assert!(groups.len() > 3 && groups.iter().all(|s| !s.name.is_empty() && s.inside.len() == 2), "{groups:?}");
}

#[test]
fn a_phone_says_which_page_is_on_show() {
    let (form, size, density) = PHONE;
    let w = Window::over(form, size, density, PageId::Decks);
    assert!(names(&w, What::Heading).iter().any(|name| name == "Decks"));
    let on: Vec<Said> = told(&w).into_iter().filter(|s| s.what == What::Choice && s.on == Some(true)).collect();
    assert!(on.iter().any(|said| said.name == "Decks"), "{on:?}");
    assert_eq!(thing(&w, "Prep").on, Some(false));
}

#[test]
fn a_note_is_called_by_its_words() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Decks);
    w.hands.app.note("The deck was not saved");
    w.settled();
    assert_eq!(names(&w, What::Note), ["The deck was not saved"]);
}

/// `uid` put in a zone as `pos` by the table's own hand.
fn lay(t: &mut Table, uid: i32, to: Place, pos: CardPosition) {
    let put = Move { uid, to, pos: Some(pos), how: Some("special".into()), over: false };
    assert!(t.duels(|d, app| d.act(app, &[DuelAction::Move(put)], Some(d.seat_for(uid)))));
    t.still();
}

/// What is told of a card on the table, whole.
fn card(t: &Table, uid: i32) -> String {
    let own = Does::Hands(format!("duel:card:{uid}"));
    told(&t.window).into_iter().find(|said| said.does == own).map(|said| said.name).unwrap_or_default()
}

#[test]
fn a_card_says_where_it_lies_and_how_and_whose() {
    let mut t = Table::desk();
    let numbers = |t: &Table, uid: i32| {
        let name = t.name(uid);
        let cards = t.window.hands.app.builder.cards.cards();
        let card = cards.iter().find(|c| c.name == name).expect("a card of the pool");
        format!("{} ATK, {} DEF", card.atk.expect("its ATK"), card.def.expect("its DEF"))
    };
    let (up, across, trap) = (t.held(0, true, 0), t.held(0, true, 1), t.held(0, false, 0));
    let (other, theirs) = (t.held(1, true, 0), t.held(1, false, 0));
    let spells = ZoneKind::Spell;
    lay(&mut t, up, zone(0, ZoneKind::Monster, 2), CardPosition::FaceUpAtk);
    lay(&mut t, trap, zone(0, spells, 1), CardPosition::FaceDownAtk);
    lay(&mut t, other, zone(1, ZoneKind::Monster, 0), CardPosition::FaceUpDef);
    lay(&mut t, theirs, zone(1, spells, 4), CardPosition::FaceUpAtk);
    let own = |t: &Table, uid| format!("{}, Monster Zone 3, {}", t.name(uid), numbers(t, uid));
    assert_eq!(card(&t, up), own(&t, up));
    assert_eq!(card(&t, trap), format!("{}, Set, Spell and Trap Zone 2", t.name(trap)));
    let there = format!("{}, in Defense Position, their Monster Zone 1, {}", t.name(other), numbers(&t, other));
    assert_eq!(card(&t, other), there);
    assert_eq!(card(&t, theirs), format!("{}, their Spell and Trap Zone 5", t.name(theirs)));
    // The two shared zones, by the side they are on, and the one of a field.
    lay(&mut t, across, zone(0, ZoneKind::Emz, 0), CardPosition::FaceUpAtk);
    assert!(card(&t, across).contains(", Extra Monster Zone on the left, "), "{}", card(&t, across));
    lay(&mut t, trap, zone(0, ZoneKind::Field, 0), CardPosition::FaceUpAtk);
    assert_eq!(card(&t, trap), format!("{}, Field Zone", t.name(trap)));
    // From the other seat's side of the table all of it is the other way round.
    t.click("duel:bar:seat");
    t.still();
    assert!(card(&t, across).contains(", their Extra Monster Zone on the right, "), "{}", card(&t, across));
    assert_eq!(card(&t, trap), format!("{}, their Field Zone", t.name(trap)));
    assert!(card(&t, other).contains(", Monster Zone 1, "), "{}", card(&t, other));
}

#[test]
fn a_pile_is_one_thing_and_says_whose_it_is() {
    let mut t = Table::desk();
    let (own, theirs) = (t.held(0, true, 0), t.held(1, true, 0));
    t.put(own, onto(0, PileKind::Gy));
    t.put(theirs, onto(1, PileKind::Banished));
    t.still();
    let gy = thing(&t.window, "GY, 1");
    assert_eq!(gy.also.as_deref(), Some("Open"));
    assert_eq!(thing(&t.window, "Their Banished, 1").what, What::Item);
    assert_eq!(thing(&t.window, "Their Deck, ").also.as_deref(), Some("Draw"));
    assert_eq!((card(&t, own), card(&t, theirs)), (String::new(), String::new()), "the top of a pile is the pile");
    // Every card of a hand has its own place in its own hand, though both are out.
    let places = |whose: &str| -> Vec<String> {
        hand(&t.window, whose).into_iter().filter_map(|name| name.rsplit(", ").next().map(String::from)).collect()
    };
    let want: Vec<String> = (1..=4).map(|n| format!("{n} of 4")).collect();
    assert_eq!((places(""), places("their ")), (want.clone(), want));
}

#[test]
fn a_reader_s_press_moves_the_keys_and_enter_does_not_do_it_again() {
    let mut t = Table::desk();
    // The keys on a control of the bar, and then a card asked for: they are on the card.
    ask(&mut t.window, "Replays", Ask::Focus);
    assert_eq!(on(&t.window).as_deref(), Some("Replays"));
    let uid = t.hand(0)[2];
    let name = card(&t, uid);
    ask(&mut t.window, &name, Ask::Press);
    key(&mut t.window, "escape");
    assert_eq!(on(&t.window), Some(name));
    // A control a reader pressed is where the keys are, and is not marked: Enter there is the page's.
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Decks);
    ask(&mut w, "New deck", Ask::Press);
    assert_eq!(w.hands.shell.focus_mark(&w.hands.page), None);
    // The builder's search has the keys by a key of its own, and Tab goes on from it.
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    w.hands.app.builder.search_focused = true;
    w.settled();
    let search = on(&w).expect("the search");
    let field = told(&w).into_iter().find(|said| said.what == What::Field && said.name == search);
    assert!(field.is_some(), "{search}");
    key(&mut w, "tab");
    let first = names(&w, What::Button).into_iter().next();
    assert!(on(&w).is_some() && on(&w) != Some(search) && on(&w) != first, "{:?}", on(&w));
}

#[test]
fn a_phone_s_drawer_takes_the_reader_in_and_gives_them_back() {
    let (form, size, density) = PHONE;
    let mut t = Table::bare(form, size, density);
    ask(&mut t.window, "Test hand", Ask::Press);
    t.still();
    t.pass(50);
    let uid = t.hand(0)[0];
    let name = card(&t, uid);
    ask(&mut t.window, &name, Ask::Press);
    ask(&mut t.window, "Read it", Ask::Press);
    let all = told(&t.window);
    assert_eq!((all[1].what, all[1].name.as_str()), (What::Dialog, "The card"), "and nothing of the page under it");
    assert!(all.iter().all(|said| said.does == Does::Nothing || !said.name.is_empty()));
    assert!(all.iter().any(|said| said.what == What::Heading && said.name == t.name(uid)));
    assert!(!all.iter().any(|said| said.name == "Keys"), "a phone has none");
    let app = &t.window.hands.app;
    assert_eq!(
        t.window.hands.shell.reads_on(app, &t.window.hands.page),
        None,
        "the table under it has not got the keys"
    );
    ask(&mut t.window, "Close", Ask::Press);
    assert!(on(&t.window).is_some_and(|on| on == "Read it" || on == name), "{:?}", on(&t.window));
}
