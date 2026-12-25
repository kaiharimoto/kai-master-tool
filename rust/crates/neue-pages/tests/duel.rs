//! A whole duel on the page, played four times over: by a mouse, by the keys, by lines typed and by a finger. Each makes the
//! same moves, so each ends in the same log, to the byte.

use neue_pages_common as common;

use common::table::{NAMES, Table};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::layout::duel_layout::DuelSpot;
use neue_pages::desk::{Button, Holding};

/// What plays: each way of making a move.
trait Player {
    fn table(&mut self) -> &mut Table;
    /// A card of the hand onto the middle Monster Zone, face-up.
    fn summon(&mut self, uid: i32);
    /// A card of the hand face-down in the middle Spell & Trap Zone.
    fn set(&mut self, uid: i32);
    fn battle(&mut self);
    fn attack(&mut self, uid: i32, target: i32);
    /// The seat at the bottom loses 1,000 life points.
    fn lose(&mut self);
    fn bury(&mut self, uid: i32);
    fn activate(&mut self, uid: i32);
    fn resolve(&mut self);
    /// The top card of the seat's own GY back to its hand.
    fn take_back(&mut self, uid: i32);
    fn undo(&mut self);
    fn redo(&mut self);
    fn end(&mut self);
    /// Sits at the other seat.
    fn swap(&mut self);
    fn concede(&mut self);
}

/// The duel each of them plays, and what stands on the table after every move of it.
fn play(player: &mut impl Player) -> String {
    let t = player.table();
    let (mine, trap) = (t.held(0, true, 0), t.held(0, false, 0));
    player.summon(mine);
    assert_eq!(player.table().zone(0, ZoneKind::Monster, 2), Some(mine), "summoned to the middle");
    player.set(trap);
    assert_eq!(player.table().zone(0, ZoneKind::Spell, 2), Some(trap), "set in the middle");
    let set = player.table().log();
    player.undo();
    assert_eq!(player.table().zone(0, ZoneKind::Spell, 2), None, "taken back");
    player.redo();
    assert_eq!(player.table().log(), set, "and made again");
    player.end();
    assert_eq!((player.table().state().turn, player.table().state().active), (2, 1));
    player.swap();
    assert_eq!(player.table().bottom(), 1);
    let theirs = player.table().held(1, true, 0);
    player.summon(theirs);
    assert_eq!(player.table().zone(1, ZoneKind::Monster, 2), Some(theirs));
    player.battle();
    assert_eq!(player.table().state().phase, DuelPhase::Battle);
    player.attack(theirs, mine);
    player.lose();
    assert_eq!(player.table().state().seats[1].lp, 7_000);
    player.bury(theirs);
    assert_eq!(player.table().pile(1, PileKind::Gy), [theirs]);
    player.end();
    player.swap();
    assert_eq!((player.table().state().turn, player.table().bottom()), (3, 0));
    player.activate(trap);
    assert_eq!(player.table().state().chain.len(), 1);
    player.resolve();
    assert!(player.table().state().chain.is_empty());
    assert_eq!(player.table().pile(0, PileKind::Gy), [trap]);
    player.take_back(trap);
    assert!(player.table().hand(0).contains(&trap), "back in the hand");
    player.concede();
    let over = player.table().state().conceded;
    assert_eq!(over, Some(0), "{}", NAMES[0]);
    player.table().log()
}

/// A mouse, and what is pressed with it.
struct Mouse(Table);

impl Player for Mouse {
    fn table(&mut self) -> &mut Table {
        &mut self.0
    }

    /// A click reads the card, and its verbs stand beside it.
    fn summon(&mut self, uid: i32) {
        self.0.click_at(self.0.card(uid), Button::Primary);
        let summon = self.0.verb("Summon");
        self.0.click(&summon);
    }

    /// Dragged with Alt held, face-down.
    fn set(&mut self, uid: i32) {
        let seat = self.0.bottom();
        self.0.hold(Holding { alt: true, ..Holding::default() });
        self.0.carry(self.0.card(uid), self.0.at_zone(seat, ZoneKind::Spell, 2));
        self.0.hold(Holding::default());
    }

    fn battle(&mut self) {
        for phase in 1..=3 {
            self.0.click(&format!("duel:phase:{phase}"));
        }
    }

