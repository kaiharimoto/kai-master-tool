//! A deck's combos pressed as a window presses them: a turn recorded, lines picked in the log kept, a combo played out against
//! another shuffle, stopped, or refused, and the file they are kept in, which one this version cannot read is never written
//! over.

use neue_pages_common as common;

use std::path::PathBuf;

use common::shortcut;
use common::table::{MOMENT, NAMES, Table, header, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::DuelAction;
use neue_core::duel::ai::combos::{Combo, ComboBook};
use neue_core::duel::effects::fx_samples::uid;
use neue_core::duel::log::DuelHeader;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::builder::Form;
use serde_json::{Value, json};

/// The deck the near seat plays, as the library knows it; what no file is named by is left out of its file's name.
const DECK: &str = "deck-1";
const FIELD: &str = "duel:combo:name";
const RECORD: &str = "duel:combo:record";
const RUN: &str = "duel:combo:run:0";
/// How far apart a combo's steps are when nobody has chosen a pace, in milliseconds.
const PACE: i64 = 250;

fn file(t: &Table, deck: &str) -> PathBuf {
    t.window.dir.path().join("data/duel/combos").join(format!("{deck}.json"))
}

fn kept(t: &Table) -> Value {
    let text = std::fs::read_to_string(file(t, DECK)).expect("the combos are kept");
    serde_json::from_str(&text).expect("JSON")
}

fn of_the_deck(t: &Table, seed: i64) -> DuelHeader {
    let mut header = header(&t.window);
    header.seats[0].deck_id = Some(DECK.into());
    DuelHeader { id: format!("made-up-{seed}"), seed, ..header }
}

/// A duel whose near seat plays a deck of the library's.
fn dealt(form: Form, size: (i32, i32), density: f32) -> Table {
    let mut t = Table::bare(form, size, density);
    let header = of_the_deck(&t, 41);
    t.duels(|d, app| d.start(app, &header));
    t
}

/// Tall enough for the whole dialog with Ai's rows in it: that it is scrolled where it is not is a test of its own.
fn desk() -> Table {
    dealt(Form::Desk, (1920, 1600), 1.0)
}

/// The dialog opened from the log's head: beside the table, in a phone's drawer, or behind the card's rail lying down.
fn open(t: &mut Table) {
    for way in ["duel:tab:1", "duel:bar:log"] {
        if !t.window.has("duel:combos") && t.window.has(way) {
            t.click(way);
        }
    }
    if t.window.has("duel:combos") {
        t.click("duel:combos");
    } else {
        // A log in a tab too low for its own head: they are under Table there.
        t.click("duel:bar:table");
        let row = "Ai and combos\u{2026}";
        let menu = t.window.hands.app.menu.as_ref().expect("a menu");
        let at = menu.rows.iter().find(|r| r.entry.label == row).expect("its row");
        let name = format!("menu:{}:{}", menu.name, at.key);
        t.reach(&name);
        t.choose(row);
    }
    assert!(t.window.says("Ai and combos"), "the dialog is open: {:?}", t.window.set());
}

/// The same from the Table menu, whose row is named for Ai too while Ai is on.
fn open_from_the_menu(t: &mut Table, row: &str) {
    t.click("duel:bar:table");
    t.choose(row);
    assert!(t.window.says("Turns"), "the dialog is open: {:?}", t.window.set());
}

/// The words of a row that stand under the combo's name.
fn about(t: &Table, start: &str) -> String {
    t.window
        .said()
        .into_iter()
        .find(|words| words.starts_with(start))
        .unwrap_or_else(|| panic!("no words begin {start:?}"))
}

/// A book of one combo of these steps, needing nothing, kept with the deck.
fn keep(t: &Table, needs: &[&str], steps: &[&str]) {
    let owned = |words: &[&str]| words.iter().map(ToString::to_string).collect::<Vec<_>>();
    let combo = Combo {
        id: "c1".into(),
        name: "Opening line".into(),
        deck_id: Some(DECK.into()),
        needs: owned(needs),
        steps: owned(steps),
        notes: String::new(),
        created: 1,
    };
    let at = file(t, DECK);
    std::fs::create_dir_all(at.parent().expect("a folder")).expect("a folder");
    std::fs::write(at, ComboBook { combos: vec![combo], ..ComboBook::default() }.encode()).expect("written");
}

/// The combo run from the dialog.
fn run(t: &mut Table) {
    open(t);
    t.click(RUN);
    assert!(!t.window.says("Turns"), "the dialog is gone, and the table is seen");
}

fn asks(t: &Table) -> Option<i64> {
    t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock)
}

