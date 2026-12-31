//! The Shortcut window (`DuelShortcuts.kt`, `ShortcutWindow.kt`): a written effect used from the table, its choices answered by
//! presses, by keys, by a finger and by words, and the log each comes to held to the one Kotlin's own engine wrote of the same
//! answers. Nothing is on the log until the last answer; one choice back is one press; and what is read from the folder of
//! scripts is read a little at a time, and left alone where it cannot be.

use neue_pages_common as common;

use std::rc::Rc;

use common::hands::Hands;
use common::shortcut;
use common::table::{Table, lane_case};
use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{ChainAdd, DuelAction, Place, Zone};
use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::fx_engine::{Decision, FxSource};
use neue_core::duel::effects::fx_library::{self, FxReview};
use neue_core::duel::effects::fx_samples::{self, uid};
use neue_core::duel::effects::fx_trust::FxPlayedUse;
use neue_core::duel::shortcuts::{NO_SHORTCUTS, Shortcuts};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::Role;
use neue_pages::builder::Form;
use neue_pages::desk::Button;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::net::Role as Net;
use neue_pages::shell::PageId;
use serde_json::Value;

/// How the window is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Presses,
    Keys,
    Finger,
}

/// The table of the lane's samples, one player's or two. The lane resolves each link as it is made, as one player's table
/// does by itself.
fn dealt(by: By, solo: bool) -> Table {
    let mut t = match by {
        By::Finger => Table::bare(Form::Phone { tall: true }, (1080, 2400), 2.625),
        By::Presses | By::Keys => Table::bare(Form::Desk, (1920, 1080), 1.0),
    };
    t.duels(|d, app| {
        shortcut::dealt(app, d, solo);
        let written = d.effects.written().expect("the samples' effects");
        let now = Shortcuts { resolve_at_once: (!solo).then_some(true), ..(**written).clone() };
        d.effects.hand(Some(Rc::new(now)));
    });
    t.window.hands.lay_out();
    t
}

fn desk(solo: bool) -> Table {
    dealt(By::Presses, solo)
}

/// Whether something called so stands on the page.
fn stands(t: &Table, name: &str) -> bool {
    t.window.hands.page.targets(name).iter().any(|(n, _)| n == name)
}

fn asked(t: &Table) -> Decision {
    t.duel().choosing().expect("the window asks").question.clone()
}

fn word(p: CardPosition) -> &'static str {
    neue_core::duel::text::position_glyphs::word(p)
}

/// One thing in the window pressed, by the mouse or by a finger.
fn press(t: &mut Table, by: By, what: &str) {
    let name = format!("duel:shortcut:{what}");
    assert!(t.window.has(&name), "no {name}: {:?}", t.window.said());
    if by == By::Finger { t.tap(&name) } else { t.click(&name) }
}

/// The key of a zone.
fn key_of(z: &Zone) -> String {
    match z.kind {
        ZoneKind::Monster => (z.index + 1).to_string(),
        ZoneKind::Spell => format!("shift {}", z.index + 1),
        ZoneKind::Emz => (z.index + 6).to_string(),
        ZoneKind::Field => "0".into(),
    }
}

/// The card's Shortcut asked for: by its key on the focus, or with a finger from the card's own rows.
fn uses(t: &mut Table, by: By, card: i32) {
    if by == By::Keys {
        t.walk_to(card);
        t.key("u");
    } else {
        t.duels(|d, app| d.use_shortcut(app, card, None));
        t.window.hands.lay_out();
    }
}

/// The question on the window answered as a person does. Whether the answer after it was given with it: a zone takes the
/// position it was given with it.
fn answers(t: &mut Table, by: By, answer: &Value, after: Option<&Value>) -> bool {
    let picks: Vec<usize> = answer.as_array().map_or_else(Vec::new, |a| a.iter().map(index).collect());
    match asked(t) {
        Decision::Option { .. } => match by {
            By::Keys => t.key(&(picks[0] + 1).to_string()),
            _ => press(t, by, &format!("answer:{}", picks[0])),
        },
        Decision::Cards(_) => {
            for i in &picks {
                match by {
                    By::Keys => {
                        for _ in 0..60 {
                            if t.duel().choosing().is_some_and(|c| c.cursor == *i) {
                                break;
                            }
                            t.key("right");
                        }
                        t.key("space");
                    }
                    _ => press(t, by, &format!("pick:{i}")),
                }
            }
            let picked: Vec<usize> =
                t.duel().choosing().expect("still asks").picks.iter().map(|i| *i as usize).collect();
            assert_eq!(picked, picks, "{:?}", t.window.said());
            if by == By::Keys { t.key("enter") } else { press(t, by, "enter") }
        }
        Decision::Zone { among, positions, .. } => {
            let zone = among[picks[0]];
            let asks = positions.len() > 1;
            if let Some(position) = after.filter(|_| asks) {
                let to = positions[index(&position[0])];
                match (by, to) {
                    (By::Keys, CardPosition::FaceUpAtk) => t.key("a"),
                    (By::Keys, CardPosition::FaceUpDef) => t.key("d"),
                    (By::Keys, _) => t.key("e"),
                    _ => press(t, by, &format!("position:{}", word(to))),
                }
            }
            let at = t.at_zone(zone.seat, zone.kind, zone.index);
            let [_, top, ..] = t.window.hands.rect("duel:shortcut");
            match by {
                By::Keys => t.key(&key_of(&zone)),
                // A phone's sheet stands over the near rows it asks for, as Kotlin's does: only a key reaches those.
                By::Finger if at.1 > top => t.key(&key_of(&zone)),
                By::Presses => t.click_at(at, Button::Primary),
                By::Finger => t.tap_at(at),
            }
            return asks;
        }
        Decision::Declare { among, .. } => {
            let name = match answer.as_i64() {
                Some(code) => shortcut::name_of(code as i32),
                None => among[picks[0]].clone(),
            };
            t.window.typed(&name);
            t.window.hands.lay_out();
            if by == By::Keys { t.window.key("enter") } else { press(t, by, "declare:0") }
        }
        other => panic!("the lane asks {other:?} nowhere it is answered"),
    }
    false
}

fn index(i: &Value) -> usize {
    i.as_u64().and_then(|i| usize::try_from(i).ok()).expect("an index")
}

/// The moves of the log's last group, as the lane writes them.
fn last_group(t: &Table) -> Value {
    let log: Value = serde_json::from_str(&t.log()).expect("the log");
    let entries = log["entries"].as_array().expect("entries").clone();
    let group = entries.last().expect("a move")["group"].clone();
    entries.iter().filter(|e| e["group"] == group).map(|e| e["action"].clone()).collect()
}

/// The moves without what each shuffle is stamped with: that is the log's to give, by where the move stands in it.
fn unstamped(mut moves: Value) -> Value {
    for one in moves.as_array_mut().expect("moves") {
        one.as_object_mut().expect("a move").remove("salt");
    }
    moves
}

/// What the lane's own table came to with a line's answers: the moves made, or none.
fn moves(expect: &Value) -> Option<Value> {
    let read = |v: &Value| v.as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_else(|| v.clone());
    read(&read(expect)[0]).get("do").cloned()
}

