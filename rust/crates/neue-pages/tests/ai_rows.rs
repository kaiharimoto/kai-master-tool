//! A conversation read as its rows, the line under a checked answer, and the messages that wait: all of it without a window.

use std::sync::Arc;

use neue_core::ai::chat::{AiSession, SESSION_JSON};
use neue_core::ai::check::fact_check::Check;
use neue_core::kotlinx;
use neue_pages::ai::queue::{Attached, PICTURES, Queue};
use neue_pages::ai::rows::{Entry, Who, check_line, rows};
use neue_pages::ai::run::Inbox;

/// A conversation of `turns`, each as it is stored, with `more` of its own.
fn session(turns: &str, more: &str) -> AiSession {
    let text = format!(r#"{{"id":"a","createdAt":0,"updatedAt":0,"turns":[{turns}]{more}}}"#);
    kotlinx::decode(&text, &SESSION_JSON).unwrap_or_else(|why| panic!("{why:?}: {text}"))
}

fn turn(role: &str, parts: &str, more: &str) -> String {
    format!(r#"{{"role":"{role}","parts":[{parts}],"at":0{more}}}"#)
}

fn text(words: &str) -> String {
    format!(r#"{{"type":"text","text":"{words}"}}"#)
}

fn result(name: &str, summary: &str, more: &str) -> String {
    format!(r#"{{"type":"tool_result","id":"t","name":"{name}","content":"{{}}","summary":"{summary}"{more}}}"#)
}

/// Each row in a word or two.
fn said(session: &AiSession) -> Vec<String> {
    let word = |row: &Entry| match row {
        Entry::Person { text, images, who } => {
            let who = match who {
                Who::You => "you",
                Who::Queued => "queued",
                Who::Claude => "claude",
            };
            format!("{who}: {text}{}", "*".repeat(images.len()))
        }
        Entry::Reply(reply) => format!("ai: {}{}", reply.text, if reply.check.is_some() { " (checked)" } else { "" }),
        Entry::Line { summary, is_error, .. } => format!("{}: {summary}", if *is_error { "failed" } else { "did" }),
        Entry::Thought(words) => format!("thought: {words}"),
        Entry::Proposed(p) => format!("proposed: {}", p.id),
        Entry::Request(offer) => format!("offered: {}", offer.id),
        Entry::Summarized { summary, carried } => format!("{}: {summary}", if *carried { "carried" } else { "summed" }),
    };
    rows(session).iter().map(word).collect()
}

#[test]
fn what_each_side_said_and_did_is_a_row_of_its_own() {
    let thought = r#"{"type":"reasoning","text":"Hm."}"#;
    let did = |summary: &str, wrong: bool| {
        format!(r#"{{"type":"activity","name":"field","summary":"{summary}","isError":{wrong}}}"#)
    };
    let picture = r#"{"type":"image","file":"p.png","mime":"image/png","width":1,"height":1}"#;
    let turns = [
        turn("USER", &text("Hello"), ""),
        turn("USER", &format!("{},{picture}", text(" ")), ""),
        turn("USER", &text("  "), ""),
        // Its thinking first, then what it did on its own side, then its words.
        turn("ASSISTANT", &[text("So."), did("Read 12 lists", false), did(" ", true), thought.into()].join(","), ""),
        turn(
            "USER",
            &[result("a", "One", ""), result("b", " ", ""), result("c", "Bad", r#","isError":true"#)].join(","),
            "",
        ),
        turn("USER", &result("d", "Two", r#","queued":["Wait","And this"]"#), ""),
        turn("ASSISTANT", &text(" "), ""),
    ];
    let expected = [
        "you: Hello",
        "you:  *",
        "thought: Hm.",
        "did: Read 12 lists",
        "failed: field",
        "ai: So.",
        "did: One \u{b7} b",
        "failed: Bad",
        "did: Two",
        "queued: Wait",
        "queued: And this",
    ];
    assert_eq!(said(&session(&turns.join(","), "")), expected);
}

#[test]
fn a_turn_nobody_typed_is_never_the_person_s() {
    use neue_core::ai::crew::{crew_carry_on, schedules};
    use neue_core::ai::operator_words;
    let by = |by: &str, words: &str| {
        let words = serde_json::to_string(words).expect("words");
        turn("USER", &format!(r#"{{"type":"text","text":{words}}}"#), &format!(r#","by":"{by}""#))
    };
    let turns = [
        by(crew_carry_on::BY, &format!("{}Go on.", crew_carry_on::LEAD)),
        by(schedules::BY, "Read the field."),
        by(operator_words::BY, &format!("{}Look at the log.", operator_words::LEAD)),
        by(operator_words::BY, " "),
    ];
    let expected = ["did: The app: Go on. \u{b7} Scheduled: Read the field.", "claude: Look at the log."];
    assert_eq!(said(&session(&turns.join(","), "")), expected);
}

#[test]
fn a_card_for_the_person_is_read_from_what_its_tool_answered_and_from_no_other() {
    let answer = |name: &str, line: &str, wrong: bool| {
        let content = serde_json::to_string(&format!("Told.\n{line}")).expect("words");
        let of = format!(r#""content":{content},"summary":"It","isError":{wrong}"#);
        turn("USER", &format!(r#"{{"type":"tool_result","id":"t","name":"{name}",{of}}}"#), "")
    };
    let offer = r#"Request card: {"id":"o","write":[1]}"#;
    let change = r#"Proposal card: {"id":"p"}"#;
    for (name, line, wrong, row) in [
        ("fx_request", offer, false, "offered: o"),
        ("fx_request", offer, true, "failed: It"),
        ("fx_request", "Request card: {", false, "did: It"),
        ("deck_propose", change, false, "proposed: p"),
        ("mcp__neue__deck_propose", change, false, "proposed: p"),
        ("deck_propose", change, true, "failed: It"),
        ("web_fetch", change, false, "did: It"),
        ("web_fetch", offer, false, "did: It"),
    ] {
        assert_eq!(said(&session(&answer(name, line, wrong), "")), [row], "{name} {line}");
    }
}

#[test]
fn a_summary_stands_where_what_is_above_it_is_sent_as_it() {
    let turns = [turn("USER", &text("A"), ""), turn("ASSISTANT", &text("B"), "")].join(",");
    let with = |more: &str| said(&session(&turns, more));
    assert_eq!(with(r#","summary":"S","summarized":1"#), ["you: A", "summed: S", "ai: B"]);
    assert_eq!(with(r#","summary":"S""#), ["you: A", "ai: B"], "nothing is summarised yet");
    assert_eq!(with(r#","summary":" ","summarized":1,"carriedFrom":"z""#), ["you: A", "ai: B"]);
    assert_eq!(with(r#","summary":"S","carriedFrom":"z""#), ["carried: S", "you: A", "ai: B"]);
    // Of two checks of an answer the last is its.
    let claims = |n: usize| vec![r#"{"claim":"c","verdict":"OK"}"#; n].join(",");
    let checks = format!(r#","checks":[{{"turn":1,"claims":[]}},{{"turn":1,"claims":[{}]}}]"#, claims(2));
    let rows = rows(&session(&turns, &checks));
    let Some(Entry::Reply(reply)) = rows.last() else { panic!("an answer") };
    assert_eq!(reply.check.as_ref().map(|c| c.claims.len()), Some(2));
}

#[test]
fn the_line_under_an_answer_says_what_the_check_found() {
    let claim = |of: &str| {
        let (verdict, more) = match of {
            "ok" => ("OK", ""),
            "wrong" => ("WRONG", ""),
            "unsure" => ("UNSURE", ""),
            "opinion" => ("UNSURE", r#","kind":"opinion","checked":false"#),
            "left" => ("UNSURE", r#","checked":false"#),
            other => panic!("{other}"),
        };
        format!(r#"{{"claim":"A claim","verdict":"{verdict}"{more}}}"#)
    };
    let check = |claims: String, complete: bool| -> Check {
        let text = format!(r#"{{"turn":0,"complete":{complete},"claims":[{claims}]}}"#);
        kotlinx::decode(&text, &SESSION_JSON).expect("a check")
    };
    let line = |claims: &[&str], complete: bool| {
        check_line(&check(claims.iter().map(|of| claim(of)).collect::<Vec<_>>().join(","), complete), "the card text")
    };
    for (claims, says) in [
        (&[][..], "Nothing in it to check"),
        (&["ok"], "Checked 1 claim against the card text"),
        (&["ok", "ok", "opinion"], "Checked 1 claim against the card text \u{b7} 1 is opinion, unchecked"),
        (&["ok", "ok"], "Checked 2 claims against the card text"),
        (&["ok", "unsure"], "Checked 2 claims against the card text \u{b7} 1 could not be confirmed"),
        (&["wrong"], "1 of 1 claim was wrong \u{2014} corrected below"),
        (&["wrong", "wrong", "unsure"], "2 of 3 claims were wrong \u{2014} corrected below"),
    ] {
        assert_eq!(line(claims, true), says, "{claims:?}");
    }
    let short = "Checked 1 claim against the card text \u{b7} the check ran out of steps: 1 unchecked";
    assert_eq!(line(&["ok", "left"], false), short);
    assert_eq!(line(&["left"], false), "The check ran out of steps before it checked anything \u{b7} 1 unchecked");
    let rest = r#"{"claim":"The rest of the answer","verdict":"UNSURE","checked":false}"#;
    let rest = check_line(&check(format!("{},{rest}", claim("ok")), false), "the card text");
    assert!(rest.ends_with("the check ran out of steps: the rest unchecked"), "{rest}");
}

fn picture(n: usize) -> Attached {
    Attached { id: n as u64, bytes: Arc::default(), mime: "image/png".into(), size: (1, 1), shown: None }
}

fn pictures(n: usize) -> Vec<Attached> {
    (0..n).map(picture).collect()
}

#[test]
fn a_run_reads_what_waits_up_to_the_first_with_a_picture_and_only_while_it_may() {
    let queue = Queue::default();
    let texts = |of: Vec<neue_core::ai::queued::Queued>| of.into_iter().map(|q| q.text).collect::<Vec<_>>();
    queue.push("one", Vec::new(), 0);
    queue.push("two", pictures(1), 0);
    queue.push("three", Vec::new(), 0);
    assert!(queue.take().is_empty(), "no run reads it yet");
    queue.reads(true);
    assert_eq!(texts(queue.take()), ["one"]);
    assert!(queue.take().is_empty(), "one with a picture waits, and so does what is after it");
    // What was taken and never shown comes back first.
    let back: Vec<String> = queue.all_back().into_iter().map(|m| m.text).collect();
    assert_eq!(back, ["one", "two", "three"]);
    assert!(queue.is_empty());
    queue.push("four", Vec::new(), 0);
    assert!(queue.take().is_empty(), "after a stop nothing reads it");
    queue.reads(true);
    assert_eq!(texts(queue.take()), ["four"]);
    queue.delivered(5);
    assert!(queue.all_back().is_empty(), "what is in the conversation is not said again");
}

#[test]
fn the_next_message_takes_as_many_as_one_message_s_pictures_allow() {
    let next = |of: &[usize]| {
        let queue = Queue::default();
        for n in of {
            queue.push("m", pictures(*n), 0);
        }
        (queue.next().len(), queue.waiting().len())
    };
    assert_eq!(next(&[0, 0, 0]), (3, 0));
    assert_eq!(next(&[1, PICTURES - 1, 0]), (3, 0));
    assert_eq!(next(&[1, PICTURES, 0]), (1, 2));
    assert_eq!(next(&[PICTURES + 1, 0]), (1, 1), "one alone goes however many it has");
    assert_eq!(next(&[]), (0, 0));
}
