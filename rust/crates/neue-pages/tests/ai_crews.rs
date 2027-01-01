//! The crew's block, its review, and what the crews ask of the window, over a made-up engine: what each press asks of it and of
//! nobody else, what stands when the panel turns elsewhere, and a start that never loses its brief (`CrewBlock`,
//! `CrewReviewRows`, `AiState.open`).

use neue_pages_common as common;

use std::sync::Arc;
use std::sync::mpsc::channel;

use common::ai::{DESK, ai, called, long, send, show};
use common::crews::{Acts, TALL, desk, until};
use common::window::Window;
use neue_core::ai::chat::{AiSession, Role, ToolUse, Usage};
use neue_core::ai::crew::crew_clearing;
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskState, TaskView};
use neue_core::ai::crew::crew_history::{CrewHistory, Task};
use neue_core::ai::crew::crew_review::{CrewWrite, KEPT, MEMORY, PENDING};
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::tool_tiers::ASK;
use neue_core::json::Object;
use neue_core::kotlinx::{self, Config};
use neue_pages::ai::AiState;
use neue_pages::ai::crew::start::{self, Proposal};
use neue_pages::ai::crews::{self, Crews, Row, Wish};
use neue_pages::ai::hands;
use neue_pages::ai::run::Told;
use neue_pages::desk::Input;
use neue_pages::tools::{Caller, Host};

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
    assert!(w.says(&format!("scout \u{b7} working \u{b7} {model} \u{b7} Reading the lists")), "{:?}", w.said());
    assert!(w.says(&format!("scout \u{b7} stopped \u{b7} {model} \u{b7} the app closed")));
    assert!(w.says(&format!("scout \u{b7} done \u{b7} {model}")) && w.says("1,234,567 tokens"));
    // What calls that were cut off cost is reckoned, and said beside the count it is in.
    assert!(!w.mentions("cut off"));
    let words = "2 calls were cut off: counted at the most they can have cost.";
    acts.changes(|kept| kept.cut_off = Some(words.into()));
    until(&mut w, "the reckoned calls", |w| w.says(words));
    let mut ways = called(&w, "ai:crew:");
    ways.sort();
    assert_eq!(ways, ["ai:crew:on:t2", "ai:crew:stop", "ai:crew:stop:t1"]);
    assert!(w.says("Stop the agents"), "with no answer under way, the agents are all it stops");
    // The conversation's crews are taken up again as it is shown, on a thread of its own.
    until(&mut w, "it is taken up", |_| acts.at(|kept| kept.did.contains(&"restore long".to_string())));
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
    // With the connection its conversation was on removed it cannot go on, and its row says so in place of the way.
    let mut left = long(1);
    left.connection = Some("removed".into());
    show(&mut w, left);
    until(&mut w, "why it cannot", |w| w.mentions("the connection this conversation was on has been removed."));
    let mut ways = called(&w, "ai:crew:");
    ways.sort();
    assert_eq!(ways, ["ai:crew:stop", "ai:crew:stop:t1"]);
}

