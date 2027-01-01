//! The panel answered by a conversation that runs, against a server of the test's own on this machine.
#![allow(clippy::disallowed_types)] // The server is the test's own.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, SESSION_JSON, Text};
use neue_core::ai::queued::Queued;
use neue_core::kotlinx;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_pages::ai::run::{Begin, Checking, Inbox, Run, Told, Work};
use neue_pages::shell::Waker;
use neue_pages::tools::Calls;
use neue_profile::{DataRoot, Scratch};

use super::{Desktop, HAD_NONE, HAS, Here, Models, Queue, now};
use neue_ai::remote::Files as _;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::talk::Talker;
use neue_ai::talks::Talks;
use neue_ai::traces::Traces;
use neue_net::live::Stop;
use neue_store::secrets::Secrets;

struct Nothing;

impl Inbox for Nothing {
    fn take(&self) -> Vec<Queued> {
        Vec::new()
    }
}

/// A server that streams `words` to whoever asks, and then ends the answer, or holds it open. What each asked is told.
pub fn server(words: &'static str, ends: bool) -> (String, Receiver<String>) {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}/v1", door.local_addr().expect("its address"));
    let (told, asked) = channel();
    let serve = move || {
        let mut open = Vec::new();
        for who in door.incoming() {
            let Ok(mut who) = who else { return };
            let (mut said, mut chunk) = (Vec::new(), [0; 4096]);
            loop {
                let text = String::from_utf8_lossy(&said).to_ascii_lowercase();
                let long =
                    text.split("content-length: ").nth(1).and_then(|l| l.split("\r\n").next()?.parse::<usize>().ok());
                if text.find("\r\n\r\n").is_some_and(|end| said.len() >= end + 4 + long.unwrap_or(0)) {
                    break;
                }
                match who.read(&mut chunk) {
                    Ok(n) if n > 0 => said.extend_from_slice(&chunk[..n]),
                    _ => break,
                }
            }
            let _ = told.send(String::from_utf8_lossy(&said).into_owned());
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
            let said = format!("{head}data: {{\"choices\":[{{\"delta\":{{\"content\":\"{words}\"}}}}]}}\n\n");
            let _ = who.write_all(said.as_bytes());
            if ends {
                let end = "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
                let _ = who.write_all(end.as_bytes());
            } else {
                open.push(who);
            }
        }
    };
    thread::Builder::new().name("a model's server".into()).spawn(serve).expect("a thread");
    (at, asked)
}

fn desk() -> (Scratch, DataRoot, Desktop) {
    let folder = DataRoot::scratch().expect("a folder");
    let root = folder.root().clone();
    let traces = Traces::new(root.clone(), Arc::new(Here { ahead: |_| 0 }));
    let talker = Talker::new(Talks::new(root.clone()), traces);
    let secrets = Secrets::new(root.clone(), None);
    (
        folder,
        root.clone(),
        Desktop {
            version: "1.2.3".into(),
            root: root.clone(),
            talker,
            models: Models::new(root, secrets, true),
            runs: None,
            talk: None,
            served: None,
            looked: None,
            of_a_run: false,
            checks: None,
        },
    )
}

