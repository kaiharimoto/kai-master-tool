//! Replays on the duel page: a duel kept and watched again, stepped, scrubbed and played either way, edited, noted and
//! played on from, the library that holds them, and what cannot be read left as it is.

mod common;

use common::table::{MOMENT, NAMES, Table, onto, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::folds::DuelFolds;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord};
use neue_core::duel::replay::replays::{self, ReplayUnit};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::text::spotlight::Mode;
use neue_core::duel::verbs::DuelVerb;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages::duel::duels::Aim;
use neue_pages::pages::duel::replays::Replay;
use neue_pages::shell::PageId;

const TIMELINE: &str = "duel:replay:timeline";

fn folder(t: &Table) -> std::path::PathBuf {
    t.window.dir.path().join("data").join("duel")
}

fn files(t: &Table) -> Vec<String> {
    let there = std::fs::read_dir(folder(t).join("replays")).map(|d| d.map(|e| e.expect("a file").file_name()));
    let mut names: Vec<String> = there.into_iter().flatten().map(|n| n.to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn on_disk(t: &Table, name: &str) -> DuelRecord {
    let text = std::fs::read_to_string(folder(t).join("replays").join(name)).expect("the replay's file");
    DuelCodec::decode(&text).expect("a replay")
}

/// Two turns of both seats' moves, so there are gestures, phases and turns to step along.
fn play(t: &mut Table) {
    for seat in 0..2 {
        let monster = t.held(seat, true, 0);
        t.put(monster, zone(seat, ZoneKind::Monster, 1));
        let other = t.held(seat, false, 0);
        t.put(other, onto(seat, PileKind::Gy));
        for phase in [DuelPhase::Battle, DuelPhase::Main2] {
            t.duels(|d, app| d.act(app, &[DuelAction::Phase(action::Phase { phase })], Some(seat)));
        }
        t.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(seat)));
    }
}

/// The table's duel played a little, kept as `name` and opened to watch.
fn watching(mut t: Table, name: &str) -> Table {
    play(&mut t);
    let id = format!(
        "r{}",
        t.duels(|d, app| {
            assert!(d.save_replay(app, name));
            d.now()
        })
    );
    assert!(t.duels(|d, _| d.open_replay(&id, None)));
    t
}

fn desk() -> Table {
    watching(Table::desk(), "The long one")
}

fn replay(t: &Table) -> &Replay {
    t.duel().replay.as_ref().expect("a replay on the table")
}

fn at(t: &Table) -> usize {
    replay(t).at
}

fn steps(t: &Table) -> usize {
    replay(t).record.entries.len()
}

/// Everything of a table, in words.
fn told(s: &neue_core::duel::state::DuelState) -> String {
    format!("{s:?}")
}

/// The table is what the duel's first entries fold to, whatever way it came there.
fn stands_as_folded(t: &Table) {
    let r = replay(t);
    let mut folds: DuelFolds<()> = DuelFolds::new(&r.record.header, None);
    let state = folds.sync(&r.record.entries[..r.at]).expect("folds").state_at(r.at).expect("a table");
    assert_eq!(told(&state), told(&t.state()), "at {}", r.at);
    assert!(t.window.says(&format!("{} of {}", r.at, r.record.entries.len())), "{:?}", t.window.said());
}

// ---- the library

