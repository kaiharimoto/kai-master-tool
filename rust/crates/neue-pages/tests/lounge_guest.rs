//! The Lounge's page as a friend's browser shows it, against the host's own window: let in, named, a deck made, a room gone
//! into, its duel played from the page's table, and back by itself after the connection went.

#![allow(clippy::unwrap_used)]

use neue_pages_common as common;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};

use common::hands::Hands;
use common::lounge::{Door, Friend};
use common::table::Table;
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{
    Attack, ChainAdd, Chat, Concede, DuelAction, GoFirst, Lp, Move, OpeningRoll, Phase, Place, Propose, Reveal, Zone,
};
use neue_core::duel::lounge::lounge_match::MatchScore;
use neue_core::duel::lounge::lounge_wire::{
    self, Create, Enter, Hi, LoungeWire, Ready, RoomSet, Said, Seated, Side, Sit, State, Welcome,
};
use neue_core::duel::lounge::rooms::{self, Lounge};
use neue_core::duel::net::duel_wire::Wire;
use neue_core::duel::state::ZoneKind;
use neue_core::kotlin;
use neue_core::model::card::{BanStatus, CardId, Format};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::ydk::deck_exports;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::reader::What;
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::faces::Corner;
use neue_pages::lounge::center::{self, Center, PASSCODE};
use neue_pages::lounge::client::Client;
use neue_pages::lounge::guest::{self, Answer, Asks, Guest, NICK, Screen, TOKEN};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::line::Ran;
use neue_store::secrets::Secrets;

thread_local! {
    /// The wall's clock of every browser here, which moves only as one waits or a test says so.
    static WALL: Cell<i64> = const { Cell::new(1_000_000) };
}

fn pass(ms: i64) {
    WALL.set(WALL.get() + ms);
}

/// A browser: its window, what it keeps, and its socket. The door between is this test's: the passcode is "made-up".
#[allow(clippy::struct_excessive_bools)] // Facts of the line, each set alone.
struct Browser {
    hands: Hands,
    door: Door,
    kept: HashMap<&'static str, String>,
    let_in: bool,
    /// The number of its socket, and what comes on it.
    socket: Option<(u64, Receiver<Option<String>>)>,
    /// Everything asked of it that this test may want to know.
    asked: Vec<Asks>,
    waits: Vec<i64>,
    /// Whether a socket can be opened at all.
    reaches: bool,
    /// A line that is dead and not known to be, as a phone's is that slept: what the page says goes nowhere, or what comes for it.
    says_nothing: bool,
    hears_nothing: bool,
    /// A line where a socket is asked for and nothing ever comes of it, as a browser waits for minutes on one that carries nothing.
    hangs: bool,
    /// What the door had it keep, which no script reads.
    cookie: Option<String>,
}

impl Browser {
    fn open(door: &Door, form: Form, size: (i32, i32), density: f32, kept: HashMap<&'static str, String>) -> Self {
        let (mut app, shell) = guest::page(|key| kept.get(key).cloned(), "2026-12-15");
        app.builder.form = form;
        app.with(|duels: &mut Duels, _| duels.clock = || WALL.get());
        let kit = Kit::new(Fonts::new().unwrap(), *tokens().colors(Look::Light, false), density);
        let page = shell.lay_out(&kit, &app, size.0, size.1);
        let hands = Hands { app, shell, kit, size, page, clock: 1_000 }.laid();
        let let_in = kept.contains_key(TOKEN);
        let door = door.clone();
        let (asked, waits) = (Vec::new(), Vec::new());
        Browser {
            hands,
            door,
            kept,
            let_in,
            socket: None,
            asked,
            waits,
            reaches: true,
            says_nothing: false,
            hears_nothing: false,
            hangs: false,
            cookie: None,
        }
    }

    fn told(&mut self, answer: Answer) {
        guest::answered(&mut self.hands.app, answer);
        self.hands.lay_out();
    }

    /// What it asked done, and what came to it told, until there is neither.
    fn runs(&mut self, t: &mut Table) {
        for _ in 0..12 {
            let asks = guest::asks(&mut self.hands.app);
            for ask in asks {
                self.does(ask);
            }
            for _ in 0..2 {
                t.window.hands.dispatch(Input::Tick);
            }
            let come: Vec<_> = self.socket.iter().flat_map(|(_, heard)| heard.try_iter()).collect();
            for text in come {
                match text {
                    Some(_) if self.hears_nothing => {}
                    Some(text) => self.told(Answer::Heard(text)),
                    None => self.cut(false),
                }
            }
        }
        self.hands.dispatch(Input::Tick);
        self.hands.lay_out();
        t.window.settled();
    }

    fn does(&mut self, ask: Asks) {
        match ask.clone() {
            Asks::Me => {
                let known = self.cookie.as_ref().is_some_and(|c| self.door.house().knows_friend(c));
                self.told(Answer::Known(self.let_in && known));
                self.told(Answer::Me(if self.let_in { 204 } else { 401 }));
            }
            Asks::Remember(token) => self.cookie = Some(token),
            Asks::Enter(body) => {
                self.let_in = body == r#"{"passcode":"made-up"}"#;
                let (status, words) = if self.let_in { (204, "") } else { (403, "That is not the passcode") };
                self.told(Answer::Entered(status, words.into()));
            }
            Asks::Cards => self.told(Answer::Cards(Some(self.door.house().cards().1.to_vec()))),
            Asks::Open if self.hangs => self.socket = None,
            Asks::Open if self.reaches => {
                // No two browsers' connections are one.
                static SOCKETS: AtomicU64 = AtomicU64::new(100);
                let id = SOCKETS.fetch_add(1, Ordering::SeqCst);
                let (tells, heard) = channel();
                if let Some(cookie) = &self.cookie {
                    self.door.house().came(id, cookie);
                }
                self.door.house().opened(id, Box::new(move |text| drop(tells.send(text))));
                self.socket = Some((id, heard));
                self.told(Answer::Opened);
            }
            Asks::Open => self.told(Answer::Closed(0)),
            Asks::Send(text) => {
                if let Some((id, _)) = self.socket.as_ref().filter(|_| !self.says_nothing) {
                    self.door.house().heard(*id, &text);
                }
            }
            Asks::Shut => self.socket = None,
            Asks::Keep(name, Some(kept)) => drop(self.kept.insert(name, kept)),
            Asks::Keep(name, None) => drop(self.kept.remove(name)),
            Asks::Wait(ms) => {
                self.waits.push(ms);
                pass(ms);
            }
            Asks::Reload | Asks::Choose | Asks::Save { .. } | Asks::HoldKeys(_) => {}
        }
        self.asked.push(ask);
    }

    /// The connection goes; `known`, the host hears it too.
    fn cut(&mut self, known: bool) {
        if let Some((id, _)) = self.socket.take()
            && known
        {
            self.door.house().gone(id);
        }
        self.told(Answer::Closed(0));
    }

    fn has(&self, name: &str) -> bool {
        self.hands.page.press_at(name).is_some()
    }

    /// Whether it stands there and cannot be pressed.
    fn off(&self, name: &str) -> bool {
        self.hands.page.presses().into_iter().find(|(press, _)| press.name == name).unwrap().0.off
    }

    /// How often this was sent to the host.
    fn sent(&self, words: &str) -> usize {
        self.asked.iter().filter(|a| matches!(a, Asks::Send(s) if s.contains(words))).count()
    }

    fn press(&mut self, name: &str, button: Button) {
        let r = self.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}: {:?}", self.said()));
        let at = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.hands.dispatch(Input::Moved(at.0, at.1));
        self.hands.dispatch(Input::Pressed(at.0, at.1, button, false));
        self.hands.clock += 40;
        self.hands.dispatch(Input::Released(at.0, at.1, button));
        self.hands.clock += 1_000;
    }

    fn click(&mut self, name: &str) {
        self.press(name, Button::Primary);
    }

    fn types(&mut self, words: &str) {
        self.hands.dispatch(Input::Typed(words));
    }

    fn enters(&mut self) {
        self.hands.dispatch(Input::Key("enter", false, false, false));
    }

    fn said(&self) -> Vec<String> {
        self.hands.page.readings().into_iter().map(|r| r.value).collect()
    }

    fn says(&self, words: &str) -> bool {
        self.said().iter().any(|said| said.contains(words))
    }

    fn screen(&self) -> Screen {
        self.hands.app.held::<Guest>().unwrap().screen
    }

    fn client(&self) -> &Client {
        self.hands.app.held::<Client>().unwrap()
    }

    fn duels(&self) -> &Duels {
        self.hands.app.held::<Duels>().unwrap()
    }
}

/// kai's window with the Lounge open.
fn opened() -> (Table, Door) {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let door = Door::default();
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    secrets.put(PASSCODE, "made-up").unwrap();
    center::opened_by(&mut t.window.hands.app, Box::new(door.clone()), secrets);
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    t.click("loungedesk:open");
    (t, door)
}

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1280, 800), 1.0);

/// A friend come in as `Mira` through the passcode and a name.
fn come_in(t: &mut Table, door: &Door, (form, size, density): (Form, (i32, i32), f32)) -> Browser {
    let mut b = Browser::open(door, form, size, density, HashMap::new());
    b.runs(t);
    assert!(b.says("Type the passcode they gave you"), "{:?}", b.said());
    b.types("not it");
    assert!(!b.says("not it"), "the passcode is not written out");
    assert!(b.hands.page.keys_shown().iter().map(|(_, words)| *words).eq(["not it"]), "and says that it holds it");
    for key in ["a", "c"] {
        b.hands.dispatch(Input::Key(key, true, false, false));
    }
    assert!(b.hands.app.asked.is_empty(), "nor copied out: {:?}", b.hands.app.asked);
    b.enters();
    b.runs(t);
    assert!(b.says("That is not the passcode"));
    // Its dots cannot be read, so the next one is typed into an empty field.
    b.types("made-up");
    b.click("guest:enter");
    b.runs(t);
    assert!(b.says("Your name here"), "{:?}", b.said());
    b.types("Mira");
    b.enters();
    b.runs(t);
    assert_eq!(b.screen(), Screen::Lobby, "{:?}", b.said());
    assert!(b.says("Mira") && b.client().member().is_some(), "{:?}", b.said());
    b
}

fn monsters(b: &Browser) -> Vec<i32> {
    b.hands.app.builder.cards.cards().iter().filter(|c| c.type_name == "Effect Monster").map(|c| c.id.0).collect()
}

/// Forty of the cards, three at most of each, and two of what is left to side: legal.
fn deck(b: &Browser) -> String {
    let some = monsters(b);
    let main: Vec<String> = (0..40).map(|i| some[i % some.len()].to_string()).collect();
    let side: Vec<String> = (40..42).map(|i| some[i % some.len()].to_string()).collect();
    format!("#main\n{}\n#extra\n!side\n{}\n", main.join("\n"), side.join("\n"))
}

/// The two of them at one room's table, Ash through the wire alone and ready; their duel is on.
fn dealt(shape: (Form, (i32, i32), f32)) -> (Table, Door, Browser, Friend) {
    let (mut t, door, mut b, ash) = seated(shape, 1);
    b.click("lounge:ready:0");
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Table, "a duel that begins is gone to: {:?}", b.said());
    (t, door, b, ash)
}

/// The same before the friend is ready, in a match of `games`.
fn seated(shape: (Form, (i32, i32), f32), games: i32) -> (Table, Door, Browser, Friend) {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, shape);
    let ash = Friend::at(&door, 1, "Ash");
    b.runs(&mut t);
    ash.says(&LoungeWire::Create(Create { name: "Locals".into() }));
    b.runs(&mut t);
    let room = b.client().lounge.rooms[0].id.clone();
    ash.says(&LoungeWire::Enter(Enter { room: Some(room.clone()) }));
    let set = RoomSet { room, ai: None, public_only: None, best_of: Some(games), legal_only: None, ai_strength: None };
    ash.says(&LoungeWire::RoomSet(set));
    ash.says(&LoungeWire::Sit(Sit { seat: 0, room: None }));
    ash.deck(&monsters(&b).into_iter().cycle().take(40).collect::<Vec<_>>());
    b.runs(&mut t);
    let kept = |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None };
    let theirs = ash.told().0.into_iter().find_map(kept).unwrap();
    ash.says(&LoungeWire::Ready(Ready { deck: theirs }));
    let text = deck(&b);
    b.told(Answer::File("Mine.ydk".into(), text));
    b.click("lounge:go:0");
    b.runs(&mut t);
    b.click("lounge:sit:1");
    b.runs(&mut t);
    assert!(b.says("Mine"), "{:?}", b.said());
    (t, door, b, ash)
}

fn intent(friend: &Friend, action: DuelAction) {
    let wire = Wire::Intent(neue_core::duel::net::duel_wire::Intent::new(1, vec![action], false));
    friend.says(&LoungeWire::Table(lounge_wire::Table { wire }));
}

fn mine(b: &mut Browser, action: DuelAction) {
    b.hands.app.with(|duels: &mut Duels, app| duels.do_one(app, action));
    b.hands.dispatch(Input::Tick);
}

fn roll(t: &mut Table, b: &mut Browser, ash: &Friend) {
    for _ in 0..50 {
        let opening = b.duels().state().unwrap().opening.clone().expect("a roll");
        if opening.first.is_some() {
            return;
        }
        if let Some(seat) = opening.winner {
            let first = DuelAction::GoFirst(GoFirst { seat, first: seat == 1 });
            if seat == 1 { mine(b, first) } else { intent(ash, first) }
        } else {
            intent(ash, DuelAction::OpeningRoll(OpeningRoll { seat: 0, values: vec![], toss: None }));
            mine(b, DuelAction::OpeningRoll(OpeningRoll { seat: 1, values: vec![], toss: None }));
        }
        b.runs(t);
    }
    panic!("nobody won the roll");
}

#[test]
fn a_friend_comes_in_makes_a_deck_and_duels_from_the_page() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    assert!(b.duels().in_room() && b.duels().my_seat() == 1);
    assert!(b.asked.contains(&Asks::HoldKeys(true)), "the duel's keys are the page's");
    roll(&mut t, &mut b, &ash);
    let hand = |b: &Browser, seat: usize| b.duels().state().unwrap().seats[seat].hand.len();
    assert_eq!((hand(&b, 0), hand(&b, 1)), (5, 5));
    // A key of the duel's, and none of the app's: `d` draws, Ctrl K opens no palette.
    b.hands.dispatch(Input::Key("d", false, false, false));
    b.runs(&mut t);
    assert_eq!(hand(&b, 1), 6, "{:?}", b.said());
    b.hands.dispatch(Input::Key("k", true, false, false));
    b.hands.dispatch(Input::Key("1", true, false, false));
    assert!(!b.hands.app.dialog_open() && b.screen() == Screen::Table);
    assert!(b.says("8000"), "the table itself is drawn");
    // Held to speak in the app, which this page is not.
    b.hands.dispatch(Input::Key("m", false, false, false));
    b.hands.lay_out();
    assert!(b.says("is not on the Lounge's page") && !b.says("The app you have"), "{:?}", b.said());
    b.hands.dispatch(Input::Key("slash", false, false, false));
    b.hands.lay_out();
    let said = b.said();
    assert!(said.iter().any(|w| w.contains("Type a move, or ask")) && !said.iter().any(|w| w == "Speak"), "{said:?}");
    b.hands.dispatch(Input::Key("Escape", false, false, false));
    b.hands.lay_out();
    // Pressing anything else is a no to the question.
    b.click("guest:concede");
    b.click("guest:screen:0");
    b.click("guest:screen:2");
    assert!(!b.says("Concede the duel?"), "{:?}", b.said());
    // Conceding is asked about first; the duel over, the page is back in the lobby.
    b.click("guest:concede");
    assert!(b.says("Concede the duel?"));
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Table);
    b.click("guest:concede");
    b.runs(&mut t);
    assert!(!b.has("guest:concede"), "{:?}", b.said());
    ash.says(&LoungeWire::End);
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Lobby, "the room's table is put away");
}

