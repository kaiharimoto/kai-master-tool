//! Helpers with a fresh mind, against a made-up model and made-up tools: the check of an answer, `delegate` and `consult`,
//! and the correction a check asks for. Nobody is asked anything here.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::helper::{CHECKER_STEPS, Checked, Helper, due, kept};
use neue_ai::traces::Traces;
use neue_core::ai::agent_loop::{BackendEvent, Thrown, TurnRequest};
use neue_core::ai::chat::{
    self, AiSession, ChatTurn, Part, Role, SESSION_JSON, StopReason, ToolResult, ToolUse, Usage,
};
use neue_core::ai::check::fact_check::{self, Check, Claim, Verdict};
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::json::Object;
use neue_core::kotlinx;
use neue_core::model::card::Card;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;
use neue_profile::{DataRoot, Scratch};
use quick::quick;
use scripted::{Model, Round, Ticking, Tools, answer, call, finished, hangs, says};

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;
mod scripted;

struct Room {
    _folder: Scratch,
    traces: Traces,
    connection: AiConnection,
    prefs: AiPrefs,
    tools: Vec<ToolSpec>,
    asked: Arc<Mutex<Vec<TurnRequest>>>,
    ran: Arc<Mutex<Vec<ToolUse>>>,
    stop: Stop,
    own_loop: bool,
}

impl Room {
    fn new() -> Self {
        let folder = DataRoot::scratch().expect("a folder");
        let traces = Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1000))));
        let connection = kotlinx::decode(r#"{"id":"c-1","provider":"anthropic","model":"scripted"}"#, &SESSION_JSON);
        let names = [
            "calculate",
            "card_info",
            "rulings",
            "edit_deck",
            "web_search",
            "duel_state",
            "duel_act",
            "brain_read",
            "context_status",
            "search_cards",
        ];
        Self {
            _folder: folder,
            traces,
            connection: connection.expect("a connection"),
            prefs: kotlinx::decode("{}", &SESSION_JSON).expect("settings"),
            tools: names.map(|n| ToolSpec::new(n, "", Object::default(), ToolGroup::App)).to_vec(),
            asked: Arc::default(),
            ran: Arc::default(),
            stop: Stop::new(),
            own_loop: false,
        }
    }

    /// `what` done by a helper whose model answers by `rounds`, its tools what they were asked for.
    fn with<T>(&self, rounds: Vec<Round>, what: impl FnOnce(&mut Helper<'_>) -> T) -> T {
        let (asked, stop) = (self.asked.clone(), self.stop.clone());
        let mut model = Model { rounds: rounds.into(), asked, stop, own_loop: self.own_loop };
        let ran = self.ran.clone();
        let mut runner = Tools(Box::new(move |call| {
            ran.lock().expect("ran").push(call.clone());
            let said = match call.id.as_str() {
                "odd" => return Err(Thrown { message: None, kind: "Made".to_string() }),
                "gone" | "ref-1" => "no such entry",
                id if id.starts_with("ref-") => "Its text.",
                _ => match call.name.as_str() {
                    "rulings" => "In 50% of them",
                    "get_deck" => r#"{"main":["2 Pond Newt (900000001)"]}"#,
                    "search_cards" => &"word ".repeat(2_000),
                    _ => "34",
                },
            };
            let mut result = ToolResult::new(&call.id, &call.name, said);
            result.is_error = call.name == "rulings";
            Ok(result)
        }));
        what(&mut Helper {
            session: "made-up-talk",
            connection: &self.connection,
            prefs: &self.prefs,
            model: &mut model,
            tools: &self.tools,
            runner: &mut runner,
            traces: &self.traces,
            stop: &self.stop,
        })
    }

    fn asked(&self) -> Vec<TurnRequest> {
        self.asked.lock().expect("asked").clone()
    }

    fn ran(&self) -> Vec<String> {
        self.ran.lock().expect("ran").iter().map(|c| c.name.clone()).collect()
    }
}

/// Calls `name` with nothing else said.
fn uses(name: &'static str) -> Round {
    says(move || {
        let Part::ToolUse(mut one) = call("c1") else { unreachable!() };
        one.name = name.to_string();
        finished(StopReason::ToolUse, vec![Part::ToolUse(one)])
    })
}

