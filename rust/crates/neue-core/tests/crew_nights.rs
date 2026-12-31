//! A swarm's night: what a night that may only read has read, when it is over, and whether this computer is kept awake. The words are made
//! up.

use neue_core::ai::chat::{ChatTurn, Part, Role, ToolResult, ToolUse};
use neue_core::ai::crew::crew_awake::{self, KeptAwake};
use neue_core::ai::crew::crew_carry_on::{CUES_MAX, DONE, Ended, Memo, NO_CHANGE, Next, SPENT, STOPPED};
use neue_core::ai::crew::crew_reading;
use neue_core::json::{Element, Object};

fn asks(id: &str, name: &str, of: &str, answer: Result<&str, &str>) -> [ChatTurn; 2] {
    let mut input = Object::default();
    input.put("name", Element::string(of));
    let call = ToolUse { id: id.into(), name: name.into(), input, extra: None, extra_from: String::new() };
    let (content, is_error) = answer.map_or_else(|why| (why, true), |said| (said, false));
    [
        ChatTurn::new(Role::Assistant, vec![Part::ToolUse(call)], 1),
        ChatTurn::new(
            Role::User,
            vec![Part::ToolResult(ToolResult { is_error, ..ToolResult::new(id, name, content) })],
            1,
        ),
    ]
}

#[test]
fn what_was_read_counts_once_whoever_read_it() {
    let one = asks("1", "card_info", "Lantern", Ok("It burns.")).to_vec();
    assert_eq!(crew_reading::read(&[&one]), 1);
    let again = asks("9", "mcp__neue__card_info", "Lantern", Ok("It burns.")).to_vec();
    assert_eq!(crew_reading::read(&[&one, &again]), 1, "an agent's own look at the same");
    let same = asks("2", "card_info", "The Lantern", Ok("It burns.")).to_vec();
    assert_eq!(crew_reading::read(&[&one, &same]), 1, "the same words for another question");
    let changed = asks("3", "card_info", "Lantern", Ok("It burns still.")).to_vec();
    assert_eq!(crew_reading::read(&[&one, &changed]), 1, "a clock in the answer is nothing read");
    let other = asks("4", "card_info", "Bell", Ok("It rings.")).to_vec();
    assert_eq!(crew_reading::read(&[&one, &other]), 2);
    let none = [
        asks("5", "card_info", "Lamp", Err("There is no such card.")),
        asks("6", "todo_write", "x", Ok("Kept.")),
        asks("7", "agent_wait", "x", Ok("Its report: all is new.")),
        asks("8", "no_such_tool", "x", Ok("Yes.")),
    ];
    assert!(none.iter().all(|turns| crew_reading::read(&[&one, turns]) == 1));
}

const WELL: Ended = Ended { out_of_steps: false, budget_left: true, stopped: false, failed: false };

fn after(plan: &str, ended: Ended, read: i64, memo: Memo) -> Next {
    crew_reading::next(&[], &[plan.to_string()], ended, read, memo)
}

fn is_over(next: &Next, why: &str) -> bool {
    matches!(next, Next::End { reason, .. } if reason == why)
}

#[test]
fn a_night_of_reading_goes_on_while_what_it_reads_is_new() {
    let mut memo = Memo::default();
    for read in 1..=10 {
        let Next::Cue { words, memo: next } = after("[x] Read", WELL, read, memo) else { panic!("over at {read}") };
        assert!(words.contains("what you read last was new"), "{words}");
        assert_eq!((next.cues, next.changes), (i32::try_from(read).expect("few"), read));
        memo = next;
    }
    assert!(is_over(&after("[x] Read", WELL, 10, memo), DONE), "nothing new, and its plan is done");
    assert!(is_over(&after("[x] Read", WELL, 0, Memo::default()), DONE), "it read nothing at all");
    // With something open in its plan it is asked on, and three times without anything new is the end, as for any run.
    let mut memo = Memo { cues: 1, unchanged: 0, changes: 4 };
    for _ in 1..NO_CHANGE {
        let Next::Cue { memo: next, .. } = after("[ ] Read", WELL, 4, memo) else { panic!("over") };
        memo = next;
    }
    assert!(matches!(after("[ ] Read", WELL, 4, memo), Next::End { why: Some(_), .. }));
    // Its bounds are as they were.
    let new = Memo { cues: 3, unchanged: 0, changes: 1 };
    assert!(is_over(&after("[x] Read", Ended { stopped: true, ..WELL }, 9, new), STOPPED));
    assert!(is_over(&after("[x] Read", Ended { budget_left: false, ..WELL }, 9, new), SPENT));
    assert!(is_over(&after("[x] Read", WELL, 9, Memo { cues: CUES_MAX, ..new }), DONE));
}

#[test]
fn the_computer_is_kept_awake_where_that_was_chosen_on_it() {
    assert_eq!(crew_awake::read(None), KeptAwake { swarms: false });
    assert_eq!(crew_awake::read(Some("damaged")), KeptAwake { swarms: false });
    let on = crew_awake::write(KeptAwake { swarms: true });
    assert_eq!(on, r#"{"swarms":true}"#);
    assert_eq!(crew_awake::read(Some(&on)), KeptAwake { swarms: true });
    assert!(crew_awake::read(Some(r#"{"swarms":true,"later":1}"#)).swarms);
    assert!(crew_awake::PATH.starts_with("run/"), "with what is this device's own, which no sync takes");
}
