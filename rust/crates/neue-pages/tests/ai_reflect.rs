//! What a conversation taught, kept once it is over (`AiState.reflect`, B356): read back once, with the memory tools alone, on
//! the connection it was held on; said in a note, whose Undo takes back what it wrote and nothing anyone else did.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::ai::{DESK, window};
use common::crews::until;
use common::window::Window;
use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::chat::{AiSession, ChatTurn, Role, SESSION_JSON, ToolUse};
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::Verdict;
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::helping::{Asker, Ending, Models, Question, Takes, Watched};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::run::{Answer, Begin, Run, Told};
use neue_pages::ai::{AiState, hands};
use neue_profile::DataRoot;

type Said = Option<Result<String, String>>;

/// A model that remembers one thing of whatever it reads back, or waits until it is ended.
#[derive(Default)]
struct Remembers {
    asked: Mutex<Vec<(Asker, String, String)>>,
    waits: AtomicBool,
    ended: AtomicBool,
}

impl Models for Remembers {
    fn delegate(&self, _: &Asker, _: (&str, usize), _: &mut dyn ToolRunner, _: &Ending) -> Said {
        unreachable!("nothing asks for a helper")
    }
    fn consult(&self, _: &Asker, _: (&str, &[String]), _: &mut i32, _: &mut dyn ToolRunner, _: &Ending) -> Said {
        unreachable!("nothing asks for advice")
    }
    fn critic(&self, _: &Asker, _: (&CodePackage, &Admission), _: &Ending) -> Option<Verdict> {
        unreachable!("no package is read")
    }
    fn question(&self, _: &Asker, _: &Question, _: Takes, _: &Ending) -> Option<Result<(), String>> {
        unreachable!("nothing is asked")
    }
    fn watch(&self, _: &Asker, _: &str, _: Option<&str>, _: &Ending) -> Option<Watched> {
        unreachable!("no video is watched")
    }

