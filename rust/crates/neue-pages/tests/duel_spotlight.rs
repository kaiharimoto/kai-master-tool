//! The Spotlight pressed as a window presses it: a whole duel won by typing alone, its keys, its rows, what it keeps of the
//! lines made, and how little it asks for while nobody types.

use neue_pages_common as common;

use common::table::{MOMENT, Table, lane_case, zone};
use neue_core::duel::log::DuelCodec;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::text::spotlight::Mode;
use neue_core::sync::sha256;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use serde_json::Value;

const BOX: &str = "duel:spot";

fn line_of(t: &Table) -> Option<String> {
    t.duel().spot.open.as_ref().map(|st| st.text.clone())
}

fn mode(t: &Table) -> Option<Mode> {
    t.duel().spot.open.as_ref().map(|st| st.mode)
}

fn lines_file(t: &Table) -> std::path::PathBuf {
    t.window.dir.path().join("data").join("duel").join("lines.txt")
}

fn kept(t: &Table) -> String {
    std::fs::read_to_string(lines_file(t)).unwrap_or_default()
}

/// A parity case's lines played through the box alone, the other seat's typed from its own chair; the log at the end is the
/// one Kotlin ends with, to the byte, but for the moment of each move, which is written as Kotlin's exporter counts it.
fn typed_alone(case: &str, form: Form, size: (i32, i32), density: f32) -> Table {
    let (input, expect) = lane_case("duel-typed", case);
    let mut t = Table::of_the_lanes(form, size, density, &input);
    let lines = input["lines"].as_array().expect("lines");
    let answers = expect["answers"].as_array().expect("answers");
    let mut begun = Vec::new();
    for (line, answer) in lines.iter().zip(answers) {
        let (words, seat) = (line[0].as_str().expect("words"), line[1].as_i64().expect("a seat"));
        if i64::from(t.bottom()) != seat {
            t.key("tab");
        }
        let had = t.entries();
        t.key("slash");
        t.spot_types(words);
        let read =
            |part: &Value| part.as_str().map_or_else(|| part.clone(), |a| serde_json::from_str(a).expect("JSON"));
        let answer = read(answer);
        let shown = read(&answer["shown"]);
        // What the box says of the line before it is made: Kotlin's own words for it.
        let view = t.duel().spot_view(&t.window.hands.app).expect("read");
        assert_eq!(view.preview.as_ref().map(|p| p.words.as_str()), shown["words"].as_str(), "{words:?}");
        if let Some(why) = shown["problem"].as_str() {
            assert_eq!(view.problem.as_deref(), Some(why), "{words:?}");
            assert!(t.window.says(why), "{words:?}");
            t.key("escape");
        } else {
            t.key("enter");
            begun.resize(t.entries(), i64::try_from(had).expect("a few"));
        }
        assert_eq!(line_of(&t), None, "{words:?}: the box is gone once its move is made");
    }
    let mut game = t.duel().game.clone().expect("a duel");
    game.header.created = 0;
    for (entry, at) in game.entries.iter_mut().zip(begun) {
        assert_eq!(entry.at, MOMENT);
        assert!(entry.by.take().is_some(), "who made it is stamped");
        entry.at = at;
    }
    let log = DuelCodec::encode(&game.record("", None, None, 0)).expect("a log");
    assert_eq!(expect["record"], sha256::hex_text(&log), "{log}");
    t
}

#[test]
fn a_whole_duel_is_won_by_typing_alone() {
    let t = typed_alone("a duel won by typing alone", Form::Desk, (1920, 1080), 1.0);
    assert_eq!(t.state().seats.iter().map(|s| s.lp).collect::<Vec<_>>(), [8000, 0]);
    // In a window with no room for its rails, where the box stands over the table's edges.
    typed_alone("a duel won by typing alone", Form::Desk, (820, 600), 1.0);
}

