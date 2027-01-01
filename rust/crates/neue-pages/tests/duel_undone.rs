//! A table put back by Undo or Redo waits for the person: Ai's seat, the search's or Ai's own, is not cued on it until they have
//! moved or asked it to go on, and nothing it was at for the table before lands there.

use neue_pages_common as common;

use common::ai::{Made, connected};
use common::bench::{self, until};
use common::table::{NAMES, Table};
use neue_core::ai::chat::{ChatTurn, ToolUse};
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::log::DuelGame;
use neue_pages::ai::hands;
use neue_pages::ai::run::Told;
use neue_pages::builder::Form;
use neue_pages::tools::{Caller, Host};

const CUE: &str = "duel:log:cue";
/// After the seat's own name.
const WAITS: &str = " waits for you";

fn seated(player: &str) -> Table {
    plays(bench::desk(7), player)
}

/// Ai's seat at a table, taking its turns by itself.
fn plays(mut t: Table, player: &str) -> Table {
    t.window.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_player = player.into();
        s.duel.ai_plays = true;
        s.duel.ai_seat = 1;
        s.duel.ai_strength = "fast".into();
        s.duel.ai_pace = 0;
    });
    t
}

fn end(t: &mut Table) {
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0)), "{:?}", d.problem));
}

fn loses(t: &mut Table, delta: i32) {
    let lp = DuelAction::Lp(action::Lp { seat: 0, delta, set: None });
    t.duels(|d, app| assert!(d.act(app, &[lp], Some(0)), "{:?}", d.problem));
}

fn game(t: &Table) -> &DuelGame {
    t.duel().game.as_ref().expect("a duel")
}

fn idle(t: &Table) -> bool {
    !t.duel().search.thinking && !t.duel().search.busy()
}

/// Its turn played out, the person passing on each of its links.
fn played_out(t: &mut Table) {
    for _ in 0..60 {
        until(t, "a pass to give, or its turn's end", idle);
        if t.state().turn == 3 {
            return;
        }
        t.duels(|d, app| assert!(d.pass(app)));
    }
    panic!("its turn has no end");
}

/// Back into its turn, or before it.
fn back_to(t: &mut Table, turn: i32) {
    while t.state().turn > turn {
        t.duels(|d, app| d.undo(app));
    }
}

/// Whatever would have been cued has had the time to begin.
fn rests(t: &mut Table) {
    let was = game(t).cursor;
    t.pass(2_000);
    assert!(idle(t), "it is not cued");
    assert_eq!(game(t).cursor, was);
}

/// B1160: End turn pressed twice lost the person a turn, and Undo could never go back past the app's own.
#[test]
fn undo_goes_back_past_the_search_s_turn() {
    let mut t = seated("search");
    end(&mut t);
    played_out(&mut t);
    let mut owed = 0;
    while t.state().turn > 1 {
        let was = game(&t).cursor;
        t.duels(|d, app| d.undo(app));
        assert!(game(&t).cursor < was);
        rests(&mut t);
        owed += usize::from(t.window.mentions(WAITS));
    }
    assert!(owed > 0, "the log's foot says that it waits");
    assert!(!t.window.mentions(WAITS), "and nothing waits on it in the person's own turn");
    end(&mut t);
    played_out(&mut t);
}

#[test]
fn the_search_goes_on_when_the_person_moves_or_asks_it() {
    let mut t = seated("search");
    end(&mut t);
    played_out(&mut t);
    // The step back into its turn is the one that ended it: the turn is its to go on with.
    back_to(&mut t, 2);
    rests(&mut t);
    assert!(t.window.mentions(WAITS), "{:?}", t.window.said());
    t.click(CUE);
    played_out(&mut t);

    back_to(&mut t, 2);
    t.duels(|d, app| d.say(app, "A moment"));
    rests(&mut t);
    assert!(t.window.mentions(WAITS), "a word is no move");
    loses(&mut t, -100);
    played_out(&mut t);

    // Redo waits as Undo does.
    back_to(&mut t, 1);
    while t.state().turn < 2 {
        t.duels(|d, app| d.redo(app));
    }
    rests(&mut t);
    assert!(t.window.mentions(WAITS));
}

/// A move of the search's still to come when Undo is pressed is not made on the table put back.
#[test]
fn a_search_under_way_ends_with_undo() {
    let mut t = seated("search");
    t.window.hands.app.update_settings(|s| s.duel.ai_pace = 300);
    end(&mut t);
    // Each of its moves is the window's to make, and none is made between this look and the step back.
    until(&mut t, "it is at its turn", |t| t.duel().search.busy());
    t.duels(|d, app| d.undo(app));
    assert!(idle(&t), "it ended with the step back");
    back_to(&mut t, 1);
    rests(&mut t);
    assert_eq!(t.state().turn, 1);
}