/// A swarm that does not go on by itself, cut off as the app was closed: once its agents are done, that their reports wait for a
/// word of the person's is said, and only then (LATER 50).
#[test]
fn a_swarm_whose_answer_broke_off_says_that_its_reports_wait() {
    const WAIT: &str = "The agents are done, but the answer broke off before their reports were read.";
    let (mut w, _, acts) = desk(TALL);
    let mut cut = long(1);
    cut.turns.truncate(1);
    show(&mut w, cut.clone());
    let stands = |w: &mut Window, second: TaskState, heads: &str| {
        let tasks = vec![task("t1", TaskState::Done, "", ""), task("t2", second, "", "")];
        acts.changes(|kept| kept.shown = vec![("long".into(), crew(tasks, None))]);
        until(w, "the block", |w| w.says(heads) && w.mentions(&format!("scout \u{b7} {}", second.word())));
        w.mentions(WAIT)
    };
    assert!(!stands(&mut w, TaskState::Stopped, "Agents \u{b7} 0 working of 2"), "one is still to be taken up");
    assert!(!stands(&mut w, TaskState::Running, "Agents \u{b7} 1 working of 2"), "one is at work");
    assert!(stands(&mut w, TaskState::Failed, "Agents \u{b7} 0 working of 2"), "{:?}", w.said());
    // Answered, nothing waits.
    show(&mut w, long(1));
    w.settled();
    assert!(!w.mentions(WAIT));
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
            whole: String::new(),
        };
        let cut = Row { whole: "It would add a note, and this is all of it.".into(), ..row("q3", "long") };
        kept.tray = vec![row("q1", "long"), row("q2", "another"), cut];
    });
    until(&mut w, "the question", |w| w.says("t1, a scout asks: Let it write?"));
    let words =
        format!("'{}' \u{b7} Budget {}: 85 % used \u{2014} near its end.", profile.name, profile.budget.words());
    assert!(w.says(&words), "{:?}", w.said());
    assert!(w.says("Four fifths of its budget is used. Go on?"));
    assert!(w.says("Its budget is spent. The reports took 1,200 tokens more."));
    assert!(!w.has("ai:crew:yes:q2"), "another conversation's question is not asked here");
    until(&mut w, "it is taken up", |_| acts.at(|kept| kept.did.contains(&"restore long".to_string())));
    acts.done();
    // All of what is cut can be read before it is answered, and less of it again.
    assert!(!w.has("ai:crew:whole:q1") && !w.mentions("this is all of it"), "{:?}", w.said());
    w.click("ai:crew:whole:q3");
    assert!(w.mentions("this is all of it") && w.says("Show less"), "{:?}", w.said());
    w.click("ai:crew:whole:q3");
    assert!(!w.mentions("this is all of it") && w.says("Show all") && acts.done().is_empty(), "{:?}", w.said());
    w.click("ai:crew:yes:q1");
    w.click("ai:crew:no:q1");
    assert_eq!(acts.done(), ["reply q1 true", "reply q1 false"]);
}

/// `crewLines()`: a conversation's swarm says its budget where Ai asks what the runs used.
#[test]
fn a_swarm_s_budget_is_said_with_what_the_runs_used() {
    let (mut w, _, acts) = desk(TALL);
    show(&mut w, long(1));
    let asked = |w: &mut Window| {
        let call = ToolUse {
            id: "t".into(),
            name: "usage_status".into(),
            input: Object::default(),
            extra: None,
            extra_from: String::new(),
        };
        let waiting = w.hands.app.with(|host: &mut Host, _| host.calls()).ask(call, Caller::default);
        let said = std::cell::OnceCell::new();
        until(w, "an answer", |_| waiting.now().is_some_and(|result| said.set(result).is_ok()));
        said.into_inner().expect("one").content
    };
    assert!(!asked(&mut w).contains("swarm"));
    let profile = run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None);
    let words = profile.budget.words();
    let mut of = crew(vec![task("t1", TaskState::Running, "", "")], Some(profile.clone()));
    of.asking = Some("Go on?".into());
    of.limit = Some("Its budget is spent.".into());
    of.overrun = Usage { output: 1200, ..Usage::default() };
    acts.changes(|kept| kept.shown = vec![("long".into(), of)]);
    let said = asked(&mut w);
    let ends = format!(
        "This conversation's swarm runs under '{}', with a budget of {words}.\nWaiting for the person: Go on?\nIts budget \
         is spent. Its reports took 1200 tokens more.",
        profile.name
    );
    assert!(said.ends_with(&ends), "{said}");
}