#[test]
fn it_opens_on_its_key_a_letter_the_bar_and_the_felt() {
    let mut t = Table::desk();
    t.key("slash");
    assert_eq!((line_of(&t).as_deref(), mode(&t)), (Some(""), Some(Mode::Typing)));
    assert!(t.window.says("Type a move, or ask") && t.window.says("Try"));
    t.key("escape");
    assert_eq!(line_of(&t), None);
    // A letter that is no key is the line's first, once.
    let had = t.entries();
    t.spot_types("zxy 1");
    assert_eq!(line_of(&t).as_deref(), Some("zxy 1"));
    t.key("escape");
    t.window.hands.dispatch(Input::Key("l", true, false, false));
    assert_eq!(line_of(&t).as_deref(), Some(""));
    // Opened again with a line in it, it keeps the line.
    t.spot_types("draw");
    t.window.hands.dispatch(Input::Key("l", true, false, false));
    assert_eq!(line_of(&t).as_deref(), Some("draw"));
    t.click("duel:spot:shut");
    assert_eq!(line_of(&t), None);
    t.click_at(t.bare_felt(), Button::Secondary);
    assert_eq!(line_of(&t).as_deref(), Some(""), "a right-click on the felt");
    t.click_at((20.0, 1060.0), Button::Primary);
    assert_eq!(line_of(&t), None, "a press off it");
    t.click("duel:bar:command");
    assert_eq!(line_of(&t).as_deref(), Some(""), "the bar's own field");
    assert_eq!(t.entries(), had, "and nothing was played");
}

#[test]
fn a_letter_typed_in_another_field_opens_nothing() {
    let mut t = Table::desk();
    t.key("ctrl enter");
    t.spot_types("z");
    assert_eq!((t.duel_writing().as_deref(), line_of(&t)), (Some("z"), None));
    assert_eq!(t.note(), "", "and nothing is said of it");
}

#[test]
fn nothing_opens_with_no_duel() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    for key in ["slash", "z", "ctrl l"] {
        t.key(key);
        assert_eq!(line_of(&t), None, "{key}");
    }
}

#[test]
fn enter_makes_the_move_and_shift_enter_keeps_the_box() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    let at = t.hand(0).iter().position(|u| *u == uid).expect("in the hand") + 1;
    t.key("slash");
    t.spot_types(&format!("s h{at} m2"));
    assert_eq!(t.duel().spot_marks(&t.window.hands.app).expect("marks").touched, [uid]);
    assert_eq!(t.duel().spot_marks(&t.window.hands.app).expect("marks").dest, [zone(0, ZoneKind::Monster, 1)]);
    let words = format!("Summon {} from h{at} to M2", t.name(uid));
    assert!(t.window.says(&words), "{:?}", t.window.said());
    let had = t.entries();
    t.key("shift enter");
    assert_eq!(t.zone(0, ZoneKind::Monster, 1), Some(uid));
    assert_eq!((t.entries(), line_of(&t).as_deref()), (had + 1, Some("")), "one move, and room for the next");
    t.spot_types("draw");
    t.key("enter");
    assert_eq!((t.entries(), line_of(&t)), (had + 2, None));
    // Held down, Enter is one press.
    t.key("slash");
    t.spot_types("draw");
    for _ in 0..5 {
        t.window.hands.dispatch(Input::Again("enter", false, false, false));
    }
    assert_eq!(t.entries(), had + 2);
    assert_eq!(kept(&t), format!("0\ts h{at} m2\n0\tdraw"));
}

#[test]
fn a_move_refused_stays_in_the_box_and_says_why_there_alone() {
    let mut t = Table::desk();
    t.spot_line("s h40 m2");
    assert_eq!(line_of(&t).as_deref(), Some("s h40 m2"));
    assert!(t.window.says("Nothing is in h40"), "{:?}", t.window.said());
    assert_eq!((t.note().as_str(), kept(&t).as_str()), ("", ""), "nothing said twice, and no line kept");
    // Mended where it stands, by the keys.
    t.key("home");
    for _ in 0..3 {
        t.key("right");
    }
    t.key("delete");
    t.key("delete");
    t.window.typed("1");
    assert_eq!(line_of(&t).as_deref(), Some("s h1 m2"));
    assert!(!t.window.says("Nothing is in h40"), "what was wrong goes with the line it was wrong of");
}