#[test]
fn a_turn_recorded_is_kept_by_the_cards_names_and_plays_again_against_another_shuffle() {
    let mut t = desk();
    let (monster, trap) = (t.held(0, true, 0), t.held(0, false, 0));
    let names = [t.name(monster), t.name(trap)];
    t.played("main1");
    t.put(monster, zone(0, ZoneKind::Monster, 2));
    t.played(&format!("set {} s4", names[1].to_lowercase()));
    open(&mut t);
    assert!(
        t.window.says(
            "None kept for this deck yet. Play a line, then record it here — it plays again against any shuffle."
        )
    );
    t.click(FIELD);
    t.window.hands.chooses("a combo's name");
    (0..2).for_each(|_| t.window.key("backspace"));
    t.window.typed("Going first");
    t.click(RECORD);
    assert_eq!(t.note(), "Kept “Going first”: 2 steps");
    let line = kept(&t);
    let steps: Vec<&str> =
        line["combos"][0]["steps"].as_array().expect("steps").iter().filter_map(Value::as_str).collect();
    assert_eq!(steps.len(), 2, "the draw and the phases before the play are not the line's: {steps:?}");
    assert!(steps[0].contains(&names[0]) && steps[1].contains(&names[1]), "{steps:?}");
    let written = json!({"combos": [{"id": format!("c{MOMENT}"), "name": "Going first", "deckId": DECK, "needs": names,
        "steps": steps, "created": MOMENT}]});
    assert_eq!(line, written);
    assert_eq!(about(&t, "2 steps"), format!("2 steps · needs {}, {} · not in hand: {0}, {1}", names[0], names[1]));
    assert_eq!(t.window.why_not(RUN).as_deref(), Some(&*format!("Not in hand: {}, {}", names[0], names[1])));
    let words = t.window.hands.page.readings();
    assert!(words.iter().any(|r| r.value == "Its name"), "the field is empty again for the next line");

    // Another duel, whose hand holds the two among others and in other places.
    t.key("escape");
    let uids = |t: &Table| names.clone().map(|name| t.hand(0).into_iter().find(|u| t.name(*u) == name));
    let other = (1..500).find(|seed| {
        let header = of_the_deck(&t, *seed);
        t.duels(|d, app| d.start(app, &header));
        let found = uids(&t);
        found.iter().all(Option::is_some) && found != [Some(monster), Some(trap)]
    });
    assert!(other.is_some(), "a shuffle that deals both");
    let [there, set] = uids(&t).map(|uid| uid.expect("in hand"));
    t.played("main1");
    open(&mut t);
    assert_eq!(about(&t, "2 steps"), format!("2 steps · needs {}, {}", names[0], names[1]));
    let before = t.entries();
    t.click(RUN);
    assert_eq!(t.zone(0, ZoneKind::Monster, 2), Some(there), "the first step is made at once");
    assert_eq!(t.zone(0, ZoneKind::Spell, 3), None, "and the next after a while");
    t.pass(PACE - 50);
    assert_eq!(t.zone(0, ZoneKind::Spell, 3), None);
    t.pass(100);
    assert_eq!(t.zone(0, ZoneKind::Spell, 3), Some(set));
    assert_eq!(t.note(), "Going first: Played all 2 steps:");
    t.pass(9_000);
    assert_eq!(asks(&t), None, "and with the note gone nothing more is asked for");
    // Each step is one of its own to undo.
    t.key("ctrl z");
    assert_eq!((t.zone(0, ZoneKind::Spell, 3), t.zone(0, ZoneKind::Monster, 2)), (None, Some(there)));
    t.key("ctrl z");
    let game = t.duel().game.as_ref().expect("a duel");
    assert_eq!((t.zone(0, ZoneKind::Monster, 2), game.cursor), (None, before));
}

