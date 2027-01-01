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
use neue_core::ai::asked::Asked;
use neue_core::ai::chat::{AiSession, ChatTurn, MODE_DUEL, MODE_TUNE, Role, SESSION_JSON, ToolResult, ToolUse, Usage};
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::Verdict;
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::helping::{Asker, Ending, Models, Question, Takes, Watched};
use neue_core::kotlinx;
use neue_core::model::deck::Deck;
use neue_core::stored::generated::{AiConnection, WebEntry};
use neue_pages::ai::run::{Answer, Begin, Run, Told};
use neue_pages::ai::{AiState, hands};
use neue_pages::tools::Host;
use neue_pages::webs::Webs;
use neue_profile::DataRoot;
use neue_store::decks;

type Said = Option<Result<String, String>>;

/// A model that remembers one thing of whatever it reads back, or each of `notes`, or waits until it is ended.
#[derive(Default)]
struct Remembers {
    /// Scopes and texts, and what each was told.
    notes: Mutex<Vec<(&'static str, &'static str)>>,
    told: Mutex<Vec<ToolResult>>,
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
    ) -> Option<(Usage, Result<(), String>)> {
        self.asked.lock().unwrap().push((by.clone(), system.into(), words.into()));
        while self.waits.load(Ordering::SeqCst) {
            if ending.over() {
                self.ended.store(true, Ordering::SeqCst);
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let notes = self.notes.lock().unwrap().clone();
        let mut note = |(scope, text): (&str, &str)| {
            let input = format!(r#"{{"action":"add","scope":"{scope}","text":"{text}"}}"#);
            let Ok(neue_core::json::Element::Object(input)) = neue_core::json::parse(&input) else { return None };
            let (extra, extra_from) = (None, String::new());
            runner.run(&ToolUse { id: "c1".into(), name: "memory".into(), input, extra, extra_from }).ok()
        };
        if notes.is_empty() {
            let said = note(("user", "Plays the lamp deck on Fridays."))?;
            assert!(!said.is_error, "{}", said.content);
        }
        let told: Option<Vec<ToolResult>> = notes.into_iter().map(note).collect();
        self.told.lock().unwrap().extend(told?);
        Some((Usage { input: 700, output: 30, ..Usage::default() }, Ok(())))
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

/// A deck kept, and on the builder.
fn opens(w: &mut Window, id: &str) {
    let library = w.hands.app.library.as_ref().expect("a library");
    decks::save(library, id, &format!("Paper {id}"), &Deck::default(), None, "", 1).expect("saved");
    w.hands.app.with(|webs: &mut Webs, app| webs.follow(app));
    (w.hands.app.builder.deck_id, w.hands.app.builder.name) = (Some(id.into()), format!("Paper {id}"));
}

/// Leaves the conversation on screen, and which of the notes of it were told that there is nothing here to write them to.
fn refused(w: &mut Window, models: &Remembers) -> Vec<bool> {
    models.told.lock().unwrap().clear();
    hands::new_chat(&mut w.hands.app);
    until(w, "read back", |_| models.told.lock().unwrap().len() == 4);
    let of = |r: &ToolResult| r.is_error && r.content.starts_with("The deck or web that conversation was about");
    models.told.lock().unwrap().iter().map(of).collect()
}

#[test]
fn what_a_conversation_taught_is_kept_with_the_deck_it_was_about() {
    let (mut w, models) = desk();
    *models.notes.lock().unwrap() = vec![
        ("deck", "Hang three first."),
        ("guide", "Lead with the lanterns."),
        ("web", "Tides are played here."),
        ("user", "Plays on Fridays."),
    ];
    let holds = |w: &Window, path: &str, text: &str| {
        root(w).read(&format!("ai/{path}")).is_ok_and(|b| String::from_utf8(b).unwrap().contains(text))
    };
    opens(&mut w, "lamps");
    talks(&mut w, "one", 4);
    hands::say(&mut w.hands.app, "How does it open?");
    opens(&mut w, "ponds");
    assert_eq!(refused(&mut w, &models), [false, false, true, false], "it was in no web");
    assert!(holds(&w, "decks/lamps.md", "Hang three first."), "its notes, in the deck's it was about");
    assert!(holds(&w, "guides/lamps.md", "Lead with the lanterns."), "and its guide");
    assert!(!holds(&w, "decks/ponds.md", "") && !holds(&w, "guides/ponds.md", ""), "never in the one open by then");
    // Put in a web since: its notes are kept there, under its own name.
    opens(&mut w, "lamps");
    talks(&mut w, "two", 4);
    hands::say(&mut w.hands.app, "And second?");
    opens(&mut w, "kites");
    let web = w.hands.app.with(|webs: &mut Webs, app| webs.create(app, "Tides Open"));
    let mut tides = w.hands.app.with(|webs: &mut Webs, _| webs.library().by_id(Some(&web)).cloned()).expect("a web");
    tides.entries.push(WebEntry { deck_id: "lamps".into(), mine: false, share: None, share_source: None });
    w.hands.app.with(|webs: &mut Webs, app| webs.adopt(app, tides));
    refused(&mut w, &models);
    assert!(holds(&w, &format!("webs/{web}.md"), "[Paper lamps] Hang three first."), "the web's");
    // The deck is gone since: the person's notes alone.
    opens(&mut w, "moths");
    talks(&mut w, "three", 4);
    hands::say(&mut w.hands.app, "And the last?");
    opens(&mut w, "reeds");
    decks::delete(w.hands.app.library.as_ref().expect("a library"), "moths").expect("deleted");
    assert_eq!(refused(&mut w, &models), [true, true, true, false]);
    // Not known what it was about: said in an earlier run of the app.
    talks(&mut w, "four", 5);
    assert_eq!(refused(&mut w, &models), [true, true, true, false]);
    assert!(!holds(&w, "decks/reeds.md", "") && !holds(&w, "guides/reeds.md", ""));
}

/// Long after its note has gone, the brain says which entry it was and of what day, and takes it back there.
#[test]
fn what_it_kept_is_marked_and_taken_back_later() {
    let (mut w, _) = desk();
    talks(&mut w, "one", 4);
    hands::new_chat(&mut w.hands.app);
    until(&mut w, "it was marked", |w| root(w).read("ai/remembered/USER.json").is_ok());
    hands::open_brain(&mut w.hands.app, "USER.md");
    until(&mut w, "its entry", |w| w.says("Plays the lamp deck on Fridays."));
    assert!(w.mentions("From a chat on 20"), "{:?}", w.said());
    w.click("ai:memory:unmark:0");
    until(&mut w, "it gone", |w| !w.says("Plays the lamp deck on Fridays."));
    assert!(user(&w).is_empty() || !user(&w).contains("Fridays"), "{}", user(&w));
}

/// It is judged as the chat it is, whatever the panel is on by then: a number of the chat's own is proved by the chat, one of the
/// panel's is not, no mode of the panel's bars it, and the panel shows nothing of it.
#[test]
fn it_is_judged_by_its_own_chat_and_not_by_the_one_on_the_panel() {
    // The duel's table, whose conversation is given its own tools alone; and a run that has used all of its room in the guide.
    for mode in [MODE_DUEL, MODE_TUNE] {
        judged_beside(mode);
    }
}

fn judged_beside(mode: &str) {
    let (mut w, models) = desk();
    models.waits.store(true, Ordering::SeqCst);
    *models.notes.lock().unwrap() =
        vec![("guide", "Going first wins 63% of games."), ("guide", "Going second wins 41% of games.")];
    opens(&mut w, "lamps");
    talks(&mut w, "one", 4);
    hands::say(&mut w.hands.app, "Going first I win 63% of games.");
    hands::new_chat(&mut w.hands.app);
    w.settled();
    let mut duel = AiSession::new("two");
    duel.mode = mode.into();
    duel.turns.push(ChatTurn::user("Going second I win 41% of games.", None, 0, Vec::new()));
    w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(duel)));
    w.settled();
    w.hands.app.with(|host: &mut Host, _| {
        host.talk.worked.clear();
        host.talk.guide_start = Some((0, 1, "a made-up run".into()));
    });
    models.waits.store(false, Ordering::SeqCst);
    until(&mut w, "both notes", |_| models.told.lock().unwrap().len() == 2);
    let told: Vec<(bool, String)> =
        std::mem::take(&mut *models.told.lock().unwrap()).into_iter().map(|r| (r.is_error, r.content)).collect();
    assert!(!told[0].0, "its own number: {told:?}");
    assert!(told[1].0 && told[1].1.contains("41%"), "the panel's: {told:?}");
    let shown = w.hands.app.with(|host: &mut Host, _| (host.talk.worked.len(), host.talk.working.clone()));
    assert_eq!(shown, (0, None), "the panel is not at that work");
}

/// What it cost is counted with the chat it read, on the disk and where the person has gone back to it; never with the one on screen by
/// then.
#[test]
fn what_it_cost_is_counted_with_its_own_chat() {
    let (mut w, models) = desk();
    models.waits.store(true, Ordering::SeqCst);
    talks(&mut w, "one", 4);
    hands::new_chat(&mut w.hands.app);
    w.settled();
    talks(&mut w, "two", 1);
    models.waits.store(false, Ordering::SeqCst);
    until(&mut w, "it counted", |w| kept(w, "one").is_some_and(|s| s.usage.input > 0));
    let used = |s: &AiSession| (s.usage.input, s.usage.output);
    assert_eq!(kept(&w, "one").as_ref().map(used), Some((700, 30)));
    assert_eq!(kept(&w, "two").as_ref().map(used), Some((0, 0)));
    // Read back again for what is new, and opened again meanwhile.
    *models.notes.lock().unwrap() = vec![("user", "Travels light.")];
    models.waits.store(true, Ordering::SeqCst);
    let mut more = kept(&w, "one").expect("kept");
    more.turns.extend((0..4).map(|i| ChatTurn::user(&format!("More {i}."), None, 0, Vec::new())));
    w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(more.clone())));
    hands::new_chat(&mut w.hands.app);
    w.settled();
    let again = kept(&w, "one").expect("kept");
    w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(again)));
    models.waits.store(false, Ordering::SeqCst);
    let on = |w: &Window| w.hands.app.held::<AiState>().and_then(|ai| ai.session().map(used));
    until(&mut w, "it counted there too", |w| on(w) == Some((1_400, 60)));
    assert_eq!(kept(&w, "one").as_ref().map(used), Some((1_400, 60)));
}