/// Every use of the lane's window that ends in moves, answered from start to end one way.
fn every_use_of_the_lane(by: By, solo: bool) -> usize {
    let name = if solo { "the window's own table, one player" } else { "the window's own table" };
    let (input, expect) = lane_case("duel-shortcuts", name);
    let mut made = 0;
    for (ask, said) in input["asks"].as_array().expect("asks").iter().zip(expect.as_array().expect("answers")) {
        if ask["op"] != "asking" {
            continue;
        }
        for (line, came) in ask["lines"].as_array().expect("lines").iter().zip(said.as_array().expect("a list")) {
            let Some(moves) = moves(came).filter(|_| line.get("answers").is_none()) else { continue };
            let mut t = dealt(by, solo);
            let was = t.entries();
            uses(&mut t, by, line["uid"].as_i64().expect("a card") as i32);
            if let Some(effect) = line["effect"].as_str() {
                let which = t.duel().choosing().is_some_and(|c| c.which);
                let options = t.duel().options(line["uid"].as_i64().expect("a card") as i32);
                let k = options.iter().filter(|o| o.legal).position(|o| o.effect == effect).expect("it may be used");
                if which {
                    answers(&mut t, by, &serde_json::json!([k]), None);
                }
            }
            let given = line["given"].as_array().expect("answers");
            let mut k = 0;
            // The lane gives an answer too many where a card may stand only one way: its use has ended by then.
            while k < given.len() && t.duel().choosing().is_some() {
                assert_eq!(t.entries(), was, "{by:?} {line}: nothing is on the log before the last answer");
                k += 1 + usize::from(answers(&mut t, by, &given[k], given.get(k + 1)));
            }
            assert!(t.duel().choosing().is_none(), "{by:?} {line}: {:?}", t.window.said());
            assert_eq!(unstamped(last_group(&t)), unstamped(moves), "{by:?} {line}");
            made += 1;
        }
    }
    made
}

#[test]
fn every_use_comes_to_the_log_kotlins_engine_wrote_of_the_same_answers() {
    for (by, solo) in [By::Presses, By::Keys, By::Finger].into_iter().flat_map(|by| [(by, true), (by, false)]) {
        let made = every_use_of_the_lane(by, solo);
        assert!(made >= 8, "{by:?}, one player {solo}: only {made}");
    }
}

// ---- asked for ----------------------------------------------------------------------------------------------------------

/// Herald's effect asked for on the desk, by its name.
fn called(solo: bool, effect: &str) -> Table {
    let mut t = desk(solo);
    assert!(t.duels(|d, app| d.use_shortcut(app, uid::HERALD, Some(effect))));
    t.window.hands.lay_out();
    t
}

fn hint(t: &Table) -> Option<String> {
    t.duel().choosing().and_then(|c| c.hint.clone())
}

/// What stands picked, by card.
fn picked(t: &Table) -> Vec<i32> {
    let Decision::Cards(q) = asked(t) else { return Vec::new() };
    t.duel().choosing().expect("asks").picks.iter().map(|i| q.among[*i as usize]).collect()
}

fn pick(t: &mut Table, uids: &[i32]) {
    t.duels(|d, _| shortcut::take(d, uids));
    t.window.hands.lay_out();
}

#[test]
fn a_card_with_one_written_effect_asks_its_first_question_and_one_with_several_which() {
    let mut t = desk(true);
    t.walk_to(uid::GATE);
    t.key("u");
    assert!(matches!(asked(&t), Decision::Zone { .. }), "one effect: straight to where the Spell goes");
    assert!(t.window.mentions("Gatekeeper Gate") && stands(&t, "duel:shortcut"));
    t.key("escape");
    assert!(t.duel().choosing().is_none() && !stands(&t, "duel:shortcut"));
    t.walk_to(uid::HERALD);
    t.key("u");
    assert!(t.duel().choosing().is_some_and(|c| c.which));
    for label in ["Call", "Rally", "Sweep"] {
        assert!(t.window.says(label), "{label}: {:?}", t.window.said());
    }
    t.key("escape");
    // One with nothing written for it says so, and nothing opens.
    t.walk_to(uid::VELL_HAND);
    t.key("u");
    assert!(t.duel().choosing().is_none());
    assert_eq!(t.note(), "This card has no Shortcut written for it");
    assert_eq!(t.entries(), desk(true).entries());
}

#[test]
fn the_rows_beside_a_card_use_its_effects_and_grey_the_ones_it_may_not() {
    let mut t = desk(true);
    let at = t.card(uid::HERALD);
    t.click_at(at, Button::Primary);
    assert!(t.window.has("duel:use:0") && t.window.has("duel:use:2"), "{:?}", t.window.said());
    t.click("duel:use:1");
    assert!(matches!(asked(&t), Decision::Cards(_)), "Rally asks for its cards");
    t.key("escape");
    // Echo's effect is used from the GY: from the hand it is a word on why not, and no press.
    let at = t.card(uid::ECHO_HAND);
    t.click_at(at, Button::Primary);
    assert!(!t.window.has("duel:use:0") && t.window.mentions("Not from where it is: the GY."), "{:?}", t.window.said());
}

#[test]
fn an_unseen_card_is_refused_in_the_same_words_whatever_is_written_for_it() {
    let mut t = desk(false);
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    // Theirs face-down, one that has written effects and one that has none.
    let hidden = [uid::SENTRY_GY + 2, uid::SENTRY_GY + 3];
    for (i, u) in hidden.into_iter().enumerate() {
        let to = Place::Zone(Zone { seat: 1, kind: ZoneKind::Monster, index: 2 + i as i32 });
        t.duels(|d, app| shortcut::face_down(app, d, u, to));
    }
    t.duels(|d, _| shortcut::written_too(d, fx_samples::SENTRY, fx_samples::HERALD));
    let mut words = Vec::new();
    for u in hidden {
        assert!(!t.duels(|d, app| d.use_shortcut(app, u, None)));
        words.push(t.note());
        assert!(t.duels(|d, app| d.offers(app, u).is_none()), "its rows offer nothing");
        let at = t.card(u);
        t.click_at(at, Button::Primary);
        assert!(!t.window.has("duel:use:0"));
    }
    assert_eq!(words[0], words[1]);
    assert!(!words[0].contains("Herald") && t.duel().choosing().is_none());
}

#[test]
fn over_a_replay_no_shortcut_is_used() {
    let mut t = desk(true);
    t.duels(|d, _| shortcut::put_away_and_open(d));
    let was = t.entries();
    assert!(!t.duels(|d, app| d.use_shortcut(app, uid::HERALD, None)));
    let why = t.note();
    assert!(why.contains("replay"), "{why}");
    assert!(t.duel().choosing().is_none());
    t.key("u");
    assert!(t.duel().choosing().is_none() && t.entries() == was);
    assert!(t.duel().shortcuts().is_none(), "nothing written is offered of a record");
    assert!(t.duel().options(uid::HERALD).is_empty());
    t.duels(|d, _| d.close_replay());
    assert!(!t.duel().options(uid::HERALD).is_empty(), "and the duel's are there again");
}

#[test]
fn a_use_asked_for_here_is_not_made_on_a_table_another_app_joined() {
    let mut t = called(false, "call");
    pick(&mut t, &[uid::VELL_HAND]);
    t.key("enter");
    assert!(matches!(asked(&t), Decision::Zone { .. }));
    let was = (t.entries(), t.log());
    t.window.hands.app.with(|d: &mut Duels, _| d.net.role = Some(Net::Host));
    t.window.hands.lay_out();
    t.key("3");
    assert_eq!((t.note().as_str(), t.entries(), t.log()), (NO_SHORTCUTS, was.0, was.1));
}

#[test]
fn a_replay_opened_while_it_asks_lets_the_use_go() {
    let mut t = called(true, "call");
    t.duels(|d, _| shortcut::put_away_and_open(d));
    assert!(t.duel().replay.is_some() && t.duel().choosing().is_none());
    assert!(!stands(&t, "duel:shortcut"));
}

