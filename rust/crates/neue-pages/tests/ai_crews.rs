//! The crew's block, its review, and what the crews ask of the window, over a made-up engine: what each press asks of it and of
//! nobody else, what stands when the panel turns elsewhere, and a start that never loses its brief (`CrewBlock`,
//! `CrewReviewRows`, `AiState.open`).

mod common;

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::ai::{DESK, Made, ai, called, long, open, send, show};
use common::window::Window;
use neue_core::ai::chat::{AiSession, Role, Usage};
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskState, TaskView};
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_history::{CrewHistory, Task};
use neue_core::ai::crew::crew_review::{CrewWrite, KEPT, MEMORY, PENDING};
use neue_core::ai::crew::routes::{self, Resolved};
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::crew::schedules::Schedule;
use neue_core::ai::tool_tiers::ASK;
use neue_core::kotlinx::{self, Config};
use neue_pages::ai::AiState;
use neue_pages::ai::crew::start::{self, Proposal};
use neue_pages::ai::crews::{self, Beat, Crews, Engine, Made as Runs, Routed, Row, Wish, Wishes};
use neue_pages::ai::run::Told;
use neue_pages::builder::Form;

/// What a made-up engine shows, and what it was asked to do.
#[derive(Default)]
struct Kept {
    shown: Vec<(String, CrewSnapshot)>,
    profiled: Vec<String>,
    tray: Vec<Row>,
    writes: Vec<CrewWrite>,
    elsewhere: Vec<CrewHistory>,
    reviewed: u64,
    did: Vec<String>,
    refuses: Option<String>,
    wishes: Option<Wishes>,
    beat: Beat,
}

#[derive(Clone, Default)]
struct Acts(Arc<Mutex<Kept>>);

impl Acts {
    fn at<R>(&self, does: impl FnOnce(&mut Kept) -> R) -> R {
        does(&mut self.0.lock().expect("held"))
    }

    fn did(&self, what: String) {
        self.at(|kept| kept.did.push(what));
    }

    fn done(&self) -> Vec<String> {
        self.at(|kept| std::mem::take(&mut kept.did))
    }

    /// Something of it is another, and the window hears so.
    fn changes(&self, does: impl FnOnce(&mut Kept)) {
        let beat = self.at(|kept| {
            does(kept);
            kept.beat.clone()
        });
        beat.changed();
    }
}

impl Engine for Acts {
    fn shown(&self, of: &str) -> Option<CrewSnapshot> {
        self.at(|kept| kept.shown.iter().find(|(id, _)| id == of).map(|(_, crew)| crew.clone()))
    }

    fn used(&self, _: &str) -> Option<f64> {
        Some(0.856)
    }

    fn profiled(&self, of: &str) -> bool {
        self.at(|kept| kept.profiled.iter().any(|id| id == of))
    }

    fn working(&self) -> Vec<String> {
        Vec::new()
    }

    fn tray(&self) -> Vec<Row> {
        self.at(|kept| kept.tray.clone())
    }

    fn reply(&self, question: &str, yes: bool) {
        self.did(format!("reply {question} {yes}"));
    }

    fn stop(&self, of: &str) {
        self.did(format!("stop {of}"));
    }

    fn cancel(&self, of: &str, task: &str) {
        self.did(format!("cancel {of} {task}"));
    }

    fn reviewed(&self) -> u64 {
        self.at(|kept| kept.reviewed)
    }

    fn restore(&self, of: &str) {
        self.did(format!("restore {of}"));
    }

    fn resume(&self, of: &str, task: &str) -> Option<String> {
        self.did(format!("resume {of} {task}"));
        self.at(|kept| kept.refuses.clone())
    }

    fn writes(&self, _: &str) -> Vec<CrewWrite> {
        self.at(|kept| kept.writes.clone())
    }

    fn keep(&self, of: &str, n: i32) -> Result<(), String> {
        self.did(format!("keep {of} {n}"));
        self.at(|kept| kept.refuses.clone()).map_or(Ok(()), Err)
    }

    fn undo(&self, of: &str, n: i32) -> Result<(), String> {
        self.did(format!("undo {of} {n}"));
        self.at(|kept| kept.refuses.clone()).map_or(Ok(()), Err)
    }

    fn elsewhere(&self, _: &str) -> Vec<CrewHistory> {
        self.at(|kept| kept.elsewhere.clone())
    }