/// While an answer is written in it, the answer's own copy would stand over what is added: it waits for its end.
#[test]
fn what_it_cost_waits_for_an_answer_under_way() {
    let (mut w, made) = window(DESK);
    let models = Arc::new(Remembers::default());
    w.hands.app.models = Some(models.clone());
    models.waits.store(true, Ordering::SeqCst);
    talks(&mut w, "one", 4);
    hands::new_chat(&mut w.hands.app);
    w.settled();
    let again = kept(&w, "one").expect("kept");
    w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(again)));
    hands::say(&mut w.hands.app, "One thing more.");
    w.settled();
    let answering = made.0.borrow().begun[0].session.clone();
    models.waits.store(false, Ordering::SeqCst);
    until(&mut w, "it was marked", |w| root(w).read("ai/remembered/USER.json").is_ok());
    for _ in 0..20 {
        w.settled();
    }
    let input = |w: &Window| w.hands.app.held::<AiState>().and_then(|ai| Some(ai.session()?.usage.input));
    assert_eq!(input(&w), Some(0), "it waits");
    let mut ended = answering;
    ended.usage.input = 50;
    common::ai::tell(
        &mut w,
        &made,
        [Told::Session(Box::new(ended)), Told::Over { problem: None, out_of_steps: false }],
    );
    until(&mut w, "both", |w| input(w) == Some(750));
}

