//! The Lounge as the person has it in their own window: opened, closed and set up by pressing, friends let in through a door
//! that is only this test's, and a room's duel played on the duel page as one of its players and as a watcher.

#![allow(clippy::unwrap_used)]

use neue_pages_common as common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::lounge::{Door, Friend};
use common::players::connected;
use common::table::{Table, onto, zone};
use common::window::Window;
use neue_core::duel::action::{Draw, DuelAction, OpeningRoll};
use neue_core::duel::ai::combos::Combo;
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::lounge::lounge_auth;
use neue_core::duel::lounge::lounge_wire::{
    self, Create, Enter, LoungeWire, Ready, RoomSet, Say, Sit, Table as TableWire,
};
use neue_core::duel::net::duel_wire::{Intent, Wire};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::lounge::center::{self, Center, PASSCODE, TUNNEL};
use neue_pages::lounge::client::Client;
use neue_pages::menus::Ask;
use neue_pages::pages::duel::net::{OTHERS, THEIRS_TO_KEEP};
use neue_pages::shell::{Note, PageId};
use neue_store::secrets::Secrets;

/// The duel page, with a way to a door and a passcode kept.
fn page() -> (Table, Door) {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let door = Door::default();
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    secrets.put(PASSCODE, "made-up").unwrap();
    secrets.put(TUNNEL, "a-token").unwrap();
    center::opened_by(&mut t.window.hands.app, Box::new(door.clone()), secrets);
    t.window.hands.app.update_settings(|s| s.duel.opening_roll = false);
    (t, door)
}

fn center(t: &Table) -> &Center {
    t.window.hands.app.held::<Center>().unwrap()
}

fn client(t: &Table) -> &Client {
    t.window.hands.app.held::<Client>().unwrap()
}

/// What the door told is heard.
fn tick(t: &mut Table) {
    for _ in 0..3 {
        t.window.hands.dispatch(Input::Tick);
    }
    t.window.settled();
    t.still();
}

fn until(t: &mut Table, what: &str, done: impl Fn(&Table) -> bool) {
    let begun = Instant::now();
    while !done(t) {
        assert!(begun.elapsed() < Duration::from_mins(1), "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
        tick(t);
    }
}

/// The dialog open, and the Lounge with it.
fn opened() -> (Table, Door) {
    let (mut t, door) = page();
    t.window.keep("mine", "Mine", &(0..40).collect::<Vec<usize>>(), None);
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    assert!(t.window.says("The Lounge") && !t.window.says("Shuffle and draw"), "{:?}", t.window.said());
    t.click("loungedesk:open");
    assert!(center(&t).is_open() && t.window.says("Close the Lounge"), "{:?}", t.window.said());
    (t, door)
}

fn monsters(t: &Table) -> Vec<i32> {
    let cards = t.window.hands.app.builder.cards.cards();
    let some: Vec<i32> = cards.iter().filter(|c| c.type_name == "Effect Monster").map(|c| c.id.0).collect();
    (0..40).map(|i| some[i % some.len()]).collect()
}

/// kai at the first seat of a room and a friend at the second, their duel on; and a watcher.
fn dealt() -> (Table, Door, Friend, Friend) {
    let (mut t, door) = opened();
    let (mira, kim) = (Friend::at(&door, 1, "Mira"), Friend::at(&door, 2, "Kim"));
    tick(&mut t);
    assert!(t.window.says("Mira") && t.window.says("3 here"), "{:?}", t.window.said());
    t.click("lounge:name");
    t.window.hands.dispatch(Input::Typed("Locals"));
    t.still();
    t.click("lounge:make");
    let room = client(&t).room().expect("in the room made").id.clone();
    for friend in [&mira, &kim] {
        friend.says(&LoungeWire::Enter(Enter { room: Some(room.clone()) }));
    }
    mira.says(&LoungeWire::Sit(Sit { seat: 1, room: None }));
    mira.deck(&monsters(&t));
    tick(&mut t);
    let deck = |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None };
    let deck = mira.told().0.into_iter().find_map(deck).expect("her deck was kept");
    t.click("lounge:sit:0");
    // The builder's deck is brought from the library by the dialog's own words.
    t.click("loungedesk:bring");
    assert_eq!(client(&t).decks.len(), 1, "{:?}", client(&t).problem);
    t.click("lounge:ready:0");
    mira.says(&LoungeWire::Ready(Ready { deck }));
    tick(&mut t);
    (t, door, mira, kim)
}

/// Whether anything said has these words in it.
fn part(t: &Table, words: &str) -> bool {
    t.window.said().iter().any(|said| said.contains(words))
}

fn roll(t: &mut Table, mira: &Friend) {
    let act = |friend: &Friend, action| {
        friend.says(&LoungeWire::Table(TableWire { wire: Wire::Intent(Intent::new(1, vec![action], false)) }));
    };
    for _ in 0..50 {
        let opening = t.state().opening.clone().expect("a roll");
        if opening.first.is_some() {
            return;
        }
        let Some(seat) = opening.winner else {
            t.duels(|d, app| {
                d.do_one(app, DuelAction::OpeningRoll(OpeningRoll { seat: 0, values: vec![], toss: None }));
            });
            act(mira, DuelAction::OpeningRoll(OpeningRoll { seat: 1, values: vec![], toss: None }));
            tick(t);
            continue;
        };
        let first = DuelAction::GoFirst(neue_core::duel::action::GoFirst { seat, first: seat == 0 });
        if seat == 0 {
            t.duels(|d, app| d.do_one(app, first));
        } else {
            act(mira, first);
        }
        tick(t);
    }
    panic!("nobody won the roll");
}

#[test]
fn a_room_is_made_sat_at_and_dueled_in_from_the_window() {
    let (mut t, _door, mira, kim) = dealt();
    assert!(!t.window.hands.app.dialog_open(), "the lobby gives way to the table");
    assert!(t.duel().in_room() && !t.duel().watching() && t.duel().my_seat() == 0);
    assert!(t.window.says("Online \u{b7} Locals"), "{:?}", t.window.said());
    roll(&mut t, &mira);
    mira.told();
    kim.told();
    // A card of kai's hand put on the field by hand: the friend sees it stand there, and nothing else of the hand.
    let uid = t.hand(0)[0];
    t.carry(t.card(uid), t.at_zone(0, ZoneKind::Monster, 2));
    tick(&mut t);
    assert!(t.zone(0, ZoneKind::Monster, 2).is_some() && t.hand(0).len() == 4, "{:?}", t.note());
    let hers = mira.update().view;
    assert!(hers.seats[0].monsters[2].is_some() && hers.seats[0].hand.iter().all(|c| c.code.is_none()));
    assert!(hers.seats[1].hand.iter().all(|c| c.code.is_some()));
    let theirs = kim.update().view;
    assert!(theirs.seats[0].hand.iter().chain(&theirs.seats[1].hand).all(|c| c.code.is_some()));
    // What is refused is said in the page's own note.
    let was = t.hand(1).len();
    t.duels(|d, app| d.act(app, &[DuelAction::Draw(Draw { seat: 1, n: 1 })], Some(1)));
    tick(&mut t);
    assert_eq!(t.hand(1).len(), was, "a seat draws for itself alone");
    // A watcher's words stand among the moves.
    kim.says(&LoungeWire::Say(Say { text: "nice opening".into() }));
    tick(&mut t);
    assert!(t.window.says("Kim: nice opening"), "{:?}", t.window.said());
    // Leaving is going back to the lobby; the seat is given up, and what was on the page before is back. It is asked first.
    let asks = "Leave? Once you have seen both hands it cannot be undone: you may not sit down in this duel again.";
    t.duels(|d, _| d.leave_table());
    tick(&mut t);
    assert!(t.duel().in_room() && t.window.says(asks), "{:?}", t.window.said());
    t.click("duel:net:stay");
    tick(&mut t);
    assert!(t.duel().in_room() && !t.window.says(asks), "{:?}", t.window.said());
    t.duels(|d, _| d.leave_table());
    t.still();
    t.click("duel:net:go");
    tick(&mut t);
    assert!(!t.duel().in_room() && t.duel().shown().is_none());
}

