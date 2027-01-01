//! Which words of a past conversation are read as read from outside the app when they are given to another
//! (`neue_core::ai::memory::quoted`).

use neue_core::ai::chat::{AiSession, SESSION_JSON};
use neue_core::ai::memory::quoted::{self, Passage, Record};
use neue_core::kotlinx;

fn text(words: &str) -> String {
    format!(r#"{{"type":"text","text":"{words}"}}"#)
}

fn used(tool: &str, url: &str) -> String {
    format!(r#"{{"type":"tool_use","id":"1","name":"{tool}","input":{{"url":"{url}"}}}}"#)
}

fn seen(name: &str, summary: &str) -> String {
    format!(r#"{{"type":"activity","name":"{name}","summary":"{summary}"}}"#)
}

/// A question, then an answer that did `part` between two texts, then one more of each.
fn talk(part: &str) -> AiSession {
    let (before, after) = (text("before"), text("after"));
    let turns = [
        ("USER", text("asked")),
        ("ASSISTANT", format!("{before},{part},{after}")),
        ("USER", text("asked again")),
        ("ASSISTANT", text("later")),
    ];
    let turns = turns.map(|(role, parts)| format!(r#"{{"role":"{role}","parts":[{parts}]}}"#)).join(",");
    kotlinx::decode(&format!(r#"{{"id":"a","title":"a","turns":[{turns}]}}"#), &SESSION_JSON).expect("a conversation")
}

fn said(turn: usize, part: usize) -> Passage {
    Passage { turn, part, ..Passage::default() }
}

fn answered(tool: &str) -> Passage {
    Passage { tool: tool.into(), ..said(2, 0) }
}

/// Which of these are outside: what Ai said before the one thing it did, after it, and later; and what the person said.
fn marks(session: &AiSession, whole: bool, sources: &[&str]) -> [bool; 4] {
    let record = Record { whole, sources: sources.iter().map(ToString::to_string).collect() };
    let theirs = Passage { theirs: true, ..said(2, 0) };
    [said(1, 0), said(1, 2), said(3, 0), theirs].map(|p| quoted::is_outside(session, &[p], &record))
}

const NONE: [bool; 4] = [false; 4];
const AFTER: [bool; 4] = [false, true, true, false];
const ALL: [bool; 4] = [true, true, true, false];

/// What it is, what Ai did, whether this device saw all of it, what is kept of it, and which are then outside.
type Case = (&'static str, String, bool, &'static [&'static str], [bool; 4]);

#[test]
fn by_the_passage() {
    let page = "https://page.example";
    let cases: [Case; 23] = [
        ("nothing read", used("get_deck", ""), true, &[], NONE),
        ("nothing read, on another device", used("get_deck", ""), false, &[], NONE),
        ("a page", used("web_fetch", page), true, &["web_fetch https://page.example"], AFTER),
        ("a page, with no record kept", used("web_fetch", page), false, &[], AFTER),
        ("a program of a world's", used("world_run", page), true, &["world_run https://page.example"], AFTER),
        ("a program that brought nothing", used("world_run", page), true, &[], NONE),
        ("a program, on another device", used("world_run", page), false, &[], AFTER),
        ("a helper that read nothing", used("delegate", ""), true, &[], NONE),
        ("a helper, on another device", used("delegate", ""), false, &[], AFTER),
        ("a helper that read", used("delegate", ""), true, &["web_fetch https://page.example"], ALL),
        ("told at its beginning", used("get_deck", ""), true, &["web_fetch https://page.example"], ALL),
        ("another page before", used("web_fetch", page), true, &["web_fetch https://other.example"], ALL),
        ("a record that does not read", used("web_fetch", page), true, &["unknown: its record"], ALL),
        (
            "the provider's web",
            seen("WebSearch", "x y"),
            true,
            &["the provider's own web search: WebSearch x y"],
            AFTER,
        ),
        ("the same with no record", seen("WebSearch", "x y"), false, &[], AFTER),
        ("its own notes", seen("TodoWrite", ""), false, &[], NONE),
        (
            "the app's tool by a program",
            seen("mcp__neue__web_fetch", "Read"),
            true,
            &["web_fetch https://a.example"],
            AFTER,
        ),
        ("the same with no record", seen("mcp__neue__web_fetch", "Read"), false, &[], AFTER),
        ("a past conversation's words, on another device", used("recall", ""), false, &[], AFTER),
        ("what Ai knows, on another device", seen("mcp__neue__memory_read", "Read"), false, &[], AFTER),
        ("a duel, on another device", used("duel_log", ""), false, &[], AFTER),
        ("the same where its record has nothing", used("recall", ""), true, &[], NONE),
        ("one that reads nothing", seen("mcp__neue__get_deck", "Read"), false, &[], NONE),
    ];
    for (what, part, whole, sources, marked) in cases {
        assert_eq!(marks(&talk(&part), whole, sources), marked, "{what}");
    }
}

/// What a tool answered counts by the tool: the app's own reads are the app's, whatever was read before.
#[test]
fn an_answer_by_its_tool() {
    let session = talk(&used("web_fetch", "https://page.example"));
    let outside = |tool: &str, whole: bool, sources: &[&str]| {
        let sources = sources.iter().map(ToString::to_string).collect();
        quoted::is_outside(&session, &[answered(tool)], &Record { whole, sources })
    };
    let page = ["web_fetch https://page.example"];
    assert!(outside("web_fetch", true, &page) && outside("web_fetch", false, &[]));
    assert!(!outside("get_deck", true, &page) && !outside("world_run", true, &page));
    assert!(outside("world_run", false, &[]) && outside("delegate", false, &[]));
    assert!(outside("get_deck", true, &["web_search else"]), "nobody can say what came in with it");
    // One of several is enough.
    let two = [answered("get_deck"), answered("web_fetch")];
    assert!(quoted::is_outside(&session, &two, &Record { whole: true, sources: vec![page[0].into()] }));
}

/// A conversation that goes on from another, and a scheduled run's report.
#[test]
fn what_it_goes_on_from() {
    let on = AiSession { carried_from: Some("b".into()), ..talk(&used("get_deck", "")) };
    assert_eq!(marks(&on, true, &[]), NONE, "its record has what that one read");
    assert_eq!(marks(&on, false, &[]), ALL);
    let mut run = talk(&used("get_deck", ""));
    run.turns[0].by = neue_core::ai::crew::schedules::BY.into();
    assert_eq!(marks(&run, true, &[]), ALL);
}

/// What came from outside is left out of an answer that did not ask for it, and the rest makes up the number.
#[test]
fn an_answer_gives_what_is_not_from_outside_first() {
    let found = [true, false, true, false, false, true];
    let given = |limit: usize, asks: bool| quoted::given(&found, limit, asks, &|outside| *outside);
    assert_eq!(given(2, false), (vec![1, 3], 2));
    assert_eq!(given(8, false), (vec![1, 3, 4], 3));
    assert_eq!(given(2, true), (vec![0, 1], 0));
    assert_eq!(quoted::given(&[true, true], 8, false, &|outside| *outside), (vec![], 2));
    assert_eq!(quoted::left_out(0, true), "");
    let more = "3 more passages come from pages read outside the app. Ask again with `outside: true` to read them.";
    assert_eq!(quoted::left_out(3, true), more);
    assert_eq!(quoted::left_out(3, false), more.replace("more ", ""));
}
