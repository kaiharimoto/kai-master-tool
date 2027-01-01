//! `CliQueueTest` and `PrivateFoldersTest`'s part that starts a program, transcribed by name, and what Kotlin has no test of:
//! both apps' streams, a limit met, a sign-in gone, an app too old, and a stop in every state. A stand-in plays both apps:
//! neither is ever run, and every token, name and model here is made up.

mod common;
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::cell::Cell;
use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{StandIn, alive, eventually};
use neue_ai::cli_backend::{CliApp, CliBackend, Reaches};
use neue_ai::private_folders;
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Spent, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Context, Image, Part, Role, Text, ToolResult};
use neue_core::ai::crew::taint;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::json::Object;
use neue_net::live::Stop;
use quick::quick;

const TOKEN: &str = "tok-in-memory";
const INIT: &str = r#"out {"type":"system","subtype":"init","session_id":"s1","model":"made-up-1","mcp_servers":[]}"#;
/// The model has begun to answer.
const ANSWERS: &str = r#"out {"type":"stream_event","event":{"type":"message_start"}}"#;
const NOTED: &str =
    r#"out {"type":"assistant","message":{"model":"made-up-2","content":[{"type":"text","text":"Noted."}]}}"#;
const DONE: &str =
    r#"out {"type":"result","subtype":"success","result":"Noted.","usage":{"input_tokens":1,"output_tokens":2}}"#;

struct One {
    app: StandIn,
    backend: CliBackend,
    stop: Stop,
}

impl One {
    fn claude(plan: &[&str]) -> Self {
        Self::at(CliApp::Claude, StandIn::named("claude", &plan.join("\n")), "http://127.0.0.1:1/mcp")
    }

    fn codex(plan: &[&str]) -> Self {
        Self::at(CliApp::Codex, StandIn::named("codex", &plan.join("\n")), "http://127.0.0.1:1/mcp")
    }

    fn at(which: CliApp, app: StandIn, url: &str) -> Self {
        let stop = Stop::new();
        let reaches = Reaches { url: url.to_string(), token: TOKEN.to_string() };
        let folders = (&*app.at("cli-run"), &*app.at("ai"));
        let program = app.program.display().to_string();
        let backend = CliBackend::new(which, &program, folders, reaches, stop.clone(), Box::new(|| 1234));
        Self { app, backend, stop }
    }

    fn turn(&mut self, request: &TurnRequest) -> Vec<BackendEvent> {
        self.fed(request, None)
    }

    fn fed(&mut self, request: &TurnRequest, inbox: Option<&mut dyn FnMut() -> Vec<Queued>>) -> Vec<BackendEvent> {
        let mut told = Vec::new();
        let _ = self.backend.turn(request, inbox, &mut |event| {
            told.push(event);
            ControlFlow::Continue(())
        });
        // Whatever became of it, nothing of the turn is left on the disk, and nothing it was given is.
        eventually("the turn's files gone", || left(&self.app).is_empty());
        told
    }

    fn args(&self) -> Vec<String> {
        self.app.read("args").split('\n').map(String::from).collect()
    }
}

fn left(app: &StandIn) -> Vec<PathBuf> {
    fs::read_dir(app.at("cli-run")).map(|all| all.flatten().map(|f| f.path()).collect()).unwrap_or_default()
}

fn request(words: &str) -> TurnRequest {
    TurnRequest::new("system words", vec![ChatTurn::new(Role::User, vec![text(words)], 0)], Vec::new())
}

fn text(words: &str) -> Part {
    Part::Text(Text { text: words.to_string() })
}

fn after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|at| args.get(at + 1)).cloned()
}

fn failed(events: &[BackendEvent]) -> (&str, bool) {
    match events.last() {
        Some(BackendEvent::Failed { message, auth, retryable: false }) => (message, *auth),
        other => panic!("{other:?}"),
    }
}

fn finished(events: &[BackendEvent]) -> (&str, &str) {
    match events.last() {
        Some(BackendEvent::Finished { text, served, .. }) => (text, served),
        other => panic!("{other:?}"),
    }
}

