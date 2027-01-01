//! A model that cannot read all that Ai is told is said over the box where a conversation begins (B1685). Rust's own. Nobody is asked.

use neue_core::ai::chat::{ChatTurn, MODE_CHAT, SESSION_JSON};
use neue_core::ai::context_windows::too_small;
use neue_core::kotlinx;
use neue_pages::ai::AiState;
use neue_pages_common as common;

use common::ai;
use common::window::Window;
use neue_core::ai::chat::AiSession;
use neue_pages::builder::Form;

const LINE: &str = "This model can read";

#[test]
fn how_much_of_it_is_said_by_the_figures() {
    let says = |window: i32, told: i64| too_small("Ai", window, told);
    for (window, told) in [(48_000, 48_000), (48_001, 48_000), (0, 48_000), (-1, 48_000)] {
        assert_eq!(says(window, told), None, "{window} of {told}");
    }
    for (window, part) in [
        (4_000, "a small part"),
        (11_000, "about a quarter"),
        (16_000, "about a third"),
        (24_000, "about half"),
        (32_000, "about two thirds"),
        (37_000, "about three quarters"),
        (47_999, "most"),
    ] {
        let words = says(window, 48_000).expect("too small");
        assert!(
            words.starts_with(&format!("{LINE} {part} of what Ai is told here, so it may miss things.")),
            "{words}"
        );
    }
}

/// A conversation of `answers` answers on a connection whose window the person gave, or did not.
fn on(window: Option<i32>, answers: usize) -> Window {
    let (mut w, _) = ai::open((Form::Desk, (1920, 1080), 1.0));
    w.hands.app.update_settings(|s| s.ai.connections[0].window = window);
    let text = format!(r#"{{"id":"s-1","title":"","createdAt":1,"updatedAt":1,"mode":"{MODE_CHAT}","turns":[]}}"#);
    let mut session: AiSession = kotlinx::decode(&text, &SESSION_JSON).expect("a talk");
    session.turns.push(ChatTurn::user("Does it open well?", None, 1, Vec::new()));
    session.turns.extend((0..answers).map(|_| ChatTurn::assistant("Fairly.", 1)));
    w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(session)));
    w.settled();
    w
}

#[test]
fn it_is_said_where_a_conversation_begins_and_the_person_gave_the_window() {
    assert!(on(Some(32_000), 0).mentions(LINE) && on(Some(32_000), 1).mentions(LINE));
    assert!(!on(Some(32_000), 2).mentions(LINE), "known by then");
    assert!(!on(None, 1).mentions(LINE), "the app only took a window");
    assert!(!on(Some(200_000), 1).mentions(LINE), "all of it is read");
}

#[test]
fn its_press_opens_the_window_s_own_field_and_a_larger_one_written_there_ends_the_line() {
    for window in [Some(32_000), Some(2_000)] {
        let mut w = on(window, 0);
        w.click("ai:window");
        w.settled();
        assert!(w.has("ai:quick:window"), "{:?}", w.said());
        for _ in 0..window.expect("one").to_string().len() {
            w.key("backspace");
        }
        w.typed("200000");
        assert_eq!(w.hands.app.settings().ai.connections[0].window, Some(200_000), "written where it opened");
        w.click("ai:quick:done");
        w.settled();
        assert!(!w.mentions(LINE) && !w.has("ai:window"), "{:?}", w.said());
    }
}
