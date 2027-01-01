//! Two people at one computer, each with their own seat's eyes. One duel is played twice, by the same keys, presses and lines
//! typed in the order chance has them, and the far seat's cards are of one kind in the first and of another in the second. As
//! long as the near seat has seen none of them, the two windows are one: to the pixel, in every word said, shown, read aloud or
//! by the pointer. What the seat across did while the table was turned to them is held to the same.

use neue_pages_common as common;

use std::cell::RefCell;
use std::rc::Rc;

use common::table::{NAMES, Table, clock_at};
use neue_core::ai::asked::Asked;
use neue_core::ai::chat::{AiSession, MODE_CHAT, MODE_DUEL, ToolUse};
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::fork::DuelFork;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::text::spotlight::Mode;
use neue_core::duel::verbs::DuelVerb;
use neue_core::duel::view::DuelSight;
use neue_core::json::{Element, Object};
use neue_pages::ai::face::hold_still;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages::duel::duels::{Aim, Duels};
use neue_pages::tools::{Answer, Caller, Desk, Group, Host, Reply};
use skia_safe::{Color, surfaces};

/// Chance that can be had again: xorshift.
struct Chance(u64);

impl Chance {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n.max(1) as u64).expect("small")
    }

    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }
}

type Screen = (Form, (i32, i32), f32);
const SCREENS: [Screen; 3] = [
    (Form::Desk, (1920, 1080), 1.0),
    (Form::Desk, (1280, 800), 1.0),
    (Form::Phone { tall: true }, (1080, 2400), 2.625),
];

/// A table dealt, the far seat's Deck forty of its `n`th card of a kind.
fn dealt(screen: Screen, kind: &str, n: usize) -> Table {
    dealt_to(screen, 1, kind, n)
}

/// The same, the forty cards `hidden`'s.
fn dealt_to((form, size, density): Screen, hidden: usize, kind: &str, n: usize) -> Table {
    let mut t = Table::bare(form, size, density);
    let cards = t.window.hands.app.builder.cards.cards();
    let of = |kind: &str, n: usize| cards.iter().filter(|c| c.type_name == kind).nth(n).expect("such a card").id.0;
    let ours = [of("Effect Monster", 0), of("Trap Card", 0)];
    let theirs = of(kind, n + 1);
    let seat = |i: usize, main: Vec<i32>| SeatSetup { name: NAMES[i].into(), main, ..SeatSetup::default() };
    let mut seats = vec![seat(0, (0..40).map(|i| ours[i % 2]).collect()), seat(1, vec![theirs; 40])];
    if hidden == 0 {
        let (own, across) = (seats[1].main.clone(), seats[0].main.clone());
        (seats[0].main, seats[1].main) = (own, across);
    }
    let header = DuelHeader { id: "one".into(), seed: 11, seats, ..DuelHeader::default() };
    // A picture told apart from any other at any size.
    let colour = [Color::GREEN, Color::BLUE][n];
    let mut art = surfaces::raster_n32_premul((60, 88)).expect("a surface");
    art.canvas().clear(colour);
    t.window.hands.app.faces.put(theirs, art.image_snapshot());
    t.duels(|d, app| d.start(app, &header));
    // Shown by seats from here on: a table dealt so begins covered, and here its first player has looked already.
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.still();
    t
}

