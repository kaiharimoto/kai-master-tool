//! Every key of the duel's table does on the page what its line of the help says, and a key puts away one layer at a time.

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::table::{MOMENT, Table, onto, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::Zone;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::input::desk_shortcuts::{ALL, DeskAction, DeskScope};
use neue_core::layout::duel_focus::FocusSlot;
use neue_pages::desk::{Button, Input};

/// A table with a card of the near hand under the pointer, one of its monsters in the middle, and one of theirs across.
struct Laid {
    t: Table,
    /// The hand's card the pointer is over.
    held: i32,
    /// The monster in the middle.
    stands: i32,
}

fn laid() -> Laid {
    let mut t = Table::desk();
    let (held, stands, theirs) = (t.held(0, true, 0), t.held(0, true, 1), t.held(1, true, 0));
    t.put(stands, zone(0, ZoneKind::Monster, 2));
    t.put(theirs, zone(1, ZoneKind::Monster, 2));
    t.window.point(t.card(held));
    t.still();
    assert_eq!(t.duel().hovered, Some(held));
    Laid { t, held, stands }
}

/// The key of a row of the table, pressed.
fn press(t: &mut Table, action: DeskAction) {
    let row = ALL.iter().find(|r| r.scope == DeskScope::Duel && r.action == action).expect("a row");
    let c = &row.chord;
    t.window.hands.dispatch(Input::Key(c.key, c.ctrl, c.shift, c.alt));
    t.still();
}

/// Whether the action did what its line says, on a table laid for it. Every line of the table is here.
#[allow(clippy::too_many_lines)] // One arm a line of the help.
fn does_it(action: DeskAction) -> bool {
    let Laid { mut t, held, stands } = laid();
    let had = t.entries();
    let on_field = |t: &mut Table| {
        t.window.point(t.card(stands));
        t.still();
    };
    match action {
        DeskAction::DuelNew => {
            press(&mut t, action);
            t.window.says("Shuffle and draw")
        }
        DeskAction::Undo => {
            press(&mut t, action);
            t.hand(1).len() == 5
        }
        DeskAction::Redo => {
            t.key("ctrl z");
            press(&mut t, action);
            t.hand(1).len() == 4
        }
        DeskAction::DuelDraw => {
            press(&mut t, action);
            t.hand(0).len() == 5
        }
        DeskAction::DuelShuffle => {
            let was = t.pile(0, PileKind::Deck);
            press(&mut t, action);
            let now = t.pile(0, PileKind::Deck);
            now != was && now.iter().collect::<BTreeSet<_>>() == was.iter().collect()
        }
        DeskAction::DuelNextPhase => {
            press(&mut t, action);
            t.state().phase == DuelPhase::Standby
        }
        DeskAction::DuelEndTurn => {
            press(&mut t, action);
            (t.state().turn, t.state().active, t.bottom()) == (2, 1, 0)
        }
        DeskAction::DuelLp => {
            press(&mut t, action);
            let open = t.duel().lp_pad == Some(0) && t.duel_writing().is_some();
            t.window.typed("-1000");
            t.key("enter");
            open && t.state().seats[0].lp == 7000 && t.duel().lp_pad.is_none()
        }
        DeskAction::DuelThink => {
            press(&mut t, action);
            let on = t.state().thinking.0.contains(&0);
            press(&mut t, action);
            on && !t.state().thinking.0.contains(&0)
        }
        DeskAction::DuelChat => {
            press(&mut t, action);
            t.window.typed("good luck");
            t.key("enter");
            t.window.mentions("good luck") && t.entries() == had + 1
        }
        // With no assistant at this table Y is No response, and Shift Y nothing. What they are where one sits is a test of its
        // own, over a model.
        DeskAction::DuelAiAnswer | DeskAction::DuelPass => {
            t.window.hands.app.update_settings(|s| s.ai.enabled = false);
            press(&mut t, action);
            let nothing = t.note().contains("no chain stands");
            t.played("activate m3");
            press(&mut t, action);
            nothing && t.window.mentions("Robin passes") && t.state().chain.len() == 1
        }
        DeskAction::DuelAiCatchUp => {
            t.window.hands.app.update_settings(|s| s.ai.enabled = false);
            press(&mut t, action);
            t.entries() == had
        }
        DeskAction::DuelSides => {
            press(&mut t, action);
            !t.window.hands.app.settings().duel.two_sided && !t.window.says("Sam")
        }
        DeskAction::DuelSwap => {
            press(&mut t, action);
            t.bottom() == 1 && t.window.says("Seat: Sam")
        }
        DeskAction::DuelFacing => {
            press(&mut t, action);
            t.window.hands.app.settings().duel.facing
        }
        DeskAction::DuelResolve | DeskAction::DuelResolveAll => {
            t.played("activate m3");
            t.played("activate m3");
            let two = t.state().chain.len() == 2;
            press(&mut t, action);
            two && t.state().chain.len() == usize::from(action == DeskAction::DuelResolve)
        }
        DeskAction::DuelSelect => {
            t.walk_to(stands);
            press(&mut t, action);
            t.duel().selection == [stands]
        }
        DeskAction::DuelOrderEarlier | DeskAction::DuelOrderLater => {
            let later = action == DeskAction::DuelOrderLater;
            t.duels(|d, _| d.selection = vec![held, stands]);
            t.window.point(t.card(held));
            t.key("k");
            let order = |t: &Table| t.duel().ordering.clone().expect("open").order;
            let was = order(&t);
            if !later {
                t.key("right");
            }
            press(&mut t, action);
            was == [held, stands] && order(&t) == [stands, held]
        }
        DeskAction::DuelDefault | DeskAction::DuelSummon | DeskAction::DuelSpecial => {
            press(&mut t, action);
            let how = if action == DeskAction::DuelSpecial { "\"how\":\"special\"" } else { "\"how\":\"normal\"" };
            t.stands(0, held) && t.log().rsplit("\"t\":\"move\"").next().is_some_and(|last| last.contains(how))
        }
        DeskAction::DuelActivate => {
            on_field(&mut t);
            press(&mut t, action);
            t.state().chain.last().is_some_and(|link| link.uid == Some(stands))
        }
        DeskAction::DuelSet => {
            press(&mut t, action);
            t.stands(0, held) && !t.state().card(held).expect("a card").face_up()
        }
        DeskAction::DuelPosition | DeskAction::DuelFlip => {
            on_field(&mut t);
            let was = t.state().card(stands).expect("a card").pos;
            press(&mut t, action);
            let now = t.state().card(stands).expect("a card").clone();
            now.pos != was && now.face_up() == (action == DeskAction::DuelPosition)
        }
        DeskAction::DuelGrave => {
            press(&mut t, action);
            t.pile(0, PileKind::Gy) == [held]
        }
        DeskAction::DuelBanish | DeskAction::DuelBanishDown => {
            press(&mut t, action);
            let up = t.state().card(held).expect("a card").face_up();
            t.pile(0, PileKind::Banished) == [held] && up == (action == DeskAction::DuelBanish)
        }
        DeskAction::DuelHand => {
            on_field(&mut t);
            press(&mut t, action);
            t.hand(0).contains(&stands)
        }
        DeskAction::DuelDeckTop => {
            press(&mut t, action);
            t.pile(0, PileKind::Deck).first() == Some(&held)
        }
        DeskAction::DuelDeckBottom => {
            press(&mut t, action);
            t.pile(0, PileKind::Deck).last() == Some(&held)
        }
        DeskAction::DuelDeckShuffle => {
            press(&mut t, action);
            t.pile(0, PileKind::Deck).contains(&held) && t.window.mentions("huffle")
        }
        DeskAction::DuelExtra => {
            t.click_at(t.at_pile(0, PileKind::Extra), Button::Primary);
            let link = t.pile(0, PileKind::Extra)[0];
            t.put(link, zone(0, ZoneKind::Monster, 0));
            t.key("escape");
            t.window.point(t.card(link));
            press(&mut t, action);
            t.pile(0, PileKind::Extra).contains(&link)
        }
        DeskAction::DuelAttach => {
            press(&mut t, action);
            t.click_at(t.card(stands), Button::Primary);
            t.state().card(stands).expect("a card").under.as_slice() == [held]
        }
        DeskAction::DuelReveal => {
            press(&mut t, action);
            t.window.mentions(&format!("reveals {}", t.name(held))) || t.window.mentions("Reveal")
        }
        DeskAction::DuelCounterUp | DeskAction::DuelCounterDown => {
            on_field(&mut t);
            let counters =
                |t: &Table| t.state().card(stands).expect("a card").counters.0.iter().map(|(_, n)| *n).sum::<i32>();
            t.key("c");
            t.key("c");
            let two = counters(&t) == 2;
            press(&mut t, action);
            two && counters(&t) == if action == DeskAction::DuelCounterUp { 3 } else { 1 }
        }
        DeskAction::DuelTarget => {
            on_field(&mut t);
            press(&mut t, action);
            let aimed = t.state().arrows.iter().any(|a| a.to.contains(&stands));
            press(&mut t, action);
            aimed && !t.state().arrows.iter().any(|a| a.to.contains(&stands))
        }
        DeskAction::DuelAttack => {
            on_field(&mut t);
            press(&mut t, action);
            t.duel().attacking == Some(stands) || t.note().contains("Battle")
        }
        // A number after a card is placed moves that placement, and the log keeps one entry of it.
        DeskAction::DuelZone1
        | DeskAction::DuelZone2
        | DeskAction::DuelZone3
        | DeskAction::DuelZone4
        | DeskAction::DuelZone5
        | DeskAction::DuelZoneS1
        | DeskAction::DuelZoneS2
        | DeskAction::DuelZoneS3
        | DeskAction::DuelZoneS4
        | DeskAction::DuelZoneS5
        | DeskAction::DuelZoneEmzLeft
        | DeskAction::DuelZoneEmzRight
        | DeskAction::DuelZoneField => {
            t.key("s");
            let zones = [
                (DeskAction::DuelZone1, ZoneKind::Monster, 0),
                (DeskAction::DuelZone2, ZoneKind::Monster, 1),
                (DeskAction::DuelZone3, ZoneKind::Monster, 2),
                (DeskAction::DuelZone4, ZoneKind::Monster, 3),
                (DeskAction::DuelZone5, ZoneKind::Monster, 4),
                (DeskAction::DuelZoneS1, ZoneKind::Spell, 0),
                (DeskAction::DuelZoneS2, ZoneKind::Spell, 1),
                (DeskAction::DuelZoneS3, ZoneKind::Spell, 2),
                (DeskAction::DuelZoneS4, ZoneKind::Spell, 3),
                (DeskAction::DuelZoneS5, ZoneKind::Spell, 4),
                (DeskAction::DuelZoneEmzLeft, ZoneKind::Emz, 0),
                (DeskAction::DuelZoneEmzRight, ZoneKind::Emz, 1),
                (DeskAction::DuelZoneField, ZoneKind::Field, 0),
            ];
            let (_, kind, index) = zones.into_iter().find(|z| z.0 == action).expect("a zone's number");
            let placed = t.stands(0, held);
            press(&mut t, action);
            // The middle one is taken, and is refused with the card left where it was.
            if action == DeskAction::DuelZone3 {
                return placed && t.stands(0, held) && !t.note().is_empty();
            }
            // The Field Zone takes no monster: it says so, and the card stays where it was.
            if action == DeskAction::DuelZoneField {
                return placed && t.stands(0, held) && t.note() == "A monster can't go in the Field Zone";
            }
            placed && t.zone(0, kind, index) == Some(held) && t.entries() == had + 1
        }
        DeskAction::DuelFocusUp
        | DeskAction::DuelFocusDown
        | DeskAction::DuelFocusLeft
        | DeskAction::DuelFocusRight
        | DeskAction::DuelFocusRowStart
        | DeskAction::DuelFocusRowEnd => {
            // From the monster in the middle, each goes its own way.
            t.walk_to(stands);
            let was = t.duel().focus();
            let of = |t: &Table| t.spot_of_focus();
            let (x, y) = of(&t);
            press(&mut t, action);
            let (x2, y2) = of(&t);
            let went = match action {
                DeskAction::DuelFocusUp => y2 < y,
                DeskAction::DuelFocusDown => y2 > y,
                DeskAction::DuelFocusLeft | DeskAction::DuelFocusRowStart => x2 < x,
                _ => x2 > x,
            };
            t.duel().focus() != was && went
        }
        DeskAction::DuelFocusAct => {
            t.walk_to(stands);
            press(&mut t, action);
            t.duel().verbs_shown() && t.duel().verb_cursor == Some(0) && t.duel().inspected == Some(stands)
        }
        DeskAction::DuelPick => {
            t.walk_to(held);
            press(&mut t, action);
            let up = t.duel().picked == Some(held);
            let empty = FocusSlot::Zone(Zone { seat: 0, kind: ZoneKind::Monster, index: 1 });
            t.walk(|t| t.duel().focus() == Some(empty), "an empty zone");
            t.key("enter");
            up && t.zone(0, ZoneKind::Monster, 1) == Some(held)
        }
        DeskAction::DuelCoordinates => {
            press(&mut t, action);
            t.window.says("m1") && t.window.says("gy")
        }
        DeskAction::DuelRoll => {
            let mut header = common::table::header(&t.window);
            header.opening_roll = true;
            t.duels(|d, app| d.start(app, &header));
            press(&mut t, action);
            t.state().opening.as_ref().is_some_and(|o| o.dice.first().is_some_and(|d| d.len() == 2))
        }
        DeskAction::DuelStow => {
            for coin in [false, true] {
                t.duels(|d, app| d.throw_chance(app, 0, coin, None));
            }
            press(&mut t, action);
            t.state().chance.is_empty() && t.entries() == had + 3
        }
        DeskAction::DuelCommand => {
            press(&mut t, action);
            t.duel().spot.open.is_some()
        }
        DeskAction::DuelShortcut => {
            t.duels(|d, app| common::shortcut::dealt(app, d, false));
            t.walk_to(neue_core::duel::effects::fx_samples::uid::HERALD);
            press(&mut t, action);
            t.duel().choosing().is_some_and(|c| c.which)
        }
        DeskAction::DuelSolve => {
            press(&mut t, action);
            t.window.says("Solve this turn")
        }
        // A scene has no microphone, and says so.
        DeskAction::DuelVoice => {
            press(&mut t, action);
            t.note() == "No microphone could be found"
        }
        _ => false,
    }
}

#[test]
fn every_key_of_the_table_does_what_its_line_says() {
    let actions: Vec<DeskAction> =
        ALL.iter().filter(|r| r.scope == DeskScope::Duel).map(|r| r.action).collect::<Vec<_>>();
    assert!(actions.len() > 60, "the whole table: {}", actions.len());
    let mut seen = Vec::new();
    let mut wrong = Vec::new();
    for action in actions {
        if seen.contains(&action) {
            continue;
        }
        seen.push(action);
        if !does_it(action) {
            wrong.push(format!("{action:?}"));
        }
    }
    assert!(wrong.is_empty(), "these did not do what they say: {wrong:?}");
}

#[test]
fn the_keys_panel_says_only_what_its_keys_do() {
    let mut t = Table::desk();
    let said = t.window.said();
    let at = said.iter().position(|w| w == "Walk the table").expect("the panel's first line");
    let panel: Vec<&str> = said[at + 1..].iter().map(String::as_str).take(30).collect();
    // A Mac writes a chord in its own glyphs.
    let on = |elsewhere: &'static str, mac: &'static str| if cfg!(target_os = "macos") { mac } else { elsewhere };
    for (key, does) in [
        ("Space", "Default"),
        ("S", "Summon"),
        ("E", "Set"),
        ("A", "Activate"),
        ("G", "To GY"),
        ("B", "Banish"),
        ("H", "To hand"),
        ("D", "Draw"),
        ("N", "Next phase"),
        (on("Shift N", "\u{21e7}N"), "End turn"),
        ("/", "Command"),
        (on("Ctrl Z", "\u{2318}Z"), "Undo"),
        (on("Enter", "\u{21a9}"), "Act on the focus"),
        (on("Shift Enter", "\u{21e7}\u{21a9}"), "Pick up"),
        ("I", "Coordinates"),
    ] {
        assert!(panel.windows(2).any(|p| p == [key, does]), "{key} {does} in {panel:?}");
    }
    t.click("duel:keys");
    assert!(!t.window.says("Walk the table") && t.window.says("Show"));
    assert!(!t.window.hands.app.settings().duel.keys_shown, "and it stays folded");
}

/// Over a replay the panel names the replay's keys, and each does what it says (B1698).
#[test]
fn over_a_replay_the_keys_panel_is_the_replays() {
    let mut t = Table::desk();
    for line in ["d", "m1", "s h1 m3", "end"] {
        t.duels(|d, app| d.run_line(app, line));
    }
    t.duels(|d, app| assert!(d.save_replay(app, "") && d.open_replay(&format!("r{MOMENT}"), Some(0))));
    let at = |t: &Table| t.duel().replay.as_ref().map(|r| (r.at, r.record.entries.len()));
    let all = at(&t).expect("a replay").1;
    let said = t.window.said();
    // From the far side of where each goes.
    for (does, key, from) in [
        ("Step back", "left", all - 1),
        ("Step on", "right", 1),
        ("Phase back", "shift left", all - 1),
        ("Phase on", "shift right", 1),
        ("Turn back", "ctrl left", all - 1),
        ("Turn on", "ctrl right", 1),
        ("The start", "home", all - 1),
        ("The end", "end", 1),
    ] {
        assert!(said.iter().any(|w| w == does), "{does}: {said:?}");
        t.duels(|d, _| d.seek(from));
        t.key(key);
        let now = at(&t).expect("a replay").0;
        assert!(if from == 1 { now > from } else { now < from }, "{does}: {now}");
    }
    assert!(["Play or pause", "Solve the turn"].iter().all(|does| said.iter().any(|w| w == does)));
    assert!(!said.iter().any(|w| ["Summon", "To GY", "Walk the table"].contains(&w.as_str())));
    t.key("end");
    t.key("delete");
    assert!(at(&t).expect("a replay").1 < all && said.iter().any(|w| w == "Cut the step"));
    t.key("enter");
    assert!(at(&t).is_none() && said.iter().any(|w| w == "What if"));
    assert!(t.window.says("Summon"), "played on, the keys are the duel's again");
}

#[test]
fn esc_puts_one_layer_away_at_a_time() {
    let Laid { mut t, held, stands } = laid();
    t.click_at(t.at_pile(0, PileKind::Deck), Button::Primary);
    t.click_at(t.card(held), Button::Primary);
    // A press off the pile's ground put the pile away, so it is opened again under the verbs.
    t.duels(|d, _| d.open_pile(0, PileKind::Deck));
    t.key("l");
    assert!(t.duel().lp_pad.is_some());
    t.window.typed("55");
    let layers = |t: &Table| {
        let d = t.duel();
        (t.duel_writing().is_some(), d.lp_pad.is_some(), d.strip.is_some(), d.verbs_shown(), d.selection.len())
    };
    assert_eq!(layers(&t), (true, true, true, true, 1));
    t.key("escape");
    assert_eq!(layers(&t), (false, true, true, true, 1), "the field first");
    t.key("escape");
    assert_eq!(layers(&t), (false, false, true, true, 1), "then its pad");
    t.key("escape");
    assert_eq!(layers(&t), (false, false, false, true, 1), "the pile");
    assert!(
        t.window.says("Shuffle Deck") || t.window.mentions("Shuffle"),
        "a Deck looked through is offered a shuffle"
    );
    t.key("escape");
    assert_eq!(layers(&t), (false, false, false, false, 1), "the verbs");
    t.key("escape");
    assert_eq!(layers(&t), (false, false, false, false, 0), "the card let go");
    assert_eq!(t.window.hands.shell.page(), neue_pages::shell::PageId::Duel);
    let _ = stands;
}

#[test]
fn a_typed_field_keeps_the_letters_that_are_keys() {
    let Laid { mut t, .. } = laid();
    let had = t.entries();
    t.key("ctrl enter");
    for letter in ["d", "n", "s", "g"] {
        t.window.key(letter);
        t.window.typed(letter);
    }
    assert_eq!(t.duel_writing().as_deref(), Some("dnsg"));
    assert_eq!(t.entries(), had, "nothing was drawn, stepped, summoned or sent");
    t.key("enter");
    assert!(t.window.mentions("dnsg"));
}

#[test]
fn a_letter_that_is_no_key_begins_a_line() {
    let Laid { mut t, .. } = laid();
    let taken: BTreeSet<&str> = ALL
        .iter()
        .filter(|r| matches!(r.scope, DeskScope::Duel | DeskScope::Anywhere))
        .filter(|r| !(r.chord.ctrl || r.chord.shift || r.chord.alt))
        .map(|r| r.chord.key)
        .collect();
    let free = ('a'..='z').map(String::from).find(|l| !taken.contains(l.as_str())).expect("a letter that is no key");
    let had = t.entries();
    t.key(&free);
    assert_eq!(t.duel_writing().as_deref(), Some(free.as_str()), "in the command line's box");
    assert_eq!(t.entries(), had);
}

#[test]
fn a_card_in_a_hand_folded_or_let_go_gives_the_keys_nothing_to_act_on() {
    let Laid { mut t, held, .. } = laid();
    t.put(held, onto(0, PileKind::Gy));
    t.window.hands.dispatch(Input::Left);
    t.duels(|d, _| {
        d.clear_selection();
        d.inspected = None;
    });
    let had = t.entries();
    for key in ["s", "e", "g", "b", "h", "p", "f", "t"] {
        t.key(key);
    }
    assert_eq!(t.entries(), had, "no card, no move");
}