/// The way back to the lobby asks first while a duel is on, and says it cannot be undone. Left and seen since, the seat
/// says why it is not theirs.
#[test]
fn leaving_a_duel_is_asked_about_and_the_seat_then_says_why() {
    for shape in [DESK, (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let (mut t, _door, mut b, ash) = dealt(shape);
        roll(&mut t, &mut b, &ash);
        b.click("guest:screen:0");
        b.click("lounge:back");
        b.runs(&mut t);
        assert!(b.says("it cannot be undone") && b.duels().my_seat() == 1, "{:?}", b.said());
        // Anything else pressed is a no.
        b.click("lounge:line");
        assert!(!b.says("undone"), "{:?}", b.said());
        b.click("lounge:back");
        b.click("lounge:leave");
        b.runs(&mut t);
        assert!(!b.duels().in_room());
        // Before going in it says what going in is, and offers the seat there; here it is watched.
        assert!(b.says("A seat is empty: take it from here") && b.has("lounge:take:0"), "{:?}", b.said());
        b.click("lounge:go:0");
        b.runs(&mut t);
        assert!(b.duels().watching());
        b.click("guest:screen:0");
        assert!(b.says("You have seen both hands, so you may not sit down"), "{:?}", b.said());
        b.click("lounge:sit:1");
        b.runs(&mut t);
        assert!(b.duels().watching(), "{:?}", b.said());
        assert!(b.client().room().unwrap().seats[1].empty());
        b.click("lounge:back");
        b.runs(&mut t);
        assert!(!b.has("lounge:take:0") && !b.says("A seat is empty"), "{:?}", b.said());
    }
}

/// Back in the lobby with nothing seen of the other hand, the seat is taken from there: in and down at once.
/// Where Ai is in a room, a friend reads where their words to it go before they say any (LATER 109).
#[test]
fn where_words_to_ai_go_is_said_before_any_are() {
    let (_t, _door, mut b, _ash) = seated(DESK, 1);
    let goes = "What you ask it, your name and the table go to kai's AI provider.";
    assert!(!b.says(goes));
    for (ai, off, says) in [(true, None, true), (true, Some("it is off"), false), (false, None, false)] {
        b.hands.app.with(|client: &mut Client, _| {
            (client.lounge.rooms[0].ai, client.lounge.ai_off) = (ai, off.map(str::to_string));
        });
        b.hands.lay_out();
        assert_eq!(b.says(goes), says, "{:?}", b.said());
    }
}

#[test]
fn an_empty_seat_is_taken_from_the_lobby() {
    for shape in [DESK, (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let (mut t, _door, mut b, ash) = dealt(shape);
        roll(&mut t, &mut b, &ash);
        b.click("guest:screen:0");
        b.click("lounge:back");
        b.click("lounge:leave");
        b.runs(&mut t);
        b.click("lounge:take:0");
        b.runs(&mut t);
        assert!(b.duels().in_room() && !b.duels().watching() && b.duels().my_seat() == 1, "{:?}", b.said());
        let hands = b.duels().state().unwrap().seats.clone();
        assert!(!hands[1].hand.is_empty());
    }
}

/// A question nobody answered goes with the duel it was about: the next one does not begin with it.
#[test]
fn the_next_duel_does_not_ask_what_the_last_one_did() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    b.hands.app.with(|duels: &mut Duels, _| duels.leave_table());
    b.click("guest:screen:0");
    b.click("lounge:back");
    assert!(b.client().leaving && b.duels().leaving().is_some());
    ash.says(&LoungeWire::End);
    b.runs(&mut t);
    let theirs = b.client().room().unwrap().seats[0].deck.clone().expect("the deck Ash played");
    ash.says(&LoungeWire::Ready(Ready { deck: theirs }));
    b.click("lounge:ready:0");
    b.runs(&mut t);
    assert!(b.client().room().unwrap().playing, "another duel is on");
    assert!(!b.client().leaving && b.duels().leaving().is_none());
    assert!(!b.says("Leave?"), "{:?}", b.said());
}

#[test]
fn a_dropped_page_comes_back_to_its_seat_by_itself() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    // The browser's own keys are the table's while it is shown, and no longer; it is told once each time.
    let holds = |b: &Browser| -> Vec<bool> {
        b.asked.iter().filter_map(|a| if let Asks::HoldKeys(on) = a { Some(*on) } else { None }).collect()
    };
    assert_eq!(holds(&b), [true]);
    let hand = |b: &Browser| b.duels().state().unwrap().seats[1].hand.len();
    let was = hand(&b);
    b.click("guest:screen:0");
    b.hands.dispatch(Input::Key("d", false, false, false));
    b.runs(&mut t);
    assert_eq!((holds(&b), hand(&b)), (vec![true, false], was), "the lobby has no such key");
    b.click("guest:screen:2");
    b.runs(&mut t);
    assert_eq!(holds(&b), [true, false, true]);
    // Nothing is said into a line that is cut.
    b.cut(true);
    b.click("guest:screen:0");
    b.click("lounge:line");
    b.types("into nowhere");
    b.click("lounge:say");
    b.runs(&mut t);
    assert_eq!(b.sent("into nowhere"), 0);
    // It is said so, by its button and by Enter, and the words are still there.
    let not_sent = "Not connected to the host's computer just now: nothing was sent";
    assert!(b.says(not_sent) && b.says("into nowhere"), "{:?}", b.said());
    b.click("lounge:ok");
    assert!(!b.says(not_sent));
    b.click("lounge:line");
    b.enters();
    assert!(b.says(not_sent) && b.says("into nowhere"), "{:?}", b.said());
    b.click("guest:screen:2");
    assert!(b.says("your seat is kept for you"), "{:?}", b.said());
    b.reaches = false;
    for _ in 0..3 {
        b.runs(&mut t);
        b.told(Answer::Time);
    }
    b.runs(&mut t);
    assert_eq!(b.waits, [1_000, 2_000, 4_000, 8_000]);
    b.reaches = true;
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(!b.says("your seat is kept"), "{:?}", b.said());
    assert!(b.duels().in_room() && b.duels().my_seat() == 1 && b.screen() == Screen::Table);
    // And said once it is back, by whoever wrote them.
    b.click("guest:screen:0");
    assert!(!b.says(not_sent) && b.says("into nowhere"), "{:?}", b.said());
    b.click("lounge:say");
    b.runs(&mut t);
    assert_eq!(
        (b.sent("into nowhere"), b.client().said.last().map(|said| said.text.as_str())),
        (1, Some("into nowhere"))
    );
    b.click("guest:screen:2");
    // Its moves count again.
    let was = b.duels().state().unwrap().seats[1].hand.len();
    b.hands.dispatch(Input::Key("d", false, false, false));
    b.runs(&mut t);
    assert_eq!(b.duels().state().unwrap().seats[1].hand.len(), was + 1);
    // Out of reach for longer than a seat is held, it stops, and says so.
    b.reaches = false;
    b.cut(true);
    for _ in 0..40 {
        b.runs(&mut t);
        if b.says("Join again") {
            break;
        }
        b.told(Answer::Time);
    }
    assert!(b.says("The connection to the host's computer closed"), "{:?}", b.said());
    assert!(b.waits[4..].iter().sum::<i64>() >= 180_000);
    b.reaches = true;
    b.click("guest:again");
    b.runs(&mut t);
    assert_eq!(b.duels().my_seat(), 1);
}

/// kai's lid shut for ten minutes: every page gave up after three, and whoever did not think to press lost their seat once it was
/// open again.
#[test]
fn a_page_that_gave_up_comes_back_by_itself_when_the_host_does() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    b.reaches = false;
    b.cut(true);
    for _ in 0..50 {
        b.runs(&mut t);
        b.told(Answer::Time);
    }
    assert!(b.says("This page keeps trying") && b.has("guest:again"), "{:?}", b.said());
    // Asked by hand meanwhile, it is told the same and goes on.
    b.click("guest:again");
    b.told(Answer::Me(530));
    assert!(b.says("This page keeps trying") && b.has("guest:again"), "{:?}", b.said());
    b.reaches = true;
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(b.duels().my_seat() == 1 && b.screen() == Screen::Table, "{:?}", b.said());
    // An hour of it and no more.
    b.reaches = false;
    b.cut(true);
    let before = b.waits.len();
    for _ in 0..400 {
        b.runs(&mut t);
        b.told(Answer::Time);
    }
    assert!(!b.says("keeps trying") && b.has("guest:again"), "{:?}", b.said());
    let waited: i64 = b.waits[before..].iter().sum();
    assert!((3_600_000..4_000_000).contains(&waited), "{waited}");
}

/// A move that did arrive and was refused, the refusal lost with the line: it was not made, and nothing said so.
#[test]
fn a_refusal_lost_with_the_line_is_said_once() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    b.hears_nothing = true;
    mine(&mut b, DuelAction::Reveal(Reveal { seat: 1, uids: vec![99_999], to: None }));
    b.runs(&mut t);
    let back = |b: &mut Browser, t: &mut Table| {
        b.cut(true);
        b.hears_nothing = false;
        b.runs(t);
        b.told(Answer::Time);
        b.runs(t);
    };
    assert!(!b.says("No such card"), "{:?}", b.said());
    back(&mut b, &mut t);
    assert!(b.says("No such card"), "{:?}", b.said());
    b.hands.wait(60_000);
    b.runs(&mut t);
    back(&mut b, &mut t);
    assert!(!b.says("No such card"), "{:?}", b.said());
}

/// A move made as a phone wakes goes into a line that died while it slept. It was refused as "on its way" ever after, and nothing
/// said that it had gone nowhere. One that did arrive, though its answer did not, is not to be made twice.
#[test]
fn a_move_into_a_dead_line_is_said_to_be_lost_and_can_be_made_again() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    let held = |b: &Browser| b.duels().state().unwrap().seats[1].hand.len();
    let draws = |b: &mut Browser, t: &mut Table| {
        b.hands.dispatch(Input::Key("d", false, false, false));
        b.runs(t);
    };
    let back = |b: &mut Browser, t: &mut Table| {
        b.cut(true);
        (b.says_nothing, b.hears_nothing) = (false, false);
        b.runs(t);
        b.told(Answer::Time);
        b.runs(t);
        assert!(!b.says("your seat is kept"), "{:?}", b.said());
    };
    draws(&mut b, &mut t);
    let was = held(&b);
    b.says_nothing = true;
    draws(&mut b, &mut t);
    back(&mut b, &mut t);
    assert_eq!(held(&b), was);
    assert!(b.says("What you did last did not reach the host's computer"), "{:?}", b.said());
    draws(&mut b, &mut t);
    assert_eq!(held(&b), was + 1, "made again: {:?}", b.said());
    pass(60_000);
    b.hands.clock += 60_000;
    b.runs(&mut t);
    assert!(!b.says("did not reach"), "{:?}", b.said());
    b.hears_nothing = true;
    draws(&mut b, &mut t);
    assert_eq!(held(&b), was + 1, "no answer came");
    back(&mut b, &mut t);
    assert_eq!(held(&b), was + 2, "it was made, once");
    assert!(!b.says("What you did last"), "{:?}", b.said());
    draws(&mut b, &mut t);
    assert_eq!(held(&b), was + 3);
    // A page opened anew counts on from what the host heard, so that a key pressed twice is one move there too.
    let kept = b.kept.clone();
    b.cut(true);
    let mut again = Browser::open(&b.door, DESK.0, DESK.1, DESK.2, kept);
    again.runs(&mut t);
    assert_eq!((again.duels().my_seat(), held(&again)), (1, was + 3), "{:?}", again.said());
    again.hears_nothing = true;
    draws(&mut again, &mut t);
    draws(&mut again, &mut t);
    back(&mut again, &mut t);
    assert_eq!(held(&again), was + 4, "{:?}", again.said());
}

/// Over a slow line nothing happens for a second or three, and whoever presses on in the dark does nothing twice: a draw, then another
/// key, then the draw again; Respond, then Pass; the asking for a move back, whose yes is on its way.
#[test]
fn what_is_pressed_again_over_a_slow_line_is_done_once() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    let hears = |b: &mut Browser, t: &mut Table| {
        // What came meanwhile is sent again whole, as if it had been late.
        b.hears_nothing = false;
        b.cut(true);
        b.runs(t);
        b.told(Answer::Time);
        b.runs(t);
    };
    let held = |b: &Browser| b.duels().state().unwrap().seats[1].hand.len();
    let was = held(&b);
    b.hears_nothing = true;
    for key in ["d", "n", "d"] {
        b.hands.dispatch(Input::Key(key, false, false, false));
        b.runs(&mut t);
    }
    assert!(b.says("on its way"), "{:?}", b.said());
    mine(&mut b, DuelAction::Chat(Chat { seat: 1, text: "it is slow".into() }));
    b.runs(&mut t);
    b.hands.dispatch(Input::Key("d", false, false, false));
    b.runs(&mut t);
    hears(&mut b, &mut t);
    assert_eq!(held(&b), was + 1, "{:?}", b.said());
    // A window answered once.
    intent(
        &ash,
        DuelAction::ChainAdd(ChainAdd { seat: 0, uid: None, note: "a made-up effect".into(), targets: Vec::new() }),
    );
    b.runs(&mut t);
    assert!(b.has("duel:net:respond"), "{:?}", b.said());
    b.hears_nothing = true;
    b.click("duel:net:respond");
    b.runs(&mut t);
    b.click("duel:net:pass");
    b.runs(&mut t);
    assert_eq!((b.sent("\"respond\":true"), b.sent("\"answer\"")), (1, 1));
    hears(&mut b, &mut t);
    assert!(!b.has("duel:net:respond") && !b.says("Mira passes"), "{:?}", b.said());
    // A move asked back once at a table as it stands.
    mine(&mut b, DuelAction::Lp(Lp { seat: 1, delta: -500, set: None }));
    b.runs(&mut t);
    for _ in 0..3 {
        b.hands.dispatch(Input::Key("z", true, false, false));
        b.runs(&mut t);
    }
    assert_eq!(b.sent("takeback"), 1, "{:?}", b.asked);
    // Given back, and another move made: the log is as long as it was, and that one is asked back too.
    let yes = Wire::TakeBack(neue_core::duel::net::duel_wire::TakeBack::new(false, true));
    ash.says(&LoungeWire::Table(lounge_wire::Table { wire: yes }));
    b.runs(&mut t);
    mine(&mut b, DuelAction::Lp(Lp { seat: 1, delta: -700, set: None }));
    b.runs(&mut t);
    b.hands.dispatch(Input::Key("z", true, false, false));
    b.runs(&mut t);
    assert_eq!(b.sent("takeback"), 2, "{:?}", b.said());
}

/// A window that passes by itself: a Respond on its way is the answer, and a second window told of in the same moment as the first's
/// end, as a line that caught up tells it, has all of its own time.
#[test]
fn a_slow_line_costs_nobody_their_time_to_respond() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    b.hands.app.update_settings(|s| s.duel.auto_pass = 5);
    let link =
        || DuelAction::ChainAdd(ChainAdd { seat: 0, uid: None, note: "a made-up effect".into(), targets: Vec::new() });
    let waits = |b: &mut Browser, t: &mut Table, ms: i64| {
        pass(ms);
        b.hands.dispatch(Input::Tick);
        b.runs(t);
    };
    intent(&ash, link());
    b.runs(&mut t);
    waits(&mut b, &mut t, 4_800);
    b.hears_nothing = true;
    b.click("duel:net:respond");
    b.runs(&mut t);
    waits(&mut b, &mut t, 3_000);
    assert_eq!((b.sent("\"answer\""), b.sent("\"respond\":true")), (1, 1));
    assert!(!b.says("on its way"), "{:?}", b.said());
    b.hears_nothing = false;
    b.cut(true);
    b.runs(&mut t);
    b.told(Answer::Time);
    b.runs(&mut t);
    // Ash goes on without an answer, and what it opened is another window.
    intent(&ash, link());
    b.runs(&mut t);
    waits(&mut b, &mut t, 4_000);
    let wire = Wire::Intent(neue_core::duel::net::duel_wire::Intent::new(2, vec![link()], true));
    ash.says(&LoungeWire::Table(lounge_wire::Table { wire }));
    b.runs(&mut t);
    waits(&mut b, &mut t, 4_000);
    assert_eq!(b.sent("\"answer\""), 1, "{:?}", b.said());
    waits(&mut b, &mut t, 1_100);
    assert_eq!(b.sent("\"answer\""), 2);
}

/// A phone goes from the Wi-Fi to its own line in the middle of a duel, and its browser says nothing of it: the page read *Online* over a
/// dead line until the seat was somebody else's. It finds out by itself, and is in its seat again before the host has freed it.
#[test]
fn a_line_that_died_without_a_word_is_found_out_and_another_opened() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    let looks = |b: &mut Browser, t: &mut Table| {
        pass(guest::LOOK);
        guest::looks(&mut b.hands.app);
        b.runs(t);
    };
    let beats = |b: &Browser| b.sent("\"beat\"");
    let opened = |b: &Browser| b.asked.iter().filter(|a| **a == Asks::Open).count();
    // While it lives it is asked now and then, and nobody sees anything of it.
    let (asked, was) = (beats(&b), opened(&b));
    for _ in 0..24 {
        looks(&mut b, &mut t);
    }
    assert!((8..=13).contains(&(beats(&b) - asked)), "{}", beats(&b) - asked);
    assert!(opened(&b) == was && !b.says("Reconnecting"), "{:?}", b.said());
    (b.says_nothing, b.hears_nothing) = (true, true);
    let mut after = 0;
    while !b.says("Reconnecting") {
        after += guest::LOOK;
        assert!(after <= 40_000, "{:?}", b.said());
        pass(guest::LOOK);
        guest::looks(&mut b.hands.app);
        b.hands.lay_out();
    }
    assert!(b.says("your seat is kept for you"), "{:?}", b.said());
    (b.says_nothing, b.hears_nothing) = (false, false);
    b.runs(&mut t);
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(b.duels().my_seat() == 1 && b.screen() == Screen::Table && !b.says("Reconnecting"), "{:?}", b.said());
}

/// Between two lines nothing answers for a while, and a browser says so only after minutes: what is asked for then is given up in time,
/// and asked for again. One that is slow is waited for: the silence of the line before it is no silence of its own.
#[test]
fn a_socket_that_never_opens_is_given_up_and_a_slow_one_is_waited_for() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    let looks = |b: &mut Browser| {
        pass(guest::LOOK);
        guest::looks(&mut b.hands.app);
        b.hands.lay_out();
    };
    let asked = |b: &Browser, what: &Asks| b.asked.iter().filter(|a| *a == what).count();
    for _ in 0..3 {
        looks(&mut b);
        b.runs(&mut t);
    }
    (b.says_nothing, b.hears_nothing) = (true, true);
    while !b.says("Reconnecting") {
        looks(&mut b);
    }
    // Nothing comes of the next one, and nobody says so.
    b.hangs = true;
    b.runs(&mut t);
    b.told(Answer::Time);
    b.runs(&mut t);
    let (opened, shut) = (asked(&b, &Asks::Open), asked(&b, &Asks::Shut));
    for _ in 0..6 {
        looks(&mut b);
        b.runs(&mut t);
    }
    assert_eq!(asked(&b, &Asks::Shut), shut + 1, "given up once within half a minute");
    b.told(Answer::Time);
    assert!(b.says("Reconnecting"), "{:?}", b.said());
    // The next one opens, and its first words take ten seconds.
    (b.hangs, b.says_nothing) = (false, false);
    b.runs(&mut t);
    assert_eq!(asked(&b, &Asks::Open), opened + 1);
    let shut = asked(&b, &Asks::Shut);
    for _ in 0..2 {
        looks(&mut b);
        b.runs(&mut t);
    }
    assert_eq!(asked(&b, &Asks::Shut), shut, "a slow one is waited for");
    // One that took fifteen seconds to open has as long again for its first word.
    b.hangs = true;
    b.told(Answer::Closed(0));
    b.runs(&mut t);
    b.told(Answer::Time);
    b.runs(&mut t);
    let shut = asked(&b, &Asks::Shut);
    for opens in [true, false] {
        for _ in 0..4 {
            looks(&mut b);
        }
        if opens {
            b.told(Answer::Opened);
        }
    }
    b.runs(&mut t);
    assert_eq!(asked(&b, &Asks::Shut), shut, "nor is one given up that opened late");
    b.hangs = false;
    b.hears_nothing = false;
    b.told(Answer::Closed(0));
    b.runs(&mut t);
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(b.duels().my_seat() == 1 && !b.says("Reconnecting"), "{:?}", b.said());
}

/// Several rooms, seats and decks each have the same word to press: whoever only hears it is told which it is of, and what each part of
/// the page is about is a heading to go by.
#[test]
fn what_is_pressed_in_the_lounge_says_what_it_is_of() {
    let (mut t, _door, mut b, _ash) = seated(DESK, 1);
    let named = |b: &Browser, what: What| -> Vec<String> {
        let page = b.hands.page.said();
        page.all().into_iter().filter(|said| said.what == what).map(|said| said.name.clone()).collect()
    };
    let (room, deck) = (b.client().room().unwrap().name.clone(), b.client().decks[0].name.clone());
    assert!(named(&b, What::Button).contains(&format!("Use, {deck}")), "{:?}", named(&b, What::Button));
    let heads = named(&b, What::Heading);
    assert!(
        ["When the other player moves", "Here"].iter().all(|head| heads.iter().any(|said| said == head)),
        "{heads:?}"
    );
    b.click("lounge:stand");
    b.runs(&mut t);
    assert!(named(&b, What::Button).contains(&"Sit, seat 2".to_string()), "{:?}", named(&b, What::Button));
    b.click("lounge:back");
    b.runs(&mut t);
    let going = named(&b, What::Button);
    assert!(going.iter().any(|said| *said == format!("Go in, {room}")), "{going:?}");
    b.click("guest:screen:1");
    for of in ["Edit", "Save as file", "Delete"] {
        assert!(named(&b, What::Button).contains(&format!("{of}, {deck}")), "{:?}", named(&b, What::Button));
    }
}

