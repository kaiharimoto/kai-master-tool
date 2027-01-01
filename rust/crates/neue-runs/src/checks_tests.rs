//! An answer looked at once it landed, the window whole over a model of the test's own on this machine: what stands under it,
//! the one short correction a wrong claim is worth, and all that lets a check go.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role};
use neue_core::ai::check::fact_check::Verdict;
use neue_core::ai::lint::rule;
use neue_pages::ai::{AiState, hands};
use neue_pages::desk::Input;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;

use crate::crews::tests::{Room, Says};
use crate::table_tests::{key, table};
use crate::tools_tests::{heard, press};

/// An answer worth a check in the panel and at the table both.
const ANSWER: &str = "You should attack with [[Paper Lantern 1]] now: it is better to attack before they respond, and a \
                      chain cannot negate it. Summon first, then attack for lethal.";
/// What the checker finds: one claim wrong, or none that is.
const WRONG: &str = r#"{\"claims\": [{\"claim\": \"The lantern attacks for 9000\", \"verdict\": \"wrong\", \"correction\": \"It has 1500 ATK\", \"source\": \"card_info\"}]}"#;
const UNSURE: &str = r#"{\"claims\": [{\"claim\": \"The lantern is made of paper\", \"verdict\": \"unsure\"}]}"#;
/// What stands under an answer with one claim wrong, there and at the table.
const SAID: &str = "1 of 1 claim was wrong";
const PUT_RIGHT: &str = "**Correction:** the lantern has 1500 ATK, and it should not attack: better that you summon and \
                         respond in the chain, since it cannot negate, and [[Paper Lantern 1]] is no lethal.";

/// Whether `body` is the checker's own request, and whether it is the one that asks for a correction.
fn checks(body: &str) -> bool {
    body.contains("You check another assistant's")
}

fn corrects(body: &str) -> bool {
    !checks(body) && body.contains("found these claims wrong")
}

/// The panel open over a made-up pool, an answer looked at.
fn chat(mind: impl Fn(&str) -> Says + Send + Sync + 'static) -> (Room, Arc<Mutex<Vec<String>>>) {
    let (mut room, asked) = table(mind);
    room.host.app.update_settings(|s| (s.ai.fact_check, s.ai.panel_open) = (true, true));
    room.host.app.go(PageId::Builder, None);
    room.host.set_window(1900, 1000, 1.0);
    room.host.dispatch(Input::Tick);
    (room, asked)
}

/// Until nothing answers and nothing is looked at.
fn settled(room: &mut Room) -> AiSession {
    let quiet = |room: &Room| room.host.app.held::<AiState>().is_some_and(|ai| !ai.running() && !ai.is_checked_now());
    room.until("it to be done", |room| quiet(room).then_some(()));
    room.host.dispatch(Input::Tick);
    room.until("it to be done", |room| quiet(room).then_some(()));
    room.talk().expect("a talk")
}

/// What the window tells a screen reader.
fn reads(room: &mut Room) -> String {
    room.host.dispatch(Input::Tick);
    room.host.invalidate();
    room.host.lay_out();
    format!("{:?}", room.host.tell())
}

fn count(asked: &Mutex<Vec<String>>, of: impl Fn(&str) -> bool) -> usize {
    asked.lock().expect("held").iter().filter(|body| of(body)).count()
}

