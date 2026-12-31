//! What hosts a crew's engine ([`neue_ai::crews::hosted`]): real threads and a clock moved by hand or let run. The engine's own
//! rules are `crew-engine`'s and `CrewEngineTest`'s; here it is asked whether they are kept with everything under way at once.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::crews::hosted::{Crew, Ring, Stopped, Task, Works};
use neue_ai::traces::Clock;
use neue_core::ai::chat::Usage;
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::claim_board::{Claim, ClaimBoard};
use neue_core::ai::crew::crew_budget::CrewBudget;
use neue_core::ai::crew::crew_engine::{Made, Outcome, Seams, Spawn, Spawned};
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::run_profile::{self, RunBudget};
use neue_net::live::Stop;

/// The time, which only a test moves.
#[derive(Default)]
struct Hand(AtomicI64);

impl Clock for Hand {
    fn today(&self) -> String {
        "2099-01-01".to_string()
    }
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

type Job = Box<dyn Fn(&Task) -> Outcome + Send + Sync>;

struct Room {
    job: Job,
    says_yes: AtomicBool,
    asked: AtomicUsize,
    /// The person is slow to answer.
    slow: AtomicBool,
    taken_back: AtomicBool,
    log: Mutex<Vec<CrewEntry>>,
}

impl Room {
    fn new(job: impl Fn(&Task) -> Outcome + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            job: Box::new(job),
            says_yes: AtomicBool::new(true),
            asked: AtomicUsize::new(0),
            slow: AtomicBool::new(false),
            taken_back: AtomicBool::new(false),
            log: Mutex::default(),
        })
    }

    fn log(&self) -> Vec<CrewEntry> {
        self.log.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Works for Room {
    fn work(&self, task: &Task) -> Result<Outcome, String> {
        Ok((self.job)(task))
    }

    fn ask(&self, _question: &str, stop: &Stop) -> bool {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.slow.load(Ordering::SeqCst) {
            self.taken_back.store(stop.wait(Duration::from_secs(20)), Ordering::SeqCst);
        }
        self.says_yes.load(Ordering::SeqCst)
    }

    fn written(&self, entries: Vec<CrewEntry>) {
        self.log.lock().unwrap_or_else(PoisonError::into_inner).extend(entries);
    }
}

fn reports(words: &str) -> Outcome {
    Outcome { report: words.to_string(), ..Outcome::default() }
}

fn quiet() -> Ring {
    Arc::new(|| {})
}

fn crew(made: Made, room: &Arc<Room>, clock: &Arc<Hand>) -> Crew {
    Crew::new(made, room.clone(), clock.clone(), quiet()).expect("a crew")
}

fn start(crew: &Crew, lane: &str, claims: Vec<Claim>) -> Spawned {
    let scout = agent_role::scout();
    crew.spawn(
        Spawn {
            parent: crew_log::ROOT,
            parent_role: None,
            role: Some(&scout),
            brief: "Look",
            steps: None,
            lane,
            model: "m",
            claims,
            wait_claims: true,
        },
        None,
    )
}

fn begun(crew: &Crew, lane: &str) -> String {
    start(crew, lane, Vec::new()).task.expect("a task")
}

/// Time as the tasks here have it: counted by a thread that sleeps and wakes as they do, a hundredth of a second at a time. While
/// the machine runs none of them, stopped or at other work, it does not go on either; a task that is late by itself is late by it.
struct Awake {
    slept: Arc<AtomicUsize>,
    over: Arc<AtomicBool>,
}

impl Awake {
    fn begin() -> Self {
        let (slept, over) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
        let (counts, ends) = (slept.clone(), over.clone());
        thread::spawn(move || {
            while !ends.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(10));
                counts.fetch_add(1, Ordering::SeqCst);
            }
        });
        Self { slept, over }
    }

    fn passed(&self) -> Duration {
        Duration::from_millis(10 * self.slept.load(Ordering::SeqCst) as u64)
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
    }
}