/// Whoever only hears the page is told what comes by itself: each step of the way in, who sits down, who is ready, what is said, a deck
/// kept and what was refused. What stood there as they came in is no news, nor is it said twice.
#[test]
fn what_comes_by_itself_in_the_lounge_is_said_once() {
    let (mut t, door, mut b, ash) = seated(DESK, 1);
    b.hands.app.listened = true;
    let news = |b: &mut Browser| -> Vec<String> {
        let said = b.hands.app.aloud.said().into_iter().map(|said| said.name).collect();
        // They stand a while, and are gone. What was said in one go is one of them (B1513).
        b.hands.wait(5_000);
        b.hands.wait(5_000);
        said
    };
    let _ = news(&mut b);
    let (room, deck) = (b.client().room().unwrap().name.clone(), b.client().decks[0].name.clone());
    b.cut(true);
    assert_eq!(news(&mut b), ["Reconnecting to the host's computer"]);
    b.click("lounge:stand");
    assert_eq!(
        news(&mut b),
        ["Not connected to the host's computer just now: nothing was sent. Press it again once it is back."]
    );
    b.told(Answer::Time);
    b.runs(&mut t);
    // Where no duel is on, a seat is free as soon as its line goes.
    assert_eq!(news(&mut b), ["You are in the Lounge Seat 2 is free"]);
    ash.says(&LoungeWire::Say(lounge_wire::Say { text: "Good luck".into() }));
    b.runs(&mut t);
    assert_eq!(news(&mut b), ["Ash: Good luck"]);
    b.click("lounge:sit:1");
    b.runs(&mut t);
    assert_eq!(news(&mut b), ["You have seat 2"]);
    ash.says(&LoungeWire::Stand);
    b.runs(&mut t);
    assert_eq!(news(&mut b), ["Seat 1 is free"]);
    ash.says(&LoungeWire::Sit(lounge_wire::Sit { seat: 0, room: None }));
    b.runs(&mut t);
    assert_eq!(news(&mut b), ["Ash has seat 1"]);
    b.click("lounge:ready:0");
    b.runs(&mut t);
    assert_eq!(news(&mut b), ["You are ready"]);
    // Their own words are not said back to them, nor what was said before they came.
    b.click("lounge:line");
    b.types("Thank you");
    b.click("lounge:say");
    b.click("lounge:back");
    b.runs(&mut t);
    assert_eq!(news(&mut b), ["You are in the lobby"]);
    b.click("lounge:go:0");
    b.runs(&mut t);
    assert_eq!(news(&mut b), [format!("You are in {room}")]);
    let text = self::deck(&b);
    b.told(Answer::File("Another.ydk".into(), text));
    b.runs(&mut t);
    assert_eq!(news(&mut b), ["Another is in your decks"]);
    b.click("guest:screen:1");
    let at = b.client().decks.iter().position(|d| d.name == deck).unwrap();
    b.click(&format!("decks:delete:{at}"));
    b.click(&format!("decks:delete:{at}"));
    b.runs(&mut t);
    assert_eq!(news(&mut b), [format!("{deck} is no longer in your decks")]);
    drop(door);
}

/// What is said of a line that went stands on paper of its own under the page's row, and cuts nothing of the words below it.
#[test]
fn the_words_of_a_lost_line_cover_no_others() {
    for shape in
        [DESK, (Form::Phone { tall: true }, (1082, 2202), 2.625), (Form::Phone { tall: true }, (984, 1722), 2.625)]
    {
        let (mut t, door) = opened();
        let mut b = come_in(&mut t, &door, shape);
        b.cut(true);
        let all = b.hands.page.readings();
        let at = |words: &str| {
            all.iter().find(|said| said.value.starts_with(words)).unwrap_or_else(|| panic!("{words}")).exact
        };
        let (lost, here, name) = (at("Reconnecting"), at("2 here"), at("Mira"));
        let paper = 4.0 * shape.2;
        assert!(name[3] <= lost[1] - paper && lost[3] + paper <= here[1], "{name:?} {lost:?} {here:?} at {}", shape.2);
    }
}

/// At the table the log says what is said in the room, and the page does not say it a second time.
#[test]
fn what_is_said_in_the_room_is_heard_once_at_the_table() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    b.hands.app.listened = true;
    b.hands.wait(5_000);
    ash.says(&LoungeWire::Say(lounge_wire::Say { text: "one moment".into() }));
    b.runs(&mut t);
    let said: Vec<String> = b.hands.app.aloud.said().into_iter().map(|said| said.name).collect();
    assert_eq!(said.iter().filter(|said| said.contains("one moment")).count(), 1, "{said:?}");
}

/// What goes to the room from the table, and is no move, is told as lost while the line is gone: a watcher's words, a question to Ai, and
/// leaving.
#[test]
fn what_the_table_sent_nowhere_is_told() {
    let asks = [
        (LoungeWire::Say(lounge_wire::Say { text: "well played".into() }), "\u{201c}well played\u{201d} was not said"),
        (
            LoungeWire::AskAi(lounge_wire::AskAi { text: "may I".into(), private: false }),
            "\u{201c}may I\u{201d} was not asked",
        ),
        (LoungeWire::Enter(Enter { room: None }), "you are still in the room"),
    ];
    for (wire, words) in asks {
        let (_t, _door, mut b, _ash) = dealt(DESK);
        b.cut(true);
        b.hands.app.with(|client: &mut Client, _| client.ask(wire));
        b.hands.dispatch(Input::Tick);
        b.hands.lay_out();
        assert!(b.says(words), "{:?}", b.said());
    }
}

/// The line went before the page knew who is there: it was left with a button alone, and nobody told that the line was back.
#[test]
fn a_page_that_was_never_told_who_it_is_goes_on_asking() {
    let (mut t, door) = opened();
    let mut b = Browser::open(&door, DESK.0, DESK.1, DESK.2, HashMap::new());
    assert_eq!(guest::asks(&mut b.hands.app), [Asks::Me]);
    b.told(Answer::Me(0));
    assert!(b.says("did not answer") && b.says("This page keeps trying"), "{:?}", b.said());
    let asks = guest::asks(&mut b.hands.app);
    assert!(matches!(asks[..], [Asks::Wait(_)]), "{asks:?}");
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(b.says("Type the passcode they gave you"), "{:?}", b.said());
    // It knocks no more, and another tab's coming in takes no field away.
    b.told(Answer::Elsewhere);
    assert!(b.says("Type the passcode they gave you"), "{:?}", b.said());
    // And with the passcode given: the cards come before anything is joined.
    b.types("made-up");
    b.click("guest:enter");
    b.told(Answer::Me(502));
    let _ = guest::asks(&mut b.hands.app);
    b.let_in = true;
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(b.says("Your name here"), "{:?}", b.said());
    assert!(b.hands.app.builder.cards.size() > 0);
}

/// A tab left behind that still tried took the Lounge from the one a friend had opened meanwhile, once the line was back: the host
/// keeps whichever came last.
#[test]
fn a_tab_that_still_tries_stops_once_another_of_the_same_browser_is_in() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    // One that is in hears it from the host, and not from here.
    b.told(Answer::Elsewhere);
    assert_eq!(b.screen(), Screen::Table);
    assert!(!b.says("You joined from another window"), "{:?}", b.said());
    b.cut(true);
    assert!(b.says("Reconnecting"), "{:?}", b.said());
    let opened = |b: &Browser| b.asked.iter().filter(|a| **a == Asks::Open).count();
    let was = opened(&b);
    b.told(Answer::Elsewhere);
    b.told(Answer::Time);
    b.runs(&mut t);
    assert_eq!(opened(&b), was, "it tries no more");
    assert!(b.says("You joined from another window") && b.says("Join again"), "{:?}", b.said());
    b.click("guest:again");
    b.runs(&mut t);
    assert!(b.duels().my_seat() == 1 && !b.says("Join again"), "{:?}", b.said());
}

/// Whoever joins over a line that dies in that very moment is told so in half a minute, and the page goes on by itself.
#[test]
fn joining_over_a_line_that_died_is_no_wait_without_an_end() {
    let (mut t, door) = opened();
    let kept = come_in(&mut t, &door, DESK).kept;
    let mut b = Browser::open(&door, DESK.0, DESK.1, DESK.2, kept);
    b.hangs = true;
    b.runs(&mut t);
    assert!(b.says("Joining the Lounge"), "{:?}", b.said());
    for _ in 0..6 {
        pass(guest::LOOK);
        guest::looks(&mut b.hands.app);
        b.runs(&mut t);
    }
    assert!(b.says("This page keeps trying"), "{:?}", b.said());
    b.hangs = false;
    b.told(Answer::Time);
    b.runs(&mut t);
    assert_eq!((b.screen(), b.client().member().is_some()), (Screen::Lobby, true), "{:?}", b.said());
}

/// A phone's tab left alone for five minutes: nothing in it ran meanwhile, so it only finds out once it is looked at.
#[test]
fn a_page_away_for_longer_than_a_seat_is_kept_says_that_it_is_free() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    let told = |b: &Browser| b.says("away longer than a seat is kept");
    // Back in time: at the seat, and nothing is said.
    b.cut(true);
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(b.duels().my_seat() == 1 && !told(&b), "{:?}", b.said());
    // The host goes by the wall's clock, so what it says when the seat is no longer theirs is said for it here.
    let me = b.client().me.clone().unwrap();
    let (lounge, token) = (b.client().lounge.clone(), b.kept[TOKEN].clone());
    let room = lounge.rooms[0].id.clone();
    let heard = |b: &mut Browser, wire: LoungeWire| b.told(Answer::Heard(lounge_wire::encode(&wire).unwrap()));
    // Away for so long, and then told of the Lounge as `now` has it, with a seat or none.
    let comes_back = |b: &mut Browser, (ago, passes): (i64, i64), now: &Lounge, seat: Option<i32>| {
        b.told(Answer::Closed(ago));
        // Nor is a seat said to be kept that a sleep outlasted.
        assert!(b.says("Reconnecting") && (ago < 180_000 || !b.says("your seat is kept")), "{ago}: {:?}", b.said());
        pass(passes);
        heard(b, LoungeWire::Welcome(Welcome { you: me.clone(), token: token.clone(), proto: lounge_wire::PROTO }));
        heard(b, LoungeWire::State(State { lounge: now.clone() }));
        let room = now.room(Some(&room)).map(|room| room.id.clone());
        heard(b, LoungeWire::Seated(Seated { room, seat, public_only: false }));
        let said = told(b);
        b.hands.wait(13_000);
        b.hands.lay_out();
        assert!(!told(b), "said once: {:?}", b.said());
        // Seated again, for the next.
        heard(b, LoungeWire::State(State { lounge: lounge.clone() }));
        heard(
            b,
            LoungeWire::Seated(Seated { room: Some(lounge.rooms[0].id.clone()), seat: Some(1), public_only: false }),
        );
        said
    };
    let mut free = lounge.clone();
    free.rooms[0].seats[1] = rooms::Seat::default();
    assert!(comes_back(&mut b, (0, 180_000), &free, None));
    // A phone that slept hears of it as it wakes, and says when it last ran.
    assert!(comes_back(&mut b, (300_000, 100), &free, None));
    // Two seconds are no three minutes, however the seat was lost; nor is a seat that is still theirs.
    assert!(!comes_back(&mut b, (0, 2_000), &free, None));
    assert!(!comes_back(&mut b, (0, 200_000), &lounge, Some(1)));
    // The room closed, or the Lounge opened anew: there is no seat to sit down at.
    let gone = Lounge { rooms: Vec::new(), ..lounge.clone() };
    assert!(!comes_back(&mut b, (0, 200_000), &gone, None));
    // Where no duel is on a seat is free at once, and nobody was told that it waits.
    let mut idle = lounge.clone();
    idle.rooms[0].playing = false;
    heard(&mut b, LoungeWire::State(State { lounge: idle.clone() }));
    idle.rooms[0].seats[1] = rooms::Seat::default();
    assert!(!comes_back(&mut b, (0, 200_000), &idle, None));
    // Between two games of a match nothing is played, and a seat waits all the same.
    let score = MatchScore {
        best_of: 3,
        wins: vec![1, 0],
        games: 1,
        siding: true,
        sided: vec![false, false],
        chooser: Some(1),
        first: None,
    };
    let siding = rooms::Room { playing: false, score: Some(score), ..lounge.rooms[0].clone() };
    let mut between = Lounge { rooms: vec![siding], ..lounge.clone() };
    heard(&mut b, LoungeWire::State(State { lounge: between.clone() }));
    between.rooms[0].seats[1] = rooms::Seat::default();
    assert!(comes_back(&mut b, (0, 200_000), &between, None));
    // Who only watched had no seat, however long they were away.
    heard(&mut b, LoungeWire::State(State { lounge: free.clone() }));
    assert!(!comes_back(&mut b, (0, 200_000), &free, None));
}

/// Its line went first, and it was put to sleep while it tried: ten minutes later it had tried for ten minutes, and gave up at once.
#[test]
fn a_phone_that_slept_while_it_tried_tries_as_long_as_any() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    b.cut(true);
    pass(600_000);
    b.told(Answer::Closed(600_000));
    assert!(!b.says("Join again"), "{:?}", b.said());
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(b.socket.is_some() && !b.says("Join again"), "{:?}", b.said());
}

/// The app was opened anew, or kai changed the passcode: the page knocked for three minutes and then said that the connection closed.
#[test]
fn a_page_whose_passcode_is_no_longer_known_asks_for_it_at_once() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    b.cut(true);
    // Refused while the door knows it after all: a line like any other, tried again.
    b.told(Answer::NotLetIn);
    b.runs(&mut t);
    assert!(b.says("Table") && !b.says("asks for the passcode again"), "{:?}", b.said());
    let opened = |b: &Browser| b.asked.iter().filter(|ask| **ask == Asks::Open).count();
    b.cut(true);
    b.let_in = false;
    b.told(Answer::NotLetIn);
    let before = opened(&b);
    b.runs(&mut t);
    assert!(b.says("asks for the passcode again") && !b.says("Join again"), "{:?}", b.said());
    b.told(Answer::Time);
    b.runs(&mut t);
    assert_eq!(opened(&b), before, "it knocks no more");
    b.types("made-up");
    b.click("guest:enter");
    b.runs(&mut t);
    assert!(b.duels().my_seat() == 1 && !b.says("Your name here"), "{:?}", b.said());
}

#[test]
fn a_browser_that_was_here_before_needs_no_name() {
    let (mut t, door) = opened();
    let b = come_in(&mut t, &door, DESK);
    let kept = b.kept.clone();
    assert_eq!(kept[NICK], "Mira");
    drop(b);
    let mut again = Browser::open(&door, DESK.0, DESK.1, DESK.2, kept);
    again.runs(&mut t);
    assert_eq!(again.client().member().unwrap().nick, "Mira");
    // A token nobody knows any more, and no name beside it: a name is asked for, and another token given for it.
    let kept = HashMap::from([(TOKEN, "f".repeat(32))]);
    let mut stranger = Browser::open(&door, DESK.0, DESK.1, DESK.2, kept);
    stranger.runs(&mut t);
    assert!(stranger.says("Your name here") && stranger.kept[TOKEN] == "f".repeat(32), "{:?}", stranger.said());
    // Its field is the window's own: what is chosen in it is typed over.
    stranger.types("Nobody");
    stranger.hands.dispatch(Input::Key("a", true, false, false));
    stranger.types("Lee");
    stranger.click("guest:join");
    stranger.runs(&mut t);
    assert_eq!(stranger.client().member().unwrap().nick, "Lee");
    assert_ne!(stranger.kept[TOKEN], "f".repeat(32));
}

/// Away until no place is held, and the name taken meanwhile: another name, and the same decks.
#[test]
fn a_refused_name_keeps_the_way_back_to_ones_decks() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    let text = deck(&b);
    b.told(Answer::File("Mine.ydk".into(), text));
    b.runs(&mut t);
    let theirs = b.client().decks.clone();
    assert_eq!(theirs.len(), 1);
    let (me, kept) = (b.client().me.clone(), b.kept[TOKEN].clone());
    b.cut(true);
    // The Lounge is closed and opened again while they are away, and another comes in under the name.
    let app = &mut t.window.hands.app;
    app.with(|center: &mut Center, app| center.close(app));
    app.with(|center: &mut Center, app| center.open(app));
    let other = Friend::at(&door, 77, "Mira");
    t.window.hands.dispatch(Input::Tick);
    assert!(other.told().0.iter().any(|w| matches!(w, LoungeWire::Welcome(_))));
    b.told(Answer::Time);
    b.runs(&mut t);
    // A name is asked for, with nothing said of a seat kept.
    assert!(b.says("Your name here") && !b.says("your seat is kept"), "{:?}", b.said());
    assert_eq!(b.kept[TOKEN], kept);
    b.click("guest:nick");
    b.types("2");
    b.enters();
    b.runs(&mut t);
    assert_eq!((b.client().member().unwrap().nick.as_str(), &b.client().me), ("Mira2", &me));
    assert_eq!(b.client().decks, theirs);
}

#[test]
fn another_passcode_since_is_asked_for_when_joining_again() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    b.reaches = false;
    b.let_in = false;
    b.cut(true);
    for _ in 0..40 {
        b.runs(&mut t);
        if b.says("Join again") {
            break;
        }
        b.told(Answer::Time);
    }
    b.click("guest:again");
    b.runs(&mut t);
    assert!(b.has("guest:code"), "{:?}", b.said());
    b.reaches = true;
    b.click("guest:code");
    b.types("made-up");
    b.enters();
    b.runs(&mut t);
    assert_eq!(b.client().member().map(|m| m.nick.as_str()), Some("Mira"), "with no name asked: {:?}", b.said());
    // A computer that says nothing has not asked for a passcode.
    b.told(Answer::Me(0));
    assert!(b.says("The host's computer did not answer") && b.has("guest:again"), "{:?}", b.said());
}