#[test]
fn the_steps_made_stay_made_and_what_is_left_waits() {
    // Alone at the table, a turn ended begins the next, which draws a card the line did not count on.
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.click("duel:test");
    let left = t.pile(0, PileKind::Deck).len();
    t.spot_line(&format!("end; draw {left}"));
    assert_eq!(t.state().turn, 2, "the turn is ended");
    assert_eq!(t.pile(0, PileKind::Deck).len(), left - 1, "and the next begun");
    assert_eq!(line_of(&t), Some(format!("draw {left}")));
    assert!(t.window.mentions("1 of 2 made \u{2014} move 2: "), "{:?}", t.window.said());
    assert_eq!(kept(&t), "", "a line not all made is not kept");
}

#[test]
fn the_arrows_choose_a_row_tab_takes_it_and_a_number_picks_a_fix() {
    let mut t = Table::desk();
    t.key("slash");
    t.spot_types("g made");
    let app = &t.window.hands.app;
    let fixes: Vec<String> = t.duel().spot_view(app).expect("read").fixes().iter().map(|f| f.line.clone()).collect();
    assert!(!fixes.is_empty() && t.window.says("Did you mean"), "{fixes:?}");
    t.key("1");
    assert_eq!(line_of(&t).as_deref(), Some(fixes[0].as_str()), "a number picks it, and is not typed");
    t.key("escape");
    t.key("slash");
    t.spot_types("s ");
    let rows: Vec<String> =
        t.duel().spot_view(&t.window.hands.app).expect("read").choosable().iter().map(|r| r.line.clone()).collect();
    assert!(rows.len() > 2, "{rows:?}");
    t.key("down");
    assert_eq!(t.duel().spot.open.as_ref().expect("open").chosen, 1);
    t.key("tab");
    assert_eq!(line_of(&t).as_deref(), Some(rows[1].as_str()), "the row chosen is taken into the line");
    assert_eq!(t.bottom(), 0, "and Tab is the box's, not the other chair's");
}

#[test]
fn the_lines_made_before_come_back_by_the_arrow_and_by_a_press_each_at_its_own_seat() {
    let mut t = Table::desk();
    for line in ["draw", "note hello"] {
        t.spot_line(line);
    }
    t.key("tab");
    t.spot_line("note theirs");
    t.key("slash");
    assert!(!t.window.says("note hello") && t.window.says("note theirs"), "a seat's own lines alone");
    t.key("escape");
    t.key("tab");
    t.key("slash");
    t.key("up");
    assert_eq!(line_of(&t).as_deref(), Some("note hello"));
    t.key("up");
    assert_eq!(line_of(&t).as_deref(), Some("draw"));
    t.key("down");
    assert_eq!(line_of(&t).as_deref(), Some("note hello"));
    t.key("escape");
    t.key("slash");
    let had = t.entries();
    t.click("duel:spot:recent:1");
    assert_eq!((line_of(&t).as_deref(), t.entries()), (Some("draw"), had), "put in the line, and not made");
    assert_eq!(kept(&t), "0\tdraw\n0\tnote hello\n1\tnote theirs");
}

#[test]
fn the_lines_are_there_when_the_app_is_opened_again_and_a_file_that_cannot_be_read_is_left_alone() {
    let mut t = Table::desk();
    std::fs::write(lines_file(&t), "0\tdraw\n1\tnote theirs\nend").expect("written");
    t.opened_again();
    assert_eq!(t.duel().line_history(), ["draw", "end"]);
    let broken = [0x64, 0xff, 0xfe, 0x09];
    std::fs::write(lines_file(&t), broken).expect("written");
    t.opened_again();
    assert!(t.note().contains("The lines made before"), "{}", t.note());
    t.spot_line("draw");
    assert_eq!(std::fs::read(lines_file(&t)).expect("there"), broken, "never written over");
}