/// B614. A question half answered went on by its answers' places on a table that had moved under it.
#[test]
fn a_question_goes_with_the_table_it_was_asked_on() {
    let lp = |seat| DuelAction::Lp(neue_core::duel::action::Lp { seat, delta: -100, set: None });
    let mut t = called(false, "call");
    pick(&mut t, &[uid::VELL_HAND]);
    // Words change nothing it asks about.
    let said = DuelAction::Chat(neue_core::duel::action::Chat { seat: 1, text: "a moment".into() });
    assert!(t.duels(|d, app| d.act(app, &[said], Some(1))));
    assert_eq!(picked(&t), [uid::VELL_HAND]);
    // The other seat's move does.
    assert!(t.duels(|d, app| d.act(app, &[lp(1)], Some(1))));
    assert!(t.duel().choosing().is_none());
    assert!(t.note().contains("The table moved on"), "{}", t.note());
    let was = t.entries();
    t.key("enter");
    assert_eq!(t.entries(), was, "nothing is made of what was picked");
    // Another duel has nothing said of it.
    let mut t = called(false, "call");
    pick(&mut t, &[uid::VELL_HAND]);
    let mut other = t.duel().game.clone().expect("a duel");
    other.header.id = "another".into();
    t.duels(|d, _| d.changed(other));
    assert!(t.duel().choosing().is_none() && t.duel().problem.is_none());
}

// ---- while it asks --------------------------------------------------------------------------------------------------------

#[test]
fn a_press_on_the_table_answers_and_nothing_there_is_moved() {
    let mut t = called(true, "call");
    let was = (t.entries(), t.log());
    // The near hand's candidate pressed is picked, and pressed again let go.
    let at = t.card(uid::VELL_HAND);
    t.click_at(at, Button::Primary);
    assert_eq!(picked(&t), [uid::VELL_HAND]);
    assert!(!t.duel().verbs_shown(), "no verbs open beside it");
    t.click_at(at, Button::Primary);
    assert!(picked(&t).is_empty());
    // One that is no candidate is read, and so is any card under the right button.
    let toll = t.card(uid::TOLL);
    t.click_at(toll, Button::Primary);
    assert_eq!((t.duel().inspected, picked(&t).len()), (Some(uid::TOLL), 0));
    t.click_at(at, Button::Secondary);
    assert_eq!((t.duel().inspected, picked(&t).len()), (Some(uid::VELL_HAND), 0));
    // A pile that holds one opens as a row, and its card is picked there.
    let gy = t.at_pile(0, PileKind::Gy);
    t.click_at(gy, Button::Primary);
    assert_eq!(t.duel().strip, Some((0, PileKind::Gy)));
    let vell = t.card(uid::VELL_GY);
    t.click_at(vell, Button::Primary);
    assert_eq!(picked(&t), [uid::VELL_GY]);
    t.key("escape");
    assert!(t.duel().strip.is_none() && t.duel().choosing().is_some(), "Esc shuts the pile first");
    // Nothing is carried, and no key of the table's is heard.
    let away = t.at_zone(0, ZoneKind::Monster, 3);
    t.carry(at, away);
    for key in ["s", "x", "g", "n", "shift n", "shift q", "f", "z", "shift w"] {
        t.key(key);
        t.duels(|d, _| d.write_in_choice(""));
        t.key("escape");
    }
    assert_eq!((t.entries(), t.log()), was);
    assert!(matches!(asked(&t), Decision::Cards(_)));
    assert!(t.duel().spot.open.is_none());
}

/// How dark the darkest point of a candidate's card is, its name and place under it left out.
fn face_of(t: &Table, card: i32) -> u8 {
    let Decision::Cards(q) = asked(t) else { panic!("{:?}", asked(t)) };
    let at = q.among.iter().position(|u| *u == card).expect("a candidate");
    let cell = t.window.hands.page.press_at(&format!("duel:shortcut:pick:{at}")).expect("its cell");
    let [l, top, r, _] = cell.map(|v| v.round() as i32);
    t.window.darkest_of([l, top, r, top + 70])
}

#[test]
fn a_card_that_can_no_longer_be_picked_is_faint_and_one_picked_is_not() {
    let mut t = called(true, "rally");
    let (first, second, third) = (uid::VELL_HAND, uid::ECHO_HAND, uid::VELL_GY);
    let whole = [first, second, third].map(|u| face_of(&t, u));
    assert!(whole.iter().all(|dark| *dark < 60), "{whole:?}");
    pick(&mut t, &[first]);
    assert!([first, second, third].iter().all(|u| face_of(&t, *u) < 60), "one more may be picked");
    pick(&mut t, &[second]);
    assert!(face_of(&t, first) < 60 && face_of(&t, second) < 60, "what is picked stands");
    assert!(face_of(&t, third) > 100, "no more may: {}", face_of(&t, third));
    // One let go, and it is offered again.
    pick(&mut t, &[first]);
    assert!(face_of(&t, third) < 60);
}

#[test]
fn the_row_enter_takes_is_never_one_the_rules_refuse() {
    let mut t = desk(true);
    t.duels(|d, app| assert!(d.use_shortcut(app, uid::HERALD, Some("call"))));
    pick(&mut t, &[uid::VELL_HAND]);
    t.key("enter");
    t.key("3");
    t.duels(|d, app| d.use_shortcut(app, uid::HERALD, None));
    t.window.hands.lay_out();
    let legal: Vec<bool> = t.duel().options(uid::HERALD).iter().map(|o| o.legal).collect();
    assert_eq!(legal, [false, true, true], "used once in this turn already");
    let set = t.window.set();
    for (row, how) in [("Call", "tq"), ("Rally", "tm"), ("Sweep", "t")] {
        let set: Vec<&str> = set.iter().filter_map(|w| w.split_once(' ')).filter(|w| w.1 == row).map(|w| w.0).collect();
        assert_eq!(set, [how], "{row}: quiet, medium where Enter takes it, plain");
    }
    t.key("enter");
    let Decision::Cards(q) = asked(&t) else { panic!("{:?}", asked(&t)) };
    assert_eq!(q.max, 2, "Rally's");
}

#[test]
fn enter_waits_for_enough_and_says_what_for() {
    let mut t = desk(true);
    t.duels(|d, app| shortcut::stand_at(app, d, "order"));
    t.key("escape");
    t.key("escape");
    t.key("escape");
    // Toll sends two: one is not enough.
    let Decision::Cards(q) = asked(&t) else { panic!("{:?}", asked(&t)) };
    assert_eq!((q.min, q.max), (2, 2));
    pick(&mut t, &[uid::ECHO_DECK[0]]);
    assert_eq!(t.window.why_not("duel:shortcut:enter").as_deref(), Some("Pick 1 more"));
    t.key("enter");
    assert_eq!(hint(&t).as_deref(), Some("Pick 1 more"));
    assert!(t.window.says("Pick 1 more"));
    let was = t.entries();
    t.click("duel:shortcut:enter");
    assert!(matches!(asked(&t), Decision::Cards(_)) && t.entries() == was);
    pick(&mut t, &[uid::ECHO_DECK[1]]);
    assert_eq!(t.window.why_not("duel:shortcut:enter"), None);
    // A third is not taken in another's place: it says to let one go.
    pick(&mut t, &[uid::HERALD_DECK]);
    assert_eq!(picked(&t).len(), 2);
    assert!(hint(&t).expect("a word").contains("let one go first"));
}

