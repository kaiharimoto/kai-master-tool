//! The best of three as the host plays it from the window at the desk: everything in the lobby is come to, by the wheel, by a finger and
//! by the keys alone, at a small window and a large one. Between two games the siding board is taller than the lobby's own box, and the
//! match stood still where that did not scroll (B1829).

#![allow(clippy::unwrap_used)]

use neue_pages_common as common;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use common::lounge::{Door, Friend};
use common::table::Table;
use neue_core::duel::action::{Concede, DuelAction, GoFirst, OpeningRoll};
use neue_core::duel::lounge::lounge_wire::{Enter, LoungeWire, Ready, Side, Sit, Table as TableWire};
use neue_core::duel::net::duel_wire::{Intent, Wire};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::lounge::center::{self, PASSCODE, TUNNEL};
use neue_pages::lounge::client::Client;
use neue_store::secrets::Secrets;

/// How the host gets about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Wheel,
    Finger,
    Keys,
}

/// What the presses of the lobby's own are called by.
const LOBBY: &str = "lounge:";

struct Host {
    t: Table,
    _door: Door,
    mira: Friend,
    by: By,
}

impl Host {
    /// The host in a room of theirs with Mira across from them, both decks brought, a best of three.
    fn new(size: (i32, i32), by: By) -> (Self, String) {
        let mut t = Table::bare(Form::Desk, size, 1.0);
        let door = Door::default();
        let secrets = Secrets::new(t.window.hands.app.folder.clone().unwrap(), None);
        secrets.put(PASSCODE, "made-up").unwrap();
        secrets.put(TUNNEL, "a-token").unwrap();
        center::opened_by(&mut t.window.hands.app, Box::new(door.clone()), secrets);
        let ids: Vec<CardId> =
            t.window.hands.app.builder.cards.cards().iter().filter(|c| !c.is_extra_deck()).map(|c| c.id).collect();
        let mine = Deck { main: ids[..40].to_vec(), side: ids[40..43].to_vec(), ..Deck::default() };
        let library = t.window.hands.app.library.as_deref().unwrap();
        neue_store::decks::save(library, "mine", "Mine", &mine, None, "", 2).unwrap();
        t.window.hands.app.with(|webs: &mut neue_pages::webs::Webs, app| webs.reread(app));
        t.click("duel:bar:new");
        for press in ["duel:setup:who:3", "duel:setup:where:3", "loungedesk:open"] {
            if t.window.has(press) {
                t.click(press);
            }
        }
        let mira = Friend::at(&door, 1, "Mira");
        let mut host = Host { t, _door: door, mira, by };
        host.ticks();
        host.presses("lounge:name");
        host.t.window.hands.dispatch(Input::Typed("Locals"));
        host.t.still();
        host.presses("lounge:make");
        let room = host.client().room().expect("in the room made").id.clone();
        host.mira.says(&LoungeWire::Enter(Enter { room: Some(room) }));
        host.mira.says(&LoungeWire::Sit(Sit { seat: 1, room: None }));
        host.mira.deck(&ids[..40].iter().map(|id| id.0).collect::<Vec<_>>());
        host.ticks();
        let deck = |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None };
        let deck = host.mira.told().0.into_iter().find_map(deck).expect("her deck was kept");
        host.presses("lounge:sit:0");
        host.t.click("loungedesk:bring");
        host.presses("lounge:best:1");
        host.ticks();
        assert_eq!(host.client().room().unwrap().best_of, 3);
        (host, deck)
    }

    fn client(&self) -> &Client {
        self.t.window.hands.app.held::<Client>().unwrap()
    }

    fn ticks(&mut self) {
        for _ in 0..3 {
            self.t.window.hands.dispatch(Input::Tick);
        }
        self.t.still();
    }

    fn until(&mut self, what: &str, done: impl Fn(&Client) -> bool) {
        let begun = Instant::now();
        while !done(self.client()) {
            assert!(begun.elapsed() < Duration::from_mins(1), "{what} never came: {:?}", self.t.window.said());
            std::thread::sleep(Duration::from_millis(50));
            self.ticks();
        }
    }

    /// Where a press of the lobby can be seen whole, and the box it stands in; none while it is cut.
    fn seen(&self, name: &str) -> Option<[f32; 4]> {
        let page = &self.t.window.hands.page;
        let boxes = page.targets("scroll:");
        let of = boxes.iter().find(|(list, _)| list.contains("lobby"))?.1;
        let at = page.press_at(name)?;
        // One taller than the box is never whole in it.
        let least = (at[3] - at[1]).min(of[3] - of[1]).max(8.0);
        let (top, bottom) = (at[1].max(of[1]), at[3].min(of[3]));
        (bottom - top >= least - 0.5).then_some([at[0], top, at[2], bottom])
    }

    /// The middle of the lobby as it stands in the window.
    fn middle(&self) -> (f32, f32) {
        let boxes = self.t.window.hands.page.targets("scroll:");
        let of = boxes.iter().find(|(list, _)| list.contains("lobby")).expect("the lobby").1;
        (f32::midpoint(of[0], of[2]), f32::midpoint(of[1], of[3]))
    }

    /// What is called `name` come to, by the host's own way: where it is then. None where there is no coming to it.
    fn comes_to(&mut self, name: &str) -> Option<[f32; 4]> {
        if self.by == By::Keys {
            for _ in 0..200 {
                let hands = &self.t.window.hands;
                if hands.shell.reads_on(&hands.app, &hands.page).as_deref() == Some(name) {
                    return self.seen(name);
                }
                self.t.key("tab");
            }
            return None;
        }
        let (x, y) = self.middle();
        for turn in 0..90 {
            // To the top of it, and then down it.
            let down = turn >= 8;
            if let Some(at) = self.seen(name).filter(|_| down) {
                return Some(at);
            }
            if self.by == By::Wheel {
                self.t.wheel((x, y), if down { 1.0 } else { -20.0 });
            } else {
                let by = if down { -60.0 } else { 200.0 };
                self.t.window.hands.drag((x, y), (x, y + by), 12);
                self.t.still();
            }
        }
        None
    }

    fn presses(&mut self, name: &str) {
        let at = self.comes_to(name).unwrap_or_else(|| panic!("no coming to {name} by {:?}", self.by));
        let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
        match self.by {
            // The keys that come to a field are in it.
            By::Keys if name == "lounge:name" => {}
            By::Keys => self.t.key("enter"),
            By::Finger => self.t.window.hands.tap((x, y)),
            By::Wheel => self.t.window.click_at((x, y), Button::Primary),
        }
        self.t.still();
    }

    /// Everything in the lobby that can be pressed is come to; of a pile's cards the first and the last.
    fn comes_to_all(&mut self, when: &str) {
        let mut names: Vec<String> = Vec::new();
        for (press, _) in self.t.window.hands.page.presses() {
            if !press.name.starts_with(LOBBY) || press.off {
                continue;
            }
            let pile =
                |name: &str| name.starts_with("lounge:pile:").then(|| name.rsplit_once(':').unwrap().0.to_string());
            let of = pile(&press.name);
            if of.is_some()
                && names.len() > 1
                && of == pile(&names[names.len() - 1])
                && of == pile(&names[names.len() - 2])
            {
                names.pop();
            }
            names.push(press.name.clone());
        }
        assert!(names.len() > 8, "{when}: {names:?}");
        let missed: BTreeSet<&String> = names.iter().filter(|name| self.comes_to(name).is_none()).collect();
        assert!(missed.is_empty(), "{when}, by {:?}, there is no coming to {missed:?}", self.by);
    }

    /// Both throw until one may choose, and whoever it is goes first.
    fn rolls(&mut self) {
        for _ in 0..50 {
            let Some(opening) = self.t.state().opening.clone().filter(|o| o.first.is_none()) else { return };
            let roll = |seat| DuelAction::OpeningRoll(OpeningRoll { seat, values: vec![], toss: None });
            match opening.winner {
                None => {
                    self.t.duels(|d, app| assert!(d.do_one(app, roll(0))));
                    self.hers(roll(1));
                }
                Some(0) => self.t.duels(|d, app| {
                    d.do_one(app, DuelAction::GoFirst(GoFirst { seat: 0, first: true }));
                }),
                Some(seat) => self.hers(DuelAction::GoFirst(GoFirst { seat, first: false })),
            }
            self.ticks();
        }
        panic!("nobody won the roll");
    }

    fn hers(&self, action: DuelAction) {
        self.mira.says(&LoungeWire::Table(TableWire { wire: Wire::Intent(Intent::new(1, vec![action], false)) }));
    }

    /// The game on the table given up by one of the two, and the lobby opened over the table.
    fn gives_up(&mut self, loser: i32) {
        let gives = DuelAction::Concede(Concede { seat: loser });
        if loser == 0 {
            self.t.duels(|d, app| assert!(d.do_one(app, gives)));
        } else {
            self.hers(gives);
        }
        self.ticks();
    }

    fn opens_the_lobby(&mut self) {
        if !self.t.window.hands.app.dialog_open() {
            self.t.click("duel:bar:table");
            self.t.choose("The Lounge's lobby\u{2026}");
            self.ticks();
        }
    }

    /// Both side for the next game, the host from the board in the lobby.
    fn sides(&mut self) {
        self.until("siding", |c| c.room().is_some_and(neue_core::duel::lounge::rooms::Room::siding));
        let hers = |w| if let LoungeWire::Siding(s) = w { Some(s) } else { None };
        let hers = self.mira.told().0.into_iter().rev().find_map(hers).expect("she is asked to side");
        assert!(self.t.window.says("Side your deck in the lobby for the next game."), "{:?}", self.t.window.said());
        self.t.click("duel:over:lobby");
        self.ticks();
        let list = |host: &Self| host.t.window.hands.page.scroll("scroll:dialog:lobby").expect("the lobby").0;
        assert_eq!(list(self), 0, "a new board begins at its top");
        let top = |name: &str| self.t.window.hands.page.whole(name).expect(name)[1];
        assert!(top("scroll:dialog:lobby") < top("loungedesk:bring"), "and the room stands first");
        self.comes_to_all("between two games");
        self.presses("lounge:pile:0:0");
        self.presses("lounge:pile:2:0");
        self.presses("lounge:side:done");
        self.ticks();
        self.mira.says(&LoungeWire::Side(Side { main: hers.main, extra: hers.extra, side: hers.side, first: None }));
        self.until("the next game", |c| c.room().is_some_and(|r| r.playing));
        self.rolls();
    }
}

