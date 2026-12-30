//! What a call to a model that was cut off cost counts against its crew's budget (LATER 39): an agent called off, a root stopped,
//! the app ended under both. Once, and in words that say it is reckoned. Nobody is asked anything.

mod crew_room;
mod scripted;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use crew_room::{Room, answered, answers, call, connection, held, round, until, used};
use neue_ai::crews::cut_calls::{AT_LEAST, RECKONED, is_cut};
use neue_ai::talk::{Begin, Desk, Inbox, Talk, Talker, Told, Work};
use neue_ai::talks::Talks;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::{BackendEvent, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{AiSession, ChatTurn, Role, ToolResult, Usage};
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_log::{self, CrewEntry, ROOT};
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_tiers::ASK;
use neue_net::live::Stop;
use scripted::{Model, Round, Tools};

/// A model the price table has: $2 a million read, $2.50 written into the cache, $0.20 out of it, $10 answered.
const LISTED: &str = "claude-sonnet-5";

fn room() -> Room {
    let room = Room::new();
    held(&room.desk.prefs).connections[0].model = LISTED.to_string();
    room
}

fn dollars(of: f64) -> RunProfile {
    RunProfile { budget: RunBudget::of_dollars(of), ..run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None) }
}

fn spent(room: &Room, from: &str) -> Vec<CrewEntry> {
    let log = room.crews.of("s").entries();
    log.into_iter().filter(|e| e.kind == crew_log::SPENT && e.from == from).collect()
}

fn near(cost: Option<f64>, is: f64) -> bool {
    cost.is_some_and(|cost| (cost - is).abs() < 1e-9)
}

/// Asks for a card, then thinks until it is stopped.
fn second_hangs(
    first: Usage,
) -> impl Fn(&neue_core::stored::generated::AiConnection, &TurnRequest, &Stop) -> Vec<BackendEvent> {
    move |_, request, stop| {
        if answered(request).is_empty() {
            return vec![round(vec![call("a", "search_cards", &[("query", "newt")])], first.clone())];
        }
        assert!(stop.wait(Duration::from_mins(1)), "nobody stopped it");
        vec![answers("too late")]
    }
}