/// A swarm that is over says so, not that its budget cannot be measured; and what waits is there though nothing of the swarm is.
#[test]
fn what_waits_is_there_when_the_swarm_is_over() {
    let (mut w, _, acts) = desk(TALL);
    show(&mut w, long(1));
    let profile = run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None);
    acts.changes(|kept| {
        let mut of = crew(vec![task("t1", TaskState::Done, "", "")], Some(profile.clone()));
        of.over = true;
        kept.shown = vec![("long".into(), of)];
    });
    let words = format!("'{}' \u{b7} Budget {}. It has ended.", profile.name, profile.budget.words());
    until(&mut w, "that it has ended", |w| w.says(&words));
    acts.changes(|kept| {
        let profile = RunProfile { budget: RunBudget::default(), ..profile.clone() };
        let mut of = crew(vec![task("t1", TaskState::Done, "", "")], Some(profile));
        of.over = true;
        kept.shown = vec![("long".into(), of)];
    });
    let none = format!("'{}' \u{b7} No budget set. It has ended.", profile.name);
    until(&mut w, "that it had none", |w| w.says(&none));
    acts.changes(|kept| {
        kept.shown = Vec::new();
        kept.writes = vec![write(1, "root", &["web_search: lanterns"], PENDING), write(2, "t1", &[], KEPT)];
        kept.reviewed = 1;
    });
    until(&mut w, "what waits", |w| w.says("What the agents wrote \u{b7} 1 to review"));
    assert!(w.has("ai:crew:keep:1") && w.has("ai:crew:undo:1") && !w.mentions("Agents \u{b7}"), "{:?}", w.said());
    acts.changes(|kept| {
        kept.writes = vec![write(1, "root", &[], KEPT)];
        kept.reviewed = 2;
    });
    until(&mut w, "nothing waits", |w| !w.mentions("What the agents wrote"));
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
    until(&mut w, "it is taken up", |_| acts.at(|kept| kept.did.contains(&"restore long".to_string())));
    acts.done();
    // One after the other: an Undo waits for the Keep pressed before it, however long that takes.
    acts.at(|kept| kept.keeping = true);
    w.click("ai:crew:keep:2");
    until(&mut w, "the Keep", |_| acts.at(|kept| kept.did.len()) == 1);
    w.click("ai:crew:undo:3");
    for _ in 0..30 {
        w.hands.dispatch(Input::Tick);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(acts.at(|kept| kept.did.clone()), ["keep long 2"], "the Keep goes on");
    acts.at(|kept| kept.keeping = false);
    until(&mut w, "both", |_| acts.at(|kept| kept.did.len()) == 2);
    assert_eq!(acts.done(), ["keep long 2", "undo long 3"]);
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
    let kept = String::from_utf8(kept).expect("text");
    assert!(kept.contains(r#""target":"crew:long/2","kind":"good""#), "{kept}");
}

/// What the app kept with nobody's Keep is there to be read, with why, and to be taken back; and is none of what the person has kept.
#[test]
fn what_the_app_kept_by_itself_is_shown_with_an_undo() {
    let (mut w, _, acts) = desk(TALL);
    show(&mut w, long(1));
    let why = format!("{}worked out again", neue_core::ai::crew::proven_alone::PROVED);
    let by_app =
        CrewWrite { why, added: vec!["Three in forty.".into()], ..write(4, "t1", &["web_fetch a page"], KEPT) };
    acts.changes(|kept| {
        kept.shown = vec![("long".into(), crew(vec![task("t1", TaskState::Done, "", "")], None))];
        kept.writes = vec![by_app];
        kept.reviewed = 1;
    });
    until(&mut w, "the review", |w| w.says("Kept by the app itself"));
    assert!(w.mentions("Three in forty.") && w.mentions("The app proved it: worked out again"), "{:?}", w.said());
    assert!(!w.mentions("Kept: worker") && !w.has("ai:crew:keep:4"));
    until(&mut w, "it is taken up", |_| acts.at(|kept| kept.did.contains(&"restore long".to_string())));
    acts.done();
    w.click("ai:crew:undo:4");
    until(&mut w, "the Undo", |_| acts.at(|kept| kept.did.len()) == 1);
    assert_eq!(acts.done(), ["undo long 4"]);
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

/// B814: what was cleared is said in a line, the last five of them.
#[test]
fn crews_that_were_cleared_are_a_line_each() {
    let (mut w, _, acts) = desk(TALL);
    acts.at(|kept| {
        let line = |n: i64| {
            format!(
                r#"{{"id":"long/log-{n}","conversation":"long","run":"log-{n}","began":{n},"ended":{n},"what":"Reeds {n}","tasks":[{{"id":"a1","role":"scout","state":"done","at":{n}}}]}}"#
            )
        };
        kept.cleared = (1..=7).flat_map(|n| crew_clearing::read(&line(n))).collect();
    });
    show(&mut w, long(1));
    until(&mut w, "the lines", |w| w.says("Earlier swarms \u{b7} cleared after 30 days"));
    assert!(
        w.mentions("finished \u{b7} tasks 1 done \u{b7} Reeds 7") && w.mentions("Reeds 3") && !w.mentions("Reeds 2")
    );
    assert!(!w.mentions("Agents on another device") && called(&w, "ai:crew:").is_empty());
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
    until(&mut w, "it is taken up", |_| acts.at(|kept| kept.did.contains(&format!("restore {id}"))));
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
    let begun_on = ai(&w).session().and_then(|s| s.connection.clone()).expect("a connection");
    let say = |by: &str, on: &str| {
        let (id, by) = (id.clone(), by.to_string());
        wishes.ask(|to| Wish::Say {
            conversation: id,
            words: "Carry on.".into(),
            by,
            on: on.into(),
            plan: Some(vec!["[ ] Read".into()]),
            to,
        })
    };
    // Its swarm began on another connection than the one that would answer: nobody is asked.
    let elsewhere = say("app:crew", "another");
    w.settled();
    assert!(!elsewhere.recv().expect("told") && made.0.borrow().begun.is_empty());
    let said = say("app:crew", &begun_on);
    w.settled();
    assert!(said.recv().expect("told"));
    let begun = made.0.borrow().begun[0].session.clone();
    let turn = begun.turns.last().expect("a turn");
    assert_eq!((turn.role, turn.by.as_str(), turn.person_words()), (Role::User, "app:crew", Vec::new()));
    assert_eq!(common::ai::draft(&w), "half a thought", "the person's box is theirs");
    assert_eq!(wishes.seen().plan, ["[ ] Read"]);
    // It answers now: neither another turn nor another conversation.
    let (again, fresh) = (say("", ""), wishes.ask(Wish::Fresh));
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
    assert!(w.says("Go on?"), "{:?}", w.said());
    gone.store(true, std::sync::atomic::Ordering::Release);
    w.settled();
    w.settled();
    assert!(!w.says("Go on?") && yes.try_recv().is_err());
}

/// One question gone by itself, the next takes its place, and a hand on its way to *Do it* answers neither: what came is read
/// first, a second and a half of it (B1387).
#[test]
fn a_question_that_takes_another_s_place_is_read_before_it_is_answered() {
    let (mut w, _, acts) = desk(DESK);
    let wishes = acts.at(|kept| kept.wishes.clone()).expect("the way");
    let mut asks = |title: &str| {
        let (to, said) = channel();
        let gone: Arc<std::sync::atomic::AtomicBool> = Arc::default();
        let (title, detail, action) = (title.into(), String::new(), "x".into());
        wishes.make(Wish::Confirm { title, detail, action, to, gone: gone.clone() });
        w.settled();
        w.settled();
        (gone, said)
    };
    let ((gone, _first), (_stays, second)) = (asks("Run it nightly?"), asks("Delete 3 decks?"));
    assert!(w.says("Run it nightly?") && !w.says("Delete 3 decks?"), "{:?}", w.said());
    gone.store(true, std::sync::atomic::Ordering::Release);
    w.settled();
    w.settled();
    assert!(w.says("Delete 3 decks?"), "{:?}", w.said());
    for name in ["ai:yes", "ai:no"] {
        w.click(name);
    }
    assert!(second.try_recv().is_err() && w.says("Delete 3 decks?"), "a hand on its way answers nothing");
    w.hands.wait(1_600);
    w.click("ai:yes");
    assert_eq!(second.try_recv(), Ok(true));

    // One that comes as the one before it was answered was waited for, and takes its answer at once.
    let mut asks = |title: &str| {
        let (to, said) = channel();
        let (title, detail, action) = (title.into(), String::new(), "x".into());
        wishes.make(Wish::Confirm { title, detail, action, to, gone: Arc::default() });
        w.settled();
        w.settled();
        said
    };
    let (first, second) = (asks("Run it nightly?"), asks("Delete 3 decks?"));
    w.click("ai:yes");
    w.settled();
    w.click("ai:yes");
    assert_eq!((first.try_recv(), second.try_recv()), (Ok(true), Ok(true)));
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
    // This computer is kept awake where that is chosen here, and that is said before the swarm begins.
    assert!(w.mentions("The screen may still turn off."));
    w.click("ai:start:awake:0");
    assert!(acts.done().is_empty(), "nothing is chosen before Start");
    w.click("ai:start:start");
    until(&mut w, "it is begun", |w| !w.has("ai:start:start"));
    assert_eq!(acts.done(), ["kept awake true", "start Read the lanterns|look-only|20"]);
    // The next one begins on what was chosen last, and off is off.
    start::open(&mut w.hands.app, None);
    w.hands.lay_out();
    w.is_set(&[("tm", "On")]);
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

/// The app opened with Ai off, and Ai turned on an hour later: the schedules' clock begins then, and a crew the app closed under is
/// taken up (B355). Turned off, Heavy Swarm ends with it.
#[test]
fn what_runs_goes_on_as_ai_is_turned_on_and_not_only_at_launch() {
    for at_first in [true, false] {
        let (mut w, _, acts) = desk(TALL);
        w.hands.app.update_settings(|s| (s.ai.enabled, s.ai.heavy_swarm) = (at_first, true));
        crews::goes_with_ai(&mut w.hands.app);
        w.settled();
        let told = |acts: &Acts| acts.done().into_iter().filter(|d| d.starts_with("with Ai")).collect::<Vec<_>>();
        assert_eq!(told(&acts), if at_first { vec!["with Ai true true"] } else { Vec::new() });
        if !at_first {
            hands::enable(&mut w.hands.app, true);
            w.settled();
            assert_eq!(told(&acts), ["with Ai true true"]);
        }
        w.settled();
        assert_eq!(told(&acts), Vec::<String>::new(), "once for each time");
        hands::enable(&mut w.hands.app, false);
        w.settled();
        assert_eq!(told(&acts), ["with Ai false true"]);
    }
}

/// A conversation deleted as the app closes takes its crew's folder with it: it was still to go as the app ended, and no row was left
/// to delete it by (B1409).
#[test]
fn a_conversation_deleted_as_the_app_closes_is_gone_with_its_crew() {
    let (mut w, _, acts) = desk(DESK);
    common::ai::kept(&w, "a", "Lanterns", "How many lanterns?");
    w.click("ai:more");
    common::ai::found(&mut w, "Lanterns");
    w.typed("lanterns");
    w.until("it alone is listed", |w| w.has("ai:directory:row:0") && !w.has("ai:directory:row:1"));
    w.key("enter");
    common::ai::found(&mut w, "Open conversation");
    w.click("ai:directory:delete");
    acts.at(|kept| kept.slow = 300);
    w.click("ai:directory:really");
    hands::shut(&mut w.hands.app);
    assert!(acts.done().contains(&"gone a".to_string()), "its crew's files stay");
}
