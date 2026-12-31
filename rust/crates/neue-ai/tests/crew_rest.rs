//! What a crew does at its edges, one by one: what an earlier run of the app said already, two crews at once, a profile's own
//! bounds, a task that breaks off or hangs, and the supervisor's cues.

mod crew_room;
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crew_room::{Room, answered, answers, call, connection, held, round, until, used};
use neue_ai::crews::agent::{CrewRun, INTERRUPTED, interrupted};
use neue_ai::crews::asked::Ask;
use neue_ai::crews::carry_on::Answered;
use neue_ai::crews::running::priced;
use neue_core::ai::agent_loop::TurnRequest;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, ToolResult};
use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::crew_carry_on::{self, DONE};
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::crew_review::{KEPT, PENDING};
use neue_core::ai::crew::crew_rules::CrewBounds;
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::crew::schedules;
use neue_core::ai::operator_words;
use neue_core::ai::tool_tiers::{ALLOW, ASK};
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use quick::quick;

fn brief(request: &TurnRequest) -> String {
    request.history[0].text()
}

fn preset(id: &str) -> RunProfile {
    RunProfile { budget: RunBudget::of_minutes(30), ..run_profile::preset(id, ASK, None, None) }
}

/// Holds every model that is asked until it is let go of or stopped.
fn holding(room: &Room) -> Stop {
    let hold = Stop::new();
    let h = hold.clone();
    room.mind(move |_, request, stop| {
        while !h.stopped() && !stop.wait(Duration::from_millis(3)) {}
        vec![answers(&format!("Report: {}", brief(request)))]
    });
    hold
}

fn spawned(room: &Room, crew: &str, input: &str) {
    let answer = room.tool(crew, "agent_spawn", input);
    assert!(!answer.is_error, "{}", answer.content);
}

fn working(room: &Room, crew: &str) -> usize {
    room.crews.of(crew).snapshot().tasks.iter().filter(|t| t.state == TaskState::Running).count()
}

/// The last turn's unanswered calls are answered as interrupted, and those are errors.
#[test]
fn a_call_nobody_answered_is_an_error_to_whoever_goes_on() {
    let asks = ChatTurn::new(Role::Assistant, vec![call("a", "calculate", &[])], 0);
    let whole = interrupted(vec![ChatTurn::user("x", None, 0, Vec::new()), asks]);
    let results = whole[2].tool_results();
    assert_eq!((results[0].id.as_str(), results[0].content.as_str(), results[0].is_error), ("a", INTERRUPTED, true));
}

/// A call its provider gave no price is counted at list prices; one it priced is as it said, and an unknown model stays so.
#[test]
fn a_call_is_priced_once() {
    let on = AiConnection { model: "claude-opus-5-5".into(), ..connection("c") };
    assert!(priced(&used(1_000_000, 0, None), &on).cost_usd.is_some_and(|cost| cost > 0.0));
    assert_eq!(priced(&used(1_000_000, 0, Some(0.5)), &on).cost_usd, Some(0.5));
    assert_eq!(priced(&used(1_000_000, 0, None), &connection("c")).cost_usd, None);
}