/// A match of two games played by the window alone, ended, and its room closed.
fn plays(size: (i32, i32), by: By) {
    let (mut host, hers) = Host::new(size, by);
    host.comes_to_all("before the match");
    host.presses("lounge:ready:0");
    host.mira.says(&LoungeWire::Ready(Ready { deck: hers }));
    host.ticks();
    host.rolls();
    host.opens_the_lobby();
    host.comes_to_all("while the duel is on");
    host.t.click("loungedesk:done");
    // The loser chooses who goes first: that is asked on the board too.
    host.gives_up(0);
    host.sides();
    assert_eq!(host.client().room().unwrap().score.as_ref().unwrap().games, 1);
    host.opens_the_lobby();
    host.presses("lounge:end");
    host.ticks();
    assert!(!host.client().room().unwrap().playing, "the match is ended");
    host.presses("lounge:close");
    host.ticks();
    assert!(host.client().room().is_none() && host.client().lounge.rooms.is_empty(), "and the room closed");
}

#[test]
fn a_match_is_played_by_the_wheel_at_a_small_window() {
    plays((1280, 720), By::Wheel);
}

#[test]
fn a_match_is_played_by_the_wheel_at_a_large_window() {
    plays((1920, 1080), By::Wheel);
}

#[test]
fn a_match_is_played_by_a_finger_at_a_small_window() {
    plays((1280, 720), By::Finger);
}

