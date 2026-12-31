//! How long Claude and Ai go on (improvement 130, `AI-REDTEAM` C3): for as long as something kept rises, and no longer than three
//! exchanges that move nothing. The turns are counted by nobody.

use neue_core::operator::claude_channel::{self, ChannelAsk, HOUR_MS, NO_CHANGE};
use neue_core::operator::operator_codes::{self, GOVERNOR};
use neue_core::operator::operator_inbox::{AI_REPLY, AI_TURN_END, InboxMessage};

const BEGAN: i64 = 1_000 * HOUR_MS;

/// A night in one conversation, a turn of Claude's an hour. What is kept there after each is what `keeps` says; one that brings
/// no answer is `None`. How many turns were taken before one was refused, or all of them.
fn turns(keeps: &[(i64, bool)]) -> (usize, Option<String>) {
    let mut kept: Vec<InboxMessage> = Vec::new();
    let mut stands = 0;
    for (n, (changes, answered)) in (1..).zip(keeps) {
        let at = BEGAN + n * HOUR_MS;
        let ask = ChannelAsk {
            claude_turns: i32::try_from(n).expect("few") - 1,
            changes: stands,
            ..ChannelAsk::new("c1", &format!("c1@{BEGAN}"))
        };
        let may = claude_channel::may_turn(&ask, &kept, at);
        if !may.ok {
            return (kept.len(), Some(may.why));
        }
        stands = *changes;
        let kind = if *answered { AI_REPLY } else { AI_TURN_END };
        let thread = if *answered { ask.thread.clone() } else { String::new() };
        let from = "ai:c1/root".to_string();
        kept.push(InboxMessage { from, thread, changes: stands, reply_to: at, ..InboxMessage::new(n, at, kind, "x") });
    }
    (kept.len(), None)
}

fn answered(keeps: &[i64]) -> Vec<(i64, bool)> {
    keeps.iter().map(|k| (*k, true)).collect()
}

/// The red team's own: a change kept each time, and the fourth exchange went no further until the person spoke.
#[test]
fn turns_go_on_for_as_long_as_something_is_kept() {
    assert_eq!(turns(&answered(&(1..=30).collect::<Vec<_>>())), (30, None));
    // Not every one has to: two that only talk, and the third brings something.
    let now_and_then: Vec<i64> = (1..=30).map(|n| n / 3).collect();
    assert_eq!(turns(&answered(&now_and_then)), (30, None));
}

#[test]
fn three_that_move_nothing_stop_it_and_say_what_opens_it() {
    let (taken, why) = turns(&answered(&[0; 10]));
    assert_eq!(taken, NO_CHANGE);
    let why = why.expect("refused");
    assert_eq!(operator_codes::of(&why), GOVERNOR);
    assert!(why.contains("moved nothing") && why.contains("when the person speaks"), "{why}");
    // What was kept before them is no movement of theirs.
    assert_eq!(turns(&answered(&[1, 2, 3, 3, 3, 3, 3, 3])).0, 6);
}

/// One write kept, undone and kept again is one write.
#[test]
fn the_same_write_kept_over_and_over_moves_nothing() {
    let (taken, why) = turns(&answered(&[1, 0, 1, 0, 1, 0, 1, 0, 1, 0]));
    assert_eq!((taken, why.is_some()), (NO_CHANGE + 1, true));
}

/// Turns that no answer comes to are exchanges that moved nothing: nothing else counts them.
#[test]
fn turns_that_bring_no_answer_stop_it_too() {
    let nobody: Vec<(i64, bool)> = vec![(5, false); 10];
    assert_eq!(turns(&nobody).0, NO_CHANGE + 1, "what was kept in the first of them is its own");
    assert_eq!(turns(&[(0, true), (0, false), (0, true), (0, true)]).0, NO_CHANGE);
    // Another conversation's, and those before the person's last words, are none of this thread's.
    let end =
        |from: &str, at| InboxMessage { from: from.into(), reply_to: at, ..InboxMessage::new(1, at, AI_TURN_END, "x") };
    let others = [vec![end("ai:c2/root", BEGAN + 1); 5], vec![end("ai:c1/root", BEGAN - 1); 5]].concat();
    let ask = ChannelAsk::new("c1", &format!("c1@{BEGAN}"));
    assert!(claude_channel::judge(&ask, &others, BEGAN + HOUR_MS).ok);
}

/// Notes to a crew at work bring no answer, so they are held to the same: three that nothing followed are enough.
#[test]
fn notes_to_a_crew_stop_after_three_that_nothing_followed() {
    assert_eq!(claude_channel::may_note(&[], &[]), None);
    assert_eq!(claude_channel::may_note(&[1, 2], &[]), None);
    let why = claude_channel::may_note(&[1, 2, 3], &[1]).expect("nothing since the first");
    assert_eq!(operator_codes::of(&why), GOVERNOR);
    assert_eq!(claude_channel::may_note(&[1, 2, 3], &[2]), None);
    assert!(claude_channel::may_note(&[1, 2, 3, 4], &[2]).is_some(), "of the last three");
}