fn spawn(room: &Room) {
    let began = room.tool("s", "agent_spawn", r#"{"role":"scout","brief":"look"}"#);
    assert!(!began.is_error, "{}", began.content);
}

/// Called off in the middle of its `calls`th call.
fn called_off(room: &Room, calls: usize) -> Vec<CrewEntry> {
    let asked = Arc::new(AtomicBool::new(false));
    let (inner, seen) = (held(&room.desk.mind).clone(), asked.clone());
    room.mind(move |on, request, stop| {
        seen.store(answered(request).len() + 1 == calls, Ordering::SeqCst);
        inner(on, request, stop)
    });
    spawn(room);
    until("asked", || asked.load(Ordering::SeqCst));
    room.crews.cancel("s", "t1");
    until("ended", || !room.crews.working("s") && spent(room, "t1").len() >= calls);
    room.crews.settle();
    spent(room, "t1")
}

/// Its cache is warm: what the call before it cost again, and what came since read anew.
#[test]
fn an_agent_called_off_in_the_middle_of_a_call_has_it_counted() {
    let room = room();
    let first = Usage { cache_read: 100_000, cache_write: 2_000, ..used(1_000, 500, None) };
    room.mind(second_hangs(first));
    let log = called_off(&room, 2);
    let [whole, cut] = &log[..] else { panic!("{log:?}") };
    assert!(whole.text.is_empty() && !is_cut(whole));
    assert_eq!(cut.text, RECKONED);
    assert!(is_cut(cut));
    assert!((1_001..1_500).contains(&cut.input), "what came since: {}", cut.input);
    assert_eq!((cut.output, cut.cache_read, cut.cache_write), (500, 100_000, 2_000));
    assert!(cut.cost_usd > whole.cost_usd, "{cut:?}");
    let shown = room.crews.of("s").snapshot();
    assert_eq!((shown.tasks[0].state, shown.spent.input), (TaskState::Cancelled, whole.input + cut.input));
    assert_eq!(spent(&room, ROOT), []);
    let says = room.crews.cut_off("s");
    assert_eq!(says.as_deref(), Some("1 call was cut off: counted at the most it can have cost."));
}

/// The provider kept what it had read for five minutes and no longer.
#[test]
fn one_that_began_after_the_cache_was_cold_is_put_into_it_again() {
    let room = room();
    let first = Usage { cache_read: 100_000, cache_write: 2_000, ..used(1_000, 500, None) };
    *held(&room.time.0) = Some(1_000_000);
    let time = room.time.clone();
    room.hand(move |call, _| {
        *held(&time.0) = Some(1_000_000 + 5 * 60_000 + 1);
        Ok(ToolResult::new(&call.id, &call.name, "Found it."))
    });
    room.mind(second_hangs(first));
    let log = called_off(&room, 2);
    let cut = log.last().expect("counted");
    assert!((103_001..103_500).contains(&cut.cache_write), "{cut:?}");
    assert_eq!((cut.input, cut.cache_read, cut.output), (0, 0, 500));
}

/// Nothing went before it: all it was sent, at the price of putting it into the cache.
#[test]
fn a_first_call_that_was_cut_off_is_counted_by_what_it_was_sent() {
    let room = room();
    room.mind(|_, _, stop| {
        assert!(stop.wait(Duration::from_mins(1)));
        vec![answers("too late")]
    });
    let log = called_off(&room, 1);
    let [cut] = &log[..] else { panic!("{log:?}") };
    assert_eq!((cut.text.as_str(), cut.input), (RECKONED, 0));
    assert!(cut.cache_write > 500, "its instructions and its tools: {cut:?}");
    let of = f64::from(u32::try_from(cut.cache_write).expect("few"));
    assert!(near(cut.cost_usd, of * 2.5 / 1e6), "{cut:?}");
}

/// What no model was asked costs nothing: a refusal, and a stop while a tool runs.
#[test]
fn a_call_that_was_refused_and_a_tool_that_was_stopped_count_nothing() {
    let refused = room();
    refused.mind(|_, _, _| vec![BackendEvent::Failed { message: "No.".into(), auth: true, retryable: false }]);
    spawn(&refused);
    until("ended", || !refused.crews.working("s"));
    assert_eq!((spent(&refused, "t1"), refused.crews.cut_off("s")), (Vec::new(), None));

    // One that was begun on and broke off is another thing: counted, though nobody stopped it.
    let broke = room();
    broke.mind(|_, _, _| {
        let failed = BackendEvent::Failed { message: "It broke off.".into(), auth: false, retryable: false };
        vec![BackendEvent::TextDelta("word".into()), BackendEvent::Lost { usage: None, whole: false }, failed]
    });
    spawn(&broke);
    until("ended", || !broke.crews.working("s"));
    let log = spent(&broke, "t1");
    assert!(log.len() == 1 && is_cut(&log[0]), "{log:?}");

    let stopped = room();
    stopped.mind(second_hangs(used(1_000, 500, None)));
    let inside = Arc::new(AtomicBool::new(false));
    let seen = inside.clone();
    stopped.hand(move |call, by| {
        seen.store(true, Ordering::SeqCst);
        let _ = by.stop.wait(Duration::from_mins(1));
        Ok(ToolResult::new(&call.id, &call.name, "too late"))
    });
    spawn(&stopped);
    until("in its tool", || inside.load(Ordering::SeqCst));
    stopped.crews.cancel("s", "t1");
    until("ended", || !stopped.crews.working("s"));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(spent(&stopped, "t1").len(), 1);
}

/// Two calls at 60 cents pass a dollar though nobody heard the second out: the crew begins no more.
#[test]
fn a_call_that_was_cut_off_can_spend_the_budget() {
    let room = room();
    room.crews.begin("s", &dollars(1.0)).expect("begun");
    room.mind(second_hangs(used(300_000, 10, None)));
    let log = called_off(&room, 2);
    assert_eq!(log.len(), 2);
    // As the host does before each tool of the root's, the one that starts another among them.
    let refused = room.crews.before_root_tool("s", &Stop::new()).expect("heard");
    assert!(refused.as_ref().is_some_and(|why| why.contains("budget of $1 is spent")), "{refused:?}");
}

/// A plan's app tells its cost at its end. Without one a budget in dollars could no longer be read, and one agent called off would end
/// the crew.
#[test]
fn a_plans_app_that_was_cut_off_leaves_a_budget_in_dollars_readable() {
    for (model, priced) in [(LISTED, true), ("made-up", false)] {
        let room = room();
        {
            let mut prefs = held(&room.desk.prefs);
            prefs.connections[0] =
                neue_core::stored::generated::AiConnection { model: model.into(), ..connection("own-loop") };
            prefs.active = Some("own-loop".into());
        }
        room.crews.begin("s", &dollars(1.0)).expect("begun");
        room.mind(|_, _, stop| {
            assert!(stop.wait(Duration::from_mins(1)));
            vec![answers("too late")]
        });
        let log = called_off(&room, 1);
        assert_eq!(log[0].text, AT_LEAST);
        let says = room.crews.cut_off("s");
        assert_eq!(says.as_deref(), Some("1 run was cut off: counted at the least it can have cost."));
        assert_eq!(log[0].cost_usd.map(|cost| cost > 0.0), Some(priced), "{log:?}");
        spawn(&room);
        assert_eq!(room.crews.of("s").snapshot().limit, None);
        room.crews.stop("s");
    }
}

/// Its conversation deleted, or everything forgotten, while an agent waits for its answer: nothing of it comes back.
#[test]
fn a_crew_that_is_gone_has_nothing_written() {
    for everything in [false, true] {
        let room = room();
        let (told, asked) = mpsc::channel();
        let told = Mutex::new(told);
        let (left, let_go) = mpsc::channel();
        let left = Mutex::new(left);
        room.mind(move |_, _, stop| {
            held(&told).send(()).expect("told");
            assert!(stop.wait(Duration::from_mins(1)));
            held(&left).send(()).expect("told");
            vec![answers("too late")]
        });
        spawn(&room);
        asked.recv_timeout(Duration::from_secs(20)).expect("asked");
        if everything {
            room.crews.forget();
        } else {
            room.crews.delete("s").expect("deleted");
        }
        let_go.recv_timeout(Duration::from_secs(20)).expect("let go");
        std::thread::sleep(Duration::from_millis(200));
        room.crews.settle();
        let logs = room.root.list("ai/crews/s").unwrap_or_default();
        for log in logs.iter().filter(|name| name.starts_with("log-")) {
            let log = crew_log::read(&room.read(&format!("s/{log}")).expect("a log"));
            assert!(log.iter().all(|e| e.kind != crew_log::SPENT), "{log:?}");
        }
    }
}

/// Every place the app can end in, by the two files it leaves: a call the log has is counted once, one it has not is owed, whatever
/// order they reached the disk in. Ended again in the middle of taking it up, still once.
#[test]
fn the_app_may_end_at_any_line_and_no_call_is_counted_twice_or_missed() {
    let (log, turns) = whole_run();
    let lines: Vec<&str> = log.lines().collect();
    let read = crew_log::read(&log);
    let ended = read.iter().position(|e| e.kind == crew_log::ENDED).expect("ended");
    let started = read.iter().position(|e| e.kind == crew_log::STARTED).expect("started");
    for cut in started + 1..=ended {
        let calls = read[..cut].iter().filter(|e| e.kind == crew_log::SPENT).count();
        // Its brief, then an answer and what its tool said for each call. The log has a call before the transcript has its answer.
        let before =
            if calls == 0 { vec![(1, 1)] } else { vec![(2 * calls - 1, 0), (2 * calls, 0), (2 * calls + 1, 1)] };
        for (kept, owed) in before.into_iter().filter(|(kept, _)| *kept <= turns.len()) {
            let at = format!("after {cut} lines and {kept} turns");
            let mut room = room();
            put(&room, &lines[..cut].join("\n"), &turns[..kept]);
            room.again();
            let now = spent(&room, "t1");
            assert_eq!(now.len(), calls + owed, "{at}: {now:?}");
            assert_eq!(now.iter().filter(|e| is_cut(e)).count(), owed, "{at}");
            if owed == 1 && calls > 0 {
                assert!((1_001..1_100).contains(&now[calls].input), "the call before it, and what came since: {now:?}");
            }
            assert_eq!(room.crews.of("s").snapshot().tasks[0].state, TaskState::Stopped, "{at}");
            room.crews.settle();
            let after = room.read("s/log-1000000.jsonl").expect("a log");
            let entries = crew_log::read(&after);
            let mark = entries.iter().position(|e| e.kind == crew_log::ENDED).expect("marked");
            assert!(entries[..mark].iter().filter(|e| e.kind == crew_log::SPENT).count() == calls + owed, "before it");
            // Ended between the call and the mark, and once more after it.
            for left in [mark, mark + 1] {
                let kept_lines: Vec<&str> = after.lines().take(left).collect();
                room.put("s/log-1000000.jsonl", &(kept_lines.join("\n") + "\n"));
                room.again();
                assert_eq!(spent(&room, "t1").len(), calls + owed, "{at}, then after {left}");
            }
        }
    }
}

/// An agent's whole run of three calls, each a minute of its own: its log and its transcript.
fn whole_run() -> (String, Vec<ChatTurn>) {
    let room = room();
    *held(&room.time.0) = Some(1_000_000);
    let time = room.time.clone();
    let passes = move || *held(&time.0) = Some(time.now() + 1_000);
    let later = passes.clone();
    room.mind(move |_, request, _| {
        passes();
        vec![match answered(request).len() {
            2 => answers("Report"),
            n => round(vec![call(&n.to_string(), "search_cards", &[("query", &n.to_string())])], used(1_000, 50, None)),
        }]
    });
    room.hand(move |call, _| {
        later();
        Ok(ToolResult::new(&call.id, &call.name, "Found it."))
    });
    spawn(&room);
    until("ended", || !room.crews.working("s"));
    room.crews.settle();
    let turns = room.read("s/t1/session.json").expect("kept");
    let turns = neue_core::kotlinx::decode(&turns, &neue_core::kotlinx::Config::DEFAULT).expect("a transcript");
    (room.read("s/log-1000000.jsonl").expect("a log"), turns)
}

fn put(room: &Room, log: &str, turns: &[ChatTurn]) {
    room.put("s/log-1000000.jsonl", &format!("{log}\n"));
    let turns = neue_core::kotlinx::encode(&turns.to_vec(), &neue_core::kotlinx::Config::DEFAULT).expect("written");
    room.put("s/t1/session.json", &turns);
}

/// Past its cap a transcript says nothing of where its agent stood: the log alone is gone by, and still once.
#[test]
fn an_agent_whose_transcript_was_full_is_gone_by_its_log() {
    let (log, turns) = whole_run();
    let lines: Vec<&str> = log.lines().collect();
    let first = crew_log::read(&log).iter().position(|e| e.kind == crew_log::SPENT).expect("a call");
    let full = CrewEntry { seq: 90, ..CrewEntry::new(1_002_000, "t1", crew_log::TRANSCRIPT_FULL) };
    let mut room = room();
    let left = format!("{}\n{}", lines[..=first].join("\n"), crew_log::line(&full).expect("a line"));
    put(&room, &left, &turns[..2]);
    room.again();
    let now = spent(&room, "t1");
    assert_eq!((now.len(), is_cut(&now[1])), (2, true));
    // Nobody knows when it began: it is not taken for warm.
    assert_eq!((now[1].input, now[1].cache_write), (0, 1_000));
    room.crews.settle();
    let after = room.read("s/log-1000000.jsonl").expect("a log");
    let marked = after.lines().count() - 1;
    room.put("s/log-1000000.jsonl", &(after.lines().take(marked).collect::<Vec<_>>().join("\n") + "\n"));
    room.again();
    assert_eq!(spent(&room, "t1").len(), 2, "ended again before the mark");
}

struct Nothing;

impl Desk for Nothing {
    fn standing(&self, _: &AiSession) -> String {
        String::new()
    }
}

impl Inbox for Nothing {
    fn take(&self) -> Vec<Queued> {
        Vec::new()
    }
}

/// The conversation's own run, the root of its crew.
fn root(room: &Room, answers: Round) -> (Talk, mpsc::Receiver<()>) {
    let stop = Stop::new();
    let model = Model { rounds: vec![answers].into(), asked: Arc::default(), stop: stop.clone(), own_loop: false };
    let (woken, wakes) = mpsc::channel();
    let woken = Mutex::new(woken);
    let prefs = held(&room.desk.prefs).clone();
    let runner = Tools(Box::new(|call| Ok(ToolResult::new(&call.id, &call.name, "Done."))));
    let traces = Traces::new(room.root.clone(), room.time.clone());
    let talker = Talker::new(Talks::new(room.root.clone()), traces).with_crews((*room.crews).clone());
    *held(&room.desk.panel_shows) = Some(("s".into(), true));
    let session = AiSession { turns: vec![ChatTurn::user("Go", None, 1, Vec::new())], ..AiSession::new("s") };
    let begun = talker.begin(Begin {
        session,
        connection: prefs.connections[0].clone(),
        prefs,
        model: Box::new(model),
        stop,
        tools: ai_tools::all().to_vec(),
        runner: Box::new(runner),
        desk: Box::new(Nothing),
        inbox: Arc::new(Nothing),
        wake: Arc::new(move || {
            let _ = held(&woken).send(());
        }),
        strength: "strong".into(),
        rounds: None,
        work: Work::Answer,
        tells_claude: false,
    });
    (begun.expect("begun"), wakes)
}

/// The person's Stop in the middle of the root's second call: what was heard of it counts, and what it was sent.
#[test]
fn a_stop_in_the_middle_of_the_roots_call_has_it_counted() {
    let room = room();
    room.crews.begin("s", &dollars(5.0)).expect("begun");
    let (told, asked) = mpsc::channel();
    let mind: Round = Box::new(move |request, stop, emit| {
        if answered(request).is_empty() {
            return emit(round(vec![call("a", "calculate", &[("expression", "1+1")])], used(1_000, 50, None)));
        }
        emit(BackendEvent::TextDelta("word ".repeat(400)))?;
        told.send(()).expect("told");
        assert!(stop.wait(Duration::from_mins(1)));
        std::ops::ControlFlow::Break(())
    });
    let (talk, _wakes) = root(&room, mind);
    asked.recv_timeout(Duration::from_secs(20)).expect("asked");
    let _ = talk.stop();
    until("counted", || spent(&room, ROOT).len() == 2);
    let log = spent(&room, ROOT);
    assert_eq!(log[1].text, RECKONED);
    assert!(log[1].output > 400 && log[1].input > 1_000 && log[1].cost_usd > log[0].cost_usd, "{log:?}");
    while let Some(told) = talk.next() {
        drop::<Told>(told);
    }
}

/// The app ended under the root of a crew the person started: owed as an agent's is, and once.
#[test]
fn the_app_that_ends_under_a_root_has_its_call_counted_once() {
    let mut room = room();
    room.crews.begin("s", &dollars(5.0)).expect("begun");
    room.crews.root_busy("s");
    room.crews.settle();
    let on = held(&room.desk.prefs).connections[0].id.clone();
    let mut session = AiSession { connection: Some(on), ..AiSession::new("s") };
    session.turns.push(ChatTurn::user("Go", None, room.time.now(), Vec::new()));
    held(&room.desk.sessions).push(session.clone());
    room.again();
    held(&room.desk.sessions).push(session.clone());
    let log = spent(&room, ROOT);
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(is_cut(&log[0]) && log[0].cost_usd.is_some_and(|cost| cost > 0.0), "{log:?}");
    room.again();
    assert_eq!(spent(&room, ROOT).len(), 1);
    // Answered: nothing is owed.
    let answered = self::room();
    let mut done = session;
    done.turns.push(ChatTurn::new(Role::Assistant, Vec::new(), 5));
    held(&answered.desk.sessions).push(done);
    answered.crews.begin("s", &dollars(5.0)).expect("begun");
    answered.crews.root_busy("s");
    let mut answered = answered;
    answered.again();
    assert_eq!(spent(&answered, ROOT), []);
}