    fn routed(&self) -> Option<Routed> {
        let no = self.at(|kept| kept.refuses.clone());
        let to = |role: &&'static str| (*role, Resolved::Not(no.clone().unwrap_or_else(|| "no list".into())));
        Some(Routed {
            roles: routes::ROLES.iter().filter(|_| no.is_some()).map(to).collect(),
            priced: false,
            plan: false,
        })
    }

    fn start(&self, form: &Fields) -> Result<(), String> {
        self.did(format!("start {}|{}|{}", form.brief, form.preset, form.minutes));
        self.at(|kept| kept.refuses.clone()).map_or(Ok(()), Err)
    }

    fn schedules(&self) -> Vec<(Schedule, bool)> {
        Vec::new()
    }

    fn pause(&self, _: &str, _: bool) -> Result<(), String> {
        Ok(())
    }

    fn delete(&self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn confirm(&self, _: &str) -> Result<bool, String> {
        Ok(true)
    }

    fn forget(&self) {}
}

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2400), 1.0);

fn desk(at: (Form, (i32, i32), f32)) -> (Window, Made, Acts) {
    let (mut w, made) = open(at);
    let acts = Acts::default();
    let engine = acts.clone();
    crews::runs(&mut w.hands.app, |wishes, beat| {
        engine.at(|kept| (kept.wishes, kept.beat) = (Some(wishes), beat));
        Runs { engine: Arc::new(engine.clone()), sleep: None, swarm: None }
    });
    w.settled();
    (w, made, acts)
}