#[test]
fn a_duel_is_kept_by_name_listed_and_watched_again() {
    let mut t = Table::desk();
    play(&mut t);
    t.click("duel:bar:replays");
    assert!(t.window.says("Replays") && t.window.says("No replays yet. Keep a duel above and it is here to watch."));
    t.click("duel:library:name");
    t.window.typed("First of the night");
    t.window.key("enter");
    let name = format!("r{MOMENT}.json");
    assert_eq!(files(&t), std::slice::from_ref(&name));
    let kept = on_disk(&t, &name);
    assert_eq!((kept.name.as_str(), kept.saved), ("First of the night", MOMENT));
    assert_eq!(kept.entries, t.duel().game.as_ref().expect("a duel").entries);
    let moves = kept.entries.iter().filter(|e| e.seat.is_some()).count();
    assert!(t.window.says("First of the night"), "{:?}", t.window.said());
    let about = format!("15 Jan 2027, 08:00 \u{b7} {moves} steps \u{b7} {} v {}", NAMES[0], NAMES[1]);
    assert!(t.window.says(&about), "{about:?} in {:?}", t.window.said());
    assert!(!t.window.mentions("No replays yet"));
    // The field is empty for the next, and a duel kept without a name is called by its day.
    t.pass(1_000);
    t.click("duel:library:keep");
    assert!(t.window.says("Duel of 15 Jan, 08:00"), "{:?}", t.window.said());
    assert_eq!(files(&t).len(), 2);
    t.click(&format!("duel:library:watch:r{MOMENT}"));
    assert!(!t.window.says("Keep the duel"), "the library closes");
    assert!(t.window.says("Replay") && t.window.says("First of the night"));
    assert!(!t.window.has("duel:bar:new") && !t.window.has("duel:bar:undo") && !t.window.has("duel:bar:log"));
    assert_eq!(at(&t), kept.entries.iter().position(|e| e.seat.is_some()).expect("a move"), "at its first move");
    stands_as_folded(&t);
}

#[test]
fn the_newest_kept_stands_first_and_one_let_go_leaves_the_folder_and_the_table() {
    let mut t = desk();
    t.duels(|d, _| d.close_replay());
    t.pass(1_000);
    t.duels(|d, app| assert!(d.save_replay(app, "The later")));
    let names: Vec<&str> = t.duel().library.replays.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["The later", "The long one"]);
    t.duels(|d, _| d.open_replay(&format!("r{MOMENT}"), None));
    t.window.hands.app.go(PageId::Duel, Some("replays".into()));
    t.window.settled();
    assert!(t.window.says("The duel in play"), "the palette opens it from anywhere");
    t.click(&format!("duel:library:delete:r{MOMENT}"));
    assert_eq!(files(&t), [format!("r{}.json", MOMENT + 1_000)]);
    assert!(t.duel().replay.is_none(), "the one on the table is put away with its file");
    t.key("escape");
    assert!(!t.window.says("The duel in play"));
}

#[test]
fn a_file_that_cannot_be_read_is_left_as_it_is_and_the_library_says_so() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let dir = folder(&t).join("replays");
    std::fs::create_dir_all(&dir).expect("a folder");
    for (name, text) in [("broken.json", "{ not a replay"), ("notes.txt", "words"), ("newer.json", "[1, 2]")] {
        std::fs::write(dir.join(name), text).expect("written");
    }
    t.click("duel:bar:replays");
    let words = "Some replays in duel/replays cannot be read by this version (2). Each file is left as it is.";
    assert!(t.window.says(words), "{:?}", t.window.said());
    assert!(!t.window.says("Keep the duel"), "no duel in play, none to keep");
    assert_eq!(std::fs::read_to_string(dir.join("broken.json")).expect("there"), "{ not a replay");
    std::fs::remove_file(dir.join("newer.json")).expect("removed");
    t.duels(|d, _| d.load_replays());
    assert!(t.window.mentions("One replay in duel/replays cannot be read"));
    // One gone from under the list is said, and nothing opens.
    t.duels(|d, _| assert!(!d.open_replay("broken", None) && !d.open_replay("gone", None)));
    assert!(t.duel().replay.is_none());
    assert_eq!(t.note(), "That replay could not be read");
}

#[test]
fn a_replay_changed_on_the_disk_is_read_again() {
    let mut t = desk();
    let path = folder(&t).join("replays").join(format!("r{MOMENT}.json"));
    let mut record = on_disk(&t, &format!("r{MOMENT}.json"));
    record.name = "Another name, longer".into();
    std::fs::write(&path, DuelCodec::encode(&record).expect("written")).expect("written");
    t.duels(|d, _| d.load_replays());
    assert_eq!(t.duel().library.replays[0].name, "Another name, longer");
}