#[test]
fn a_line_with_no_name_is_called_by_its_number_and_nothing_played_is_nothing_kept() {
    let mut t = desk();
    open(&mut t);
    t.click(RECORD);
    assert_eq!(t.note(), "Nothing played this turn to record.");
    assert!(!file(&t, DECK).exists());
    t.key("escape");
    // The turn before, and the other seat's own moves, are not this turn's line.
    t.played("main1; s h1 m1; end");
    t.played("main1; end");
    t.played("main1; mill 1");
    open(&mut t);
    t.click(RECORD);
    assert_eq!(t.note(), "Kept “Line 1”: 1 step");
    t.window.settled();
    t.click(RECORD);
    assert_eq!(t.note(), "Kept “Line 2”: 1 step");
    let kept = kept(&t);
    let milled = t.name(t.pile(0, PileKind::Gy)[0]);
    assert_eq!(kept["combos"][0]["steps"], json!([format!("{milled} from deck to gy")]));
    assert_eq!(kept["combos"][1]["name"], "Line 2");
    // One let go is the one pressed, and the other stays.
    t.click("duel:combo:delete:0");
    assert_eq!(self::kept(&t)["combos"].as_array().map(Vec::len), Some(1));
    assert_eq!(self::kept(&t)["combos"][0]["name"], "Line 2");
    assert!(t.window.says("Line 2") && !t.window.says("Line 1"));
}

#[test]
fn lines_picked_in_the_log_are_kept_as_a_combo_of_the_deck_played() {
    let mut t = desk();
    t.played("main1");
    let first = i32::try_from(t.entries()).expect("few");
    t.played("draw");
    t.played("mill 2");
    t.played("lp -500");
    // From the first picked to the last, whichever was picked first.
    t.duels(|d, _| d.log_pick = vec![first + 2, first]);
    t.click("duel:log:combo");
    assert_eq!(t.note(), "Kept “Line from turn 1”: 3 steps, in Combos");
    let steps = kept(&t)["combos"][0]["steps"].clone();
    let steps: Vec<&str> = steps.as_array().expect("steps").iter().filter_map(Value::as_str).collect();
    assert_eq!(steps[0], "draw");
    assert!(steps[1..].iter().all(|step| step.ends_with(" from deck to gy")), "{steps:?}");
    assert_eq!(kept(&t)["combos"][0]["name"], "Line from turn 1");
    assert!(t.duel().log_pick.is_empty() && !t.window.has("duel:log:combo"));
}

#[test]
fn a_deck_that_is_not_kept_keeps_no_combos_and_says_so() {
    let mut t = Table::new(Form::Desk, (1920, 1600), 1.0);
    t.played("main1; draw");
    let last = i32::try_from(t.entries()).expect("few") - 1;
    t.duels(|d, _| d.log_pick = vec![last]);
    t.click("duel:log:combo");
    assert_eq!(t.note(), "Combos are kept with a library deck: start the duel with a saved deck.");
    assert_eq!(t.duel().log_pick, [last], "and the lines stay picked");
    open(&mut t);
    assert!(t.window.says("Combos are kept with a deck from the library: start a duel with a saved deck to keep one."));
    assert!(!t.window.has(RECORD) && !t.window.has(FIELD));
    assert!(!t.window.dir.path().join("data/duel/combos").exists());
}