    fn reflect(
        &self,
        by: &Asker,
        (system, words): (&str, &str),
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<Result<(), String>> {
        self.asked.lock().unwrap().push((by.clone(), system.into(), words.into()));
        while self.waits.load(Ordering::SeqCst) {
            if ending.over() {
                self.ended.store(true, Ordering::SeqCst);
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let input = r#"{"action":"add","scope":"user","text":"Plays the lamp deck on Fridays."}"#;
        let input = neue_core::json::parse(input).ok()?;
        let neue_core::json::Element::Object(input) = input else { return None };
        let call = ToolUse { id: "c1".into(), name: "memory".into(), input, extra: None, extra_from: String::new() };
        let said = runner.run(&call).ok()?;
        assert!(!said.is_error, "{}", said.content);
        Some(Ok(()))
    }
}

fn root(w: &Window) -> DataRoot {
    w.hands.app.folder.clone().expect("a folder")
}

fn user(w: &Window) -> String {
    root(w).read("ai/USER.md").map(|b| String::from_utf8(b).unwrap()).unwrap_or_default()
}

fn kept(w: &Window, id: &str) -> Option<AiSession> {
    let text = String::from_utf8(root(w).read(&format!("ai/sessions/{id}.json")).ok()?).unwrap();
    kotlinx::decode(&text, &SESSION_JSON).ok()
}

/// A conversation of `messages` of the person's on the connection in use, kept and on screen.
fn talks(w: &mut Window, id: &str, messages: usize) {
    let connection = w.hands.app.settings().ai.connection().expect("a connection").id.clone();
    let mut session = AiSession::new(id);
    (session.connection, session.system) = (Some(connection), "A made-up system.".into());
    for i in 0..messages {
        session.turns.push(ChatTurn::user(&format!("Message {i}."), None, 0, Vec::new()));
        session.turns.push(ChatTurn::new(Role::Assistant, Vec::new(), 0));
    }
    let root = root(w);
    root.create_dir("ai/sessions").unwrap();
    let text = kotlinx::encode(&session, &SESSION_JSON).unwrap();
    root.write(&format!("ai/sessions/{id}.json"), text.as_bytes()).unwrap();
    w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(session)));
    w.settled();
}

fn desk() -> (Window, Arc<Remembers>) {
    let (mut w, _) = window(DESK);
    let models = Arc::new(Remembers::default());
    w.hands.app.models = Some(models.clone());
    (w, models)
}

const NOTE: &str = "remembered 1 thing from that conversation";

#[test]
fn a_conversation_left_is_read_back_once_and_its_note_takes_back_its_own() {
    let (mut w, models) = desk();
    talks(&mut w, "one", 4);
    hands::new_chat(&mut w.hands.app);
    until(&mut w, "remembered", |w| w.mentions(NOTE));
    assert!(user(&w).contains("Plays the lamp deck on Fridays."), "{}", user(&w));
    {
        let asked = models.asked.lock().unwrap();
        let [(by, system, words)] = asked.as_slice() else { panic!("{}", asked.len()) };
        assert_eq!((by.session.as_str(), system.as_str()), ("one", "A made-up system."));
        assert!(words.contains("Person: Message 3."), "{words}");
    }
    assert_eq!(kept(&w, "one").expect("kept").reflected, 8);
    // What the person writes there meanwhile is theirs.
    let more = format!("{}- Written by hand.\n", user(&w));
    root(&w).write("ai/USER.md", more.as_bytes()).unwrap();
    w.click("shell:note");
    w.settled();
    assert!(user(&w).contains("Written by hand.") && !user(&w).contains("lamp deck"), "{}", user(&w));
    // Opened again and left with nothing new said, it is not read back again.
    hands::open_kept(&mut w.hands.app, "one");
    w.settled();
    hands::new_chat(&mut w.hands.app);
    w.settled();
    assert_eq!(models.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_short_one_and_one_deleted_are_not_and_turning_ai_off_ends_it() {
    let (mut w, models) = desk();
    talks(&mut w, "short", 3);
    hands::new_chat(&mut w.hands.app);
    w.settled();
    talks(&mut w, "gone", 5);
    root(&w).remove_file("ai/sessions/gone.json").unwrap();
    hands::new_chat(&mut w.hands.app);
    w.settled();
    assert!(kept(&w, "gone").is_none(), "and it is not brought back");
    assert_eq!(models.asked.lock().unwrap().len(), 0);
    models.waits.store(true, Ordering::SeqCst);
    talks(&mut w, "long", 5);
    hands::new_chat(&mut w.hands.app);
    until(&mut w, "asked", |_| models.asked.lock().unwrap().len() == 1);
    hands::enable(&mut w.hands.app, false);
    until(&mut w, "ended", |_| models.ended.load(Ordering::SeqCst));
    assert!(user(&w).is_empty(), "{}", user(&w));
}

/// What a chat taught is no part of a lesson begun from it: the lesson is put before the person as what it learned itself.
#[test]
fn a_lesson_begun_from_a_chat_does_not_read_it_back() {
    let (mut w, models) = desk();
    talks(&mut w, "one", 4);
    hands::learn_about(&mut w.hands.app);
    w.settled();
    w.click("ai:tune:start");
    w.settled();
    let on = |w: &Window| w.hands.app.held::<AiState>().and_then(|ai| Some(ai.session()?.mode.clone()));
    assert_eq!(on(&w).as_deref(), Some("profile"));
    hands::new_chat(&mut w.hands.app);
    for _ in 0..20 {
        w.settled();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(models.asked.lock().unwrap().len(), 0);
    assert!(!w.has("ai:review:keep") && user(&w).is_empty(), "{:?}", w.said());
}

/// A chat goes to the connection it was held on and to no other maker's, and never to an app that runs a loop of its own.
#[test]
fn it_is_read_back_by_the_connection_it_was_held_on_or_by_nobody() {
    let (mut w, models) = desk();
    talks(&mut w, "one", 5);
    w.hands.app.update_settings(|s| {
        s.ai.connections.push(common::ai::connection("two"));
        s.ai.active = Some("two".into());
    });
    hands::new_chat(&mut w.hands.app);
    w.settled();
    assert_eq!(models.asked.lock().unwrap().len(), 0, "another's");
    assert_eq!(kept(&w, "one").expect("kept").reflected, 0, "and it may still be");
    w.hands.app.with(|ai: &mut AiState, _| ai.runs_on(Box::new(OwnLoop)));
    talks(&mut w, "two", 5);
    hands::new_chat(&mut w.hands.app);
    w.settled();
    assert_eq!(models.asked.lock().unwrap().len(), 0, "a loop of its own");
}

/// A plan's command-line app, which runs its own loop.
struct OwnLoop;

impl Run for OwnLoop {
    fn begin(&mut self, _: Begin) -> Result<(), String> {
        Err("Nothing is answered here.".into())
    }
    fn next(&mut self) -> Option<Told> {
        None
    }
    fn answer(&mut self, _: u64, _: Answer) {}
    fn stop(&mut self) -> Option<AiSession> {
        None
    }
    fn forget(&mut self) {}
    fn clear_results(&mut self, _: i32) -> bool {
        false
    }
    fn reads_queue(&self) -> bool {
        false
    }
    fn own_loop(&self, _: &AiConnection) -> bool {
        true
    }
}
