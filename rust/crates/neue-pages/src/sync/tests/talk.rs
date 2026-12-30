//! A conversation open in Ai's panel here, gone on with on another device: what was said there is on screen here before the next
//! message, and one Ai works in is not written over. Nothing either device said is lost.

use super::*;
use crate::ai::{AiState, Standing};
use neue_core::ai::chat::{AiSession, ChatTurn};

const AT: &str = "ai/sessions/s1.json";

/// The conversation `s1` with these words said in it, as its file has it.
fn said(words: &[&str], at: i64) -> AiSession {
    let turns = words.iter().map(|words| ChatTurn::user(words, None, at, Vec::new())).collect();
    AiSession { created_at: 1, updated_at: at, turns, ..AiSession::new("s1") }
}

fn keep(device: &Device, session: &AiSession) {
    device.write(AT, &neue_core::kotlinx::encode(session, &neue_core::ai::chat::SESSION_JSON).expect("written"));
}

/// How many turns the conversation on screen has.
fn on_screen(device: &Device) -> usize {
    device.app.borrow_mut().with(|ai: &mut AiState, _| ai.session().map_or(0, |s| s.turns.len()))
}

/// Both devices with one message in the conversation, and it open on the desk; then the phone says one more.
fn gone_on_with() -> Pair {
    let pair = Pair::new();
    let first = said(&["One"], 1);
    keep(&pair.desk, &first);
    pair.settle();
    pair.desk.app.borrow_mut().with(|ai: &mut AiState, _| ai.show(Some(first)));
    keep(&pair.phone, &said(&["One", "Two, on the phone"], 2));
    pair.sync(&pair.phone);
    pair
}

#[test]
fn what_was_said_elsewhere_is_in_the_conversation_on_screen() {
    let pair = gone_on_with();
    pair.sync(&pair.desk);
    assert_eq!(on_screen(&pair.desk), 2);
    assert_eq!(pair.desk.read(AT), pair.phone.read(AT));
    pair.same();
}

#[test]
fn a_conversation_ai_works_in_is_not_written_over_and_nothing_is_lost() {
    let pair = gone_on_with();
    let works = |working: Option<&str>| {
        let standing = Standing { working: working.map(str::to_string), ..Default::default() };
        pair.desk.app.borrow_mut().with(|ai: &mut AiState, _| ai.stand(standing));
    };
    works(Some("Thinking"));
    // The panel's run is of the conversation on screen.
    assert!(pair.desk.app.borrow_mut().with(|ai: &mut AiState, _| ai.running()));
    pair.sync(&pair.desk);
    assert_eq!(on_screen(&pair.desk), 1);
    assert!(!pair.desk.read(AT).expect("there").contains("on the phone"));

    // The answer lands: the desk's stands, and the phone's is kept beside it.
    let mine = said(&["One", "Two, at the desk"], 3);
    keep(&pair.desk, &mine);
    pair.desk.app.borrow_mut().with(|ai: &mut AiState, _| ai.show(Some(mine)));
    works(None);
    assert_eq!(pair.sync(&pair.desk).aside, [AT]);
    assert!(pair.desk.read(AT).expect("there").contains("at the desk"));
    let kept = std::fs::read_dir(pair.desk.dir.path().join("data/sync/kept/ai/sessions")).expect("kept").flatten();
    let kept: Vec<String> = kept.map(|file| std::fs::read_to_string(file.path()).expect("read")).collect();
    assert!(kept.len() == 1 && kept[0].contains("on the phone"), "{kept:?}");
    pair.settle();
}

#[test]
fn one_ai_worked_in_without_a_word_more_is_taken_by_the_next_sync() {
    let pair = gone_on_with();
    let works = |working: Option<&str>| {
        let standing = Standing { working: working.map(str::to_string), ..Default::default() };
        pair.desk.app.borrow_mut().with(|ai: &mut AiState, _| ai.stand(standing));
    };
    works(Some("Thinking"));
    pair.sync(&pair.desk);
    works(None);
    pair.sync(&pair.desk);
    assert_eq!(on_screen(&pair.desk), 2);
    pair.settle();
}

#[test]
fn words_on_screen_that_no_file_has_yet_are_not_put_away() {
    let pair = gone_on_with();
    pair.desk.app.borrow_mut().with(|ai: &mut AiState, _| ai.show(Some(said(&["One", "Two, unsaved"], 3))));
    pair.sync(&pair.desk);
    let turns = pair.desk.app.borrow_mut().with(|ai: &mut AiState, _| format!("{:?}", ai.session()));
    assert!(turns.contains("unsaved") && !turns.contains("on the phone"));
}