/// Where the person is asked first, the card says what chat it comes of and what would be written, whichever is on the panel.
#[test]
fn its_card_says_which_chat_it_comes_of() {
    let (mut w, models) = desk();
    w.hands.app.update_settings(|s| s.ai.tiers.write = "ask".into());
    talks(&mut w, "one", 4);
    w.hands.app.with(|ai: &mut AiState, _| {
        let session = ai.session().cloned().expect("on screen");
        ai.show(Some(AiSession { title: "Lamps\non Fridays".into(), ..session }));
    });
    hands::new_chat(&mut w.hands.app);
    let asked = |w: &Window| match w.hands.app.held::<AiState>().and_then(|ai| ai.asked().cloned()) {
        Some(Asked::Confirm { detail, .. }) => Some(detail),
        _ => None,
    };
    until(&mut w, "its card", |w| asked(w).is_some());
    let said = asked(&w).expect("asked");
    let begins = "This comes of the chat you left, \u{201c}Lamps on Fridays\u{201d}, read back once it was over.\n";
    assert!(said.starts_with(begins), "{said}");
    assert!(said.contains("\nWrites: \u{201c}Plays the lamp deck on Fridays.\u{201d}\n"), "{said}");
    assert!(models.asked.lock().unwrap().len() == 1 && user(&w).is_empty(), "nothing is written before the yes");
}

/// Four messages, one of them Claude's: three are the person's, and it is let be.
#[test]
fn what_claude_wrote_there_is_no_message_of_the_persons() {
    let (mut w, models) = desk();
    talks(&mut w, "one", 4);
    w.hands.app.with(|ai: &mut AiState, _| {
        let mut session = ai.session().cloned().expect("on screen");
        session.turns[2].by = "claude".into();
        ai.show(Some(session));
    });
    hands::new_chat(&mut w.hands.app);
    w.settled();
    assert_eq!(models.asked.lock().unwrap().len(), 0);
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