// ---- stepping

#[test]
fn it_steps_by_gesture_phase_and_turn_both_ways_by_the_bar_and_by_the_keys() {
    let mut t = desk();
    let entries = replay(&t).record.entries.clone();
    let ways = [
        (ReplayUnit::Group, "duel:replay:on", "duel:replay:back", "right", "left"),
        (ReplayUnit::Turn, "duel:replay:turn-on", "duel:replay:turn-back", "ctrl right", "ctrl left"),
    ];
    for (unit, on, back, key_on, key_back) in ways {
        t.key("home");
        assert_eq!(at(&t), 0);
        for press in [on, key_on, on, key_on] {
            let to = replays::next(&entries, at(&t), unit);
            if press == on {
                t.click(on);
            } else {
                t.key(press);
            }
            assert_eq!(at(&t), to, "{press}");
            stands_as_folded(&t);
        }
        for press in [back, key_back, back, key_back] {
            let to = replays::previous(&entries, at(&t), unit);
            if press == back {
                t.click(back);
            } else {
                t.key(press);
            }
            assert_eq!(at(&t), to, "{press}");
            stands_as_folded(&t);
        }
    }
    for _ in 0..3 {
        let to = replays::next(&entries, at(&t), ReplayUnit::Phase);
        t.key("shift right");
        assert_eq!(at(&t), to);
    }
    let to = replays::previous(&entries, at(&t), ReplayUnit::Phase);
    t.key("shift left");
    assert_eq!(at(&t), to);
    t.key("end");
    assert_eq!(at(&t), entries.len());
    stands_as_folded(&t);
    t.key("ctrl z");
    assert_eq!(at(&t), replays::previous(&entries, entries.len(), ReplayUnit::Group), "Undo is a step back");
    t.key("ctrl shift z");
    assert_eq!(at(&t), entries.len());
}

#[test]
fn the_duels_own_keys_are_silent_and_the_duel_in_play_waits_behind() {
    let mut t = desk();
    let log = t.log();
    let was = at(&t);
    for key in ["d", "g", "n", "tab", "q", "3", "x", "b"] {
        t.key(key);
    }
    assert_eq!((at(&t), t.log()), (was, log.clone()));
    assert_eq!(t.duel().replay.as_ref().map(|r| r.record.entries.len()), Some(t.entries()));
    assert_eq!(t.bottom(), 0, "Tab is a duel's");
    t.key("escape");
    assert!(t.duel().replay.is_none(), "Esc puts it away");
    assert_eq!(t.log(), log);
    assert!(t.window.has("duel:bar:undo"));
}

#[test]
fn a_press_or_a_drag_along_the_timeline_goes_there() {
    let mut t = desk();
    let n = steps(&t);
    let [left, top, right, foot] = t.window.hands.page.whole(TIMELINE).expect("a timeline");
    let y = f32::midpoint(top, foot);
    let x = |part: f32| left + (right - left) * part;
    let to = |part: f32| ((part * n as f32) as usize).min(n);
    t.click_at((x(0.5), y), Button::Primary);
    assert_eq!(at(&t), to(0.5));
    stands_as_folded(&t);
    t.click_at((x(0.25), y), Button::Secondary);
    assert_eq!(at(&t), to(0.5), "only the first button");
    // Down on it nothing moves; along it the replay goes with the pointer, past either end to that end.
    t.window.hands.dispatch(Input::Moved(x(0.3), y));
    assert_eq!(t.caption(), "Go here");
    t.window.hands.dispatch(Input::Pressed(x(0.3), y, Button::Primary, false));
    assert_eq!(at(&t), to(0.5));
    t.window.hands.dispatch(Input::Moved(x(0.6), y + 300.0));
    assert_eq!(at(&t), to(0.6), "it holds the hand, wherever the hand goes");
    assert!(t.duel().selection.is_empty() && !t.duel().carrying, "and the table does not");
    t.window.hands.dispatch(Input::Moved(right + 50.0, y));
    assert_eq!(at(&t), n);
    t.window.hands.dispatch(Input::Moved(left - 50.0, y));
    assert_eq!(at(&t), 0);
    t.window.hands.dispatch(Input::Released(left - 50.0, y, Button::Primary));
    t.window.hands.dispatch(Input::Moved(x(0.8), y));
    assert_eq!(at(&t), 0, "let go");
    // Its last pixel is its last step.
    t.click_at((right - 1.0, y), Button::Primary);
    assert_eq!(at(&t), n - 1);
}