#[test]
fn a_room_is_watched_with_the_eyes_that_are_chosen() {
    let (mut t, door) = opened();
    let (ash, mira) = (Friend::at(&door, 1, "Ash"), Friend::at(&door, 2, "Mira"));
    tick(&mut t);
    ash.says(&LoungeWire::Create(Create { name: "Theirs".into() }));
    tick(&mut t);
    let room = client(&t).lounge.rooms[0].id.clone();
    mira.says(&LoungeWire::Enter(Enter { room: Some(room) }));
    for (seat, friend) in [(0, &ash), (1, &mira)] {
        friend.says(&LoungeWire::Sit(Sit { seat, room: None }));
        friend.deck(&monsters(&t));
    }
    tick(&mut t);
    for friend in [&ash, &mira] {
        let deck = |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None };
        let deck = friend.told().0.into_iter().find_map(deck).unwrap();
        friend.says(&LoungeWire::Ready(Ready { deck }));
    }
    tick(&mut t);
    assert!(t.window.says("Dueling") && t.window.says("Ash  v  Mira"), "{:?}", t.window.said());
    t.click("lounge:go:0");
    assert!(t.duel().watching(), "the page draws the room's table");
    // Both throw, whoever wins goes first; the watcher asks for a move and is told why not.
    for (seat, friend) in [(0, &ash), (1, &mira)] {
        let roll = DuelAction::OpeningRoll(OpeningRoll { seat, values: vec![], toss: None });
        friend.says(&LoungeWire::Table(TableWire { wire: Wire::Intent(Intent::new(1, vec![roll], false)) }));
    }
    tick(&mut t);
    t.duels(|d, app| d.act(app, &[DuelAction::Draw(Draw { seat: 0, n: 1 })], Some(0)));
    assert!(t.note().contains("You are watching"), "{}", t.note());
    let menu = |t: &mut Table, words: &str| {
        t.click("duel:bar:table");
        t.choose(words);
    };
    let eyes = |t: &Table| t.duel().viewers(&t.window.hands.app);
    assert_eq!(eyes(&t), [0, 1]);
    menu(&mut t, "Seat 2's");
    assert_eq!(eyes(&t), [1]);
    menu(&mut t, "Neither");
    assert!(eyes(&t).is_empty());
    // What is typed in the log's box goes to the room.
    t.click("duel:say");
    t.window.hands.dispatch(Input::Typed("good luck"));
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    tick(&mut t);
    assert!(ash.told().0.iter().any(|w| matches!(w, LoungeWire::Said(s) if s.text == "good luck" && s.nick == "kai")));
    // Their duel ended by kai, it is among kai's replays and results.
    ash.says(&LoungeWire::Table(TableWire {
        wire: Wire::Intent(Intent::new(
            2,
            vec![DuelAction::Concede(neue_core::duel::action::Concede { seat: 0 })],
            false,
        )),
    }));
    tick(&mut t);
    t.duels(|d, app| d.run_line(app, ""));
    ash.says(&LoungeWire::End);
    tick(&mut t);
    let kept = t.duel().library.replays.iter().any(|r| r.name == "Lounge \u{b7} Theirs \u{b7} Ash v Mira");
    assert!(kept, "{:?}", t.duel().library.replays);
}

#[test]
fn a_table_of_ones_own_is_ones_own_again_when_the_room_is_left() {
    let (mut t, _door, mira, _kim) = dealt();
    roll(&mut t, &mira);
    let card = t.hand(0)[0];
    assert!(t.name(card).len() > 1, "one's own hand is read");
    t.duels(|d, _| d.leave_table());
    tick(&mut t);
    t.duels(|d, app| {
        let header = common::table::header(&Window::bare(Form::Desk, (1920, 1080), 1.0));
        d.start(app, &header);
    });
    assert_eq!(t.hand(0).len(), 5);
    let to = zone(0, ZoneKind::Monster, 1);
    let uid = t.held(0, true, 0);
    t.put(uid, to);
    t.put(uid, onto(0, PileKind::Gy));
    assert!(t.pile(0, PileKind::Gy).contains(&uid), "a table of one's own is one's own again");
}

/// A duel of the window's own, left under the room's.
fn own(t: &mut Table) -> DuelHeader {
    let seat = |name: &str, card| SeatSetup { name: name.into(), main: vec![card; 40], ..SeatSetup::default() };
    let seats = vec![seat("Ash", 900_000_003), seat("Kim", 900_000_004)];
    let header = DuelHeader { id: "own".into(), seed: 5, seats, ..DuelHeader::default() };
    let game = DuelGame::start(&header, 0).unwrap();
    t.duels(|d, _| d.game = Some(game));
    header
}

/// `TableOfOthersTest.theSeatHadBeforeARoomIsTheSeatComeBackTo`: whichever the room's was.
#[test]
fn the_seat_had_before_a_room_is_the_seat_come_back_to() {
    let (mut t, door) = opened();
    own(&mut t);
    t.duels(|d, app| d.swap(app));
    assert_eq!(t.bottom(), 1);
    let ash = Friend::at(&door, 1, "Ash");
    tick(&mut t);
    ash.says(&LoungeWire::Create(Create { name: "Theirs".into() }));
    tick(&mut t);
    t.click("lounge:go:0");
    tick(&mut t);
    assert!(t.duel().in_room() && t.bottom() == 0);
    t.duels(|d, _| d.leave_table());
    tick(&mut t);
    assert!(!t.duel().in_room());
    assert_eq!(t.bottom(), 1);
}