    fn attack(&mut self, uid: i32, target: i32) {
        self.0.carry(self.0.card(uid), self.0.card(target));
    }

    fn lose(&mut self) {
        let score = format!("duel:score:{}", self.0.bottom());
        self.0.click(&score);
        self.0.click("duel:lp:-1000");
    }

    fn bury(&mut self, uid: i32) {
        let seat = self.0.bottom();
        self.0.carry(self.0.card(uid), self.0.at_pile(seat, PileKind::Gy));
    }

    fn activate(&mut self, uid: i32) {
        self.0.click_at(self.0.card(uid), Button::Secondary);
    }

    fn resolve(&mut self) {
        self.0.click_at(self.0.spot(DuelSpot::Chain), Button::Primary);
    }

    fn take_back(&mut self, uid: i32) {
        let seat = self.0.bottom();
        self.0.click_at(self.0.at_pile(seat, PileKind::Gy), Button::Primary);
        self.0.click_at(self.0.card(uid), Button::Primary);
        let hand = self.0.verb("To hand");
        self.0.click(&hand);
    }

    fn undo(&mut self) {
        self.0.click("duel:bar:undo");
    }

    fn redo(&mut self) {
        self.0.click("duel:bar:redo");
    }

    fn end(&mut self) {
        self.0.click("duel:phase:end");
    }

    fn swap(&mut self) {
        self.0.click("duel:bar:seat");
    }

    fn concede(&mut self) {
        let score = format!("duel:score:{}", self.0.bottom());
        self.0.click(&score);
        self.0.click("duel:concede");
        self.0.click("duel:concede:yes");
    }
}

/// The keys alone: the arrows walk the table, and a letter is what is done there.
struct Keys(Table);

impl Keys {
    fn on(&mut self, uid: i32, key: &str) {
        self.0.walk_to(uid);
        self.0.key(key);
    }
}

impl Player for Keys {
    fn table(&mut self) -> &mut Table {
        &mut self.0
    }

    fn summon(&mut self, uid: i32) {
        self.on(uid, "s");
    }

    fn set(&mut self, uid: i32) {
        self.on(uid, "e");
    }

    fn battle(&mut self) {
        for _ in 0..3 {
            self.0.key("n");
        }
    }

    fn attack(&mut self, uid: i32, target: i32) {
        self.on(uid, "shift a");
        self.on(target, "enter");
    }

    fn lose(&mut self) {
        self.0.key("l");
        self.0.window.typed("-1000");
        self.0.key("enter");
    }

    fn bury(&mut self, uid: i32) {
        self.on(uid, "g");
    }

    fn activate(&mut self, uid: i32) {
        self.on(uid, "space");
    }

    fn resolve(&mut self) {
        self.0.key("q");
    }

    fn take_back(&mut self, uid: i32) {
        self.on(uid, "enter");
        assert_eq!(self.0.duel().strip, Some((self.0.bottom(), PileKind::Gy)), "the pile is open");
        self.0.key("h");
    }

    fn undo(&mut self) {
        self.0.key("ctrl z");
    }

    fn redo(&mut self) {
        self.0.key("ctrl shift z");
    }

    fn end(&mut self) {
        self.0.key("shift n");
    }

    fn swap(&mut self) {
        self.0.key("tab");
    }

    fn concede(&mut self) {
        self.0.line("/concede");
    }
}

/// Lines typed into the log's box, by the places' own names.
struct Typed(Table);

impl Typed {
    fn hand(&self, uid: i32) -> usize {
        self.0.hand(self.0.bottom()).iter().position(|u| *u == uid).expect("in the hand") + 1
    }
}

impl Player for Typed {
    fn table(&mut self) -> &mut Table {
        &mut self.0
    }

    fn summon(&mut self, uid: i32) {
        let n = self.hand(uid);
        self.0.line(&format!("/s h{n} m3"));
    }

    fn set(&mut self, uid: i32) {
        let n = self.hand(uid);
        self.0.line(&format!("/set h{n} s3"));
    }

    fn battle(&mut self) {
        self.0.line("/standby; m1; bp");
    }

    fn attack(&mut self, _uid: i32, _target: i32) {
        self.0.line("/attack m3 om3");
    }

    fn lose(&mut self) {
        self.0.line("/lp -1000");
    }

    fn bury(&mut self, _uid: i32) {
        self.0.line("/g m3");
    }