/// A profile's own bounds hold within the engine's: how many at once, how deep, and never past what a profile may say.
#[test]
fn a_profiles_bounds_are_the_engines() {
    let room = Room::new();
    let hold = holding(&room);
    let profile = RunProfile { parallel: 1, depth: 1, ..preset(run_profile::FREE_HAND) };
    room.crews.begin("s", &profile).expect("begun");
    spawned(&room, "s", r#"{"role":"worker","brief":"one"}"#);
    spawned(&room, "s", r#"{"role":"scout","brief":"two"}"#);
    until("asked", || !held(&room.desk.made).is_empty());
    thread::sleep(Duration::from_millis(60));
    assert_eq!(working(&room, "s"), 1, "one at a time");
    // An agent of a crew one deep starts none of its own.
    let starts = AgentRole { spawns: vec!["scout".into()], ..agent_role::worker() };
    let me = CrewRun::new(("s", "t1"), &starts, "chat", Some(connection("c-made")), Stop::new());
    let scout = agent_role::scout();
    let ask = Ask { caller: Some(&me), ..Ask::new("s", Some(&scout), "deeper") };
    let why = room.crews.spawn(&ask).refused.expect("too deep");
    assert!(!why.contains("may not start"), "{why}");
    hold.stop();
    until("both", || room.crews.of("s").snapshot().tasks.iter().all(|t| t.state == TaskState::Done));
    let wild = RunProfile { parallel: 10_000, ..preset(run_profile::FREE_HAND) };
    room.crews.begin("s-wild", &wild).expect("begun");
    assert_eq!(room.crews.profile_of("s-wild"), Some(wild.sanitised()));
    assert_ne!(wild.sanitised(), wild);
}

/// A profile's own bound on how many work at once holds on a plan's command-line app too.
#[test]
fn a_profile_bounds_a_plans_app() {
    let room = Room::new();
    room.crews.bound(CrewBounds { at_once_cli: 3, ..CrewBounds::default() });
    held(&room.desk.prefs).connections[0].provider = "claude-code".into();
    let hold = holding(&room);
    room.crews.begin("s", &RunProfile { parallel: 1, ..preset(run_profile::FREE_HAND) }).expect("begun");
    for _ in 0..2 {
        spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    }
    until("asked", || !held(&room.desk.made).is_empty());
    thread::sleep(Duration::from_millis(60));
    assert_eq!(working(&room, "s"), 1);
    hold.stop();
    until("both", || room.crews.of("s").snapshot().tasks.iter().all(|t| t.state == TaskState::Done));
}

/// The app's own checks are one at a time whatever a plan's app may do at once.
#[test]
fn checks_are_one_at_a_time_on_any_bounds() {
    let room = Room::new();
    room.crews.bound(CrewBounds { at_once_cli: 3, ..CrewBounds::default() });
    let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    thread::scope(|scope| {
        for _ in 0..3 {
            let (crews, now, most) = (room.crews.clone(), now.clone(), most.clone());
            scope.spawn(move || {
                let work = move |_: &neue_ai::crews::hosted::Task| {
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    thread::sleep(Duration::from_millis(30));
                    now.fetch_sub(1, Ordering::SeqCst);
                    Ok(String::new())
                };
                crews.code_task(("s", None), (&agent_role::checker(), "Check"), work, &Stop::new())
            });
        }
    });
    assert_eq!(most.load(Ordering::SeqCst), 1);
}

/// What an earlier run of the app said of a crew's end is not said again by the next.
#[test]
fn a_spent_crew_taken_up_again_says_so_once() {
    let mut room = Room::new();
    let hold = Stop::new();
    let h = hold.clone();
    room.mind(move |_, request, stop| {
        if request.history.len() > 1 {
            while !h.stopped() && !stop.wait(Duration::from_millis(3)) {}
        }
        vec![round(vec![call("a", "calculate", &[("expression", "1")])], used(1, 1, Some(3.0)))]
    });
    let profile = RunProfile { budget: RunBudget::of_dollars(1.0), ..preset(run_profile::LOOK_ONLY) };
    room.crews.begin("s", &profile).expect("begun");
    spawned(&room, "s", r#"{"role":"scout","brief":"dig"}"#);
    until("said", || !held(&room.desk.notes).is_empty());
    let old = room.crews.clone();
    room.again();
    until("shown", || {
        let _ = room.crews.of("s");
        room.crews.shown("s").is_some()
    });
    room.crews.settle();
    assert!(room.crews.shown("s").is_some_and(|crew| crew.limit.is_some()));
    assert_eq!(held(&room.desk.notes).len(), 0);
    old.stop("s");
    hold.stop();
}

/// A crew whose run is over is history: asked for again, its conversation has a new one, in a file of its own.
#[test]
fn a_crew_that_is_over_is_never_taken_up() {
    let mut room = Room::new();
    room.crews.begin("s", &preset(run_profile::LOOK_ONLY)).expect("begun");
    spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    until("ended", || room.crews.of("s").snapshot().tasks[0].state == TaskState::Done);
    room.crews.root_done("s", Some(DONE));
    until("over", || room.crews.of("s").is_over());
    room.again();
    assert!(room.crews.of("s").snapshot().tasks.is_empty());
    assert_eq!(room.crews.profile_of("s"), None);
}

/// The root's last words are on the disk before the log says that the run is over.
#[test]
fn a_run_is_not_over_before_its_roots_words_are_kept() {
    let room = Room::new();
    room.crews.begin("s", &preset(run_profile::LOOK_ONLY)).expect("begun");
    spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    until("ended", || room.crews.of("s").snapshot().tasks[0].state == TaskState::Done);
    room.crews.settle();
    let (kept, until_kept) = std::sync::mpsc::channel();
    *held(&room.desk.saves) = Some(until_kept);
    room.crews.root_done("s", Some(DONE));
    let over = || {
        let logs = std::fs::read_dir(room.path("s")).expect("its folder").flatten();
        let logs = logs.filter(|f| f.file_name().to_string_lossy().starts_with("log-"));
        logs.map(|f| std::fs::read_to_string(f.path()).expect("read")).any(|log| log.contains(r#""state":"over""#))
    };
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(room.crews.of("s").is_over() && !over(), "an app ended now is to ask for them again");
    kept.send(()).expect("held up");
    room.crews.settle();
    assert!(over());
}

/// Begun again, a conversation's crew keeps what the last one wrote, but for what rests on something from outside; and the last
/// one's late words never stand in the new one's place.
#[test]
fn a_new_crew_settles_the_last_ones_writes_and_hides_it() {
    let room = Room::new();
    let hold = Arc::new(AtomicBool::new(false));
    let h = hold.clone();
    room.mind(move |_, _, _| {
        while !h.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(3));
        }
        vec![answers("Late")]
    });
    let reviews = room.crews.reviews();
    let profile = preset(run_profile::FREE_HAND);
    room.crews.begin("s", &profile).expect("begun");
    reviews.outside().taint("s", "t2", &["web: a made-up page".to_string()]).expect("written");
    for (task, of) in [("t1", "guide:d-1"), ("t2", "guide:d-2")] {
        let before = reviews.snapshot("memory", &[of.to_string()]).expect("read");
        let (file, _) = neue_core::ai::crew::review_targets::target("memory", of).expect("a file");
        room.put(&format!("../{file}"), "- One.\n");
        let by = neue_ai::crews::reviews::Writer { crew: "s", task, role: "worker" };
        reviews.wrote(by, ("memory", "Wrote"), &before, None, 7).expect("written down");
    }
    spawned(&room, "s", r#"{"role":"scout","brief":"slow"}"#);
    until("asked", || !held(&room.desk.made).is_empty());
    let old = room.crews.of("s");
    // A new log each: its name is the moment it began.
    thread::sleep(Duration::from_millis(5));
    room.crews.begin("s", &profile).expect("begun again");
    let states: Vec<String> = reviews.of("s").into_iter().map(|w| w.state).collect();
    assert_eq!(states, [KEPT, PENDING]);
    spawned(&room, "s", r#"{"role":"scout","brief":"new"}"#);
    room.crews.settle();
    hold.store(true, Ordering::SeqCst);
    until("the old one ended", || old.snapshot().tasks[0].state.ended());
    room.crews.settle();
    let shown = room.crews.shown("s").expect("shown");
    assert_eq!(shown.tasks.iter().map(|t| t.brief.as_str()).collect::<Vec<_>>(), ["new"]);
}

/// Work of the app's that breaks down in the middle is a failure, said; never a stop, and nobody waits for it.
#[test]
fn work_that_breaks_down_is_a_failure() {
    let room = Room::new();
    let broke = |_: &neue_ai::crews::hosted::Task| -> Result<String, String> { panic!("made up") };
    let ran = room.crews.code_task(("s", None), (&agent_role::checker(), "Check"), broke, &Stop::new());
    assert_eq!(ran, Err("The agent broke off in the app itself.".to_string()));
}

/// The stall watch rests while a tool works, and only then: a model that says nothing after one is ended. Its time is long enough
/// for an agent to begin in on a busy machine: one ended before its tool shows nothing of either.
#[test]
fn a_model_that_hangs_after_its_tool_is_stalled() {
    let room = Room::new();
    room.crews.bound(CrewBounds { stall_ms: 2_000, ..CrewBounds::default() });
    room.hand(|call, _| {
        thread::sleep(Duration::from_secs(4));
        Ok(ToolResult::new(&call.id, &call.name, "1"))
    });
    room.mind(|_, request, stop| {
        if !answered(request).is_empty() {
            let _ = stop.wait(Duration::from_mins(1));
        }
        vec![round(vec![call("a", "calculate", &[("expression", "1")])], used(1, 1, None))]
    });
    spawned(&room, "s", r#"{"role":"scout","brief":"hang"}"#);
    until("ended", || room.crews.of("s").snapshot().tasks[0].state.ended());
    assert_eq!(held(&room.desk.ran).len(), 1, "its tool ran to its end");
    assert_eq!(room.crews.of("s").snapshot().tasks[0].state, TaskState::Failed);
}

/// A writer waits for what another crew writes, and begins once that is let go of.
#[test]
fn a_claim_let_go_of_in_one_crew_wakes_another() {
    quick(Duration::from_secs(2), woken);
}

/// How long after one crew was stopped the other began: it is told, and does not find out as it looks again.
fn woken() -> Duration {
    let room = Room::new();
    let hold = holding(&room);
    held(&room.desk.prefs).tiers.write = ALLOW.into();
    let worker = r#"{"role":"worker","brief":"write","claims":["write playbook:d-1"]}"#;
    spawned(&room, "a", worker);
    until("asked", || held(&room.desk.made).len() == 1);
    spawned(&room, "b", worker);
    thread::sleep(Duration::from_millis(60));
    assert_eq!((working(&room, "a"), working(&room, "b"), held(&room.desk.made).len()), (1, 0, 1));
    let began = Instant::now();
    room.crews.stop("a");
    until("its turn", || held(&room.desk.made).len() == 2);
    let took = began.elapsed();
    hold.stop();
    until("written", || room.crews.of("b").snapshot().tasks[0].state == TaskState::Done);
    took
}

/// What an ended task left on the board is a leak: let go of when it is looked at, and said. A job of the app's is not.
#[test]
fn what_an_ended_task_left_is_let_go_of() {
    let room = Room::new();
    spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    until("ended", || room.crews.of("s").snapshot().tasks[0].state == TaskState::Done);
    let look =
        |who: &str, what: &str| room.crews.board().lock().expect("held").look(who, &[Claim::new(what, true)], &[]);
    look("s/t1", "playbook:d-1").expect("free");
    assert_eq!(look("other/t1", "playbook:d-1"), Ok(()));
    room.crews.settle();
    assert!(held(&room.desk.events).iter().any(|line| line.contains("held by s/t1 was let go")));
}

/// Once round in circles, whatever else it asks for is refused too: its run is ending.
#[test]
fn nothing_more_runs_once_it_went_round_in_circles() {
    let room = Room::new();
    room.mind(|_, request, _| {
        let n = answered(request).len();
        let id = n.to_string();
        vec![match n {
            0..=2 => round(vec![call(&id, "calculate", &[("expression", "1")])], used(1, 1, None)),
            3 => round(vec![call(&id, "calculate", &[("expression", "2")])], used(1, 1, None)),
            _ => answers("What I have"),
        }]
    });
    spawned(&room, "s", r#"{"role":"scout","brief":"circle"}"#);
    let _ = room.tool("s", "agent_wait", "{}");
    assert_eq!(held(&room.desk.ran).len(), 2);
}

/// A word sent to an agent at work is said beside its next answer; and the study's browser is the one task's that drives it.
#[test]
fn an_agent_hears_that_something_waits_for_it() {
    let room = Room::new();
    let (crews, drives) = (Arc::downgrade(&room.crews), Arc::new(Mutex::new(Vec::new())));
    let d = drives.clone();
    room.hand(move |call, by| {
        let crews = crews.upgrade().expect("open");
        assert_eq!(crews.of(&by.crew).send(ROOT, &by.task, "Look at the made-up newts too."), None);
        held(&d).push(crews.browser());
        Ok(ToolResult::new(&call.id, &call.name, "1"))
    });
    let heard = Arc::new(Mutex::new(Vec::new()));
    let h = heard.clone();
    room.mind(move |_, request, _| {
        let got = answered(request);
        *held(&h) = got.iter().map(|r| r.content.clone()).collect();
        let id = got.len().to_string();
        vec![match got.len() {
            0 => round(vec![call(&id, "browser_open", &[("url", "x")])], used(1, 1, None)),
            1 => round(vec![call(&id, "calculate", &[("expression", "1")])], used(1, 1, None)),
            _ => answers("Done"),
        }]
    });
    spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    let _ = room.tool("s", "agent_wait", "{}");
    let heard = held(&heard).clone();
    assert!(heard[0].contains("not one of a scout's tools"), "{heard:?}");
    assert!(heard[1].starts_with('1') && heard[1].len() > 1, "{heard:?}");
    assert_eq!(*held(&drives), [Some("s/t1".to_string())], "held from the first of its calls");
    assert_eq!(room.crews.browser(), None);
}

/// A task that is stopped while it waits for the browser leaves no place in the line behind it.
#[test]
fn a_stopped_task_leaves_the_browsers_line() {
    let room = Room::new();
    let studies = |of: &'static str, stop: Stop, hold: Stop| {
        let crews = room.crews.clone();
        thread::spawn(move || {
            let body = move |by: &CrewRun| {
                while !hold.stopped() && !by.stop.wait(Duration::from_millis(3)) {}
                Ok(())
            };
            crews.study_task((of, &preset(run_profile::STUDY)), Vec::new(), "Study", body, &stop)
        })
    };
    let (hold, first) = (Stop::new(), Stop::new());
    let one = studies("one", first, hold.clone());
    until("the first drives", || room.crews.browser().is_some());
    let second = Stop::new();
    let two = studies("two", second.clone(), hold.clone());
    until("the second waits", || working(&room, "study-two") == 1);
    thread::sleep(Duration::from_millis(30));
    second.stop();
    assert_eq!(two.join().expect("over"), neue_ai::crews::asked::Studied::Stopped);
    until("the second is stopped too", || working(&room, "study-two") == 0);
    hold.stop();
    assert_eq!(one.join().expect("over"), neue_ai::crews::asked::Studied::Ran);
    until("nobody drives", || room.crews.browser().is_none());
}

fn asked(id: &str) -> AiSession {
    AiSession { turns: vec![ChatTurn::user("Go", None, 1, Vec::new())], ..AiSession::new(id) }
}

const WELL: Answered =
    Answered { out_of_steps: false, stopped: false, failed: false, passes: false, waits: false, error: None };

/// Cued while its plan is open, a root that changes nothing is let be after three; and what is remembered of one run is not
/// the next one's.
#[test]
fn a_root_that_changes_nothing_is_cued_no_more() {
    let room = Room::new();
    *held(&room.desk.panel_shows) = Some(("s".into(), false));
    *held(&room.desk.plan) = vec!["[ ] Part one".into()];
    for run in 1..=2 {
        held(&room.desk.cues).clear();
        room.crews.begin("s", &preset(run_profile::FREE_HAND)).expect("begun");
        for cue in 1..=crew_carry_on::NO_CHANGE {
            room.crews.root_busy("s");
            room.crews.root_answered(&asked("s"), WELL);
            until("cued", || held(&room.desk.cues).len() == usize::try_from(cue).expect("few"));
        }
        room.crews.root_answered(&asked("s"), WELL);
        until("over", || room.crews.budgeted("s").is_none());
        let why = room.crews.of("s").snapshot().over_why;
        assert!(why.is_some_and(|why| why.contains("changed nothing")), "run {run}");
    }
}

/// A cue waits a moment: a conversation left meanwhile is not cued, and its crew's run ends, said.
#[test]
fn a_cue_never_reaches_a_conversation_left_meanwhile() {
    let room = Room::new();
    *held(&room.desk.panel_shows) = Some(("s".into(), false));
    *held(&room.desk.plan) = vec!["[ ] Part one".into()];
    room.crews.begin("s", &preset(run_profile::FREE_HAND)).expect("begun");
    room.crews.root_answered(&asked("s"), WELL);
    *held(&room.desk.panel_shows) = Some(("another".into(), false));
    until("over", || room.crews.budgeted("s").is_none());
    let why = room.crews.of("s").snapshot().over_why;
    assert_eq!(why.as_deref(), Some("the supervisor's cue found the crew stopped or another conversation open"));
    assert!(held(&room.desk.cues).is_empty());
}

/// A summary under way is waited for, and Claude's turn that waits for its answer: the root is cued after them. A stop meanwhile
/// ends the run, and so does the conversation left (B1301).
#[test]
fn a_cue_waits_for_a_summary_and_for_claudes_turn_and_never_goes_past_a_stop() {
    let long = Duration::from_millis(1_900);
    let begun = |working: bool| {
        let room = Room::new();
        *held(&room.desk.panel_shows) = Some(("s".into(), working));
        *held(&room.desk.plan) = vec!["[ ] Part one".into()];
        room.crews.begin("s", &preset(run_profile::FREE_HAND)).expect("begun");
        room
    };
    let shown = |room: &Room, working: bool| *held(&room.desk.panel_shows) = Some(("s".into(), working));
    let cued = |room: &Room| held(&room.desk.cues).len();
    let room = begun(true);
    room.crews.root_answered(&asked("s"), WELL);
    thread::sleep(long);
    assert_eq!((cued(&room), room.crews.budgeted("s").is_some()), (0, true), "a summary goes on");
    shown(&room, false);
    until("cued", || cued(&room) == 1);
    // Its turn is written, and its answer has not begun.
    let room = begun(false);
    let mut session = asked("s");
    session.turns.push(ChatTurn { by: operator_words::BY.into(), ..ChatTurn::user("And?", None, 2, Vec::new()) });
    held(&room.desk.sessions).push(session.clone());
    room.crews.root_answered(&session, WELL);
    thread::sleep(long);
    assert_eq!((cued(&room), room.crews.budgeted("s").is_some()), (0, true), "Claude speaks");
    held(&room.desk.sessions)[0].turns.push(ChatTurn::assistant("Yes.", 3));
    until("cued", || cued(&room) == 1);
    // An answer begun meanwhile is looked at as it ends.
    let room = begun(false);
    room.crews.root_answered(&asked("s"), WELL);
    room.crews.root_begins("s");
    thread::sleep(long);
    assert_eq!((cued(&room), room.crews.budgeted("s").is_some()), (0, true), "it answers");
    // Stopped.
    room.crews.root_answered(&asked("s"), WELL);
    room.crews.stop("s");
    until("over", || room.crews.budgeted("s").is_none());
    let why = room.crews.of("s").snapshot().over_why;
    assert_eq!((why.as_deref(), cued(&room)), (Some(crew_carry_on::STOPPED), 0));
}

/// The run goes on where the supervisor gives up after cues that changed nothing, just as the person wrote: that answer is counted,
/// and at its end the run is over for the same reason, never cued again, unless something changed. The next run there begins with
/// no cues to remember (B1302).
#[test]
fn words_wait_as_the_supervisor_gives_up() {
    for changes in [false, true] {
        let room = Room::new();
        *held(&room.desk.panel_shows) = Some(("s".into(), false));
        *held(&room.desk.plan) = vec!["[ ] Part one".into()];
        room.crews.begin("s", &preset(run_profile::FREE_HAND)).expect("begun");
        let many = usize::try_from(crew_carry_on::NO_CHANGE).expect("few");
        for n in 1..=many {
            room.crews.root_answered(&asked("s"), WELL);
            until("cued", || held(&room.desk.cues).len() == n);
            room.crews.root_begins("s");
        }
        room.crews.root_answered(&asked("s"), Answered { waits: true, ..WELL });
        room.crews.root_begins("s");
        thread::sleep(Duration::from_millis(1_900));
        assert!(room.crews.budgeted("s").is_some(), "over: {:?}", room.crews.of("s").snapshot().over_why);
        let mut session = asked("s");
        if changes {
            let written = call("w", "memory", &[("action", "add"), ("text", "Paper burns.")]);
            session.turns.push(ChatTurn::new(Role::Assistant, vec![written], 2));
            let result = ToolResult::new("w", "memory", "Kept.");
            session.turns.push(ChatTurn::new(Role::User, vec![Part::ToolResult(result)], 3));
        }
        room.crews.root_answered(&session, WELL);
        if changes {
            until("cued again", || held(&room.desk.cues).len() == many + 1);
            continue;
        }
        until("over", || room.crews.budgeted("s").is_none());
        assert!(room.crews.of("s").snapshot().over_why.is_some_and(|why| why.contains("changed nothing")));
        assert_eq!(held(&room.desk.cues).len(), many);
        // Left, and begun anew: three cues more.
        room.crews.begin("s", &preset(run_profile::FREE_HAND)).expect("begun");
        room.crews.root_answered(&asked("s"), WELL);
        until("cued", || held(&room.desk.cues).len() == many + 1);
    }
}

/// A swarm taken up again while somebody is at work in its conversation is told of, and no look waits through that: a stop of its
/// agents then never ends the run of a root that answers (B1301).
#[test]
fn a_root_taken_up_under_an_answer_is_not_looked_at() {
    let mut room = Room::new();
    let hold = holding(&room);
    room.crews.begin("s", &RunProfile { resume: true, ..preset(run_profile::OVERNIGHT) }).expect("begun");
    spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    until("asked", || !held(&room.desk.made).is_empty());
    held(&room.desk.sessions).push(asked("s"));
    *held(&room.desk.panel_shows) = Some(("s".into(), true));
    let old = room.crews.clone();
    room.again();
    room.crews.restore("s");
    room.crews.root_busy("s");
    room.crews.stop("s");
    thread::sleep(Duration::from_millis(1_900));
    assert!(room.crews.budgeted("s").is_some(), "its root answers");
    assert!(held(&room.desk.cues).is_empty());
    old.stop("s");
    hold.stop();
}

/// Only a write kept counts as kept work: one that still waits is not a decision.
#[test]
fn kept_work_is_what_was_kept() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    for of in ["guide:d-1", "guide:d-2"] {
        let before = reviews.snapshot("memory", &[of.to_string()]).expect("read");
        let (file, _) = neue_core::ai::crew::review_targets::target("memory", of).expect("a file");
        room.put(&format!("../{file}"), "- One.\n");
        let by = neue_ai::crews::reviews::Writer { crew: "s", task: "t1", role: "worker" };
        reviews.wrote(by, ("memory", "Wrote"), &before, None, 7).expect("written down");
    }
    assert_eq!((room.crews.kept_work("s"), room.crews.work_done(&asked("s"))), (0, 2));
    reviews.keep("s", 1, "").expect("kept");
    assert_eq!((room.crews.kept_work("s"), room.crews.work_done(&asked("s"))), (1, 2));
}

/// A root cut off in the middle of its answer is cued when its crew is taken up, and so is a night's whose answer was whole, as it would
/// have been had the app not closed; one whose profile does not go on by itself is not.
#[test]
fn a_root_cut_off_in_its_answer_is_cued_when_taken_up() {
    let calls = ChatTurn::new(Role::Assistant, vec![call("a", "calculate", &[])], 2);
    let whole = ChatTurn::new(Role::Assistant, vec![Part::of_text("Whole.")], 2);
    let waits = (whole.clone(), false, 0);
    for (last, resume, cues) in [(calls.clone(), true, 1), (whole, true, 1), (calls, false, 0), waits] {
        let mut room = Room::new();
        let hold = holding(&room);
        let profile = RunProfile { resume, ..preset(run_profile::OVERNIGHT) };
        room.crews.begin("s", &profile).expect("begun");
        spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
        until("asked", || !held(&room.desk.made).is_empty());
        let mut session = asked("s");
        let owed = !last.tool_uses().is_empty();
        session.turns.push(last);
        held(&room.desk.sessions).push(session);
        *held(&room.desk.panel_shows) = Some(("s".into(), false));
        let old = room.crews.clone();
        room.again();
        room.crews.restore("s");
        if cues == 1 {
            until("cued", || !held(&room.desk.cues).is_empty());
        } else {
            thread::sleep(Duration::from_millis(1_700));
        }
        assert_eq!(held(&room.desk.cues).len(), cues, "{resume}");
        if !resume {
            // Its agent waits for the person's Go on, so it is not over, whatever its root had said.
            assert_eq!(room.crews.resume("s", "t1"), None);
        }
        old.stop("s");
        hold.stop();
        if !resume {
            // It goes on by the person's press and ends: a root cut off has its report to join, and one that had answered is done (B752).
            let crew = room.crews.of("s");
            until("done", || crew.snapshot().task("t1").is_some_and(|t| t.state == TaskState::Done));
            if owed {
                thread::sleep(Duration::from_millis(200));
                assert!(!crew.is_over(), "its root is to carry on");
                crew.root_busy();
                crew.root_done(Some("answered"));
            }
            until("over", || crew.is_over());
        }
    }
}

/// A scheduled run's brief is answered by nobody there, so its run is over with its agent, whoever has that go on (B476).
#[test]
fn a_scheduled_runs_root_is_owed_nothing() {
    for resume in [true, false] {
        let mut room = Room::new();
        let hold = holding(&room);
        let profile = RunProfile { resume, ..preset(run_profile::OVERNIGHT) };
        room.crews.begin("s", &profile).expect("begun");
        spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
        until("asked", || !held(&room.desk.made).is_empty());
        let mut session = asked("s");
        session.turns.truncate(1);
        session.turns[0].by = schedules::BY.to_string();
        held(&room.desk.sessions).push(session);
        room.crews.of("s").root_done(None);
        let old = room.crews.clone();
        room.again();
        room.crews.restore("s");
        let crew = room.crews.of("s");
        assert!(!crew.is_over(), "{resume}: its agent is not done");
        if !resume {
            assert_eq!(room.crews.resume("s", "t1"), None);
        }
        old.stop("s");
        hold.stop();
        until("over", || crew.is_over());
    }
}

/// One question of the crews' budgets at a time: two crews never write over each other's.
#[test]
fn two_crews_ask_one_after_the_other() {
    let room = Room::new();
    *held(&room.desk.asking) = Duration::from_millis(60);
    room.mind(|_, request, _| {
        let id = request.history.len().to_string();
        vec![if request.history.len() < 4 {
            round(vec![call(&id, "calculate", &[("expression", &id)])], used(1, 1, Some(0.45)))
        } else {
            answers("Done")
        }]
    });
    for crew in ["a", "b", "c"] {
        let profile = RunProfile { budget: RunBudget::of_dollars(1.0), ..preset(run_profile::LOOK_ONLY) };
        room.crews.begin(crew, &profile).expect("begun");
        spawned(&room, crew, r#"{"role":"scout","brief":"look"}"#);
    }
    until("asked", || held(&room.desk.confirmed).len() == 3);
    assert_eq!(room.desk.asked_at_once.load(Ordering::SeqCst), 1);
}

/// A night left for longer than a day is opened to be read: it waits for the person, and nothing is spent until they say something. Their answer has it go on.
#[test]
fn an_old_night_that_is_opened_waits_for_the_person() {
    const HOUR: i64 = 3_600_000;
    for (hours, cues) in [(23, 1), (25, 0)] {
        for last in [Part::of_text("Whole."), call("a", "calculate", &[])] {
            let mut room = Room::new();
            *held(&room.time.0) = Some(1_000_000);
            room.crews.begin("s", &preset(run_profile::OVERNIGHT)).expect("begun");
            let mut session = asked("s");
            session.turns.push(ChatTurn::new(Role::Assistant, vec![last], 2));
            held(&room.desk.sessions).push(session);
            *held(&room.desk.panel_shows) = Some(("s".into(), false));
            room.again();
            *held(&room.time.0) = Some(1_000_000 + hours * HOUR);
            room.crews.restore("s");
            thread::sleep(Duration::from_millis(1_900));
            assert_eq!(held(&room.desk.cues).len(), cues, "{hours} hours");
        }
    }
}

/// A conversation's file goes between devices. One that names another connection than the swarm began on is carried on by nobody but the person: which of
/// their connections is paid is not a file's to say.
#[test]
fn a_swarm_goes_on_by_itself_on_its_own_connection_alone() {
    for (on, cues) in [("made-up", 1), ("another", 0)] {
        let mut room = Room::new();
        room.crews.begin("s", &preset(run_profile::OVERNIGHT)).expect("begun");
        assert!(room.crews.begins_on("s", "made-up"));
        room.crews.is_about("s", "deck-1");
        assert_eq!(
            (room.crews.began_on("s"), room.crews.deck_of("s")),
            ("made-up".into(), Some(("deck-1".into(), false)))
        );
        let mut session = AiSession { connection: Some(on.into()), ..asked("s") };
        session.turns.push(ChatTurn::new(Role::Assistant, vec![Part::of_text("Whole.")], 2));
        held(&room.desk.sessions).push(session);
        *held(&room.desk.panel_shows) = Some(("s".into(), false));
        room.again();
        room.crews.restore("s");
        until("cued, or over", || !held(&room.desk.cues).is_empty() || room.crews.budgeted("s").is_none());
        assert_eq!(held(&room.desk.cues).len(), cues, "{on}");
        if cues == 0 {
            let why = room.crews.of("s").snapshot().over_why;
            assert!(why.is_none_or(|why| why.contains("another connection")));
        }
    }
}