fn connection(provider: &str, base: &str) -> AiConnection {
    let text =
        format!(r#"{{"id":"c","provider":"{provider}","label":"Paper Lamp","model":"lamp","baseUrl":"{base}"}}"#);
    kotlinx::decode(&text, &SESSION_JSON).expect("a connection")
}

fn begin(connection: AiConnection) -> Begin {
    let mut session = AiSession::new("talk");
    session.connection = Some("c".into());
    session.turns = vec![ChatTurn::user("How many lanterns?", None, 0, Vec::new())];
    let prefs: AiPrefs = kotlinx::decode("{}", &SESSION_JSON).expect("settings");
    Begin {
        session,
        connection,
        prefs,
        device: "desktop",
        strength: String::new(),
        names: Vec::new(),
        work: Work::Answer,
        tools: Vec::new(),
        calls: Calls::default(),
        inbox: Arc::new(Nothing),
        waker: Waker::default(),
    }
}

/// What it tells until `last`.
fn told(desk: &mut Desktop, last: impl Fn(&Told) -> bool) -> Vec<Told> {
    let (mut out, until) = (Vec::new(), Instant::now() + Duration::from_secs(20));
    while Instant::now() < until {
        let Some(one) = desk.next() else {
            thread::sleep(Duration::from_millis(2));
            continue;
        };
        out.push(one);
        if last(&out[out.len() - 1]) {
            return out;
        }
    }
    panic!("never: {out:?}");
}

#[test]
fn a_message_is_answered_and_the_conversation_kept() {
    let (at, asked) = server("Three of them.", true);
    let (_folder, root, mut desk) = desk();
    root.create_dir("ai").expect("a folder");
    root.write("ai/USER.md", b"# You\n\n- Plays lanterns.\n").expect("kept");
    desk.begin(begin(connection("custom", &at))).expect("begun");
    let all = told(&mut desk, |told| matches!(told, Told::Over { .. }));
    assert!(all.contains(&Told::Event(AgentEvent::Text("Three of them.".into()))), "{all:?}");
    assert_eq!(all.last(), Some(&Told::Over { problem: None, out_of_steps: false }));
    assert!(desk.next().is_none() && desk.stop().is_none() && !desk.reads_queue(), "it is over");
    let last = all.iter().rev().find_map(|told| if let Told::Session(s) = told { Some(s) } else { None });
    let turns = &last.expect("the conversation").turns;
    assert_eq!((turns.len(), turns[1].role, turns[1].text().as_str()), (2, Role::Assistant, "Three of them."));
    // It was told who it is and whom it speaks with; and it was offered no tool, as this test has none.
    let asked = asked.recv().expect("asked");
    assert!(asked.contains("How many lanterns?") && asked.contains("Plays lanterns."), "{asked}");
    assert!(!asked.contains("\"tools\"") && !asked.to_lowercase().contains("authorization"), "{asked}");
    desk.talker.talks().settle();
    assert_eq!(Talks::new(root).stored("talk").expect("kept").turns.len(), 2);
}

/// A conversation of an earlier version was told in front of each message that it has no tools, and keeps that for good: it is
/// told once that it has them, in front of the message and never in its instructions, which are never written again.
#[test]
fn a_conversation_that_had_no_tools_is_told_once_that_it_has() {
    let (at, asked) = server("So.", true);
    let (_folder, _, mut desk) = desk();
    let mut of = begin(connection("custom", &at));
    of.session.system = "Use card_info before you claim.".into();
    of.session.turns[0].parts.insert(0, Part::of_context(&format!("{HAD_NONE} whatever is said.")));
    desk.begin(of).expect("begun");
    let all = told(&mut desk, |told| matches!(told, Told::Over { .. }));
    let first = asked.recv().expect("asked");
    let said = |asked: &str| asked.matches("You have the app's tools now").count();
    assert!(first.contains("Use card_info before you claim.") && said(&first) == 1, "{first}");
    let last = all.iter().rev().find_map(|told| if let Told::Session(s) = told { Some(s.clone()) } else { None });
    let mut last = last.expect("the conversation");
    assert_eq!(last.system, "Use card_info before you claim.");
    assert_eq!(last.turns[0].text(), "How many lanterns?", "and it is no word of the person's");
    assert!(HAS.starts_with("You have the app's tools now"));
    last.turns.push(ChatTurn::user("And now?", None, 0, Vec::new()));
    desk.begin(Begin { session: *last, ..begin(connection("custom", &at)) }).expect("begun");
    told(&mut desk, |told| matches!(told, Told::Over { .. }));
    assert_eq!(said(&asked.recv().expect("asked")), 1, "not again");
}

#[test]
fn a_stop_gives_back_the_words_so_far_and_says_no_more() {
    let (at, _asked) = server("Three of", false);
    let (_folder, _, mut desk) = desk();
    desk.begin(begin(connection("custom", &at))).expect("begun");
    told(&mut desk, |told| matches!(told, Told::Event(AgentEvent::Text(_))));
    desk.talk.as_ref().expect("under way").change(|session| session.context = 900);
    assert!(desk.clear_results(1), "the run alone changes the conversation meanwhile");
    let left = desk.stop().expect("what was left");
    assert_eq!((left.cleared_before, left.context), (1, 0), "and how full it is is counted anew");
    assert!(!desk.clear_results(1), "and nothing does once it is over");
    assert!(left.turns.last().expect("a turn").text().starts_with("Three of"));
    assert!(desk.next().is_none() && desk.stop().is_none());
}

#[test]
fn a_server_that_is_not_there_is_said() {
    let (at, _) = server("", true);
    let gone = at.rsplit_once(':').map(|(host, _)| format!("{host}:1/v1")).expect("a port");
    let (_folder, _, mut desk) = desk();
    desk.begin(begin(connection("custom", &gone))).expect("begun");
    let all = told(&mut desk, |told| matches!(told, Told::Over { .. }));
    let Some(Told::Over { problem: Some(why), .. }) = all.last() else { panic!("{all:?}") };
    assert!(!why.auth && !why.message.is_empty());
}

#[test]
fn what_cannot_answer_yet_says_why_and_asks_nobody() {
    let folder = DataRoot::scratch().expect("a folder");
    let models = Models::new(folder.root().clone(), Secrets::new(folder.root().clone(), None), true);
    let model = |of: AiConnection| models.backend(&of, None, &Stop::new());
    let why = |provider: &str, base: &str| model(connection(provider, base)).err().expect("refused");
    assert_eq!(why("nobody", ""), "Unknown provider nobody");
    for provider in ["anthropic", "openai", "compatible"] {
        assert!(why(provider, "https://llm.example.com/v1").starts_with("No key saved for "), "{provider}");
    }
    for provider in ["claude-code", "codex"] {
        assert!(why(provider, "").ends_with(" again: the app lost where it is installed."), "{provider}");
        let program = AiConnection { program: Some("/no/such/program".into()), ..connection(provider, "") };
        assert!(model(program).err().expect("refused").starts_with("The app could not open its tools to "));
    }
    assert!(why("custom", "http://llm.example.com/v1").starts_with("llm.example.com is not encrypted"));
    assert!(model(connection("custom", "http://192.168.1.20:1234/v1")).is_ok());
}

#[test]
fn an_answer_that_landed_as_it_was_stopped_is_not_lost() {
    let (at, _asked) = server("Three of them.", true);
    let (_folder, root, mut desk) = desk();
    desk.begin(begin(connection("custom", &at))).expect("begun");
    // The panel has read nothing of it yet, and it is over.
    let until = Instant::now() + Duration::from_mins(1);
    let over = || {
        desk.talker.talks().settle();
        Talks::new(root.clone())
            .stored("talk")
            .is_some_and(|s| s.turns.len() == 2 && s.turns[1].text() == "Three of them.")
    };
    while !over() {
        assert!(Instant::now() < until, "it was never kept");
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(200));
    let left = desk.stop().expect("the conversation");
    assert_eq!((left.turns.len(), left.turns[1].text().as_str()), (2, "Three of them."));
    assert!(desk.next().is_none());
}

#[test]
fn a_connection_with_a_key_is_answered_with_it_and_says_it_nowhere() {
    const KEY: &str = "sk-made-up-0123456789-lantern";
    let (at, asked) = server("Three of them.", true);
    let (_folder, root, mut desk) = desk();
    desk.models.secrets.put("connection:c", KEY).expect("kept");
    desk.begin(begin(connection("compatible", &at))).expect("begun");
    let all = told(&mut desk, |told| matches!(told, Told::Over { .. }));
    let asked = asked.recv().expect("asked").to_lowercase();
    assert!(asked.contains(&format!("authorization: bearer {KEY}")), "it is asked with the key");
    // It is in nothing that is told of it, and in nothing that is kept of the conversation.
    assert!(!format!("{all:?}").contains(KEY), "{all:?}");
    desk.talker.talks().settle();
    let kept = root.read("ai/sessions/talk.json").expect("the conversation");
    assert!(!String::from_utf8_lossy(&kept).contains(KEY));
    for day in root.list("ai/traces").unwrap_or_default() {
        let trace = root.read(&format!("ai/traces/{day}")).expect("the trace");
        assert!(!String::from_utf8_lossy(&trace).contains(KEY), "{day}");
    }
}

#[test]
fn a_conversation_forgotten_as_it_is_stopped_does_not_come_back() {
    for _ in 0..5 {
        let (at, _asked) = server("Three of", false);
        let (_folder, root, mut desk) = desk();
        desk.begin(begin(connection("custom", &at))).expect("begun");
        told(&mut desk, |told| matches!(told, Told::Event(AgentEvent::Text(_))));
        let _ = desk.stop();
        desk.forget();
        for file in root.files("ai/sessions").unwrap_or_default() {
            root.remove_file(&file).expect("gone");
        }
        thread::sleep(Duration::from_millis(60));
        desk.talker.talks().settle();
        assert_eq!(root.files("ai/sessions").unwrap_or_default(), Vec::<String>::new(), "it came back");
    }
}

#[test]
fn ai_is_told_who_it_is_by_what_it_keeps_of_itself_and_by_its_name_until_then() {
    for soul in [None, Some("You are Wick, a quiet lamplighter.")] {
        let (at, asked) = server("So.", true);
        let (_folder, root, mut desk) = desk();
        if let Some(soul) = soul {
            root.create_dir("ai").expect("a folder");
            root.write("ai/SOUL.md", soul.as_bytes()).expect("kept");
        }
        let mut of = begin(connection("custom", &at));
        of.prefs.name = "Lantern".into();
        let waker = of.waker.clone();
        desk.begin(of).expect("begun");
        told(&mut desk, |told| matches!(told, Told::Over { .. }));
        assert!(waker.take(), "the window is woken for what was said");
        let asked = asked.recv().expect("asked");
        assert!(asked.contains("Lantern"), "{asked}");
        assert_eq!(asked.contains("a quiet lamplighter"), soul.is_some(), "{asked}");
    }
}

/// One thing waits, once.
struct One(std::sync::Mutex<Vec<Queued>>);

impl Inbox for One {
    fn take(&self) -> Vec<Queued> {
        std::mem::take(&mut *self.0.lock().expect("the queue"))
    }
}

#[test]
fn the_panel_s_queue_is_the_conversation_s() {
    use neue_ai::talk::Inbox as _;
    let queue = Queue(Arc::new(One(vec![Queued { text: "And lamps?".into() }].into())));
    assert_eq!(queue.take().iter().map(|q| q.text.as_str()).collect::<Vec<_>>(), ["And lamps?"]);
    assert!(queue.take().is_empty());
}

#[test]
fn the_day_is_the_one_it_is_here() {
    use neue_ai::traces::Clock;
    const DAY: i64 = 86_400_000;
    let day = |ahead: fn(i64) -> i64| Here { ahead }.today();
    let of = |days: i64| neue_core::prep::prep_plan::iso_of((now() + days * DAY).div_euclid(DAY));
    assert_eq!((day(|_| DAY), day(|_| -DAY)), (of(1), of(-1)));
}

/// A plan's app refused where it cannot run leaves no door open to the app's tools.
#[test]
fn the_tools_door_closes_with_a_run_that_is_refused() {
    let (_folder, root, mut desk) = desk();
    desk.models = Models::new(root.clone(), Secrets::new(root, None), false);
    let why = desk.begin(begin(connection("claude-code", ""))).expect_err("refused");
    assert!(why.contains("runs on the desktop app only."), "{why}");
    assert!(desk.served.is_none() && desk.talk.is_none());
}

/// A plan's command-line app runs its own loop: no answer of it is looked at, though another connection's is.
#[test]
fn a_plans_own_app_checks_no_answer() {
    let (at, _) = server("Nothing to check.", true);
    for (provider, checked) in [("custom", true), ("claude-code", false)] {
        let (_folder, _root, mut desk) = desk();
        let mut session = AiSession::new("talk");
        let words = "You should attack with [[Paper Lantern 1]] now: a chain cannot negate it, and it is better to attack \
                     before they respond than to wait for a turn.";
        session.turns = vec![
            ChatTurn::user("Can it attack?", None, 0, Vec::new()),
            ChatTurn::new(Role::Assistant, vec![Part::Text(Text { text: words.into() })], 0),
        ];
        let begun = desk.check(Checking {
            session,
            connection: connection(provider, &at),
            prefs: kotlinx::decode("{}", &SESSION_JSON).expect("settings"),
            tools: Vec::new(),
            calls: Calls::default(),
            cards: Arc::default(),
            asked: false,
            waker: Waker::default(),
        });
        assert_eq!(begun, checked, "{provider}");
    }
}

/// Who the person made Ai, held for a moment as a trial or a crew asks for it, is left as it is (B1418).
#[test]
fn who_ai_is_is_never_written_over_while_it_cannot_be_read() {
    let data = DataRoot::scratch().expect("a folder");
    let root = data.root();
    let files = AiFiles::new(root.clone());
    let own = "# Lantern\n\nKind, and never in a hurry.\n";
    files.write("SOUL.md", Some(own)).expect("written");
    for reads in 0..3 {
        root.refuse_after("ai/SOUL.md", reads, 1);
        let _ = super::soul(&files, "Wick");
        root.refuse("ai/SOUL.md", 0);
        assert_eq!(root.read("ai/SOUL.md").expect("there"), own.as_bytes(), "after {reads}");
    }
    root.refuse_place("ai/SOUL.md", true);
    let _ = super::soul(&files, "Wick");
    root.refuse_place("ai/SOUL.md", false);
    assert_eq!(super::soul(&files, "Wick"), own);
}