/// What Enter does is said whole where the letters are a third larger, on a desk's smallest window and on a phone (B238).
#[test]
fn enters_words_are_whole_in_a_small_window_with_larger_letters() {
    for (form, size, density) in [
        (Form::Desk, (1_000, 800), 1.0),
        (Form::Tablet, (800, 1_280), 1.0),
        (Form::Phone { tall: true }, (720, 1_600), 2.0),
    ] {
        let mut t = Table::bare(form, size, density);
        t.window.hands.app.font_scale = 1.3;
        for shot in ["pick", "place"] {
            t.duels(|d, app| {
                shortcut::dealt(app, d, true);
                shortcut::stand_at(app, d, shot);
            });
            t.window.settled();
            // What stands over the table is read last.
            let [left, top, right, foot] = t.window.hands.page.press_at("duel:shortcut:enter").expect("Enter");
            let read = t.window.hands.page.readings().into_iter().rfind(|r| {
                let b = r.exact;
                b[0] >= left - 1.0 && b[1] >= top - 1.0 && b[2] <= right + 1.0 && b[3] <= foot + 1.0
            });
            let said = read.expect("Enter's words").value;
            assert!(t.whole(&said, Role::TextMedium), "{form:?}, {shot}: {said}");
        }
    }
}

#[test]
fn a_zone_it_cannot_take_says_why_and_the_pointer_says_what_a_press_would_do() {
    let mut t = called(true, "call");
    pick(&mut t, &[uid::VELL_HAND]);
    t.key("enter");
    let (open, shut) = (t.at_zone(0, ZoneKind::Monster, 2), t.at_zone(0, ZoneKind::Spell, 1));
    let taken = t.card(uid::HERALD);
    t.window.point(open);
    assert_eq!(t.caption(), "Place \u{b7} M3 \u{b7} Attack");
    assert!(t.window.mentions("in M3"), "Enter takes the zone pointed at: {:?}", t.window.said());
    t.window.point(taken);
    assert!(t.caption().contains("Taken by Gatekeeper Herald"), "{}", t.caption());
    t.click_at(shut, Button::Primary);
    assert_eq!(hint(&t).as_deref(), Some("Not a zone this can take"));
    t.key("shift 2");
    assert_eq!(hint(&t).as_deref(), Some("That zone is not one it can take"));
    assert!(matches!(asked(&t), Decision::Zone { .. }));
    // Face-down is not one of its positions: the chip is off, with its reason.
    let why = t.window.why_not("duel:shortcut:position:Set").expect("off");
    assert!(why.contains("face-up"), "{why}");
    t.key("e");
    assert_eq!(hint(&t), Some(why));
    // Space goes round the ones it has.
    t.key("space");
    t.window.point(open);
    assert_eq!(t.caption(), "Place \u{b7} M3 \u{b7} Defense");
    t.click_at(open, Button::Primary);
    assert!(t.duel().choosing().is_none(), "the position went with the zone");
    let vell = t.state();
    assert_eq!(vell.card(uid::VELL_HAND).expect("there").pos, CardPosition::FaceUpDef);
}

#[test]
fn one_answer_back_is_one_press_whichever_it_is() {
    for back in ["escape", "ctrl z", "press"] {
        let go_back = |t: &mut Table| if back == "press" { t.click("duel:shortcut:back") } else { t.key(back) };
        let mut t = called(true, "rally");
        let was = (t.entries(), t.log());
        pick(&mut t, &[uid::VELL_HAND, uid::ECHO_HAND]);
        t.key("enter");
        t.key("3");
        // The first is placed, its position with it: one press back takes both.
        let Decision::Zone { card: Some(second), .. } = asked(&t) else { panic!("{:?}", asked(&t)) };
        assert_eq!(second, uid::ECHO_HAND, "{back}");
        go_back(&mut t);
        assert!(matches!(asked(&t), Decision::Zone { card: Some(uid::VELL_HAND), .. }), "{back}: {:?}", asked(&t));
        go_back(&mut t);
        assert!(matches!(asked(&t), Decision::Cards(_)), "{back}");
        assert!(picked(&t).is_empty());
        go_back(&mut t);
        assert!(t.duel().choosing().is_none(), "{back}");
        assert_eq!((t.entries(), t.log()), was, "{back}: nothing was committed");
    }
}

#[test]
fn what_is_typed_answers_and_what_matches_nothing_says_so() {
    let mut t = called(false, "sweep");
    let types = |t: &mut Table, words: &str| {
        t.key("slash");
        t.window.hands.lay_out();
        assert!(t.window.has("duel:shortcut:type"), "{:?}", t.window.said());
        t.window.typed(words);
        t.window.key("enter");
        t.window.hands.lay_out();
    };
    types(&mut t, "om1");
    assert_eq!(picked(&t), [uid::SENTRY], "{:?}", hint(&t));
    types(&mut t, "nobody");
    assert_eq!(hint(&t).as_deref(), Some("\u{201c}nobody\u{201d} is not one of these"));
    types(&mut t, " THORNVEIL WARDEN ");
    assert_eq!(picked(&t).len(), 2);
    // Esc puts the field away before it takes an answer back.
    t.key("slash");
    t.window.typed("om");
    t.key("escape");
    assert_eq!(t.duel().choosing().expect("asks").typed, None);
    assert_eq!(picked(&t).len(), 2);
    // A letter that is no key of the question opens the field holding it.
    t.key("t");
    assert_eq!(t.duel().choosing().expect("asks").typed.as_deref(), Some("t"), "{:?}", t.window.said());
}

#[test]
fn a_zone_answers_only_where_a_zone_is_asked_for() {
    // One card is asked for: a zone's number is no card's.
    let mut t = called(true, "call");
    let cards = asked(&t);
    assert!(!t.duels(|d, app| d.place_in(app, 0)));
    assert!(asked(&t) == cards && picked(&t).is_empty());
    pick(&mut t, &[uid::VELL_HAND]);
    t.key("enter");
    let Decision::Zone { among, .. } = asked(&t) else { panic!("{:?}", asked(&t)) };
    let was = t.entries();
    assert!(!t.duels(|d, app| d.place_in(app, among.len())), "nor a zone there is not");
    assert!(matches!(asked(&t), Decision::Zone { .. }) && t.entries() == was);
    assert!(t.duels(|d, app| d.place_in(app, 0)));
    assert!(t.duel().choosing().is_none());
}

#[test]
fn a_letter_is_the_positions_where_one_is_asked_and_else_the_fields() {
    for letter in ["a", "d", "e"] {
        let mut t = called(true, "call");
        t.key(letter);
        assert_eq!(t.duel().choosing().expect("asks").typed.as_deref(), Some(letter));
        assert_eq!(t.duel().choosing().expect("asks").position, None);
    }
    let mut t = called(true, "call");
    pick(&mut t, &[uid::VELL_HAND]);
    t.key("enter");
    t.key("d");
    let c = t.duel().choosing().map(|c| (c.position, c.typed.clone()));
    assert_eq!(c, Some((Some(CardPosition::FaceUpDef), None)));
}

#[test]
fn up_and_down_walk_the_rows_to_their_ends() {
    let mut t = desk(true);
    t.duels(|d, app| d.use_shortcut(app, uid::HERALD, None));
    t.window.hands.lay_out();
    let mut walked = Vec::new();
    for key in ["down", "down", "down", "up", "up", "up"] {
        t.key(key);
        walked.push(t.duel().choosing().expect("asks").cursor);
    }
    assert_eq!(walked, [1, 2, 2, 1, 0, 0]);
    t.key("down");
    t.key("enter");
    let Decision::Cards(q) = asked(&t) else { panic!("{:?}", asked(&t)) };
    assert_eq!(q.max, 2, "the second row is Rally's");
}