/// Ticks until `has`: what an engine does is done on threads of its own.
fn until(w: &mut Window, what: &str, has: impl Fn(&Window) -> bool) {
    for _ in 0..2_000 {
        w.settled();
        if has(w) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("never: {what}: {:?}", w.said());
}

fn task(id: &str, state: TaskState, progress: &str, why: &str) -> TaskView {
    TaskView {
        id: id.into(),
        parent: "root".into(),
        role: "scout".into(),
        brief: "b".into(),
        steps: 12,
        state,
        progress: progress.into(),
        spent: Usage::default(),
        report: String::new(),
        why: why.into(),
        spawned_at: 1,
        ended_at: None,
        lane: "api:one".into(),
        model: "paper-lamp-2".into(),
        served: String::new(),
        part: String::new(),
        resumable: true,
        waiting_on: None,
        claims: Vec::new(),
        waiting_for: None,
    }
}

fn crew(tasks: Vec<TaskView>, profile: Option<RunProfile>) -> CrewSnapshot {
    CrewSnapshot {
        tasks,
        spent: Usage { input: 1_230_000, output: 4_567, ..Usage::default() },
        last_seq: 9,
        profile,
        limit: None,
        asking: None,
        overrun: Usage::default(),
        begun_at: 1,
        unpriced: false,
        paused_ms: 0,
        over: false,
        over_why: None,
    }
}

fn write(n: i32, task: &str, outside: &[&str], state: &str) -> CrewWrite {
    let text = format!(
        r#"{{"n":{n},"task":"{task}","role":"worker","tool":"memory","resource":"notes:made-up","words":"Kept a note about lanterns","at":1,"path":"decks/x.md","kind":"{MEMORY}","added":["a","b"],"removed":["c"],"state":"{state}"}}"#
    );
    let mut w: CrewWrite = kotlinx::decode(&text, &Config::DEFAULT).expect("a write");
    w.outside = outside.iter().map(ToString::to_string).collect();
    w
}

#[test]
fn each_agent_is_said_and_stopped_and_taken_up_by_the_persons_press() {
    let (mut w, _, acts) = desk(TALL);
    show(&mut w, long(1));
    w.settled();
    assert!(!w.mentions("Agents \u{b7}"), "a conversation that started none has no block");
    let tasks = vec![
        task("t1", TaskState::Running, "Reading the lists", ""),
        task("t2", TaskState::Stopped, "", "the app closed"),
        task("t3", TaskState::Done, "x", ""),
    ];
    acts.changes(|kept| kept.shown = vec![("long".into(), crew(tasks, None))]);
    until(&mut w, "the block", |w| w.says("Agents \u{b7} 1 working of 3"));
    let model = "on Paper Lamp \u{b7} paper-lamp-2";
    assert!(w.says(&format!("scout \u{b7} running \u{b7} {model} \u{b7} Reading the lists")), "{:?}", w.said());
    assert!(w.says(&format!("scout \u{b7} stopped \u{b7} {model} \u{b7} the app closed")));
    assert!(w.says(&format!("scout \u{b7} done \u{b7} {model}")) && w.says("1,234,567 tokens"));
    let mut ways = called(&w, "ai:crew:");
    ways.sort();
    assert_eq!(ways, ["ai:crew:on:t2", "ai:crew:stop", "ai:crew:stop:t1"]);
    acts.done();
    for way in &ways {
        w.click(way);
    }
    until(&mut w, "the press on Go on", |_| acts.at(|kept| kept.did.len()) == 3);
    let mut did = acts.done();
    did.sort();
    assert_eq!(did, ["cancel long t1", "resume long t2", "stop long"]);
    // Why it is not taken up again is said.
    acts.at(|kept| kept.refuses = Some("Its transcript is gone.".into()));
    w.click("ai:crew:on:t2");
    until(&mut w, "why not", |w| w.says("Its transcript is gone."));
}

#[test]
fn a_crew_the_person_started_says_its_budget_and_its_question() {
    let (mut w, _, acts) = desk(TALL);
    show(&mut w, long(1));
    let profile = run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None);
    acts.changes(|kept| {
        let mut of = crew(vec![task("t1", TaskState::Running, "", "")], Some(profile.clone()));
        of.asking = Some("Four fifths of its budget is used. Go on?".into());
        of.limit = Some("Its budget is spent.".into());
        of.overrun = Usage { output: 1200, ..Usage::default() };
        kept.shown = vec![("long".into(), of)];
        let row = |id: &str, of: &str| Row {
            id: id.into(),
            conversation: of.into(),
            who: "t1, a scout".into(),
            title: "Let it write?".into(),
            detail: "It would add a note.".into(),
        };
        kept.tray = vec![row("q1", "long"), row("q2", "another")];
    });
    until(&mut w, "the question", |w| w.says("t1, a scout asks: Let it write?"));
    let words =
        format!("'{}' \u{b7} Budget {}: 85 % used \u{2014} near its end.", profile.name, profile.budget.words());
    assert!(w.says(&words), "{:?}", w.said());
    assert!(w.says("Four fifths of its budget is used. Go on?"));
    assert!(w.says("Its budget is spent. The reports took 1,200 tokens more."));
    assert!(!w.has("ai:crew:yes:q2"), "another conversation's question is not asked here");
    acts.done();
    w.click("ai:crew:yes:q1");
    w.click("ai:crew:no:q1");
    assert_eq!(acts.done(), ["reply q1 true", "reply q1 false"]);
}

#[test]
fn what_the_agents_wrote_is_kept_or_taken_back_one_at_a_time() {
    let (mut w, _, acts) = desk(TALL);
    show(&mut w, long(1));
    acts.changes(|kept| {
        kept.shown = vec![("long".into(), crew(vec![task("t1", TaskState::Done, "", "")], None))];
        kept.writes = vec![
            write(1, "t1", &[], KEPT),
            write(2, "t1", &["web_search: lanterns"], PENDING),
            write(3, "t2", &[], PENDING),
        ];
        kept.reviewed = 1;
    });
    until(&mut w, "the review", |w| w.says("What the agents wrote \u{b7} 2 to review"));
    assert!(w.says("t1 \u{b7} worker") && w.says("t2 \u{b7} worker"));
    assert!(w.says("notes:made-up \u{2014} 2 added, 1 removed. Kept a note about lanterns"), "{:?}", w.said());
    assert!(w.mentions("it waits for your Keep."), "one that read outside says so");
    assert!(w.mentions("Kept: workers 1 of 1"), "{:?}", w.said());
    acts.done();
    w.click("ai:crew:keep:2");
    w.click("ai:crew:undo:3");
    until(&mut w, "both", |_| acts.at(|kept| kept.did.len()) == 2);
    let mut did = acts.done();
    did.sort();
    assert_eq!(did, ["keep long 2", "undo long 3"]);
    // One that cannot be is said, and stands.
    acts.at(|kept| kept.refuses = Some("A later write to the same place waits: decide it first.".into()));
    w.click("ai:crew:undo:2");
    until(&mut w, "why not", |w| w.says("A later write to the same place waits: decide it first."));
    assert!(w.has("ai:crew:undo:2"));
    // The person's tap is a line of its own, and decides nothing.
    acts.done();
    w.click("ai:crew:good:2");
    assert_eq!(acts.done(), Vec::<String>::new());
    let kept = w.hands.app.folder.as_ref().expect("a folder").read("ai/feedback.jsonl").expect("a tap");
    assert!(String::from_utf8(kept).expect("text").contains("crew:long:2"));
}