/// Something done to the table.
#[derive(Debug, Clone)]
enum Does {
    Key(&'static str),
    Press(f32, f32, Button),
    Point(f32, f32),
    Card(usize, Button),
    Line(String, bool),
    Pile(i32, PileKind),
    Swap,
    Wait,
}

const KEYS: [&str; 60] = [
    "tab",
    "d",
    "shift d",
    "n",
    "shift n",
    "l",
    "w",
    "v",
    "shift f",
    "q",
    "shift q",
    "y",
    "space",
    "a",
    "s",
    "shift s",
    "e",
    "p",
    "f",
    "g",
    "b",
    "shift b",
    "h",
    "k",
    "shift k",
    "alt k",
    "x",
    "o",
    "r",
    "c",
    "shift c",
    "t",
    "1",
    "2",
    "3",
    "4",
    "5",
    "shift 1",
    "shift 2",
    "shift 3",
    "6",
    "0",
    "up",
    "down",
    "left",
    "right",
    "shift left",
    "shift right",
    "enter",
    "shift enter",
    "i",
    "shift r",
    "alt r",
    "ctrl z",
    "ctrl y",
    "escape",
    "/",
    "f1",
    "ctrl l",
    "ctrl enter",
];
/// What the seat across does while it has the table: nothing that shows a card of its to the other.
const THEIRS: [&str; 19] = [
    "tab",
    "enter",
    "/",
    "d",
    "shift d",
    "up",
    "down",
    "left",
    "right",
    "shift left",
    "shift right",
    "i",
    "escape",
    "e",
    "k",
    "shift k",
    "alt k",
    "shift b",
    "o",
];
/// What the seat across asks of its own cards, answered in the box.
const ASKED: [&str; 11] = [
    "my hand",
    "read h1",
    "see h1",
    "see h3",
    "what is h2",
    "my deck",
    "e h1",
    "s made-up",
    "a h1 h2",
    "chain h9",
    "a lantrn",
];
const LINES: [&str; 26] = [
    "",
    "a",
    "s ",
    "see ",
    "see om2",
    "read os2",
    "a om2",
    "g om2",
    "s o1",
    "t om2",
    "their hand",
    "their field",
    "their banished",
    "what is om2",
    "om2",
    "o1",
    "chain ",
    "their ",
    "ban o",
    "set h2",
    "draw",
    "read h1",
    "my hand",
    "see h1",
    "undo",
    "lp",
];

fn chosen(chance: &mut Chance, bottom: i32, (w, h): (i32, i32)) -> Does {
    let at = |chance: &mut Chance| {
        let part = |chance: &mut Chance, of: i32| chance.below(usize::try_from(of).expect("a size")) as f32;
        (part(chance, w), part(chance, h))
    };
    let across = bottom == 1;
    match chance.below(20) {
        0..=6 if across => Does::Key(chance.of(&THEIRS)),
        0..=6 => Does::Key(chance.of(&KEYS)),
        7 | 8 if !across => {
            let (x, y) = at(chance);
            Does::Press(x, y, *chance.of(&[Button::Primary, Button::Secondary]))
        }
        9 => {
            let (x, y) = at(chance);
            Does::Point(x, y)
        }
        10..=13 => Does::Card(chance.below(60), *chance.of(&[Button::Primary, Button::Secondary])),
        14 | 15 if across && chance.below(2) == 0 => Does::Line((*chance.of(&ASKED)).into(), true),
        14 | 15 => Does::Line((*chance.of(&LINES)).into(), !across && chance.below(2) == 0),
        16 => {
            let seat = i32::from(chance.below(2) == 1);
            Does::Pile(seat, *chance.of(&[PileKind::Deck, PileKind::Gy, PileKind::Banished, PileKind::Extra]))
        }
        17 | 18 => Does::Swap,
        _ => Does::Wait,
    }
}

fn done(t: &mut Table, does: &Does) {
    let touch = t.window.hands.app.builder.form.touch();
    match does {
        Does::Key(key) => t.key(key),
        Does::Press(x, y, _) if touch => t.tap_at((*x, *y)),
        Does::Press(x, y, button) => t.click_at((*x, *y), *button),
        Does::Point(x, y) => {
            t.window.point((*x, *y));
            t.still();
        }
        Does::Card(n, button) => {
            let drawn: Vec<i32> = (0..100).filter(|uid| t.has_card(*uid)).collect();
            let Some(uid) = drawn.get(n % drawn.len().max(1)) else { return };
            let at = t.card(*uid);
            if touch { t.tap_at(at) } else { t.click_at(at, *button) }
        }
        Does::Line(line, made) => {
            t.duels(|d, _| d.open_spotlight(line, Mode::Typing));
            if *made {
                t.key("enter");
            }
        }
        Does::Pile(seat, kind) => t.duels(|d, _| d.open_pile(*seat, *kind)),
        Does::Swap => t.duels(|d: &mut Duels, app| d.swap(app)),
        Does::Wait => t.pass(1_000),
    }
}

/// Whether the near seat saw a card of the other's, now or at any moment of the duel.
fn seen(t: &Table) -> bool {
    seen_by(t, 0)
}

fn seen_by(t: &Table, by: i32) -> bool {
    let Some(g) = t.duel().game.as_ref() else { return true };
    let of_theirs = |s: &neue_core::duel::state::DuelState| {
        s.cards
            .uids()
            .iter()
            .any(|uid| s.card(*uid).is_some_and(|c| c.owner == 1 - by) && DuelSight::sees(s, *uid, Some(by)))
    };
    (0..=g.entries.len()).any(|n| g.state_at(n).is_ok_and(|s| of_theirs(&s)))
}

fn one(a: &Table, b: &Table, so_far: &[Does]) {
    let last: Vec<&Does> = so_far.iter().rev().take(8).rev().collect();
    let (said, other) = (a.everything(), b.everything());
    let apart: Vec<_> = said.iter().zip(&other).filter(|(a, b)| a != b).collect();
    assert!(said == other, "said of the one and not of the other: {apart:?}, after {last:?}");
    let (w, h) = a.window.hands.size;
    assert!(a.window.cut([0, 0, w, h]) == b.window.cut([0, 0, w, h]), "which it is can be seen, after {last:?}");
}

/// A table nobody touches comes to rest: no frame is asked for within ten seconds of the last thing done.
fn rests(t: &mut Table, so_far: &[Does]) {
    for _ in 0..5 {
        let hands = &t.window.hands;
        if hands.shell.wakes(&hands.app, hands.clock) != Some(i64::MIN) {
            return;
        }
        t.still();
    }
    let last: Vec<&Does> = so_far.iter().rev().take(8).rev().collect();
    panic!("it moves for ever after {last:?}");
}

/// How many times the two windows were held against each other.
/// `apart`: a monster in the one and a trap in the other, and the table is never turned: what the seat across does with its own
/// cards goes by what they are.
fn played(seed: u64, screen: Screen, moves: usize, apart: bool) -> usize {
    let mut chance = Chance(seed);
    let kind = *chance.of(&["Effect Monster", "Trap Card"]);
    let other =
        if apart { ["Effect Monster", "Trap Card"].into_iter().find(|k| *k != kind).expect("two") } else { kind };
    let (mut a, mut b) = (dealt(screen, kind, 0), dealt(screen, other, 1));
    let (mut held, mut so_far) = (0, Vec::new());
    for _ in 0..moves {
        let does = chosen(&mut chance, a.bottom(), screen.1);
        let turns = matches!(does, Does::Swap | Does::Key("tab") | Does::Press(..));
        if apart && turns {
            continue;
        }
        so_far.push(does.clone());
        let moment = clock_at(0);
        clock_at(moment);
        done(&mut a, &does);
        clock_at(moment);
        done(&mut b, &does);
        assert_eq!(a.bottom(), b.bottom(), "after {does:?}");
        rests(&mut a, &so_far);
        if a.duel().covered {
            // Between the two nothing of either seat's shows, whichever of them is about to look.
            assert!(b.duel().covered);
            one(&a, &b, &so_far);
            held += 1;
            for t in [&mut a, &mut b] {
                t.key("enter");
                assert!(!t.duel().covered);
            }
        }
        if a.window.hands.shell.page() != neue_pages::shell::PageId::Duel || seen(&a) || seen(&b) {
            break;
        }
        if a.bottom() == 0 {
            one(&a, &b, &so_far);
            held += 1;
        }
    }
    held
}

#[test]
fn the_window_is_one_whatever_the_seat_across_holds() {
    let mut held = 0;
    for seed in 1..=6_u64 {
        println!("seed {seed}");
        held += played(
            seed.wrapping_mul(2_654_435_761),
            SCREENS[usize::try_from(seed % 3).expect("small")],
            40,
            seed % 2 == 0,
        );
    }
    assert!(held > 60, "the windows were held against each other {held} times");
}

/// `NEUE_SEAT_MINUTES=30 cargo test -p neue-pages --test duel_hot_seat -- --ignored --nocapture`.
#[test]
#[ignore = "as long as it is given"]
fn the_window_is_one_for_an_hour() {
    let given = |name: &str| std::env::var(name).ok().and_then(|m| m.parse::<u64>().ok());
    let minutes = std::time::Duration::from_mins(given("NEUE_SEAT_MINUTES").unwrap_or(1));
    let (begun, mut seed, mut held) = (std::time::Instant::now(), given("NEUE_SEAT_SEED").unwrap_or(1), 0);
    while begun.elapsed() < minutes {
        println!("seed {seed}, {held} so far");
        held += played(
            seed.wrapping_mul(2_654_435_761),
            SCREENS[usize::try_from(seed % 3).expect("small")],
            120,
            seed % 2 == 0,
        );
        seed += 1;
    }
}

// ---- the cover between the two ----------------------------------------------------------------------------------------

/// Neither hand, no Set card and no line of the log, whatever is pressed, until the next player says it is them.
#[test]
fn a_cover_lies_over_the_table_until_its_next_player_takes_it_off() {
    for screen in SCREENS {
        let mut t = dealt(screen, "Trap Card", 0);
        let (ours, theirs) = (t.hand(0), t.hand(1));
        t.window.point(t.card(ours[0]));
        t.key("tab");
        assert!(t.duel().covered && t.bottom() == 1);
        assert!(t.window.says("Sam\u{2019}s turn to look."), "{:?}", t.window.said());
        let bare = |t: &Table| {
            let said = t.everything();
            let named = |uid: &i32| said.iter().any(|words| words.contains(&t.name(*uid)));
            !ours.iter().chain(&theirs).any(|uid| t.has_card(*uid) || named(uid))
        };
        assert!(bare(&t));
        let before = t.entries();
        for key in KEYS.iter().filter(|key| !["enter", "f1"].contains(key)) {
            t.key(key);
            assert!(
                t.duel().covered && t.bottom() == 1 && bare(&t),
                "{key} took the cover off, or told of what is under"
            );
        }
        assert_eq!(t.entries(), before, "nothing was played under it");
        if screen.0.touch() {
            t.tap("duel:cover");
        } else {
            t.window.click("duel:cover");
        }
        t.still();
        let seat = (t.duel().covered, t.bottom(), t.has_card(theirs[0]));
        assert_eq!(seat, (false, 1, true), "{screen:?}: {:?}", t.window.said());
        t.key("tab");
        t.key("enter");
        assert!(!t.duel().covered && t.bottom() == 0);
    }
}

/// A card in the air as the table turns is put down where it was, however its press ends: it hung on the pointer, and the next
/// player's first click played it.
#[test]
fn what_was_held_as_the_table_turned_is_nobodys_afterwards() {
    for screen in SCREENS {
        let mut t = dealt(screen, "Trap Card", 0);
        let (from, to) = (t.card(t.hand(0)[0]), t.at_zone(0, ZoneKind::Spell, 2));
        let before = t.entries();
        t.lift(from, to);
        assert_eq!(t.entries(), before, "it is still in the air");
        t.key("tab");
        assert!(t.duel().covered);
        // Let go under the cover.
        if screen.0.touch() {
            t.window.hands.finger(1, FingerPhase::Up, to);
        } else {
            t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
        }
        t.key("enter");
        assert!(!t.duel().covered && t.bottom() == 1);
        t.window.click_at(t.bare_felt(), Button::Primary);
        t.still();
        t.key("tab");
        t.key("enter");
        t.window.click_at(t.bare_felt(), Button::Primary);
        t.still();
        assert_eq!((t.entries(), t.hand(0).len()), (before, 5), "{screen:?}: nobody played it");
    }
}

/// The same with the press held right through, and let go of over the next player's table.
#[test]
fn a_press_held_through_the_cover_plays_nothing_after_it() {
    for screen in SCREENS {
        let mut t = dealt(screen, "Trap Card", 0);
        let (from, to) = (t.card(t.hand(0)[0]), t.at_zone(0, ZoneKind::Spell, 2));
        let before = t.entries();
        if screen.0.touch() {
            t.window.hands.finger(1, FingerPhase::Down, from);
            t.window.hands.finger(1, FingerPhase::Moved, to);
        } else {
            t.lift(from, to);
        }
        t.key("tab");
        t.key("enter");
        assert!(!t.duel().covered);
        if screen.0.touch() {
            t.window.hands.finger(1, FingerPhase::Up, to);
        } else {
            t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
        }
        t.still();
        assert_eq!((t.entries(), t.hand(0).len()), (before, 5), "{screen:?}: played by nobody");
    }
}

/// What was played before the table turned stays played under the cover: an Undo there is nobody's, and no hand plays a card.
#[test]
fn nothing_is_taken_back_or_played_from_under_the_cover() {
    for screen in SCREENS {
        let mut t = dealt(screen, "Trap Card", 0);
        let put = Zone { seat: 0, kind: ZoneKind::Monster, index: 2 };
        t.put(t.hand(0)[0], Place::Zone(put));
        t.still();
        let (from, to) = (t.card(t.hand(0)[1]), t.at_zone(0, ZoneKind::Spell, 2));
        let log = t.log();
        t.key("tab");
        t.key("ctrl z");
        assert_eq!(t.log(), log, "{screen:?}: taken back under the cover");
        if screen.0.touch() {
            for (phase, at) in [(FingerPhase::Down, from), (FingerPhase::Moved, to), (FingerPhase::Up, to)] {
                t.window.hands.finger(1, phase, at);
            }
            t.still();
        } else {
            t.carry(from, to);
        }
        assert_eq!(t.log(), log, "{screen:?}: played under the cover");
        // A press on the cover may have taken it off by now.
        if t.duel().covered {
            t.key("enter");
        }
        t.key("ctrl z");
        assert_ne!(t.log(), log, "{screen:?}: the cover off, it is taken back");
    }
}

/// With both hands open, or one player's table, there is nobody to hide a card from; and the switch turns it off.
#[test]
fn no_cover_where_there_is_nothing_to_hide() {
    let mut t = dealt(SCREENS[0], "Trap Card", 0);
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "all".into());
    t.key("tab");
    assert!(!t.duel().covered && t.bottom() == 1);
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.click("duel:bar:table");
    t.click("menu:dueltable:cover");
    t.key("tab");
    assert!(!t.duel().covered && t.bottom() == 0);
    // It is kept on this device, for the next time the app is opened; and a file that does not read is no word of the person's.
    let file = t.window.dir.path().join("data").join("duel-here").join("cover.json");
    for (holds, covered) in [(None, false), (Some("{\"cover\":true}"), true), (Some("[1"), true)] {
        if let Some(holds) = holds {
            std::fs::write(&file, holds).expect("written");
        }
        t.duels(|d, app| d.reload(app));
        t.window.settled();
        t.key("tab");
        assert_eq!(t.duel().covered, covered, "{holds:?}");
    }
}

