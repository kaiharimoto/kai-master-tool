//! Solve this turn on the duel page: searched off the frame's thread over a fork as the turn's player sees it, its line opened as
//! an unsaved replay and never played on the duel in play.

use neue_pages_common as common;

use common::bench::{self, desk, effects, until};
use common::table::{Table, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::ai::brief;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::search::ladder::bench as cards;
use neue_core::duel::search::turn_search::Settings;
use neue_core::duel::search::turn_solve;
use neue_core::duel::search::turn_value::TurnValue;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_pages::builder::Form;
use neue_pages::shell::PageId;

fn searched(t: &mut Table) {
    until(t, "the solver's answer", |t| !t.duel().solver.running());
}

/// The search opened by its key, and its end waited for.
fn solved(t: &mut Table) {
    t.key("alt s");
    assert!(t.window.says("Solve this turn"), "{:?}", t.window.said());
    searched(t);
}

#[test]
fn it_says_the_best_turn_the_written_effects_allow() {
    let mut t = desk(7);
    let game = t.duel().game.clone().expect("a duel");
    solved(&mut t);
    let by = Provenance { by: Provenance::TABLE.into(), ..Provenance::default() };
    let own = turn_solve::solve(&game, 0, &cards::kit(), brief::SELF, Settings::default(), Some(&by)).expect("a turn");
    let found = t.duel().solver.found.clone().expect("found");
    assert!(own.result.steps.len() > 2, "a turn with something in it: {:?}", found.line);
    assert_eq!(found.comes_to, TurnValue::words(own.result.parts.as_ref().expect("measured")));
    assert_eq!(found.counted, (own.result.moves, own.result.positions));
    assert_eq!(found.complete, own.result.complete);
    let said = t.window.said();
    for words in ["It comes to", "The line", "01", found.comes_to.as_str(), found.line[0].as_str()] {
        assert!(said.iter().any(|s| s == words), "{words:?} in {said:?}");
    }
    let (moves, tables) = found.counted;
    assert!(t.window.mentions(&format!(" \u{b7} {moves} moves \u{b7} {tables} tables")));
    assert!(t.window.has("duel:solve:play") && t.window.has("duel:solve:again") && !t.window.has("duel:solve:stop"));
}

#[test]
fn its_line_is_a_replay_of_a_fork_and_the_duel_in_play_is_untouched() {
    let mut t = desk(7);
    let log = t.log();
    solved(&mut t);
    let found = t.duel().solver.found.clone().expect("found");
    t.click("duel:solve:play");
    assert!(!t.window.says("Solve this turn"));
    assert!(t.window.says("Solved: turn 1"), "{:?}", t.window.said());
    let r = t.duel().replay.as_ref().expect("a replay");
    assert!(!r.kept && r.record.header.id == "solve-bench" && r.record.header.start.is_some());
    assert_eq!(t.log(), log);
    let dir = t.window.dir.path().join("data").join("duel");
    assert!(!dir.join("replays").exists(), "nothing is kept of it");
    // It stands at the deal and its line is ahead of it, each step taken by the table.
    t.key("end");
    let r = t.duel().replay.as_ref().expect("a replay");
    assert!(r.refused.is_empty() && r.at == r.record.entries.len() && r.at > 0);
    assert!(t.duel().solver.found.is_none(), "the solver is done with");
    assert_eq!(found.turn, 1);
    t.key("escape");
    assert_eq!(t.log(), log);
}

#[test]
fn it_is_asked_from_the_menu_and_from_a_replays_step() {
    let mut t = desk(7);
    t.click("duel:bar:table");
    t.choose("Solve this turn\u{2026}");
    assert!(t.window.says("Solve this turn"));
    searched(&mut t);
    t.click("duel:solve:close");
    assert!(!t.window.says("Solve this turn") && t.duel().solver.found.is_none());
    t.duels(|d, app| assert!(d.save_replay(app, "Bench")));
    let id = format!("r{}", common::table::MOMENT);
    t.duels(|d, _| assert!(d.open_replay(&id, Some(0))));
    assert_eq!(
        t.window.why_not("duel:replay:solve").as_deref(),
        Some("A turn is solved from a Main Phase: it is the Draw Phase.")
    );
    t.key("end");
    assert_eq!(t.window.why_not("duel:replay:solve"), None);
    t.click("duel:replay:solve");
    searched(&mut t);
    assert!(t.duel().solver.found.is_some(), "{:?}", t.duel().solver.problem);
    t.key("escape");
    assert!(t.duel().replay.is_some(), "Esc puts the dialog away alone");
    solved(&mut t);
    t.click("duel:solve:play");
    assert_eq!(t.duel().replay.as_ref().map(|r| r.kept), Some(false), "the line stands in the replay's place");
}

#[test]
fn stop_ends_it_with_what_it_has_and_closing_leaves_nothing_running() {
    let mut t = desk(5);
    t.key("alt s");
    // On a computer that stands still for a second a search may be over before it is stopped: it is asked for again.
    for again in 0..20 {
        if t.duel().solver.running() {
            assert!(t.window.mentions("Searching every line the written effects allow"));
            t.click("duel:solve:stop");
        }
        searched(&mut t);
        if again == 19 || t.duel().solver.found.as_ref().is_some_and(|found| found.counted.0 < 50_000) {
            break;
        }
        t.click("duel:solve:again");
    }
    let found = t.duel().solver.found.clone().expect("what it had");
    assert!(!found.complete && found.counted.0 < 50_000, "{found:?}");
    assert!(t.window.mentions("The search was cut short"), "{:?}", t.window.said());
    let rests = |t: &Table| t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock);
    assert_eq!(rests(&t), None, "a search that has ended asks for no frame");
    // Asked for again, and the window closed over it.
    t.click("duel:solve:again");
    t.key("escape");
    assert!(!t.duel().solver.running() && !t.window.says("Solve this turn"));
    t.key("alt s");
    t.window.hands.app.go(PageId::Decks, None);
    t.window.settled();
    assert!(!t.duel().solver.running(), "nor does another page leave it running");
}