/// Ai was given the seat meanwhile: the own table is never drawn from there, not for one frame.
#[test]
fn a_seat_ai_took_during_a_room_is_not_the_seat_come_back_to() {
    let (mut t, door) = opened();
    own(&mut t);
    let ash = Friend::at(&door, 1, "Ash");
    tick(&mut t);
    ash.says(&LoungeWire::Create(Create { name: "Theirs".into() }));
    tick(&mut t);
    t.click("lounge:go:0");
    tick(&mut t);
    assert!(t.duel().in_room() && t.bottom() == 0);
    t.window.hands.app.update_settings(|s| (s.ai.enabled, s.duel.ai_plays, s.duel.ai_seat) = (true, true, 0));
    t.duels(|d, _| d.leave_table());
    for _ in 0..12_000 {
        t.window.hands.dispatch(Input::Tick);
        if !t.duel().in_room() {
            assert_eq!(t.bottom(), 1);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never left the room");
}

/// `TableOfOthersTest.noDuelIsDealtAtATableOfOthers`, `.theDuelUnderATableOfOthersIsNotKeptInItsPlace`.
#[test]
fn no_duel_is_dealt_at_a_table_of_others_nor_the_one_under_it_kept_for_it() {
    let (mut t, _door, mira, _kim) = dealt();
    roll(&mut t, &mira);
    let header = own(&mut t);
    t.duels(|d, app| {
        d.start(app, &DuelHeader { id: "test-hand".into(), ..header.clone() });
        assert_eq!(d.problem.take().as_deref(), Some(OTHERS));
        assert_eq!(d.game.as_ref().unwrap().header.id, "own");
        let game = d.game.clone().unwrap();
        d.open_game("A game", &game);
        d.branch(app);
        assert_eq!(d.problem.take().as_deref(), Some(OTHERS));
        assert!(d.replay.is_some(), "it is still there to play on from");
        d.close_replay();
    });
    let gives = DuelAction::Concede(neue_core::duel::action::Concede { seat: 0 });
    t.duels(|d, app| assert!(d.do_one(app, gives)));
    tick(&mut t);
    assert_eq!(t.duel().keep_refusal(), Some(THEIRS_TO_KEEP), "over, it is the host's to keep");
}

/// `TableOfOthersTest.nothingMeantForTheOwnDuelIsPlayedAtATableOfOthers`.
#[test]
fn a_combo_under_way_is_not_played_on_at_a_table_of_others() {
    let (mut t, _door, mira, _kim) = dealt();
    roll(&mut t, &mira);
    let life = t.state().seats[0].lp;
    own(&mut t);
    t.duels(|d, app| {
        // Begun at the table left under it, and its next step due here.
        let at_the_room = d.net.role.take();
        let steps = vec!["lp me -100".to_string(); 3];
        let (id, needs, notes) = (String::new(), Vec::new(), String::new());
        let combo = Combo { id, name: "Lanterns".into(), deck_id: None, needs, steps, notes, created: 0 };
        d.play_out(app, &combo, 0, 0);
        d.net.role = at_the_room;
        assert!(d.playing.is_some());
        d.moments(app);
        assert!(d.playing.is_none());
    });
    tick(&mut t);
    assert_eq!(t.state().seats[0].lp, life);
}

/// At the desk the lobby is a window of its own: a duel that is over has the press that opens it.
#[test]
fn a_duel_that_is_over_leads_to_the_lobby() {
    let (mut t, _door, mira, _kim) = dealt();
    roll(&mut t, &mira);
    assert!(!t.window.has("duel:over:lobby"));
    let gives = DuelAction::Concede(neue_core::duel::action::Concede { seat: 0 });
    t.duels(|d, app| assert!(d.do_one(app, gives)));
    tick(&mut t);
    assert!(t.window.says("End it in the lobby to play again."), "{:?}", t.window.said());
    t.click("duel:over:lobby");
    t.click("lounge:end");
    tick(&mut t);
    assert!(!client(&t).room().unwrap().playing);
}

/// A friend brings a deck on a page of theirs; at the desk it is done above the lobby.
#[test]
fn whoever_has_no_deck_here_is_told_where_this_page_brings_one() {
    let (mut t, _door) = opened();
    t.window.hands.app.with(|client: &mut Client, _| {
        client.ask(LoungeWire::Create(Create { name: "Locals".into() }));
        client.ask(LoungeWire::Sit(Sit { seat: 0, room: None }));
    });
    tick(&mut t);
    t.window.hands.lay_out();
    assert!(client(&t).decks.is_empty());
    assert!(t.window.says("No decks here yet: bring one under Bring a deck."), "{:?}", t.window.said());
}

#[test]
fn closing_says_goodbye_and_keeps_the_duel() {
    let (mut t, door, mira, _kim) = dealt();
    roll(&mut t, &mira);
    mira.told();
    t.click("duel:bar:table");
    t.choose("The Lounge's lobby\u{2026}");
    t.click("loungedesk:close");
    let (told, gone) = mira.told();
    assert!(gone && matches!(told.last(), Some(LoungeWire::Rejected(r)) if r.reason == "kai closed the Lounge"));
    assert!(!center(&t).is_open() && !t.duel().in_room());
    assert_eq!(door.0.lock().unwrap().releases, 1, "the tunnel is let go of");
    assert_eq!(t.duel().library.replays.len(), 1);
    // What a friend still says is nobody's to hear.
    mira.says(&LoungeWire::Decks);
    tick(&mut t);
    assert!(mira.told().0.is_empty());
    // And the door that was told to shut is shut.
    assert!(door.0.lock().unwrap().house.is_none());
}

/// Words typed in the field called `name`, pressed first.
fn typed(t: &mut Table, field: &str, words: &str) {
    t.window.click(field);
    t.window.hands.dispatch(Input::Query(words));
    t.window.settled();
}

/// The tunnel's token: pasted, never copied out, and gone by its own press alone.
fn a_token_is_kept_and_taken_away(t: &mut Table, secrets: &Secrets) {
    typed(t, "settings:lounge:token", "cloudflared service install eyJhIjoiYiJ9eyJhIjoiYiJ9eyJhIjoiYiJ9");
    t.window.click("settings:lounge:token:save");
    assert_eq!(secrets.get(TUNNEL).as_deref(), Some("eyJhIjoiYiJ9eyJhIjoiYiJ9eyJhIjoiYiJ9"));
    // Enter with nothing pasted keeps the one there is.
    t.window.click("settings:lounge:token");
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    t.window.settled();
    assert!(secrets.get(TUNNEL).is_some() && center(t).has_token);
    // It goes by its own press, and the same line brings it back.
    t.window.click("settings:lounge:token:remove");
    assert!(secrets.get(TUNNEL).is_none() && !center(t).has_token && !t.window.has("settings:lounge:token:remove"));
    typed(t, "settings:lounge:token", "eyJhIjoiYiJ9eyJhIjoiYiJ9eyJhIjoiYiJ9");
    t.window.hands.app.asked.clear();
    for key in ["a", "c"] {
        t.window.hands.dispatch(Input::Key(key, true, false, false));
    }
    assert!(!t.window.hands.app.asked.iter().any(|ask| matches!(ask, Ask::Copy { .. })));
    t.window.click("settings:lounge:token:save");
    assert!(center(t).has_token);
    // It stands there while one is kept and none is being pasted.
    typed(t, "settings:lounge:token", "e");
    assert!(!t.window.has("settings:lounge:token:remove"), "one is being pasted");
    t.window.hands.dispatch(Input::Key("backspace", false, false, false));
    t.window.settled();
    assert!(t.window.has("settings:lounge:token:remove") && center(t).has_token);
    // One that cannot be kept stays in its box, and the one before it works still (B1012).
    let at = t.window.dir.path().join("data/secrets");
    let aside = t.window.dir.path().join("aside");
    std::fs::rename(&at, &aside).unwrap();
    std::fs::write(&at, b"in the way").unwrap();
    let other = "eyJhIjoiYyJ9eyJhIjoiYyJ9eyJhIjoiYyJ9";
    typed(t, "settings:lounge:token", other);
    t.window.click("settings:lounge:token:save");
    assert!(t.window.mentions("The keys file could not be") && center(t).has_token, "{:?}", t.window.said());
    std::fs::remove_file(&at).unwrap();
    std::fs::rename(&aside, &at).unwrap();
    t.window.click("settings:lounge:token:save");
    assert_eq!(secrets.get(TUNNEL).as_deref(), Some(other));
}

#[test]
fn its_dialog_does_not_open_it_without_a_passcode() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    center::opened_by(&mut t.window.hands.app, Box::new(Door::default()), secrets);
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    let open = t.window.hands.page.presses().into_iter().find(|(press, _)| press.name == "loungedesk:open").unwrap().0;
    assert!(open.off && open.reason.as_deref() == Some("Set a passcode first"));
}

/// B1012: "Saved" stood beside a passcode that could not be kept.
#[test]
fn a_passcode_that_cannot_be_kept_is_not_called_saved() {
    let mut t = Table::bare(Form::Desk, (1920, 2400), 1.0);
    let root = t.window.hands.app.folder.clone().unwrap();
    center::opened_by(&mut t.window.hands.app, Box::new(Door::default()), Secrets::new(root.clone(), None));
    t.window.go(PageId::Settings);
    t.window.click("settings:find");
    t.window.hands.dispatch(Input::Typed("passcode"));
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    t.window.settled();
    let why = "The passcode could not be kept: ";
    let saves = |t: &mut Table, kept: bool| {
        typed(t, "settings:lounge:passcode", "a-quiet-night");
        t.window.click("settings:lounge:passcode:save");
        let until = std::time::Instant::now() + std::time::Duration::from_mins(1);
        while center::has_passcode(&t.window.hands.app) != kept || t.window.says("Closed") != kept {
            assert!(std::time::Instant::now() < until, "{:?}", t.window.said());
            std::thread::sleep(std::time::Duration::from_millis(5));
            t.window.settled();
        }
        assert!(kept || t.window.mentions(why));
        let stands = t.window.hands.app.notes.said().filter(|note| note.words().starts_with(why)).map(Note::lasts);
        assert!(kept || stands == Some(10_000), "{stands:?}");
        assert_eq!(t.window.mentions("Saved."), kept, "{:?}", t.window.said());
    };
    // A file stands where the keys' folder goes.
    root.write("secrets", b"in the way").unwrap();
    saves(&mut t, false);
    root.remove_file("secrets").unwrap();
    saves(&mut t, true);
}

/// What Ai may read and write a day at the tables; a number kept from elsewhere stands among those offered.
#[test]
fn a_days_tokens_are_chosen_in_the_settings() {
    let mut t = Table::bare(Form::Desk, (1920, 2400), 1.0);
    t.window.go(PageId::Settings);
    t.window.click("settings:find");
    t.window.hands.dispatch(Input::Typed("passcode"));
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    t.window.settled();
    t.window.click("settings:lounge:ai:0");
    assert_eq!(t.window.hands.app.settings().lounge.ai_daily_tokens, 0);
    t.window.hands.app.update_settings(|s| s.lounge.ai_daily_tokens = 1_250_000);
    t.window.settled();
    assert!(["Off", "500k", "1.2M", "2M", "5M", "20M"].iter().all(|n| t.window.says(n)), "{:?}", t.window.said());
    t.window.click("settings:lounge:ai:3");
    assert_eq!(t.window.hands.app.settings().lounge.ai_daily_tokens, 2_000_000);
}

/// B1039: Ctrl A chooses all a field of its settings says, and what is typed takes its place.
#[test]
fn the_fields_of_its_settings_are_chosen_in() {
    let mut t = Table::bare(Form::Desk, (1920, 2400), 1.0);
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    center::opened_by(&mut t.window.hands.app, Box::new(Door::default()), secrets);
    t.window.go(PageId::Settings);
    t.window.click("settings:find");
    t.window.hands.dispatch(Input::Typed("passcode"));
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    t.window.settled();
    for name in ["settings:lounge:nick", "settings:lounge:address"] {
        t.window.works_with(name, "reed pond");
    }
}

#[test]
fn it_is_set_up_in_the_settings() {
    let mut t = Table::bare(Form::Desk, (1920, 2400), 1.0);
    let door = Door::default();
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    center::opened_by(&mut t.window.hands.app, Box::new(door.clone()), secrets.clone());
    t.window.go(PageId::Settings);
    t.window.click("settings:find");
    t.window.hands.dispatch(Input::Typed("passcode"));
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    t.window.settled();
    // Not without a passcode; a short one is refused, and none is ever drawn.
    t.window.click("settings:lounge:open:0");
    assert!(t.window.says("Set a passcode first: it is what friends type to come in"), "{:?}", t.window.said());
    typed(&mut t, "settings:lounge:passcode", "short");
    t.window.click("settings:lounge:passcode:save");
    assert!(t.window.says("At least 8 characters: it stands between the internet and this computer"));
    typed(&mut t, "settings:lounge:passcode", "a-quiet-night");
    assert!(!t.everything().iter().any(|w| w.contains("quiet-night")), "a passcode is not shown");
    t.window.holds_a_key("settings:lounge:passcode", "a-quiet-night");
    // Nor copied: drawn as dots, it is a password's field to the clipboard too.
    t.window.hands.app.asked.clear();
    for key in ["a", "c", "x"] {
        t.window.hands.dispatch(Input::Key(key, true, false, false));
    }
    assert!(!t.window.hands.app.asked.iter().any(|ask| matches!(ask, Ask::Copy { .. })));
    t.window.click("settings:lounge:passcode:save");
    until(&mut t, "the passcode", |t| center(t).has_passcode);
    let hash = secrets.get(PASSCODE).unwrap();
    assert!(lounge_auth::verify("a-quiet-night", &hash) && !hash.contains("quiet"));
    typed(&mut t, "settings:lounge:address", " https://duel.example ");
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    typed(&mut t, "settings:lounge:port", "80x");
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    typed(&mut t, "settings:lounge:nick", "Host");
    t.window.click("settings:lounge:lan:0");
    // What is typed goes where the caret was put.
    typed(&mut t, "settings:lounge:nick", "Hst");
    for key in ["left", "left"] {
        t.window.hands.dispatch(Input::Key(key, false, false, false));
    }
    t.window.hands.dispatch(Input::Typed("o"));
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    t.window.settled();
    let kept = t.window.hands.app.settings().lounge.clone();
    assert_eq!(
        (kept.address.as_str(), kept.port, kept.nick.as_str(), kept.lan),
        ("https://duel.example", 47380, "Host", true)
    );
    a_token_is_kept_and_taken_away(&mut t, &secrets);
    t.window.click("settings:lounge:address:copy");
    assert!(matches!(t.window.hands.app.asked.pop(), Some(Ask::Copy { text, .. }) if text == "https://duel.example"));

    // How cloudflared is added is said only where it is missing.
    assert!(!t.window.says("Install cloudflared"));
    door.0.lock().unwrap().studio = true;
    std::thread::sleep(Duration::from_millis(5_100));
    t.window.settled();
    assert!(t.window.says("Install cloudflared") || !cfg!(target_os = "linux"), "{:?}", t.window.said());
    if cfg!(target_os = "linux") {
        t.window.click("settings:lounge:install");
        assert!(matches!(t.window.hands.app.asked.pop(), Some(Ask::Copy { text, .. }) if text.contains("cloudflared")));
    }
    door.0.lock().unwrap().studio = false;

    // Tested before it is open, it says so; open, its own door is known.
    t.window.click("settings:lounge:test");
    assert!(center(&t).check.as_ref().unwrap().words.starts_with("Open the Lounge first"));
    t.window.click("settings:lounge:open:0");
    assert_eq!(door.0.lock().unwrap().opened, [(47380, true)]);
    assert_eq!(client(&t).member().unwrap().nick, "Host");
    let line = door.0.lock().unwrap().tunnel.as_ref().unwrap().0.clone();
    let tunnel = |t: &mut Table, said: &str| {
        line(said);
        tick(t);
        center(t).tunnel.clone().unwrap_or_default()
    };
    assert_eq!(tunnel(&mut t, "2026 ERR no way out"), "Connecting\u{2026} (no way out)");
    for refused in ["2026 ERR Unauthorized: Failed to get tunnel", "Invalid tunnel secret"] {
        assert_eq!(tunnel(&mut t, "2026 ERR no way out"), "Connecting\u{2026} (no way out)");
        assert_eq!(tunnel(&mut t, refused), "Cloudflare refused the token: paste it again");
    }
    line("INF Registered tunnel connection connIndex=0");
    line("INF nothing for the person");
    tick(&mut t);
    assert_eq!(center(&t).tunnel.as_deref(), Some("Connected: friends can come in at https://duel.example"));
    t.window.click("settings:lounge:test");
    // While it runs it is said to, with no second one to begin; its end is drawn as it comes.
    assert!(t.window.says("Testing") && !t.window.has("settings:lounge:test"), "{:?}", t.window.said());
    let begun = Instant::now();
    while center(&t).check.is_none() {
        assert!(begun.elapsed() < Duration::from_mins(1), "the check never came");
        std::thread::sleep(Duration::from_millis(5));
        t.window.hands.dispatch(Input::Tick);
    }
    assert!(t.window.says("Reached") && t.window.says("Friends can reach this Lounge at https://duel.example."));
    assert!(tunnel(&mut t, "2026 ERR one of four went").starts_with("Connected"), "one line of four is no end");
    let ended = door.0.lock().unwrap().tunnel.as_ref().unwrap().1.clone();
    ended(1);
    tick(&mut t);
    assert!(center(&t).tunnel.as_deref().unwrap().starts_with("The tunnel stopped (1)"));
    t.window.click("settings:lounge:again");
    assert_eq!(door.0.lock().unwrap().wants, 2);
    t.window.click("settings:lounge:open:1");
    assert!(!center(&t).is_open());
    // A port in use is said; it may be typed in the figures of another script (B1200).
    typed(&mut t, "settings:lounge:port", "\u{0661}\u{0660}\u{0662}\u{0664}");
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    t.window.click("settings:lounge:open:0");
    let why = "The door could not open on port 1024: it is in use. Choose another port.";
    assert!(!center(&t).is_open() && t.window.says(why), "{:?}", t.window.said());
}

/// The longest a frame took while a friend's words came faster than the window looks, all of them answered.
fn flood() -> Duration {
    let (mut t, door) = opened();
    let ash = Friend::at(&door, 1, "Ash");
    tick(&mut t);
    let house = door.house();
    // A friend's words come faster than the window looks: the door waits, and nothing is lost or piles up.
    let says = std::thread::spawn(move || {
        for n in 0..600 {
            house.heard(1, &lounge_wire::encode(&LoungeWire::Say(Say { text: format!("line {n}") })).unwrap());
        }
    });
    let mut worst = Duration::ZERO;
    while !says.is_finished() {
        let begun = Instant::now();
        t.window.hands.dispatch(Input::Tick);
        worst = worst.max(begun.elapsed());
    }
    says.join().unwrap();
    tick(&mut t);
    assert_eq!(client(&t).said.last().unwrap().text, "line 599");
    assert!(client(&t).said.len() <= 200 && !ash.told().1);
    worst
}

#[test]
fn a_flood_from_the_door_holds_no_frame_and_is_answered_in_its_turn() {
    // A busy computer may be called away for one frame: the flood comes again, five times at most.
    let mut worst = Vec::new();
    let kept = (0..5).any(|_| {
        worst.push(flood());
        worst.last().is_some_and(|w| *w < Duration::from_millis(400))
    });
    assert!(kept, "a frame waited {worst:?}");
}

/// What takes long to answer is answered over as many frames as it needs, however few have asked.
#[test]
fn a_frame_hears_for_a_moment_and_no_longer() {
    static LOOKS: AtomicU64 = AtomicU64::new(0);
    let (mut t, door) = opened();
    let ash = Friend::at(&door, 1, "Ash");
    tick(&mut t);
    ash.told();
    // Every look at the clock is three thousandths of a second after the last: a frame hears three of them.
    let clock = || Duration::from_millis(3 * LOOKS.fetch_add(1, Ordering::SeqCst));
    t.window.hands.app.with(|center: &mut Center, _| center.clock = clock);
    let check = lounge_wire::encode(&LoungeWire::Check(lounge_wire::Check { text: "#main".into() })).unwrap();
    for _ in 0..32 {
        door.house().heard(1, &check);
    }
    let mut frames = Vec::new();
    while frames.iter().sum::<usize>() < 32 {
        t.window.hands.dispatch(Input::Tick);
        frames.push(ash.told().0.iter().filter(|w| matches!(w, LoungeWire::Checked(_))).count());
        assert!(frames.len() < 100, "{frames:?}");
        let left = frames.iter().sum::<usize>() < 32;
        assert!(!left || t.window.hands.app.waker.take(), "what is left is heard in the next frame");
    }
    assert!(frames.iter().all(|n| *n <= 3) && frames.len() == 11, "{frames:?}");
}

#[test]
fn the_computer_is_looked_over_now_and_then_and_not_at_every_layout() {
    let (mut t, door) = opened();
    let before = door.0.lock().unwrap().looks;
    for _ in 0..20 {
        assert!(center(&t).installed() && center(&t).lan().as_deref() == Some("192.168.0.7"));
    }
    tick(&mut t);
    assert!(door.0.lock().unwrap().looks <= before + 2);
}

#[test]
fn the_door_hands_out_the_cards_the_app_has_now_and_the_window_knows_its_decks() {
    let (mut t, door) = opened();
    let was = door.house().cards();
    let fewer = t.window.hands.app.builder.cards.cards()[..3].to_vec();
    let ids: Vec<i32> = fewer.iter().map(|card| card.id.0).collect();
    let dropped = t.window.hands.app.builder.cards.cards()[5].id.0;
    assert!(door.house().knows(dropped));
    t.window.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(fewer));
    tick(&mut t);
    // They are written on a thread of their own.
    let until = Instant::now() + Duration::from_mins(1);
    while door.house().cards().0 == was.0 {
        assert!(Instant::now() < until, "the door never had the new cards");
        std::thread::sleep(Duration::from_millis(5));
    }
    let now = door.house().cards();
    tick(&mut t);
    assert_eq!(door.house().cards().0, now.0, "and once, while they are the same");
    assert!(now.0 != was.0 && now.1.len() < was.1.len());
    assert!(door.house().knows(ids[0]) && !door.house().knows(dropped));
    // A deck brought once is there when the Lounge is opened again.
    t.click("loungedesk:bring");
    assert_eq!(client(&t).decks.len(), 1);
    t.click("loungedesk:close");
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    t.click("loungedesk:open");
    tick(&mut t);
    assert_eq!(client(&t).decks.len(), 1, "{:?}", t.window.said());
}