#[test]
fn a_match_is_played_by_a_finger_at_a_large_window() {
    plays((1920, 1080), By::Finger);
}

#[test]
fn a_match_is_played_by_the_keys_at_a_small_window() {
    plays((1280, 720), By::Keys);
}

#[test]
fn a_match_is_played_by_the_keys_at_a_large_window() {
    plays((1920, 1080), By::Keys);
}

/// Written in the line at the lobby's foot, the lobby is read from its top by the wheel, and stays there: the field does not draw it back.
#[test]
fn the_lobby_is_read_away_from_the_line_that_is_written() {
    let (mut host, _) = Host::new((1280, 720), By::Wheel);
    host.presses("lounge:line");
    host.t.window.hands.dispatch(Input::Typed("one more"));
    host.t.still();
    let at = |host: &Host| host.t.window.hands.page.scroll("scroll:dialog:lobby").unwrap().0;
    assert!(at(&host) > 0 && host.t.window.says("one more"), "{:?}", host.t.window.said());
    let middle = host.middle();
    host.t.wheel(middle, -20.0);
    host.ticks();
    assert_eq!(at(&host), 0);
    // What is written next brings the line back into sight.
    host.t.window.hands.dispatch(Input::Typed("!"));
    host.t.still();
    assert!(at(&host) > 0 && host.seen("lounge:line").is_some());
}

/// The whole of a best of three, to its last game: won, lost and won, sided between each two.
#[test]
fn a_best_of_three_is_played_to_its_last_game() {
    let (mut host, hers) = Host::new((1280, 720), By::Wheel);
    host.presses("lounge:ready:0");
    host.mira.says(&LoungeWire::Ready(Ready { deck: hers }));
    host.ticks();
    host.rolls();
    for (loser, won) in [(1, [1, 0]), (0, [1, 1])] {
        host.gives_up(loser);
        host.sides();
        assert_eq!(host.client().room().unwrap().score.as_ref().unwrap().wins, won);
    }
    host.gives_up(1);
    host.until("the match's end", |c| c.room().is_some_and(|r| r.score.as_ref().is_some_and(|m| m.wins == [2, 1])));
    let said = host.t.window.said();
    assert!(said.iter().any(|w| w.ends_with("won the match, kai 2 \u{2013} 1 Mira.")), "{said:?}");
}