/// What was changed in a deck is lost by no answer and by no silence.
#[test]
fn a_deck_stays_open_until_it_is_kept() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    b.click("guest:screen:1");
    let folder = t.window.hands.app.folder.clone().unwrap().file_path("lounge/decks").unwrap();
    let mine = folder.join(b.client().me.clone().unwrap());
    b.click("decks:new");
    let name = b.hands.app.builder.cards.by_id(neue_core::model::card::CardId(monsters(&b)[0])).unwrap().name.clone();
    b.click("decks:find");
    b.types(&name);
    b.click("decks:take:0");
    // It cannot be written: that is said, over the deck as it stands.
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(&mine, "in the way").unwrap();
    b.click("decks:save");
    b.runs(&mut t);
    assert!(b.has("decks:card:0:0") && b.says("The deck could not be kept"), "{:?}", b.said());
    std::fs::remove_file(&mine).unwrap();
    // The connection goes: nothing is sent into nowhere, and nothing is let go of.
    b.reaches = false;
    b.cut(true);
    b.runs(&mut t);
    b.click("decks:save");
    b.runs(&mut t);
    assert!(b.has("decks:card:0:0"), "{:?}", b.said());
    b.told(Answer::File("Another.ydk".into(), "#main\n1\n".into()));
    assert!(b.says("bring Another again"), "{:?}", b.said());
    b.reaches = true;
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(b.client().decks.is_empty() && b.has("decks:card:0:0"));
    // Sent, and changed before the answer came: kept as it was sent, and still open, as that deck.
    b.click("decks:save");
    b.click("decks:take:0");
    b.runs(&mut t);
    assert!(b.has("decks:card:0:1") && b.client().decks.len() == 1, "{:?}", b.said());
    b.click("decks:save");
    b.runs(&mut t);
    assert!(!b.has("decks:card:0:0") && b.has("decks:edit:0"), "{:?}", b.said());
    assert_eq!((b.client().decks.len(), b.client().decks[0].main), (1, 2));
}

#[test]
fn a_deck_is_built_checked_and_kept() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    b.click("guest:screen:1");
    assert!(b.says("No decks yet."), "{:?}", b.said());
    b.click("decks:new");
    assert!(b.says("Main deck"), "{:?}", b.said());
    let name = b.hands.app.builder.cards.by_id(neue_core::model::card::CardId(monsters(&b)[0])).unwrap().name.clone();
    b.click("decks:find");
    b.types(&name);
    for _ in 0..4 {
        b.click("decks:take:0");
    }
    assert!(b.has("decks:card:0:2") && !b.has("decks:card:0:3"), "three copies and no more");
    b.press("decks:card:0:0", Button::Secondary);
    assert!(b.has("decks:card:2:0") && !b.has("decks:card:0:2"), "a right-click puts one to the side");
    b.click("decks:card:2:0");
    assert!(!b.has("decks:card:2:0"));
    b.click("decks:to:1");
    b.click("decks:take:0");
    assert!(b.has("decks:card:2:0") && !b.has("decks:card:0:2"), "added where it says");
    b.click("decks:card:2:0");
    // It is checked once it stands still, by the host's rules.
    let sent = |b: &Browser| b.asked.iter().filter(|a| matches!(a, Asks::Send(s) if s.contains("check"))).count();
    b.runs(&mut t);
    let before = sent(&b);
    b.hands.wait(1_000);
    b.runs(&mut t);
    assert_eq!(sent(&b), before + 1);
    assert!(b.says("Not legal in"), "{:?}", b.said());
    b.click("decks:save");
    b.runs(&mut t);
    assert!(b.says("New deck") && b.says("2 \u{b7} 0 \u{b7} 0"), "{:?}", b.said());
    // Opened again it is the same deck; saved as a file it is a deck's file; deleted it is gone.
    b.click("decks:edit:0");
    b.runs(&mut t);
    assert!(b.has("decks:card:0:1") && !b.has("decks:card:0:2"), "{:?}", b.said());
    b.click("decks:cancel");
    b.click("decks:file:0");
    b.runs(&mut t);
    let file = b.asked.iter().find_map(|a| if let Asks::Save { name, text } = a { Some((name, text)) } else { None });
    let (named, text) = file.expect("a file");
    assert!(named == "New deck.ydk" && text.contains("#main"), "{named} {text}");
    // A code pasted is a deck of its own; the wrong words are not.
    b.click("decks:code");
    b.types("nonsense");
    b.enters();
    b.runs(&mut t);
    assert_eq!(b.client().decks.len(), 1);
    // Kept nowhere else: one press asks, and anything else pressed is a no (B961).
    b.click("decks:delete:0");
    b.runs(&mut t);
    assert!(b.says("Delete it?") && b.client().decks.len() == 1, "{:?}", b.said());
    b.click("decks:code");
    assert!(!b.says("Delete it?"));
    b.click("decks:delete:0");
    b.click("guest:screen:0");
    b.click("guest:screen:1");
    b.click("decks:delete:0");
    b.runs(&mut t);
    assert_eq!(b.client().decks.len(), 1);
    b.click("decks:delete:0");
    b.runs(&mut t);
    assert!(b.says("No decks yet."), "{:?}", b.said());
}

#[test]
fn a_watcher_chooses_whose_hands_and_it_is_kept() {
    let (mut t, door, mut b, ash) = dealt(DESK);
    let mut w = come_in_as(&mut t, &door, "Kim");
    w.click("lounge:go:0");
    w.runs(&mut t);
    // What the players ask each other is nothing to a watcher.
    roll(&mut t, &mut b, &ash);
    b.hands.dispatch(Input::Key("d", false, false, false));
    b.hands.dispatch(Input::Key("z", true, false, false));
    b.runs(&mut t);
    assert_eq!(ash.update().take_back_from, Some(1), "it was asked");
    w.runs(&mut t);
    assert!(!w.says("asks to take back"), "{:?}", w.said());
    assert!(w.duels().watching() && w.screen() == Screen::Table, "{:?}", w.said());
    assert!(w.has("guest:sight:0") && !w.has("guest:concede"), "{:?}", w.said());
    w.click("guest:sight:2");
    w.runs(&mut t);
    assert_eq!(w.duels().watch_sight(), 2);
    assert!(w.kept.contains_key(guest::SIGHT));
}

fn come_in_as(t: &mut Table, door: &Door, nick: &str) -> Browser {
    come_in_on(t, door, nick, DESK)
}

fn come_in_on(t: &mut Table, door: &Door, nick: &str, (form, size, density): (Form, (i32, i32), f32)) -> Browser {
    let mut b = Browser::open(door, form, size, density, HashMap::new());
    b.let_in = true;
    b.told(Answer::Me(204));
    b.runs(t);
    b.types(nick);
    b.enters();
    b.runs(t);
    b
}

#[test]
fn a_phone_has_the_table_and_its_log() {
    let shape = (Form::Phone { tall: true }, (1080, 2400), 2.625);
    let (mut t, _door, mut b, ash) = dealt(shape);
    roll(&mut t, &mut b, &ash);
    assert!(b.has("guest:log") && b.has("guest:concede") && b.has("guest:screen:0"), "{:?}", b.said());
    assert!(!b.has("duel:net:leave"), "the page has a way out of its own");
    // What the other player asks has a row of its own, and is answered there.
    let drawn = |b: &Browser| b.duels().state().unwrap().seats[0].hand.len();
    let was = drawn(&b);
    intent(&ash, DuelAction::Draw(neue_core::duel::action::Draw { seat: 0, n: 1 }));
    let ask = Wire::TakeBack(neue_core::duel::net::duel_wire::TakeBack::new(true, false));
    ash.says(&LoungeWire::Table(lounge_wire::Table { wire: ask }));
    b.runs(&mut t);
    assert!(drawn(&b) == was + 1 && b.says("Ash asks to take back their last move"), "{:?}", b.said());
    b.click("duel:net:allow");
    b.runs(&mut t);
    assert_eq!(drawn(&b), was);
    b.click("guest:concede");
    b.click("guest:log");
    assert!(b.duels().drawer.is_some() && !b.says("Concede the duel?"));
    // The table has the room under both rows and no more.
    assert!(b.has("duel:drawer:close"));
    let lowest = b.hands.page.presses().into_iter().map(|(_, r)| r[3]).fold(0.0, f32::max);
    assert!(lowest <= 2400.5, "{lowest}");
    b.click("guest:screen:0");
    assert!(b.screen() == Screen::Lobby && !b.has("duel:drawer:close"), "the log is over the table alone");
    b.click("guest:screen:2");
    assert!(b.duels().shown().is_some());
}

#[test]
fn a_take_back_is_the_others_to_answer_and_what_waits_is_said_once() {
    let (mut t, door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    b.hands.app.update_settings(|s| s.duel.windows = "full".into());
    for _ in 0..3 {
        b.hands.dispatch(Input::Tick);
        b.runs(&mut t);
    }
    let told =
        b.asked.iter().filter(|a| matches!(a, Asks::Send(text) if text.contains("indows") && text.contains("full")));
    assert_eq!(told.count(), 1, "the room is told once");
    // This browser keeps it, and is asked to once.
    let keeps = b.asked.iter().filter(|a| matches!(a, Asks::Keep(guest::PREFS, Some(_)))).count();
    assert!(keeps == 1 && b.kept[guest::PREFS].contains("full"), "{keeps}");
    let again = Browser::open(&door, DESK.0, DESK.1, DESK.2, b.kept.clone());
    assert_eq!(again.hands.app.settings().duel.windows, "full");
    b.hands.dispatch(Input::Key("d", false, false, false));
    b.runs(&mut t);
    let drawn = b.duels().state().unwrap().seats[1].hand.len();
    b.hands.dispatch(Input::Key("z", true, false, false));
    b.runs(&mut t);
    assert!(!b.says("asks to take back"), "the one who asked is not asked: {:?}", b.said());
    let yes = Wire::TakeBack(neue_core::duel::net::duel_wire::TakeBack::new(false, true));
    ash.says(&LoungeWire::Table(lounge_wire::Table { wire: yes }));
    b.runs(&mut t);
    assert_eq!(b.duels().state().unwrap().seats[1].hand.len(), drawn - 1);
}

#[test]
fn a_match_is_sided_from_the_lobby_and_the_next_game_begins() {
    let (mut t, door, mut b, ash) = seated(DESK, 3);
    b.click("lounge:ready:0");
    b.runs(&mut t);
    roll(&mut t, &mut b, &ash);
    b.click("guest:screen:0");
    assert!(b.says("End the match") && !b.says("End the duel"), "{:?}", b.said());
    b.click("guest:screen:2");
    b.click("guest:concede");
    b.click("guest:concede");
    b.runs(&mut t);
    // The host's own clock lets the end stand a while.
    let begun = std::time::Instant::now();
    while !b.says("Side for game 2") {
        assert!(begun.elapsed().as_secs() < 40, "{:?}", b.said());
        std::thread::sleep(std::time::Duration::from_millis(200));
        b.runs(&mut t);
    }
    assert_eq!(b.screen(), Screen::Lobby);
    assert!(b.says("Click a card in the Main or Extra Deck"), "{:?}", b.said());
    // A finger does not click (B1147).
    let form = std::mem::replace(&mut b.hands.app.builder.form, Form::Phone { tall: true });
    b.hands.lay_out();
    assert!(b.says("Tap a card in the Main or Extra Deck") && !b.says("Click a card"), "{:?}", b.said());
    b.hands.app.builder.form = form;
    b.hands.lay_out();
    assert!(b.says("You lost the last game: you choose") && b.says("End the match"), "{:?}", b.said());
    // One of the others sided: this one still has theirs to side.
    let siding = |w| if let LoungeWire::Siding(s) = w { Some(s) } else { None };
    let theirs = ash.told().0.into_iter().find_map(siding).unwrap();
    assert!(!theirs.choose);
    let (main, extra, side) = (theirs.main, theirs.extra, theirs.side);
    ash.says(&LoungeWire::Side(Side { main, extra, side, first: None }));
    b.runs(&mut t);
    assert!(b.says("Side for game 2") && b.says("Ready for game 2"), "{:?}", b.said());
    // Somebody who watches is told of both, and is given nothing to side.
    let mut w = come_in_as(&mut t, &door, "Kim");
    w.click("lounge:go:0");
    w.runs(&mut t);
    assert!(w.says("Siding for game 2. Ash is ready, Mira is siding.") && !w.has("lounge:side:done"), "{:?}", w.said());
    // As it came there is nothing to undo; a card goes out, and another comes in for it.
    let piles = |b: &Browser| [0, 1, 2].map(|p| (0..60).filter(|at| b.has(&format!("lounge:pile:{p}:{at}"))).count());
    assert!(b.says("No changes") && b.off("lounge:side:undo") && !b.off("lounge:side:done"), "{:?}", b.said());
    assert!(piles(&b) == [40, 0, 2] && !b.says("Extra deck"), "{:?} {:?}", piles(&b), b.said());
    b.click("lounge:pile:0:0");
    assert!(piles(&b) == [39, 0, 3] && b.says("1 out") && !b.off("lounge:side:undo"), "{:?}", b.said());
    assert!(b.off("lounge:side:done") && b.says("Side card for card"), "{:?}", b.said());
    b.click("lounge:pile:2:1");
    assert!(piles(&b) == [40, 0, 2] && b.says("1 out \u{b7} 1 in") && !b.off("lounge:side:done"), "{:?}", b.said());
    b.click("lounge:side:undo");
    assert!(b.says("No changes") && b.off("lounge:side:undo"), "{:?}", b.said());
    // Who goes first is the loser's to say, and what they say is what is played.
    b.click("lounge:first:1");
    b.click("lounge:side:done");
    b.runs(&mut t);
    assert!(!b.says("Side for game 2"), "sided, there is nothing left to side: {:?}", b.said());
    let state = b.duels().state().unwrap();
    assert_eq!((b.screen(), b.duels().my_seat(), state.active), (Screen::Table, 1, 0), "Ash goes first");
}

#[test]
fn what_stands_in_a_room_is_what_its_reader_may_do() {
    let (mut t, door, mut b, ash) = seated(DESK, 1);
    let mut w = come_in_as(&mut t, &door, "Kim");
    w.click("lounge:go:0");
    w.runs(&mut t);
    b.runs(&mut t);
    // Only the host sends anyone away.
    for page in [&b, &w] {
        assert!(!page.says("Send away"), "{:?}", page.said());
    }
    assert!(b.has("lounge:stand") && !b.says("Ask to swap seats") && !w.has("lounge:stand"));
    // Nor is the match anybody's to set but the one's who made the room, and the host's.
    for page in [&b, &w] {
        assert!(
            !page.has("lounge:best:0") && !page.has("lounge:public:0") && page.says("One game"),
            "{:?}",
            page.said()
        );
        assert!(!page.has("lounge:end"), "there is nothing to end yet");
        // Who sits and who looks on are told apart.
        assert!(
            page.says("at Locals") && page.says("watching Locals") && page.says("Watching: Kim"),
            "{:?}",
            page.said()
        );
    }
    // Which of the decks is chosen, and which cannot be.
    b.told(Answer::File("Empty.ydk".into(), "#main\n#extra\n!side\n13\n".into()));
    b.runs(&mut t);
    assert!(b.says("Use") && !b.said().iter().any(|s| s == "Ready"), "{:?}", b.said());
    let at = |b: &Browser, empty: bool| b.client().decks.iter().position(|d| (d.main == 0) == empty).unwrap();
    b.click(&format!("lounge:ready:{}", at(&b, true)));
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Lobby, "an empty deck is not taken");
    b.click(&format!("lounge:ready:{}", at(&b, false)));
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Table);
    b.click("guest:screen:0");
    b.runs(&mut t);
    assert!(b.says("To the table") && !b.says("Watch the duel"), "{:?}", b.said());
    w.runs(&mut t);
    w.click("guest:screen:0");
    w.runs(&mut t);
    assert!(w.says("Watch the duel") && !w.says("To the table") && !w.says("End the duel"), "{:?}", w.said());
    assert!(!b.has("lounge:stand"), "nobody stands up in a duel");
    // The seats are swapped by asking and by the other's answer.
    b.click("lounge:swap");
    b.runs(&mut t);
    assert!(b.says("Asked Ash to swap seats"), "{:?}", b.said());
    assert!(!w.says("to swap seats"), "a watcher is not asked");
    ash.says(&LoungeWire::Swap(lounge_wire::Swap { yes: Some(false) }));
    b.runs(&mut t);
    assert!(!b.says("Asked Ash") && b.duels().my_seat() == 1, "{:?}", b.said());
    for (answer, seat) in [("lounge:swap:no", 1), ("lounge:swap:yes", 0)] {
        ash.says(&LoungeWire::Swap(lounge_wire::Swap { yes: None }));
        b.runs(&mut t);
        assert!(b.says("Ash asks to swap seats"), "{:?}", b.said());
        b.click(answer);
        b.runs(&mut t);
        assert!(!b.says("Ash asks to swap") && b.duels().my_seat() == seat, "{answer}: {:?}", b.said());
    }
    // Ash's connection goes: their seat is said to wait for them.
    ash.house.gone(ash.id);
    b.runs(&mut t);
    assert!(b.says("Away: the seat waits for them"), "{:?}", b.said());
    assert!(b.says("End the duel") && !b.says("End the match"), "{:?}", b.said());
    b.click("lounge:end");
    b.runs(&mut t);
    assert!(b.has("lounge:stand") && !b.says("To the table"), "{:?}", b.said());
}

#[test]
fn a_deck_that_is_still_being_changed_is_not_checked() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    b.click("guest:screen:1");
    b.click("decks:new");
    b.runs(&mut t);
    let name = b.hands.app.builder.cards.by_id(neue_core::model::card::CardId(monsters(&b)[0])).unwrap().name.clone();
    b.click("decks:find");
    b.types(&name);
    b.runs(&mut t);
    b.hands.wait(1_000);
    b.runs(&mut t);
    let sent = |b: &Browser| b.asked.iter().filter(|a| matches!(a, Asks::Send(s) if s.contains("check"))).count();
    let before = sent(&b);
    b.click("decks:take:0");
    // The hand rests for a second after a click: this is the moment of it.
    b.hands.clock -= 1_000;
    b.runs(&mut t);
    assert_eq!(sent(&b), before, "it has only just changed");
    assert!(b.hands.shell.wakes(&b.hands.app, b.hands.clock).is_some(), "and is to be looked at again");
    b.hands.wait(1_000);
    b.runs(&mut t);
    assert_eq!(sent(&b), before + 1);
    b.hands.wait(5_000);
    b.runs(&mut t);
    assert_eq!(sent(&b), before + 1, "once, while it stands");
}