/// `aQueuedMessageIsThePersonsAsSoonAsItIsWrittenWhileTheAppIsSilent`.
#[test]
fn a_queued_message_is_the_persons_as_soon_as_it_is_written_while_the_app_is_silent() {
    let mut one = One::claude(&["args args", "line first", INIT, ANSWERS, "line second", NOTED, DONE, "all rest"]);
    let asked = Cell::new(0);
    let mut inbox = || {
        asked.set(asked.get() + 1);
        // Not there the first time it is looked for: it is looked for again.
        if asked.get() == 2 { vec![Queued { text: "Keep three of the made-up card".into() }] } else { Vec::new() }
    };
    let events = one.fed(&request("Read the field"), Some(&mut inbox));
    let delivered = events.iter().position(|e| matches!(e, BackendEvent::Delivered(_))).expect("delivered");
    let words = events.iter().position(|e| matches!(e, BackendEvent::TextDelta(_))).expect("words");
    assert!(delivered < words, "shown before the app said anything more: {events:?}");
    let BackendEvent::Delivered(turn) = &events[delivered] else { unreachable!() };
    assert_eq!((turn.person_words(), turn.at), (vec!["Keep three of the made-up card".to_string()], 1234));
    assert_eq!(finished(&events), ("Noted.", "made-up-2"));
    assert_eq!(after(&one.args(), "--input-format").as_deref(), Some("stream-json"));
    assert!(one.app.read("first").contains(r#""text":"Read the field""#) && one.app.read("first").ends_with("}\n"));
    assert!(one.app.read("second").contains("Keep three of the made-up card"));
    assert!(one.app.read("rest").is_empty(), "its input is closed at its result");
    // It is looked for no more often than it needs to be, and never once the answer is there.
    assert!(asked.get() < 40, "{}", asked.get());
}

/// `wordsWrittenMidMessageAreTakenOnlyByTheNextOne`: neither the message under way nor its end has read them; the first one begun
/// after a tool's answer has. Two of them, with a tool's answer in between: the second is still to be read.
#[test]
fn words_written_mid_message_are_taken_only_by_the_next_one() {
    let call = r#"out {"type":"assistant","message":{"model":"made-up-2","content":[{"type":"tool_use","id":"t","name":"mcp__neue__get_deck","input":{}}]}}"#;
    let answer =
        r#"out {"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t","content":"x"}]}}"#;
    let told = |plan: &[&str], many: usize| {
        let mut there: Vec<_> = (0..many).map(|n| Queued { text: format!("Keep three, {n}") }).rev().collect();
        let events = One::claude(plan).fed(&request("Read the field"), Some(&mut || there.pop().into_iter().collect()));
        let mark = |e: &BackendEvent| match e {
            BackendEvent::Taken(left) => Some(format!("but {left}")),
            BackendEvent::Delivered(_) => Some("written".to_string()),
            _ => None,
        };
        events.iter().filter_map(mark).collect::<Vec<_>>()
    };
    let mid = ["line first", INIT, ANSWERS, "line second", "sleep 200", call, "err It broke", "exit 1"];
    assert_eq!(told(&mid, 1), ["but 0", "written"]);
    let read = ["line first", INIT, ANSWERS, "line second", "sleep 200", call, answer, ANSWERS, NOTED, DONE];
    assert_eq!(told(&read, 1), ["but 0", "written", "but 0"]);
    let two = ["line a", INIT, ANSWERS, "line b", "sleep 200", call, answer, "line c", "sleep 200", ANSWERS, "exit 1"];
    assert_eq!(told(&two, 2), ["but 0", "written", "written", "but 1"]);
    // An answer that came in the moment they were written: the message after it may have been begun without them.
    let crossed = ["line first", INIT, ANSWERS, "line second", call, answer, ANSWERS, "exit 1"];
    assert_eq!(told(&crossed, 1), ["but 0", "written"]);
    // Where that message calls a tool, the app's own among them, it may be doing what they asked for: they are read.
    let acted = ["line first", INIT, ANSWERS, "line second", call, answer, ANSWERS, call, "exit 1"];
    assert_eq!(told(&acted, 1), ["but 0", "written", "but 0"]);
    let whole = ["line first", INIT, ANSWERS, "line second", call, answer, ANSWERS, NOTED, DONE];
    assert_eq!(told(&whole, 1), ["but 0", "written", "but 0"]);
}

/// Its lines come late, and a Stop before them: what it had read by then is known to the run after it, which waits for them, and what it
/// had not read is told again. Of one that names what it reads, of one that does not, and of Codex (B1621).
#[test]
fn what_a_stopped_program_had_read_is_not_told_it_again() {
    let call = r#"out {"type":"assistant","message":{"model":"made-up-2","content":[{"type":"tool_use","id":"t","name":"mcp__neue__get_deck","input":{}}]}}"#;
    let answer =
        r#"out {"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t","content":"x"}]}}"#;
    // A conversation of its own: the other tests' programs are at work on theirs.
    let init = INIT.replace("s1", "late");
    let init = init.as_str();
    let begins = ["line first", "back first", init, ANSWERS, call, "line second"];
    let read = [&begins[..], &[answer, "back second", ANSWERS, "pid said", "rest"]].concat();
    // Said back and no message begun on it: nothing came of it.
    let taken_in = [&begins[..], &[answer, "back second", "pid said", "rest"]].concat();
    // Both are heard in one breath: by the clock alone nobody could tell.
    let unread = [&begins[..], &[answer, ANSWERS, call, "pid said", "rest"]].concat();
    let nameless = ["line first", init, ANSWERS, "line second", "sleep 200", call, answer, ANSWERS, "pid said", "rest"];
    for (plan, knew) in [(&read[..], true), (&taken_in, false), (&unread, false), (&nameless, true)] {
        let mut one = One::claude(plan);
        let mut there = vec![Queued { text: "Keep three".into() }];
        let (stop, said) = (one.stop.clone(), one.app.at("said"));
        let mut told = Vec::new();
        let _ = one.backend.turn(&request("Read the field"), Some(&mut || std::mem::take(&mut there)), &mut |event| {
            if stop.stopped() {
                return ControlFlow::Break(());
            }
            // Whoever hears of its lines is kept busy until it has printed them all.
            let queued = matches!(event, BackendEvent::Delivered(_));
            told.push(event);
            if queued {
                eventually("all said", || said.exists());
                stop.stop();
            }
            ControlFlow::Continue(())
        });
        let Some(BackendEvent::Delivered(queued)) = told.last() else { panic!("{plan:?}: {told:?}") };
        assert!(told.contains(&BackendEvent::Taken(0)), "{told:?}");
        let mut again = request("Read the field");
        again.history[0].taken = true;
        again.history.extend([queued.clone(), ChatTurn::new(Role::User, vec![text("Go on")], 0)]);
        again.resume = Some("late".into());
        fs::write(one.app.at("plan"), ["line next", "back next", init, ANSWERS, NOTED, DONE].join("\n"))
            .expect("its plan");
        one.backend.under(Stop::new());
        let events = one.fed(&again, Some(&mut Vec::new));
        let heard = one.app.read("next");
        assert!(heard.contains("Go on"), "{heard}");
        assert_eq!(heard.contains("Keep three"), !knew, "{plan:?}: {heard}");
        assert_eq!(events[0] == BackendEvent::Taken(1), knew, "{plan:?}: {events:?}");
        assert_eq!(finished(&events).0, "Noted.");
        // Told once, it is not told of again.
        assert!(neue_ai::last_words::of("late", &Stop::new()).is_empty());
    }
    // Codex has its one message, and had begun on it.
    let mut one = One::codex(&[
        r#"out {"type":"thread.started","thread_id":"t1"}"#,
        "all first",
        r#"out {"type":"item.started","item":{"id":"i","type":"mcp_tool_call","server":"neue","tool":"get_deck"}}"#,
        "pid said",
        "rest",
    ]);
    let (stop, said) = (one.stop.clone(), one.app.at("said"));
    let _ = one.backend.turn(&request("Read the field"), Some(&mut Vec::new), &mut |event| {
        assert_eq!(event, BackendEvent::Session("t1".into()));
        eventually("all said", || said.exists());
        stop.stop();
        ControlFlow::Continue(())
    });
    let mut again = request("Read the field");
    again.history.push(ChatTurn::new(Role::User, vec![text("Go on")], 0));
    again.resume = Some("t1".into());
    let plan = ["all next", r#"out {"type":"thread.started","thread_id":"t1"}"#];
    fs::write(one.app.at("plan"), plan.join("\n")).expect("its plan");
    one.backend.under(Stop::new());
    assert_eq!(one.fed(&again, Some(&mut Vec::new))[0], BackendEvent::Taken(1));
    assert_eq!(one.app.read("next"), "Go on");
}

/// `aProgramThatEndsWithNoResultEndsTheRunThoughStdinWasOpen`.
#[test]
fn a_program_that_ends_with_no_result_ends_the_run_though_its_input_was_open() {
    let mut one = One::claude(&["line first", INIT, "err Invalid API key · Please run /login", "exit 1"]);
    let events = one.fed(&request("Read the field"), Some(&mut Vec::new));
    assert_eq!(failed(&events), ("Invalid API key · Please run /login", true));
    assert_eq!(events[0], BackendEvent::Session("s1".into()));
}

/// Nor once its answer is there, though it is slow to go: what comes then is the next message.
#[test]
fn a_queue_is_left_alone_once_the_answer_is_there() {
    let mut asked = 0;
    let mut inbox = || {
        asked += 1;
        Vec::new()
    };
    let mut one = One::claude(&["line first", INIT, DONE, "sleep 1500"]);
    let _ = one.fed(&request("x"), Some(&mut inbox));
    assert!(asked <= 2, "{asked}");
}

/// Its message is the last thing the person said, whatever came after it, and its folder is its owner's alone.
#[test]
fn the_message_is_the_persons_last_and_the_folder_its_owners() {
    let mut asks = request("Side it");
    let result = Part::ToolResult(ToolResult::new("t", "made_up", "a result"));
    asks.history.push(ChatTurn::new(Role::Assistant, vec![text("Looking.")], 0));
    asks.history.push(ChatTurn::new(Role::User, vec![result], 0));
    let mut one = One::claude(&["all heard", DONE]);
    assert_eq!(finished(&one.turn(&asks)).0, "Noted.");
    assert_eq!(one.app.read("heard"), "Side it");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(one.app.at("cli-run")).expect("made").permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
    // Where it cannot be made, that is said and nothing is started.
    let mut one = One::claude(&["pid pid"]);
    fs::write(one.app.at("cli-run"), "a file").expect("written");
    let events = one.turn(&asks);
    assert!(!failed(&events).0.is_empty() && !failed(&events).1 && !one.app.at("pid").exists());
}

/// While it runs, its folder and both files, the token's among them, are their owner's alone.
#[cfg(unix)]
#[test]
fn nobody_else_may_read_what_a_turn_leaves_in_its_folder() {
    let mut one = One::claude(&["modes modes", DONE]);
    let _ = one.turn(&request("x"));
    assert_eq!(one.app.read("modes"), "700 600 600");
}

/// `whatIsQueuedStaysQueuedWhenTheAppNeverBegins`, and what is queued to a conversation it has lost.
#[test]
fn a_queue_is_left_alone_until_the_app_has_begun() {
    let queue = || {
        let mut there = vec![Queued { text: "And the side deck".into() }];
        move || std::mem::take(&mut there)
    };
    let login = r#"out {"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"Please run /login"}]}}"#;
    let refused = r#"out {"type":"result","subtype":"success","is_error":true,"result":"Please run /login"}"#;
    // It ends without a line; its first line is the refusal; it says who it is, and only then finds that nobody is signed in.
    let gone: [&[&str]; 4] = [
        &["sleep 700", "err Please run /login", "exit 1"],
        &[refused, "sleep 700"],
        &["line first", INIT, "sleep 700", login, "sleep 700", refused],
        &["line first", INIT, "sleep 700", "err Please run /login", "exit 1"],
    ];
    for plan in gone {
        let mut inbox = queue();
        let events = One::claude(plan).fed(&request("x"), Some(&mut inbox));
        assert!(!events.iter().any(|e| matches!(e, BackendEvent::Delivered(_))), "{plan:?}");
        assert_eq!((failed(&events).1, inbox().len()), (true, 1), "{plan:?}");
    }
    // A whole message is an answer too, though no word of it came before.
    let mut one = One::claude(&["line first", INIT, NOTED, "line second", DONE]);
    assert_eq!(finished(&one.fed(&request("x"), Some(&mut queue()))).0, "Noted.");
    assert!(one.app.read("second").contains("And the side deck"));

    let lost = "resumed No conversation found with session ID: x";
    let mut one = One::claude(&["sleep 700", lost, "line first", INIT, ANSWERS, "line second", NOTED, DONE]);
    let mut asks = request("Read the field");
    asks.resume = Some("x".into());
    let events = one.fed(&asks, Some(&mut queue()));
    assert_eq!(events.iter().filter(|e| matches!(e, BackendEvent::Delivered(_))).count(), 1);
    assert_eq!(finished(&events).0, "Noted.");
    assert!(one.app.read("second").contains("And the side deck"));
}

/// `aQueuedMessageGoesWithAConversationBegunAgain`.
#[test]
fn a_queued_message_goes_with_a_conversation_begun_again() {
    let queued = format!("queued {}", ANSWERS.strip_prefix("out ").expect("a line"));
    let lost = "resumed No conversation found with session ID: old";
    let mut one = One::claude(&[&queued, lost, "line again", INIT, NOTED, DONE]);
    let mut there = vec![Queued { text: "Keep three".into() }];
    let mut asks = request("Read the field");
    asks.resume = Some("old".into());
    let events = one.fed(&asks, Some(&mut || std::mem::take(&mut there)));
    assert_eq!(finished(&events).0, "Noted.");
    assert_eq!(events.iter().filter(|e| matches!(e, BackendEvent::Delivered(_))).count(), 1);
    assert!(one.app.read("queued").contains("Keep three"));
    let heard = one.app.read("again");
    assert!(heard.contains("Read the field") && heard.contains("Keep three"), "{heard}");
}

/// `withNoInboxTheProgramGetsPlainWordsOnAClosedStdinAsBefore`.
#[test]
fn with_no_inbox_the_program_gets_plain_words_on_a_closed_input_as_before() {
    let mut one = One::claude(&["all heard", "args args", DONE]);
    let events = one.turn(&request("Read the field"));
    assert_eq!(finished(&events).0, "Noted.");
    assert_eq!(one.app.read("heard"), "Read the field");
    let args = one.args();
    assert!(args.contains(&"-p".to_string()) && !args.contains(&"--input-format".to_string()));
}

/// `claudeCodeRunsInTheEmptyFolderAndItsTokenFileLastsTheTurnOnly`.
#[test]
fn claude_code_runs_in_the_empty_folder_and_its_token_file_lasts_the_turn_only() {
    let lost = "resumed No conversation found with session ID: old-session";
    let mut one = One::claude(&["all heard", "args args", "env env", lost, "place place", INIT, DONE]);
    let run = private_folders::prepare_cli_run(&one.app.at("")).expect("prepared");
    assert_eq!(run, one.app.at("cli-run"));
    let mut asks = request("Side it");
    asks.history = vec![
        ChatTurn::new(Role::User, vec![text("Build a deck")], 0),
        ChatTurn::new(Role::Assistant, vec![text("Built.")], 0),
        ChatTurn::new(Role::User, vec![Part::Context(Context { text: "Page: Builder".into() }), text("Side it")], 0),
    ];
    asks.resume = Some("old-session".into());
    // A conversation begun in the old folder: Claude Code cannot find it here, so its words go to a new session.
    let events = one.turn(&asks);
    let sessions: Vec<_> = events.iter().filter(|e| matches!(e, BackendEvent::Session(_))).collect();
    assert_eq!(sessions, [&BackendEvent::Session("s1".into())]);
    assert_eq!(finished(&events).0, "Noted.");
    let heard = one.app.read("heard");
    assert!(heard.contains("Person: Build a deck") && heard.contains("Ai: Built.") && heard.ends_with("\n\nSide it"));
    assert!(heard.contains("Page: Builder"));
    assert_eq!(after(&one.args(), "--resume"), None);

    // While it ran: this turn's instructions and configuration, nothing else, and where it was told they are.
    let place = one.app.read("place");
    let mut place = place.lines();
    let at = fs::canonicalize(place.next().expect("a folder")).expect("there");
    assert_eq!(at, fs::canonicalize(one.app.at("cli-run")).expect("there"));
    let mut files: Vec<&str> = place.collect();
    files.sort_unstable();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files[0].starts_with("mcp-") && files[0].contains(&format!("Bearer {TOKEN}")));
    assert!(files[1].starts_with("system-") && files[1].ends_with(" system words"));
    let args = one.args();
    for (flag, file) in [("--mcp-config", files[0]), ("--system-prompt-file", files[1])] {
        let said = PathBuf::from(after(&args, flag).expect(flag));
        assert!(said.is_absolute() && file.starts_with(said.file_name().and_then(|n| n.to_str()).expect("a name")));
    }
    // Neither the token nor a word of the conversation is in an argument, and the token is in no environment.
    for word in [TOKEN, "Build a deck", "Side it", "system words", "Page: Builder"] {
        assert!(!args.iter().any(|a| a.contains(word)), "{word}");
    }
    assert!(!one.app.read("env").contains(TOKEN));
}

/// One that lost its conversation after it began to answer is not asked twice, nor one that was carrying none on.
#[test]
fn a_lost_conversation_is_begun_again_once_and_only_before_a_word() {
    let lost = "err No conversation found with session ID: x";
    let mut asks = request("Side it");
    asks.resume = Some("x".into());
    let mut one = One::claude(&["count runs", lost, "exit 1"]);
    let events = one.turn(&asks);
    assert_eq!(one.app.read("runs"), "xx");
    assert_eq!(failed(&events), ("No conversation found with session ID: x", false));

    let mut one = One::claude(&["count runs", "args args", NOTED, lost, "exit 1"]);
    let events = one.turn(&asks);
    assert_eq!(one.app.read("runs"), "x");
    assert_eq!(events[..2], [BackendEvent::Taken(0), BackendEvent::TextDelta("Noted.".into())]);
    assert_eq!(events.len(), 3);
    assert_eq!(after(&one.args(), "--resume").as_deref(), Some("x"));

    asks.resume = Some(" ".into());
    let mut one = One::claude(&["count runs", lost, "exit 1"]);
    assert_eq!(failed(&one.turn(&asks)).0, "No conversation found with session ID: x");
    assert_eq!(one.app.read("runs"), "x");
}

#[test]
fn what_claude_code_says_went_wrong_is_what_is_told() {
    let limit = r#"out {"type":"result","subtype":"success","is_error":true,"result":"You have hit your limit"}"#;
    assert_eq!(failed(&One::claude(&[limit, "exit 1"]).turn(&request("x"))), ("You have hit your limit", false));
    let old = "err error: unknown option '--permission-prompts'";
    let events = One::claude(&["err first", old, "err  ", "exit 1"]).turn(&request("x"));
    assert_eq!(failed(&events), ("error: unknown option '--permission-prompts'", false));
    // Silent to its end: its name and its code.
    let name = format!("claude{} stopped (exit 9).", std::env::consts::EXE_SUFFIX);
    assert_eq!(failed(&One::claude(&["exit 9"]).turn(&request("x"))), (name.as_str(), false));
    // The token said back is not shown.
    let said = format!("err bad header Bearer {TOKEN}");
    assert_eq!(failed(&One::claude(&[&said, "exit 1"]).turn(&request("x"))).0, "bad header Bearer [a key, withheld]");
    let said = format!(r#"out {{"type":"result","is_error":true,"result":"no {TOKEN}"}}"#);
    assert_eq!(failed(&One::claude(&[&said]).turn(&request("x"))).0, "no [a key, withheld]");

    // One that is not there any more.
    let mut one = One::claude(&[]);
    fs::remove_file(&one.app.program).expect("gone");
    let said = one.turn(&request("x"));
    assert!(failed(&said).0.starts_with("Cannot run program \""), "{said:?}");
    assert!(!format!("{:?}", one.backend).contains(TOKEN));
}

#[test]
fn a_picture_goes_to_claude_code_in_its_words_and_to_codex_as_a_file_of_ais() {
    let picture = |file: &str| {
        let data = Some("bWFkZSB1cA==".to_string());
        Part::Image(Image { file: file.into(), mime: "image/png".into(), width: 1, height: 1, data })
    };
    let mut asks = request("");
    let names = ["images/s/a.png", "images/s/gone.png", "../outside.png", "images/s/b.png"];
    asks.history[0].parts.extend(names.map(picture));

    let mut one = One::claude(&["all heard", "args args", DONE]);
    let _ = one.turn(&asks);
    let heard = one.app.read("heard");
    assert_eq!(heard.matches(r#""data":"bWFkZSB1cA==""#).count(), 4);
    assert_eq!(after(&one.args(), "--input-format").as_deref(), Some("stream-json"));

    let codex = r#"out {"type":"turn.completed","usage":{}}"#;
    let mut one = One::codex(&["args args", codex]);
    fs::create_dir_all(one.app.at("ai/images/s")).expect("made");
    for file in ["ai/images/s/a.png", "ai/images/s/b.png", "outside.png"] {
        fs::write(one.app.at(file), "made up").expect("written");
    }
    fs::write(one.app.at("ai/MEMORY.md"), "made up").expect("written");
    fs::write(one.app.at("ai/images-of.png"), "made up").expect("written");
    #[cfg(unix)]
    for (to, link) in [("outside.png", "linked.png"), ("ai/MEMORY.md", "kept.png"), ("ai", "s/up")] {
        std::os::unix::fs::symlink(one.app.at(to), one.app.at("ai/images").join(link)).expect("linked");
    }
    let not = [
        "MEMORY.md",
        "images",
        "images/s",
        "images-of.png",
        "./images/s/a.png",
        "images/../MEMORY.md",
        "images/s/../s/a.png",
        "images//s/a.png",
        "images/s\\a.png",
        "images/linked.png",
        "images/kept.png",
        "images/s/up/MEMORY.md",
        "/images/s/a.png",
        "",
    ];
    asks.history[0].parts.extend(not.map(picture));
    // A name that is a whole path stands under Ai's folder or nowhere.
    let away = one.app.at("outside.png").display().to_string();
    asks.history[0].parts.push(picture(&away));
    let _ = one.turn(&asks);
    let root = one.app.at("ai");
    let want = ["images/s/a.png", "images/s/b.png"]
        .map(|f| std::path::absolute(root.join(f)).expect("whole").display().to_string())
        .join(",");
    let args = one.args();
    let given: Vec<_> = args.iter().filter_map(|a| a.strip_prefix("--image=")).collect();
    assert_eq!(given, [want.as_str()]);
}

/// Whatever Codex does by a tool of its own is told of, once, also what this app does not know and what is told of only once it is over; its
/// words, its list and a call of the app's own tools are not.
#[test]
fn every_tool_of_codexs_own_is_told_of() {
    let item = |line: &str, of: &str| format!(r#"out {{"type":"item.{line}","item":{{{of}}}}}"#);
    let plan = [
        r#"out {"type":"thread.started","thread_id":"t1"}"#.to_string(),
        item("started", r#""id":"1","type":"todo_list","items":[]"#),
        item("started", r#""id":"2","type":"made_up_call","tool":"look_around""#),
        item("updated", r#""id":"2","type":"made_up_call","tool":"look_around""#),
        item("completed", r#""id":"2","type":"made_up_call","tool":"look_around""#),
        item("completed", r#""id":"3","type":"file_change""#),
        item("completed", r#""id":"4","type":"command_execution","command":"ls""#),
        item("started", r#""id":"5","type":"mcp_tool_call","server":"neue","tool":"get_deck""#),
        item("completed", r#""id":"5","type":"mcp_tool_call","server":"neue","tool":"get_deck""#),
        item("completed", r#""id":"6","type":"mcp_tool_call","server":"theirs","tool":"todo_write""#),
        item("completed", r#""id":"7","type":"agent_message","text":"So.""#),
        r#"out {"type":"turn.completed","usage":{"input_tokens":5,"output_tokens":3}}"#.to_string(),
    ];
    let events = One::codex(&plan.iter().map(String::as_str).collect::<Vec<_>>()).turn(&request("x"));
    let seen: Vec<&str> = events
        .iter()
        .filter_map(|e| if let BackendEvent::ToolSeen { name, .. } = e { Some(&**name) } else { None })
        .collect();
    assert_eq!(seen, ["look_around", "file_change", "command", "theirs/todo_write"]);
    assert!(seen.iter().all(|name| taint::provider_reads(name)), "each is read as from outside");
}

/// Codex's own gate is open for the tools of the app's own server and for nothing else, in every kind of run: it is in its read-only sandbox,
/// asks nobody, and no other server's tools are named (B1624). One too old for it says that it refused, and the person hears it once.
#[test]
fn codex_is_let_at_the_apps_own_tools_and_at_nothing_else() {
    let web = || ToolSpec::new("web_search", "", Object::default(), ToolGroup::App);
    let kinds: [&dyn Fn(&mut TurnRequest); 5] = [
        &|_| {},
        &|asks| asks.resume = Some("t1".into()),
        &|asks| (asks.tools, asks.server_web) = (vec![web()], true),
        &|asks| (asks.model, asks.effort) = ("made-up-3".into(), "high".into()),
        &|asks| asks.max_turns = Some(3),
    ];
    let says = r#"out {"type":"thread.started","thread_id":"t1"}"#;
    for kind in kinds {
        let mut asks = request("x");
        kind(&mut asks);
        let mut one = One::codex(&["args args", says]);
        let _ = one.turn(&asks);
        let args = one.args();
        let gates: Vec<&str> =
            args.iter().map(String::as_str).filter(|a| a.contains("approv") || a.contains("bypass")).collect();
        assert_eq!(gates, ["approval_policy=never", "mcp_servers.neue.default_tools_approval_mode=approve"]);
        assert_eq!(after(&args, "-s").as_deref(), Some("read-only"));
        let features: Vec<&str> = args.iter().map(String::as_str).filter(|a| a.starts_with("features.")).collect();
        assert_eq!(features, ["features.multi_agent=false", "features.multi_agent_v2=false"]);
        assert!(
            args.iter().filter(|a| a.contains("mcp_servers.")).all(|a| a.starts_with("mcp_servers.neue.")),
            "{args:?}"
        );
    }
    let refused = r#"out {"type":"item.completed","item":{"type":"mcp_tool_call","server":"neue","tool":"edit_deck","result":null,"error":{"message":"user cancelled MCP tool call"},"status":"failed"}}"#;
    let events = One::codex(&[says, refused, refused, "exit 1"]).turn(&request("x"));
    let told =
        events.iter().filter(|e| matches!(e, BackendEvent::Status(why) if why.contains("Update Codex to 0.140")));
    assert_eq!(told.count(), 1, "{events:?}");
}

#[test]
fn codex_is_handed_its_instructions_once_and_its_token_by_its_environment() {
    let plan = [
        "all heard",
        "args args",
        "env env",
        r#"out {"type":"thread.started","thread_id":"t1"}"#,
        r#"out {"type":"item.completed","item":{"type":"agent_message","text":"One."}}"#,
        r#"out {"type":"item.started","item":{"type":"mcp_tool_call","server":"neue","tool":"made_up"}}"#,
        r#"out {"type":"item.completed","item":{"type":"agent_message","text":"Two."}}"#,
        r#"out {"type":"turn.completed","usage":{"input_tokens":5,"cached_input_tokens":2,"output_tokens":3}}"#,
    ];
    let mut one = One::codex(&plan);
    // It is handed no queue, though one is there: its words go as the next message.
    assert!(!one.backend.takes_queue_mid_run() && one.backend.runs_own_loop());
    let mut inbox = || -> Vec<Queued> { panic!("asked for the queue") };
    let mut asks = request("Read the field");
    (asks.model, asks.effort) = ("made-up-3".into(), "high".into());
    let events = one.fed(&asks, Some(&mut inbox));
    assert_eq!(events[0], BackendEvent::Session("t1".into()));
    assert_eq!(finished(&events), ("One.\n\nTwo.", ""));
    assert_eq!(one.app.read("heard"), "<instructions>\nsystem words\n</instructions>\n\nRead the field");
    let args = one.args();
    assert_eq!((after(&args, "-m").as_deref(), args.last().map(String::as_str)), (Some("made-up-3"), Some("-")));
    let folder = PathBuf::from(after(&args, "-C").expect("its folder"));
    assert!(folder.is_absolute() && folder == one.app.at("cli-run"));
    assert!(!args.iter().any(|a| a.contains(TOKEN) || a.contains("Read the field") || a.contains("system words")));
    assert!(one.app.read("env").contains(&format!("NEUE_MCP_TOKEN={TOKEN}")));

    asks.resume = Some("t1".into());
    let _ = one.turn(&asks);
    assert_eq!(one.app.read("heard"), "Read the field");
    assert_eq!(after(&one.args(), "resume").as_deref(), Some("t1"));
    // One it has lost, whatever its words for it, is begun again once, with its instructions.
    let mut one = One::codex(&["count runs", "all heard", "err Made-up words", "exit 1"]);
    assert_eq!(failed(&one.turn(&asks)).0, "Made-up words");
    assert_eq!((one.app.read("runs").as_str(), one.app.read("heard").contains("system words")), ("xx", true));

    // Not one that says why it did not answer.
    for why in ["unexpected status 401", "You\u{2019}ve hit your usage limit."] {
        let refused = format!(r#"out {{"type":"turn.failed","error":{{"message":"{why}"}}}}"#);
        let mut one = One::codex(&["count runs", &refused, "exit 1"]);
        let limit = why.contains("limit");
        let said = BackendEvent::Failed { message: why.into(), auth: !limit, retryable: limit };
        assert_eq!((one.turn(&asks).last(), one.app.read("runs").as_str()), (Some(&said), "x"));
    }
}

/// Stopped in every state a run can be in: answered within the second, with no word after it, and nothing left.
#[test]
fn a_stop_is_answered_within_a_second_in_every_state() {
    let word = r#"part {"type":"stream_event","event":{"type":"content_block_del"#;
    // Before its first word; between two; in the middle of one; after its last and before its end; never reading.
    let states: [&[&str]; 5] = [
        &["line first", "pid pid", "rest"],
        &["line first", INIT, NOTED, "pid pid", "rest"],
        &["line first", INIT, word, "pid pid", "rest"],
        &["line first", INIT, NOTED, DONE, "pid pid", "rest"],
        &["pid pid", "child", "rest"],
    ];
    for state in states {
        for queue in [true, false] {
            quick(Duration::from_millis(900), || {
                let mut one = One::claude(state);
                let (stop, pid) = (one.stop.clone(), one.app.at("pid"));
                let stopping = std::thread::spawn(move || {
                    eventually("there", || pid.exists());
                    std::thread::sleep(Duration::from_millis(100));
                    stop.stop();
                    Instant::now()
                });
                let mut after = 0;
                let (stop, mut none) = (one.stop.clone(), Vec::new);
                let inbox: Option<&mut dyn FnMut() -> Vec<Queued>> = if queue { Some(&mut none) } else { None };
                let words = "z".repeat(1024 * 1024);
                let end = one.backend.turn(&request(&words), inbox, &mut |_| {
                    after += usize::from(stop.stopped());
                    ControlFlow::Continue(())
                });
                let answered = Instant::now();
                let stopped = stopping.join().expect("stopped");
                assert_eq!((end, after), (ControlFlow::Break(()), 0), "{state:?}");
                eventually("gone", || !alive(&one.app.read("pid")) && left(&one.app).is_empty());
                answered.saturating_duration_since(stopped)
            });
        }
    }
    // Before it began: nothing is started.
    let mut one = One::claude(&["pid pid"]);
    one.stop.stop();
    assert!(one.turn(&request("x")).is_empty() && !one.app.at("pid").exists());
    // Another run's stop is its own.
    one.backend.under(Stop::new());
    assert_eq!(one.turn(&request("x")).len(), 1);
}

/// Whoever takes the events may stop it with any of them.
#[test]
fn it_ends_where_whoever_listens_says() {
    let mut one = One::claude(&["pid pid", INIT, NOTED, DONE, "rest"]);
    let mut told = Vec::new();
    let end = one.backend.turn(&request("x"), None, &mut |event| {
        let words = matches!(event, BackendEvent::TextDelta(_));
        told.push(event);
        if words { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    });
    assert_eq!((end, told.len()), (ControlFlow::Break(()), 3));
    eventually("gone", || !alive(&one.app.read("pid")) && left(&one.app).is_empty());
}

/// One that asks for tools again in the round after the one it was told in is ended, however many calls were refused in that one, and what it said
/// stays. The app's server has refused them all before a line of the program's is here: they are told apart by its lines alone (B1622).
#[test]
fn a_budget_that_is_spent_ends_an_apps_own_loop_after_one_round_more() {
    // One call of a message, and its answer.
    let claude = [
        r#"out {"type":"assistant","message":{"model":"made-up-2","content":[{"type":"tool_use","id":"t","name":"mcp__neue__look","input":{}}]}}"#,
        r#"out {"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t","is_error":true,"content":"It is spent. Write now."}]}}"#,
    ];
    let (claude, twice) = (claude.join("\n"), [claude[0], claude[0], claude[1], claude[1]].join("\n"));
    let (claude, twice) = (claude.as_str(), twice.as_str());
    let says = |words: &str| {
        format!(
            r#"out {{"type":"stream_event","event":{{"type":"content_block_delta","delta":{{"type":"text_delta","text":"{words}"}}}}}}"#
        )
    };
    let call = |of: &str| {
        format!(
            r#"out {{"type":"item.completed","item":{{"type":"mcp_tool_call","server":"neue","tool":"look",{of}"status":"failed"}}}}"#
        )
    };
    let codex = call(r#""result":{"content":[{"type":"text","text":"It is spent. Write now."}]},"error":null,"#);
    let (codex, older) = (codex.as_str(), call(""));
    let other = call(r#""result":{"content":[{"type":"text","text":"Three."}]},"error":null,"#);
    let said =
        |words: &str| format!(r#"out {{"type":"item.completed","item":{{"type":"agent_message","text":"{words}"}}}}"#);
    let thought = r#"out {"type":"item.completed","item":{"type":"reasoning","text":"Hm."}}"#;
    let (one, two) = (says("One."), says("Two."));
    let (first, second) = (said("One."), said("Two."));
    let over = r#"out {"type":"turn.completed","usage":{"input_tokens":5,"output_tokens":3}}"#;
    // What it would say were it not ended.
    let more = said("Went on.");
    let went = [&*more, over];
    let ended: [(CliApp, usize, &[&str], &str); 4] = [
        // Three calls of one round, then a round with one more.
        (CliApp::Claude, 4, &[INIT, ANSWERS, &one, twice, claude, ANSWERS, &two, claude, NOTED, DONE], "One.\n\nTwo."),
        (CliApp::Codex, 4, &[&first, codex, codex, codex, &second, codex, went[0], over], "One.\n\nTwo."),
        (CliApp::Codex, 3, &[&first, codex, codex, thought, codex, went[0], over], "One."),
        // Its first round went through.
        (CliApp::Codex, 2, &[&first, &other, &second, codex, thought, codex, went[0], over], "One.\n\nTwo."),
    ];
    // More of one message than would end an app that says nothing between its calls.
    let many = [&[INIT, ANSWERS][..], &[claude; 13], &[ANSWERS, NOTED, DONE]].concat();
    let whole: [(CliApp, usize, &[&str], &str); 5] = [
        (CliApp::Claude, 13, &many, "Noted."),
        (CliApp::Claude, 3, &[INIT, ANSWERS, twice, claude, ANSWERS, NOTED, DONE], "Noted."),
        (CliApp::Codex, 3, &[&first, codex, codex, codex, &second, over], "One.\n\nTwo."),
        // Another tool's answer in the round after it, and an older one's calls: neither is known to be a refusal.
        (CliApp::Codex, 1, &[&first, codex, &second, &other, over], "One.\n\nTwo."),
        (CliApp::Codex, 3, &[&first, &older, &older, &second, &older, over], "One.\n\nTwo."),
    ];
    for (all, ends) in [(&ended[..], true), (&whole[..], false)] {
        for (which, refused, plan, words) in all {
            for held in [true, false] {
                // One that is held to nothing would go on to its own end.
                if ends && !held {
                    continue;
                }
                let name = if *which == CliApp::Claude { "claude" } else { "codex" };
                let plan = [&["pid pid"], *plan].concat().join("\n");
                let mut one = One::at(*which, StandIn::named(name, &plan), "http://127.0.0.1:1/mcp");
                let (spent, mut told) = (Spent::default(), Vec::new());
                if held {
                    one.backend.held_to(&spent);
                }
                (0..*refused).for_each(|_| spent.refuse("It is spent."));
                let end = one.backend.turn(&request("x"), None, &mut |event| {
                    told.push(event);
                    ControlFlow::Continue(())
                });
                assert_eq!(
                    (end, finished(&told).0, spent.ended()),
                    (ControlFlow::Continue(()), *words, ends),
                    "{plan}"
                );
                eventually("gone", || !alive(&one.app.read("pid")) && left(&one.app).is_empty());
            }
        }
    }
}

/// The app hears of a refused call when the program says nothing of it: it is ended there too, and not at its next line.
#[test]
fn a_budget_that_is_spent_is_looked_at_between_an_apps_lines() {
    let words =
        |of: &str| format!(r#"out {{"type":"item.completed","item":{{"type":"agent_message","text":"{of}"}}}}"#);
    let mut one = One::codex(&["pid pid", &words("One."), &words("Two."), "rest"]);
    let (spent, stop) = (Spent::default(), one.stop.clone());
    one.backend.held_to(&spent);
    let (refused, slowly) = (spent.clone(), Duration::from_millis(100));
    let over = Instant::now();
    let mut told = Vec::new();
    let _ = one.backend.turn(&request("x"), None, &mut |event| {
        if event == BackendEvent::TextDelta("Two.".into()) {
            let (refused, stop) = (refused.clone(), stop.clone());
            std::thread::spawn(move || {
                std::thread::sleep(slowly);
                (0..13).for_each(|_| refused.refuse("It is spent."));
                // Were it not ended by itself, the test would be.
                std::thread::sleep(Duration::from_secs(5));
                stop.stop();
            });
        }
        told.push(event);
        ControlFlow::Continue(())
    });
    assert!(spent.ended() && over.elapsed() < Duration::from_secs(4), "{told:?}");
    assert_eq!(finished(&told).0, "One.\n\nTwo.");
    eventually("gone", || !alive(&one.app.read("pid")) && left(&one.app).is_empty());
}

/// A plan's app that ends anywhere in what it prints, inside a line too, and as if nothing were wrong or not: the person always hears what came
/// of it, an answer that was whole stands, and nothing but that passes for one.
#[test]
fn a_program_cut_off_anywhere_is_never_taken_for_done() {
    let claude = [
        r#"{"type":"system","subtype":"init","session_id":"s1","model":"made-up-1","mcp_servers":[{"name":"neue","status":"connected"}]}"#,
        r#"{"type":"stream_event","event":{"type":"message_start"}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"I look."}}}"#,
        r#"{"type":"assistant","message":{"model":"made-up-2","content":[{"type":"text","text":"I look."},{"type":"tool_use","id":"t1","name":"mcp__neue__get_deck","input":{}}]}}"#,
        r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"Three."}]}}"#,
        r#"{"type":"stream_event","event":{"type":"message_start"}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"There are three."}}}"#,
        r#"{"type":"assistant","message":{"model":"made-up-2","content":[{"type":"text","text":"There are three."}]}}"#,
        r#"{"type":"result","subtype":"success","result":"There are three.","usage":{"input_tokens":1,"output_tokens":2}}"#,
    ];
    let codex = [
        r#"{"type":"thread.started","thread_id":"t1"}"#,
        r#"{"type":"turn.started"}"#,
        r#"{"type":"item.completed","item":{"id":"i0","type":"agent_message","text":"I look."}}"#,
        r#"{"type":"item.started","item":{"id":"i1","type":"mcp_tool_call","server":"neue","tool":"get_deck","status":"in_progress"}}"#,
        r#"{"type":"item.completed","item":{"id":"i1","type":"mcp_tool_call","server":"neue","tool":"get_deck","result":{"content":[{"type":"text","text":"Three."}]},"status":"completed"}}"#,
        r#"{"type":"item.completed","item":{"id":"i2","type":"agent_message","text":"There are three."}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":5,"output_tokens":3}}"#,
    ];
    for (which, lines) in [(CliApp::Claude, &claude[..]), (CliApp::Codex, &codex[..])] {
        for whole in 0..=lines.len() {
            for (half, exit) in [(false, "exit 0"), (false, "exit 1"), (true, "exit 0")] {
                let mut plan: Vec<String> = lines[..whole].iter().map(|line| format!("out {line}")).collect();
                if half {
                    let Some(line) = lines.get(whole) else { continue };
                    plan.push(format!("out {}", &line[..line.len() / 2]));
                }
                plan.push(exit.to_string());
                let name = if which == CliApp::Claude { "claude" } else { "codex" };
                let mut one = One::at(which, StandIn::named(name, &plan.join("\n")), "http://127.0.0.1:1/mcp");
                let told = one.turn(&request("How many lanterns?"));
                let at = format!("{name}, {whole} lines, half a line {half}, {exit}: {told:?}");
                let ends = |e: &&BackendEvent| matches!(e, BackendEvent::Finished { .. } | BackendEvent::Failed { .. });
                assert_eq!(told.iter().filter(ends).count(), 1, "{at}");
                match told.last() {
                    Some(BackendEvent::Finished { text, .. }) => {
                        assert!(whole == lines.len() && text.ends_with("There are three."), "{at}");
                    }
                    Some(BackendEvent::Failed { message, auth, .. }) => {
                        assert!(whole < lines.len() && message.len() > 9 && !auth, "{at}");
                    }
                    _ => panic!("{at}"),
                }
                // What it had said by then was told.
                let said: String = told
                    .iter()
                    .filter_map(|e| if let BackendEvent::TextDelta(t) = e { Some(t.as_str()) } else { None })
                    .collect();
                let due = lines[..whole].iter().any(|line| line.contains("I look."));
                assert_eq!(said.contains("I look."), due, "{at}");
            }
        }
    }
}

/// What an answer is counted at: `total` is what Claude Code `version` states, on a conversation begun here or gone on with.
fn stated(version: &str, model: &str, goes_on: bool, results: &[(i64, f64)]) -> Option<f64> {
    let turns = i64::try_from(results.len()).expect("few");
    let init = format!(
        r#"out {{"type":"system","subtype":"init","session_id":"s1","model":"{model}","claude_code_version":"{version}","mcp_servers":[]}}"#
    );
    let results: Vec<String> = results
        .iter()
        .map(|(hour, total)| {
            format!(
                r#"out {{"type":"result","subtype":"success","result":"Noted.","total_cost_usd":{total},"usage":{{"input_tokens":1000,"output_tokens":1000,"cache_read_input_tokens":10000,"cache_creation_input_tokens":4000,"cache_creation":{{"ephemeral_5m_input_tokens":{},"ephemeral_1h_input_tokens":{hour}}}}}}}"#,
                4000 - hour
            )
        })
        .collect();
    let mut plan = vec!["args args", &*init, ANSWERS];
    plan.extend(results.iter().map(String::as_str));
    let mut one = One::claude(&plan);
    let mut asks = request("And the next one");
    asks.resume = goes_on.then(|| "s1".to_string());
    let events = one.turn(&asks);
    assert_eq!(after(&one.args(), "--resume").is_some(), goes_on);
    match events.last() {
        Some(BackendEvent::Finished { usage: Some(used), .. }) => {
            // Each turn's tokens are its own, and are counted once.
            let each = (used.input, used.output, used.cache_read, used.cache_write);
            assert_eq!(each, (1_000 * turns, 1_000 * turns, 10_000 * turns, 4_000 * turns));
            used.cost_usd
        }
        other => panic!("{other:?}"),
    }
}

/// Since 2.1.277 an answer that goes on with a conversation states what the whole of it has cost, and each was added to the ones before it.
#[test]
fn an_answer_that_goes_on_costs_its_own_and_not_the_conversations_whole() {
    let model = "claude-sonnet-5-6";
    let near = |says: Option<f64>, dollars: f64| says.is_some_and(|says| (says - dollars).abs() < 1e-9);
    // 1,000 at 2 and at 10, 10,000 at 0.10, 4,000 kept for five minutes at 2.50: 0.023. For an hour they are at 4.
    for (version, goes_on, results, dollars) in [
        ("2.1.277", false, &[(0, 0.7)][..], 0.7),
        ("2.1.276", true, &[(0, 0.7)], 0.7),
        ("", true, &[(0, 0.7)], 0.7),
        ("2.1.277", true, &[(0, 0.7)], 0.023),
        ("2.2.0", true, &[(0, 0.7)], 0.023),
        ("3.0.1", true, &[(4_000, 0.7)], 0.029),
        ("2.1.318", true, &[(0, 0.7), (4_000, 0.8)], 0.052),
        ("2.1.318", false, &[(0, 0.7), (4_000, 0.8)], 0.8),
    ] {
        let says = stated(version, model, goes_on, results);
        assert!(near(says, dollars), "{version} {goes_on} {results:?}: {says:?}, and it is {dollars}");
    }
    assert_eq!(stated("2.1.318", "made-up-1", true, &[(0, 0.7)]), None, "not known, and not said to be all of it");
}

/// Its first line says where its key comes from, which is whether a key pays; an older one says nothing.
#[test]
fn claude_code_says_whether_a_key_pays() {
    for (source, says) in [
        (r#","apiKeySource":"ANTHROPIC_API_KEY""#, Some(true)),
        (r#","apiKeySource":"apiKeyHelper""#, Some(true)),
        (r#","apiKeySource":"/login managed key""#, Some(true)),
        (r#","apiKeySource":"none""#, Some(false)),
        (r#","apiKeySource":"""#, None),
        (r#","apiKeySource":null"#, None),
        ("", None),
    ] {
        let init = INIT.replace(r#","mcp_servers""#, &format!(r#"{source},"mcp_servers""#));
        let events = One::claude(&[&*init, ANSWERS, NOTED, DONE]).turn(&request("Who pays?"));
        let said: Vec<bool> =
            events.iter().filter_map(|e| if let BackendEvent::PaidByKey(by) = e { Some(*by) } else { None }).collect();
        assert_eq!(said, Vec::from_iter(says), "{source}");
    }
}
