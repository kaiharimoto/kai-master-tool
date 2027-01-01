//! The Lounge's page in a friend's browser, against the host's own window: what it asks done is done, and told.

#![allow(clippy::missing_panics_doc, clippy::unwrap_used)]

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};

use neue_core::duel::action::{DuelAction, GoFirst, OpeningRoll};
use neue_core::duel::lounge::lounge_wire::{self, Create, Enter, LoungeWire, Ready, RoomSet, Sit};
use neue_core::duel::net::duel_wire::Wire;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::lounge::center::{self, PASSCODE};
use neue_pages::lounge::client::Client;
use neue_pages::lounge::guest::{self, Answer, Asks, Guest, Screen, TOKEN};
use neue_pages::pages::duel::duels::Duels;
use neue_store::secrets::Secrets;

use super::hands::Hands;
use super::lounge::{Door, Friend};
use super::table::Table;

thread_local! {
    /// The wall's clock of every browser here, which moves only as one waits or a test says so.
    static WALL: Cell<i64> = const { Cell::new(1_000_000) };
}

pub fn pass(ms: i64) {
    WALL.set(WALL.get() + ms);
}

/// A browser: its window, what it keeps, and its socket. The door between is this test's: the passcode is "made-up".
#[allow(clippy::struct_excessive_bools)] // Facts of the line, each set alone.
pub struct Browser {
    pub hands: Hands,
    pub door: Door,
    pub kept: HashMap<&'static str, String>,
    pub let_in: bool,
    /// The number of its socket, and what comes on it.
    pub socket: Option<(u64, Receiver<Option<String>>)>,
    /// Everything asked of it that this test may want to know.
    pub asked: Vec<Asks>,
    pub waits: Vec<i64>,
    /// Whether a socket can be opened at all.
    pub reaches: bool,
    /// A line that is dead and not known to be, as a phone's is that slept: what the page says goes nowhere, or what comes for it.
    pub says_nothing: bool,
    pub hears_nothing: bool,
    /// A line where a socket is asked for and nothing ever comes of it, as a browser waits for minutes on one that carries nothing.
    pub hangs: bool,
    /// What the door had it keep, which no script reads.
    pub cookie: Option<String>,
}

impl Browser {
    pub fn open(door: &Door, form: Form, size: (i32, i32), density: f32, kept: HashMap<&'static str, String>) -> Self {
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

    pub fn told(&mut self, answer: Answer) {
        guest::answered(&mut self.hands.app, answer);
        self.hands.lay_out();
    }

    /// What it asked done, and what came to it told, until there is neither.
    pub fn runs(&mut self, t: &mut Table) {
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

    pub fn does(&mut self, ask: Asks) {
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
    pub fn cut(&mut self, known: bool) {
        if let Some((id, _)) = self.socket.take()
            && known
        {
            self.door.house().gone(id);
        }
        self.told(Answer::Closed(0));
    }

    pub fn has(&self, name: &str) -> bool {
        self.hands.page.press_at(name).is_some()
    }

    /// Whether it stands there and cannot be pressed.
    pub fn off(&self, name: &str) -> bool {
        self.hands.page.presses().into_iter().find(|(press, _)| press.name == name).unwrap().0.off
    }

    /// How often this was sent to the host.
    pub fn sent(&self, words: &str) -> usize {
        self.asked.iter().filter(|a| matches!(a, Asks::Send(s) if s.contains(words))).count()
    }

    pub fn press(&mut self, name: &str, button: Button) {
        let r = self.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}: {:?}", self.said()));
        let at = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.hands.dispatch(Input::Moved(at.0, at.1));
        self.hands.dispatch(Input::Pressed(at.0, at.1, button, false));
        self.hands.clock += 40;
        self.hands.dispatch(Input::Released(at.0, at.1, button));
        self.hands.clock += 1_000;
    }

    pub fn click(&mut self, name: &str) {
        self.press(name, Button::Primary);
    }

    pub fn types(&mut self, words: &str) {
        self.hands.dispatch(Input::Typed(words));
    }

    pub fn enters(&mut self) {
        self.hands.dispatch(Input::Key("enter", false, false, false));
    }

    pub fn said(&self) -> Vec<String> {
        self.hands.page.readings().into_iter().map(|r| r.value).collect()
    }

    pub fn says(&self, words: &str) -> bool {
        self.said().iter().any(|said| said.contains(words))
    }

    pub fn screen(&self) -> Screen {
        self.hands.app.held::<Guest>().unwrap().screen
    }

    pub fn client(&self) -> &Client {
        self.hands.app.held::<Client>().unwrap()
    }

    pub fn duels(&self) -> &Duels {
        self.hands.app.held::<Duels>().unwrap()
    }
}

/// Sam's window with the Lounge open.
pub fn opened() -> (Table, Door) {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let door = Door::default();
    let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
    secrets.put(PASSCODE, "made-up").unwrap();
    center::opened_by(&mut t.window.hands.app, Box::new(door.clone()), secrets);
    t.window.hands.app.update_settings(|s| s.lounge.nick = "Sam".into());
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:3");
    t.click("loungedesk:open");
    (t, door)
}

pub const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1280, 800), 1.0);

/// A friend come in as `Mira` through the passcode and a name.
pub fn come_in(t: &mut Table, door: &Door, (form, size, density): (Form, (i32, i32), f32)) -> Browser {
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

pub fn monsters(b: &Browser) -> Vec<i32> {
    b.hands.app.builder.cards.cards().iter().filter(|c| c.type_name == "Effect Monster").map(|c| c.id.0).collect()
}

/// Forty of the cards, three at most of each, and two of what is left to side: legal.
pub fn deck(b: &Browser) -> String {
    let some = monsters(b);
    let main: Vec<String> = (0..40).map(|i| some[i % some.len()].to_string()).collect();
    let side: Vec<String> = (40..42).map(|i| some[i % some.len()].to_string()).collect();
    format!("#main\n{}\n#extra\n!side\n{}\n", main.join("\n"), side.join("\n"))
}

/// The two of them at one room's table, Ash through the wire alone and ready; their duel is on.
pub fn dealt(shape: (Form, (i32, i32), f32)) -> (Table, Door, Browser, Friend) {
    let (mut t, door, mut b, ash) = seated(shape, 1);
    b.click("lounge:ready:0");
    b.runs(&mut t);
    assert_eq!(b.screen(), Screen::Table, "a duel that begins is gone to: {:?}", b.said());
    (t, door, b, ash)
}

/// The same before the friend is ready, in a match of `games`.
pub fn seated(shape: (Form, (i32, i32), f32), games: i32) -> (Table, Door, Browser, Friend) {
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

pub fn intent(friend: &Friend, action: DuelAction) {
    let wire = Wire::Intent(neue_core::duel::net::duel_wire::Intent::new(1, vec![action], false));
    friend.says(&LoungeWire::Table(lounge_wire::Table { wire }));
}

pub fn mine(b: &mut Browser, action: DuelAction) {
    b.hands.app.with(|duels: &mut Duels, app| duels.do_one(app, action));
    b.hands.dispatch(Input::Tick);
}

pub fn roll(t: &mut Table, b: &mut Browser, ash: &Friend) {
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
