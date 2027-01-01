//! What Ai's tools ask of a model, against made-up models and a made-up server: which model helps, what a video needs, what is
//! said of a failure, and that an end is heard at once.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use neue_ai::helping::{Places, Reaching, VIDEO_KEY};
use neue_ai::judged::Judged;
use neue_ai::traces::Traces;
use neue_core::ai::agent_loop::BackendEvent;
use neue_core::ai::chat::{Part, SESSION_JSON, StopReason, ToolResult, ToolUse};
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::Verdict;
use neue_core::ai::code::code_package::{self, CodePackage};
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_log::{self, CrewEntry, ROOT};
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::helping::{Asker, Ending, Models, Plain, Question, Takes, Watched};
use neue_core::ai::providers::providers;
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::ai::trace::run_trace;
use neue_core::ai::usage::spend;
use neue_core::json::{Element, Object, parse};
use neue_core::kotlinx;
use neue_net::live::{Place, Stop};
use neue_profile::{DataRoot, Scratch};
use quick::quick;
use scripted::{Model, Round, Ticking, Tools, answer as says, finished};
use server::{answer, server};

mod crew_room;
mod scripted;
mod server;

const KEY: &str = "made-up-key-for-videos";

struct Room {
    _folder: Scratch,
    traces: Arc<Traces>,
}

impl Room {
    fn new() -> Self {
        let folder = DataRoot::scratch().expect("a folder");
        let traces = Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1000))));
        Self { _folder: folder, traces: Arc::new(traces) }
    }

    fn reaching(&self, rounds: Vec<Round>, gemini: &str, keys: &'static [(&'static str, &'static str)]) -> Reaching {
        let rounds = Mutex::new(Some(rounds));
        let at = gemini.to_string();
        Reaching {
            backend: Box::new(move |connection, _, stop: &Stop| {
                if connection.id == "gone" {
                    return Err("That connection is gone.".to_string());
                }
                let rounds = rounds.lock().expect("rounds").take().expect("one model").into();
                Ok(Box::new(Model { rounds, asked: Arc::default(), stop: stop.clone(), own_loop: false }))
            }),
            key: Box::new(move |name| keys.iter().find(|(n, _)| *n == name).map(|(_, key)| (*key).to_string())),
            secrets: Box::new(move || keys.iter().map(|(_, key)| (*key).to_string()).collect()),
            version: "1.0.0".into(),
            traces: Arc::clone(&self.traces),
            places: Places {
                gemini: gemini.to_string(),
                about: (Place::Model, Box::new(move |id| format!("{at}/about/{id}"))),
            },
            picked: Mutex::default(),
            crews: OnceLock::new(),
        }
    }
}