#[test]
fn a_page_the_host_let_go_of_leaves_the_table_and_says_why() {
    let (mut t, door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    let ask = Wire::TakeBack(neue_core::duel::net::duel_wire::TakeBack::new(true, false));
    intent(&ash, DuelAction::Draw(neue_core::duel::action::Draw { seat: 0, n: 1 }));
    ash.says(&LoungeWire::Table(lounge_wire::Table { wire: ask }));
    b.runs(&mut t);
    assert!(b.says("asks to take back"), "{:?}", b.said());
    drop(door);
    t.click("loungedesk:close");
    b.runs(&mut t);
    assert!(b.says("kai closed the Lounge") && !b.says("asks to take back"), "{:?}", b.said());
    assert!(!b.duels().in_room() && b.waits.is_empty(), "and comes back by itself no more");
    b.click("guest:again");
    assert!(!guest::asks(&mut b.hands.app).contains(&Asks::Reload), "a closed door has no page to give");
}

/// A phone's keyboard stands over the page: what is written in is never under it, upright or on its side.
#[test]
fn a_field_stands_over_the_soft_keyboard() {
    let (mut t, door) = opened();
    for (tall, size, ime) in [(true, (1031, 1730), 882), (false, (1927, 900), 525)] {
        let mut b = Browser::open(&door, Form::Phone { tall }, size, 2.625, HashMap::new());
        b.runs(&mut t);
        b.hands.app.ime = ime;
        b.hands.lay_out();
        let field = b.hands.page.press_at("guest:code").expect("the passcode");
        assert!(field[1] >= 0.0 && field[3] <= (size.1 - ime) as f32, "{field:?} of {size:?} under {ime}");
    }
}

/// On its side a phone has one rail beside the table, with the log a tab of it.
#[test]
fn a_phone_on_its_side_has_the_roll_beside_the_rail_and_no_button_that_does_nothing() {
    let (_t, _door, mut b, _ash) = dealt(DESK);
    let hands = &mut b.hands;
    hands.app.builder.form = Form::Phone { tall: false };
    hands.kit = Kit::new(Fonts::new().unwrap(), *tokens().colors(Look::Light, false), 2.625);
    hands.size = (1927, 900);
    hands.lay_out();
    b.hands.dispatch(Input::Tick);
    b.hands.lay_out();
    let panel = b.hands.page.whole("duel:opening").expect("the roll");
    let rail = b
        .duels()
        .layout
        .borrow()
        .as_ref()
        .and_then(|l| l.inspector.as_ref().map(neue_core::layout::slot::Slot::right))
        .expect("a rail");
    assert!(panel[0] >= rail * 2.625, "{panel:?} is over the rail, which ends at {}", rail * 2.625);
    assert!(b.has("duel:tab:1") && !b.has("guest:log"), "{:?}", b.said());
}

/// The app updated behind a page left open: the door's own words, and one press gets the page that goes with it.
#[test]
fn a_page_of_another_version_is_fetched_anew_by_joining_again() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    let hi = lounge_wire::encode(&LoungeWire::Hi(Hi { nick: "Mira".into(), token: None, proto: 1 })).unwrap();
    let Some((id, _)) = &b.socket else { panic!("no socket") };
    door.house().heard(*id, &hi);
    b.runs(&mut t);
    assert!(b.says("another version of the Lounge") && b.says("Join again"), "{:?}", b.said());
    b.click("guest:again");
    assert_eq!(guest::asks(&mut b.hands.app), [Asks::Reload]);
}

#[test]
fn an_empty_token_kept_is_none() {
    let (mut t, door) = opened();
    let kept = HashMap::from([(TOKEN, String::new()), (NICK, "Lee".to_string())]);
    let mut b = Browser::open(&door, DESK.0, DESK.1, DESK.2, kept);
    b.runs(&mut t);
    assert!(b.says("Your name here") && b.client().member().is_none(), "{:?}", b.said());
    b.enters();
    b.runs(&mut t);
    assert_eq!(b.client().member().map(|m| m.nick.as_str()), Some("Lee"));
    assert!(!b.kept[TOKEN].is_empty());
}

/// Nothing on a friend's page offers what is the app's own: not a press over the log, and not a key.
#[test]
fn a_friend_is_offered_none_of_the_apps_own_dialogs() {
    let (mut t, door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    let mut w = come_in_as(&mut t, &door, "Kim");
    w.click("lounge:go:0");
    w.runs(&mut t);
    for page in [&mut b, &mut w] {
        assert!(page.says("Log") && !page.has("duel:combos"), "{:?}", page.said());
        let was = page.said();
        page.hands.dispatch(Input::Key("n", true, true, false));
        page.hands.dispatch(Input::Key("s", false, false, true));
        page.hands.lay_out();
        assert!(!page.hands.app.dialog_open() && page.hands.app.notes.said().is_none(), "{:?}", page.said());
        assert_eq!(page.said(), was);
    }
}

/// What is said in a room is that room's, and a code is taken only when it is one and can be sent.
#[test]
fn a_line_is_heard_where_it_was_said_and_a_code_is_taken_when_it_is_one() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    let line = |room: Option<&str>, text: &str| {
        let said = Said { from: "x".into(), nick: "Lee".into(), text: text.into(), room: room.map(Into::into), at: 1 };
        Answer::Heard(lounge_wire::encode(&LoungeWire::Said(said)).unwrap())
    };
    b.told(line(Some("elsewhere"), "for the others"));
    b.told(line(None, "for the lobby"));
    assert!(b.says("for the lobby") && !b.says("for the others"), "{:?}", b.said());

    b.click("guest:screen:1");
    b.click("decks:code");
    b.types("not a code");
    assert!(b.off("decks:add"));
    b.enters();
    b.runs(&mut t);
    assert!(b.sent("not a code") == 0 && b.client().decks.is_empty(), "{:?}", b.said());
    assert!(b.says("Paste a deck's ydke code, or its list of cards"), "Enter says what is wanted: {:?}", b.said());
    assert!(b.hands.shell.field(&b.hands.app).is_some(), "and the field keeps the keys");
    for _ in 0..10 {
        b.hands.dispatch(Input::Key("backspace", false, false, false));
    }
    let id = neue_core::model::card::CardId(monsters(&b)[0]);
    let deck = neue_core::model::deck::Deck { main: vec![id], extra: vec![], side: vec![] };
    let code = neue_core::ydk::deck_exports::ydke_encode(&deck);
    // As it is often copied, with a space before it.
    b.types(&format!(" {code}"));
    assert!(!b.off("decks:add"));
    // Away, it waits in its field.
    b.reaches = false;
    b.cut(true);
    b.runs(&mut t);
    assert!(b.off("decks:add"), "{:?}", b.said());
    b.click("decks:add");
    b.click("decks:code");
    b.enters();
    b.runs(&mut t);
    assert!(
        b.says("ydke://") && b.says("Not connected to the host's computer"),
        "it stays in its field: {:?}",
        b.said()
    );
    assert_eq!(b.sent("ydke"), 0);
    b.reaches = true;
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(!b.off("decks:add") && b.client().decks.is_empty(), "{:?}", b.said());
    b.click("decks:add");
    b.runs(&mut t);
    assert_eq!((b.client().decks.len(), b.client().decks[0].main), (1, 1), "{:?}", b.said());
}

/// A list of cards out of a message is read on the friend's own page, in the one press that pastes it: the host is sent the deck it makes. A
/// line that could mean two cards, or none, is said and never guessed; and what the host refuses stays in the box (B1814).
#[test]
fn a_list_out_of_a_message_is_a_deck() {
    let (mut t, door) = opened();
    let builder = &mut t.window.hands.app.builder;
    let mut pool = builder.cards.cards().to_vec();
    let at: Vec<usize> = (0..pool.len()).filter(|i| pool[*i].type_name == "Effect Monster").take(4).collect();
    for (at, name) in
        at.iter().zip(["Made-up Lantern", "Made-up Lantern of Dusk", "Made-up Lantern of Dawn", "Made-up Heron"])
    {
        pool[*at].name = name.into();
    }
    let ids = [at[0], at[3]].map(|at| pool[at].id);
    builder.renew_pool(CardIndex::build(pool));
    t.window.settled();
    let mut b = come_in(&mut t, &door, DESK);
    b.click("guest:screen:1");
    let list = "hey, this is it:\nMain Deck (5)\n3 Made-up Lantern\n1x Made-up Heron\n1 Made-up Heron\n3 Made-up Lantern of D\n\nSide Deck\n1 <b>Zzyzx</b>\nMade-up Heron x1\nMade-up Heron x1\n3 Qqq\n2 Xxq Vvk";
    b.click("decks:code");
    b.types(list);
    b.runs(&mut t);
    assert_eq!(b.client().decks.len(), 1, "{:?}", b.said());
    let d = b.client().decks[0].clone();
    assert_eq!((d.name.as_str(), d.main, d.side), ("Pasted deck", 5, 2));
    let said = b.said();
    let unfound = said.iter().find(|words| words.starts_with("Not found: ")).unwrap_or_else(|| panic!("{said:?}"));
    for line in
        ["\u{201c}hey, this is it:\u{201d}", "\u{201c}3 Made-up Lantern of D\u{201d}", "\u{201c}1 <b>Zzyzx</b>\u{201d}"]
    {
        assert!(unfound.contains(line), "{unfound}");
    }
    assert!(unfound.ends_with(" and 2 more."), "{unfound}");
    assert!(!b.says("Main Deck (5)"), "kept, it leaves the box");
    // No word of the message has left this page but its cards.
    assert_eq!((b.sent("hey"), b.sent("Zzyzx"), b.sent("Made-up Heron")), (0, 0, 0));
    assert!(b.sent(&format!("{}", ids[1].0)) > 0);
    b.click("decks:edit:0");
    b.runs(&mut t);
    assert!(b.has("decks:card:0:4") && !b.has("decks:card:0:5") && b.has("decks:card:2:0"), "{:?}", b.said());
    b.click("decks:cancel");

    // A chat copied by mistake is no deck, and far too much of one is not read.
    b.click("decks:code");
    b.types("see you on friday\nbring the mat");
    b.runs(&mut t);
    assert!(
        b.says("Paste a deck's ydke code, or its list of cards") && b.says("see you on friday bring the mat"),
        "{:?}",
        b.said()
    );
    b.click("decks:code");
    b.types(&"3 Made-up Lantern\n".repeat(4_000));
    b.runs(&mut t);
    assert!(b.says("That is too long for a deck"), "{:?}", b.said());

    // What the host refuses, its lines and all, is there to be sent again.
    for n in 2..=40 {
        b.told(Answer::File(format!("Other {n}.ydk"), format!("#main\n{}\n", 900_100_000 + n)));
        b.runs(&mut t);
    }
    assert_eq!(b.client().decks.len(), 40);
    b.click("decks:code");
    b.types("3 Made-up Heron\n2 Made-up Lantern");
    b.runs(&mut t);
    assert!(b.says("You keep 40 decks here") && b.says("3 Made-up Heron 2 Made-up Lantern"), "{:?}", b.said());
    b.click("decks:delete:0");
    b.click("decks:delete:0");
    b.runs(&mut t);
    assert!(!b.off("decks:add"));
    b.click("decks:add");
    b.runs(&mut t);
    assert!(b.client().decks.iter().any(|d| d.main == 5 && d.side == 0), "{:?}", b.said());
}

/// The search had no height where the deck stands under it, so no card could be added on a phone (B962).
#[test]
fn a_deck_is_built_on_a_phone() {
    for shape in [(Form::Phone { tall: true }, (720, 1280), 2.0), (Form::Phone { tall: false }, (1280, 640), 2.0)] {
        let (mut t, door) = opened();
        let mut b = come_in(&mut t, &door, shape);
        b.click("guest:screen:1");
        b.click("decks:new");
        let find = b.hands.page.press_at("decks:find").expect("the search");
        assert!(find[2] - find[0] > 400.0 && find[3] - find[1] >= 40.0, "{shape:?}: {find:?}");
        assert!(b.says("Tap a card here") && !b.says("right-click"), "{:?}", b.said());
        let name =
            b.hands.app.builder.cards.by_id(neue_core::model::card::CardId(monsters(&b)[0])).unwrap().name.clone();
        b.click("decks:find");
        b.types(&name);
        b.click("decks:take:0");
        assert!(b.has("decks:card:0:0"), "{shape:?}");
        // Save is over all that was found.
        let top = |b: &Browser, name: &str| b.hands.page.whole(name).expect(name)[1];
        let find = top(&b, "decks:find");
        assert!(top(&b, "decks:save") < find && find < top(&b, "decks:card:0:0"), "{shape:?}");
        // And so are the words of a Save that is refused.
        let folder = t.window.hands.app.folder.clone().unwrap().file_path("lounge/decks").unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(b.client().me.clone().unwrap()), "in the way").unwrap();
        b.click("decks:save");
        b.runs(&mut t);
        let read = b.hands.page.readings();
        let why = read.iter().find(|r| r.value.contains("The deck could not be kept")).expect("why");
        assert!(
            top(&b, "decks:save") < why.exact[1] && why.exact[3] <= top(&b, "decks:find"),
            "{shape:?}: {:?}",
            why.exact
        );
    }
}

/// Cards that did not come are said to be missing, and asked for again where one goes next (B963).
#[test]
fn cards_that_did_not_come_are_asked_for_again() {
    let (mut t, door) = opened();
    let mut b = Browser::open(&door, DESK.0, DESK.1, DESK.2, HashMap::new());
    b.told(Answer::Me(204));
    b.hands.app.with(|guest: &mut Guest, _| assert_eq!(guest.screen, Screen::Lobby));
    drop(guest::asks(&mut b.hands.app));
    b.told(Answer::Cards(None));
    assert!(b.says("The cards did not come") && b.says("Your name here"), "{:?}", b.said());
    b.types("Mira");
    b.enters();
    b.runs(&mut t);
    assert!(b.client().member().is_some() && b.hands.app.builder.cards.size() == 0);
    b.click("guest:screen:1");
    b.runs(&mut t);
    assert!(b.hands.app.builder.cards.size() > 0 && b.screen() == Screen::Decks, "{:?}", b.said());
}

/// A passcode on its way is said to be, and is not given twice (B965).
#[test]
fn a_passcode_on_its_way_is_given_once() {
    let (mut t, door) = opened();
    let mut b = Browser::open(&door, DESK.0, DESK.1, DESK.2, HashMap::new());
    b.runs(&mut t);
    b.types("made-up");
    b.enters();
    b.enters();
    assert!(b.says("Coming in") && b.off("guest:enter"), "{:?}", b.said());
    let given = guest::asks(&mut b.hands.app);
    assert_eq!(given.iter().filter(|ask| matches!(ask, Asks::Enter(_))).count(), 1, "{given:?}");
    b.told(Answer::Entered(0, String::new()));
    assert!(b.says("The host's computer did not answer") && !b.off("guest:enter"), "{:?}", b.said());
}

/// Each deck is asked about by itself: a yes to one is no yes to another (B961).
#[test]
fn a_second_press_on_another_deck_asks_about_that_one() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    b.click("guest:screen:1");
    let card = monsters(&b)[0];
    for name in ["One.ydk", "Two.ydk"] {
        b.told(Answer::File(name.into(), format!("#main\n{card}\n")));
        b.runs(&mut t);
    }
    assert_eq!(b.client().decks.len(), 2, "{:?}", b.said());
    b.click("decks:delete:0");
    b.click("decks:delete:1");
    b.runs(&mut t);
    assert!(b.client().decks.len() == 2 && b.says("Delete it?"), "{:?}", b.said());
    b.click("decks:delete:1");
    b.runs(&mut t);
    assert_eq!(b.client().decks.len(), 1);
}

/// A phone on its side in a browser, whose own bars leave 340 dp, and what its keyboard takes of that, in pixels.
const LYING: (Form, (i32, i32), f32) = (Form::Phone { tall: false }, (1680, 680), 2.0);

/// What is called `name` in the lobby brought into sight by a finger, and tapped.
fn taps(b: &mut Browser, name: &str) {
    let list = |b: &Browser| b.hands.page.whole("scroll:lobby").expect("the lobby");
    for turn in 0..90 {
        let (of, at) = (list(b), b.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}: {:?}", b.said())));
        if turn >= 8 && at[1] >= of[1] && at[3] <= of[3] && at[3] - at[1] > 8.0 {
            b.hands.tap((f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3])));
            b.hands.clock += 1_000;
            b.hands.lay_out();
            return;
        }
        let (x, y) = (f32::midpoint(of[0], of[2]), f32::midpoint(of[1], of[3]));
        b.hands.drag((x, y), (x, y + if turn < 8 { 200.0 } else { -60.0 }), 12);
        b.hands.wait(1_000);
        b.hands.lay_out();
    }
    panic!("no finger comes to {name}");
}

/// Between two games everything of the board is come to by a finger on a phone lying down, which is shorter than the board by far: the
/// Side Deck, who goes first, *Ready*, and what stands under it (B1829).
#[test]
fn a_match_is_sided_by_a_finger_on_a_phone_lying_down() {
    let (mut t, _door, mut b, ash) = seated(LYING, 3);
    taps(&mut b, "lounge:ready:0");
    b.runs(&mut t);
    roll(&mut t, &mut b, &ash);
    intent(&ash, DuelAction::Concede(Concede { seat: 0 }));
    b.runs(&mut t);
    let begun = std::time::Instant::now();
    while !b.has("lounge:side:done") {
        assert!(begun.elapsed().as_secs() < 40, "{:?}", b.said());
        std::thread::sleep(std::time::Duration::from_millis(200));
        b.runs(&mut t);
    }
    taps(&mut b, "lounge:pile:0:39");
    taps(&mut b, "lounge:pile:2:0");
    assert!(b.says("1 out \u{b7} 1 in"), "{:?}", b.said());
    taps(&mut b, "lounge:line");
    b.types("ready soon");
    b.enters();
    taps(&mut b, "lounge:side:done");
    b.runs(&mut t);
    assert!(!b.has("lounge:side:done") && b.says("ready soon"), "{:?}", b.said());
    taps(&mut b, "lounge:end");
    b.runs(&mut t);
    assert!(b.client().room().is_some_and(|room| !room.playing && !room.siding()), "{:?}", b.said());
}
const KEYBOARD: i32 = 420;

/// On its side the keyboard lay over the passcode and the name, whole (B1105).
#[test]
fn what_is_asked_at_the_door_is_over_the_keyboard_on_a_phone_s_side() {
    let (mut t, door) = opened();
    let mut b = Browser::open(&door, LYING.0, LYING.1, LYING.2, HashMap::new());
    b.runs(&mut t);
    b.hands.app.ime = KEYBOARD;
    let over = |b: &mut Browser, names: [&str; 2]| {
        b.hands.lay_out();
        for name in names {
            let at = b.hands.page.whole(name).expect(name);
            assert!(at[1] >= 0.0 && at[3] - at[1] > 60.0 && at[3] <= (LYING.1.1 - KEYBOARD) as f32, "{name}: {at:?}");
        }
    };
    over(&mut b, ["guest:code", "guest:enter"]);
    // And so are the words of a passcode that is not the one.
    b.types("not it");
    b.enters();
    b.runs(&mut t);
    assert!(b.says("That is not the passcode"));
    over(&mut b, ["guest:code", "guest:enter"]);
    b.hands.app.ime = 0;
    b.hands.lay_out();
    assert!(b.says("Type the passcode they gave you"), "said again once there is room");
    b.hands.app.ime = KEYBOARD;
    for _ in 0..6 {
        b.hands.dispatch(Input::Key("backspace", false, false, false));
    }
    b.types("made-up");
    b.enters();
    b.runs(&mut t);
    over(&mut b, ["guest:nick", "guest:join"]);
}