#[test]
fn it_says_why_a_turn_cannot_be_solved() {
    let mut t = desk(7);
    bench::phase(&mut t, DuelPhase::Battle);
    t.key("alt s");
    assert!(t.window.says("A turn is solved from a Main Phase: it is the Battle Phase."), "{:?}", t.window.said());
    assert!(t.window.why_not("duel:solve:again").is_some() && !t.duel().solver.running());
    t.key("escape");
    t.duels(|d, app| d.act(app, &[DuelAction::Concede(action::Concede { seat: 1 })], Some(1)));
    t.key("alt s");
    assert!(t.window.says("The duel is over."));
    // With only one seat's eyes, the seat across is not solved for: its line would say what it holds.
    let mut t = desk(7);
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.duels(|d, app| d.swap(app));
    t.key("enter");
    t.key("alt s");
    assert!(t.window.says("It is Robin's turn, and its hand is its own."), "{:?}", t.window.said());
    t.key("escape");
    t.duels(|d, app| d.swap(app));
    t.key("enter");
    solved(&mut t);
    assert!(t.duel().solver.found.is_some());
}

#[test]
fn a_solved_line_names_nothing_the_seat_has_not_seen() {
    let mut t = desk(7);
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    // Theirs, one Set and the rest in hand and Deck: the names only they have.
    let hand = t.hand(1);
    let set = neue_core::board::board_card::CardPosition::FaceDownDef;
    let to = zone(1, ZoneKind::Spell, 2);
    let put = action::Move { uid: hand[0], to, pos: Some(set), how: Some("set".into()), over: false };
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::Move(put)], Some(1))));
    let ours: Vec<i32> = cards::decks()[0].main.iter().chain(&cards::decks()[0].extra).copied().collect();
    let hidden: Vec<String> = [hand, t.pile(1, PileKind::Deck)]
        .concat()
        .into_iter()
        .collect::<Vec<_>>()
        .iter()
        .filter(|u| !ours.contains(&t.state().card(**u).expect("a card").code))
        .map(|u| t.name(*u))
        .collect();
    assert!(!hidden.is_empty());
    let silent = |t: &Table, when: &str| {
        let said = t.everything();
        let leaks: Vec<_> = said.iter().filter(|w| hidden.iter().any(|name| w.contains(name.as_str()))).collect();
        assert!(leaks.is_empty(), "{when}: {leaks:?}");
    };
    solved(&mut t);
    silent(&t, "the line");
    t.click("duel:solve:play");
    let steps = t.duel().replay.as_ref().expect("a replay").record.entries.len();
    for at in 0..=steps {
        t.duels(|d, _| d.seek(at));
        silent(&t, "the fork");
    }
    // From the other chair the fork still knows no more than it was made of.
    t.duels(|d, _| d.bottom = 1);
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "all".into());
    silent(&t, "with every card face-up");
}

#[test]
fn a_script_that_is_not_there_or_has_changed_plays_nothing() {
    let line = |change: &dyn Fn(&std::path::Path)| {
        let mut t = desk(7);
        change(&effects(&t));
        solved(&mut t);
        let found = t.duel().solver.found.clone().expect("found");
        (found.line, found.counted.0)
    };
    let whole = line(&|_| {});
    let none = line(&|dir| std::fs::remove_dir_all(dir).expect("removed"));
    assert!(none.1 < whole.1, "with nothing written there is less to search: {none:?}");
    // Each source changed since its script was compiled: the same as none written.
    let changed = line(&|dir| {
        for script in fx_ref::all_scripts() {
            std::fs::write(dir.join(format!("{}.js", script.card)), "// another source").expect("written");
        }
    });
    assert_eq!(changed, none);
    let torn = line(&|dir| {
        for script in fx_ref::all_scripts() {
            std::fs::write(dir.join(format!("{}.json", script.card)), "{ torn").expect("written");
        }
    });
    assert_eq!(torn, none);
}