#[test]
fn a_finger_scrubs_it_too_and_one_cut_off_lets_it_go() {
    let mut t = watching(Table::phone(), "On the phone");
    let n = steps(&t);
    let [left, top, right, foot] = t.window.hands.page.whole(TIMELINE).expect("a timeline");
    let (y, x) = (f32::midpoint(top, foot), |part: f32| left + (right - left) * part);
    t.slide((x(0.2), y), (x(0.7), y));
    assert_eq!(at(&t), (0.7 * n as f32) as usize);
    t.tap_at((x(0.4), y));
    assert_eq!(at(&t), (0.4 * n as f32) as usize);
    t.window.hands.finger(1, FingerPhase::Down, (x(0.4), y));
    t.window.hands.finger(1, FingerPhase::Cancelled, (x(0.4), y));
    t.window.hands.finger(2, FingerPhase::Moved, (x(0.9), y));
    assert_eq!(at(&t), (0.4 * n as f32) as usize);
}

#[test]
fn the_replay_follows_a_finger_along_its_line_before_it_lifts() {
    let mut t = watching(Table::phone(), "On the phone");
    let n = steps(&t);
    let [left, top, right, foot] = t.window.hands.page.whole(TIMELINE).expect("a timeline");
    let (y, x) = (f32::midpoint(top, foot), |part: f32| left + (right - left) * part);
    t.window.hands.finger(1, FingerPhase::Down, (x(0.2), y));
    for part in [0.5, 0.8, 0.3] {
        t.window.hands.finger(1, FingerPhase::Moved, (x(part), y));
        assert_eq!(at(&t), (part * n as f32) as usize);
    }
}

// ---- playing

fn wakes(t: &Table) -> Option<i64> {
    t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock)
}

#[test]
fn it_plays_either_way_at_each_speed_and_rests_at_the_end() {
    let mut t = desk();
    let entries = replay(&t).record.entries.clone();
    let next = |from: usize| replays::next(&entries, from, ReplayUnit::Group);
    assert_eq!(wakes(&t), None, "a replay standing still asks for no frame");
    let first = at(&t);
    t.click("duel:replay:play");
    assert!(t.window.says("Pause") && wakes(&t).is_some());
    t.pass(650);
    assert_eq!(at(&t), first, "not before its 700 ms");
    t.pass(50);
    assert_eq!(at(&t), next(first));
    t.pass(700);
    assert_eq!(at(&t), next(next(first)));
    // Four times as fast, from the press.
    let from = at(&t);
    t.click("duel:replay:speed:3");
    t.pass(150);
    assert_eq!(at(&t), from);
    t.pass(50);
    assert_eq!(at(&t), next(from));
    // Half as fast.
    let from = at(&t);
    t.click("duel:replay:speed:0");
    t.pass(1_350);
    assert_eq!(at(&t), from);
    t.pass(50);
    assert_eq!(at(&t), next(from));
    // Backwards, to the deal, where it stops by itself.
    t.click("duel:replay:speed:3");
    t.click("duel:replay:backwards");
    assert!(t.window.says("Play"), "it plays forwards no more");
    t.pass(10_000);
    assert_eq!((at(&t), replay(&t).playing), (0, 0));
    assert_eq!(wakes(&t), None, "and the window rests");
    // Space plays and pauses, and a step stops it.
    t.key("space");
    assert_eq!(replay(&t).playing, 1);
    t.key("space");
    assert_eq!(replay(&t).playing, 0);
    t.key("space");
    t.key("right");
    assert_eq!(replay(&t).playing, 0);
    t.key("end");
    t.key("space");
    t.pass(400);
    assert_eq!((at(&t), replay(&t).playing), (entries.len(), 0));
}