/// *Concede* had a row of its own there, which cut the phases' names and left the log's box under the keyboard (B1106).
#[test]
fn a_table_on_a_phone_s_side_has_the_height_for_its_phases_and_its_log() {
    let (_t, _door, mut b, _ash) = dealt(DESK);
    let hands = &mut b.hands;
    hands.app.builder.form = LYING.0;
    hands.kit = Kit::new(Fonts::new().unwrap(), *tokens().colors(Look::Light, false), LYING.2);
    hands.size = LYING.1;
    hands.lay_out();
    b.hands.dispatch(Input::Tick);
    b.hands.lay_out();
    let at = |b: &Browser, name: &str| b.hands.page.whole(name).expect(name);
    assert!((at(&b, "guest:concede")[1] - at(&b, "guest:screen:0")[1]).abs() < 30.0, "one row");
    let now = at(&b, "duel:phase:now");
    assert!(now[3] - now[1] >= 60.0, "{now:?} for two lines");
    b.click("duel:tab:1");
    b.click("duel:say");
    b.hands.app.ime = KEYBOARD;
    b.hands.lay_out();
    let say = b.hands.page.press_at("duel:say").expect("the box");
    assert!(say[3] - say[1] > 44.0 && say[3] <= (LYING.1.1 - KEYBOARD) as f32 + 1.0, "{say:?}");
}

/// What a search finds lay under the keyboard there, so a card could be taken only once it was put away (B1106).
#[test]
fn what_a_search_finds_is_taken_with_the_keyboard_up_on_a_phone_s_side() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, LYING);
    b.click("guest:screen:1");
    b.click("decks:new");
    b.click("decks:find");
    b.hands.app.ime = KEYBOARD;
    b.types("Made-up");
    b.hands.lay_out();
    let foot = (LYING.1.1 - KEYBOARD) as f32;
    for name in ["decks:find", "decks:take:0", "decks:take:1"] {
        let at = b.hands.page.whole(name).expect(name);
        assert!(at[3] <= foot && at[3] - at[1] >= 44.0 && at[2] - at[0] >= 60.0, "{name}: {at:?}");
    }
    // Another search begins at the first of what it finds.
    b.hands.app.scrolls.insert("scroll:across:found".into(), 300.0);
    b.hands.lay_out();
    assert_eq!(b.hands.app.scrolled("scroll:across:found"), 300);
    b.types(" ");
    assert_eq!(b.hands.app.scrolled("scroll:across:found"), 0);
    b.click("decks:take:0");
    b.hands.app.ime = 0;
    b.hands.lay_out();
    assert!(b.has("decks:card:0:0") && b.has("guest:screen:0") && b.has("decks:save"), "{:?}", b.said());
}

/// A deck is kept under what this browser keeps, so another browser has none of them; the page said that it had.
#[test]
fn a_deck_is_said_to_be_kept_for_this_browser() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    b.click("guest:screen:1");
    assert!(b.says("for this browser") && !b.says("any browser"), "{:?}", b.said());
}

/// After a duel nobody is ready, and no deck says that it is.
#[test]
fn a_deck_is_ready_only_while_its_player_is() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    ash.says(&LoungeWire::End);
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Lobby);
    assert!(b.says("Choosing a deck") && b.says("Mine"), "{:?}", b.said());
    assert!(b.says("Use") && !b.said().iter().any(|said| said == "Ready"), "{:?}", b.said());
    b.click("lounge:ready:0");
    b.runs(&mut t);
    assert!(b.said().iter().any(|said| said == "Ready"), "{:?}", b.said());
}

/// B1289: the page says how much waits for its player as they sit down, before any duel is dealt: that duel asks them so, and nothing
/// is said of a duel that is not on. B1291: a Deck looked into, or a line that names a card of it, after the duel was put away was
/// refused, and in the next one the Deck was never told of; and the line would have been made there.
#[test]
fn what_is_chosen_or_asked_between_two_duels_holds_in_the_next() {
    use neue_core::duel::state::PileKind;
    let (mut t, _door, mut b, ash) = seated(DESK, 1);
    b.hands.app.update_settings(|s| s.duel.windows = "off".into());
    let settles = |b: &mut Browser, t: &mut Table| {
        b.hands.dispatch(Input::Tick);
        b.runs(t);
    };
    settles(&mut b, &mut t);
    assert!(!b.says("No duel is on") && b.duels().problem.is_none(), "{:?}", b.said());
    b.click("lounge:ready:0");
    b.runs(&mut t);
    roll(&mut t, &mut b, &ash);
    let codes = |b: &Browser| {
        let s = b.duels().state().unwrap().clone();
        s.seats[1].deck.iter().map(|uid| s.cards.get(*uid).unwrap().code).collect::<Vec<_>>()
    };
    let asks = |b: &mut Browser, t: &mut Table| {
        let summon = DuelAction::ChainAdd(neue_core::duel::action::ChainAdd {
            seat: 0,
            uid: None,
            note: "made up".into(),
            targets: Vec::new(),
        });
        intent(&ash, summon);
        settles(b, t);
        b.duels().waiting_for()
    };
    assert_eq!(asks(&mut b, &mut t), None, "they asked never to be waited for");
    ash.says(&LoungeWire::End);
    settles(&mut b, &mut t);
    b.hands.app.with(|duels: &mut Duels, app| assert!(duels.run_line(app, "add nothing of the kind").ok()));
    settles(&mut b, &mut t);
    b.hands.app.with(|duels: &mut Duels, _| duels.open_pile(1, PileKind::Deck));
    settles(&mut b, &mut t);
    let deck = ash.told().0.into_iter().rev().find_map(|w| match w {
        LoungeWire::State(s) => s.lounge.rooms[0].seats[0].deck.clone(),
        _ => None,
    });
    ash.says(&LoungeWire::Ready(Ready { deck: deck.expect("a deck") }));
    b.click("lounge:ready:0");
    settles(&mut b, &mut t);
    roll(&mut t, &mut b, &ash);
    settles(&mut b, &mut t);
    b.hands.app.with(|duels: &mut Duels, _| duels.problem = None);
    assert!(codes(&b).iter().all(|code| *code != 0), "it lies open, and is told of: {:?}", b.said());
    assert!(!b.says("No card"), "the line went with its duel: {:?}", b.said());
}

/// The other player's line dropped, or their seat empty, is said at the table and not only on the room's page.
#[test]
fn the_table_says_that_the_other_player_is_away() {
    for shape in [DESK, (Form::Phone { tall: true }, (720, 1280), 2.0)] {
        let (mut t, _door, mut b, ash) = dealt(shape);
        roll(&mut t, &mut b, &ash);
        assert!(!b.says("away") && !b.says("nobody sits"), "{:?}", b.said());
        ash.house.gone(ash.id);
        b.runs(&mut t);
        assert_eq!(b.screen(), Screen::Table);
        assert!(b.says("Ash is away: the seat waits for them"), "{shape:?}: {:?}", b.said());
        // What waits on them is not said to: nobody answers who is not there.
        b.hands.app.with(|duels: &mut Duels, _| duels.net.remote_waiting = Some(0));
        b.hands.lay_out();
        assert!(!b.says("Waiting for") && b.has("duel:net:anyway"), "{:?}", b.said());
        b.hands.app.with(|duels: &mut Duels, _| duels.net.remote_waiting = None);
        // Of a duel that is over nothing is said.
        mine(&mut b, DuelAction::Concede(Concede { seat: 1 }));
        b.runs(&mut t);
        assert!(!b.says("is away"), "{:?}", b.said());
        let (mut t, door, mut b, ash) = dealt(shape);
        roll(&mut t, &mut b, &ash);
        ash.says(&LoungeWire::Enter(Enter { room: None }));
        b.runs(&mut t);
        assert!(b.says("The other player has left: the seat is free"), "{shape:?}: {:?}", b.said());
        // Whoever takes the seat is called by their own name when their line drops.
        let lee = Friend::at(&door, 2, "Lee");
        let room = b.client().room().unwrap().id.clone();
        lee.says(&LoungeWire::Sit(Sit { seat: 0, room: Some(room) }));
        b.runs(&mut t);
        lee.house.gone(lee.id);
        b.runs(&mut t);
        assert!(b.says("Lee is away: the seat waits for them"), "{shape:?}: {:?}", b.said());
    }
}

/// Nothing is lost by leaving a duel that is over, so nothing is asked; it is again once the end is taken back.
#[test]
fn a_duel_that_is_over_is_left_without_a_question() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    assert!(b.client().asks_first().is_some());
    mine(&mut b, DuelAction::Concede(Concede { seat: 1 }));
    b.runs(&mut t);
    assert!(b.client().room().unwrap().playing && b.client().asks_first().is_none());
    b.click("guest:screen:0");
    b.click("lounge:back");
    b.runs(&mut t);
    assert!(!b.says("Leave?") && b.client().room().is_none(), "{:?}", b.said());
}

/// A friend's own Deck, opened, is its cards by name, and one of them goes to the hand (B1095): every one was "a set card".
#[test]
fn a_friend_searches_their_own_deck() {
    use neue_core::duel::net::duel_mirror;
    use neue_core::duel::state::PileKind;
    // What a hand does is asked at the next moment, and answered after it.
    let settles = |b: &mut Browser, t: &mut Table| {
        b.hands.dispatch(Input::Tick);
        b.runs(t);
    };
    for shape in [DESK, (Form::Phone { tall: true }, (720, 1280), 2.0)] {
        let (mut t, _door, mut b, ash) = dealt(shape);
        // Before anybody chose, what is missing from it would be the hand they may not look at yet.
        let open = |b: &mut Browser, t: &mut Table| {
            b.hands.app.with(|duels: &mut Duels, _| duels.open_pile(1, PileKind::Deck));
            settles(b, t);
        };
        let codes = |b: &Browser| {
            let s = b.duels().state().unwrap().clone();
            s.seats[1].deck.iter().map(|uid| s.cards.get(*uid).unwrap().code).collect::<Vec<_>>()
        };
        open(&mut b, &mut t);
        assert!(codes(&b).iter().all(|code| *code == 0), "nothing is told before the roll");
        open(&mut b, &mut t);
        roll(&mut t, &mut b, &ash);
        let _ = ash.told();
        open(&mut b, &mut t);
        let told = codes(&b);
        assert!(told.iter().all(|code| *code != 0), "{shape:?}: {told:?}");
        let name = |b: &Browser, code: i32| {
            b.hands.app.builder.cards.by_id(neue_core::model::card::CardId(code)).unwrap().name.clone()
        };
        let names: Vec<String> = told.iter().map(|code| name(&b, *code)).collect();
        assert!(names.is_sorted(), "by name, which says nothing of its order: {names:?}");
        let first = b.duels().state().unwrap().seats[1].deck[0];
        assert!(duel_mirror::name_of(first).is_some() && b.duels().shows(&b.hands.app, first));
        // The top of it is not the first by name.
        b.hands.app.with(|duels: &mut Duels, app| {
            assert_eq!(duels.run_line(app, "mill 1"), Ran::Refused(duel_mirror::OPEN.into()));
        });
        // The other player is told that a card went to the hand, and no more than they are of anybody's.
        let decks = || -> Vec<_> {
            let told = ash.told().0.into_iter().filter_map(|w| match w {
                LoungeWire::Table(lounge_wire::Table { wire: Wire::Update(update) }) => Some(update.deck),
                _ => None,
            });
            told.collect()
        };
        assert!(decks().is_empty(), "it is answered to that seat alone");
        let hand = b.duels().state().unwrap().seats[1].hand.len();
        b.hands.app.with(|duels: &mut Duels, _| duels.inspected = Some(first));
        mine(
            &mut b,
            DuelAction::Move(neue_core::duel::action::Move {
                uid: first,
                to: neue_core::duel::action::Place::pile(1, PileKind::Hand, None),
                pos: None,
                how: Some("search".into()),
                over: false,
            }),
        );
        settles(&mut b, &mut t);
        let s = b.duels().state().unwrap().clone();
        assert_eq!(
            (s.seats[1].hand.len(), s.seats[1].deck.len()),
            (hand + 1, told.len() - 1),
            "{:?}",
            b.duels().problem
        );
        assert!(s.seats[1].hand.iter().any(|uid| s.cards.get(*uid).unwrap().code == told[0]));
        assert_eq!(codes(&b), told[1..], "it lies open still, with that one gone");
        let theirs = decks();
        assert!(!theirs.is_empty() && theirs.iter().all(Option::is_none), "nor with a move");
        // Shut, it is backs.
        b.hands.app.with(|duels: &mut Duels, _| duels.close_strip());
        settles(&mut b, &mut t);
        assert!(codes(&b).iter().all(|code| *code == 0));
        // Typed, a card of it is found with the Deck shut, which stays shut.
        let line = format!("add {}", names[1]);
        let before = b.duels().state().unwrap().seats[1].hand.len();
        b.hands.app.with(|duels: &mut Duels, app| assert!(duels.run_line(app, &line).ok()));
        settles(&mut b, &mut t);
        let s = b.duels().state().unwrap().clone();
        assert_eq!(s.seats[1].hand.len(), before + 1, "{line}: {:?}", b.duels().problem);
        assert!(b.duels().strip.is_none() && codes(&b).iter().all(|code| *code == 0));
        // As the line is typed, the box already knows it.
        b.hands.app.with(|duels: &mut Duels, _| {
            duels.open_spotlight(&line, neue_core::duel::text::spotlight::Mode::Typing);
        });
        settles(&mut b, &mut t);
        let view = b.duels().spot_view(&b.hands.app).unwrap();
        assert!(view.choosable().first().is_some_and(|row| row.makes), "{view:?}");
        b.hands.app.with(|duels: &mut Duels, _| duels.close_spotlight());
        settles(&mut b, &mut t);
        assert!(codes(&b).iter().all(|code| *code == 0), "and forgets it with the box");
        // A line that drops while it lies open is told of it again once it is back.
        open(&mut b, &mut t);
        b.cut(true);
        b.runs(&mut t);
        b.told(Answer::Time);
        settles(&mut b, &mut t);
        assert!(b.duels().in_room() && codes(&b).iter().all(|code| *code != 0), "{:?}", b.said());
        // The Extra Deck is one's own to look into as ever, and a duel that is over tells nothing.
        mine(&mut b, DuelAction::Concede(Concede { seat: 1 }));
        settles(&mut b, &mut t);
        assert!(b.duels().state().unwrap().conceded.is_some() && codes(&b).iter().all(|code| *code == 0));
    }
}

/// One game of a match over is not the match: leaving still loses it, and is still asked about.
#[test]
fn a_match_is_not_left_unasked_when_its_first_game_is_over() {
    let (mut t, _door, mut b, ash) = seated(DESK, 3);
    b.click("lounge:ready:0");
    b.runs(&mut t);
    roll(&mut t, &mut b, &ash);
    mine(&mut b, DuelAction::Concede(Concede { seat: 1 }));
    b.runs(&mut t);
    assert!(b.duels().state().unwrap().conceded.is_some() && b.client().room().unwrap().playing);
    assert!(b.client().asks_first().is_some());
}

/// The table keeps the names it was dealt with, and a swap trades the seats: whoever stayed was told that they themselves had left.
#[test]
fn whoever_left_after_a_swap_is_not_called_by_the_name_of_whoever_stayed() {
    let (mut t, door, mut b, ash) = dealt(DESK);
    let mut w = come_in_as(&mut t, &door, "Kim");
    let room = b.client().room().unwrap().id.clone();
    w.hands.app.with(|client: &mut Client, _| client.ask(LoungeWire::Enter(Enter { room: Some(room) })));
    w.hands.dispatch(Input::Tick);
    w.runs(&mut t);
    roll(&mut t, &mut b, &ash);
    ash.says(&LoungeWire::Swap(lounge_wire::Swap { yes: None }));
    b.runs(&mut t);
    b.click("guest:screen:0");
    b.click("lounge:swap:yes");
    b.runs(&mut t);
    assert_eq!(b.duels().my_seat(), 0);
    ash.says(&LoungeWire::Enter(Enter { room: None }));
    b.runs(&mut t);
    b.click("guest:screen:2");
    assert!(b.says("The other player has left: the seat is free"), "{:?}", b.said());
    w.runs(&mut t);
    assert!(w.says("A player has left: the seat is free"), "{:?}", w.said());
}

/// Only a no empties the passcode: a door that is busy, or a computer that is off, says nothing about it.
#[test]
fn a_passcode_nobody_refused_stays_in_its_field() {
    let (mut t, door) = opened();
    let mut b = Browser::open(&door, DESK.0, DESK.1, DESK.2, HashMap::new());
    b.runs(&mut t);
    b.types("made-up");
    let silent = "The host's computer did not answer";
    for (status, words, says) in [
        (429, "Too many wrong passcodes: wait a little and try again", "wait a little"),
        (503, "The Lounge has no passcode set", "no passcode set"),
        (0, "", silent),
        (502, "error code: 502", silent),
        (530, "<!DOCTYPE html><title>Tunnel</title>", silent),
        (403, " <html>Just a moment</html>", silent),
    ] {
        b.enters();
        b.told(Answer::Entered(status, words.into()));
        assert!(b.says(says) && b.says(&"\u{2022}".repeat(7)), "{status}: {:?}", b.said());
        assert!(!b.says("error code") && !b.says("html"), "{:?}", b.said());
    }
    b.enters();
    b.told(Answer::Entered(403, String::new()));
    assert!(b.says("That is not the passcode") && !b.says("\u{2022}"), "{:?}", b.said());
}

const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (720, 1280), 2.0);

