//! A week of nights on one deck, each with a trouble of its own: an account that runs empty in the middle and is empty still the next evening, a
//! computer that sleeps through hours of an answer, an app that is ended by force three times. What the week leaves is there once, each night has
//! ended, and the morning says of each what became of it.

use super::morning::Found;
use super::restarts_tests::wrong_in;
use super::*;
use neue_core::ai::crew::crew_carry_on::EMPTY;

/// How long each night may take, in minutes.
pub(super) const LONG: i32 = 60;
/// How two makers say that nothing is left to pay with.
pub(super) const DEEP: &str =
    r#"{"error":{"message":"Insufficient Balance","type":"unknown_error","code":"invalid_request_error"}}"#;
pub(super) const OPEN: &str = r#"{"error":{"message":"You exceeded your current quota, please check your plan and billing details.","type":"insufficient_quota","code":"insufficient_quota"}}"#;

/// A chapter of its own for each night.
pub(super) fn chapter(n: usize) -> Act {
    act("a chapter", 2, vec![vec![written(&format!("What stands, part {n}"), CHAPTERS[n])]])
}

/// An agent sent to write one thing down, and waited for.
pub(super) fn agent(deck: &str, n: usize) -> Act {
    let brief = format!("Look for lantern {n} everywhere");
    let sent = json!({ "role": "worker", "brief": brief, "claims": [format!("write playbook:{deck}")] });
    act("an agent", 2, vec![vec![call("agent_spawn", sent)], vec![call("agent_wait", json!({ "seconds": 60 }))]])
}

/// The nights in order: what is done, and at which files the app is ended.
fn nights(deck: &str) -> Vec<(VecDeque<Act>, &'static [&'static str])> {
    let study = json!({ "ref": "Ai's own study" });
    let entry = |title: &str, body: &str| vec![vec![principle(title, body, &study)]];
    vec![
        // Monday: all goes well.
        ([measured(deck), chapter(1), agent(deck, 1)].into(), &[]),
        // Tuesday: the account is empty as an agent works.
        ([chapter(2), Act { goes: Goes::Empty(402, DEEP), ..agent(deck, 2) }, chapter(3)].into(), &[]),
        // Wednesday: it is empty still.
        ([chapter(3)].into(), &[]),
        // Thursday: it is filled, and the computer sleeps in the middle of an answer, and again as an agent works.
        (
            [
                Act {
                    goes: Goes::Sleeps(5),
                    ..act("sleeps", 2, entry("Five hours", "What is begun before midnight is there in the morning."))
                },
                Act { goes: Goes::Sleeps(3), ..agent(deck, 4) },
                chapter(4),
            ]
            .into(),
            &[],
        ),
        // Friday: the app is ended three times.
        (
            [chapter(5), agent(deck, 5), act("one more", 2, entry("After three", "Three times it was opened again."))]
                .into(),
            &["14b", "9a", "11b"],
        ),
        // Saturday: the account is empty, as another maker says it.
        ([chapter(6), Act { goes: Goes::Empty(429, OPEN), ..chapter(7) }].into(), &[]),
        // Sunday: all goes well again.
        ([chapter(8), agent(deck, 7)].into(), &[]),
    ]
}

#[test]
fn a_week_of_nights() {
    let Some(mut night) = Night::evening(25, 8, |_, _| (VecDeque::new(), 0)) else { return };
    night.minutes = Some(LONG);
    night.cut.store(true, Ordering::SeqCst);
    night.script.lock().expect("script").rests = 15;
    night.before = Some(Found::of(&night));
    let mut all = Vec::new();
    for (n, (acts, ends)) in nights(&night.deck).into_iter().enumerate() {
        // It is ten in the evening, and the account was filled on Thursday and on Sunday.
        let evening = i64::try_from(n).expect("few") * 24 * 3_600;
        night.clock.write("turned", evening * NANOS);
        night.clock.write("wanted", evening);
        if [3, 6].contains(&n) {
            *night.models.empty.lock().expect("held") = None;
        }
        {
            let mut script = night.script.lock().expect("script");
            (script.left, script.now) = (acts, None);
        }
        night.ends.lock().expect("held").extend(ends.iter().map(|end| (*end).to_string()));
        night.plays();
        let left = night.script.lock().expect("script").left.len();
        println!("== night {}, {left} left undone", n + 1);
        all.extend(wrong_in(&night, n + 1).into_iter().map(|wrong| format!("night {}: {wrong}", n + 1)));
    }
    if std::env::var_os("NEUE_NIGHT_TELLS").is_some() {
        night.tells();
    }
    let now = Found::of(&night);
    let (_, words) = morning::page(&now, &BTreeSet::new());
    println!("{words}");
    // Why three of them ended early is said, for the person has to do something about it: Tuesday's, Wednesday's, Saturday's.
    let empty = words.lines().filter(|line| line.starts_with("A swarm") && line.contains(EMPTY)).count();
    if empty != 3 {
        all.push(format!("{empty} nights are said to have ended for want of credit"));
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}