#[test]
fn without_a_token_the_tunnel_is_not_begun_and_that_is_said() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let door = Door::default();
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    secrets.put(PASSCODE, "made-up").unwrap();
    center::opened_by(&mut t.window.hands.app, Box::new(door.clone()), secrets);
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    t.click("loungedesk:open");
    let alone = "No tunnel token yet, and Local network is off: nobody but this computer can come in";
    assert_eq!(center(&t).tunnel.as_deref(), Some(alone));
    assert_eq!(door.0.lock().unwrap().wants, 0);

    // No address is given that a friend cannot open (B1037), and what is so is said once, with what changes it beside it (B1721).
    assert!(!part(&t, "localhost") && !t.window.has("loungedesk:copy") && !part(&t, "No tunnel token yet"));
    assert!(
        t.window.says("Nobody but this computer can come in yet. Local network is off, and no tunnel is set up."),
        "{:?}",
        t.window.said()
    );
    // Turned on in Settings, it is so from the next opening: the door that is open answers this computer alone still.
    t.window.hands.app.update_settings(|s| s.lounge.lan = true);
    t.window.hands.lay_out();
    assert!(!t.window.says("http://192.168.0.7:47380") && t.window.has("loungedesk:network"));
    t.window.hands.app.update_settings(|s| s.lounge.lan = false);
    t.window.hands.lay_out();

    // Another program answers there: it is said, and no address is.
    door.0.lock().unwrap().taken = true;
    t.click("loungedesk:network");
    assert!(t.window.says("The door does not answer on this network: it is in use"), "{:?}", t.window.said());
    assert!(!t.window.says("http://192.168.0.7:47380"));
    door.0.lock().unwrap().taken = false;
    t.click("loungedesk:network");
    assert!(t.window.hands.app.settings().lounge.lan && door.0.lock().unwrap().networks >= 2);
    assert!(!part(&t, "The door does not answer") && !t.window.has("loungedesk:network"));
    assert!(t.window.says("http://192.168.0.7:47380") && part(&t, "friends can only come in on this network"));
    // Carried to a network where another program answers there, or to none, it is this computer's alone again; and is the friends' once it can be.
    let until = |t: &mut Table, wide: bool| {
        let end = Instant::now() + Duration::from_secs(20);
        while t.window.says("http://192.168.0.7:47380") != wide {
            assert!(Instant::now() < end, "the door is asked after as time goes by");
            std::thread::sleep(Duration::from_millis(100));
            tick(t);
        }
    };
    door.0.lock().unwrap().taken = true;
    until(&mut t, false);
    assert!(t.window.has("loungedesk:network") && t.window.hands.app.settings().lounge.lan);
    door.0.lock().unwrap().taken = false;
    until(&mut t, true);
    // On a network that gives it another address, where the door answers as well, the window is drawn again with that one.
    let drawn_again = |t: &mut Table, seconds: u64| {
        let end = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
            if t.window.hands.dispatch(Input::Tick).redraw {
                return true;
            }
        }
        false
    };
    while drawn_again(&mut t, 6) {}
    door.0.lock().unwrap().studio = true;
    assert!(drawn_again(&mut t, 20) && t.window.says("http://192.0.2.2:47380"), "{:?}", t.window.said());
    door.0.lock().unwrap().studio = false;
    until(&mut t, true);
    t.click("loungedesk:copy");
    assert!(
        matches!(t.window.hands.app.asked.pop(), Some(Ask::Copy { text, .. }) if text == "http://192.168.0.7:47380")
    );
}