    fn activate(&mut self, _uid: i32) {
        self.0.line("/a s3");
    }

    fn resolve(&mut self) {
        self.0.line("/resolve");
    }

    fn take_back(&mut self, _uid: i32) {
        self.0.line("/h gy1");
    }

    fn undo(&mut self) {
        self.0.line("/undo");
    }

    fn redo(&mut self) {
        self.0.line("/redo");
    }

    fn end(&mut self) {
        self.0.line("/end");
    }

    fn swap(&mut self) {
        self.0.line("/swap");
    }

    fn concede(&mut self) {
        self.0.line("/concede");
    }
}

/// A finger on a tablet.
struct Fingers(Table);

impl Player for Fingers {
    fn table(&mut self) -> &mut Table {
        &mut self.0
    }

    fn summon(&mut self, uid: i32) {
        self.0.tap_at(self.0.card(uid));
        let summon = self.0.verb("Summon");
        self.0.tap(&summon);
    }

    /// Read with a tap, then set from the verbs beside it.
    fn set(&mut self, uid: i32) {
        self.0.tap_at(self.0.card(uid));
        let set = self.0.verb("Set");
        self.0.tap(&set);
    }

    fn battle(&mut self) {
        for phase in 1..=3 {
            self.0.tap(&format!("duel:phase:{phase}"));
        }
    }

    fn attack(&mut self, uid: i32, target: i32) {
        self.0.slide(self.0.card(uid), self.0.card(target));
    }

    fn lose(&mut self) {
        let score = format!("duel:score:{}", self.0.bottom());
        self.0.tap(&score);
        self.0.tap("duel:lp:-1000");
    }

    fn bury(&mut self, uid: i32) {
        let seat = self.0.bottom();
        self.0.slide(self.0.card(uid), self.0.at_pile(seat, PileKind::Gy));
    }

    fn activate(&mut self, uid: i32) {
        self.0.double_tap(self.0.card(uid));
    }

    fn resolve(&mut self) {
        self.0.tap_at(self.0.spot(DuelSpot::Chain));
    }

    fn take_back(&mut self, uid: i32) {
        let seat = self.0.bottom();
        self.0.tap_at(self.0.at_pile(seat, PileKind::Gy));
        self.0.tap_at(self.0.card(uid));
        let hand = self.0.verb("To hand");
        self.0.tap(&hand);
    }

    /// Two fingers tapped on the felt.
    fn undo(&mut self) {
        let (x, y) = self.0.at_zone(0, ZoneKind::Monster, 0);
        self.0.two_tap((x, y), (x + 120.0, y));
    }

    fn redo(&mut self) {
        self.0.tap("duel:bar:redo");
    }

    fn end(&mut self) {
        self.0.tap("duel:phase:end");
    }

    fn swap(&mut self) {
        self.0.tap("duel:bar:seat");
    }

    fn concede(&mut self) {
        let score = format!("duel:score:{}", self.0.bottom());
        self.0.tap(&score);
        self.0.tap("duel:concede");
        self.0.tap("duel:concede:yes");
    }
}

/// The log of the duel played by a mouse, which each other way is held to.
fn by_mouse() -> String {
    play(&mut Mouse(Table::desk()))
}

fn same(way: &str, log: &str) {
    let mouse = by_mouse();
    let lines = |log: &str| log.split("{\"i\":").map(str::to_string).collect::<Vec<String>>();
    let (theirs, mine) = (lines(&mouse), lines(log));
    for (i, (a, b)) in theirs.iter().zip(&mine).enumerate() {
        assert_eq!(b, a, "entry {i} of the duel by {way}");
    }
    assert_eq!(mine.len(), theirs.len(), "how many moves the duel by {way} has");
    assert_eq!(log, mouse);
}

#[test]
fn a_whole_duel_by_mouse() {
    let log = by_mouse();
    assert!(log.contains("concede"), "{log}");
}

#[test]
fn a_whole_duel_by_the_keys_is_the_same_duel() {
    same("the keys", &play(&mut Keys(Table::desk())));
}

#[test]
fn a_whole_duel_typed_is_the_same_duel() {
    same("lines typed", &play(&mut Typed(Table::desk())));
}

#[test]
fn a_whole_duel_by_a_finger_is_the_same_duel() {
    same("a finger", &play(&mut Fingers(Table::tablet())));
}