/// B1145: the dice, who goes first, the phases, the life points and a card's moves are the players': whoever watches is
/// offered none of them, and still reads the cards.
#[test]
fn a_watcher_is_offered_nothing_of_the_players() {
    for shape in [DESK, PHONE] {
        let (mut t, door, mut b, ash) = dealt(shape);
        let mut w = come_in_on(&mut t, &door, "Kim", shape);
        w.click("lounge:go:0");
        w.runs(&mut t);
        assert!(w.duels().watching() && w.screen() == Screen::Table, "{:?}", w.said());
        let theirs = |b: &Browser| -> Vec<String> {
            let mut all: Vec<String> = b.said();
            all.retain(|words| words.starts_with("Throw with") || words == "Drag to throw" || words.starts_with("Go "));
            all.extend((0..2).map(|seat| format!("duel:score:{seat}")).filter(|name| b.has(name)));
            all.extend(
                ["duel:phase:next", "duel:phase:end"].map(str::to_string).into_iter().filter(|name| b.has(name)),
            );
            all
        };
        assert!(theirs(&b).iter().any(|words| words == "Drag to throw"), "a player is: {:?}", b.said());
        assert!(theirs(&w).is_empty(), "{shape:?}: {:?}", theirs(&w));
        // Until the seat drawn at the watcher's foot has won it, whose choice theirs would look like.
        while b.duels().state().unwrap().opening.as_ref().is_some_and(|o| o.winner != Some(0)) {
            intent(&ash, DuelAction::OpeningRoll(OpeningRoll { seat: 0, values: vec![], toss: None }));
            mine(&mut b, DuelAction::OpeningRoll(OpeningRoll { seat: 1, values: vec![], toss: None }));
            b.runs(&mut t);
            if b.duels().state().unwrap().opening.as_ref().is_some_and(|o| o.winner == Some(1)) {
                break;
            }
        }
        w.runs(&mut t);
        assert!(theirs(&w).is_empty(), "{shape:?}: {:?}", theirs(&w));
        roll(&mut t, &mut b, &ash);
        w.runs(&mut t);
        assert!(!theirs(&b).is_empty() && theirs(&w).is_empty(), "{shape:?}: {:?}", theirs(&w));
        let uid = w.duels().state().unwrap().seats[0].hand[0];
        w.hands.app.with(|duels: &mut Duels, _| {
            duels.inspected = Some(uid);
            duels.show_verbs(true);
        });
        w.hands.lay_out();
        assert!(!w.has("duel:verb:0") && !w.says("Point at it"), "{shape:?}: {:?}", w.said());
        assert_eq!(w.has("duel:verb:read"), shape.0.phone(), "{:?}", w.said());
        // What one player asks the other is theirs to answer, though the table is drawn from that seat.
        let Some(turn) = b.duels().state().map(|s| s.active) else { panic!("a duel") };
        let ends = DuelAction::Propose(Propose { seat: 1 - turn, phase: None, end: true });
        if turn == 0 {
            mine(&mut b, ends);
        } else {
            intent(&ash, ends);
        }
        b.runs(&mut t);
        w.runs(&mut t);
        assert!(w.says("to answer: end the turn") && !w.says("Go on") && !w.says("Not yet"), "{:?}", w.said());
        w.hands.dispatch(Input::Key("l", false, false, false));
        w.hands.lay_out();
        assert!(w.duels().lp_pad.is_none() && !w.has("duel:lp:close"), "{shape:?}: {:?}", w.said());
        // Over, it is the players' to end.
        w.hands.app.with(|duels: &mut Duels, _| duels.show_verbs(false));
        intent(&ash, DuelAction::Concede(Concede { seat: 0 }));
        w.runs(&mut t);
        assert!(w.says("wins the duel") && !w.says("End it in the room's page"), "{:?}", w.said());
    }
}

/// A pad left open as its player got up stood on while they watched.
#[test]
fn the_pad_of_the_life_points_goes_with_the_seat() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    b.hands.dispatch(Input::Key("l", false, false, false));
    assert!(b.duels().lp_pad.is_some());
    let room = b.client().lounge.rooms[0].id.clone();
    for room in [None, Some(room)] {
        b.hands.app.with(|client: &mut Client, _| client.ask(LoungeWire::Enter(Enter { room })));
        b.runs(&mut t);
    }
    assert!(b.duels().watching() && b.duels().lp_pad.is_none(), "{:?}", b.said());
}

/// B1146: whose hands a watcher sees left the log so little room on a phone that its word was not drawn.
#[test]
fn a_watcher_on_a_phone_has_the_log() {
    let (mut t, door, ..) = dealt(DESK);
    let mut w = come_in_on(&mut t, &door, "Kim", PHONE);
    w.click("lounge:go:0");
    w.runs(&mut t);
    let whose: Vec<_> =
        (0..4).map(|i| w.hands.page.press_at(&format!("guest:sight:{i}")).expect("whose hands")).collect();
    let log = w.hands.page.press_at("guest:log").expect("the log");
    // Its word and the room at both sides of it, as wide as a player has it.
    assert!(log[2] - log[0] >= 80.0 && log[2] <= 720.0 && whose[3][2] <= log[0], "{whose:?} {log:?}");
    w.click("guest:log");
    assert!(w.duels().drawer.is_some());
}

/// B1148: the words that say who won lay over the first of a card's moves, on a phone the only way to read it.
#[test]
fn a_card_is_read_on_a_phone_once_the_duel_is_over() {
    let (mut t, _door, mut b, ash) = dealt(PHONE);
    roll(&mut t, &mut b, &ash);
    let uid = ash.update().view.seats[0].hand[0].reference;
    let zone = Zone { seat: 0, kind: ZoneKind::Monster, index: 2 };
    let up = Some(CardPosition::FaceUpAtk);
    intent(&ash, DuelAction::Move(Move { uid, to: Place::Zone(zone), pos: up, how: None, over: false }));
    intent(&ash, DuelAction::Concede(Concede { seat: 0 }));
    b.runs(&mut t);
    let on_top = |b: &Browser| {
        let r = b.hands.page.press_at("duel:verb:read").expect("Read it");
        let at = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        let drawn = b.hands.page.readings().into_iter().find(|r| r.value.contains("wins the duel")).map(|r| r.bounds);
        (at, drawn)
    };
    assert!(b.says("wins the duel"), "{:?}", b.said());
    b.hands.app.with(|duels: &mut Duels, _| {
        duels.inspected = Some(uid);
        duels.show_verbs(true);
    });
    b.hands.lay_out();
    let (at, words) = on_top(&b);
    assert!(words.is_none(), "{at:?} under {words:?}");
    b.click("duel:verb:read");
    assert!(b.duels().drawer.is_some());
    b.click("duel:drawer:close");
    assert!(b.says("wins the duel"), "it is said again: {:?}", b.said());
}

/// B1144: on a phone the deck lies under the search, and a card added showed nowhere.
/// A card with three artworks, and the TCG's and the OCG's lists of it and of its neighbour, in the host's pool.
fn with_artworks(t: &mut Table) -> [(CardId, String); 2] {
    let builder = &mut t.window.hands.app.builder;
    let mut pool = builder.cards.cards().to_vec();
    let at: Vec<usize> = (0..pool.len()).filter(|i| pool[*i].type_name == "Effect Monster").take(2).collect();
    pool[at[0]].alternate_ids = vec![CardId(900_000_901), CardId(900_000_902)];
    for (at, tcg, ocg, points) in [
        (at[0], BanStatus::Unlimited, BanStatus::SemiLimited, 30),
        (at[1], BanStatus::Limited, BanStatus::Unlimited, 0),
    ] {
        (pool[at].tcg_ban_status, pool[at].ocg_ban_status) = (tcg, ocg);
        pool[at].genesys_points = Some(points);
    }
    let cards = [0, 1].map(|i| (pool[at[i]].id, pool[at[i]].name.clone()));
    builder.renew_pool(CardIndex::build(pool));
    t.window.settled();
    cards
}

/// What a card wears on the page, by its own number.
fn wears(b: &Browser, id: CardId) -> Option<Corner> {
    b.client().wears(b.hands.app.builder.cards.by_id(id).expect("a card of the pool"))
}

/// Three copies of a card are three of whichever artwork: a deck brought with one of each has no room for a fourth (B1791).
#[test]
fn every_artwork_of_a_card_is_a_copy_of_it() {
    let (mut t, door) = opened();
    let [(id, name), _] = with_artworks(&mut t);
    let mut b = come_in(&mut t, &door, DESK);
    b.click("guest:screen:1");
    let text = format!("#main\n{}\n900000901\n#extra\n!side\n900000902\n", id.0);
    b.told(Answer::File("Artworks.ydk".into(), text));
    b.runs(&mut t);
    b.click("decks:edit:0");
    b.runs(&mut t);
    b.click("decks:find");
    b.types(&name);
    assert!(b.has("decks:card:0:1") && b.has("decks:card:2:0"), "{:?}", b.said());
    b.click("decks:take:0");
    assert!(!b.has("decks:card:0:2"), "a fourth copy went in");
    b.click("decks:card:0:1");
    b.click("decks:take:0");
    assert!(b.has("decks:card:0:1") && !b.has("decks:card:0:2"), "and one taken out makes room for one");
}

/// What becomes of a file brought again is said on the friend's page, and read aloud once; of two that stay the rows say which is
/// which, by the friend's own clock (B1792).
#[test]
fn a_file_brought_again_says_what_became_of_it() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    b.hands.app.zone = |_| 90 * 60_000;
    b.click("guest:screen:1");
    let brings = |b: &mut Browser, t: &mut Table, n: usize| {
        let some = monsters(b);
        let main: Vec<String> = some.iter().skip(n).take(8).map(ToString::to_string).collect();
        b.told(Answer::File("Lanterns.ydk".into(), format!("#main\n{}\n#extra\n!side\n", main.join("\n"))));
        b.runs(t);
    };
    brings(&mut b, &mut t, 0);
    assert!(b.says("Lanterns") && !b.says("just as you brought it"), "{:?}", b.said());
    brings(&mut b, &mut t, 0);
    assert!(b.says("Lanterns is here already, just as you brought it."), "{:?}", b.said());
    brings(&mut b, &mut t, 1);
    assert!(b.says("Lanterns is brought again and takes the older one's place."), "{:?}", b.said());
    b.click("decks:edit:0");
    assert!(!b.says("takes the older one's place"), "it is said until something else is done");
    b.runs(&mut t);
    b.click("decks:card:0:0");
    b.click("decks:save");
    b.runs(&mut t);
    brings(&mut b, &mut t, 1);
    assert!(b.says("You changed Lanterns here, so both stay."), "{:?}", b.said());
    let at = b.client().decks.iter().find_map(|d| d.brought).expect("when it was brought");
    let minutes = (at + 90 * 60_000).rem_euclid(86_400_000) / 60_000;
    let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let said = b.said();
    let brought = said.iter().find(|words| words.starts_with("as you brought it, ")).expect("the one brought");
    assert!(brought.ends_with(&format!(", {clock}")) && said.iter().any(|words| words == "changed here"), "{said:?}");
    // On the day itself the clock says enough.
    b.hands.app.builder.today = neue_pages::library::day_of(at, b.hands.app.zone);
    b.hands.lay_out();
    assert!(b.said().contains(&format!("as you brought it, {clock}")), "{:?}", b.said());
}

/// The cards a friend builds with wear the marks of what the host plays by, found or in the deck, and the newest of it once it is
/// another (B1791).
#[test]
fn the_cards_of_a_friends_deck_wear_the_hosts_own_list() {
    let (mut t, door) = opened();
    let [(one, name), (two, _)] = with_artworks(&mut t);
    let mut b = come_in(&mut t, &door, DESK);
    b.click("guest:screen:1");
    b.runs(&mut t);
    assert_eq!((wears(&b, one), wears(&b, two)), (None, Some(Corner::Limit(1))), "the TCG's");
    b.click("decks:new");
    b.click("decks:find");
    b.types(&name);
    // The host plays by the OCG's from now on: what is changed next is checked by it, and is drawn so.
    t.window.hands.app.builder.format = Format::Ocg;
    b.click("decks:take:0");
    b.runs(&mut t);
    b.hands.wait(1_000);
    b.runs(&mut t);
    assert_eq!((wears(&b, one), wears(&b, two)), (Some(Corner::Limit(2)), None), "the OCG's");
    // And by Genesys, its points.
    t.window.hands.app.update_settings(|s| s.genesys = true);
    t.window.settled();
    b.click("decks:take:0");
    b.runs(&mut t);
    b.hands.wait(1_000);
    b.runs(&mut t);
    assert_eq!((wears(&b, one), wears(&b, two)), (Some(Corner::Points(30)), None), "Genesys");
    let worn = b.said().iter().filter(|words| *words == "30").count();
    assert_eq!(worn, 3, "two in the deck and the one found: {:?}", b.said());
}

#[test]
fn a_card_added_on_a_phone_is_counted_where_it_is_found() {
    for (shape, beside) in [(PHONE, false), (DESK, true)] {
        let (mut t, door) = opened();
        let mut b = come_in(&mut t, &door, shape);
        b.click("guest:screen:1");
        b.click("decks:new");
        b.click("decks:find");
        let id = neue_core::model::card::CardId(monsters(&b)[0]);
        let name = b.hands.app.builder.cards.by_id(id).unwrap().name.clone();
        b.types(&name);
        b.click("decks:take:0");
        b.click("decks:take:0");
        let counted = b.said().iter().any(|words| words == "Main 2 \u{b7} Extra 0 \u{b7} Side 0");
        assert_eq!(counted, !beside, "{:?}", b.said());
    }
}

/// What `tools/lounge/walk-phone.js` taps on a page `wide` dp wide, and where, by its own table.
fn walked(script: &str, wide: i32) -> Vec<(String, f32, f32)> {
    let table = script.split("const PLACES = [").nth(1).and_then(|rest| rest.split("\n];").next()).expect("its table");
    let lines = table.lines().filter(|line| !kotlin::trim_start(line).starts_with("//")).collect::<String>();
    let places: Vec<(String, i32, f32, f32)> =
        serde_json::from_str(&format!("[{}]", kotlin::trim(&lines).trim_end_matches(','))).expect("its table, as JSON");
    let from_the_left = |x: f32| if x < 0.0 { x + wide as f32 } else { x };
    places.into_iter().filter(|p| p.1 == wide).map(|(what, _, x, y)| (what, from_the_left(x), y)).collect()
}

/// The opening's dice, until somebody wins: the friend goes first either way, as the walk's host has it.
fn rolls(t: &mut Table, b: &mut Browser) {
    let throws = |t: &mut Table, action: DuelAction| {
        t.window.hands.app.with(|duels: &mut Duels, app| duels.do_one(app, action));
        t.window.settled();
    };
    while b.duels().state().unwrap().opening.as_ref().unwrap().first.is_none() {
        match b.duels().state().unwrap().opening.as_ref().unwrap().winner {
            Some(1) => {
                b.types("/go first");
                b.enters();
            }
            Some(_) => throws(t, DuelAction::GoFirst(GoFirst { seat: 0, first: false })),
            None => {
                mine(b, DuelAction::OpeningRoll(OpeningRoll { seat: 1, values: vec![], toss: None }));
                throws(t, DuelAction::OpeningRoll(OpeningRoll { seat: 0, values: vec![], toss: None }));
            }
        }
        b.runs(t);
    }
}

/// The phone turned: its page this large from now on.
fn turned(b: &mut Browser, (form, size, _): (Form, (i32, i32), f32)) {
    b.hands.app.builder.form = form;
    b.hands.size = size;
    b.hands.lay_out();
    b.hands.dispatch(Input::Tick);
    b.hands.lay_out();
}

/// The phones of `tools/lounge/walk-phones.sh` tap by numbers, which went stale unseen as the page's bar became one row, and
/// cost a release's run. Here the same friend goes the same way, and each place is what the walk takes it for, with room about it.
#[test]
fn the_phones_walk_taps_what_it_means() {
    let script = include_str!("../../../../tools/lounge/walk-phone.js");
    assert_eq!(script.matches("touchscreen.tap(").count(), 1, "the walk taps by its table alone");
    // The page `wide` by `high` dp, as each phone's browser lays it out: an iPhone 15, a Pixel 7 and an iPhone 7.
    for (wide, high, density) in [(393, 659, 2.625), (412, 839, 2.625), (375, 667, 2.0)] {
        let shape = |wide: i32, high: i32| {
            let px = |dp: i32| (dp as f32 * density).round() as i32;
            (Form::Phone { tall: high > wide }, (px(wide), px(high)), density)
        };
        let (up, lying) = (walked(script, wide), walked(script, high));
        let taps = |b: &mut Browser, places: &[(String, f32, f32)], what: &str| {
            let (_, x, y) = places.iter().find(|p| p.0 == what).unwrap_or_else(|| panic!("no place for {what}"));
            let stands = b.hands.page.whole(what).map(|r| r.map(|v| v / density));
            let under = |x: f32, y: f32| {
                let press = b.hands.page.pressed(x * density, y * density).map(|(press, _)| press.name.as_str());
                // The dice are no press of the page's: the table hears of a tap itself, where nothing lies over their box.
                let dice =
                    |r: [f32; 4]| what.starts_with("duel:dice:") && x >= r[0] && y >= r[1] && x < r[2] && y < r[3];
                press.or_else(|| stands.filter(|r| dice(*r)).map(|_| what))
            };
            // A finger is no point, and a place at the very edge is the next to go.
            for (dx, dy) in [(0.0, 0.0), (-6.0, 0.0), (6.0, 0.0), (0.0, -6.0), (0.0, 6.0)] {
                let (x, y) = (x + dx, y + dy);
                assert_eq!(under(x, y), Some(what), "{wide} by {high}: at {x}, {y}; it stands at {stands:?}");
            }
            b.hands.tap((x * density, y * density));
            b.hands.clock += 900;
            b.hands.dispatch(Input::Tick);
        };
        let (mut t, door) = opened();
        let host = |t: &mut Table, wire: LoungeWire| {
            t.window.hands.app.with(|client: &mut Client, _| client.ask(wire));
            t.window.settled();
        };
        host(&mut t, LoungeWire::Create(Create { name: "Locals".into() }));
        host(&mut t, LoungeWire::Sit(Sit { seat: 0, room: None }));

        let (form, size, density) = shape(wide, high);
        let mut b = Browser::open(&door, form, size, density, HashMap::new());
        b.runs(&mut t);
        taps(&mut b, &up, "guest:code");
        b.types("made-up");
        b.enters();
        b.runs(&mut t);
        b.types("Rin");
        b.enters();
        b.runs(&mut t);
        let main: Vec<i32> = monsters(&b).into_iter().cycle().take(40).collect();
        let text =
            format!("#main\n{}\n#extra\n!side\n", main.iter().map(i32::to_string).collect::<Vec<_>>().join("\n"));
        let save = lounge_wire::DeckSave { id: None, name: "The host's deck".into(), text, library: None, from: None };
        host(&mut t, LoungeWire::DeckSave(save));
        let kept = t.window.hands.app.held::<Client>().unwrap().decks[0].id.clone();
        host(&mut t, LoungeWire::Ready(Ready { deck: kept }));
        b.runs(&mut t);

        taps(&mut b, &up, "guest:screen:1");
        taps(&mut b, &up, "decks:code");
        let ids = main.iter().map(|id| CardId(*id)).collect();
        b.types(&deck_exports::ydke_encode(&Deck { main: ids, extra: vec![], side: vec![] }));
        taps(&mut b, &up, "decks:add");
        b.runs(&mut t);
        taps(&mut b, &up, "decks:upload");
        taps(&mut b, &up, "decks:file:0");
        b.runs(&mut t);
        assert!(b.asked.contains(&Asks::Choose) && b.asked.iter().any(|a| matches!(a, Asks::Save { .. })));
        for what in ["guest:screen:0", "lounge:go:0", "lounge:sit:1", "lounge:waits:3", "lounge:ready:0"] {
            taps(&mut b, &up, what);
            b.runs(&mut t);
        }
        assert_eq!(b.screen(), Screen::Table, "{:?}", b.said());
        taps(&mut b, &up, "duel:dice:1");
        b.runs(&mut t);
        assert_eq!(b.sent("opening-roll"), 1, "the dice are thrown");
        taps(&mut b, &up, "guest:log");
        taps(&mut b, &up, "duel:say");

        turned(&mut b, shape(high, wide));
        taps(&mut b, &lying, "duel:tab:1");
        taps(&mut b, &lying, "duel:say");
        turned(&mut b, shape(wide, high));
        rolls(&mut t, &mut b);
        taps(&mut b, &up, "guest:log");
        b.hands.clock += 5_000;
        b.hands.dispatch(Input::Tick);
        b.hands.lay_out();
        // The last card of the hand, carried to the middle of the field.
        let uid = b.duels().state().unwrap().seats[1].hand[4];
        let place = |what: &str| up.iter().find(|p| p.0 == what).map(|p| (p.1 * density, p.2 * density)).unwrap();
        let (from, to) = (place("the hand"), place("the field"));
        let within = |b: &Browser, (x, y): (f32, f32)| {
            let r = b.hands.page.whole(&format!("duel:card:{uid}")).unwrap();
            let m = 6.0 * density;
            assert!(x - m >= r[0] && x + m <= r[2] && y - m >= r[1] && y + m <= r[3], "{x}, {y} of {r:?}, {density}");
        };
        within(&b, from);
        b.hands.drag(from, to, 8);
        b.runs(&mut t);
        b.hands.clock += 900;
        b.hands.dispatch(Input::Tick);
        b.hands.lay_out();
        let field = Some(Place::zone(1, ZoneKind::Monster, 2));
        assert_eq!(b.duels().state().unwrap().place_of(uid), field, "{wide} by {high}");
        within(&b, to);
        let all = (up.len(), lying.len());
        assert_eq!(all, (16, 2), "each place of the table is asked for");
    }
}