fn offered(request: &TurnRequest) -> Vec<&str> {
    request.tools.iter().map(|t| t.name.as_str()).collect()
}

const AI: (&str, &str) = ("Ai", "A made-up soul.");

#[test]
fn a_big_reading_job_comes_back_as_its_report() {
    let mut room = Room::new();
    let job = |h: &mut Helper<'_>| h.delegate(AI, " Read all of it. ", 5).expect("not stopped");
    let rounds = vec![uses("mcp__neue__card_info"), uses("edit_deck"), answer("The report.")];
    assert_eq!(room.with(rounds, job), Ok("The report.".to_string()));
    let asked = room.asked();
    assert_eq!(asked.len(), 3);
    assert_eq!((asked[0].history.len(), asked[0].history[0].text().as_str()), (1, "The job: Read all of it."));
    assert!(asked[0].system.contains("A made-up soul.") && asked[0].system.contains("a helper Ai sent"));
    assert_eq!((asked[0].effort.as_str(), asked[0].model.as_str(), asked[0].server_web), ("medium", "scripted", true));
    let open = offered(&asked[0]);
    assert!(open.contains(&"web_search") && !open.contains(&"edit_deck") && !open.contains(&"duel_act"), "{open:?}");
    // What it was not offered it is refused, and whoever runs the tools never hears of it.
    assert_eq!(room.ran(), ["mcp__neue__card_info"]);
    let refused = asked[2].history.last().expect("a turn").tool_results()[0].clone();
    assert!(refused.is_error && refused.content == "A helper can only look; edit_deck is not one of its tools.");
    let trace = room.traces.recent();
    assert_eq!((trace.len(), trace[0].mode.as_str(), trace[0].session.as_str()), (1, "delegate", "made-up-talk"));
    assert_eq!((trace[0].rounds.len(), trace[0].tools.len()), (3, 2));
    // With the outside off it has no web, its own nor the provider's.
    room.prefs.tiers.outward = "off".to_string();
    room.with(vec![answer("x")], job).expect("a report");
    let asked = room.asked();
    let last = asked.last().expect("asked");
    assert!(!last.server_web && !offered(last).contains(&"web_search"));
    // At its cap, what it had is a note and not a report; one with nothing, a failure and a program's say so.
    let cut = room.with(vec![uses("card_info")], job).expect("what it had");
    assert_eq!(cut, "(The helper ran out of steps; this is what it had.)\n\n(Nothing written yet.)");
    assert_eq!(room.with(vec![answer(" ")], job), Err("The helper came back without a report.".to_string()));
    let fails = || BackendEvent::Failed { message: "The key is wrong.".to_string(), auth: true, retryable: false };
    assert_eq!(room.with(vec![says(fails)], job), Err("The key is wrong.".to_string()));
    let writes = || {
        let Part::ToolUse(one) = call("c1") else { unreachable!() };
        finished(StopReason::ToolUse, vec![Part::of_text("So far."), Part::ToolUse(one)])
    };
    let half = room.with(vec![says(writes), says(fails)], job);
    assert_eq!(half, Err("The key is wrong.".to_string()), "what it had written is no report");
    room.own_loop = true;
    let why = room.with(vec![answer("x")], job).expect_err("not here");
    assert!(why.starts_with("A helper needs an API connection;"), "{why}");
}

/// A conversation that is over read back (B356): the memory tools and no other, with the least effort, and traced as what it is.
#[test]
fn a_conversation_is_read_back_with_the_memory_tools_alone() {
    let mut room = Room::new();
    room.tools = ["memory", "memory_read", "edit_deck", "web_search"]
        .map(|n| ToolSpec::new(n, "", Object::default(), ToolGroup::App))
        .to_vec();
    let back = |h: &mut Helper<'_>| h.reflect(("Its own system.", "Read it back.")).expect("not stopped");
    let rounds = vec![uses("mcp__neue__memory"), uses("edit_deck"), answer("done")];
    assert_eq!(room.with(rounds, back).1, Ok(()));
    let asked = room.asked();
    assert_eq!(offered(&asked[0]), ["memory", "memory_read"]);
    assert_eq!(
        (asked[0].system.as_str(), asked[0].effort.as_str(), asked[0].server_web),
        ("Its own system.", "low", false)
    );
    assert_eq!(room.ran(), ["mcp__neue__memory"]);
    let refused = asked[2].history.last().expect("a turn").tool_results()[0].clone();
    assert!(refused.is_error && refused.content == "edit_deck is not used after a conversation: only memory.");
    assert_eq!(room.traces.recent()[0].mode, "reflect");
}