// ---- Ai's seat ------------------------------------------------------------------------------------------------------

/// A tool of Ai's called, and what it was answered.
fn asks(t: &mut Table, tool: &str, input: &str) -> (String, String, bool) {
    let calls = t.window.hands.app.with(|host: &mut Host, _| host.calls());
    let input = neue_core::json::parse(input).expect("JSON").as_object().expect("an object").clone();
    let call = ToolUse { id: "call".into(), name: tool.into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    let begun = std::time::Instant::now();
    loop {
        t.window.settled();
        std::thread::yield_now();
        if let Some(r) = waiting.now() {
            t.still();
            // A combo and a ruling are called by the moment they were kept at, which is no two calls' alike.
            let said = r.content.split_whitespace().map(|word| {
                let bare = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                let moment = bare.len() > 9 && bare.chars().skip(1).all(|c| c.is_ascii_digit());
                if moment { "<its id>" } else { word }
            });
            return (said.collect::<Vec<_>>().join(" "), r.summary, r.is_error);
        }
        assert!(begun.elapsed() < std::time::Duration::from_mins(2), "{tool} never came back");
    }
}

/// Every way a card of the other's could be named by its place.
const PLACES: [&str; 18] = [
    "oh1",
    "oh2",
    "oh5",
    "om1",
    "om3",
    "os1",
    "os2",
    "ob1",
    "odeck",
    "#0",
    "#1",
    "#5",
    "#12",
    "#39",
    "their hand",
    "their h1",
    "opponent's s1",
    "o1",
];
const OPS: [&str; 30] = [
    "draw",
    "e h1",
    "e h2 s2",
    "e h1 m3",
    "ban h1 down",
    "t {}",
    "a {}",
    "g {}",
    "reveal {}",
    "see {}",
    "ban {}",
    "say I see {}",
    "a m1 {}",
    "attach {} to m3",
    "ruling {}",
    "x {}",
    "say {own} is mine",
    "note {own} waits",
    "bp",
    "end",
    "undo",
    "lock {own}",
    "shuffle",
    "chain h1",
    "resolve",
    "pass",
    "p {}",
    "f {}",
    "c {}",
    "lp -100",
];

/// A tool and what it is asked: `{}` is a place of the other's, `{own}` the name of a card of Ai's own.
fn a_tool(chance: &mut Chance) -> (&'static str, String) {
    let place = *chance.of(&PLACES);
    let op = chance.of(&OPS).replace("{}", place);
    let both = if chance.below(4) == 0 { r#""seat": 0, "# } else { "" };
    match chance.below(20) {
        0 | 1 => (
            "duel_state",
            format!(r#"{{{both}"perspective": "{}"}}"#, chance.of(&["full", "opponent", "auto", "self"])),
        ),
        2 => ("duel_moves", "{}".into()),
        3 => ("duel_moves", format!(r#"{{"card": "{place}"}}"#)),
        4 => ("duel_log", format!(r#"{{"perspective": "{}"}}"#, chance.of(&["full", "opponent", "auto"]))),
        5 => ("duel_ruling", format!(r#"{{"action": "save", "card": "{place}", "text": "as agreed"}}"#)),
        6 => ("duel_ruling", r#"{"action": "list"}"#.into()),
        7 => ("duel_combo", format!(r#"{{"action": "record", {both}"name": "a line", "deck_id": "d"}}"#)),
        8 => (
            "duel_watch",
            format!(r#"{{"action": "set", "on": ["set", "summon", "activate", "draw"], "card": "{place}"}}"#),
        ),
        9 => ("duel_peek", r#"{"what": "their_hand", "reason": "to see"}"#.into()),
        10 => ("duel_search", format!(r#"{{{both}"strength": "fast"}}"#)),
        11 => ("duel_solve", r#"{"budget": 1000}"#.into()),
        12 => ("duel_opponent", r#"{"name": "nobody's"}"#.into()),
        13 => ("duel_act", format!(r#"{{"ops": ["{op}"], "at": "t1 mp1", "pace_ms": 0}}"#)),
        _ => ("duel_act", format!(r#"{{{both}"ops": ["{op}"], "pace_ms": 0}}"#)),
    }
}

/// What the person does with a hand nobody else sees.
fn unseen(t: &mut Table, n: usize) {
    let hand = t.hand(0);
    let uid = hand.get(n % hand.len().max(1)).copied();
    t.duels(|d, app| {
        let set = |d: &mut Duels, app: &mut neue_pages::shell::App, verb| {
            if let Some(uid) = uid {
                d.verb(app, uid, verb, Aim { seat: Some(0), ..Aim::default() });
            }
        };
        match n % 9 {
            0 | 1 => {
                d.act(app, &[DuelAction::Draw(action::Draw { seat: 0, n: 1 })], Some(0));
            }
            2..=4 => set(d, app, DuelVerb::Set),
            5 => set(d, app, DuelVerb::BanishDown),
            6 => {
                d.act(app, &[DuelAction::Shuffle(action::Shuffle { seat: 0, pile: PileKind::Hand, salt: 0 })], Some(0));
            }
            7 => {
                d.act(app, &[DuelAction::EndTurn], Some(d.state().map_or(0, |s| s.active)));
            }
            _ => d.undo(app),
        }
    });
}

/// Ai's seat over the same duel twice, `hidden` the seat whose cards are of one kind in the first and of another in the
/// second: the person's, whom Ai's answers may not tell apart; or Ai's own, whom the person's window may not.
fn across_from_ai(seed: u64, hidden: usize, both_seats: bool, moves: usize) -> usize {
    let mut chance = Chance(seed);
    let screen = SCREENS[0];
    let kind = *chance.of(&["Effect Monster", "Trap Card"]);
    let knows = *chance.of(&["self", "auto"]);
    let mut two: Vec<Table> = (0..2).map(|n| dealt_to(screen, hidden, kind, n)).collect();
    for t in &mut two {
        t.window.hands.app.update_settings(|s| {
            s.duel.ai_knowledge = knows.into();
            s.duel.ai_both_seats = both_seats;
            s.duel.ai_pace = 0;
        });
    }
    let (mut held, mut so_far) = (0, Vec::new());
    for _ in 0..moves {
        if chance.below(3) == 0 {
            let n = chance.below(90);
            so_far.push(format!("the person's {n}"));
            for t in &mut two {
                unseen(t, n);
            }
        } else {
            let (tool, input) = a_tool(&mut chance);
            if tool == "duel_peek" && knows == "auto" {
                continue;
            }
            so_far.push(format!("{tool} {input}"));
            let mut told = Vec::new();
            for t in &mut two {
                let own = t.name(
                    t.state()
                        .cards
                        .uids()
                        .iter()
                        .copied()
                        .find(|u| t.state().card(*u).is_some_and(|c| c.owner == 1))
                        .expect("a card of Ai's"),
                );
                told.push(asks(t, tool, &input.replace("{own}", &own)));
            }
            if hidden == 0 && !two.iter().any(|t| seen_by(t, 1)) {
                assert!(
                    told[0] == told[1],
                    "{knows}: {:#?} against {:#?}, after {:?}",
                    told[0],
                    told[1],
                    &so_far[so_far.len().saturating_sub(8)..]
                );
            }
        }
        if two.iter().any(|t| seen_by(t, 1 - i32::try_from(hidden).expect("a seat"))) {
            break;
        }
        if hidden == 0 {
            // The table a script of Ai's is handed.
            let copy = |t: &Table| {
                let g = t.duel().game.as_ref().expect("a duel");
                format!("{:?}", DuelFork::source(g, 1, knows).expect("a copy"))
            };
            assert_eq!(copy(&two[0]), copy(&two[1]), "after {:?}", so_far.last());
        }
        held += 1;
        if hidden == 1 {
            let last: Vec<Does> = so_far.iter().map(|s| Does::Line(s.clone(), true)).collect();
            one(&two[0], &two[1], &last);
        }
    }
    held
}

#[test]
fn ai_is_told_nothing_of_a_hand_it_has_not_seen() {
    let mut held = 0;
    for seed in 1..=12_u64 {
        println!("seed {seed}");
        held += across_from_ai(seed.wrapping_mul(2_654_435_761), 0, seed % 4 == 0, 60);
    }
    assert!(held > 100, "{held}");
}

#[test]
fn and_what_it_does_and_says_tells_the_person_nothing_of_its_own() {
    let mut held = 0;
    for seed in 1..=6_u64 {
        println!("seed {seed}");
        held += across_from_ai(seed.wrapping_mul(2_654_435_761), 1, false, 40);
    }
    assert!(held > 60, "{held}");
}

/// `NEUE_SEAT_MINUTES=30 cargo test -p neue-pages --test duel_hot_seat ais -- --ignored --nocapture`.
#[test]
#[ignore = "as long as it is given"]
fn ais_seat_and_the_persons_for_an_hour() {
    let given = |name: &str| std::env::var(name).ok().and_then(|m| m.parse::<u64>().ok());
    let minutes = std::time::Duration::from_mins(given("NEUE_SEAT_MINUTES").unwrap_or(1));
    let (begun, mut seed, mut held) = (std::time::Instant::now(), given("NEUE_SEAT_SEED").unwrap_or(1), 0);
    while begun.elapsed() < minutes {
        println!("seed {seed}, {held} so far");
        let hidden = usize::from(seed % 3 == 0);
        held += across_from_ai(seed.wrapping_mul(2_654_435_761), hidden, seed % 4 == 1, 150);
        seed += 1;
    }
}

/// An answer about a hand stands in the box as the table is turned by the bar: the other seat finds the box shut.
#[test]
fn the_box_shuts_as_the_table_is_turned() {
    let mut t = dealt(SCREENS[0], "Effect Monster", 0);
    t.duels(|d: &mut Duels, app| d.swap(app));
    t.key("enter");
    let name = t.name(t.hand(1)[0]);
    t.duels(|d, _| d.open_spotlight("my hand", Mode::Typing));
    t.key("enter");
    assert!(t.everything().iter().any(|w| w.contains("Your hand") && w.contains(&name)));
    t.duels(|d: &mut Duels, app| d.swap(app));
    t.key("enter");
    assert!(!t.everything().iter().any(|w| w.contains(&name)));
}

/// What it sees is told by the line that says it looked, and only where that line is in the duel's log and its file.
#[test]
fn a_look_at_hidden_cards_is_told_only_where_it_is_written() {
    const LOOK: &str = r#"{"what": "their_hand", "reason": "to see"}"#;
    let mut t = dealt_to(SCREENS[0], 0, "Trap Card", 0);
    t.window.hands.app.update_settings(|s| s.duel.ai_knowledge = "auto".into());
    let held = t.hand(0).first().map(|uid| t.name(*uid)).expect("a card");
    let cursor = |t: &Table| t.duel().game.as_ref().expect("a duel").cursor;
    let refused = |t: &mut Table, why: &str| {
        let (said, summary, failed) = asks(t, "duel_peek", LOOK);
        assert!(failed && said.contains(why) && !said.contains(&held) && !summary.contains(&held), "{said}");
    };
    let before = cursor(&t);
    let (said, _, failed) = asks(&mut t, "duel_peek", LOOK);
    assert!(!failed && said.contains(&held) && cursor(&t) == before + 1, "{said}");
    // With a replay open the line would be the replay's.
    let game = t.duel().game.clone().expect("a duel");
    t.duels(|d, _| assert!(d.open_game("an old one", &game)));
    refused(&mut t, "A replay is open");
    assert_eq!(cursor(&t), before + 1);
    t.duels(|d, _| d.close_replay());
    // A folder stands where the duel's file goes.
    let file = t.window.dir.path().join("data").join("duel").join("current.json");
    std::fs::remove_file(&file).expect("gone");
    std::fs::create_dir_all(file.join("in the way")).expect("made");
    refused(&mut t, "could not be kept");
}

/// A search that writes down what the panel says as it is made, and names what it looked for as found.
struct Finds(Rc<RefCell<String>>);

impl Group for Finds {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let query = i.get("query").and_then(Element::content).filter(|_| name == "search_cards")?;
        *self.0.borrow_mut() = desk.talk.working.clone().unwrap_or_default();
        Some(Answer::ok("found", format!("Found {query}")).into())
    }
}

/// What it looks for and what it found may name a card of its hand: said beside its work only where its thinking is shown.
#[test]
fn what_it_works_at_names_no_card_at_the_table() {
    for (mode, thinking, shows) in [(MODE_DUEL, true, true), (MODE_DUEL, false, false), (MODE_CHAT, false, true)] {
        let mut t = dealt_to(SCREENS[0], 1, "Trap Card", 0);
        let held = t.hand(1).first().map(|uid| t.name(*uid)).expect("a card");
        let line = Rc::new(RefCell::new(String::new()));
        let app = &mut t.window.hands.app;
        hold_still(app, false);
        app.update_settings(|s| (s.duel.ai_thinking, s.ai.persona, s.rail_pinned) = (thinking, "chessy".into(), true));
        app.with(|host: &mut Host, _| {
            host.join(Box::new(Finds(line.clone())));
            host.talk.session = Some(AiSession { mode: mode.into(), ..AiSession::new("s") });
        });
        t.still();
        asks(&mut t, "search_cards", &format!(r#"{{"query": "{held}"}}"#));
        assert_eq!(line.borrow().contains(&held), shows, "{mode}: {line:?}");
        // Chessy's copy says it beside the page it is done on.
        assert_eq!(t.window.mentions(&format!("Found {held}")), shows, "{mode}: {:?}", t.window.said());
        assert!(
            shows || (*line.borrow() == "Searching cards" && t.window.mentions("Done")),
            "{line:?} {:?}",
            t.window.said()
        );
    }
}

/// What it asks the person first for may name a card of its hand too: its card at the table says that it does not say.
#[test]
fn what_it_asks_first_for_names_no_card_at_the_table() {
    for (mode, thinking, shows) in [(MODE_DUEL, true, true), (MODE_DUEL, false, false), (MODE_CHAT, false, true)] {
        let mut t = dealt_to(SCREENS[0], 1, "Trap Card", 0);
        let held = t.hand(1).first().map(|uid| t.name(*uid)).expect("a card");
        let app = &mut t.window.hands.app;
        hold_still(app, false);
        app.update_settings(|s| (s.duel.ai_thinking, s.ai.tiers.write) = (thinking, "ask".into()));
        app.with(|host: &mut Host, _| {
            host.talk.session = Some(AiSession { mode: mode.into(), ..AiSession::new("s") });
        });
        let Ok(Element::Object(input)) = neue_core::json::parse(&format!(r#"{{"ops": ["set {held}"]}}"#)) else {
            panic!()
        };
        let made =
            ToolUse { id: "call".into(), name: "duel_act".into(), input, extra: None, extra_from: String::new() };
        let waiting = app.with(|h: &mut Host, _| h.calls()).ask(made, Caller::default);
        let mut said = None;
        let mut came = None;
        for _ in 0..2_000 {
            t.window.settled();
            came = came.or(waiting.now().map(|r| r.content));
            let app = &mut t.window.hands.app;
            said = app.with(|h: &mut Host, _| match h.asking() {
                Some((_, Asked::Confirm { detail, .. })) => Some(detail.clone()),
                _ => None,
            });
            if said.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let said = said.unwrap_or_else(|| panic!("{mode}: {came:?}"));
        assert_eq!((said.contains(&held), said.contains("stays its own")), (shows, !shows), "{mode}: {said}");
    }
}