#[test]
fn crews_of_another_device_are_history_and_nothing_to_press() {
    let (mut w, _, acts) = desk(TALL);
    acts.at(|kept| {
        let task: Task = kotlinx::decode(
            r#"{"id":"t1","role":"scout","brief":"b","state":"done","why":"","report":"Nine lanterns."}"#,
            &Config { ignore_unknown_keys: true, ..Config::DEFAULT },
        )
        .expect("a task");
        kept.elsewhere = vec![CrewHistory {
            conversation: "long".into(),
            run: "log-1".into(),
            ended_at: 1,
            profile: String::new(),
            tasks: vec![task],
        }];
    });
    show(&mut w, long(1));
    until(&mut w, "the history", |w| w.says("Agents on another device \u{b7} history, read-only"));
    assert!(w.says("t1 \u{b7} scout \u{b7} done") && w.says("Nine lanterns."));
    assert!(called(&w, "ai:crew:").is_empty());
}

#[test]
fn a_conversation_left_stops_its_scouts_but_never_a_crew_the_person_started() {
    let (mut w, _, acts) = desk(DESK);
    show(&mut w, long(1));
    until(&mut w, "it is taken up", |_| acts.at(|kept| kept.did.contains(&"restore long".to_string())));
    acts.done();
    show(&mut w, AiSession { id: "other".into(), ..long(1) });
    until(&mut w, "the other taken up", |_| acts.at(|kept| kept.did.contains(&"restore other".to_string())));
    assert_eq!(acts.done(), ["stop long", "restore other"]);
    acts.at(|kept| kept.profiled = vec!["other".into()]);
    w.hands.app.with(|ai: &mut AiState, _| ai.show(None));
    w.settled();
    assert_eq!(acts.done(), Vec::<String>::new(), "it works on");
}

#[test]
fn the_persons_stop_stops_the_agents_too() {
    let (mut w, made, acts) = desk(DESK);
    send(&mut w, "Find them");
    let id = made.0.borrow().begun[0].session.id.clone();
    w.settled();
    acts.done();
    w.click("ai:stop");
    assert_eq!(acts.done(), [format!("stop {id}")]);
    assert_eq!(made.0.borrow().stops, 1);
}

/// What an engine wishes of the window is granted on its tick: a new conversation only while nothing answers, a turn by
/// another marked as that one's and never taking the person's box, a question on the panel's card.
#[test]
fn what_a_crew_asks_of_the_window_is_granted_on_its_tick() {
    let (mut w, made, acts) = desk(DESK);
    let wishes = acts.at(|kept| kept.wishes.clone()).expect("the way");
    w.click("ai:box");
    w.typed("half a thought");
    let fresh = wishes.ask(Wish::Fresh);
    w.settled();
    let id = fresh.recv().expect("told").expect("a conversation");
    assert_eq!(ai(&w).session().map(|s| s.id.clone()), Some(id.clone()));
    let say = |by: &str| {
        let (id, by) = (id.clone(), by.to_string());
        wishes.ask(|to| Wish::Say {
            conversation: id,
            words: "Carry on.".into(),
            by,
            plan: Some(vec!["[ ] Read".into()]),
            to,
        })
    };
    let said = say("app:crew");
    w.settled();
    assert!(said.recv().expect("told"));
    let begun = made.0.borrow().begun[0].session.clone();
    let turn = begun.turns.last().expect("a turn");
    assert_eq!((turn.role, turn.by.as_str(), turn.person_words()), (Role::User, "app:crew", Vec::new()));
    assert_eq!(common::ai::draft(&w), "half a thought", "the person's box is theirs");
    assert_eq!(wishes.seen().plan, ["[ ] Read"]);
    // It answers now: neither another turn nor another conversation.
    let (again, fresh) = (say(""), wishes.ask(Wish::Fresh));
    w.settled();
    assert!(!again.recv().expect("told") && fresh.recv().expect("told").is_err());
    let seen = wishes.seen();
    assert!(seen.panel.is_some_and(|panel| panel.working && panel.conversation == id));
    let (to, yes) = channel();
    let gone = Arc::default();
    let asks = Wish::Confirm {
        title: "Run it nightly?".into(),
        detail: "At two.".into(),
        action: "schedule_run".into(),
        to,
        gone,
    };
    wishes.make(asks);
    w.settled();
    w.settled();
    assert!(w.says("Run it nightly?"), "{:?}", w.said());
    w.click("ai:yes");
    assert_eq!(yes.try_recv(), Ok(true));
    w.settled();
    assert!(!w.says("Run it nightly?"));
}