/// An answer that was cut off, refused, or broken off to ask for tools that never ran, is never handed on as a whole one; nor are words
/// written before a tool where nothing came after it (B1520).
#[test]
fn a_report_that_is_no_whole_one_says_so() {
    let room = Room::new();
    let part = |id: &str| call(id);
    let cut = |stop: StopReason, parts: Vec<Part>| says(move || finished(stop, parts.clone()));
    let (half, look) = ("Of the forty cards, the first th", "Let me look at the cards.");
    let begins =
        |stop: StopReason, words: &str, also: Vec<Part>| cut(stop, [vec![Part::of_text(words)], also].concat());
    let job = |rounds| room.with(rounds, |h| h.delegate(AI, "Read.", 5)).expect("not stopped").expect("what it had");
    let cut_off = "(The helper's answer was cut off; this is what it had.)";
    let refused = "(The helper's model refused to go on; this is what it had.)";
    let unreported = "(The helper ended without a report; this is the last it wrote.)";
    assert_eq!(job(vec![begins(StopReason::MaxTokens, half, vec![])]), format!("{cut_off}\n\n{half}"));
    assert_eq!(job(vec![begins(StopReason::MaxTokens, look, vec![part("x")])]), format!("{cut_off}\n\n{look}"));
    assert!(room.ran().is_empty(), "the call it was cut off in is not run");
    assert_eq!(job(vec![cut(StopReason::MaxTokens, vec![])]), format!("{cut_off}\n\n(Nothing written yet.)"));
    assert_eq!(job(vec![begins(StopReason::Refusal, "I cannot.", vec![])]), format!("{refused}\n\nI cannot."));
    let asks = || begins(StopReason::ToolUse, look, vec![part("x")]);
    assert_eq!(job(vec![asks(), cut(StopReason::End, vec![])]), format!("{unreported}\n\n{look}"));
    // What it writes after its tools is its report.
    assert_eq!(job(vec![asks(), answer("Forty cards.")]), "Forty cards.");
    let opinion = |rounds| room.with(rounds, |h| h.consult(AI, "Side it?", &[], None, &mut 0)).expect("not stopped");
    let half = opinion(vec![begins(StopReason::MaxTokens, "Side it, unless", vec![])]).expect("what it had");
    assert!(half.contains(&format!("{cut_off}\n\nSide it, unless")), "{half}");
    let whole = opinion(vec![answer("Side it.")]).expect("an opinion");
    assert!(!whole.contains("this is what it had"), "{whole}");
}

