//! `CrewSeatTest`, by name: Ai vs Ai seats as tasks of their match's crew, the same isolation, and a stop from either side.

mod crew_room;
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crew_room::{Room, until};
use neue_ai::crews::seat::{CrewSeat, crew_of};
use neue_core::ai::agent_loop::{Thrown, ToolRunner};
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_history;
use neue_core::duel::matches::ai_match::{CueResult, Cut, MatchPlayer};
use neue_core::json::Object;
use neue_net::live::Stop;
use quick::quick;

/// Keeps every cue's words, and answers with its own seat's tool; or does as it is told.
struct Heard {
    words: Arc<Mutex<Vec<String>>>,
    then: Box<dyn Fn() -> Result<CueResult, Cut>>,
}

impl MatchPlayer for Heard {
    fn cue(&mut self, text: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut> {
        self.words.lock().expect("held").push(text.to_string());
        let (extra, extra_from) = (None, String::new());
        let call = ToolUse { id: "t".into(), name: "duel_state".into(), input: Object::default(), extra, extra_from };
        tools.run(&call).expect("ran");
        (self.then)()
    }
}

struct Table(usize, Arc<Mutex<Vec<(usize, String)>>>);

impl ToolRunner for Table {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        self.1.lock().expect("held").push((self.0, call.name.clone()));
        Ok(ToolResult::new(&call.id, &call.name, "its table"))
    }
}

fn seat(
    room: &Room,
    n: usize,
    then: impl Fn() -> Result<CueResult, Cut> + 'static,
    ends: impl Fn() + Send + Sync + 'static,
) -> (CrewSeat, Arc<Mutex<Vec<String>>>) {
    let words = Arc::new(Mutex::new(Vec::new()));
    let inner = Heard { words: words.clone(), then: Box::new(then) };
    (CrewSeat::new(Box::new(inner), (*room.crews).clone(), "m1", n, Arc::new(ends)), words)
}

/// `eachSeatHearsOnlyItsOwnCueAndToolsAsATaskOfItsMatchsCrew`.
#[test]
fn each_seat_hears_only_its_own_cue_and_tools_as_a_task_of_its_matchs_crew() {
    let room = Room::new();
    let ten = || Ok(CueResult { tokens: 10, ..CueResult::default() });
    let ((mut a, heard_a), (mut b, heard_b)) = (seat(&room, 0, ten, || ()), seat(&room, 1, ten, || ()));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let cue = |seat: &mut CrewSeat, n: usize, words: &str| {
        assert_eq!(seat.cue(words, &mut Table(n, calls.clone())), ten());
    };
    cue(&mut a, 0, "Your move, seat 1 (its hand: a newt)");
    cue(&mut b, 1, "Your move, seat 2 (its hand: a heron)");
    cue(&mut a, 0, "Again, seat 1");
    assert_eq!(*heard_a.lock().expect("held"), ["Your move, seat 1 (its hand: a newt)", "Again, seat 1"]);
    assert_eq!(*heard_b.lock().expect("held"), ["Your move, seat 2 (its hand: a heron)"]);
    let called: Vec<usize> = calls.lock().expect("held").iter().map(|(seat, _)| *seat).collect();
    assert_eq!(called, [0, 1, 0]);
    // The app's own tasks of the match's crew: the seat's role, no tools of the crew's, no profile's scope.
    let crew = crew_of("m1");
    let snapshot = room.crews.of(&crew).snapshot();
    let briefs: Vec<&str> = snapshot.tasks.iter().map(|t| t.brief.as_str()).collect();
    assert_eq!(briefs, ["Seat 1: its move", "Seat 2: its move", "Seat 1: its move"]);
    assert!(snapshot.tasks.iter().all(|t| t.role == agent_role::SEAT && t.state == TaskState::Done));
    assert!(agent_role::seat().tools.is_empty() && room.crews.profile_of(&crew).is_none());
    assert_eq!(crew_history::of(&crew, "r1", &snapshot, 1), None, "never history to sync");
}

/// The crew's Stop ends the cue it is in, and its seat has not played; one cut short from outside takes its task with it; one
/// that broke down has failed, with its words.
#[test]
fn a_cue_and_its_task_end_together() {
    quick(Duration::from_secs(1), cut_short);
}

/// How long the cue that was stopped took.
fn cut_short() -> Duration {
    let room = Room::new();
    let (stop, began) = (Stop::new(), Arc::new(AtomicUsize::new(0)));
    let (s, b, e) = (stop.clone(), began.clone(), stop.clone());
    let waits = move || {
        b.fetch_add(1, Ordering::SeqCst);
        assert!(s.wait(Duration::from_secs(20)), "nobody stopped it");
        Err(Cut::Stopped)
    };
    let (mut one, _) = seat(&room, 0, waits, move || e.stop());
    let crews = room.crews.clone();
    let stopper = thread::spawn(move || {
        until("under way", || began.load(Ordering::SeqCst) == 1);
        crews.stop(&crew_of("m1"));
    });
    let start = Instant::now();
    let calls = Arc::default();
    let result = one.cue("Move", &mut Table(0, Arc::clone(&calls))).expect("a result");
    assert_eq!(result.failed.as_deref(), Some("The check was stopped."));
    let took = start.elapsed();
    stopper.join().expect("over");

    let (mut late, _) = seat(&room, 1, || Err(Cut::TimedOut), || ());
    assert_eq!(late.cue("Move", &mut Table(1, Arc::clone(&calls))), Err(Cut::TimedOut));
    let (mut broken, _) = seat(&room, 1, || Err(Cut::Threw("made up".into())), || ());
    let result = broken.cue("Move", &mut Table(1, calls)).expect("a result");
    assert_eq!(result.failed.as_deref(), Some("made up"));
    // The task of one cut short ends on a thread of its own.
    let crew = room.crews.of(&crew_of("m1"));
    until("nobody at work", || crew.snapshot().active().next().is_none());
    let states: Vec<TaskState> = crew.snapshot().tasks.iter().map(|t| t.state).collect();
    assert_eq!(states, [TaskState::Cancelled, TaskState::Cancelled, TaskState::Failed]);
    took
}

/// A Stop that comes just as a cue ends by itself is over with it: whoever called for the cue has it back only once what the Stop
/// ends has been ended, and the next cue is none of it.
#[test]
fn a_stop_that_comes_as_a_cue_ends_is_over_with_it() {
    let room = Room::new();
    let flag = || Arc::new(AtomicBool::new(false));
    let (ending, back, late) = (flag(), flag(), flag());
    let (began, returned, reached) = (ending.clone(), back.clone(), late.clone());
    let ends = move || {
        began.store(true, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(100));
        reached.store(returned.load(Ordering::SeqCst), Ordering::SeqCst);
    };
    let crews = room.crews.clone();
    let plays = move || {
        let crews = crews.clone();
        thread::spawn(move || crews.stop(&crew_of("m1")));
        until("it is being ended", || ending.load(Ordering::SeqCst));
        Ok(CueResult::default())
    };
    let (mut one, _) = seat(&room, 0, plays, ends);
    let _ = one.cue("Move", &mut Table(0, Arc::default()));
    back.store(true, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(200));
    assert!(!late.load(Ordering::SeqCst), "a Stop outlived its cue");
}
