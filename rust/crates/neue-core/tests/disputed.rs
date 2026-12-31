//! What an advisor disputes is written once a tool was run on it, and not before (IMPROVEMENTS 13).

use neue_core::ai::chat::{ChatTurn, Part, Role, ToolResult, ToolUse};
use neue_core::ai::check::disputed;
use neue_core::ai::crew::consult_brief;
use neue_core::json::{Element, parse};

const CLAIM: &str = "Every count from 5 to 19 can be reached.";

fn ran(tool: &str, input: &str, content: &str, is_error: bool) -> [ChatTurn; 2] {
    let Ok(Element::Object(input)) = parse(input) else { panic!("an object") };
    let (id, name) = ("c1".to_string(), tool.to_string());
    let call = ToolUse { id: id.clone(), name: name.clone(), input, extra: None, extra_from: String::new() };
    let result = ToolResult { is_error, ..ToolResult::new(&id, &name, content) };
    [
        ChatTurn::new(Role::Assistant, vec![Part::ToolUse(call)], 1),
        ChatTurn::new(Role::User, vec![Part::ToolResult(result)], 1),
    ]
}

fn advised(said: &str) -> Vec<ChatTurn> {
    ran("consult", r#"{"question":"Is it so?"}"#, &consult_brief::answer(said), false).to_vec()
}

fn then(before: &[ChatTurn], more: &[ChatTurn; 2]) -> Vec<ChatTurn> {
    [before, &more[..]].concat()
}

#[test]
fn a_disputed_claim_waits_for_a_tool_and_for_nobodys_word() {
    let talk = advised(&format!("Two of them are dead.\n\n**Disputed: \u{201c}{CLAIM}\u{201d}**"));
    assert_eq!(disputed::open(&talk), [CLAIM]);
    let why = disputed::refusal("The deck is quick. Every count from 5 up to 19 can be reached, going first.", &talk)
        .expect("refused");
    assert!(why.contains(CLAIM) && why.contains("calculate"), "{why}");
    // Another sentence is nobody's quarrel, and one that calls itself an estimate says so.
    assert_eq!(disputed::refusal("The deck is quick, and it wins going first.", &talk), None);
    // By what was read of the talk before, as a call that waits for a run keeps it.
    assert_eq!(disputed::refused(CLAIM, &disputed::open(&talk)), disputed::refusal(CLAIM, &talk));
    assert_eq!(disputed::refused(CLAIM, &[]), None);
    assert_eq!(disputed::refusal("Every count from 5 to 19 can be reached (estimate).", &talk), None);
    // What says so is a word again: the asker's, the person's agent's, a second advisor's.
    let mut word = talk.clone();
    word.push(ChatTurn::new(Role::Assistant, vec![Part::of_text("The advisor forgot one: 5 to 19 it is.")], 2));
    word.extend(ran("delegate", "{}", "I counted: from 5 to 19, every one.", false));
    assert!(disputed::refusal(CLAIM, &word).is_some());
    // A tool that failed, one on something else, and one that ran before the dispute settle nothing.
    assert!(
        disputed::refusal(CLAIM, &then(&talk, &ran("calculate", r#"{"expression":"5+19"}"#, "5+19?", true))).is_some()
    );
    assert!(
        disputed::refusal(
            CLAIM,
            &then(&talk, &ran("card_info", r#"{"cards":["Made-up Bell"]}"#, "Made-up Bell", false))
        )
        .is_some()
    );
    let mut before = ran("calculate", r#"{"expression":"19-5"}"#, "14", false).to_vec();
    before.extend(talk.clone());
    assert!(disputed::refusal(CLAIM, &before).is_some());
    // One that was run on it does, whichever of the two it proves right.
    let settled = then(&talk, &ran("mcp__neue__calculate", r#"{"expression":"19-5"}"#, "14", false));
    assert!(disputed::open(&settled).is_empty() && disputed::refusal(CLAIM, &settled).is_none());
}

/// A look-up settles what it was asked of, and not whatever shares a word with it.
#[test]
fn a_tool_run_on_something_else_settles_nothing() {
    let claim = "The Made-up Lantern comes back from the graveyard every turn.";
    let talk = advised(&format!("Disputed: {claim}"));
    let settled = |tool: &str, input: &str, said: &str| {
        disputed::refusal(claim, &then(&talk, &ran(tool, input, said, false))).is_none()
    };
    for (tool, input, said) in [
        (
            "card_info",
            r#"{"cards":["Paper Bell"]}"#,
            "Draw 1 card from your Deck, once per turn. It mentions the Lantern.",
        ),
        ("rulings", r#"{"card":"Paper Bell"}"#, "Banished from the hand every time."),
        ("hand_odds", r#"{"cards":["Paper Bell"]}"#, "going first (5 cards): 33.7%"),
        ("calculate", r#"{"expression":"2+2"}"#, "4"),
    ] {
        assert!(!settled(tool, input, said), "{tool}");
    }
    assert!(settled("card_info", r#"{"cards":["Paper Bell","Made-up Lantern"]}"#, "Once per turn."));
    assert!(settled("rulings", r#"{"card":"Made-up Lantern"}"#, "None."));
    let odds = "You see the Lantern in 34% of hands.";
    let talk = advised(&format!("Disputed: {odds}"));
    let settled = |tool: &str, input: &str, said: &str| {
        disputed::refusal(odds, &then(&talk, &ran(tool, input, said, false))).is_none()
    };
    assert!(settled(
        "hand_odds",
        r#"{"group":"Starters"}"#,
        "going first (5 cards): 33.7%\ngoing second (6 cards): 34.2%"
    ));
    assert!(!settled("hand_odds", r#"{"group":"Starters"}"#, "going first (5 cards): 60.4%"));
}

#[test]
fn only_a_line_that_disputes_is_a_dispute() {
    assert!(disputed::open(&advised("I would not play it. Nothing here is disputed: go on.")).is_empty());
    assert!(disputed::open(&advised("Disputed:\nDisputed: \u{201c}\u{201d}")).is_empty());
    let two = advised(
        "- disputed: The bell is a Level 2.\n- Disputed: The warden draws 2 cards.\n\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
    );
    assert_eq!(disputed::open(&two), ["The bell is a Level 2.", "The warden draws 2 cards."]);
    // Another tool's text that has such a line is no advisor's.
    assert!(disputed::open(&ran("web_fetch", "{}", &format!("Disputed: {CLAIM}"), false)).is_empty());
    assert!(consult_brief::build("Is it so?", &[], "").ends_with(disputed::ASKS));
}

#[test]
fn every_text_of_a_write_is_looked_at() {
    let Ok(Element::Object(input)) = parse(r#"{"a":"one","n":5,"b":[{"c":"two"},["three"]],"d":null}"#) else {
        panic!()
    };
    assert_eq!(disputed::texts(&input), "one\ntwo\nthree");
}