#[test]
fn a_waiting_triggers_question_is_still_whose_it_is_with_its_card_unnamed() {
    let mut t = desk(false);
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    let to = Place::Zone(Zone { seat: 1, kind: ZoneKind::Monster, index: 2 });
    let hidden = uid::SENTRY_GY + 2;
    t.duels(|d, app| shortcut::face_down(app, d, hidden, to));
    let of = |uid: i32| FxSource { uid, effect: "draw".into(), label: "Draw".into() };
    for (card, named) in [(uid::ECHO_HAND, true), (hidden, false)] {
        let asks = Decision::YesNo { why: "Use Gatekeeper Echo?".into(), effect: Some(of(card)), by: Some(1) };
        let told = t.duels(|d, app| d.told(app, &asks, 0));
        let Decision::YesNo { why, by, .. } = told else { panic!("{told:?}") };
        assert_eq!((why.contains("Echo"), by), (named, Some(1)), "{why}: Use or Skip, not Yes or No");
    }
}

#[test]
fn which_and_yes_or_no_are_answered_in_words() {
    let mut t = desk(true);
    t.duels(|d, app| d.use_shortcut(app, uid::HERALD, None));
    t.duels(|d, app| assert!(d.typed_answer(app, "ral")));
    assert!(matches!(asked(&t), Decision::Cards(_)));
    t.duels(|d, app| assert!(d.typed_answer(app, "H1")));
    t.key("enter");
    t.duels(|d, app| assert!(d.typed_answer(app, "m2")));
    assert!(t.duel().choosing().is_none(), "{:?}", t.duel().choosing().map(|c| c.question.clone()));
    let mut t = desk(true);
    t.duels(|d, app| shortcut::stand_at(app, d, "order"));
    t.key("escape");
    assert!(matches!(asked(&t), Decision::YesNo { .. }), "{:?}", asked(&t));
    t.duels(|d, app| assert!(!d.typed_answer(app, "perhaps") && d.typed_answer(app, "No")));
    assert!(t.duel().choosing().is_none(), "one trigger left goes on by itself");
}

#[test]
fn the_waiting_triggers_are_put_in_order_and_go_on_the_chain_in_it() {
    for by in ["keys", "presses"] {
        let mut t = desk(true);
        t.duels(|d, app| shortcut::stand_at(app, d, "order"));
        let Decision::Order { triggers, .. } = asked(&t) else { panic!("{:?}", asked(&t)) };
        assert_eq!(t.duel().choosing().expect("asks").order, [0, 1]);
        if by == "keys" {
            t.window.alt("down");
        } else {
            t.click("duel:shortcut:later:0");
        }
        assert_eq!(t.duel().choosing().expect("asks").order, [1, 0], "{by}");
        if by == "keys" {
            t.key("enter");
        } else {
            t.click("duel:shortcut:enter");
        }
        assert!(t.duel().choosing().is_none());
        let links: Vec<Value> = last_group(&t).as_array().expect("moves").clone();
        let links: Vec<i64> = links.iter().filter(|m| m["t"] == "chain").filter_map(|m| m["uid"].as_i64()).collect();
        let of = |i: usize| i64::from(triggers[i].uid);
        assert!(links.ends_with(&[of(1), of(0)]), "{by}: {links:?}");
    }
}

// ---- the chain ------------------------------------------------------------------------------------------------------------

/// Toll on the chain of a two-seat table, which waits for it to be resolved.
fn waiting() -> Table {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.duels(|d, app| {
        shortcut::dealt(app, d, false);
        assert!(d.use_shortcut(app, uid::TOLL, None));
    });
    t.key("shift 1");
    assert!(t.duel().choosing().is_none(), "{:?}", t.window.said());
    assert_eq!(t.state().chain.len(), 1);
    t
}

#[test]
fn a_written_chain_is_resolved_by_hand_or_as_it_is_written() {
    // Asked both ways: the key, then Enter, a press, U, a press, Esc and another key.
    let ends: [(&str, bool, bool); 7] = [
        ("enter", true, false),
        ("shift q", true, false),
        ("duel:resolve:hand", true, false),
        ("u", false, true),
        ("duel:resolve:shortcut", false, true),
        ("escape", false, false),
        ("duel:resolve:cancel", false, false),
    ];
    for (how, by_hand, written) in ends {
        let mut t = waiting();
        t.key("shift q");
        assert!(stands(&t, "duel:resolve"), "{:?}", t.window.said());
        assert_eq!(t.state().chain.len(), 1, "nothing is resolved before it is said how");
        if how.starts_with("duel:") {
            t.click(how);
        } else {
            t.key(how);
        }
        assert!(!stands(&t, "duel:resolve"), "{how}");
        assert_eq!(t.state().chain.is_empty(), by_hand, "{how}");
        assert_eq!(t.duel().choosing().is_some(), written, "{how}");
        if written {
            assert!(matches!(asked(&t), Decision::Cards(_)), "which two to send");
        }
    }
    // Any other key puts the strip away and does what it does.
    let mut t = waiting();
    t.key("shift q");
    t.key("i");
    assert!(!stands(&t, "duel:resolve"));
    let coordinates = |t: &Table| t.window.hands.app.settings().duel.coordinates;
    assert_ne!(coordinates(&t), coordinates(&Table::desk()));
    // A chain made by hand resolves at once.
    let mut t = desk(false);
    let link = ChainAdd { seat: 0, uid: Some(uid::VELL_HAND), note: "".into(), targets: Vec::new() };
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::ChainAdd(link)], Some(0))));
    t.key("shift q");
    assert!(t.state().chain.is_empty() && !stands(&t, "duel:resolve"));
}

#[test]
fn a_written_links_own_menu_resolves_it_as_written() {
    let mut t = waiting();
    t.duels(|d, _| d.chain_menu = Some(0));
    t.window.hands.lay_out();
    assert!(t.window.says("Resolve as written"), "{:?}", t.window.said());
    // The newest link's rows: Resolve, then this.
    t.click("duel:link:1");
    assert!(matches!(asked(&t), Decision::Cards(_)));
    assert!(t.duel().chain_menu.is_none());
}

// ---- the written effects themselves -----------------------------------------------------------------------------------------

fn folder(t: &Table) -> std::path::PathBuf {
    t.window.dir.path().join("data").join("effects")
}

/// A window over a folder that holds the samples' effects as the app keeps them.
fn with_a_library(t: &mut Table) {
    t.window.hands.app.builder.cards = CardIndex::build(fx_samples::cards()).into();
    std::fs::create_dir_all(folder(t)).expect("a folder");
    for script in fx_samples::scripts() {
        std::fs::write(folder(t).join(format!("{}.json", script.card)), FxCodec::encode(&script)).expect("written");
    }
}

fn from_the_folder(ready: impl FnOnce(&Table)) -> Table {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    with_a_library(&mut t);
    ready(&t);
    // The page as it is opened, over a folder that already holds them.
    let folder = t.window.hands.app.folder.clone();
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    hands.app.folder = folder;
    hands.app.builder.cards = CardIndex::build(fx_samples::cards()).into();
    t.window.hands = hands;
    t.window.go(PageId::Duel);
    t.window.hands.app.with(|d: &mut Duels, _| d.changed(fx_samples::game(true, 7)));
    t.window.settled();
    t.window.hands.wait(600);
    t.window.hands.lay_out();
    t
}

#[test]
fn effects_are_read_from_the_folder_and_what_is_played_is_marked_there() {
    let mut t = from_the_folder(|_| ());
    let played = folder(&t).join("played.json");
    assert!(!played.exists());
    // Until it is played a card with written effects does by default what it always did.
    let before = t.duels(|d, app| d.default_verb(app, uid::HERALD, 0));
    assert_ne!(before, DuelVerb::Shortcut);
    t.duels(|d, app| assert!(d.use_shortcut(app, uid::HERALD, Some("call")), "{:?}", d.problem));
    pick(&mut t, &[uid::VELL_HAND]);
    t.key("enter");
    t.key("3");
    assert!(t.duel().choosing().is_none());
    let marks = || std::fs::read_to_string(&played).expect("the marks");
    assert!(marks().contains(&fx_samples::HERALD.to_string()), "{}", marks());
    // Undone it was not played, and put back it was.
    t.key("ctrl z");
    assert!(!marks().contains(&fx_samples::HERALD.to_string()), "{}", marks());
    t.key("ctrl y");
    assert!(marks().contains(&fx_samples::HERALD.to_string()));
}