#[test]
fn a_step_that_cannot_be_done_is_said_before_anything_moves() {
    let mut t = desk();
    let before = t.log();
    keep(&t, &[], &["draw", "summon Nobody at all to m1"]);
    run(&mut t);
    assert!(
        t.note().starts_with("Opening line: Nothing was played. Step 2 (“summon Nobody at all to m1”): "),
        "{}",
        t.note()
    );
    assert_eq!(t.log(), before);
    assert!(t.duel().playing.is_none());
    // Nor over a replay, which stands on the table instead.
    keep(&t, &[], &["draw"]);
    t.duels(|d, app| {
        d.save_replay(app, "Kept");
        let id = d.library.replays[0].id.clone();
        assert!(d.open_replay(&id, None));
    });
    run(&mut t);
    assert_eq!(t.note(), "Opening line: A replay is open on the table; close it first.");
    assert_eq!(t.log(), before);
}

/// Over an open replay the dialog's combos are the replay's deck's, and so is the turn recorded.
#[test]
fn a_turn_recorded_over_a_replay_is_the_replays_own() {
    let mut t = desk();
    t.played("main1; mill 1");
    t.duels(|d, app| d.save_replay(app, "Kept"));
    let milled = t.name(t.pile(0, PileKind::Gy)[0]);
    let mut other = of_the_deck(&t, 43);
    other.seats[0].deck_id = Some("deck-2".into());
    t.duels(|d, app| d.start(app, &other));
    t.played("main1; draw; draw; draw");
    t.duels(|d, _| {
        let id = d.library.replays[0].id.clone();
        assert!(d.open_replay(&id, None));
        d.seek(usize::MAX);
    });
    open(&mut t);
    t.click(RECORD);
    assert_eq!(t.note(), "Kept \u{201c}Line 1\u{201d}: 1 step");
    assert_eq!(kept(&t)["combos"][0]["steps"], json!([format!("{milled} from deck to gy")]));
    assert!(!file(&t, "deck-2").exists());
}

/// A Shortcut recorded in a combo is used again when it is played, its moves and their tags as they were the first time.
#[test]
fn a_combo_with_a_shortcut_in_it_is_played_again() {
    let mut t = Table::bare(Form::Desk, (1920, 1600), 1.0);
    t.duels(|d, app| {
        shortcut::dealt(app, d, true);
        let mut game = d.game.clone().expect("the samples' duel");
        game.header.seats[0].deck_id = Some(DECK.into());
        d.changed(game);
    });
    let made = |t: &Table, from: usize| -> Vec<(DuelAction, bool)> {
        let g = t.duel().game.clone().expect("a duel");
        g.entries[from..g.cursor].iter().map(|e| (e.action.clone(), e.fx.is_some())).collect()
    };
    let from = t.duel().game.as_ref().expect("a duel").cursor;
    t.duels(|d, app| {
        assert!(d.use_shortcut(app, uid::HERALD, Some("call")));
        shortcut::take(d, &[uid::VELL_HAND]);
        d.confirm_choice(app);
        assert!(d.choice_key(app, DeskAction::Shortcut4));
    });
    let first = made(&t, from);
    assert!(!first.is_empty() && first.iter().all(|(_, tagged)| *tagged), "{first:?}");
    t.window.hands.lay_out();
    open(&mut t);
    t.click(RECORD);
    assert_eq!(t.note(), "Kept \u{201c}Line 1\u{201d}: 1 step");
    t.key("escape");
    t.key("ctrl z");
    assert_eq!(made(&t, from), []);
    t.window.settled();
    run(&mut t);
    assert_eq!(t.note(), "Line 1: Played all 1 step:");
    assert_eq!(made(&t, from), first);
}

#[test]
fn escape_stops_a_combo_where_it_is() {
    let mut t = desk();
    keep(&t, &[], &["draw", "draw", "draw"]);
    let (hand, before) = (t.hand(0).len(), t.entries());
    run(&mut t);
    assert_eq!(t.hand(0).len(), hand + 1);
    assert!(t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock).is_some(), "the next is waited for");
    // Escape puts away what stands over the table first, then stops it, then lets the cards picked go.
    let picked = t.hand(0)[0];
    t.duels(|d, _| (d.selection, d.attaching) = (vec![picked], Some(picked)));
    t.key("escape");
    assert_eq!((t.duel().attaching, t.duel().playing.is_some()), (None, true));
    t.key("escape");
    assert_eq!(t.note(), "Opening line: Stopped by the person after 1 of 3 steps:");
    assert_eq!(t.duel().selection, [picked]);
    t.pass(2_000);
    assert_eq!((t.hand(0).len(), t.entries()), (hand + 1, before + 1));
    t.key("escape");
    assert!(t.duel().selection.is_empty());
}