/// Until it is so, or the test fails.
fn until(what: &str, is: impl Fn() -> bool) {
    let began = Instant::now();
    while !is() {
        assert!(began.elapsed() < Duration::from_mins(2), "never: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

fn state(crew: &Crew, task: &str) -> TaskState {
    crew.snapshot().task(task).expect("the task").state
}

/// As many at once as the lane allows and no more, and each one's report with whoever waits.
#[test]
fn tasks_work_at_once_and_their_reports_join() {
    let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (n, m) = (now.clone(), most.clone());
    let room = Room::new(move |task| {
        m.fetch_max(n.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(60));
        n.fetch_sub(1, Ordering::SeqCst);
        reports(&format!("From {}", task.work.task))
    });
    let clock = Arc::new(Hand::default());
    let crew = crew(Made::new("c"), &room, &clock);
    let ids: Vec<String> = (0..10).map(|_| begun(&crew, "api")).collect();
    let views = crew.wait(&ids, true, 60_000, Some(crew_log::ROOT), &Stop::new()).expect("over");
    assert_eq!(views.len(), 10);
    for (view, id) in views.iter().zip(&ids) {
        assert_eq!((view.state, view.report.as_str()), (TaskState::Done, format!("From {id}").as_str()));
    }
    assert_eq!(most.load(Ordering::SeqCst), 4);
    // Its log reached whoever keeps it whole, once and in its order.
    assert_eq!(room.log(), crew.entries());
}

/// The person's Stop: every task ends within a second whatever it waits for, and nothing of it is left at work.
#[test]
fn a_stop_ends_every_task_within_a_second_and_leaves_none() {
    let left = Arc::new(AtomicUsize::new(0));
    let l = left.clone();
    let room = Room::new(move |task| {
        l.fetch_add(1, Ordering::SeqCst);
        let how = task.work.task.as_str();
        match how {
            // In a tool that waits, in a wait for another, and asleep on its own stop.
            "t1" => drop(task.tool(|| task.stop.wait(Duration::from_mins(1)))),
            "t2" => assert_eq!(task.wait(&["t1".to_string()], true, 600_000), Err(Stopped)),
            _ => drop(task.stop.wait(Duration::from_mins(1))),
        }
        let went = task.goes_on();
        l.fetch_sub(1, Ordering::SeqCst);
        if went.is_ok() { reports("too soon") } else { reports("unheard") }
    });
    let clock = Arc::new(Hand::default());
    let crew = crew(Made::new("c"), &room, &clock);
    let ids: Vec<String> = (0..7).map(|_| begun(&crew, "api")).collect();
    until("four at work", || left.load(Ordering::SeqCst) == 4);
    let began = Awake::begin();
    assert_eq!(crew.cancel_all(), 7);
    crew.wait(&ids, true, 60_000, None, &Stop::new()).expect("over");
    assert!(began.passed() < Duration::from_secs(1), "{:?}", began.passed());
    until("nobody left", || left.load(Ordering::SeqCst) == 0);
    for id in &ids {
        assert_eq!(state(&crew, id), TaskState::Cancelled, "{id}");
    }
    assert!(crew.entries().iter().all(|e| e.kind != crew_log::REPORT), "what a stopped task still said is nobody's");
}

/// The stop comes before a task asks for another's end: that one ended by the same stop, and is no answer to a task that is over.
#[test]
fn a_task_stopped_before_it_waits_is_told_of_its_stop_and_not_of_the_others_end() {
    let (tell, told) = mpsc::channel();
    let tell = Mutex::new(tell);
    let room = Room::new(move |task| {
        let _ = task.stop.wait(Duration::from_mins(1));
        if task.work.task == "t2" {
            let heard = task.wait(&["t1".to_string()], true, 600_000);
            tell.lock().expect("no one else").send(heard).expect("heard");
        }
        reports("")
    });
    let clock = Arc::new(Hand::default());
    let crew = crew(Made::new("c"), &room, &clock);
    begun(&crew, "api");
    begun(&crew, "api");
    assert_eq!(crew.cancel_all(), 2);
    assert_eq!(told.recv_timeout(Duration::from_secs(5)).expect("told"), Err(Stopped));
}

/// Whoever waits hears its own stop, and the wait is given up.
#[test]
fn a_stopped_conversation_waits_no_longer() {
    let room = Room::new(|task| {
        let _ = task.stop.wait(Duration::from_mins(1));
        reports("")
    });
    let clock = Arc::new(Hand::default());
    let crew = crew(Made::new("c"), &room, &clock);
    let id = begun(&crew, "api");
    let stop = Stop::new();
    let (tell, told) = mpsc::channel();
    let (c, s) = (crew.clone(), stop.clone());
    thread::spawn(move || tell.send(c.wait(&[id], true, 600_000, Some(crew_log::ROOT), &s)));
    assert!(told.recv_timeout(Duration::from_millis(80)).is_err());
    let began = Awake::begin();
    stop.stop();
    assert_eq!(told.recv_timeout(Duration::from_secs(5)).expect("told"), Err(Stopped));
    assert!(began.passed() < Duration::from_secs(1));
    crew.cancel_all();
}

/// One that breaks down in the app itself is a failure, and nobody else's.
#[test]
fn a_task_that_breaks_down_ends_as_failed_and_alone() {
    let room = Room::new(|task| {
        assert!(task.work.task != "t1", "made up");
        thread::sleep(Duration::from_millis(50));
        reports("Fine")
    });
    let clock = Arc::new(Hand::default());
    let crew = crew(Made::new("c"), &room, &clock);
    let ids = [begun(&crew, "api"), begun(&crew, "api")];
    let views = crew.wait(&ids, true, 60_000, Some(crew_log::ROOT), &Stop::new()).expect("over");
    assert_eq!((views[0].state, views[1].state), (TaskState::Failed, TaskState::Done));
    let why = views[0].why.clone();
    assert!(why.contains("broke off in the app itself"), "{why}");
}

fn dollars(cost: f64) -> Usage {
    Usage { cost_usd: Some(cost), ..Usage::default() }
}

fn budget(budget: RunBudget) -> CrewBudget {
    CrewBudget::new(budget, 0)
}

fn a_dollar() -> CrewBudget {
    budget(RunBudget { kind: run_profile::DOLLARS.to_string(), dollars: 1.0, ..RunBudget::default() })
}

/// Most of the budget gone, everyone waits while the person is asked once; a no is the end of it.
#[test]
fn the_person_is_asked_once_while_all_wait_and_a_no_stops_it() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let h = heard.clone();
    let room = Room::new(move |task| {
        let _ = task.spent(&dollars(0.3), "m");
        let said = task.tool(|| "ran").map_err(|t| t.message.unwrap_or_default());
        h.lock().expect("held").push(said.clone());
        reports("Done")
    });
    room.says_yes.store(false, Ordering::SeqCst);
    let clock = Arc::new(Hand::default());
    let made = Made { budget: Some(a_dollar()), ..Made::new("c") };
    let crew = crew(made, &room, &clock);
    let ids: Vec<String> = (0..3).map(|_| begun(&crew, "api")).collect();
    let _ = crew.wait(&ids, true, 60_000, Some(crew_log::ROOT), &Stop::new()).expect("over");
    assert_eq!(room.asked.load(Ordering::SeqCst), 1);
    assert!(crew.limited().is_some());
    let heard = heard.lock().expect("held");
    assert!(heard.iter().any(Result::is_err), "no tool runs once it is spent: {heard:?}");
}

/// The crew stopped while the person is asked: the question is taken back, and nobody waits for its answer.
#[test]
fn a_question_is_taken_back_when_the_crew_is_stopped() {
    let room = Room::new(|task| {
        if task.spent(&dollars(0.9), "m").is_err() {
            return reports("");
        }
        reports("Done")
    });
    room.slow.store(true, Ordering::SeqCst);
    let clock = Arc::new(Hand::default());
    let made = Made { budget: Some(a_dollar()), ..Made::new("c") };
    let crew = crew(made, &room, &clock);
    let id = begun(&crew, "api");
    until("asked", || room.asked.load(Ordering::SeqCst) == 1);
    let began = Awake::begin();
    assert_eq!(crew.cancel_all(), 1);
    crew.wait(std::slice::from_ref(&id), true, 60_000, None, &Stop::new()).expect("over");
    until("taken back", || room.taken_back.load(Ordering::SeqCst));
    assert!(began.passed() < Duration::from_secs(1), "{:?}", began.passed());
    assert_eq!(state(&crew, &id), TaskState::Cancelled);
}

/// Answered in the moment it is called off: the answer is paid for, and in the log, once and whole. Of a crew that was closed nothing
/// is written any more.
#[test]
fn an_answer_that_came_as_its_task_was_called_off_is_counted_once() {
    for closed in [false, true] {
        let done = Arc::new(AtomicBool::new(false));
        let over = done.clone();
        let room = Room::new(move |task| {
            assert!(task.stop.wait(Duration::from_mins(1)));
            assert_eq!(task.spent(&dollars(0.3), "m"), Err(Stopped));
            over.store(true, Ordering::SeqCst);
            reports("too late")
        });
        let crew = crew(Made::new("c"), &room, &Arc::new(Hand::default()));
        let _ = begun(&crew, "api");
        until("at work", || crew.snapshot().active().any(|t| t.state == TaskState::Running));
        if closed {
            crew.close();
        }
        assert_eq!(crew.cancel_all(), 1);
        until("told", || done.load(Ordering::SeqCst));
        let log = crew.entries();
        let spent: Vec<_> = log.iter().filter(|e| e.kind == crew_log::SPENT).collect();
        assert_eq!(spent.len(), usize::from(!closed), "{log:?}");
        assert!(spent.iter().all(|e| e.cost_usd == Some(0.3) && e.text.is_empty()));
    }
}

/// A budget that cannot be measured is one that is spent.
#[test]
fn a_budget_nobody_can_measure_stops_it() {
    let room = Room::new(|task| {
        let _ = task.spent(&Usage { output: 1, ..Usage::default() }, "m");
        match task.tool(|| ()) {
            Ok(()) => reports("ran"),
            Err(why) => reports(&why.message.unwrap_or_default()),
        }
    });
    let clock = Arc::new(Hand::default());
    let made = Made {
        budget: Some(budget(RunBudget {
            kind: run_profile::PLAN.to_string(),
            plan_percent: 5,
            ..RunBudget::default()
        })),
        ..Made::new("c")
    };
    let crew = crew(made, &room, &clock);
    let id = begun(&crew, "api");
    let views = crew.wait(&[id], true, 60_000, Some(crew_log::ROOT), &Stop::new()).expect("over");
    assert_ne!(views[0].report, "ran", "{views:?}");
    assert!(crew.limited().is_some());
}

/// Two crews and one board: the second's task begins once the first lets go, and is told of it.
#[test]
fn a_claim_is_handed_from_one_crew_to_another() {
    let board = Arc::new(Mutex::new(ClaimBoard::new(Box::new(|_| true), Box::new(|_| ()))));
    let crews: Arc<Mutex<Vec<Crew>>> = Arc::default();
    let c = crews.clone();
    let ring: Ring = Arc::new(move || {
        let all: Vec<Crew> = c.lock().unwrap_or_else(PoisonError::into_inner).clone();
        for crew in all {
            crew.poke();
        }
    });
    let (at_work, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (a, m) = (at_work.clone(), most.clone());
    let room = Room::new(move |_| {
        m.fetch_max(a.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(40));
        a.fetch_sub(1, Ordering::SeqCst);
        reports("Written")
    });
    let clock = Arc::new(Hand::default());
    for id in ["one", "two"] {
        let made = Made { board: Some(board.clone()), ..Made::new(id) };
        let crew = Crew::new(made, room.clone(), clock.clone(), ring.clone()).expect("a crew");
        crews.lock().expect("held").push(crew);
    }
    let both = crews.lock().expect("held").clone();
    let claim = || vec![Claim::new("deck:made-up", true)];
    let mut ids = [Vec::new(), Vec::new()];
    for _ in 0..3 {
        for (crew, ids) in both.iter().zip(&mut ids) {
            ids.push(start(crew, "api", claim()).task.expect("a task"));
        }
    }
    for (crew, ids) in both.iter().zip(&ids) {
        for view in crew.wait(ids, true, 600_000, Some(crew_log::ROOT), &Stop::new()).expect("over") {
            assert_eq!(view.state, TaskState::Done, "{view:?}");
        }
    }
    assert_eq!(most.load(Ordering::SeqCst), 1, "never two at one thing");
    assert!(board.lock().expect("held").holders().is_empty());
}

struct Real(Instant);

impl Clock for Real {
    fn today(&self) -> String {
        "2099-01-01".to_string()
    }
    fn now(&self) -> i64 {
        i64::try_from(self.0.elapsed().as_millis()).expect("a time")
    }
}

/// One that says nothing for too long is ended by the watchdog, though it holds its thread; one in a tool is not.
#[test]
fn one_that_says_nothing_is_ended_and_one_in_a_tool_is_not() {
    let room = Room::new(|task| {
        if task.work.task == "t1" {
            let _ = task.stop.wait(Duration::from_mins(1));
            return reports("");
        }
        let ran = task.tool(|| thread::sleep(Duration::from_secs(4)));
        reports(if ran.is_ok() { "Ran" } else { "not" })
    });
    let mut made = Made::new("c");
    made.bounds.stall_ms = 2_000;
    made.seams = Seams { at_once: Box::new(|_| 4), plan_now: Box::new(|| None) };
    let crew = Crew::new(made, room.clone(), Arc::new(Real(Instant::now())), quiet()).expect("a crew");
    let ids = [begun(&crew, "api"), begun(&crew, "api")];
    let views = crew.wait(&ids, true, 60_000, Some(crew_log::ROOT), &Stop::new()).expect("over");
    assert_eq!((views[0].state, views[1].state), (TaskState::Failed, TaskState::Done), "{views:?}");
    assert_eq!(views[1].report, "Ran");
    crew.root_done(None);
}

/// A wait has an end of its own, and a crew with nothing under way wakes for nothing.
#[test]
fn a_wait_is_over_in_its_time_and_an_idle_crew_sleeps() {
    struct Counted(Instant, AtomicUsize);
    impl Clock for Counted {
        fn today(&self) -> String {
            "2099-01-01".to_string()
        }
        fn now(&self) -> i64 {
            self.1.fetch_add(1, Ordering::SeqCst);
            i64::try_from(self.0.elapsed().as_millis()).expect("a time")
        }
    }
    let clock = Arc::new(Counted(Instant::now(), AtomicUsize::new(0)));
    let room = Room::new(|task| {
        let _ = task.stop.wait(Duration::from_mins(1));
        reports("")
    });
    let crew = Crew::new(Made::new("c"), room.clone(), clock.clone(), quiet()).expect("a crew");
    let id = begun(&crew, "api");
    // By the crew's own clock, which says whole milliseconds: 200 of them may be a little less than 200 by a finer one.
    let (began, awake) = (clock.now(), Awake::begin());
    let views = crew.wait(std::slice::from_ref(&id), true, 200, Some(crew_log::ROOT), &Stop::new()).expect("over");
    assert_eq!(views[0].state, TaskState::Running);
    let waited = clock.now() - began;
    assert!(waited >= 200, "{waited} ms");
    assert!(awake.passed().as_millis() < 1500, "{:?}", awake.passed());
    crew.cancel_all();
    crew.wait(&[id], true, 60_000, None, &Stop::new()).expect("over");
    crew.root_done(None);
    thread::sleep(Duration::from_millis(100));
    let looks = clock.1.load(Ordering::SeqCst);
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(clock.1.load(Ordering::SeqCst), looks, "it looked at the clock with nothing to do");
}

/// A laptop asleep for a night in the middle of a swarm (B1224): the night is not work, nobody is asked, and nothing has stalled or
/// been waited for too long.
#[test]
fn a_night_the_computer_slept_through_is_no_work() {
    let done = Stop::new();
    let ends = done.clone();
    let room = Room::new(move |_| {
        let _ = ends.wait(Duration::from_secs(20));
        reports("Three lanterns.")
    });
    let clock = Arc::new(Hand::default());
    let minutes = RunBudget { kind: run_profile::CLOCK.to_string(), minutes: 30, ..RunBudget::default() };
    let crew = crew(Made { budget: Some(budget(minutes)), ..Made::new("c") }, &room, &clock);
    let id = begun(&crew, "api");
    let (waits, of) = (crew.clone(), id.clone());
    let waiting =
        thread::spawn(move || waits.wait(&[of], true, 20 * 60_000, Some(crew_log::ROOT), &Stop::new()).expect("over"));
    let since = Instant::now();
    while !room.log().iter().any(|e| e.kind == crew_log::ROOT_WAITING) && since.elapsed() < Duration::from_secs(20) {
        thread::sleep(Duration::from_millis(5));
    }
    for pass in [20_000, 8 * 3_600_000, 20_000, -3_600_000, 20_000] {
        clock.0.fetch_add(pass, Ordering::SeqCst);
        crew.poke();
    }
    assert_eq!((crew.limited(), room.asked.load(Ordering::SeqCst)), (None, 0));
    let used = crew.shown_used().expect("a share");
    assert!((0.0..0.1).contains(&used), "{used}");
    assert!(!waiting.is_finished(), "waited for as long as before");
    done.stop();
    assert_eq!(waiting.join().expect("whole")[0].report, "Three lanterns.");
}