/// Another device's marks come into the file while the app is open, and the file held by another program for a moment: the next
/// one is made to what it holds then, and none of either is lost.
#[test]
fn a_mark_is_made_to_what_the_file_holds_then() {
    let mut t = from_the_folder(|_| ());
    let played = folder(&t).join("played.json");
    let uses = |card: i32| vec![FxPlayedUse { card, script: "made".into(), effect: "one".into() }];
    let marks = |t: &mut Table, card: i32, at: i64| t.duels(|d, _| d.effects.play(&uses(card), true, at));
    let has = |card: i32| std::fs::read_to_string(&played).expect("the marks").contains(&card.to_string());
    marks(&mut t, 900_000_901, 1);
    let theirs = std::fs::read_to_string(&played).expect("the marks").replace("900000901", "900000902");
    std::fs::write(&played, &theirs).expect("written");
    marks(&mut t, 900_000_903, 2);
    assert!(has(900_000_902) && has(900_000_903), "the other device's is there still");
    // It does not read for a moment: nothing is written over it, and what was played waits.
    let whole = std::fs::read_to_string(&played).expect("the marks");
    std::fs::write(&played, "[").expect("written");
    marks(&mut t, 900_000_904, 3);
    assert_eq!(std::fs::read_to_string(&played).expect("there"), "[");
    assert!(t.duel().effects.marks().encode().contains("900000904"), "it is shown all the same");
    std::fs::write(&played, whole).expect("written");
    marks(&mut t, 900_000_905, 4);
    for card in [900_000_902, 900_000_903, 900_000_904, 900_000_905] {
        assert!(has(card), "{card}");
    }
}

#[test]
fn effects_read_again_for_another_pool_are_the_tables_at_once() {
    let mut t = from_the_folder(|t| std::fs::remove_dir_all(folder(t)).expect("removed"));
    assert!(t.duel().shortcuts().is_none() && t.duel().options(uid::HERALD).is_empty());
    // The pool come in while the page is away: what is written is read against it, and the table, which has not moved, has it.
    let back = |t: &mut Table| {
        t.window.hands.app.builder.cards = CardIndex::build(fx_samples::cards()).into();
        t.window.go(PageId::Decks);
        t.window.go(PageId::Duel);
        t.window.hands.wait(600);
        t.window.hands.lay_out();
    };
    with_a_library(&mut t);
    back(&mut t);
    assert_eq!(t.duel().options(uid::HERALD).len(), 3);
    // One taken away again is offered no more, on the same table.
    std::fs::remove_file(folder(&t).join(format!("{}.json", fx_samples::HERALD))).expect("removed");
    back(&mut t);
    assert!(t.duel().shortcuts().is_some() && t.duel().options(uid::HERALD).is_empty());
}

#[test]
fn a_card_that_plays_itself_opens_its_shortcut_on_the_default_gesture() {
    // Its warnings accepted by the person, then played by hand once: from then on it plays itself.
    let warnings = from_the_folder(|_| ()).duel().effects.trust().open_warnings(fx_samples::HERALD);
    let review = warnings.iter().fold(FxReview::new(fx_samples::HERALD), |r, w| {
        r.accept(&w.key(), "Read by hand", fx_library::PERSON, 1).expect("accepted")
    });
    let mut t = from_the_folder(|t| {
        std::fs::write(folder(t).join(fx_library::review(fx_samples::HERALD)), review.encode()).expect("written");
    });
    t.duels(|d, app| assert!(d.use_shortcut(app, uid::HERALD, Some("call"))));
    pick(&mut t, &[uid::VELL_HAND]);
    t.key("enter");
    t.key("3");
    let at = t.card(uid::HERALD);
    let by_hand = t.duels(|d, app| d.default_verb(app, uid::HERALD, 0));
    assert_ne!(by_hand, DuelVerb::Shortcut, "the person plays every card by hand until it is switched on");
    t.click("duel:bar:table");
    t.choose("Cards you've used play themselves");
    assert_eq!(t.duels(|d, app| d.default_verb(app, uid::HERALD, 0)), DuelVerb::Shortcut);
    t.click("duel:bar:table");
    let rows = t.window.hands.app.menu.as_ref().expect("the menu").rows.iter().map(|r| r.entry.label.clone());
    assert!(rows.into_iter().any(|label| label == "Play every card by hand"), "and it is turned off there");
    t.key("escape");
    t.click_at(at, Button::Secondary);
    assert!(t.duel().choosing().is_some(), "{:?}", t.duel().problem);
}

#[test]
fn a_file_that_cannot_be_read_is_left_as_it_is_and_said() {
    let (herald, marks) = (format!("{}.json", fx_samples::HERALD), "played.json");
    let (broken, odd) = ("{\"card\": what", "[\"not the marks\"]");
    let mut t = from_the_folder(|t| {
        std::fs::write(folder(t).join(&herald), broken).expect("written");
        std::fs::write(folder(t).join(marks), odd).expect("written");
    });
    let said = t.note();
    assert!(said.contains("Gatekeeper Herald cannot be read") && said.contains(&herald), "{said}");
    assert!(said.contains("played cannot be read"), "{said}");
    // That card has none here; the others do, and what is played is kept for this session alone.
    assert!(!t.duels(|d, app| d.use_shortcut(app, uid::HERALD, None)));
    t.duels(|d, app| assert!(d.use_shortcut(app, uid::GATE, None)));
    t.key("shift 1");
    t.key("6");
    let now = |name: &str| std::fs::read_to_string(folder(&t).join(name)).expect("there");
    assert!(t.duel().choosing().is_none(), "{:?}", t.duel().choosing().map(|c| c.question.clone()));
    assert_eq!((now(&herald).as_str(), now(marks).as_str()), (broken, odd));
}

// ---- where it stands ------------------------------------------------------------------------------------------------------

#[test]
fn the_window_stands_whole_within_the_page_in_every_window() {
    let sizes = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Desk, (1100, 700), 1.0),
        (Form::Tablet, (1600, 2560), 2.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
    ];
    for (form, size, density) in sizes {
        for shot in ["which", "pick", "pick2", "place", "extra", "target", "order", "declare"] {
            let mut t = Table::bare(form, size, density);
            t.duels(|d, app| shortcut::stand_at(app, d, shot));
            t.window.hands.lay_out();
            let [left, top, right, bottom] = t.window.hands.rect("duel:shortcut");
            let (w, h) = (size.0 as f32, size.1 as f32);
            let whole = left >= 0.0 && top >= 0.0 && right <= w + 1.0 && bottom <= h + 1.0;
            assert!(whole, "{shot} at {size:?}: {:?}", [left, top, right, bottom]);
            // Every one of its presses can be reached, or scrolled to.
            let names = t.window.hands.page.presses();
            assert!(names.iter().any(|(p, _)| p.name == "duel:shortcut:back"), "{shot} at {size:?}");
        }
    }
}