#[test]
fn another_page_holds_it_and_the_step_starts_again_on_return() {
    let mut t = desk();
    t.key("space");
    t.pass(400);
    let was = at(&t);
    t.window.go(PageId::Decks);
    assert_eq!(wakes(&t), None, "nothing of it runs on another page");
    t.pass(5_000);
    assert_eq!(at(&t), was);
    t.window.go(PageId::Duel);
    t.pass(650);
    assert_eq!(at(&t), was, "a whole step from the return");
    t.pass(100);
    assert!(at(&t) > was);
}

// ---- editing

#[test]
fn a_move_made_goes_into_the_replay_where_it_stands_and_into_its_file() {
    let mut t = desk();
    let (log, was, n) = (t.log(), at(&t), steps(&t));
    let uid = t.held(0, true, 1);
    let (from, to) = (t.card(uid), t.at_zone(0, ZoneKind::Monster, 4));
    t.carry(from, to);
    assert_eq!(t.zone(0, ZoneKind::Monster, 4), Some(uid));
    let added = steps(&t) - n;
    assert!(added > 0);
    assert_eq!(at(&t), was + added);
    stands_as_folded(&t);
    let kept = on_disk(&t, &format!("r{MOMENT}.json"));
    assert_eq!(kept.entries, replay(&t).record.entries);
    assert_eq!(kept.name, "The long one");
    assert_eq!(t.log(), log, "the duel in play is not touched");
    // What the table refuses is said, and nothing is put in.
    let gone = t.pile(1, PileKind::Deck)[0];
    let entries = steps(&t);
    t.duels(|d, app| d.verb(app, gone, DuelVerb::Attack, Aim::default()));
    assert_eq!(steps(&t), entries);
}

#[test]
fn a_draw_put_in_is_stamped_from_its_own_place() {
    let mut t = desk();
    let shuffled = |t: &mut Table| {
        t.duels(|d, app| d.shuffle(app, 0));
        t.pile(0, PileKind::Deck)
    };
    let first = shuffled(&mut t);
    let second = shuffled(&mut t);
    assert_ne!(first, second, "two shuffles, two orders");
    let mut again = desk();
    assert_eq!(shuffled(&mut again), first, "and the same place deals the same");
}

#[test]
fn the_step_just_played_is_cut_and_what_leaned_on_it_is_struck() {
    let mut t = desk();
    t.key("home");
    t.click_at(t.window.at("duel:replay:cut"), Button::Primary);
    assert_eq!(t.window.why_not("duel:replay:cut").as_deref(), Some("At the start: nothing played to cut"));
    let n = steps(&t);
    t.key("end");
    t.key("home");
    t.key("right");
    let (was, before) = (at(&t), replays::previous(&replay(&t).record.entries, at(&t), ReplayUnit::Group));
    t.click("duel:replay:cut");
    assert_eq!((at(&t), steps(&t)), (before, n - (was - before)));
    // The first move of the duel taken out: what came after it and leaned on it no longer fits.
    let mut t = desk();
    let n = steps(&t);
    t.key("right");
    t.key("delete");
    assert!(steps(&t) < n);
    stands_as_folded(&t);
    let refused = replays::refused(&replay(&t).record).expect("folds");
    assert_eq!(replay(&t).refused, refused);
    assert_eq!(on_disk(&t, &format!("r{MOMENT}.json")).entries.len(), steps(&t));
}