fn asker(connection: Option<&str>) -> Asker {
    let made = |id: &str| {
        let text = format!(r#"{{"id":"{id}","provider":"gemini","model":"scripted"}}"#);
        kotlinx::decode(&text, &SESSION_JSON).expect("a connection")
    };
    Asker {
        session: "made-up-talk".into(),
        connection: connection.map(made),
        prefs: kotlinx::decode(r#"{"connections":[{"id":"g-1","provider":"gemini","model":"m"}]}"#, &SESSION_JSON)
            .expect("settings"),
        name: "Ai".into(),
        soul: "Made up.".into(),
        tools: ["card_info", "edit_deck"].map(|n| ToolSpec::new(n, "", Object::default(), ToolGroup::App)).to_vec(),
        deck: None,
        crew: None,
    }
}

/// A model that says nothing until it is stopped.
fn hangs() -> Round {
    Box::new(|_, stop, _| {
        assert!(stop.wait(Duration::from_mins(1)), "nobody stopped it");
        ControlFlow::Break(())
    })
}

fn no_tools() -> Tools {
    Tools(Box::new(|call| Ok(ToolResult::new(&call.id, &call.name, "nothing"))))
}

#[test]
fn a_helper_is_of_the_conversation_s_connection_and_says_why_there_is_none() {
    let room = Room::new();
    let ending = Ending::default();
    let reaching = room.reaching(vec![says("Read.")], "", &[]);
    let said = reaching.delegate(&asker(Some("c-1")), ("Read it", 4), &mut no_tools(), &ending);
    assert_eq!(said, Some(Ok("Read.".to_string())));
    let none = reaching.delegate(&asker(None), ("Read it", 4), &mut no_tools(), &ending);
    assert_eq!(none, Some(Err("No connection is set up.".to_string())));
    let gone = reaching.consult(&asker(Some("gone")), ("Which?", &[]), &mut 0, &mut no_tools(), &ending);
    assert_eq!(gone, Some(Err("That connection is gone.".to_string())));
}

#[test]
fn an_end_is_heard_by_a_model_that_says_nothing() {
    let room = Room::new();
    quick(Duration::from_secs(5), || {
        let ending = Ending::default();
        let reaching = room.reaching(vec![hangs()], "", &[]);
        let (ends, began) = (ending.clone(), Instant::now());
        let ended = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            ends.end();
        });
        assert_eq!(reaching.delegate(&asker(Some("c-1")), ("Read it", 4), &mut no_tools(), &ending), None);
        let took = began.elapsed();
        ended.join().expect("ended");
        took
    });
    // What is over already begins nothing.
    let ending = Ending::default();
    ending.end();
    let reaching = room.reaching(vec![hangs()], "", &[]);
    assert_eq!(reaching.delegate(&asker(Some("c-1")), ("Read it", 4), &mut no_tools(), &ending), None);
}

/// Stopped as it is written, or in the moment it is answered: what it cost is in the traces, once.
#[test]
fn a_draft_that_is_stopped_is_in_the_traces_once() {
    let (by, asks) = (asker(Some("c-1")), Plain { traced: ("d", "w"), system: "Edit.".into(), words: "Words.".into() });
    for answered in [false, true] {
        let (room, ending) = (Room::new(), Ending::default());
        let ends = ending.clone();
        let round: Round = Box::new(move |_, stop, emit| {
            ends.end();
            assert!(stop.wait(Duration::from_mins(1)), "nobody stopped it");
            if answered {
                return emit(finished(StopReason::End, vec![Part::of_text("Edited.")]));
            }
            ControlFlow::Break(())
        });
        assert_eq!(room.reaching(vec![round], "", &[]).writes(&by, &asks, &ending), None);
        let trace = room.traces.recent().remove(0);
        assert_eq!((trace.end.as_str(), trace.rounds.len()), ("stopped", 1), "{answered}: {trace:?}");
        assert!(trace.usage.read() > 0 && (trace.usage.input == 10) == answered, "{trace:?}");
    }
}

#[test]
fn a_video_is_watched_with_the_key_for_videos_else_a_gemini_connection_s() {
    let models = r#"{"models":[{"name":"models/gemini-2.5-pro","supportedGenerationMethods":["generateContent"]}]}"#;
    let watched =
        r#"{"candidates":[{"content":{"parts":[{"text":"A made-up lantern deck."}]},"finishReason":"STOP"}]}"#;
    let title = r#"{"title":"Lanterns","author_name":"A made-up channel"}"#;
    let (at, heard) = server(vec![
        answer("200 OK", title),
        answer("200 OK", models),
        answer("200 OK", watched),
        answer("200 OK", watched),
    ]);
    let room = Room::new();
    let reaching = room.reaching(Vec::new(), &at, &[("connection:g-1", "made-up-connection-key"), (VIDEO_KEY, KEY)]);
    let ending = Ending::default();
    let Some(Watched::Seen { model, about, text }) = reaching.watch(&asker(None), "abc", Some("the lines"), &ending)
    else {
        panic!("it was not watched")
    };
    assert_eq!(text, "A made-up lantern deck.");
    assert_eq!(about, Some(("Lanterns".to_string(), Some("A made-up channel".to_string()))));
    let asked: Vec<String> = heard.try_iter().collect();
    assert!(asked[0].starts_with("GET /about/abc ") && !asked[0].contains(KEY), "a page of a title is told no key");
    assert!(asked[1].starts_with("GET /models?pageSize=200 ") && asked[1].contains(KEY), "{asked:#?}");
    assert!(asked[2].starts_with(&format!("POST /models/{model}:generateContent ")) && asked[2].contains("the lines"));
    assert!(!asked[2].contains("made-up-connection-key"), "the person's own for videos goes first");
}