/// B998: lying down the sheet lay over the whole table, with no zone in sight. It stands beside it, its buttons in view, and a
/// lit zone is chosen by a finger, with the log and the card beside the table or put away.
#[test]
fn on_a_phone_lying_down_the_table_is_seen_and_a_lit_zone_is_tapped() {
    for shown in [true, false] {
        for shot in ["which", "pick", "pick2", "place", "extra", "target", "order", "declare"] {
            let mut t = Table::bare(Form::Phone { tall: false }, (2220, 1080), 3.0);
            t.window.hands.app.update_settings(|s| s.duel.log_shown = shown);
            t.window.hands.lay_out();
            t.duels(|d, app| shortcut::stand_at(app, d, shot));
            t.window.hands.lay_out();
            let [left, top, right, bottom] = t.window.hands.rect("duel:shortcut");
            let [table, ..] = t.window.hands.rect("duel:table");
            let field = t.duel().layout.borrow().as_ref().expect("a table").field.left;
            assert!(right <= table + field * 3.0, "{shot}, {shown}: over the table, {right}");
            assert!(!t.window.says("The card"), "{shot}, {shown}: the rail is not drawn under it");
            for button in ["duel:shortcut:back", "duel:shortcut:enter"] {
                let page = &t.window.hands.page;
                let Some(at) = page.press_at(button) else {
                    assert!(button.ends_with("enter") && shot == "declare", "{shot}, {shown}: no {button}");
                    continue;
                };
                assert!(at[0] >= left && at[1] >= top && at[2] <= right && at[3] <= bottom, "{shot}: {button} {at:?}");
            }
            if let Decision::Zone { among, .. } = asked(&t) {
                let (zone, was) = (*among.last().expect("a zone"), t.entries());
                t.tap_at(t.at_zone(zone.seat, zone.kind, zone.index));
                let went = t.duel().choosing().is_none_or(|c| !matches!(&c.question, Decision::Zone { .. }));
                assert!(went || t.entries() > was, "{shot}, {shown}: the zone was not chosen");
            }
        }
    }
}

/// Where a question on a phone scrolls.
const PLACE: &str = "scroll:duel:shortcut:";

/// A finger draws the question up a little, over the words at its left edge: the names under a field, where it has them.
fn drawn_up(t: &mut Table) {
    let (_, [left, top, _, bottom]) =
        t.window.hands.page.targets(PLACE).into_iter().last().expect("a place that scrolls");
    let from = (left + 6.0, top + (bottom - top) * 0.75);
    t.window.hands.drag(from, (from.0, top + 4.0), 6);
    t.still();
    t.window.hands.lay_out();
}

/// With the phone's largest letters and the app's own on top of them the question filled the column, and its buttons were cut;
/// on the smallest phone one player's table had no column at all. The buttons are whole in sight at every size, beside the
/// table, and what is asked is reached by scrolling.
#[test]
fn a_question_s_buttons_are_in_sight_at_any_size_of_letters() {
    for (wide, letters) in [2220, 1920].into_iter().flat_map(|wide| [1.0, 1.3, 2.0, 2.6].map(|letters| (wide, letters)))
    {
        for shot in ["which", "pick", "pick2", "place", "extra", "target", "order", "declare"] {
            let said = format!("{shot}, {} dp wide, letters {letters}", wide / 3);
            let mut t = Table::bare(Form::Phone { tall: false }, (wide, 1080), 3.0);
            t.window.hands.app.font_scale = letters;
            t.window.hands.lay_out();
            t.duels(|d, app| shortcut::stand_at(app, d, shot));
            t.window.hands.lay_out();
            let [left, top, right, bottom] = t.window.hands.rect("duel:shortcut");
            let field = t.duel().layout.borrow().as_ref().expect("a table").field.left;
            assert!(right <= t.window.hands.rect("duel:table")[0] + field * 3.0, "{said}: over the table");
            assert!(bottom <= 1080.0, "{said}: out of the window, {bottom}");
            let inside = |at: [f32; 4]| at[0] >= left && at[1] >= top && at[2] <= right && at[3] <= bottom;
            let mut buttons = vec!["duel:shortcut:back"];
            if shot != "declare" {
                buttons.push("duel:shortcut:enter");
            }
            for button in buttons {
                let at = t.window.hands.page.press_at(button).unwrap_or_else(|| panic!("{said}: no {button}"));
                assert!(at[3] - at[1] >= 143.0 && at[2] - at[0] >= 143.0 && inside(at), "{said}: {button} {at:?}");
            }
            // The first of what is asked, by a finger that draws the question up.
            let first = match shot {
                "which" => "duel:shortcut:answer:0",
                "pick" | "pick2" | "target" => "duel:shortcut:pick:0",
                "place" | "extra" => "duel:shortcut:position:Attack",
                "order" => "duel:shortcut:row:0",
                _ => "duel:shortcut:declare:0",
            };
            let seen = |t: &Table| t.window.hands.page.press_at(first).is_some_and(|at| at[3] - at[1] >= 60.0);
            for _ in 0..20 {
                if seen(&t) {
                    break;
                }
                drawn_up(&mut t);
            }
            assert!(seen(&t), "{said}: {first} is never reached");
        }
    }
}

/// B1060: the field a card's name is typed in lay under the soft keyboard. Android's own takes nearly two thirds of a phone
/// lying down (seen on its emulator: 686 of 1080 pixels, under a status bar of 95), and two fifths of one upright.
#[test]
fn a_name_is_declared_over_the_soft_keyboard() {
    for (tall, size, density, keyboard) in [
        (false, (2400, 985), 2.625, 591),
        (false, (2220, 1080), 3.0, 690),
        (false, (1920, 1080), 3.0, 690),
        (true, (1080, 2400), 2.625, 1_000),
    ] {
        for letters in [1.0, 1.3, 2.0] {
            let said = format!("{size:?}, letters {letters}");
            let mut t = Table::bare(Form::Phone { tall }, size, density);
            t.window.hands.app.font_scale = letters;
            t.window.hands.lay_out();
            t.duels(|d, app| shortcut::stand_at(app, d, "declare"));
            t.window.hands.lay_out();
            // Lying down the question is read first: nothing asks for the keyboard until the field is pressed.
            t.still();
            let asked = |t: &Table| t.window.hands.shell.field(&t.window.hands.app).is_some();
            assert_eq!(asked(&t), tall, "{said}: the keyboard is asked for unasked");
            t.tap("duel:shortcut:name");
            assert!(asked(&t), "{said}: a press asks for it");
            t.window.hands.app.ime = keyboard;
            t.still();
            t.window.hands.lay_out();
            let over = (size.1 - keyboard) as f32;
            let whole = |name: &str, least: f32| {
                let at = t.window.hands.page.press_at(name).unwrap_or_else(|| panic!("{said}: no {name}"));
                assert!(at[3] <= over && at[3] - at[1] >= least * density, "{said}: {name} {at:?}");
            };
            whole("duel:shortcut:name", 44.0);
            whole("duel:shortcut:back", 44.0);
            // And something of the first name that answers it.
            whole("duel:shortcut:declare:0", 14.0);
        }
    }
}

/// The pad of a seat's life points left open under a question lifted the page for itself, and the question's top off the screen with
/// it (B1349).
#[test]
fn a_pad_left_open_does_not_lift_the_question_that_is_typed_in() {
    let stands = |pad: Option<i32>| {
        let mut t = Table::bare(Form::Phone { tall: false }, (2400, 985), 2.625);
        t.duels(|d, app| {
            d.lp_pad = pad;
            shortcut::stand_at(app, d, "declare");
        });
        t.window.hands.lay_out();
        t.still();
        t.tap("duel:shortcut:name");
        t.window.hands.app.ime = 591;
        t.still();
        t.window.hands.lay_out();
        assert_eq!(t.duel().lp_pad, pad, "the pad is as it was");
        t.window.hands.rect("duel:shortcut").map(f32::to_bits)
    };
    assert_eq!(stands(Some(0)), stands(None));
    assert_eq!(stands(Some(1)), stands(None));
}

