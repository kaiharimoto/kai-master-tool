//! Replays on the duel page: a duel kept and watched again, stepped, scrubbed and played either way, edited, noted and
//! played on from, the library that holds them, and what cannot be read left as it is.

use neue_pages_common as common;

use common::table::{MOMENT, NAMES, Table, onto, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::folds::DuelFolds;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, DuelRecord};
use neue_core::duel::replay::replays::{self, ReplayUnit};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::text::spotlight::Mode;
use neue_core::duel::verbs::DuelVerb;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages::duel::duels::Aim;
use neue_pages::pages::duel::replays::{Library, Replay};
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

/// A year's replays are a second or more of a slow computer's work: the page of them stands at once, and they come to it.
#[test]
fn a_long_library_is_read_away_from_the_window() {
    let mut t = desk();
    t.duels(|d, _| d.close_replay());
    let record = std::fs::read(folder(&t).join("replays").join(format!("r{MOMENT}.json"))).expect("the replay's file");
    for n in 0..40 {
        std::fs::write(folder(&t).join("replays").join(format!("again{n}.json")), &record).expect("written");
    }
    std::fs::write(folder(&t).join("replays").join("broken.json"), "{ not a replay").expect("written");
    t.duels(|d, _| d.library = Library::default());
    t.click("duel:bar:replays");
    if t.duel().library.is_reading() {
        assert!(!t.window.mentions("No replays yet"), "nobody is told there are none before they were looked for");
        assert!(t.window.says("Keep the duel"), "and the duel in play may be kept meanwhile");
    }
    common::bench::until(&mut t, "the library", |t| !t.duel().library.is_reading());
    assert_eq!((t.duel().library.replays.len(), t.duel().library.unread), (41, 1));
    assert!(t.window.says("The long one") && !t.window.mentions("Reading the replays"));
    // Read once, it is there the next time without a wait.
    t.key("escape");
    t.click("duel:bar:replays");
    assert!(!t.duel().library.is_reading());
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
        let [_, top, right, foot] = t.window.hands.page.whole(TIMELINE).expect("a timeline");
        if form == (Form::Phone { tall: false }) {
            // Lying down it stands beside the zones, in the card's column.
            assert!(felt[1] < top && right < f32::midpoint(felt[0], felt[2]), "beside the zones: {felt:?}, {right}");
        } else {
            assert!((felt[1] - foot).abs() <= 1.0, "the table starts where the bar ends");
        }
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

// ---- what it leaves and what it finds

/// Nothing of what was in the hand when a replay is opened, put away or played on from is still there after.
#[test]
fn the_table_changes_hands_with_nothing_in_them() {
    let mut t = desk();
    let laden = |t: &mut Table| {
        let uid = t.state().seat(0).expect("a seat").hand[0];
        t.duels(|d, _| {
            d.attacking = Some(uid);
            d.selection = vec![uid];
            d.strip = Some((0, PileKind::Gy));
        });
    };
    let bare = |t: &Table| {
        let d = t.duel();
        assert!(d.attacking.is_none() && d.selection.is_empty() && d.strip.is_none() && d.placed.is_none());
    };
    let id = format!("r{MOMENT}");
    laden(&mut t);
    let turn = t.duel().turn();
    t.duels(|d, _| assert!(d.open_replay(&id, Some(3))));
    bare(&t);
    assert_ne!(t.duel().turn(), turn, "it is another table");
    let turn = t.duel().turn();
    t.duels(|d, _| d.seek(3));
    assert_eq!(t.duel().turn(), turn, "and the same one where it does not move");
    t.duels(|d, _| d.seek(4));
    assert_ne!(t.duel().turn(), turn);
    let turn = t.duel().turn();
    t.duels(|d, _| d.annotate("said"));
    assert_ne!(t.duel().turn(), turn);
    laden(&mut t);
    let game = t.duel().game.clone().expect("a duel");
    t.duels(|d, _| assert!(d.open_game("A line", &game)));
    bare(&t);
    let turn = t.duel().turn();
    t.duels(|d, _| d.close_replay());
    assert_ne!(t.duel().turn(), turn);
    let turn = t.duel().turn();
    t.duels(|d, _| d.close_replay());
    assert_eq!(t.duel().turn(), turn, "there was none");
    t.duels(|d, _| assert!(d.open_replay(&id, Some(5))));
    laden(&mut t);
    t.duels(|d, app| d.branch(app));
    let d = t.duel();
    assert!(d.attacking.is_none() && d.selection.is_empty());
}

#[test]
fn a_card_just_put_down_offers_no_zones_in_a_replay_opened_over_it() {
    let mut t = desk();
    t.duels(|d, _| d.close_replay());
    let uid = t.held(0, true, 0);
    let aim = Aim::default();
    t.duels(|d, app| d.verb(app, uid, DuelVerb::Summon, aim));
    assert!(t.duel().placed.is_some());
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), None)));
    assert!(t.duel().placed.is_none());
}