/// A question nobody waits for any more goes, and its yes begins nothing.
#[test]
fn a_question_taken_back_leaves_the_panel() {
    let (mut w, _, acts) = desk(DESK);
    let wishes = acts.at(|kept| kept.wishes.clone()).expect("the way");
    let (to, yes) = channel();
    let gone: Arc<std::sync::atomic::AtomicBool> = Arc::default();
    let asks =
        Wish::Confirm { title: "Go on?".into(), detail: String::new(), action: "x".into(), to, gone: gone.clone() };
    wishes.make(asks);
    w.settled();
    w.settled();
    assert!(w.says("Go on?"));
    gone.store(true, std::sync::atomic::Ordering::Release);
    w.settled();
    w.settled();
    assert!(!w.says("Go on?") && yes.try_recv().is_err());
}

/// The start dialog over an engine: Start waits for what the routes come to, presses once, stays with its brief when nothing
/// began, and goes when it did.
#[test]
fn a_start_that_begins_nothing_keeps_its_brief() {
    let (mut w, _, acts) = desk(TALL);
    acts.at(|kept| kept.refuses = Some("the list could not be read".into()));
    start::open(
        &mut w.hands.app,
        Some(Proposal { brief: "Read the lanterns".into(), minutes: Some(20), ..Proposal::default() }),
    );
    w.hands.lay_out();
    let why = "The scouts' model: the list could not be read";
    until(&mut w, "the routes", |w| w.why_not("ai:start:start").as_deref() == Some(why));
    acts.at(|kept| kept.refuses = None);
    // Another choice of routes reads them again.
    w.hands.app.update_settings(|s| s.ai.routes.preset = "custom".into());
    until(&mut w, "a start that may be pressed", |w| w.why_not("ai:start:start").is_none());
    acts.at(|kept| kept.refuses = Some("Wait for the answer under way.".into()));
    acts.done();
    w.click("ai:start:start");
    until(&mut w, "why nothing began", |w| w.says("Wait for the answer under way."));
    assert_eq!(acts.done(), ["start Read the lanterns|look-only|20"]);
    assert!(w.says("Read the lanterns"), "the brief stays");
    acts.at(|kept| kept.refuses = None);
    w.click("ai:start:start");
    until(&mut w, "it is begun", |w| !w.has("ai:start:start"));
    assert_eq!(acts.done().len(), 1);
}

/// Summed up by the run and not by the page: what the panel asks for, and what it says came of it.
#[test]
fn a_conversation_is_summed_up_and_begun_afresh() {
    let (mut w, made, _) = desk(DESK);
    show(&mut w, long(8));
    neue_pages::ai::hands::open_context(&mut w.hands.app);
    w.settled();
    w.click("ai:context:fresh");
    assert!(made.0.borrow().begun.last().is_some_and(|b| b.work == neue_pages::ai::run::Work::Fresh));
    made.0.borrow_mut().tells.extend([
        Told::Summed(Some("They spoke of lanterns.".into())),
        Told::Over { problem: None, out_of_steps: false },
    ]);
    w.settled();
    let s = ai(&w).session().cloned().expect("a new one");
    assert_eq!(
        (s.summary.as_str(), s.carried_from.as_deref(), s.turns.len()),
        ("They spoke of lanterns.", Some("long"), 0)
    );
    assert!(w.says("A fresh conversation, carrying a summary of the last one."), "{:?}", w.said());
    let _ = w.hands.app.held::<Crews>().is_some();
}