#[test]
fn an_advisor_is_given_what_it_is_to_read_and_nothing_of_the_conversation() {
    let mut room = Room::new();
    let mut had = 0;
    let refs: Vec<String> =
        [" Pond Newt ", "p:gone", "Replay 12", " ", "p:one", "g:two", "Reed"].map(str::to_string).to_vec();
    let said =
        room.with(vec![answer("Side it.")], |h| h.consult(AI, " Side or not? ", &refs, Some("made-up-deck"), &mut had));
    let said = said.expect("not stopped").expect("an opinion");
    assert!(said.starts_with("An advisor's opinion") && said.contains("Side it."), "{said}");
    let asked = room.asked();
    let brief = asked[0].history[0].text();
    assert!(brief.starts_with("## The question\nSide or not?\n"), "{brief}");
    assert!(brief.contains("- p:gone: no such entry in the open deck's brain"), "{brief}");
    assert!(brief.contains("- Replay 12: a replay is not given to an advisor;") && brief.contains("Its text."));
    assert!(brief.contains("the assistant in the person's conversation"));
    assert!(asked[0].system.contains("## Your role: advisor") && asked[0].effort == "high" && asked[0].server_web);
    let open = offered(&asked[0]);
    assert!(!open.contains(&"edit_deck") && !open.contains(&"context_status"), "{open:?}");
    assert_eq!(room.ran(), ["card_info", "brain_read", "brain_read", "brain_read", "card_info"]);
    let calls = room.ran.lock().expect("ran").clone();
    assert!(format!("{:?}", calls[1].input).contains("made-up-deck"), "{:?}", calls[1]);
    // So many an answer and no more; a question said in full; an entry only of an open deck.
    let more = |room: &Room, question: &str, had: &mut i32| {
        room.with(vec![answer("Yes.")], |h| h.consult(AI, question, &["p:one".to_string()], None, had))
            .expect("not stopped")
    };
    assert_eq!(more(&room, " ", &mut had), Err("Say the question in full.".to_string()));
    assert!(more(&room, "And?", &mut had).is_ok() && more(&room, "And?", &mut had).is_ok());
    assert!(room.asked().last().expect("asked").history[0].text().contains("- p:one: no deck is open"));
    let why = more(&room, "And?", &mut had).expect_err("enough");
    assert_eq!(why, "No more consults in this answer: 3 were asked. Decide with what you have.");
    assert_eq!((had, room.asked().len()), (3, 3));
    room.prefs.tiers.outward = "off".to_string();
    assert!(more(&room, "And?", &mut 0).is_ok());
    let last = room.asked().pop().expect("asked");
    assert!(!last.server_web && !offered(&last).contains(&"web_search"), "the person's word holds for an advisor too");
    room.own_loop = true;
    assert!(more(&room, "And?", &mut 0).expect_err("not here").starts_with("An advisor needs an API connection here;"));
}

fn cards() -> CardIndex {
    let (name, description) = ("Pond Newt".to_string(), "Draw 1 card.".to_string());
    CardIndex::build(vec![Card { name, description, ..Card::default() }])
}

const REPLY: &str = "Open [[Pond Newt]] first: it draws a card, and you see it in 34% of your opening hands with three copies of it in the deck, or so I would say.";
const CLAIMS: &str = r#"{"claims":[{"claim":"it is seen in 34% of hands","verdict":"ok"},{"claim":"it is seen in 50% of hands","verdict":"ok"},{"claim":"it draws two","verdict":"wrong","correction":"one","source":"its text"}]}"#;