/// An address of the person's own stands as they typed it; that nothing leads to it yet is said under it.
#[test]
fn an_address_with_nothing_behind_it_says_so() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    secrets.put(PASSCODE, "made-up").unwrap();
    center::opened_by(&mut t.window.hands.app, Box::new(Door::default()), secrets);
    t.window.hands.app.update_settings(|s| s.lounge.address = "https://duel.example.com".into());
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    t.click("loungedesk:open");
    assert!(t.window.says("https://duel.example.com") && t.window.has("loungedesk:network"));
    assert!(part(&t, "Nobody but this computer can come in yet"), "{:?}", t.window.said());
    // And it is not to be handed out before somebody can come in by it.
    assert_eq!(t.window.why_not("loungedesk:copy").as_deref(), Some("Nobody can come in by it yet"));
    // And the other press leads to the place itself, not to Settings' first (B1722).
    t.click("loungedesk:settings");
    assert_eq!(t.window.hands.shell.page(), PageId::Settings);
    assert!(t.window.has("settings:lounge:lan:0"), "{:?}", t.window.said());
}

#[test]
fn the_host_sends_a_friend_away_and_never_themselves() {
    let (mut t, door) = opened();
    let ash = Friend::at(&door, 1, "Ash");
    tick(&mut t);
    let kai = client(&t).lounge.members.iter().position(|m| m.host).unwrap();
    let names: Vec<String> = (0..2).map(|i| format!("lounge:kick:{i}")).collect();
    assert!(t.window.hands.page.press_at(&names[kai]).is_none());
    t.click(&names[1 - kai]);
    tick(&mut t);
    assert!(ash.told().1 && client(&t).lounge.members.len() == 1);
    // Opened again, what was wrong the last time is not said any more.
    t.click("loungedesk:close");
    if t.window.hands.page.press_at("loungedesk:open").is_none() {
        t.click("duel:bar:new");
        t.click("duel:setup:who:3");
        t.click("duel:setup:where:3");
    }
    t.click("loungedesk:open");
    assert!(client(&t).rejected.is_none() && client(&t).member().is_some());
}