#[test]
fn a_note_is_written_at_this_moment() {
    let mut t = desk();
    let was = at(&t);
    t.click("duel:replay:note");
    t.click("duel:replay:note:field");
    t.window.typed("  A better line was here  ");
    t.window.key("enter");
    let entry = &replay(&t).record.entries[was];
    let DuelAction::Note(note) = &entry.action else { panic!("a note, not {:?}", entry.action) };
    assert_eq!((note.text.as_str(), at(&t)), ("A better line was here", was + 1));
    assert!(t.window.has("duel:replay:note"), "the field is put away");
    assert!(replay(&t).marks.iter().any(|m| m.kind == replays::Mark::NOTE && m.at == was + 1 || m.at == was));
    // Nothing written is no note, and Esc lets the keys go and keeps the words.
    let n = steps(&t);
    t.click("duel:replay:note");
    t.click("duel:replay:note:field");
    t.window.typed("half");
    t.key("escape");
    assert!(t.duel().replay.is_some() && t.window.says("half"), "{:?}", t.window.said());
    t.click("duel:replay:note:field");
    for _ in 0..4 {
        t.window.key("backspace");
    }
    t.window.key("enter");
    assert_eq!(steps(&t), n);
}

#[test]
fn what_if_plays_on_from_here_and_keeps_where_it_came_from() {
    let mut t = desk();
    for _ in 0..2 {
        t.key("right");
    }
    let (here, table) = (at(&t), t.state());
    t.click("duel:replay:branch");
    assert!(t.duel().replay.is_none());
    assert_eq!(told(&t.state()), told(&table), "the duel in play is the replay as it stood");
    let game = t.duel().game.as_ref().expect("a duel");
    assert_eq!((game.entries.len(), game.can_redo()), (here, false));
    let text = std::fs::read_to_string(folder(&t).join("current.json")).expect("kept");
    let kept = DuelCodec::decode(&text).expect("a duel");
    let from = format!("r{MOMENT}");
    assert_eq!((kept.parent.as_deref(), kept.parent_at), (Some(from.as_str()), i32::try_from(here).ok()));
    // Kept in its turn, it says what it is.
    t.pass(1_000);
    t.click("duel:bar:replays");
    t.click("duel:library:keep");
    assert!(t.window.mentions("a what-if"), "{:?}", t.window.said());
    let mut again = desk();
    again.key("enter");
    assert!(again.duel().replay.is_none(), "Enter is the same");
}

#[test]
fn a_game_opened_to_watch_is_written_only_when_it_is_kept() {
    let mut t = Table::desk();
    play(&mut t);
    let game: DuelGame = t.duel().game.clone().expect("a duel");
    t.duels(|d, _| assert!(d.open_game("A line to watch", &game)));
    assert!(t.window.says("A line to watch") && t.window.has("duel:replay:keep"));
    t.key("right");
    t.duels(|d, _| d.annotate("said"));
    t.key("delete");
    assert!(files(&t).is_empty(), "its edits stay on the screen");
    t.click("duel:replay:keep");
    let name = format!("g{MOMENT}.json");
    assert_eq!(files(&t), std::slice::from_ref(&name));
    assert!(!t.window.has("duel:replay:keep"));
    t.duels(|d, _| d.annotate("and now it is written"));
    assert_eq!(on_disk(&t, &name).entries, replay(&t).record.entries);
}

#[test]
fn a_new_duel_puts_the_replay_away() {
    let mut t = desk();
    t.key("ctrl shift n");
    assert!(!t.window.says("Shuffle and draw") || t.duel().replay.is_some(), "the replay stays under the dialog");
    let header = common::table::header(&t.window);
    t.duels(|d, app| d.start(app, &header));
    assert!(t.duel().replay.is_none() && t.window.has("duel:bar:undo"));
}