/// A replay with a token made in it cut out, so what was done to the token no longer fits.
fn struck() -> Table {
    let mut t = Table::desk();
    t.played("token sheep");
    let sheep = (0..5).find_map(|i| t.zone(0, ZoneKind::Monster, i)).expect("the token");
    let made = t.entries();
    t.put(sheep, zone(0, ZoneKind::Monster, 4));
    let mut t = watching(t, "Of a token");
    t.duels(|d, _| d.seek(made));
    t.duels(|d, _| d.delete_step());
    t
}

/// A replay a step was cut from, opened again: what no longer fits is known from its file, and its marks are its own.
#[test]
fn what_no_longer_fits_is_known_when_it_is_opened() {
    let mut t = struck();
    let (refused, marks) = (replay(&t).refused.clone(), replay(&t).marks.clone());
    assert!(!refused.is_empty() && !marks.is_empty());
    t.duels(|d, _| d.close_replay());
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), None)));
    assert_eq!((&replay(&t).refused, &replay(&t).marks), (&refused, &marks));
    assert_eq!(marks, replays::marks(&replay(&t).record.entries));
}

/// The step cut is the gesture just played, every entry of it and no other.
#[test]
fn the_step_cut_is_the_one_just_played() {
    let mut t = desk();
    let entries = replay(&t).record.entries.clone();
    // The clock stands: each kept is a file of its own under the next moment (B1269).
    for (own, to) in [(MOMENT + 1, 4), (MOMENT + 2, 7), (MOMENT + 3, 9)] {
        t.duels(|d, _| d.close_replay());
        t.duels(|d, app| assert!(d.save_replay(app, "Again")));
        t.duels(|d, _| assert!(d.open_replay(&format!("r{own}"), Some(to))));
        let from = replays::previous(&entries, to, ReplayUnit::Group);
        t.duels(|d, _| d.delete_step());
        let kept: Vec<_> = entries[..from].iter().chain(&entries[to..]).map(|e| e.action.clone()).collect();
        let left: Vec<_> = replay(&t).record.entries.iter().map(|e| e.action.clone()).collect();
        assert_eq!((left, at(&t)), (kept, from), "cut at {to}");
    }
    t.key("home");
    let n = steps(&t);
    t.duels(|d, _| d.delete_step());
    assert_eq!(steps(&t), n, "at the start there is none");
    t.duels(|d, _| d.annotate(" \n "));
    assert_eq!(steps(&t), n, "and nothing written is no note");
}

/// A move the table refuses is said, and neither the replay nor its file has it.
#[test]
fn a_move_that_does_not_fit_is_not_put_in() {
    let mut t = desk();
    t.key("end");
    let (n, name) = (steps(&t), format!("r{MOMENT}.json"));
    let was = on_disk(&t, &name).entries;
    let stands = t.zone(0, ZoneKind::Monster, 1).expect("the monster");
    let theirs = t.held(1, true, 0);
    let put = |uid| action::Move { uid, to: zone(1, ZoneKind::Monster, 1), pos: None, how: None, over: false };
    for uid in [theirs, i32::MAX] {
        t.window.hands.app.notes = neue_pages::shell::Notes::default();
        assert!(!t.duels(|d, app| d.act(app, &[DuelAction::Move(put(uid))], Some(1))), "{uid} over {stands}");
        assert!(!t.note().is_empty());
        assert_eq!((steps(&t), at(&t)), (n, n));
        assert_eq!(on_disk(&t, &name).entries, was);
    }
}