#[test]
fn the_decks_to_bring_are_in_the_order_they_were_last_changed() {
    let (mut t, _door) = page();
    let forty = (0..40).collect::<Vec<usize>>();
    for (id, name, at) in [("a", "Middle", 5), ("b", "Newest", 9), ("c", "Oldest", 2)] {
        t.window.keep(id, name, &forty, None);
        let library = t.window.hands.app.library.as_deref().unwrap();
        let mut deck = neue_store::decks::all(library).unwrap().into_iter().find(|d| d.entry.id == id).unwrap();
        deck.entry.updated_at = at;
        neue_store::decks::put(library, &deck).unwrap();
    }
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    t.click("loungedesk:open");
    t.click("loungedesk:bring");
    assert_eq!(client(&t).decks[0].name, "Newest");
}

/// `AiRow`, `AiDeckRow` and what Ai does with them: let in, sat across the person with a deck of theirs, and played against on
/// the duel page like anybody else.
#[test]
fn ai_is_let_into_a_room_and_sat_across_from_the_person() {
    let (mut t, _door) = opened();
    let script = connected(&mut t.window.hands.app);
    t.click("lounge:name");
    t.window.hands.dispatch(Input::Typed("Locals"));
    t.still();
    t.click("lounge:make");
    assert!(part(&t, "It runs on your connection") && !t.window.has("lounge:ai-sits:1"), "{:?}", t.window.said());
    t.click("lounge:ai:0");
    assert!(part(&t, "Ai is here. Ask it anything"), "{:?}", t.window.said());
    t.click("lounge:hard:2");
    assert_eq!(client(&t).room().unwrap().ai_strength, "max");
    t.click("lounge:ai-sits:1");
    assert!(part(&t, "The deck Ai plays") && part(&t, "No decks here yet: bring one under Bring a deck, and Ai"));
    t.click("loungedesk:bring");
    t.click("lounge:ai-plays:0");
    assert!(client(&t).room().unwrap().seats[1].ai, "{:?}", client(&t).problem);
    assert!(part(&t, "Ai, on kai's connection") && !part(&t, "The deck Ai plays"));
    t.click("lounge:ai-stands:1");
    assert!(client(&t).room().unwrap().seats[1].empty());
    t.click("lounge:ai-sits:1");
    t.click("lounge:ai-plays:0");
    t.click("lounge:sit:0");
    t.click("lounge:ready:0");
    assert_eq!(script.count(), 0, "it is asked nothing before it has a move");
    // It throws its own dice, and plays its turn from a thread of its own.
    until(&mut t, "Ai's dice", |t| t.state().opening.as_ref().is_some_and(|o| !o.waits_on(1)));
}