#[test]
fn a_table_that_changed_under_a_combo_stops_it_and_says_what_was_done() {
    let mut t = desk();
    let monster = t.held(0, true, 0);
    let name = t.name(monster);
    keep(&t, &[&name], &["draw", &format!("summon {name} to m1"), "draw"]);
    run(&mut t);
    // The person puts the zone's own card there first.
    let other = t.held(0, true, 1);
    t.put(other, zone(0, ZoneKind::Monster, 0));
    let entries = t.entries();
    t.pass(PACE + 50);
    let note = t.note();
    let head = format!("Opening line: Played 1 of 3; “summon {name} to m1” no longer fits the table: ");
    assert!(note.starts_with(&head) && note.ends_with(". What was played:"), "{note}");
    assert_eq!(t.entries(), entries);
    t.pass(9_000);
    assert_eq!((t.entries(), asks(&t)), (entries, None), "with its note gone nothing is waited for");

    // A replay opened over the table, or another duel dealt: neither is the table the line was for.
    for replay in [true, false] {
        let mut t = desk();
        keep(&t, &[], &["draw", "draw"]);
        t.duels(|d, app| d.save_replay(app, "Kept"));
        run(&mut t);
        let next = of_the_deck(&t, 42);
        t.duels(|d, app| {
            if replay {
                let id = d.library.replays[0].id.clone();
                assert!(d.open_replay(&id, None));
            } else {
                d.start(app, &next);
            }
        });
        let shown = t.duel().shown().expect("a table").entries.len();
        t.pass(PACE + 50);
        assert_eq!(t.note(), "Opening line: Played 1 of 2; “draw” no longer fits the table: refused. What was played:");
        assert_eq!(t.duel().shown().expect("a table").entries.len(), shown);
    }
}

#[test]
fn a_combo_is_never_put_into_the_past_and_leaves_insert_here_for_the_person() {
    let mut t = desk();
    t.played("main1; draw; draw");
    keep(&t, &[], &["mill 1", "mill 1"]);
    let done = |t: &Table| t.duel().game.as_ref().expect("a duel").entries.clone();
    let (before, at) = (done(&t), i32::try_from(t.entries()).expect("few") - 1);
    t.duels(|d, _| d.insert_after = Some(at));
    run(&mut t);
    t.pass(PACE + 50);
    let after = done(&t);
    assert_eq!((&after[..before.len()], after.len()), (&before[..], before.len() + 2), "they went on at the end");
    assert_eq!(t.duel().insert_after, Some(at));
}

#[test]
fn combos_this_version_cannot_read_are_left_alone_and_said() {
    let mut t = desk();
    keep(&t, &[], &["draw"]);
    let newer = r#"{"combos": "kept another way", "version": 9}"#;
    std::fs::write(file(&t, DECK), newer).expect("written");
    let why =
        "This deck's combos cannot be read by this version. The file is left as it is, in duel/combos/deck-1.json.";
    t.played("main1; draw");
    let last = i32::try_from(t.entries()).expect("few") - 1;
    t.duels(|d, _| d.log_pick = vec![last]);
    t.click("duel:log:combo");
    assert_eq!(t.note(), why);
    assert_eq!(t.duel().log_pick, [last], "the lines stay picked");
    open(&mut t);
    assert!(t.window.says(why));
    assert!(!t.window.has(RECORD) && !t.window.has(RUN) && !t.window.mentions("None kept"));
    assert_eq!(std::fs::read_to_string(file(&t, DECK)).expect("there"), newer);
    // One that became so while the dialog stood open is not written over either.
    t.key("escape");
    keep(&t, &[], &["draw"]);
    open(&mut t);
    std::fs::write(file(&t, DECK), newer).expect("written");
    t.click("duel:combo:delete:0");
    assert_eq!(t.note(), why);
    t.click(FIELD);
    t.window.typed("Mine");
    t.click(RECORD);
    assert!(t.window.says("Mine"), "what was typed is not lost");
    assert_eq!(std::fs::read_to_string(file(&t, DECK)).expect("there"), newer);
}