#[test]
fn a_replay_neither_asks_nor_ends_and_the_table_has_no_command_line() {
    let mut t = Table::desk();
    t.duels(|d, app| d.act(app, &[DuelAction::Concede(action::Concede { seat: 1 })], Some(1)));
    assert!(t.window.mentions("wins the duel"));
    t.duels(|d, app| assert!(d.save_replay(app, "Ended")));
    t.duels(|d, _| d.open_replay(&format!("r{MOMENT}"), Some(usize::MAX)));
    assert_eq!(at(&t), steps(&t), "held to its length");
    assert!(!t.window.mentions("wins the duel"));
    for press in ["m", "z", "slash", "ctrl l", "ctrl enter"] {
        t.key(press);
        assert!(t.duel().spot.open.is_none() && t.duel_writing().is_none(), "{press} opens nothing");
    }
    t.duels(|d, _| d.open_spotlight("z", Mode::Typing));
    assert!(t.duel().spot.open.is_none());
    assert!(!t.note().contains("not in this version yet"));
}

#[test]
fn the_command_line_and_the_replays_bar_never_have_the_keys_together() {
    let mut t = desk();
    t.duels(|d, _| d.close_replay());
    t.spot_types("z");
    assert!(t.duel().spot.open.is_some(), "with no replay a letter opens it");
    let id = replay_kept(&t);
    // A replay opened under a line half typed: the line was for the duel in play.
    assert!(t.duels(|d, _| d.open_replay(&id, None)));
    assert!(t.duel().spot.open.is_none() && t.duel_writing().is_none());
    let was = at(&t);
    t.key("right");
    assert!(at(&t) > was, "the arrows are the replay's");
    t.key("space");
    assert_ne!(replay(&t).playing, 0, "and Space plays it");
    t.key("space");
    t.duels(|d, _| d.close_replay());
    assert!(t.duel().spot.open.is_none(), "and the line does not come back by itself");
    t.key("slash");
    assert_eq!(t.duel_writing().as_deref(), Some(""));
}

/// The replay in the folder, by its id.
fn replay_kept(t: &Table) -> String {
    files(t).first().and_then(|f| f.strip_suffix(".json")).expect("a replay").to_string()
}

// ---- on every screen

#[test]
fn the_bar_and_the_library_stand_inside_every_window() {
    let sizes = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
    ];
    for (form, size, density) in sizes {
        let mut t = watching(Table::new(form, size, density), "The long one");
        let mut names: Vec<String> = Vec::new();
        for (press, at) in t.window.hands.page.presses() {
            if press.name.starts_with("duel:replay:") {
                assert!(
                    at[0] >= 0.0 && at[2] <= size.0 as f32 + 0.5 && at[3] <= size.1 as f32,
                    "{} {at:?}",
                    press.name
                );
                assert!(at[2] > at[0] && at[3] > at[1], "{} is there", press.name);
                names.push(press.name.clone());
            }
        }
        for name in ["note", "cut", "branch", "close", "play", "back", "on"] {
            assert!(names.iter().any(|n| *n == format!("duel:replay:{name}")), "{form:?}: {name} of {names:?}");
        }
        let felt = t.felt();
        let [_, _, _, foot] = t.window.hands.page.whole(TIMELINE).expect("a timeline");
        assert!((felt[1] - foot).abs() <= 1.0, "the table starts where the bar ends");
        if form.touch() {
            t.tap("duel:replay:on");
        } else {
            t.click("duel:replay:on");
        }
        stands_as_folded(&t);
        if form.touch() {
            t.tap("duel:replay:close");
        } else {
            t.click("duel:replay:close");
        }
        assert!(t.duel().replay.is_none());
    }
}

#[test]
fn a_phone_finds_the_library_in_the_table_menu() {
    let mut t = Table::phone();
    t.tap("duel:bar:table");
    t.choose("Replays\u{2026}");
    assert!(t.window.says("Keep the duel"));
}