fn begun(made: &Made) -> usize {
    made.0.borrow().begun.len()
}

fn ticks(t: &mut Table) {
    t.pass(1_000);
    t.window.settled();
}

/// What a tool of Ai's is answered at the table.
fn asks(t: &mut Table, tool: &str, input: &str) -> String {
    let calls = t.window.hands.app.with(|host: &mut Host, _| host.calls());
    let input = neue_core::json::parse(input).expect("JSON").as_object().expect("an object").clone();
    let call = ToolUse { id: "call".into(), name: tool.into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    let said = std::cell::RefCell::new(None);
    until(t, tool, |_| {
        said.replace(waiting.now().map(|r| r.content));
        said.borrow().is_some()
    });
    said.into_inner().expect("an answer")
}

/// Ai says this and is done.
fn answers(t: &mut Table, made: &Made, words: &str) {
    let mut session = made.0.borrow().begun.last().expect("begun").session.clone();
    session.turns.push(ChatTurn::assistant(words, 0));
    let mut kept = made.0.borrow_mut();
    kept.tells.push_back(Told::Session(Box::new(session)));
    kept.tells.push_back(Told::Over { problem: None, out_of_steps: false });
    drop(kept);
    ticks(t);
}

/// Ai draws a card for its seat and is done.
fn draws(t: &mut Table, made: &Made) {
    let was = t.entries();
    asks(t, "duel_act", r#"{"ops": ["draw"], "pace_ms": 0}"#);
    assert_eq!(t.entries(), was + 1);
    answers(t, made, "I drew.");
}

/// Each cue of Ai's costs the person money: Undo and Redo give none, and the person's next move gives one.
#[test]
fn ai_is_cued_only_once_the_person_has_moved() {
    let mut t = seated("model");
    let made = connected(&mut t.window.hands.app);
    let waits = "Ai waits for you";
    end(&mut t);
    ticks(&mut t);
    assert_eq!(begun(&made), 1);
    draws(&mut t, &made);
    t.duels(|d, app| d.undo(app));
    ticks(&mut t);
    assert_eq!(begun(&made), 1);
    assert!(t.window.says(waits), "{:?}", t.window.said());
    // All of it put back by Redo, and the person moving on from there: Ai was asked for this turn already.
    t.duels(|d, app| d.redo(app));
    loses(&mut t, -100);
    ticks(&mut t);
    assert_eq!(begun(&made), 1);
    // Its draw taken back and something else done: its turn is owed again.
    t.duels(|d, app| d.undo(app));
    t.duels(|d, app| d.undo(app));
    ticks(&mut t);
    assert_eq!(begun(&made), 1);
    loses(&mut t, -200);
    ticks(&mut t);
    assert_eq!(begun(&made), 2);
    draws(&mut t, &made);
    // Back past its turn: the turn ended again is asked for again.
    back_to(&mut t, 1);
    ticks(&mut t);
    assert_eq!(begun(&made), 2);
    assert!(!t.window.says(waits));
    end(&mut t);
    ticks(&mut t);
    assert_eq!(begun(&made), 3);
}

/// An answer under way as Undo is pressed is stopped, and its button asks for the move again, once.
/// Its conversation at the table, opened in the panel, says whose words they are (LATER 56); another conversation says nothing of it.
#[test]
fn the_duel_s_own_conversation_says_that_it_is_ai_s() {
    says_whose_words_they_are(seated("model"));
    // As it opens on a phone, with its keyboard up.
    says_whose_words_they_are(plays(bench::dealt(7, Form::Phone { tall: true }, (945, 2100), 2.625), "model"));
}

fn says_whose_words_they_are(mut t: Table) {
    const OWN: &str = "Ai talks to itself here, and may name its hidden cards. The log at the table does not.";
    let made = connected(&mut t.window.hands.app);
    hands::set_open(&mut t.window.hands.app, true);
    t.window.settled();
    assert!(!t.window.says(OWN), "nothing was said yet");
    end(&mut t);
    until(&mut t, "it is cued", |_| begun(&made) == 1);
    let said = made.0.borrow().begun[0].session.clone();
    made.0.borrow_mut().tells.push_back(Told::Session(Box::new(said)));
    until(&mut t, "it says whose words they are", |t| t.window.says(OWN));
    made.0.borrow_mut().tells.push_back(Told::Over { problem: None, out_of_steps: false });
    t.window.settled();
    hands::new_chat(&mut t.window.hands.app);
    t.window.settled();
    assert!(!t.window.says(OWN), "{:?}", t.window.said());
}

#[test]
fn an_answer_of_ai_s_under_way_ends_with_undo() {
    let mut t = seated("model");
    let made = connected(&mut t.window.hands.app);
    end(&mut t);
    ticks(&mut t);
    assert_eq!((begun(&made), made.0.borrow().stops), (1, 0));
    t.duels(|d, app| d.undo(app));
    ticks(&mut t);
    assert_eq!((begun(&made), made.0.borrow().stops), (1, 1));
    while t.state().turn < 2 {
        t.duels(|d, app| d.redo(app));
    }
    ticks(&mut t);
    assert_eq!(begun(&made), 1);
    t.click(CUE);
    ticks(&mut t);
    assert_eq!(begun(&made), 2);
    ticks(&mut t);
    assert_eq!(begun(&made), 2);
}

/// A phase change held while Ai decides whether to answer it, and taken back: nobody leaves the phase, so Ai is asked no more.
#[test]
fn a_change_held_for_ai_and_taken_back_ends_its_answer() {
    let mut t = seated("model");
    let made = connected(&mut t.window.hands.app);
    asks(&mut t, "duel_watch", r#"{"action": "set", "on": ["phase_leave"]}"#);
    let phase = t.state().phase;
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0)), "{:?}", d.problem));
    ticks(&mut t);
    assert_eq!((begun(&made), t.state().turn, t.duel().waits_on_ai()), (1, 1, true));
    t.duels(|d, app| d.undo(app));
    ticks(&mut t);
    assert_eq!((begun(&made), made.0.borrow().stops), (1, 1));
    assert_eq!((t.state().phase, t.duel().waits_on_ai()), (phase, false));
}