#[test]
fn over_a_replay_with_no_duel_behind_it_the_builders_deck_shows_its_combos() {
    let mut t = Table::desk();
    t.window.hands.app.builder.deck_id = Some(DECK.into());
    keep(&t, &["Something"], &["draw"]);
    t.duels(|d, app| {
        d.save_replay(app, "Kept");
        let id = d.library.replays[0].id.clone();
        d.game = None;
        assert!(d.open_replay(&id, None));
    });
    open(&mut t);
    assert_eq!(about(&t, "1 step"), "1 step · needs Something");
    assert!(!t.window.has(RECORD));
    t.click(RUN);
    assert_eq!(
        (t.window.why_not(RUN), t.window.says("Turns")),
        (Some(String::new()), true),
        "off, and nothing is said of a hand there is not"
    );
}

#[test]
fn a_combo_is_played_by_the_seat_it_was_run_for() {
    let mut t = Table::bare(Form::Desk, (1920, 1600), 1.0);
    let mut header = of_the_deck(&t, 41);
    header.seats[1].deck_id = Some(DECK.into());
    t.duels(|d, app| {
        d.start(app, &header);
        d.act(app, &[DuelAction::EndTurn], Some(0));
        d.swap(app);
    });
    keep(&t, &[], &["draw", "draw"]);
    let hands = [t.hand(0), t.hand(1)];
    let had = t.entries();
    run(&mut t);
    t.pass(5000);
    assert_eq!((t.hand(0), t.hand(1).len()), (hands[0].clone(), hands[1].len() + 2), "{}", t.note());
    let duel = t.duel();
    let made = &duel.game.as_ref().expect("a duel").entries[had..];
    assert!(made.len() == 2 && made.iter().all(|e| e.seat == Some(1)), "{made:?}");
}

#[test]
fn the_table_draws_or_does_not_as_the_dialog_says() {
    let mut t = desk();
    open(&mut t);
    assert!(t.window.mentions("After End Turn the table draws one card for the next player"));
    t.click("duel:combo:draw:off");
    assert!(!t.window.hands.app.settings().duel.auto_draw);
    assert!(t.window.says("Each turn starts in the Draw Phase with nothing drawn: draw (D) and move on (N) yourself."));
    t.key("escape");
    let ends = |t: &mut Table, seat: i32| {
        assert!(t.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(seat))));
    };
    let deck = t.pile(1, PileKind::Deck).len();
    ends(&mut t, 0);
    assert_eq!((t.pile(1, PileKind::Deck).len(), t.state().phase), (deck, DuelPhase::Draw));
    open(&mut t);
    t.click("duel:combo:draw:on");
    t.key("escape");
    let deck = t.pile(0, PileKind::Deck).len();
    ends(&mut t, 1);
    assert_eq!(t.pile(0, PileKind::Deck).len(), deck - 1);
}

#[test]
fn what_is_ais_in_it_says_so_and_is_gone_with_ai() {
    let mut t = desk();
    keep(&t, &[], &["draw"]);
    t.window.hands.app.update_settings(|s| s.ai.enabled = true);
    let name = t.window.hands.app.settings().ai.name.clone();
    open_from_the_menu(&mut t, &format!("{name} and combos…"));
    assert!(t.window.says(&format!("{name} at the table")));
    // Ai itself plays the seat, or the search: only Ai asks whether it may move the person's cards, and leaves watches.
    assert!(t.window.says("May move your cards too") && t.window.says("Responds by itself"));
    t.click("duel:ai:watches:off");
    assert!(!t.window.hands.app.settings().duel.ai_triggers);
    assert!(t.window.says(&format!("{name} reads the table only when you cue it.")));
    t.click("duel:ai:yours:on");
    assert!(t.window.hands.app.settings().duel.ai_both_seats);
    t.click("duel:ai:player:1");
    assert!(!t.window.says("May move your cards too") && !t.window.says("Responds by itself"));
    assert_eq!(t.window.why_not("duel:combo:write:0").as_deref(), Some("No card of the deck is named in it"));
    t.key("escape");
    t.window.hands.app.update_settings(|s| s.ai.enabled = false);
    open_from_the_menu(&mut t, "Combos…");
    assert!(!t.window.mentions("not in this version") && !t.window.has("duel:combo:write:0"));
    assert!(t.window.has(RUN));
}