/// The soft keyboard put away while a card's name is typed lets go of the field, so a press on it brings the keyboard again.
/// What was typed stays, and the question with it. (Seen on the emulator: the field kept the keys, and the press asked for nothing.)
#[test]
fn a_name_pressed_again_brings_the_keyboard_that_was_put_away() {
    for (tall, size) in [(false, (2400, 985)), (true, (1080, 2400))] {
        let mut t = Table::bare(Form::Phone { tall }, size, 2.625);
        t.duels(|d, app| shortcut::stand_at(app, d, "declare"));
        t.window.hands.lay_out();
        t.still();
        t.tap("duel:shortcut:name");
        t.window.typed(" and");
        t.still();
        let hands = &mut t.window.hands;
        assert_eq!(hands.shell.field(&hands.app), Some("Gate and"), "{size:?}");
        assert!(hands.shell.let_go_of_field(&mut hands.app), "{size:?}: the field is let go of");
        hands.lay_out();
        t.still();
        let hands = &t.window.hands;
        assert_eq!(hands.shell.field(&hands.app), None, "{size:?}: and does not take the keys back by itself");
        t.tap("duel:shortcut:name");
        let hands = &t.window.hands;
        assert_eq!(
            hands.shell.field(&hands.app),
            Some("Gate and"),
            "{size:?}: a press gives it the keys, and what was typed is there"
        );
    }
}

/// A table for two on a phone lying down has its rows over the card's column, and a question stands in that column: with the rows there
/// too its cards to choose from were under the edge.
#[test]
fn the_cards_a_question_asks_for_are_in_sight_on_a_phone_lying_down() {
    for size in [(2220, 1080), (2400, 1080)] {
        let mut t = Table::bare(Form::Phone { tall: false }, size, 3.0);
        t.duels(|d, app| shortcut::stand_at(app, d, "pick2"));
        (0..3).for_each(|_| t.window.settled());
        let pick = |name: &str| name.starts_with("duel:shortcut:pick:");
        let picks: Vec<_> =
            t.window.hands.page.presses().into_iter().filter(|(p, _)| pick(&p.name)).map(|(_, r)| r).collect();
        assert!(picks.iter().any(|r| r[3] - r[1] >= 60.0), "{size:?}: {picks:?}");
    }
}

/// The log put away is not drawn beside a question that has made the columns stand, on a phone wide enough for both.
#[test]
fn a_log_put_away_stays_away_while_a_question_stands_beside_the_table() {
    for shown in [true, false] {
        let mut t = Table::bare(Form::Phone { tall: false }, (2400, 1080), 2.625);
        t.window.hands.app.update_settings(|s| s.duel.log_shown = shown);
        t.window.hands.lay_out();
        t.duels(|d, app| shortcut::stand_at(app, d, "pick2"));
        t.window.hands.lay_out();
        assert!(t.duel().layout.borrow().as_ref().expect("a table").log.is_some(), "it has room for a log");
        assert_eq!(!t.window.hands.page.targets("scroll:duel:log").is_empty(), shown);
    }
}

/// Each question begins at its top, however far the one before it was scrolled.
#[test]
fn the_next_question_begins_at_its_top() {
    let mut t = Table::bare(Form::Phone { tall: false }, (1920, 1080), 3.0);
    t.window.hands.app.font_scale = 2.0;
    t.window.hands.lay_out();
    t.duels(|d, app| shortcut::stand_at(app, d, "pick2"));
    t.window.hands.lay_out();
    let place = |t: &Table| t.window.hands.page.targets(PLACE).into_iter().map(|(name, _)| name).next();
    let was = place(&t).expect("a place that scrolls");
    drawn_up(&mut t);
    assert!(t.window.hands.app.scrolled(&was) > 0, "it was scrolled");
    t.duels(|d, app| d.confirm_choice(app));
    t.window.hands.lay_out();
    let now = place(&t).expect("the next question");
    assert!(now != was && t.window.hands.app.scrolled(&now) == 0, "{was}, {now}");
}

#[test]
fn nothing_asks_for_a_frame_while_it_waits_for_an_answer() {
    for shot in ["which", "pick2", "place", "target", "order", "declare"] {
        let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
        t.duels(|d, app| shortcut::stand_at(app, d, shot));
        t.still();
        t.still();
        let hands = &t.window.hands;
        assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None, "{shot}");
    }
}

#[test]
fn leaving_the_page_keeps_the_question_and_its_keys_are_the_pages() {
    let mut t = called(true, "call");
    pick(&mut t, &[uid::VELL_HAND]);
    t.window.go(PageId::Decks);
    t.window.key("enter");
    t.window.go(PageId::Duel);
    t.window.hands.lay_out();
    assert_eq!(picked(&t), [uid::VELL_HAND], "Enter on another page is not its answer");
    assert!(t.duel().choosing().is_some());
    t.window.hands.app.with(|d: &mut Duels, app| {
        assert!(d.choice_key(app, DeskAction::ShortcutConfirm));
    });
}

#[test]
fn an_effect_whose_source_changed_since_is_not_used_and_that_is_said() {
    let mut t = from_the_folder(|t| {
        std::fs::write(folder(t).join(fx_library::js(fx_samples::GATE)), "// written again").expect("written");
    });
    let said = t.note();
    assert!(said.contains("Gatekeeper Gate changed since it was compiled"), "{said}");
    assert!(!t.duels(|d, app| d.use_shortcut(app, uid::GATE, None)));
    assert!(t.duels(|d, app| d.use_shortcut(app, uid::HERALD, None)));
}

#[test]
fn the_default_and_the_right_click_are_unchanged() {
    let mut t = desk(false);
    let state = t.state();
    for uid in state.cards.uids().to_vec() {
        t.window.hands.app.with(|d: &mut Duels, app| {
            let (seat, pool) = (d.seat_for(uid), d.pool(app));
            let plain = verbs::offered(&state, seat, uid, &pool, None);
            let mut written = verbs::offered(&state, seat, uid, &pool, d.offers(app, uid).as_deref());
            assert_eq!(plain.first(), written.first(), "{uid}: the default stays first");
            written.retain(|v| *v != DuelVerb::Shortcut);
            assert_eq!(plain, written, "{uid}: nothing else moves");
        });
    }
    let at = t.card(uid::HERALD);
    t.click_at(at, Button::Secondary);
    assert!(t.duel().choosing().is_none(), "a right-click does what it did");
}

#[test]
fn a_networked_table_refuses_the_verb_in_words() {
    let mut t = desk(false);
    t.window.hands.app.with(|d: &mut Duels, _| d.net.role = Some(Net::Host));
    let was = t.entries();
    t.window.hands.app.with(|d: &mut Duels, app| assert!(!d.use_shortcut(app, uid::HERALD, None)));
    t.window.settled();
    assert_eq!(t.note(), NO_SHORTCUTS);
    assert!(t.duel().choosing().is_none() && t.entries() == was);
}

#[test]
fn the_line_opens_the_window_for_what_it_leaves_out() {
    // In the log's box and in the Spotlight, whose Enter is not heard twice: the window it opens still asks.
    let lines: [fn(&mut Table); 2] = [|t| t.line("/u m1 call pick=gy1"), |t| t.spot_line("u m1 call pick=gy1")];
    for line in lines {
        let mut t = desk(true);
        let was = t.entries();
        line(&mut t);
        let Decision::Zone { card, .. } = asked(&t) else {
            panic!("the pick was given: the zone is asked, {}", t.note())
        };
        assert_eq!((card, t.entries() == was), (Some(uid::VELL_GY), true));
        assert!(t.duel_writing().is_none(), "the window that asks has the keys, not the box the line was typed in");
        // What the line said is no answer of the window's to take back: with none given in it, Esc lets the use go.
        t.key("escape");
        assert!(t.duel().choosing().is_none() && !stands(&t, "duel:shortcut") && t.entries() == was);
    }
}