#[test]
fn a_row_pressed_is_made_or_taken() {
    let mut t = Table::desk();
    t.key("slash");
    let tries = t.duel().spot_view(&t.window.hands.app).expect("read").tries.clone();
    let had = t.entries();
    t.click("duel:spot:row:0");
    assert_eq!(line_of(&t), None, "{tries:?}");
    assert!(t.entries() > had, "a line to try is made");
    t.key("slash");
    t.spot_types("s");
    let view = t.duel().spot_view(&t.window.hands.app).expect("read");
    let (at, row) = view.rows.iter().enumerate().find(|(_, r)| !r.makes).expect("a row that is no move yet");
    let (had, line) = (t.entries(), row.line.clone());
    t.click(&format!("duel:spot:row:{at}"));
    assert_eq!((line_of(&t), t.entries()), (Some(line), had));
}

#[test]
fn a_question_is_answered_in_the_box() {
    let mut t = Table::desk();
    let had = t.entries();
    t.spot_line("their hand");
    assert_eq!(mode(&t), Some(Mode::Answer));
    assert!(t.window.mentions("5"), "{:?}", t.window.said());
    assert!(t.window.says("Ask"));
    assert_eq!((t.entries(), t.note().as_str()), (had, ""));
    t.key("enter");
    assert_eq!(line_of(&t), None);
}

#[test]
fn ctrl_enter_says_the_words_across_the_table() {
    let mut t = Table::desk();
    t.key("slash");
    t.spot_types("your move");
    t.key("ctrl enter");
    assert_eq!(line_of(&t), None);
    assert!(t.window.mentions("your move"), "in the log");
    assert!(t.log().contains("\"chat\""));
}

/// The box hears the pointer over it, and nothing under it does: no card is lifted, read or played through it.
#[test]
fn nothing_under_the_box_is_pressed_through_it() {
    for size in [(1920, 1080), (1000, 720), (820, 600)] {
        let mut t = Table::new(Form::Desk, size, 1.0);
        let uid = t.held(0, true, 0);
        t.put(uid, zone(0, ZoneKind::Monster, 2));
        let log = t.log();
        t.key("slash");
        t.spot_types("s h1 m1");
        let [left, top, right, foot] = t.window.hands.page.whole(BOX).expect("the box");
        let (wide, tall) = (size.0 as f32, size.1 as f32);
        assert!(left >= 0.0 && top >= 0.0 && right <= wide && foot <= tall, "{size:?}: within the window");
        for at in [(left + 6.0, foot - 4.0), (right - 6.0, top + 4.0)] {
            t.click_at(at, Button::Primary);
            t.click_at(at, Button::Secondary);
            assert_eq!(line_of(&t).as_deref(), Some("s h1 m1"), "{size:?}: a press on it keeps it");
        }
        // A press on a card beside it closes the box, and the card has not heard it.
        let card = t.card(uid);
        t.lift(card, (card.0 + 60.0, card.1 + 60.0));
        assert!(!t.duel().carrying, "{size:?}");
        t.window.hands.dispatch(Input::Released(card.0 + 60.0, card.1 + 60.0, Button::Primary));
        t.still();
        t.window.hands.lay_out();
        t.key("escape");
        assert_eq!((line_of(&t), t.log() == log), (None, true), "{size:?}");
        assert!(t.duel().selection.is_empty(), "{size:?}");
    }
}

#[test]
fn it_asks_for_no_frame_while_nobody_types() {
    for form in [Table::desk, Table::phone] {
        let mut t = form();
        t.duels(|d, _| d.open_spotlight("s h1 m1", Mode::Typing));
        let hands = &t.window.hands;
        assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None);
    }
}

#[test]
fn a_finger_holds_the_felt_for_it_and_taps_its_rows() {
    let mut t = Table::phone();
    let at = t.bare_felt();
    t.rest(0, at);
    t.window.hands.finger(0, neue_pages::fingers::FingerPhase::Up, at);
    t.still();
    assert_eq!(line_of(&t).as_deref(), Some(""), "held on the felt and let go");
    // An input method hands over the whole line.
    t.window.hands.dispatch(Input::Query("draw"));
    t.still();
    assert_eq!(line_of(&t).as_deref(), Some("draw"));
    let had = t.entries();
    t.tap("duel:spot:row:0");
    assert_eq!((line_of(&t), t.entries()), (None, had + 1));
    t.duels(|d, _| d.open_spotlight("", Mode::Typing));
    t.tap("duel:spot:shut");
    assert_eq!(line_of(&t), None);
}