/// How the library names what it finds: by its name, its decks or its players, whatever of them is there.
#[test]
fn a_replay_is_listed_by_what_it_has() {
    let mut t = Table::desk();
    play(&mut t);
    t.duels(|d, app| assert!(d.save_replay(app, " \t")));
    assert_eq!(t.duel().library.replays[0].name, "Duel of 15 Jan, 08:00", "a blank name is none");
    let of = |t: &Table| on_disk(t, &format!("r{MOMENT}.json"));
    let write = |t: &Table, id: &str, name: &str, decks: [&str; 2], saved: i64| {
        let mut r = of(t);
        (r.name, r.saved) = (name.into(), saved);
        for (seat, deck) in r.header.seats.iter_mut().zip(decks) {
            seat.deck_name = deck.into();
        }
        std::fs::write(folder(t).join("replays").join(format!("{id}.json")), DuelCodec::encode(&r).expect("text"))
            .expect("written");
    };
    write(&t, "one", "  ", ["Paper Comet", " "], 1);
    write(&t, "two", "Named", [" ", "  "], 2);
    write(&t, "three", "Undated", ["Paper Comet", "Tin Harbour"], 0);
    t.duels(|d, _| d.load_replays());
    let row = |id: &str| t.duel().library.replays.iter().find(|r| r.id == id).expect("listed").clone();
    assert_eq!(
        (row("one").name.as_str(), row("one").decks.as_str(), row("one").saved),
        ("Untitled duel", "Paper Comet", 1)
    );
    assert_eq!((row("two").decks, row("two").saved), (format!("{} v {}", NAMES[0], NAMES[1]), 2));
    let three = row("three");
    assert_eq!(three.decks, "Paper Comet v Tin Harbour");
    let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a time").as_millis();
    assert!((i128::from(three.saved) - i128::try_from(day).expect("a time")).abs() < 600_000, "its file's own day");
    t.duels(|d, _| assert!(d.open_replay("one", None)));
    assert!(t.window.says("Untitled duel"), "{:?}", t.window.said());
    // One is let go of: the others stay, and the one on the table with them.
    t.duels(|d, _| d.delete_replay("two"));
    assert_eq!(replay(&t).id, "one");
    let left: Vec<String> = t.duel().library.replays.iter().map(|r| r.id.clone()).collect();
    assert_eq!(left.len(), 3);
    assert!(!left.contains(&"two".to_string()) && left[..2].contains(&"three".to_string()), "{left:?}");
}

/// Kept as it stands when it is kept; and a replay already in the library is not dated again.
#[test]
fn a_line_kept_is_dated_by_its_keeping() {
    let mut t = Table::desk();
    play(&mut t);
    let game: DuelGame = t.duel().game.clone().expect("a duel");
    t.duels(|d, _| assert!(d.open_game("A line", &game)));
    let id = replay(&t).id.clone();
    t.pass(2_000);
    t.duels(|d, _| d.keep_open());
    assert_eq!(on_disk(&t, &format!("{id}.json")).saved, MOMENT + 2_000);
    assert_eq!(t.duel().library.replays.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), [id.as_str()]);
    t.pass(2_000);
    t.duels(|d, _| d.keep_open());
    assert_eq!(on_disk(&t, &format!("{id}.json")).saved, MOMENT + 2_000);
}

/// A folder that takes nothing: that is said, and nothing is lost of what is on the screen.
#[test]
fn a_replay_that_cannot_be_written_or_let_go_is_said() {
    let mut t = Table::desk();
    std::fs::create_dir_all(folder(&t)).expect("a folder");
    std::fs::write(folder(&t).join("replays"), "a file where the folder goes").expect("written");
    assert!(!t.duels(|d, app| d.save_replay(app, "Kept?")));
    assert!(t.note().starts_with("The replay could not be kept: "), "{}", t.note());
    std::fs::remove_file(folder(&t).join("replays")).expect("removed");
    let there = folder(&t).join("replays").join("odd.json");
    std::fs::create_dir_all(there.join("inside")).expect("a folder of that name");
    t.duels(|d, _| d.delete_replay("odd"));
    assert!(t.note().starts_with("That replay could not be deleted: "), "{}", t.note());
    assert!(there.exists());
}