#[test]
fn an_answers_claims_are_held_to_what_was_looked_up() {
    let room = Room::new();
    let index = cards();
    let rounds = vec![uses("calculate"), uses("rulings"), uses("duel_state"), uses("web_search"), answer(CLAIMS)];
    let checked = room.with(rounds, |h| h.check(REPLY, &index, false, None)).expect("not stopped");
    let verdicts: Vec<Verdict> = checked.claims.iter().map(|c| c.verdict).collect();
    assert_eq!(verdicts, [Verdict::Ok, Verdict::Unsure, Verdict::Wrong], "nothing computed the second");
    assert!(checked.complete && checked.spent.input == 50, "{checked:?}");
    let asked = room.asked();
    assert_eq!((asked[0].system.as_str(), asked[0].effort.as_str()), (fact_check::CHECKER, "low"));
    assert!(!asked[0].server_web && offered(&asked[0]) == ["calculate", "card_info", "rulings", "search_cards"]);
    assert!(asked[0].history[0].text().contains("- Pond Newt: Draw 1 card."));
    assert_eq!(room.ran(), ["calculate", "rulings"], "a look-up it was not given is refused");
    // Told which deck it is about, it has that before it, asked for by the app and not by the model (IMPROVEMENTS 13).
    let held = room.with(vec![answer(CLAIMS)], |h| h.check(REPLY, &index, false, Some("d-1"))).expect("not stopped");
    assert_eq!(held.claims.len(), 3);
    let last = room.asked().pop().expect("asked");
    assert!(last.history[0].text().contains("2 Pond Newt (900000001)"));
    assert_eq!(room.ran().last().map(String::as_str), Some("get_deck"));
    // The deck it was handed is nothing it looked up: with no card named and no tool asked, its word alone settles nothing.
    let bare = "You open on two of them in the deck more often than not, and that is what makes it quick going first.";
    let word = r#"{"claims":[{"claim":"you open on two of them","verdict":"ok"}]}"#;
    let held = room.with(vec![answer(word)], |h| h.check(bare, &index, false, Some("d-1"))).expect("not stopped");
    assert_eq!(held.claims[0].verdict, Verdict::Unsure, "{held:?}");
    // At the table it reads the table too, by the coach's own instructions.
    let table =
        room.with(vec![uses("duel_state"), answer("Not a word of JSON")], |h| h.check(REPLY, &index, true, None));
    let table = table.expect("not stopped");
    assert_eq!(table.claims[0].claim, "The check itself could not be read");
    let asked = room.asked();
    let last = asked.last().expect("asked");
    assert!(last.system == fact_check::DUEL_CHECKER && offered(last).contains(&"duel_state"));
    assert!(!offered(last).contains(&"duel_act") && room.ran().last().expect("ran") == "duel_state");
    // One that ran out of steps finishes nothing it did not reach.
    let before = room.asked().len();
    let cut = room.with(vec![uses("calculate")], |h| h.check(REPLY, &index, false, None)).expect("not stopped");
    assert!(!cut.complete && cut.claims.iter().all(|c| !c.checked) && !cut.claims.is_empty(), "{cut:?}");
    assert_eq!(room.asked().len() - before, CHECKER_STEPS);
    // One that could not be asked says so, and why, and finds no fault with the answer (B1521): at once, or after a look.
    let fails = || BackendEvent::Failed { message: "No.".to_string(), auth: false, retryable: false };
    let refuses = || finished(StopReason::Refusal, vec![Part::of_text("I cannot.")]);
    let line = |rounds| {
        let found = room.with(rounds, |h| h.check(REPLY, &index, false, None)).expect("not stopped");
        let check = Check { turn: 1, claims: found.claims, complete: found.complete };
        assert!(check.wrong().next().is_none());
        fact_check::summary(&check, fact_check::AGAINST_TEXT)
    };
    assert_eq!(line(vec![says(fails)]), "The check could not be made: No.");
    assert_eq!(line(vec![uses("calculate"), says(fails)]), "The check could not be made: No.");
    assert_eq!(line(vec![says(refuses)]), "The check could not be made: the model refused to look at it");
    // Cut off in the middle of what it found, it finished none of it; and one that found nothing to check says nothing.
    let half = || finished(StopReason::MaxTokens, vec![Part::of_text(&CLAIMS[..90])]);
    let cut = room.with(vec![says(half)], |h| h.check(REPLY, &index, false, None)).expect("not stopped");
    assert!(!cut.complete && !cut.claims.is_empty() && cut.claims.iter().all(|c| !c.checked), "{cut:?}");
    let none = room.with(vec![answer(r#"{"claims":[]}"#)], |h| h.check(REPLY, &index, false, None));
    assert!(none.is_some_and(|none| none.claims.is_empty() && none.complete));
}

/// A long reading job is kept within the model's window: the oldest of what it read goes first.
#[test]
fn a_helper_reads_within_its_window() {
    let mut room = Room::new();
    room.connection.window = Some(8_000);
    let rounds = (0..6).map(|_| uses("search_cards")).chain([answer("Read.")]).collect();
    assert_eq!(room.with(rounds, |h| h.delegate(AI, "Read", 9)), Some(Ok("Read.".to_string())));
    let asked = room.asked();
    let read = asked[6].history.iter().flat_map(ChatTurn::tool_results).map(|r| r.content.len());
    let read: Vec<usize> = read.collect();
    assert!(read.len() == 6 && read[0] < 1_000 && read[5] == 10_000, "{read:?}");
}

#[test]
fn a_stopped_helper_says_nothing() {
    quick(Duration::from_secs(1), || {
        let room = Room::new();
        let (first, waiting) = hangs(Vec::new());
        let stop = room.stop.clone();
        let stopping = thread::spawn(move || {
            waiting.recv().expect("asked");
            stop.stop();
            Instant::now()
        });
        assert_eq!(room.with(vec![first], |h| h.delegate(AI, "x", 5)), None);
        let took = stopping.join().expect("stopped").elapsed();
        let trace = room.traces.recent().remove(0);
        assert_eq!((trace.end.as_str(), trace.rounds.len()), ("stopped", 1));
        assert!(trace.usage.read() > 0, "all that was sent: {trace:?}");
        // And one that would begin after it asks nobody.
        let index = cards();
        assert_eq!(room.with(vec![answer("x")], |h| h.check(REPLY, &index, false, None)), None);
        assert_eq!(room.with(vec![answer("x")], |h| h.consult(AI, "x", &[], None, &mut 0)), None);
        assert_eq!(room.asked().len(), 1);
        took
    });
    // One stopped as its last word came says nothing either.
    let late = Room::new();
    let stop = late.stop.clone();
    let last_word: Round = Box::new(move |_, _, emit| {
        let end = emit(finished(StopReason::End, vec![Part::of_text("Too late.")]));
        stop.stop();
        end
    });
    assert_eq!(late.with(vec![last_word], |h| h.delegate(AI, "x", 5)), None);
    let trace = late.traces.recent().remove(0);
    assert_eq!((trace.rounds.len(), trace.usage.input), (1, 10), "as it is, and once");
}

fn answered(mode: &str, words: &str) -> AiSession {
    let mut session = AiSession::new("made-up-talk");
    session.mode = mode.to_string();
    session.turns.push(ChatTurn::user("Go", None, 1, Vec::new()));
    session.turns.push(ChatTurn::assistant(words, 2));
    session
}

#[test]
fn an_answer_is_checked_once_and_a_wrong_one_corrected_after_it() {
    let room = Room::new();
    let on = &room.prefs;
    let session = answered(chat::MODE_CHAT, REPLY);
    assert_eq!(due(&session, on, false), Some(1));
    assert_eq!(due(&answered(chat::MODE_CHAT, "Done."), on, false), None);
    let table = answered(
        chat::MODE_DUEL,
        "You should attack first, it is better: they cannot negate it, and what is set there can only respond to a summon of yours this turn.",
    );
    assert_eq!((due(&table, on, true), due(&table, on, false)), (Some(1), None), "a cue's answer is a play");
    assert_eq!(due(&answered(chat::MODE_STUDY, REPLY), on, true), None);
    let off: AiPrefs = kotlinx::decode(r#"{"factCheck":false}"#, &SESSION_JSON).expect("settings");
    assert_eq!(due(&session, &off, false), None);
    let claims = |json: &str| fact_check::parse(json);
    let spent = Usage { input: 7, ..Usage::default() };
    let wrong = Checked { claims: claims(CLAIMS), spent, complete: true };
    let (next, corrected) = kept(&session, 1, &wrong, true, 9);
    assert_eq!((next.turns.len(), next.checks.len(), next.checks[0].turn, next.usage.input), (2, 1, 1, 7));
    assert_eq!(due(&next, on, false), None, "once");
    let corrected = corrected.expect("a correction");
    assert_eq!((corrected.turns[..2] == session.turns[..], corrected.updated_at), (true, 9));
    let ask = &corrected.turns[2];
    let Part::Context(asked) = &ask.parts[0] else { panic!("{ask:?}") };
    assert!(ask.role == Role::User && ask.person_words().is_empty(), "nobody's words but the app's");
    assert!(
        asked.text.contains("- it draws two \u{2014} in fact: one (its text)") && !asked.text.contains("Move nothing")
    );
    let Part::Context(asked) = &kept(&table, 1, &wrong, true, 9).1.expect("a correction").turns[2].parts[0] else {
        panic!("a word")
    };
    assert!(asked.text.contains("Move nothing on the table"));
    // Not while something else runs, not for a right one, and of a check that found no claim what it cost alone (B1522).
    assert!(kept(&session, 1, &wrong, false, 9).1.is_none());
    let right = Checked { claims: vec![Claim { verdict: Verdict::Ok, ..wrong.claims[0].clone() }], ..wrong.clone() };
    let (next, corrected) = kept(&session, 1, &right, true, 9);
    assert!(corrected.is_none() && next.checks == [Check { turn: 1, claims: right.claims, complete: true }]);
    let paid = AiSession { usage: wrong.spent.clone(), ..session.clone() };
    assert_eq!(kept(&session, 1, &Checked { claims: Vec::new(), ..wrong }, true, 9), (paid, None));
}
