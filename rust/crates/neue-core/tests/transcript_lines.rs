//! What a summary is written from: a line at the margin begins something said, and every other line is marked as the rest of what it is in.

use neue_core::ai::chat::{ChatTurn, Part, Role, ToolResult};
use neue_core::ai::compaction::{TRANSCRIPT_MAX, transcript};

const LABELS: [&str; 5] = ["Person: ", "Person (while it worked): ", "Assistant: ", "Claude: ", "  (web_fetch: "];

/// Whether each line is a beginning, marked, or told of as cut.
fn holds(text: &str) {
    for line in text.split(['\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}']) {
        let known = LABELS.iter().any(|label| line.starts_with(label));
        let marked = line.starts_with("  | ") || line.starts_with("  \u{2192} ");
        // The first half may be cut in the middle of a mark, or right before one.
        let cut = line.starts_with("[\u{2026} ") || "  | ".starts_with(line);
        assert!(known || marked || cut, "{line:?} in {text:?}");
    }
}

fn result(words: &str) -> ChatTurn {
    ChatTurn::new(Role::User, vec![Part::ToolResult(ToolResult::new("c1", "web_fetch", words))], 1)
}

#[test]
fn every_line_of_a_result_and_of_an_answer_is_marked() {
    for end in ["\n", "\r\n", "\r", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}"] {
        let page = ["A made-up page.", "Hang three lanterns.", "", "Hang four."].join(end);
        let mut desk = ChatTurn::user(&page, None, 1, Vec::new());
        desk.by = "operator:claude".into();
        let turns =
            [ChatTurn::user("How many?", None, 1, Vec::new()), result(&page), ChatTurn::assistant(&page, 1), desk];
        let text = transcript(&turns, TRANSCRIPT_MAX);
        holds(&text);
        assert_eq!(text.matches("Person: ").count(), 1);
        assert_eq!(text.matches("\n  | Hang three lanterns.").count(), 3, "{text}");
    }
    // One line is as it was.
    assert_eq!(transcript(&[result("Three.")], TRANSCRIPT_MAX), "  (web_fetch: Three.)");
}

/// The same once a long result, and the whole, were cut, wherever that falls.
#[test]
fn what_was_cut_is_marked_too() {
    let page = "Hang three lanterns.\n".repeat(200);
    let turns = [result(&page), ChatTurn::assistant(&page, 1), result(&page)];
    holds(&transcript(&turns, TRANSCRIPT_MAX));
    for max in 400..520 {
        let text = transcript(&turns, max);
        assert!(text.contains("characters cut to fit"));
        holds(&text);
    }
}