#[test]
fn the_dialog_fits_a_phone() {
    let mut t = bench::dealt(7, Form::Phone { tall: true }, (1080, 2400), 2.625);
    t.tap("duel:bar:table");
    t.choose("Solve this turn\u{2026}");
    searched(&mut t);
    for (press, at) in t.window.hands.page.presses() {
        if press.name.starts_with("duel:solve:") {
            assert!(at[0] >= 0.0 && at[2] <= 1080.0 && at[3] <= 2400.0, "{} {at:?}", press.name);
        }
    }
    t.tap("duel:solve:play");
    assert!(t.duel().replay.is_some());
}

/// What it finds is made as the table's, on a fork, and read again as it was found.
#[test]
fn a_solved_line_is_the_tables_own_and_reads_as_it_was_found() {
    let mut t = desk(7);
    solved(&mut t);
    let found = t.duel().solver.found.clone().expect("found");
    t.window.is_set(&[("l", "It comes to"), ("t", &found.comes_to), ("lq", "01"), ("t", &found.line[0])]);
    // Asked again it searches from the start, and finds the same.
    t.click("duel:solve:again");
    assert!(t.window.has("duel:solve:stop") && !t.window.has("duel:solve:play"), "{:?}", t.window.said());
    assert!(t.window.mentions("Searching every line"));
    searched(&mut t);
    assert_eq!(t.duel().solver.found.as_ref(), Some(&found));
    // Its key again over the dialog opens no second one.
    t.duels(|_, _| ());
    t.click("duel:solve:play");
    assert!(!t.window.hands.app.dialog_open());
    let r = t.duel().replay.as_ref().expect("a replay");
    let own: Vec<_> = r.record.entries.iter().filter(|e| e.seat == Some(0)).filter_map(|e| e.by.clone()).collect();
    let line = own.iter().filter(|by| by.by == Provenance::TABLE).count();
    assert!(line > 0, "{own:?}");
}

/// What came to nothing, and what could not be made to its end, are said as they are.
#[test]
fn a_line_with_nothing_in_it_and_one_cut_short_are_said_so() {
    let mut t = desk(7);
    solved(&mut t);
    let mut none = t.duel().solver.found.clone().expect("found");
    (none.line, none.plays, none.complete) = (Vec::new(), false, false);
    t.duels(|d, _| d.solver.found = Some(none.clone()));
    t.window.is_set(&[(
        "t",
        "The search was cut short before it found anything better than ending the turn as it stands.",
    )]);
    assert!(t.window.mentions("Not every line searched \u{b7} ") && !t.window.mentions("Nothing is worth doing"));
    assert!(!t.window.has("duel:solve:play") && t.window.has("duel:solve:again"));
    let all = neue_pages::pages::duel::solve::Found { complete: true, ..none.clone() };
    t.duels(|d, _| d.solver.found = Some(all));
    t.window.is_set(&[("t", "Nothing is worth doing: end the turn as it stands.")]);
    let cut = neue_pages::pages::duel::solve::Found {
        line: vec!["Summon the Tall One".into(); 10],
        problem: Some("the table refused it".into()),
        plays: true,
        ..none
    };
    t.duels(|d, _| d.solver.found = Some(cut));
    t.window.is_set(&[("t", "It could not be played out to the end: the table refused it"), ("lq", "10")]);
    assert!(!t.window.mentions("Nothing is worth doing"));
    // Two figures or one, the steps stand in one column.
    let lefts: Vec<f32> = t
        .window
        .hands
        .page
        .readings()
        .into_iter()
        .filter(|r| r.value == "Summon the Tall One")
        .map(|r| r.exact[0])
        .collect();
    assert!(lefts.len() == 10 && lefts.iter().all(|x| (x - lefts[0]).abs() < 0.5), "{lefts:?}");
    // A line that does not read is said, and the dialog stays.
    t.duels(|d, _| d.solver.found.as_mut().expect("it").game = "{".into());
    t.click("duel:solve:play");
    assert!(t.note().starts_with("The line could not be opened: "), "{}", t.note());
    assert!(t.window.says("Solve this turn") && t.duel().replay.is_none());
}

/// The search's end wakes the window, which asks for no frame while it waits.
#[test]
fn a_search_wakes_the_window_when_it_has_something_to_say() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    let mut t = desk(7);
    let woken = Arc::new(AtomicU64::new(0));
    let count = woken.clone();
    t.window.hands.app.waker.bind(move || {
        count.fetch_add(1, Ordering::Relaxed);
    });
    t.window.hands.app.waker.take();
    t.key("alt s");
    let begun = std::time::Instant::now();
    // No tick is given until the waker asks for one, which it may have done before the key's own work was over.
    let mut seen = 0;
    while t.duel().solver.running() {
        assert!(begun.elapsed().as_secs() < 120, "the window was never woken for the end");
        let now = woken.load(Ordering::Relaxed);
        if now != seen {
            seen = now;
            t.window.hands.app.waker.take();
            t.window.hands.dispatch(neue_pages::desk::Input::Tick);
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(t.duel().solver.found.is_some());
}