/// Where the folder will not say of any name whether it is free, one is looked for no longer than it takes to see that (B1422).
#[cfg(unix)]
#[test]
fn a_replay_where_nothing_can_be_looked_at_is_refused_and_not_looked_for_without_end() {
    let mut t = Table::desk();
    std::fs::create_dir_all(folder(&t)).expect("a folder");
    let elsewhere = tempfile::tempdir().expect("another folder");
    std::os::unix::fs::symlink(elsewhere.path(), folder(&t).join("replays")).expect("linked");
    assert!(!t.duels(|d, app| d.save_replay(app, "Kept?")));
    assert!(t.note().starts_with("The replay could not be kept: "), "{}", t.note());
    assert_eq!(std::fs::read_dir(elsewhere.path()).expect("listed").count(), 0);
}

/// The library's field: what is written there is kept under it, and the next begins empty.
#[test]
fn the_librarys_field_takes_the_keys_until_they_go_elsewhere() {
    let mut t = Table::desk();
    play(&mut t);
    t.click("duel:bar:replays");
    t.window.hands.app.go(PageId::Duel, Some("replays".into()));
    t.window.settled();
    t.key("escape");
    assert!(!t.window.hands.app.dialog_open(), "it opens once");
    t.click("duel:bar:replays");
    t.window.typed("nobody");
    assert!(!t.window.says("nobody"), "nothing is written before the field is pressed");
    t.click("duel:library:name");
    t.window.typed("One");
    t.window.key("left");
    t.window.typed("x");
    assert!(t.window.says("Onxe"), "{:?}", t.window.said());
    t.window.key("enter");
    assert_eq!(t.duel().library.replays[0].name, "Onxe");
    assert!(
        !t.window.says("Onxe") || t.window.said().iter().filter(|w| *w == "Onxe").count() == 1,
        "the field is empty"
    );
    // The keys stay in it for the next.
    t.pass(1_000);
    t.window.typed("Two");
    t.window.key("enter");
    assert_eq!(t.duel().library.replays[0].name, "Two");
    t.pass(1_000);
    t.window.typed("Three");
    t.click("duel:library:keep");
    assert_eq!(t.duel().library.replays[0].name, "Three");
    t.window.typed("later");
    assert!(!t.window.says("later"), "a press elsewhere lets the keys go");
    // What the dialog has to say is said over it.
    let id = t.duel().library.replays[0].id.clone();
    std::fs::write(folder(&t).join("replays").join(format!("{id}.json")), "{").expect("written");
    t.click(&format!("duel:library:watch:{id}"));
    assert_eq!(t.note(), "That replay could not be read");
    assert!(t.window.says("Keep the duel"), "and the library stays");
}

/// The bar's own buttons, each as the one before left it.
#[test]
fn the_bars_presses_do_no_more_than_they_say() {
    let mut t = desk();
    let first = at(&t);
    for name in ["note", "note:field"] {
        t.click(&format!("duel:replay:{name}"));
        assert_eq!((at(&t), t.duel().replay.is_some()), (first, true));
    }
    let field = t.window.hands.page.whole("duel:replay:note:field").expect("the note's field");
    assert_eq!(((field[2] - field[0]).round()) as i32, 220);
    t.window.key("escape");
    t.click("duel:replay:backwards");
    assert_eq!(replay(&t).playing, -1);
    t.click("duel:replay:play");
    assert_eq!(replay(&t).playing, 1);
    t.click("duel:replay:play");
    assert_eq!(replay(&t).playing, 0);
    t.click("duel:replay:speed:2");
    assert_eq!((replay(&t).speed, replay(&t).playing), (2.0, 0));
}

// ---- the timeline as it is drawn

/// How tall the darkness is in the column of pixels at `x` of the timeline, from its foot, the baseline left out.
fn tall(t: &Table, drawn: &[u8], x: f32, dark: u8) -> i32 {
    let [_, top, _, foot] = t.window.hands.page.whole(TIMELINE).expect("a timeline").map(|v| v.round() as i32);
    let (x, width) = (x.round() as i32, t.window.hands.size.0);
    let at = |x: i32, y: i32| drawn[((y * width + x) * 4) as usize];
    (top..foot - 1).rev().take_while(|y| at(x - 1, *y).min(at(x, *y)) <= dark).count() as i32
}