#[test]
fn a_new_duel_begins_with_it_shut() {
    let mut t = Table::desk();
    t.key("slash");
    let header = common::table::header(&t.window);
    t.duels(|d, app| d.start(app, &header));
    assert_eq!(line_of(&t), None);
}

/// The field is a few words wide on a phone: a longer line runs out at its start, and what is typed last is in sight, with
/// nothing outside the field.
#[test]
fn a_line_longer_than_its_room_shows_its_end() {
    let mut t = Table::phone();
    t.duels(|d, _| d.open_spotlight("s h1 m1", Mode::Typing));
    let field = t.window.hands.page.press_at("duel:spot:field").expect("the field").map(|v| v as i32);
    let [left, top, right, foot] = field;
    let quarter = (right - left) / 4;
    let dark = |t: &Table, from: i32, to: i32| t.window.dark([from, top, to, foot]);
    assert!(dark(&t, left, left + quarter) > 0);
    assert_eq!(dark(&t, right - quarter, right), 0, "a short line ends before it");
    t.duels(|d, _| d.open_spotlight(&"m1 ".repeat(20), Mode::Typing));
    for i in 0..4 {
        assert!(dark(&t, left + i * quarter, left + (i + 1) * quarter) > 0, "quarter {i}");
    }
    assert_eq!(dark(&t, right, right + 20) + dark(&t, left - 20, left), 0);
}

/// A record is not a table to type at: over a replay no key, no press and no letter opens the box.
#[test]
fn nothing_opens_it_over_a_replay() {
    let mut t = Table::desk();
    t.key("slash");
    assert_eq!(mode(&t), Some(Mode::Typing));
    t.key("escape");
    t.duels(|d, _| {
        let game = d.game.clone().expect("a duel");
        assert!(d.open_game("The one in play", &game));
    });
    for key in ["slash", "ctrl l", "m", "q"] {
        t.key(key);
        assert_eq!(mode(&t), None, "{key}");
    }
    t.duels(|d, _| d.open_spotlight("draw", Mode::Typing));
    assert_eq!(mode(&t), None);
    t.duels(|d, _| d.close_replay());
    t.key("slash");
    assert_eq!(mode(&t), Some(Mode::Typing), "and at the table again it does");
}

/// `B309`: its line is written in as any field is: chosen by the hands and the keys, copied, cut, pasted over and gone back in.
#[test]
fn its_line_is_a_field_like_any_other() {
    let mut t = Table::desk();
    let ctrl = |t: &mut Table, key: &'static str| {
        t.window.hands.dispatch(Input::Key(key, true, false, false));
    };
    let copied = |t: &mut Table| {
        let copy = |ask| if let neue_pages::menus::Ask::Copy { text, .. } = ask { Some(text) } else { None };
        t.window.asked().into_iter().find_map(copy)
    };
    let entries = t.entries();
    t.key("slash");
    t.spot_types("draw two");
    ctrl(&mut t, "a");
    ctrl(&mut t, "c");
    assert_eq!((copied(&mut t).as_deref(), line_of(&t).as_deref()), (Some("draw two"), Some("draw two")));
    ctrl(&mut t, "x");
    assert_eq!((copied(&mut t).as_deref(), line_of(&t).as_deref()), (Some("draw two"), Some("")));
    ctrl(&mut t, "z");
    assert_eq!(line_of(&t).as_deref(), Some("draw two"));
    ctrl(&mut t, "v");
    assert!(t.window.asked().contains(&neue_pages::menus::Ask::PasteWords));
    // What was chosen is chosen still, and what is typed takes its place.
    t.spot_types("d1");
    assert_eq!(line_of(&t).as_deref(), Some("d1"));

    // A double-click takes the word it is on, and a drag as far as it goes.
    t.spot_types(" now");
    let [left, top, _, foot] = t.window.hands.page.press_at("duel:spot:field").expect("the field");
    let first = (left + 3.0, f32::midpoint(top, foot));
    t.window.hands.clock += 1_000;
    for _ in 0..2 {
        t.window.hands.dispatch(Input::Pressed(first.0, first.1, Button::Primary, false));
        t.window.hands.dispatch(Input::Released(first.0, first.1, Button::Primary));
    }
    ctrl(&mut t, "c");
    assert_eq!(copied(&mut t).as_deref(), Some("d1"));
    t.window.hands.clock += 1_000;
    t.window.hands.dispatch(Input::Pressed(first.0 - 3.0, first.1, Button::Primary, false));
    t.window.point((first.0 + 600.0, first.1));
    t.window.hands.dispatch(Input::Released(first.0 + 600.0, first.1, Button::Primary));
    t.key("backspace");
    assert_eq!(line_of(&t).as_deref(), Some(""));

    // Opened again it begins anew.
    t.key("escape");
    t.key("slash");
    ctrl(&mut t, "z");
    assert_eq!(
        (line_of(&t).as_deref(), t.entries()),
        (Some(""), entries),
        "neither the line shut nor the duel goes back"
    );
}