/// `LoungeTableAi`: what is typed in the log of a room Ai is let into goes to it alone, to the room or, as chosen, to nobody
/// else, and what it answers stands there under its name.
#[test]
fn the_log_of_a_room_talks_to_ai() {
    let (mut t, _door, mira, _kim) = dealt();
    let script = connected(&mut t.window.hands.app);
    roll(&mut t, &mira);
    let part = |t: &Table, words: &str| t.window.said().iter().any(|said| said.contains(words));
    let types = |t: &mut Table, words: &str| {
        t.click("duel:say");
        t.window.hands.dispatch(Input::Typed(words));
        t.window.hands.dispatch(Input::Key("enter", false, false, false));
        t.still();
    };
    // Before it is let in, the words are the players' own.
    assert!(!t.window.has("duel:hears:0"));
    types(&mut t, "Good luck");
    assert_eq!(script.count(), 0);
    let room = client(&t).room().unwrap().id.clone();
    t.window.hands.app.with(|client: &mut Client, _| {
        let set =
            RoomSet { room, ai: Some(true), public_only: None, best_of: None, legal_only: None, ai_strength: None };
        client.ask(LoungeWire::RoomSet(set));
    });
    tick(&mut t);
    mira.told();
    assert!(part(&t, "Say something to Ai") && t.window.says("Everyone") && t.window.says("Just me"));
    types(&mut t, "What is on the field?");
    until(&mut t, "its answer", |t| part(t, "Heard: kai asks: What is on the field?"));
    assert!(t.window.says("kai: What is on the field?"));
    let talk = |friend: &Friend| {
        let last =
            friend.told().0.into_iter().rev().find_map(|w| if let LoungeWire::Talk(t) = w { Some(t) } else { None });
        last.map(|talk| talk.entries.iter().map(|e| e.text.clone()).collect::<Vec<_>>()).unwrap_or_default()
    };
    assert_eq!(talk(&mira).len(), 2, "the room hears both");
    t.click("duel:hears:1");
    types(&mut t, "And my hand?");
    until(&mut t, "its answer", |t| part(t, "(to you) Heard: kai asks: And my hand?"));
    assert!(t.window.says("kai (just Ai): And my hand?"));
    assert!(talk(&mira).iter().all(|text| !text.contains("my hand")), "nobody else hears of it");
}

/// Ai is let in and kept out from the table itself, where the room's page is not on show (B367).
#[test]
fn the_table_menu_lets_ai_into_the_room_and_keeps_it_out() {
    let (mut t, _door, mira, _kim) = dealt();
    let _script = connected(&mut t.window.hands.app);
    roll(&mut t, &mira);
    for (label, there) in [("Let Ai into this room", true), ("Keep Ai out of this room", false)] {
        t.click("duel:bar:table");
        assert!(t.window.menu().iter().any(|row| row.contains("lobby")), "{:?}", t.window.menu());
        t.choose(label);
        tick(&mut t);
        assert_eq!(client(&t).room().expect("still in it").ai, there, "{label}: {:?}", client(&t).problem);
    }
}

// ---- an evening ----------------------------------------------------------------------------------------------------

/// The two cards nobody at this window has seen: what Ai's Deck is made of at the table of one's own, and what the friend's is.
/// Neither is in the deck the person brings.
const UNSEEN: [i32; 2] = [900_000_050, 900_000_051];

/// Neither is named anywhere, nor its picture drawn: each has one of a colour nothing else has.
fn hides(t: &Table, when: &str) {
    let cards = &t.window.hands.app.builder.cards;
    let names = UNSEEN.map(|code| cards.by_id(neue_core::model::card::CardId(code)).expect("a card").name.clone());
    let said = t.everything();
    let told: Vec<&String> = said.iter().filter(|w| names.iter().any(|name| w.contains(name.as_str()))).collect();
    assert!(told.is_empty(), "{when}: {told:?}");
    let (w, h) = t.window.hands.size;
    let green = t.window.cut([0, 0, w, h]).chunks_exact(4).filter(|p| p[0] < 40 && p[1] > 215 && p[2] < 40).count();
    assert_eq!(green, 0, "{when}: a picture of one of them is drawn");
}

/// What a person tries at a table, none of which shows them a card of the other side's.
fn tries(t: &mut Table, when: &str, from: usize) {
    const KEYS: [&str; 30] = [
        "tab", "d", "up", "enter", "escape", "right", "right", "i", "up", "shift n", "escape", "e", "n", "k", "tab",
        "/", "escape", "f1", "escape", "left", "down", "down", "enter", "escape", "shift d", "ctrl z", "ctrl y", "o",
        "w", "escape",
    ];
    const LINES: [&str; 12] = [
        "their hand",
        "o1",
        "what is o1",
        "their field",
        "see ",
        "ban o",
        "their ",
        "read oh1",
        "what is oh2",
        "odeck",
        "om1",
        "their banished",
    ];
    for n in 0..KEYS.len() {
        let key = KEYS[(n + from) % KEYS.len()];
        t.key(key);
        hides(t, &format!("{when}, after {key} ({n})"));
        if n % 3 == 0 {
            let line = LINES[(n / 3 + from) % LINES.len()];
            t.duels(|d, _| d.open_spotlight(line, neue_core::duel::text::spotlight::Mode::Typing));
            hides(t, &format!("{when}, as {line:?} is typed"));
            t.key("escape");
            t.key("escape");
        }
        if n % 5 == 0 {
            t.duels(|d, app| d.swap(app));
            hides(t, &format!("{when}, the table turned"));
            t.duels(|d, app| d.swap(app));
            hides(t, &format!("{when}, the table turned back"));
        }
        let drawn: Vec<i32> = (0..90).filter(|uid| t.has_card(*uid)).collect();
        if let Some(uid) = drawn.get((n * 7 + from) % drawn.len().max(1)) {
            let at = t.card(*uid);
            t.window.point(at);
            t.still();
            hides(t, &format!("{when}, a card pointed at"));
        }
    }
}