/// What the person asked in words is answered whatever they take back, and paid for once; nothing Ai would move in it lands on a
/// table that is not the one it was asked at, and a turn it has played is not asked for again.
#[test]
fn a_question_is_answered_through_undo_and_moves_nothing() {
    let mut t = seated("model");
    let made = connected(&mut t.window.hands.app);
    end(&mut t);
    ticks(&mut t);
    draws(&mut t, &made);
    loses(&mut t, -100);
    ticks(&mut t);
    assert_eq!(begun(&made), 1);
    t.click("duel:say");
    t.window.typed("How do you like your hand?");
    t.key("enter");
    ticks(&mut t);
    assert_eq!(begun(&made), 2);
    t.duels(|d, app| d.undo(app));
    ticks(&mut t);
    assert_eq!((begun(&made), made.0.borrow().stops), (2, 0));
    let was = game(&t).cursor;
    let said = asks(&mut t, "duel_act", r#"{"ops": ["draw"], "pace_ms": 0}"#);
    assert!(said.contains("Moves were taken back since you were asked"), "{said}");
    loses(&mut t, -200);
    asks(&mut t, "duel_act", r#"{"ops": ["draw"], "pace_ms": 0}"#);
    assert_eq!(game(&t).cursor, was + 1, "the person's move alone");
    answers(&mut t, &made, "Well enough.");
    assert_eq!(begun(&made), 2, "its turn was played before");
    // Asked anew, it may move.
    t.click(CUE);
    ticks(&mut t);
    assert_eq!(begun(&made), 3);
    draws(&mut t, &made);
}

/// `B1202`: on a phone the log is shut, and with it the words that Ai's seat waits: after Undo the table stood still, and nothing
/// said why. They are said once as it comes to wait, and not where the log is open to be read, nor beside a desk's.
#[test]
fn a_phone_is_told_once_that_ai_s_seat_waits() {
    let phone = |player: &str| plays(bench::dealt(7, Form::Phone { tall: true }, (1080, 2400), 2.625), player);
    for (on_a_phone, log) in [(true, false), (true, true), (false, false)] {
        let mut t = if on_a_phone { phone("search") } else { seated("search") };
        let told = if on_a_phone && !log {
            format!("{}{WAITS}: move, or press Go on in the Log.", NAMES[1])
        } else {
            String::new()
        };
        end(&mut t);
        played_out(&mut t);
        if log {
            t.click("duel:bar:log");
        }
        back_to(&mut t, 2);
        assert_eq!(t.note(), told, "{on_a_phone} {log}");
        // A step further into its turn, and nothing new to say.
        t.pass(20_000);
        t.duels(|d, app| d.undo(app));
        t.pass(100);
        assert_eq!((t.note().as_str(), t.state().turn), ("", 2));
        // In the person's own turn nothing waits; put into the app's again, it comes to wait again.
        back_to(&mut t, 1);
        t.pass(100);
        assert_eq!(t.note(), "");
        while t.state().turn < 2 {
            t.duels(|d, app| d.redo(app));
        }
        assert_eq!(t.note(), told, "{on_a_phone} {log}");
    }
    let mut t = phone("model");
    let made = connected(&mut t.window.hands.app);
    end(&mut t);
    ticks(&mut t);
    draws(&mut t, &made);
    t.duels(|d, app| d.undo(app));
    assert_eq!(t.note(), "Ai waits for you: move, or press Your move in the Log.");
}