/// A step struck out is a shorter tick than one that fits, the table's own have none, and what is played is ink.
#[test]
fn each_step_is_a_tick_of_its_kind() {
    let mut t = struck();
    t.duels(|d, _| d.seek(usize::MAX));
    let (n, refused) = (steps(&t), replay(&t).refused.clone());
    let [left, top, right, foot] = t.window.hands.page.whole(TIMELINE).expect("a timeline");
    let step = (right - left) / n as f32;
    let base = foot - top;
    let entries = replay(&t).record.entries.clone();
    let mut kinds = [0; 3];
    let drawn = t.window.picture();
    for (i, e) in entries.iter().enumerate() {
        let x = left + (i as f32 + 0.5) * step;
        let high = tall(&t, &drawn, x, 200);
        let i = i32::try_from(i).expect("a few");
        let (kind, part) = match (e.seat, refused.contains(&i)) {
            (None, _) => (0, 0.0),
            (Some(_), true) => (1, 0.2),
            (Some(_), false) => (2, 0.35),
        };
        kinds[kind] += 1;
        assert!((high as f32 - part * base).abs() <= 2.0, "step {i}: {high} of {base}, {part}");
    }
    assert!(kinds.iter().all(|k| *k > 0), "{kinds:?}");
    // Where the replay stands is a line as tall as the whole of it, and a step not played is quiet.
    t.duels(|d, _| d.seek(3));
    let drawn = t.window.picture();
    assert!(tall(&t, &drawn, left + 3.0 * step, 60) as f32 >= base - 3.0);
    let last = left + (n as f32 - 0.5) * step;
    assert_eq!(tall(&t, &drawn, last, 40), 0, "quiet, not ink");
    assert!(tall(&t, &drawn, last, 200) > 0);
}

/// The replay's turns and its notes on the timeline: a turn a line from top to foot, a note a small square at the top.
#[test]
fn turns_and_notes_stand_on_the_timeline() {
    let mut t = desk();
    t.duels(|d, _| d.seek(9));
    t.duels(|d, _| d.annotate("said"));
    t.duels(|d, _| d.seek(0));
    let n = steps(&t);
    let [left, top, right, foot] = t.window.hands.page.whole(TIMELINE).expect("a timeline");
    let step = (right - left) / n as f32;
    let (drawn, width) = (t.window.picture(), t.window.hands.size.0);
    let dark = |x: f32, y: f32| drawn[((y.round() as i32 * width + x.round() as i32) * 4) as usize] < 200;
    let marks = replay(&t).marks.clone();
    let of = |kind: &str| -> Vec<f32> {
        marks.iter().filter(|m| m.kind == kind).map(|m| left + m.at as f32 * step).collect()
    };
    assert!(!of(replays::Mark::TURN).is_empty() && of(replays::Mark::NOTE).len() == 1);
    for x in of(replays::Mark::TURN).into_iter().filter(|x| *x > left + 4.0) {
        assert!(dark(x, top + 3.0) && dark(x, f32::midpoint(top, foot)) && !dark(x + 2.4, top + 3.0), "a turn at {x}");
    }
    for x in of(replays::Mark::NOTE) {
        assert!([-2.0, 0.0, 2.0].iter().all(|by| dark(x + by, top + 3.0)), "a note at {x}");
        assert!(!dark(x + 4.5, top + 3.0) && !dark(x - 1.5, top + 7.5));
    }
}

/// On a phone the bar has Keep where the replay is not kept, and a note being written has the row to itself.
#[test]
fn a_phones_bar_keeps_and_writes() {
    let mut t = watching(Table::phone(), "On the phone");
    assert!(!t.window.has("duel:replay:keep") && t.window.has("duel:replay:cut"));
    t.tap("duel:replay:note");
    assert!(!t.window.has("duel:replay:cut"), "the field has the row");
    let field = t.window.hands.page.whole("duel:replay:note:field").expect("the note's field");
    assert!(field[2] - field[0] > 1_000.0, "{field:?}");
    let game = t.duel().game.clone().expect("a duel");
    t.duels(|d, _| assert!(d.open_game("A line", &game)));
    assert!(t.window.has("duel:replay:keep"));
}

