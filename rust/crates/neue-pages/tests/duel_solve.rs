//! Solve this turn on the duel page: searched off the frame's thread over a fork as the turn's player sees it, its line opened as
//! an unsaved replay and never played on the duel in play.

mod common;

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
    t.duels(|d, app| assert!(d.open_replay(app, &id, Some(0))));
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
    assert!(t.window.mentions("Searching every line the written effects allow"));
    t.click("duel:solve:stop");
    searched(&mut t);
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
    t.key("alt s");
    assert!(t.window.says("It is Robin's turn, and its hand is its own."), "{:?}", t.window.said());
    t.key("escape");
    t.duels(|d, app| d.swap(app));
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