/// Kotlin's words for a step that names a seat's own: nobody else's name is in the file.
#[test]
fn on_every_screen_the_dialog_stands_whole_in_the_window_and_records() {
    for (form, size, density) in [
        (Form::Phone { tall: true }, (1080, 2400), 3.0),
        (Form::Phone { tall: false }, (2400, 1080), 3.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Desk, (1280, 720), 1.0),
    ] {
        let mut t = dealt(form, size, density);
        keep(&t, &["A card this hand has not"], &["draw", "draw"]);
        t.played("main1; mill 1");
        open(&mut t);
        for name in ["duel:combo:draw:on", "duel:combo:draw:off", RUN, "duel:combo:delete:0", FIELD, RECORD] {
            // Where the window is too low for it all, the rest is scrolled to.
            let [left, _, right, _] = t.reach(name);
            assert!(left >= 0.0 && right <= size.0 as f32, "{name} at {size:?}: {left} to {right}");
        }
        t.click(RECORD);
        assert_eq!(t.note(), "Kept “Line 2”: 1 step", "at {size:?}");
        assert_eq!(kept(&t)["combos"].as_array().map(Vec::len), Some(2));
        assert!(!NAMES.iter().any(|name| kept(&t).to_string().contains(name)));
    }
}

#[test]
fn a_combos_cards_are_asked_for_by_the_combo_and_the_dialog_gives_way() {
    let mut t = desk();
    let main = t.window.hands.app.builder.deck.main[0];
    let name = t.window.hands.app.builder.cards.by_id(main).expect("one").name.clone();
    keep(&t, &[&name], &["draw"]);
    let made = common::ai::Made::default();
    let run = made.clone();
    let app = &mut t.window.hands.app;
    app.builder.deck_id = Some(DECK.into());
    app.update_settings(|s| {
        s.ai.connections = vec![common::ai::connection("one")];
        s.ai.active = Some("one".into());
    });
    app.with(|ai: &mut neue_pages::ai::AiState, _| ai.runs_on(Box::new(run)));
    app.with(|_: &mut neue_pages::effects::Effects, _| ());
    common::mapper::until(&mut t.window, "the library", |w| {
        w.hands.app.held::<neue_pages::effects::Effects>().is_some_and(|e| e.loaded)
    });
    open(&mut t);
    t.click("duel:combo:write:0");
    t.window.settled();
    assert!(!t.window.hands.app.dialog_open());
    let begun = &made.0.borrow().begun;
    let words = begun.last().expect("begun").session.turns[0].text();
    let first = "Write the effects I asked for (the cards of the combo \u{201c}Opening line\u{201d}, from a combo)";
    assert!(words.starts_with(first) && words.contains(&format!("1. {name} (")), "{words}");
}

/// B1247: a phone has no Esc and no veil beside a dialog as wide as it, so its dialog says how it is left.
#[test]
fn a_phones_dialog_has_a_way_out_of_it() {
    for (form, size) in [(Form::Phone { tall: true }, (1080, 2400)), (Form::Phone { tall: false }, (2400, 1080))] {
        let mut t = dealt(form, size, 2.625);
        open(&mut t);
        t.click("duel:combos:done");
        assert!(!t.window.says("Ai and combos"), "{form:?}: {:?}", t.window.set());
    }
    let mut t = desk();
    open(&mut t);
    assert!(!t.window.has("duel:combos:done"), "Esc and the veil are the desk's");
}