/// Ai in the second seat, a replay opened beside it, a friend's room, a replay there, and back to Ai: nothing of a hand or a Deck
/// that was not shown is told by any of them, whichever of them the window comes from.
#[test]
fn an_evening_from_table_to_table_shows_no_card_that_was_not_shown() {
    let (mut t, door) = opened();
    for code in UNSEEN {
        let mut art = skia_safe::surfaces::raster_n32_premul((60, 88)).expect("a surface");
        art.canvas().clear(skia_safe::Color::GREEN);
        t.window.hands.app.faces.put(code, art.image_snapshot());
    }
    t.window.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        (s.duel.ai_plays, s.duel.ai_seat, s.duel.knowledge) = (true, 1, "seat".into());
    });
    let seat = |name: &str, card| SeatSetup { name: name.into(), main: vec![card; 40], ..SeatSetup::default() };
    let header = |id: &str, theirs| DuelHeader {
        id: id.into(),
        seed: 5,
        seats: vec![seat("Ash", 900_000_003), seat("Ai", theirs)],
        ..DuelHeader::default()
    };
    t.duels(|d, app| d.start(app, &header("own", UNSEEN[0])));
    tries(&mut t, "across from Ai", 0);
    let own = t.entries();
    let old = DuelGame::start(&header("old", 900_000_006), 0).unwrap();
    t.duels(|d, _| d.open_game("An old one", &old));
    tries(&mut t, "a replay beside it", 5);
    t.duels(|d, _| d.close_replay());
    t.still();
    tries(&mut t, "back from the replay", 9);

    let mira = Friend::at(&door, 1, "Mira");
    tick(&mut t);
    mira.says(&LoungeWire::Create(Create { name: "Theirs".into() }));
    tick(&mut t);
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    hides(&t, "the Lounge opened over the table");
    t.click("lounge:go:0");
    tick(&mut t);
    mira.says(&LoungeWire::Sit(Sit { seat: 1, room: None }));
    mira.deck(&[UNSEEN[1]; 40]);
    tick(&mut t);
    let deck = |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None };
    let deck = mira.told().0.into_iter().find_map(deck).expect("her deck was kept");
    t.click("lounge:sit:0");
    t.click("loungedesk:bring");
    t.click("lounge:ready:0");
    mira.says(&LoungeWire::Ready(Ready { deck }));
    tick(&mut t);
    roll(&mut t, &mira);
    assert!(t.duel().in_room() && t.bottom() == 0);
    tries(&mut t, "at a friend's table", 2);
    t.duels(|d, _| d.leave_table());
    t.still();
    t.click("duel:net:go");
    tick(&mut t);
    assert_eq!((t.duel().in_room(), t.bottom()), (false, 0));
    assert!(t.entries() >= own.min(1), "one's own duel stands");
    tries(&mut t, "back across from Ai", 13);
}

/// Whoever was at the tables is listed in the settings, and let go of by two presses; Keep keeps them.
#[test]
fn a_guest_is_let_go_of_from_the_settings() {
    let mut t = Table::bare(Form::Desk, (1920, 2400), 1.0);
    let door = Door::default();
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    secrets.put(PASSCODE, "made-up").unwrap();
    center::opened_by(&mut t.window.hands.app, Box::new(door.clone()), secrets);
    t.window.hands.app.with(|center: &mut Center, app| center.open(app));
    let friends: Vec<Friend> = (0..10).map(|n| Friend::at(&door, n + 1, &format!("Friend {n}"))).collect();
    friends[9].deck(&[1; 40]);
    // Ten browsers at the door are not ten friends yet: the last one's name, and their deck, come after.
    until(&mut t, "the last of them, with their deck", |t| {
        let app = &t.window.hands.app;
        let known = app.held::<Center>().and_then(|center| center.known(app).ok()).unwrap_or_default();
        known.len() == 10 && known.iter().map(|friend| friend.decks).sum::<usize>() == 1
    });
    t.window.go(PageId::Settings);
    t.window.click("settings:find");
    t.window.hands.dispatch(Input::Typed("passcode"));
    t.window.hands.dispatch(Input::Key("enter", false, false, false));
    t.window.settled();
    // The first eight, whoever came last first, and the rest by a press.
    assert!(t.window.says("Friend 9") && t.window.mentions("one deck") && !t.window.says("Friend 1"));
    t.window.click("settings:lounge:guests:all");
    assert!(t.window.says("Friend 0"), "{:?}", t.window.said());
    t.window.click("settings:lounge:guest:0");
    assert!(t.window.mentions("Remove Friend 9 and one deck here? It cannot be undone."));
    t.window.click("settings:lounge:guests:no");
    assert!(t.window.says("Friend 9") && !t.window.mentions("cannot be undone"));
    t.window.click("settings:lounge:guest:0");
    t.window.click("settings:lounge:guests:yes");
    tick(&mut t);
    assert!(!t.window.says("Friend 9") && t.window.says("Friend 8"), "{:?}", t.window.said());
    assert!(friends[9].told().1 && !friends[8].told().1, "one is sent away and no other");
}

/// What the rooms' files are sealed with is of one opening of the Lounge, and is gone as it closes; what an app that crashed left is
/// kept until nothing needs it.
#[test]
fn the_rooms_key_goes_with_the_lounge() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    secrets.put(PASSCODE, "made-up").unwrap();
    center::opened_by(&mut t.window.hands.app, Box::new(Door::default()), secrets.clone());
    let opens = |t: &mut Table| {
        t.window.hands.app.with(|center: &mut Center, app| center.open(app));
        secrets.get(center::ROOMS).expect("one while it is open")
    };
    let closes = |t: &mut Table| t.window.hands.app.with(|center: &mut Center, app| center.close(app));
    let first = opens(&mut t);
    closes(&mut t);
    assert_eq!(secrets.get(center::ROOMS), None);
    let second = opens(&mut t);
    assert!(first != second && first.len() == 64 && second.len() == 64);
    closes(&mut t);
    // Left by an app that crashed with nothing on: a new one alone is kept.
    secrets.put(center::ROOMS, &first).unwrap();
    let third = opens(&mut t);
    assert!(!third.contains(&first) && third.len() == 64, "{}", third.len());
}

/// Closing the app with a friend in the Lounge would send them out of it, so it is asked first (B1723), in these words of the window's question.
#[test]
fn closing_the_app_with_a_friend_there_is_asked_about() {
    let (mut t, door) = opened();
    let ends = |t: &Table| neue_pages::leaving::ends(&t.window.hands.app);
    assert_eq!(ends(&t), None, "nobody is there");
    let ash = Friend::at(&door, 1, "Ash");
    tick(&mut t);
    assert_eq!(ends(&t).as_deref(), Some("Ash is in your Lounge. If you close Neue, the Lounge closes."));
    // With a duel on it says what becomes of that, and of several friends no more than two are named.
    ash.says(&LoungeWire::Create(Create { name: "Locals".into() }));
    let _kim = Friend::at(&door, 2, "Kim");
    tick(&mut t);
    assert_eq!(ends(&t).as_deref(), Some("Ash and Kim are in your Lounge. If you close Neue, the Lounge closes."));
    let _sol = Friend::at(&door, 3, "Sol");
    tick(&mut t);
    t.window.hands.app.with(|client: &mut Client, _| client.lounge.rooms[0].playing = true);
    assert_eq!(
        ends(&t).as_deref(),
        Some("Ash and 2 others are in your Lounge. If you close Neue, the Lounge closes, and the duel there ends.")
    );
    // Closed, or with everybody gone, there is nothing to ask.
    t.window.hands.app.with(|center: &mut Center, app| center.close(app));
    assert_eq!(ends(&t), None);
}