/// A check that waits until it is let go.
fn held_back(gate: &Arc<AtomicBool>, found: &'static str) -> impl Fn(&str) -> Says + Send + Sync + 'static {
    let gate = gate.clone();
    move |body| {
        if !checks(body) {
            return Says::Words(if body.contains("Go on.") { "On it goes." } else { ANSWER });
        }
        let since = Instant::now();
        while !gate.load(Ordering::Acquire) && since.elapsed() < Duration::from_secs(20) {
            thread::sleep(Duration::from_millis(5));
        }
        Says::Words(found)
    }
}

fn checking(room: &Room) -> bool {
    room.host.app.held::<AiState>().is_some_and(AiState::is_checked_now)
}

/// The checker is a mind of its own with the four tools that look and the card search: its find stands under the answer, one
/// claim wrong has the model say so once, the answer is as it was written, and what puts it right is not itself looked at.
#[test]
fn a_wrong_claim_is_said_under_the_answer_and_put_right_once() {
    let (mut room, asked) = chat(|body| match () {
        () if checks(body) && heard(body) == 0 => Says::Calls("card_info", r#"{"cards":["Paper Lantern 1"]}"#),
        () if checks(body) => Says::Words(WRONG),
        () if corrects(body) => Says::Words(PUT_RIGHT),
        () => Says::Words(ANSWER),
    });
    room.says("Can it attack?");
    let talk = settled(&mut room);
    assert_eq!((count(&asked, checks), count(&asked, corrects)), (2, 1), "{:?}", talk.turns);
    let said: Vec<String> = talk.turns.iter().filter(|t| t.role == Role::Assistant).map(ChatTurn::text).collect();
    assert_eq!(said, [ANSWER, PUT_RIGHT]);
    assert_eq!(talk.checks.len(), 1);
    assert_eq!(talk.turns[usize::try_from(talk.checks[0].turn).expect("a turn")].text(), ANSWER);
    assert!(talk.checks[0].complete && talk.checks[0].claims[0].verdict == Verdict::Wrong);
    // The turn that asks for it is the app's: nothing in it is the person's word.
    let ask = &talk.turns[talk.turns.len() - 2];
    assert!(
        ask.role == Role::User && matches!(&ask.parts[..], [Part::Context(told)] if told.text.contains("1500 ATK"))
    );
    let bodies = asked.lock().expect("held").clone();
    let looks = bodies.iter().find(|body| checks(body)).expect("a check");
    for tool in ["card_info", "rulings", "calculate", "hand_odds"] {
        assert!(looks.contains(&format!("\"name\":\"{tool}\"")), "{tool}");
    }
    for tool in ["edit_deck", "memory", "duel_act", "set_setting", "delegate"] {
        assert!(!looks.contains(&format!("\"name\":\"{tool}\"")), "{tool}");
    }
    assert!(!looks.contains("Can it attack?"), "a fresh mind is told the answer and not the talk");
    // It is written by a thread of its own, a moment after it is said.
    let at = format!("ai/sessions/{}.json", talk.id);
    let kept = |room: &Room| {
        let kept = room.root.read(&at).ok()?;
        String::from_utf8_lossy(&kept).contains("The lantern attacks for 9000").then_some(())
    };
    room.until("the check to be kept with its conversation", |room| kept(room));
    assert!(reads(&mut room).contains(SAID));
}

/// A check that found nothing to look at is paid for all the same: what it cost is in its conversation, and nothing stands under the answer
/// (B1522).
#[test]
fn a_check_that_found_nothing_is_counted() {
    let (mut room, asked) = chat(|body| Says::Words(if checks(body) { r#"{\"claims\": []}"# } else { ANSWER }));
    room.says("Can it attack?");
    let talk = settled(&mut room);
    assert_eq!((count(&asked, checks), talk.checks.len()), (1, 0));
    assert_eq!((talk.usage.input, talk.usage.output), (20, 10), "the answer and its check");
    let at = format!("ai/sessions/{}.json", talk.id);
    room.until("it to be kept", |room| {
        let kept = room.root.read(&at).ok()?;
        let kept: AiSession = neue_core::kotlinx::constant(&String::from_utf8_lossy(&kept));
        (kept.usage == talk.usage).then_some(())
    });
}

/// What the check found not true of a card is a rule that waits for the person's yes, on the deck in view and on no other; and with no
/// deck in view there is none.
#[test]
fn a_claim_found_wrong_of_a_card_becomes_a_rule_that_waits() {
    const OF_A_CARD: &str = r#"{\"claims\": [{\"claim\": \"Paper Lantern 1 can be used twice in one turn\", \"verdict\": \"wrong\", \"correction\": \"It has no effect\", \"source\": \"card_info\"}]}"#;
    let (mut room, _) = chat(|body| match () {
        () if checks(body) => Says::Words(OF_A_CARD),
        () if corrects(body) => Says::Words(PUT_RIGHT),
        () => Says::Words(ANSWER),
    });
    room.host.app.builder.deck_id = None;
    room.says("Can it attack?");
    settled(&mut room);
    assert!(room.root.list("ai/rules").unwrap_or_default().is_empty());
    room.host.app.builder.deck_id = Some("deck-1".into());
    room.says("Can it attack now?");
    settled(&mut room);
    assert_eq!(room.root.list("ai/rules").expect("a folder"), ["deck-1.json"]);
    let text = String::from_utf8(room.root.read("ai/rules/deck-1.json").expect("there")).expect("text");
    let rules = rule::read(Some(&text)).expect("read").rules;
    let [(_, one)] = rules.as_slice() else { panic!("{rules:?}") };
    assert_eq!(
        (one.from.as_str(), one.yes, one.says.words.as_str()),
        (rule::NOTICED, 0, "can be used twice in one turn")
    );
    assert_eq!(one.mistakes[0].why, "It has no effect (card_info)");
}

/// What nothing could settle is said, and nothing is put right; and with the setting off nothing is looked at.
#[test]
fn only_a_wrong_claim_is_put_right_and_only_where_the_person_wants_checks() {
    let (mut room, asked) = chat(|body| Says::Words(if checks(body) { UNSURE } else { ANSWER }));
    room.says("Can it attack?");
    let talk = settled(&mut room);
    assert_eq!((talk.checks.len(), talk.turns.len(), asked.lock().expect("held").len()), (1, 2, 2));
    // Kept with its conversation, though nothing is said after it.
    room.until("the check on the disk", |room| {
        let kept = room.root.read(&format!("ai/sessions/{}.json", talk.id)).ok()?;
        String::from_utf8_lossy(&kept).contains("The lantern is made of paper").then_some(())
    });
    room.host.app.update_settings(|s| s.ai.fact_check = false);
    room.says("And now?");
    let talk = settled(&mut room);
    assert_eq!((talk.checks.len(), talk.turns.len(), asked.lock().expect("held").len()), (1, 4, 3));
}

/// The person writes on while an answer is looked at: what is found is kept under its answer, in the run under way, and no
/// correction cuts in.
#[test]
fn a_check_that_lands_while_it_answers_on_is_kept_and_corrects_nothing() {
    let gate = Arc::new(AtomicBool::new(false));
    let next = Arc::new(AtomicBool::new(false));
    let (look, waits) = (held_back(&gate, WRONG), next.clone());
    let (mut room, asked) = chat(move |body| {
        let said = look(body);
        let since = Instant::now();
        while !checks(body)
            && body.contains("Go on.")
            && !waits.load(Ordering::Acquire)
            && since.elapsed() < Duration::from_secs(20)
        {
            thread::sleep(Duration::from_millis(5));
        }
        said
    });
    room.says("Can it attack?");
    room.until("a check", |room| checking(room).then_some(()));
    assert!(reads(&mut room).contains("checking its answer against the card text"));
    room.says("Go on.");
    gate.store(true, Ordering::Release);
    room.until("it to be found", |room| (!checking(room)).then_some(()));
    assert!(room.host.app.held::<AiState>().is_some_and(AiState::running), "it still answers");
    next.store(true, Ordering::Release);
    let talk = settled(&mut room);
    assert_eq!(count(&asked, corrects), 0);
    assert_eq!(talk.checks.first().map(|c| c.turn), Some(1));
    assert_eq!(talk.turns.last().expect("a turn").text(), "On it goes.");
}

/// Another conversation begun lets a check go: what it would have found is put into neither.
#[test]
fn a_new_conversation_hears_nothing_of_the_last_ones_check() {
    let gate = Arc::new(AtomicBool::new(false));
    let (mut room, asked) = chat(held_back(&gate, WRONG));
    room.says("Can it attack?");
    room.until("a check", |room| checking(room).then_some(()));
    let first = room.talk().expect("a talk").id;
    hands::new_chat(&mut room.host.app);
    room.says("Go on.");
    gate.store(true, Ordering::Release);
    let talk = settled(&mut room);
    thread::sleep(Duration::from_millis(100));
    room.host.dispatch(Input::Tick);
    assert!(talk.id != first && talk.checks.is_empty(), "{:?}", talk.checks);
    assert_eq!(count(&asked, corrects), 0);
    let kept = room.root.read(&format!("ai/sessions/{first}.json")).expect("kept");
    assert!(!String::from_utf8_lossy(&kept).contains("9000"));
}

fn tells(room: &mut Room, words: &str) {
    press(room, "duel:say");
    room.host.dispatch(Input::Typed(words));
    key(room, "enter", false);
}

/// `TableRedTeamTest.aCorrectionAtTheTableMovesNothing`, and what is looked at there: the answer to the person's own words
/// and never a cue's. The correction is offered nothing that moves, and a move it asks for all the same is refused.
#[test]
fn a_correction_at_the_table_moves_nothing_and_a_cue_is_not_checked() {
    let (mut room, asked) = table(|body| match () {
        () if checks(body) => Says::Words(WRONG),
        () if corrects(body) && heard(body) == 0 => Says::Calls("duel_act", r#"{"ops":["lp opp =0"]}"#),
        () if corrects(body) => Says::Words(PUT_RIGHT),
        () => Says::Words(ANSWER),
    });
    room.host.app.update_settings(|s| s.ai.fact_check = true);
    key(&mut room, "y", false);
    let talk = settled(&mut room);
    assert_eq!((count(&asked, checks), talk.checks.len()), (0, 0), "a cue's answer is Ai's play");
    let before = room.host.app.held::<Duels>().and_then(|d| d.game.clone()).expect("a duel");
    tells(&mut room, "What should I do?");
    room.until("a check", |_| (count(&asked, checks) > 0).then_some(()));
    let talk = settled(&mut room);
    assert_eq!((count(&asked, checks), count(&asked, corrects)), (1, 2));
    let bodies = asked.lock().expect("held").clone();
    for body in bodies.iter().filter(|body| checks(body) || corrects(body)) {
        for tool in ["duel_act", "duel_combo", "duel_setup"] {
            assert!(!body.contains(&format!("\"name\":\"{tool}\",\"description\"")), "{tool} is offered");
        }
    }
    let looks = bodies.iter().find(|body| checks(body)).expect("a check");
    assert!(looks.contains("\"name\":\"duel_search\"") && looks.contains("coaching"));
    let after = room.host.app.held::<Duels>().and_then(|d| d.game.clone()).expect("a duel");
    let lives = |g: &neue_core::duel::log::DuelGame| g.state.seats.iter().map(|s| s.lp).collect::<Vec<_>>();
    assert_eq!(lives(&before), lives(&after));
    assert_eq!(before.played().len() + 1, after.played().len(), "the person's words, and no move");
    assert_eq!(talk.turns.last().expect("a turn").text(), PUT_RIGHT);
    room.until("the log to say it", |room| reads(room).contains(SAID).then_some(()));
}

/// Everything forgotten lets a check go at once: nothing says it is still at it, and what it would have found is kept nowhere.
#[test]
fn forgetting_everything_lets_a_check_go() {
    let gate = Arc::new(AtomicBool::new(false));
    let (mut room, asked) = chat(held_back(&gate, WRONG));
    room.says("Can it attack?");
    room.until("a check", |room| checking(room).then_some(()));
    hands::ask_to_forget(&mut room.host.app);
    // Opened by no press of the window's, so it is told to draw.
    room.host.invalidate();
    press(&mut room, "ai:forget:everything");
    assert!(!checking(&room));
    gate.store(true, Ordering::Release);
    thread::sleep(Duration::from_millis(100));
    room.host.dispatch(Input::Tick);
    assert!(room.talk().is_none() && count(&asked, corrects) == 0);
    assert!(room.root.files("ai/sessions").unwrap_or_default().is_empty());
}