/// It is paid for with the person's key whoever asked for it, in a talk of no swarm too: a run of that talk's own, with what it cost (B1744).
#[test]
fn a_video_watched_is_in_the_traces_with_what_it_cost() {
    let watched = r#"{"candidates":[{"content":{"parts":[{"text":"A deck."}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":100000,"candidatesTokenCount":1000,"thoughtsTokenCount":1000}}"#;
    for (model, cost) in [("gemini-2.5-pro", Some(0.15 + 0.015)), ("gemini-99-pro", None)] {
        let models =
            format!(r#"{{"models":[{{"name":"models/{model}","supportedGenerationMethods":["generateContent"]}}]}}"#);
        let (at, _heard) = server(vec![answer("200 OK", "{}"), answer("200 OK", &models), answer("200 OK", watched)]);
        let room = Room::new();
        let reaching = room.reaching(Vec::new(), &at, &[(VIDEO_KEY, KEY)]);
        assert!(matches!(reaching.watch(&asker(None), "abc", None, &Ending::default()), Some(Watched::Seen { .. })));
        let [run] = &room.traces.recent()[..] else { panic!("{:?}", room.traces.recent()) };
        assert_eq!((run.session.as_str(), run.mode.as_str(), run.model.as_str()), ("made-up-talk", "video", model));
        assert_eq!((run.usage.input, run.usage.output), (100_000, 2_000));
        assert_eq!(run.cost_usd.map(|c| (c * 1e6).round()), cost.map(|c: f64| (c * 1e6).round()));
        let says = run_trace::run_words(run);
        assert!(says.starts_with(&format!("A video watched by {model}")), "{says}");
        assert!(says.contains(if cost.is_some() { "\u{2248} $0.17" } else { "no price known, counted as nothing" }));
        // A connection of its own or none: what the week came to says it once.
        let on = asker(None).prefs.connections;
        let [(name, spent)] = &spend::others(&room.traces.recent(), run.ended, &on)[..] else { panic!("one line") };
        assert_eq!((name.as_str(), spent.week.runs), (format!("Videos watched by {model}").as_str(), 1));
        let mut same = on.clone();
        same[0].model = model.to_string();
        assert!(spend::others(&room.traces.recent(), run.ended, &same).is_empty());
    }
}

#[test]
fn a_video_with_no_key_asks_nobody_and_a_failure_holds_none() {
    let room = Room::new();
    let ending = Ending::default();
    let blank = room.reaching(Vec::new(), "http://127.0.0.1:9", &[(VIDEO_KEY, " ")]);
    assert_eq!(blank.watch(&asker(None), "abc", None, &ending), Some(Watched::NeedsKey));
    let refused = format!(r#"{{"error":{{"code":400,"message":"API key {KEY} not valid"}}}}"#);
    let (at, _heard) =
        server(vec![answer("500 Oh", "{}"), answer("400 Bad Request", &refused), answer("400 Bad Request", &refused)]);
    let reaching = room.reaching(Vec::new(), &at, &[("connection:g-1", KEY)]);
    let Some(Watched::Failed(why)) = reaching.watch(&asker(None), "abc", None, &ending) else {
        panic!("it was refused")
    };
    assert!(!why.contains(KEY) && !why.is_empty(), "{why}");
}

/// A key is told to its own provider and to nobody else: another connection's is never tried on Gemini.
#[test]
fn a_video_is_never_asked_for_with_another_providers_key() {
    let room = Room::new();
    let by = Asker {
        prefs: kotlinx::decode(
            r#"{"connections":[{"id":"o-1","provider":"openai","model":"m"},{"id":"g-1","provider":"gemini","model":"m"}]}"#,
            &SESSION_JSON,
        )
        .expect("settings"),
        ..asker(None)
    };
    let another = room.reaching(Vec::new(), "http://127.0.0.1:9", &[("connection:o-1", "another-made-up-key")]);
    assert_eq!(another.watch(&by, "abc", None, &Ending::default()), Some(Watched::NeedsKey));
}

/// A critic's round: one call of `tool` with `input`.
fn verdict(tool: &'static str, input: &'static str) -> Round {
    scripted::says(move || {
        let input = match parse(input).expect("JSON") {
            Element::Object(o) => o,
            other => panic!("{other:?}"),
        };
        let use_ = ToolUse { id: "v".into(), name: tool.into(), input, extra: None, extra_from: String::new() };
        scripted::finished(StopReason::ToolUse, vec![Part::ToolUse(use_)])
    })
}

fn package(main: &str) -> CodePackage {
    let text =
        format!(r#"{{"name":"odds","version":2,"kind":"instrument","summary":"s","main":"{main}","tests":"t"}}"#);
    code_package::read(Some(&text)).expect("a package")
}

fn judged(by: &Asker, main: &str, rounds: Vec<Round>) -> Verdict {
    let room = Room::new();
    let gates = kotlinx::decode::<Admission>(r#"{"gates":[]}"#, &SESSION_JSON).expect("gates");
    room.reaching(rounds, "", &[]).critic(by, (&package(main), &gates), &Ending::default()).expect("not ended")
}

#[test]
fn only_a_critic_s_own_pass_lets_a_package_in() {
    let by = asker(Some("c-1"));
    let pass = r#"{"verdict":"pass","why":"Nothing to fault."}"#;
    let said = judged(&by, "m", vec![verdict("critic_verdict", pass), says("Done.")]);
    assert_eq!((said.gate.ok, said.gate.words.as_str(), said.model.as_str()), (true, "Nothing to fault.", "scripted"));
    // The first word stands: a veto is never talked round.
    let veto = r#"{"verdict":"veto","why":"It reads the time."}"#;
    let said = judged(&by, "m", vec![verdict("critic_verdict", veto), verdict("critic_verdict", pass), says("Done.")]);
    assert_eq!((said.gate.ok, said.gate.words.as_str()), (false, "vetoed: It reads the time."));
    // Words, another tool's call and a verdict that is neither are no pass.
    let silent: [Vec<Round>; 3] = [
        vec![says("pass")],
        vec![verdict("edit_deck", pass), says("Done.")],
        vec![verdict("critic_verdict", r#"{"verdict":"maybe","why":""}"#), says("Done.")],
    ];
    for rounds in silent {
        let said = judged(&by, "m", rounds);
        assert!(!said.gate.ok && said.gate.words.contains("gave no verdict"), "{}", said.gate.words);
    }
}

/// What a swarm's root or one of its agents has judged or watched is in its crew's log, and so in its budget; what a conversation without one
/// asks is in no log, nor is a tool's call taken for one of the root's own (B1632).
#[test]
fn what_a_crew_asks_of_a_model_beside_its_talk_is_the_crews() {
    let (room, desk) = (Room::new(), crew_room::Room::new());
    let profile =
        RunProfile { budget: RunBudget::of_minutes(30), ..run_profile::preset(run_profile::STUDY, "ask", None, None) };
    desk.crews.begin("swarm", &profile).expect("begun");
    desk.mind(|_, _, _| vec![crew_room::answers("Report")]);
    assert!(!desk.tool("swarm", "agent_spawn", r#"{"role":"scout","brief":"one"}"#).is_error);
    assert!(!desk.tool("swarm", "agent_wait", "{}").is_error);
    let spent = |of: &str| {
        let log = desk.crews.of(of).entries();
        let own = |e: &&CrewEntry| e.kind == crew_log::SPENT && e.text == "asked beside its conversation";
        log.iter().filter(own).map(|e| (e.from.clone(), e.input, e.output, e.cost_usd)).collect::<Vec<_>>()
    };
    assert!(spent("swarm").is_empty());
    let gates = kotlinx::decode::<Admission>(r#"{"gates":[]}"#, &SESSION_JSON).expect("gates");
    let pass = r#"{"verdict":"pass","why":"Nothing to fault."}"#;
    let judges = |of: Option<(&str, &str)>| {
        let reaching = room.reaching(vec![verdict("critic_verdict", pass), says("Done.")], "", &[]);
        assert!(reaching.crews.set((*desk.crews).clone()).is_ok());
        let by = Asker { crew: of.map(|(of, task)| (of.into(), task.into())), ..asker(Some("c-1")) };
        assert!(reaching.critic(&by, (&package("m"), &gates), &Ending::default()).expect("not ended").gate.ok);
    };
    judges(Some(("swarm", ROOT)));
    judges(Some(("swarm", "t1")));
    judges(Some(("a talk", ROOT)));
    judges(None);
    let who = spent("swarm").into_iter().map(|(from, input, output, _)| (from, input, output)).collect::<Vec<_>>();
    let of = |from: &str| (from.to_string(), 10, 2);
    assert_eq!(who, [of(ROOT), of(ROOT), of("t1"), of("t1")], "both rounds of each");
    assert!(spent("a talk").is_empty());

    let models = r#"{"models":[{"name":"models/gemini-2.5-pro","supportedGenerationMethods":["generateContent"]}]}"#;
    let watched = r#"{"candidates":[{"content":{"parts":[{"text":"A deck."}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":1000000,"candidatesTokenCount":100}}"#;
    let (at, _heard) = server(vec![answer("200 OK", "{}"), answer("200 OK", models), answer("200 OK", watched)]);
    let reaching = room.reaching(Vec::new(), &at, &[(VIDEO_KEY, KEY)]);
    assert!(reaching.crews.set((*desk.crews).clone()).is_ok());
    let by = Asker { crew: Some(("swarm".into(), ROOT.into())), ..asker(None) };
    assert!(matches!(reaching.watch(&by, "abc", None, &Ending::default()), Some(Watched::Seen { .. })));
    let (from, input, output, cost) = spent("swarm").pop().expect("counted");
    assert_eq!((from.as_str(), input, output), (ROOT, 1_000_000, 100));
    assert!(cost.is_some_and(|cost| cost > 1.0), "{cost:?}");
    let all = desk.crews.of("swarm").snapshot().spent;
    assert!(all.input > 1_000_000, "the budget reads it: {all:?}");
    assert_eq!(desk.crews.cut_off("swarm"), None);

    // By a model without a price: it costs nothing in a budget of dollars, and that is said.
    for said in ["1 video was not priced.", "2 videos were not priced."] {
        let models = models.replace("gemini-2.5-pro", "gemini-99-pro");
        let (at, _heard) = server(vec![answer("200 OK", "{}"), answer("200 OK", &models), answer("200 OK", watched)]);
        let reaching = room.reaching(Vec::new(), &at, &[(VIDEO_KEY, KEY)]);
        assert!(reaching.crews.set((*desk.crews).clone()).is_ok());
        assert!(matches!(reaching.watch(&by, "abc", None, &Ending::default()), Some(Watched::Seen { .. })));
        let log = desk.crews.of("swarm").entries();
        let last = log.iter().rfind(|e| e.kind == crew_log::SPENT).expect("counted");
        assert_eq!((last.input, last.cost_usd), (1_000_000, Some(0.0)));
        assert_eq!(desk.crews.cut_off("swarm").as_deref(), Some(said));
    }
}

#[test]
fn a_critic_that_cannot_read_it_lets_nothing_in() {
    let mut codex = asker(Some("c-1"));
    codex.connection.as_mut().expect("one").provider = "codex".into();
    let long = "x".repeat(60_000);
    let closed = [
        (asker(None), "m", "no connection is set up"),
        (codex, "m", "never runs on Codex"),
        (asker(Some("c-1")), long.as_str(), "main is 60000 characters"),
        (asker(Some("gone")), "m", "That connection is gone."),
    ];
    for (by, main, why) in closed {
        let said = judged(&by, main, Vec::new());
        assert!(!said.gate.ok && said.gate.words.contains(why), "{}", said.gate.words);
    }
    // A model that fails is no pass, and one ended says nothing at all.
    let failed = scripted::says(|| BackendEvent::Failed { message: "No.".into(), auth: false, retryable: false });
    assert!(!judged(&asker(Some("c-1")), "m", vec![failed]).gate.ok);
    let (room, ending) = (Room::new(), Ending::default());
    ending.end();
    let gates = kotlinx::decode::<Admission>(r#"{"gates":[]}"#, &SESSION_JSON).expect("gates");
    let reaching = room.reaching(vec![hangs()], "", &[]);
    assert_eq!(reaching.critic(&asker(Some("c-1")), (&package("m"), &gates), &ending), None);
}

#[test]
fn a_command_line_app_reaches_the_critic_s_one_tool_through_a_server_of_its_own() {
    let room = Room::new();
    let served = Arc::new(Mutex::new(None));
    let saw = Arc::clone(&served);
    let mut reaching = room.reaching(Vec::new(), "", &[]);
    reaching.backend = Box::new(move |_, handle, _| {
        *saw.lock().expect("saw") = Some(handle.is_some());
        Err("Not run here.".to_string())
    });
    let gates = kotlinx::decode::<Admission>(r#"{"gates":[]}"#, &SESSION_JSON).expect("gates");
    let mut by = asker(Some("c-1"));
    for (provider, own) in [("claude-code", true), ("gemini", false)] {
        by.connection.as_mut().expect("one").provider = provider.into();
        let said = reaching.critic(&by, (&package("m"), &gates), &Ending::default()).expect("not ended");
        assert!(!said.gate.ok);
        assert_eq!(*served.lock().expect("served"), Some(own), "{provider}");
    }
}

/// Words asked for by themselves have no tool and nothing of the conversation, and one cut short is no answer.
#[test]
fn words_are_written_in_one_request_with_no_tool_or_not_at_all() {
    let room = Room::new();
    let asks =
        Plain { traced: ("chapter-pass", "writing-pass"), system: "Copyedit.".into(), words: "A passage.".into() };
    let by = asker(Some("c-1"));
    let writes = |round: Round| room.reaching(vec![round], "", &[]).writes(&by, &asks, &Ending::default());
    let said: Round = Box::new(|request, _, emit| {
        assert_eq!((request.system.as_str(), request.model.as_str()), ("Copyedit.", "scripted"));
        assert_eq!((request.effort.as_str(), request.max_turns, request.server_web), ("low", Some(1), false));
        assert!(request.tools.is_empty());
        assert_eq!(request.history.iter().map(neue_core::ai::chat::ChatTurn::text).collect::<Vec<_>>(), ["A passage."]);
        emit(finished(StopReason::End, vec![Part::of_text("{}")]))
    });
    assert_eq!(writes(said), Some(Ok("{}".to_string())));
    let cut: Round = Box::new(|_, _, emit| emit(finished(StopReason::MaxTokens, vec![Part::of_text("{\"1\":")])));
    assert_eq!(writes(cut), Some(Err("The assistant did not finish the draft. Try again.".to_string())));
    let none: Round = Box::new(|_, _, emit| emit(finished(StopReason::End, Vec::new())));
    assert_eq!(writes(none), Some(Err("No draft was returned. Try again.".to_string())));
    let failed: Round =
        Box::new(|_, _, emit| emit(BackendEvent::Failed { message: "Refused.".into(), auth: true, retryable: false }));
    assert_eq!(writes(failed), Some(Err("Refused.".to_string())));
    // Each is a run of its own in the traces.
    let kept = room.traces.recent();
    assert!(kept.iter().all(|run| run.mode == "chapter-pass" && run.session == "writing-pass"), "{kept:?}");
    assert_eq!(kept.len(), 4);
    let ending = Ending::default();
    let ends = ending.clone();
    let stopped = std::thread::scope(|scope| {
        let asking = scope.spawn(|| room.reaching(vec![hangs()], "", &[]).writes(&by, &asks, &ending));
        std::thread::sleep(Duration::from_millis(20));
        ends.end();
        asking.join().expect("over")
    });
    assert_eq!(stopped, None);
    let nobody = room.reaching(Vec::new(), "", &[]).writes(&asker(None), &asks, &Ending::default());
    assert_eq!(nobody, Some(Err("No connection is set up.".to_string())));
}

fn a_hand(light: bool) -> Question {
    Question {
        traced: ("shootout-judge", "shootout"),
        system: "Judge.".into(),
        words: "A hand.".into(),
        tool: ToolSpec::new("shootout_judge", "", Object::default(), ToolGroup::App),
        steps: 3,
        light,
        silent: "It said nothing.",
    }
}

/// On the desk each of Shootout's questions is a task of a crew of its own: seen there, one at a time, and ended by its Stop as
/// by whoever asked.
#[test]
fn a_question_of_shootout_s_is_a_task_of_its_own_crew() {
    let (room, desk) = (Room::new(), crew_room::Room::new());
    let by = asker(Some("c-1"));
    let judged = |rounds: Vec<Round>| Judged::new(Arc::new(room.reaching(rounds, "", &[])), (*desk.crews).clone(), 7);
    let takes = || -> Takes { Box::new(|_, _| Ok(())) };
    let tasks = || desk.crews.of("shootout-7-0").snapshot().tasks;
    let right = verdict("shootout_judge", r#"{"verdict":"pass"}"#);
    let said = judged(vec![right]).question(&by, &a_hand(true), takes(), &Ending::default());
    assert_eq!(said, Some(Ok(())));
    let seen = tasks();
    assert_eq!((seen.len(), seen[0].state, seen[0].role.as_str()), (1, TaskState::Done, "judge"));
    // Why there was no answer is said as it is where no crew runs.
    let said = judged(vec![says("A lantern.")]).question(&by, &a_hand(true), takes(), &Ending::default());
    assert_eq!(said, Some(Err("It said nothing.".to_string())));
    // Its Stop ends the request under way, and says so.
    let stops = std::thread::scope(|scope| {
        let asking = scope.spawn(|| judged(vec![hangs()]).question(&by, &a_hand(true), takes(), &Ending::default()));
        crew_room::until("under way", || tasks().iter().any(|t| t.state == TaskState::Running));
        desk.crews.stop("shootout-7-0");
        asking.join().expect("over")
    });
    assert_eq!(stops, Some(Err("The check was stopped.".to_string())));
    // Whoever asked let go of it: it says nothing, and the task is no longer at work.
    let ending = Ending::default();
    let let_go = std::thread::scope(|scope| {
        let asking = scope.spawn(|| judged(vec![hangs()]).question(&by, &a_hand(true), takes(), &ending));
        crew_room::until("under way again", || tasks().iter().any(|t| t.state == TaskState::Running));
        ending.end();
        asking.join().expect("over")
    });
    assert_eq!(let_go, None);
    crew_room::until("its end", || !tasks().iter().any(|t| matches!(t.state, TaskState::Running | TaskState::Queued)));
}

/// A question that takes the answer called `right` alone, and what each answer said to it was.
fn asked(by: &Asker, rounds: Vec<Round>, light: bool) -> (Option<Result<(), String>>, usize) {
    let room = Room::new();
    let asks = a_hand(light);
    let tried = Arc::new(Mutex::new(0));
    let counts = Arc::clone(&tried);
    let takes: Takes = Box::new(move |input, model| {
        assert_eq!(model, "scripted");
        *counts.lock().expect("counts") += 1;
        if input.get("verdict").and_then(Element::content) == Some("pass") { Ok(()) } else { Err("Not that.".into()) }
    });
    let said = room.reaching(rounds, "", &[]).question(by, &asks, takes, &Ending::default());
    let tried = *tried.lock().expect("tried");
    (said, tried)
}

#[test]
fn a_question_is_over_with_the_first_answer_that_is_taken() {
    let by = asker(Some("c-1"));
    let right = r#"{"verdict":"pass"}"#;
    let never = || -> Round { Box::new(|_, _, _| panic!("it was asked again")) };
    let (said, tried) = asked(&by, vec![verdict("shootout_judge", right), never()], true);
    assert_eq!((said, tried), (Some(Ok(())), 1));
    // What is wrong with one is told to the model, which tries again.
    let hears: Round = Box::new(|request, _, emit| {
        let told = request
            .history
            .iter()
            .flat_map(|t| &t.parts)
            .any(|p| matches!(p, Part::ToolResult(r) if r.is_error && r.content == "Not that."));
        assert!(told, "it was told what was wrong");
        let input = match parse(r#"{"verdict":"pass"}"#).expect("JSON") {
            Element::Object(o) => o,
            other => panic!("{other:?}"),
        };
        let name = "shootout_judge".into();
        let call = ToolUse { id: "v2".into(), name, input, extra: None, extra_from: String::new() };
        emit(scripted::finished(StopReason::ToolUse, vec![Part::ToolUse(call)]))
    });
    let (said, tried) = asked(&by, vec![verdict("shootout_judge", r#"{"verdict":"no"}"#), hears, never()], true);
    assert_eq!((said, tried), (Some(Ok(())), 2));
}

#[test]
fn a_question_with_no_answer_says_why() {
    let by = asker(Some("c-1"));
    let (said, tried) = asked(&by, vec![says("Words.")], true);
    assert_eq!((said, tried), (Some(Err("It said nothing.".into())), 0));
    // Another tool is never run, nor offered.
    let (said, tried) = asked(&by, vec![verdict("get_deck", r#"{"verdict":"pass"}"#), says("Words.")], true);
    assert_eq!((said, tried), (Some(Err("It said nothing.".into())), 0));
    assert_eq!(asked(&asker(None), Vec::new(), true).0, Some(Err("No connection.".into())));
    assert_eq!(asked(&asker(Some("gone")), Vec::new(), true).0, Some(Err("That connection is gone.".into())));
}

#[test]
fn a_question_offers_its_one_tool_and_asks_as_hard_as_the_person_chose() {
    for (provider, chosen, light, effort) in
        [("anthropic", "", true, "low"), ("anthropic", "high", true, "high"), ("anthropic", "", false, "")]
    {
        let mut by = asker(Some("c-1"));
        by.connection.as_mut().expect("one").provider = provider.into();
        by.prefs.effort = chosen.into();
        let default = providers::by_id(Some(provider)).expect("known").default_effort;
        let wanted = if effort.is_empty() { default } else { effort };
        let looks: Round = Box::new(move |request, _, emit| {
            let offered: Vec<&str> = request.tools.iter().map(|t| t.name.as_str()).collect();
            assert_eq!((offered.as_slice(), request.effort.as_str()), (["shootout_judge"].as_slice(), wanted));
            assert!(!request.server_web && request.history.len() == 1);
            emit(scripted::finished(StopReason::End, vec![Part::of_text("Words.")]))
        });
        assert!(asked(&by, vec![looks], light).0.expect("not ended").is_err());
    }
}