/// The library says what each review found, one stopped part way and one of an edited replay among them.
#[test]
fn the_library_says_how_each_review_stands() {
    let mut t = Table::desk();
    play(&mut t);
    let text = {
        t.duels(|d, app| assert!(d.save_replay(app, "Kept")));
        std::fs::read_to_string(folder(&t).join("replays").join(format!("r{MOMENT}.json"))).expect("a replay")
    };
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    for dir in ["replays", "coach"] {
        std::fs::create_dir_all(folder(&t).join(dir)).expect("a folder");
    }
    for (id, more) in [("a", r#""complete": true"#), ("b", r#""complete": false"#), ("c", r#""steps": 99"#)] {
        std::fs::write(folder(&t).join("replays").join(format!("{id}.json")), &text).expect("written");
        let book = format!(r#"{{"replay": "{id}", "version": "search-v0", {more}, "decisions": []}}"#);
        std::fs::write(folder(&t).join("coach").join(format!("{id}.json")), book).expect("written");
    }
    t.click("duel:bar:replays");
    let said: Vec<String> = t.window.said().into_iter().filter(|w| w.starts_with("Reviewed: ")).collect();
    assert_eq!(said.len(), 3, "{said:?}");
    assert_eq!(said.iter().filter(|w| w.ends_with(" (stopped part way)")).count(), 1);
    assert_eq!(said.iter().filter(|w| w.ends_with(" (edited since: review it again)")).count(), 1);
}

/// Two people's duel still going is kept by nobody, and says why.
#[test]
fn a_duel_of_two_people_says_why_it_is_not_kept() {
    let mut t = Table::desk();
    t.duels(|d, _| d.net.role = Some(neue_pages::pages::duel::net::Role::Host));
    assert!(!t.duels(|d, app| d.save_replay(app, "Mine")));
    assert!(!t.note().is_empty() && files(&t).is_empty(), "{}", t.note());
}

/// B1811: a note put into a kept replay while the disk refused was tried once and never again, and the close said that all was kept.
#[test]
fn an_edit_of_a_replay_that_was_refused_is_written_once_it_can_be() {
    for closes in [false, true] {
        let mut t = Table::desk();
        t.duels(|d, app| assert!(d.save_replay(app, "Kept")));
        let name = files(&t).remove(0);
        let id = name.trim_end_matches(".json").to_string();
        t.duels(|d, _| assert!(d.open_replay(&id, None)));
        let replays = t.window.dir.path().join("data").join("duel").join("replays");
        let away = replays.with_extension("away");
        std::fs::rename(&replays, &away).expect("away");
        std::fs::write(&replays, "a file in its place").expect("written");
        t.duels(|d, _| d.annotate("remember this"));
        assert!(t.duel().unsaved() && !t.duels(|d, _| d.close()), "it is kept nowhere");
        // Put away and opened again, it still has the note.
        t.duels(|d, _| d.close_replay());
        t.duels(|d, _| assert!(d.open_replay(&id, None)));
        let noted = |record: &DuelRecord| DuelCodec::encode(record).expect("it writes").contains("remember this");
        assert!(noted(&replay(&t).record));
        std::fs::remove_file(&replays).expect("gone");
        std::fs::rename(&away, &replays).expect("back");
        assert!(!noted(&on_disk(&t, &name)));
        if closes {
            assert!(t.duels(|d, _| d.close()));
        } else {
            t.duels(|d, _| d.close_replay());
        }
        assert!(noted(&on_disk(&t, &name)) && !t.duel().unsaved());
    }
}

/// B1810: the folder refused the replay and the next duel was dealt all the same: the one that was played was in no file any more.
/// It stays until it can be kept, or until the person lets it go.
#[test]
fn a_duel_that_cannot_be_kept_keeps_its_place_until_it_is_let_go() {
    let life = |by: i32| DuelAction::Lp(action::Lp { seat: 0, delta: by, set: None });
    let begins = |t: &mut Table, id: &str| {
        let header = DuelHeader { id: id.into(), ..t.duel().game.as_ref().expect("a duel").header.clone() };
        t.duels(|d, app| d.start(app, &header));
        t.window.settled();
    };
    let on = |t: &Table| t.duel().game.as_ref().expect("a duel").header.id.clone();
    let mut t = Table::desk();
    t.duels(|d, app| d.act(app, &[life(-300)], Some(0)));
    let was = on(&t);
    let replays = t.window.dir.path().join("data").join("duel").join("replays");
    let _ = std::fs::remove_dir_all(&replays);
    std::fs::write(&replays, "a file in its place").expect("written");
    begins(&mut t, "another");
    assert_eq!((on(&t), t.state().seats[0].lp), (was.clone(), 7_700));
    assert!(t.note().starts_with("The duel on the table could not be kept: "), "{}", t.note());
    assert!(t.window.says("Let it go"), "{:?}", t.window.said());
    // There is room again: it is kept, and the next is dealt. The note goes with what it said.
    std::fs::remove_file(&replays).expect("gone");
    begins(&mut t, "another");
    assert_eq!((on(&t).as_str(), files(&t).len()), ("another", 1));
    assert!(!t.window.says("Let it go"), "{:?}", t.window.said());
    // Refused once more, and let go: what waited is dealt.
    t.duels(|d, app| d.act(app, &[life(-400)], Some(0)));
    std::fs::remove_dir_all(&replays).expect("gone");
    std::fs::write(&replays, "a file in its place").expect("written");
    begins(&mut t, "a third");
    assert_eq!(on(&t), "another");
    t.click("shell:note");
    assert_eq!(on(&t), "a third");
}

/// A what if that waited for the table is the one that was asked for, whichever replay is open once the duel there is let go.
#[test]
fn a_what_if_that_waited_is_the_one_asked_for() {
    let life = |by: i32| DuelAction::Lp(action::Lp { seat: 0, delta: by, set: None });
    let mut t = Table::desk();
    for by in [-100, -2_000] {
        t.duels(|d, app| d.act(app, &[life(by)], Some(0)));
        assert!(t.duels(|d, app| d.save_replay(app, "One of two")));
        t.pass(1_000);
    }
    t.duels(|d, app| d.act(app, &[life(-300)], Some(0)));
    let (kept, replays) = (files(&t), folder(&t).join("replays"));
    let [early, late] = &kept[..] else { panic!("two replays: {kept:?}") };
    t.duels(|d, _| assert!(d.open_replay(early.trim_end_matches(".json"), None)));
    t.duels(|d, _| d.seek(usize::MAX));
    std::fs::rename(&replays, folder(&t).join("aside")).expect("moved");
    std::fs::write(&replays, "a file in its place").expect("written");
    t.duels(|d, app| d.branch(app));
    assert!(t.window.says("Let it go"), "{:?}", t.window.said());
    std::fs::remove_file(&replays).expect("gone");
    std::fs::rename(folder(&t).join("aside"), &replays).expect("back");
    t.duels(|d, _| assert!(d.open_replay(late.trim_end_matches(".json"), None)));
    t.click("shell:note");
    assert!(t.duel().replay.is_none() && t.duel().game.as_ref().is_some_and(|g| g.header.created > 0));
    assert_eq!(t.state().seats[0].lp, 7_900, "as the first of the two stood");
}

/// Another duel over the one on the table keeps the one that was there as a replay (B172).
#[test]
fn the_duel_another_takes_the_place_of_is_kept() {
    let mut t = Table::desk();
    // By the same header each time: one that is dealt anew is another duel all the same (B1705).
    let again = |t: &mut Table| {
        let header = t.duel().game.as_ref().expect("a duel").header.clone();
        t.duels(|d, app| d.start(app, &header));
    };
    // Dealt and not played: nothing to keep.
    again(&mut t);
    assert!(files(&t).is_empty());
    let life = |by: i32| DuelAction::Lp(action::Lp { seat: 0, delta: by, set: None });
    t.duels(|d, app| d.act(app, &[life(-300)], Some(0)));
    again(&mut t);
    assert_eq!(files(&t).len(), 1);
    let kept = DuelGame::of(&on_disk(&t, &files(&t)[0])).expect("a duel");
    assert_eq!(kept.state.seats[0].lp, 7_700);
    // One kept by hand is not kept twice, and one beside a file of its name writes over none.
    t.pass(50);
    t.duels(|d, app| d.act(app, &[life(-500)], Some(0)));
    assert!(t.duels(|d, app| d.save_replay(app, "Mine")));
    again(&mut t);
    assert_eq!(files(&t).len(), 2);
    t.duels(|d, app| d.act(app, &[life(-700)], Some(0)));
    again(&mut t);
    assert_eq!(files(&t).len(), 3);
    // A what-if takes its place too, and one not played on is nothing to keep.
    t.duels(|d, app| d.act(app, &[life(-900)], Some(0)));
    assert!(t.duels(|d, _| d.open_replay(&format!("r{MOMENT}"), None)));
    t.duels(|d, app| d.branch(app));
    assert_eq!(files(&t).len(), 4);
    again(&mut t);
    assert_eq!(files(&t).len(), 4);
}