/// An attack at a room's table says what it comes to by the numbers on the cards, as one at a table of one's own does: to whoever it
/// falls on, once, with nothing to press for the other player.
#[test]
fn an_attack_says_what_it_comes_to_and_is_settled_by_one_press() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    mine(&mut b, DuelAction::EndTurn);
    b.runs(&mut t);
    // One whose attack comes to anything, whatever they drew.
    let hits = |code: Option<i32>| {
        code.and_then(|code| b.hands.app.builder.cards.by_id(CardId(code))?.atk).is_some_and(|atk| atk > 0)
    };
    let hand = ash.update().view.seats[0].hand.clone();
    let theirs = hand.iter().find(|card| hits(card.code)).expect("a card with ATK").reference;
    let to = Place::zone(0, ZoneKind::Monster, 3);
    let pos = Some(CardPosition::FaceUpAtk);
    intent(&ash, DuelAction::Move(Move { uid: theirs, to, pos, how: None, over: false }));
    intent(&ash, DuelAction::Phase(Phase { phase: DuelPhase::Battle }));
    b.runs(&mut t);
    let life = |b: &Browser| b.duels().state().unwrap().seats[1].lp;
    assert!(!b.has("duel:battle:apply") && life(&b) == 8_000);
    let attacks = |b: &mut Browser, t: &mut Table| {
        intent(&ash, DuelAction::Attack(Attack { seat: 0, attacker: theirs, target: None }));
        b.runs(t);
    };
    attacks(&mut b, &mut t);
    let code = b.duels().state().unwrap().card(theirs).unwrap().code;
    let atk = b.hands.app.builder.cards.by_id(CardId(code)).unwrap().atk.unwrap();
    assert!(b.says(&format!("Apply {atk} to Mira")), "{:?}", b.said());
    b.click("duel:battle:apply");
    b.runs(&mut t);
    assert_eq!(life(&b), 8_000 - atk);
    assert!(!b.has("duel:battle:apply"), "it is done: {:?}", b.said());
    // Let go of, it is not asked again however the table is sent.
    attacks(&mut b, &mut t);
    b.click("duel:battle:no");
    intent(&ash, DuelAction::Chat(Chat { seat: 0, text: "go on".into() }));
    b.runs(&mut t);
    assert!(!b.has("duel:battle:apply") && life(&b) == 8_000 - atk, "{:?}", b.said());
    // The box for a move offers the same first, for whoever has no mouse.
    attacks(&mut b, &mut t);
    b.hands.dispatch(Input::Key("slash", false, false, false));
    b.hands.dispatch(Input::Key("down", false, false, false));
    b.enters();
    b.runs(&mut t);
    assert_eq!(life(&b), 8_000 - 2 * atk, "{:?}", b.said());
}

/// The box for a move says on a phone what to tap, and nothing of a microphone: the page has none.
#[test]
fn the_box_on_a_phone_says_nothing_of_a_microphone() {
    let (mut t, _door, mut b, ash) = dealt(PHONE);
    roll(&mut t, &mut b, &ash);
    b.hands.dispatch(Input::Key("slash", false, false, false));
    b.runs(&mut t);
    assert!(b.says("Tap a row to make it") && !b.says("microphone"), "{:?}", b.said());
}

/// Over a slow line what was asked is said to be on its way, once it has waited two seconds and until it is answered.
#[test]
fn what_waits_for_its_answer_is_said_to_be_on_its_way() {
    let (mut t, _door, mut b, ash) = dealt(DESK);
    roll(&mut t, &mut b, &ash);
    let said = |b: &Browser| b.says("That is on its way");
    b.hears_nothing = true;
    b.hands.dispatch(Input::Key("d", false, false, false));
    b.runs(&mut t);
    pass(1_900);
    b.runs(&mut t);
    assert!(!said(&b), "a quick line says nothing of it");
    pass(200);
    b.runs(&mut t);
    assert!(said(&b), "{:?}", b.said());
    b.hears_nothing = false;
    b.cut(true);
    b.runs(&mut t);
    b.told(Answer::Time);
    b.runs(&mut t);
    assert!(!said(&b) && b.duels().state().unwrap().seats[1].hand.len() == 6, "{:?}", b.said());
}

/// In a low window the chain has no room for how it resolves, so after the other player's pass that is said over the table, and pressed
/// there; where it has the room it says it itself.
#[test]
fn a_chain_in_a_low_window_says_how_it_goes_on() {
    for (height, over) in [(800, false), (600, true)] {
        let (mut t, _door, mut b, ash) = dealt((Form::Desk, (1280, height), 1.0));
        roll(&mut t, &mut b, &ash);
        assert!(!b.has("duel:net:resolve"));
        let note = "a made-up effect";
        mine(&mut b, DuelAction::ChainAdd(ChainAdd { seat: 1, uid: None, note: note.into(), targets: Vec::new() }));
        b.runs(&mut t);
        assert!(b.says("Waiting for Ash to respond") && !b.has("duel:net:resolve"), "{height}: {:?}", b.said());
        intent(&ash, DuelAction::Answer(neue_core::duel::action::Answer { seat: 0, respond: false }));
        b.runs(&mut t);
        assert_eq!(
            (b.has("duel:net:resolve"), b.says("Q resolves the chain")),
            (over, over),
            "{height}: {:?}",
            b.said()
        );
        assert!(over || b.says("Q resolves"), "{:?}", b.said());
        if over {
            b.click("duel:net:resolve");
            b.runs(&mut t);
            assert!(b.duels().state().unwrap().chain.is_empty() && !b.has("duel:net:resolve"), "{:?}", b.said());
        }
    }
}

/// How much of the other player's moves waits is chosen in the room by whoever has a seat, kept in their browser, and told to the
/// host alone.
#[test]
fn how_much_waits_is_chosen_in_the_room() {
    for shape in [DESK, (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let (mut t, _door, mut b, ash) = seated(shape, 1);
        assert!(b.says("When the other player moves"), "{:?}", b.said());
        ash.told();
        b.click("lounge:waits:3");
        b.runs(&mut t);
        assert_eq!(b.hands.app.settings().duel.windows, "always");
        assert!(b.kept[guest::PREFS].contains("always"), "{:?}", b.kept);
        b.click("lounge:ready:0");
        b.runs(&mut t);
        assert_eq!(b.sent(r#""windows":"always""#), 1, "{:?}", b.asked);
        assert!(!format!("{:?}", ash.told().0).contains("always"), "the other player is not told");
        roll(&mut t, &mut b, &ash);
    }
    // Who only watches has nothing that waits.
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    let ash = Friend::at(&door, 1, "Ash");
    ash.says(&LoungeWire::Create(Create { name: "Locals".into() }));
    b.runs(&mut t);
    b.click("lounge:go:0");
    b.runs(&mut t);
    assert!(!b.says("When the other player moves"), "{:?}", b.said());
}

/// Safari takes away what a page kept once a week went by without a visit (B1474). The door's cookie is left: they are who they were,
/// with no name to type, and their decks are there. Let go of, they are asked for a name as anybody is.
#[test]
fn a_friend_whose_browser_forgot_them_is_known_by_the_doors_cookie() {
    let (mut t, door) = opened();
    let mut b = come_in(&mut t, &door, DESK);
    let text = deck(&b);
    b.told(Answer::File("Mine.ydk".into(), text));
    b.runs(&mut t);
    let (was, cookie) = (b.client().member().unwrap().id.clone(), b.cookie.clone());
    assert_eq!(cookie, b.kept.get(TOKEN).cloned());
    b.cut(true);
    let comes = |t: &mut Table, let_in: bool| {
        let mut b = Browser::open(&door, DESK.0, DESK.1, DESK.2, HashMap::new());
        (b.cookie, b.let_in) = (cookie.clone(), let_in);
        b.runs(t);
        b
    };
    // Their passcode is known still, or was changed meanwhile.
    for let_in in [true, false] {
        let mut b = comes(&mut t, let_in);
        if !let_in {
            assert!(b.says("Type the passcode"), "{:?}", b.said());
            b.types("made-up");
            b.enters();
            b.runs(&mut t);
        }
        assert_eq!(b.screen(), Screen::Lobby, "{:?}", b.said());
        let me = b.client().member().unwrap();
        assert_eq!((&me.id, me.nick.as_str()), (&was, "Mira"));
        assert!(b.client().decks.len() == 1 && b.kept.contains_key(TOKEN), "and the page keeps it again");
        b.cut(true);
    }
    t.window.hands.app.with(|center: &mut Center, app| center.lets_go(app, &was)).unwrap();
    let mut b = comes(&mut t, true);
    assert!(b.says("Your name here"), "{:?}", b.said());
    b.types("Mira");
    b.enters();
    b.runs(&mut t);
    assert_ne!(b.client().member().unwrap().id, was, "somebody new");
    assert!(b.client().decks.is_empty() && b.cookie != cookie, "whom the cookie names from now on");
}

fn key(b: &mut Browser, key: &str) {
    b.hands.clock += 500;
    b.hands.dispatch(Input::Key(key, false, false, false));
    b.hands.lay_out();
}

/// Whoever writes to the room as the duel begins has the table's keys, and their words are there when they come back to them.
#[test]
fn a_duel_that_begins_takes_the_keys_from_the_rooms_line() {
    let (mut t, _door, mut b, ash) = seated(DESK, 1);
    b.click("lounge:ready:0");
    b.click("lounge:line");
    b.types("Good lu");
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Table);
    assert_eq!(b.hands.shell.field(&b.hands.app), None);
    roll(&mut t, &mut b, &ash);
    key(&mut b, "d");
    b.runs(&mut t);
    assert_eq!(b.duels().state().unwrap().seats[1].hand.len(), 6);
    b.click("guest:screen:0");
    assert_eq!(b.hands.shell.field(&b.hands.app), Some("Good lu"));
}

/// What a reader is told the keys are on, by its name.
fn on(b: &Browser) -> Option<String> {
    let page = b.hands.page.said();
    let on = b.hands.shell.reads_on(&b.hands.app, &b.hands.page).or_else(|| b.hands.page.caret_name());
    page.focused(on.as_deref()).and_then(|id| page.find(id)).map(|said| said.name.clone())
}

/// Whoever plays by ear at a friend's table goes to a card by the arrows and from there into the command box, and hears where they are;
/// they came to their seat by Tab, past the page's own buttons.
#[test]
fn the_table_is_walked_and_written_to_by_ear() {
    let (mut t, _door, mut b, ash) = seated(DESK, 1);
    b.hands.app.listened = true;
    for _ in 0..40 {
        if on(&b).is_some_and(|on| on.starts_with("Use, ")) {
            break;
        }
        key(&mut b, "tab");
    }
    assert!(on(&b).is_some_and(|on| on.starts_with("Use, ")), "{:?}", on(&b));
    key(&mut b, "enter");
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Table);
    roll(&mut t, &mut b, &ash);
    key(&mut b, "down");
    let card = on(&b).expect("a card");
    assert!(card.ends_with(", in hand, 1 of 5"), "{card}");
    key(&mut b, "slash");
    assert_eq!(on(&b).as_deref(), Some("Type a move, or ask"));
    key(&mut b, "escape");
    assert_eq!(on(&b), Some(card));
}

/// What a reader is told of the page, every word of it.
fn told(b: &Browser) -> Vec<String> {
    let page = b.hands.page.said();
    let words = |said: &neue_kit::reader::Said| {
        [Some(said.name.clone()), said.more.clone(), said.value.clone(), said.also.clone()].into_iter().flatten()
    };
    page.all().into_iter().flat_map(words).chain(b.hands.app.aloud.said().into_iter().map(|said| said.name)).collect()
}

/// A reader hears what the seat may see and no more: the names of the other hand, of a card they have Set and of their deck are in
/// nothing it is told, and neither player's in what a watcher is told in a room whose hands stay the players' own.
#[test]
fn no_card_is_named_to_a_reader_that_the_seat_may_not_see() {
    let (mut t, door, mut b, ash) = seated(DESK, 1);
    // No card of the one deck is in the other, so that a name says whose it is.
    let all = monsters(&b);
    let (own, theirs) = all.split_at(all.len() / 2);
    let forty = |ids: &[i32]| ids.iter().copied().cycle().take(40).collect::<Vec<_>>();
    ash.deck(&forty(theirs));
    let lines: Vec<String> = forty(own).iter().map(i32::to_string).collect();
    b.told(Answer::File("Own.ydk".into(), format!("#main\n{}\n#extra\n!side\n", lines.join("\n"))));
    b.runs(&mut t);
    let mut kept = ash.told().0.into_iter().filter_map(|w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None });
    ash.says(&LoungeWire::Ready(Ready { deck: kept.next_back().unwrap() }));
    let room = b.client().lounge.rooms[0].id.clone();
    let set = RoomSet { room, ai: None, public_only: Some(true), best_of: None, legal_only: None, ai_strength: None };
    // The host's alone to set.
    t.window.hands.app.with(|host: &mut Client, _| host.ask(LoungeWire::RoomSet(set)));
    b.runs(&mut t);
    assert!(b.client().lounge.rooms[0].public_only);
    let mine = b.client().decks.iter().position(|deck| deck.name == "Own").unwrap();
    b.click(&format!("lounge:ready:{mine}"));
    let mut w = come_in_as(&mut t, &door, "Kim");
    w.click("lounge:go:0");
    for page in [&mut b, &mut w] {
        page.hands.app.listened = true;
        page.runs(&mut t);
    }
    assert_eq!((b.screen(), w.screen()), (Screen::Table, Screen::Table));
    roll(&mut t, &mut b, &ash);
    let pool: HashMap<i32, String> =
        b.hands.app.builder.cards.cards().iter().map(|card| (card.id.0, card.name.clone())).collect();
    let named = |ids: &[i32]| ids.iter().map(|id| pool[id].clone()).collect::<Vec<_>>();
    let (own, theirs) = (named(own), named(theirs));
    let hears = |page: &Browser, names: &[String]| {
        let told = told(page);
        names.iter().filter(|name| told.iter().any(|words| words.contains(*name))).cloned().collect::<Vec<_>>()
    };
    let nobody = |page: &Browser, names: &[String]| assert_eq!(hears(page, names), Vec::<String>::new());
    // Everything there is to stand on is stood on, so that the card read beside the table is each of them in turn.
    let mut walks = |t: &mut Table| {
        for page in [&mut b, &mut w] {
            page.runs(t);
            for way in ["up", "up", "up", "right", "right", "down", "down", "left", "down", "down", "right", "down"] {
                key(page, way);
                nobody(page, &theirs);
            }
        }
        nobody(&w, &own);
        assert!(!hears(&b, &own).is_empty(), "one's own hand is heard");
    };
    walks(&mut t);
    let uid = ash.update().view.seats[0].hand[0].reference;
    let to = Place::zone(0, ZoneKind::Monster, 2);
    let down = Some(CardPosition::FaceDownDef);
    intent(&ash, DuelAction::Move(Move { uid, to, pos: down, how: None, over: false }));
    walks(&mut t);
    for page in [&b, &w] {
        let set = |words: &String| {
            ["A hidden card, face-down, ", "a card never shown, Set, "].iter().any(|one| words.starts_with(one))
        };
        assert!(told(page).iter().any(set), "{:?}", told(page));
    }
}

/// By keys alone from the decks to the table, past a field on the way: the table's keys are the table's.
#[test]
fn a_field_passed_on_the_way_does_not_keep_the_tables_keys() {
    let (mut t, _door, mut b, ash) = seated(DESK, 1);
    b.hands.app.listened = true;
    let goes = |b: &mut Browser, name: &str| {
        for _ in 0..60 {
            key(b, "tab");
            if on(b).is_some_and(|on| on.starts_with(name)) {
                return;
            }
        }
        panic!("Tab never comes to {name}");
    };
    goes(&mut b, "Decks");
    key(&mut b, "enter");
    goes(&mut b, "Paste");
    goes(&mut b, "Lobby");
    key(&mut b, "enter");
    goes(&mut b, "Use, ");
    key(&mut b, "enter");
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Table);
    roll(&mut t, &mut b, &ash);
    key(&mut b, "d");
    b.runs(&mut t);
    assert_eq!(b.duels().state().unwrap().seats[1].hand.len(), 6, "{:?}", on(&b));
}