/// An attack typed at a zone with nothing in it, as one is again after the monster there was destroyed: nothing moves, and it is said.
#[test]
fn an_attack_at_an_empty_zone_is_refused_and_gives_nobody_a_monster() {
    let mut t = Table::desk();
    let mine = t.zone_card();
    t.click("duel:phase:3");
    for line in ["a m3 om2", "attack m3 om2"] {
        let was = t.entries();
        t.duels(|d, _| d.open_spotlight(line, Mode::Typing));
        t.still();
        t.key("enter");
        assert_eq!((t.entries(), t.zone(0, ZoneKind::Monster, 2)), (was, Some(mine)), "{line}");
        assert!(t.window.says("Nothing is in om2"), "{line}: {:?}", t.window.said());
        t.key("escape");
    }
}

/// A line typed by a seat, and what the log or the refusal says of it.
fn typed(t: &mut Table, line: &str) -> String {
    let was = t.entries();
    let ran = t.duels(|d, app| d.run_line(app, line));
    if t.entries() == was {
        return format!("{ran:?}");
    }
    t.window.said().into_iter().rfind(|w| w.starts_with("Robin ")).unwrap_or_default()
}

fn says(t: &mut Table, line: &str, what: &str) {
    let said = typed(t, line);
    assert!(said.contains(what), "{line}: {said}");
}

/// The position named is the one it takes, never the other (B1656).
#[test]
fn a_position_typed_by_name_is_the_one_it_takes() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    let name = t.name(uid);
    says(&mut t, "p m3 atk", "is in Attack Position already");
    assert_eq!(typed(&mut t, "p m3 def"), format!("Robin changes {name} to Defense Position"));
    says(&mut t, "def m3", "is in Defense Position already");
    assert_eq!(typed(&mut t, "m3 atk"), format!("Robin changes {name} to Attack Position"));
    assert_eq!(typed(&mut t, "p m3"), format!("Robin changes {name} to Defense Position"));
}

#[test]
fn more_counters_than_a_card_has_are_refused_with_how_many_it_has() {
    let mut t = Table::desk();
    t.zone_card();
    typed(&mut t, "c m3 +3");
    says(&mut t, "c m3 -5", "It has only 3 counters");
    typed(&mut t, "c m3 -2");
    says(&mut t, "c m3 -2", "It has only 1 counter");
    typed(&mut t, "c m3 -1");
    says(&mut t, "c m3 -1", "It has no counters to remove");
}

#[test]
fn no_change_of_life_points_is_no_line_of_the_log() {
    let mut t = Table::desk();
    says(&mut t, "lp 0", "is not an LP change");
    says(&mut t, "lp -0", "is not an LP change");
}

#[test]
fn the_log_says_whose_zone_where_it_is_not_the_movers_own() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    let name = t.name(uid);
    assert_eq!(typed(&mut t, "move m3 m1"), format!("Robin moves {name} to M1"));
    assert_eq!(typed(&mut t, "move m1 om2"), format!("Robin moves {name} to Sam's M2"));
    says(&mut t, "token their m4", "to Sam's M4");
}
