//! A conversation that runs, against a made-up model and made-up tools: `AiQueueTest`'s parts that need no panel, by name,
//! and what the brief holds in particular: a prompt never written again, a stop at once wherever it waits, no word of the
//! conversation in a trace. Nobody is asked anything here.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::talk::{Begin, Desk, Inbox, Problem, Talk, Talker, Told, Work, offered, pace, window};
use neue_ai::talks::Talks;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::{AgentEvent, BackendEvent, TurnRequest};
use neue_core::ai::chat::{self, AiSession, ChatTurn, Image, Part, Role, SESSION_JSON, StopReason, ToolResult, Usage};
use neue_core::ai::compaction;
use neue_core::ai::providers::prices;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::json::Object;
use neue_core::kotlinx;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;
use neue_profile::{DataRoot, Scratch};
use quick::quick;
use scripted::{Model, Round, Ticking, Tools, answer, call, calls, finished, gated, hangs, says, two, uncounted};

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;
mod scripted;

#[derive(Default)]
struct Queue(Mutex<VecDeque<Queued>>);

impl Queue {
    fn put(&self, words: &str) {
        self.0.lock().expect("a queue").push_back(Queued { text: words.to_string() });
    }

    fn left(&self) -> usize {
        self.0.lock().expect("a queue").len()
    }
}

impl Inbox for Queue {
    fn take(&self) -> Vec<Queued> {
        self.0.lock().expect("a queue").drain(..).collect()
    }
}

struct Guide(&'static str);

impl Desk for Guide {
    fn standing(&self, _: &AiSession) -> String {
        self.0.to_string()
    }
}

/// Everything a conversation is held in, and what it is begun with.
struct Room {
    _folder: Scratch,
    root: DataRoot,
    talker: Talker,
    queue: Arc<Queue>,
    asked: Arc<Mutex<Vec<TurnRequest>>>,
    connection: AiConnection,
    prefs: AiPrefs,
    tools: Vec<ToolSpec>,
    guide: &'static str,
    own_loop: bool,
}

impl Room {
    fn new() -> Self {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let traces = Traces::new(root.clone(), Arc::new(Ticking(Mutex::new(1000))));
        let connection = kotlinx::decode(r#"{"id":"c-1","provider":"anthropic","model":"scripted"}"#, &SESSION_JSON);
        let spec = ToolSpec::new("calculate", "Works it out.", Object::default(), ToolGroup::App);
        Self {
            talker: Talker::new(Talks::new(root.clone()), traces),
            root,
            _folder: folder,
            queue: Arc::default(),
            asked: Arc::default(),
            connection: connection.expect("a connection"),
            prefs: kotlinx::decode("{}", &SESSION_JSON).expect("settings"),
            tools: vec![spec],
            guide: "",
            own_loop: false,
        }
    }

    fn begin_with(&self, session: &AiSession, rounds: Vec<Round>, runner: Tools, work: Work) -> (Talk, Receiver<()>) {
        let stop = Stop::new();
        let model =
            Model { rounds: rounds.into(), asked: self.asked.clone(), stop: stop.clone(), own_loop: self.own_loop };
        let (woken, wakes) = channel();
        let woken = Mutex::new(woken);
        let begin = Begin {
            session: session.clone(),
            connection: self.connection.clone(),
            prefs: self.prefs.clone(),
            model: Box::new(model),
            stop,
            tools: self.tools.clone(),
            runner: Box::new(runner),
            desk: Box::new(Guide(self.guide)),
            inbox: self.queue.clone(),
            wake: Arc::new(move || {
                let _ = woken.lock().expect("a bell").send(());
            }),
            strength: "strong".to_string(),
            rounds: None,
            work,
            tells_claude: false,
        };
        (self.talker.begin(begin).expect("begun"), wakes)
    }

    fn begin(&self, session: &AiSession, rounds: Vec<Round>) -> (Talk, Receiver<()>) {
        self.begin_with(session, rounds, two(), Work::Answer)
    }

    /// A run to its end: all it told.
    fn all(&self, session: &AiSession, rounds: Vec<Round>) -> Vec<Told> {
        to_the_end(self.begin(session, rounds))
    }

    fn asked(&self) -> Vec<TurnRequest> {
        self.asked.lock().expect("asked").clone()
    }

    fn kept(&self, id: &str) -> AiSession {
        self.talker.talks().settle();
        Talks::new(self.root.clone()).stored(id).expect("on the disk")
    }
}

fn to_the_end((talk, wakes): (Talk, Receiver<()>)) -> Vec<Told> {
    let mut out = Vec::new();
    loop {
        while let Some(told) = talk.next() {
            let over = matches!(told, Told::Over { .. });
            out.push(told);
            if over {
                assert_eq!((talk.next(), talk.stop()), (None, None), "nothing after its end");
                return out;
            }
        }
        wakes.recv_timeout(Duration::from_secs(20)).expect("something told");
    }
}

/// Waits until `talk` has told what `is` looks for: all it told until then.
fn until((talk, wakes): (&Talk, &Receiver<()>), is: impl Fn(&Told) -> bool) -> Vec<Told> {
    let mut out = Vec::new();
    loop {
        while let Some(told) = talk.next() {
            let found = is(&told);
            out.push(told);
            if found {
                return out;
            }
        }
        wakes.recv_timeout(Duration::from_secs(20)).expect("something told");
    }
}

fn last(told: &[Told]) -> &AiSession {
    let mut sessions = told.iter().filter_map(|t| if let Told::Session(s) = t { Some(&**s) } else { None });
    sessions.next_back().expect("a conversation")
}

fn over(told: &[Told]) -> (Option<Problem>, bool) {
    let Some(Told::Over { problem, out_of_steps }) = told.last() else { panic!("{told:?}") };
    (problem.clone(), *out_of_steps)
}

fn asking(words: &str) -> AiSession {
    let mut session = AiSession::new("made-up-talk");
    session.system = "Made-up instructions.".to_string();
    session.turns.push(ChatTurn::user(words, None, 1, Vec::new()));
    session
}

fn queued_turn(session: &AiSession) -> usize {
    session.turns.iter().position(ChatTurn::has_queued).expect("a turn with what was queued")
}

/// `aMessageSentWhileItWorksIsQueuedAndReadWithTheNextResults`.
#[test]
fn a_message_sent_while_it_works_is_queued_and_read_with_the_next_results() {
    let room = Room::new();
    let (first, open) = gated(calls(&["c1"]));
    let run = room.begin(&asking("What is one and one?"), vec![first, answer("Two, and noted.")]);
    assert!(run.0.reads_queue());
    room.queue.put("Also, keep it short");
    open.send(()).expect("opened");
    let told = to_the_end(run);
    let asked = room.asked();
    assert_eq!(asked.len(), 2, "nothing left to send after");
    let second = asked[1].history.last().expect("a turn");
    assert!(second.is_tool_results(), "it rode with the tool results, which stay all results");
    assert_eq!(second.person_words(), ["Also, keep it short"]);
    assert_eq!(room.queue.left(), 0);
    // Where it was read, in the conversation, as the person's.
    let session = last(&told);
    let at = queued_turn(session);
    assert!(!session.turns[at - 1].tool_uses().is_empty() && session.turns[at + 1].role == Role::Assistant);
    let served = told.iter().rev().find_map(|t| match t {
        Told::Event(AgentEvent::Done { served, .. }) => Some(served.as_str()),
        _ => None,
    });
    assert_eq!(served, Some("made-up-served"), "the model the provider said answered");
    assert_eq!(over(&told), (None, false));
    assert_eq!((session.usage.input, session.usage.output, session.context), (20, 4, 10));
    assert_eq!(room.kept("made-up-talk"), *session, "what is told is what is kept");
}

/// `aMessageQueuedDuringTheLastRoundIsTheNextMessage`, as far as the run goes: it is left in the queue.
#[test]
fn a_message_queued_during_the_last_round_is_the_next_message() {
    let room = Room::new();
    let (first, open) = gated(answer("The Main Deck is done."));
    let run = room.begin(&asking("Build the Main Deck"), vec![first]);
    room.queue.put("And the Extra Deck?");
    open.send(()).expect("opened");
    let told = to_the_end(run);
    assert_eq!(room.queue.left(), 1, "not taken by a run that has no step left to read it at");
    assert!(!last(&told).turns.iter().any(ChatTurn::has_queued));
}

/// `stopGivesTheQueueBackToTheBox`, as far as the run goes: it takes nothing and starts nothing after a stop.
#[test]
fn a_stop_leaves_the_queue_and_asks_nobody_again() {
    let room = Room::new();
    let (first, waiting) = hangs(Vec::new());
    let (talk, _wakes) = room.begin(&asking("Study the whole format"), vec![first]);
    waiting.recv().expect("asked");
    room.queue.put("first thought");
    room.queue.put("second thought");
    let left = talk.stop().expect("it ran");
    assert_eq!(left.turns.len(), 1, "nothing was said yet");
    waiting.recv_timeout(Duration::from_secs(5)).expect("the provider is told too: nobody pays for words nobody reads");
    thread::sleep(Duration::from_millis(100));
    assert_eq!((room.queue.left(), room.asked().len(), talk.next()), (2, 1, None));
}

/// `stopDuringASummaryGivesTheQueueBackAndStartsNothing`, as far as the run goes.
#[test]
fn a_stop_during_a_summary_starts_nothing() {
    let room = Room::new();
    let (first, waiting) = hangs(Vec::new());
    let session = long(4, 400);
    let (talk, _wakes) = room.begin_with(&session, vec![first], two(), Work::Summary { focus: None });
    assert!(!talk.reads_queue(), "what is queued meanwhile is the next message");
    waiting.recv().expect("asked");
    // As it was, but for what the call cost.
    let left = talk.stop().expect("it ran");
    assert!(left.usage.read() > 500, "{:?}", left.usage);
    assert_eq!(AiSession { usage: session.usage.clone(), ..left.clone() }, session);
    thread::sleep(Duration::from_millis(100));
    assert_eq!(room.asked().len(), 1);
    assert_eq!(room.kept(&session.id), left);
}

fn used(input: i64, output: i64) -> Usage {
    Usage { input, output, ..Usage::default() }
}

/// Stopped before its first word: nothing to keep but what it cost, and that is kept, in its trace too, and once. What the provider told as
/// it began is gone by, and the last it told stands; where it told nothing, all that was sent.
#[test]
fn a_call_that_is_stopped_before_a_word_is_counted_and_kept() {
    let begun = |output| BackendEvent::Begun(used(7_000, output));
    for (told, is) in [(vec![begun(1)], Some(1)), (vec![begun(1), begun(900)], Some(900)), (Vec::new(), None)] {
        let room = Room::new();
        let (first, waiting) = hangs(told);
        let session = long(4, 400);
        let (talk, _wakes) = room.begin(&session, vec![first]);
        waiting.recv().expect("asked");
        let left = talk.stop().expect("it ran");
        assert_eq!(left.turns, session.turns);
        match is {
            Some(output) => assert_eq!(left.usage, used(7_000, output)),
            None => assert!(left.usage.read() > 3_000 && left.usage.output == 0, "{:?}", left.usage),
        }
        waiting.recv().expect("let go");
        thread::sleep(Duration::from_millis(50));
        assert_eq!(room.kept(&session.id), left);
        let traces = room.talker.traces().read(9);
        assert_eq!((traces.len(), traces[0].rounds.len(), traces[0].end.as_str()), (1, 1, "stopped"));
        assert_eq!((&traces[0].usage, traces[0].cost_usd), (&left.usage, None));
    }
}

/// Stopped between its answer and the moment that is taken: all of it is known, and it is counted as it is.
#[test]
fn an_answer_that_came_as_it_was_stopped_is_counted_as_it_is() {
    let room = Room::new();
    let (last, waiting) = hangs(vec![finished(StopReason::End, vec![Part::of_text("Two.")])]);
    let (talk, _wakes) = room.begin(&asking("What is one and one?"), vec![calls(&["c1"]), last]);
    waiting.recv().expect("answered");
    let left = talk.stop().expect("it ran");
    waiting.recv().expect("let go");
    thread::sleep(Duration::from_millis(50));
    assert_eq!((&left.usage, &room.kept(&left.id).usage), (&used(20, 4), &used(20, 4)));
    let traces = room.talker.traces().read(9);
    assert_eq!((traces.len(), traces[0].rounds.len(), &traces[0].usage), (1, 2, &used(20, 4)));
}

/// One that broke off with nobody stopping it is counted as it breaks, and a stop a moment later counts nothing more.
#[test]
fn a_call_that_broke_off_is_counted_once() {
    let room = Room::new();
    let broke = says(|| BackendEvent::Failed { message: "It broke off.".into(), auth: false, retryable: false });
    let lost: Round = Box::new(move |request, stop, emit| {
        emit(BackendEvent::Begun(used(300, 1)))?;
        emit(BackendEvent::TextDelta("word".into()))?;
        emit(BackendEvent::Lost { usage: None, whole: false })?;
        let mut broke =
            says(|| BackendEvent::Failed { message: "It broke off.".into(), auth: false, retryable: false });
        broke(request, stop, emit)
    });
    let told = room.all(&asking("Go"), vec![lost]);
    assert_eq!(last(&told).usage, used(300, 1));
    assert_eq!(room.kept("made-up-talk").usage, used(300, 1));
    let traces = room.talker.traces().read(9);
    assert_eq!((traces.len(), &traces[0].usage, traces[0].end.as_str()), (1, &used(300, 1), "failed"));
    // Refused with nothing begun, it costs nothing.
    let refused = Room::new();
    let told = refused.all(&asking("Go"), vec![broke]);
    assert_eq!(over(&told).0.map(|p| p.message), Some("It broke off.".to_string()));
    assert_eq!(refused.kept("made-up-talk").usage, Usage::default());
}

/// A trace prices its rounds together: three answered and one cut off are priced as four. And beside rounds the provider prices itself, or
/// a plan's, the one that was cut off has its own.
#[test]
fn a_call_that_was_cut_off_is_priced_as_those_beside_it() {
    let mut room = Room::new();
    room.connection.model = "claude-opus-5-5".to_string();
    let (last, waiting) = hangs(vec![BackendEvent::Begun(used(1_000_000, 0))]);
    let (talk, _wakes) = room.begin(&asking("Go"), vec![calls(&["c1"]), calls(&["c2"]), calls(&["c3"]), last]);
    waiting.recv().expect("asked");
    let left = talk.stop().expect("it ran");
    let price = |of: &Usage| prices::cost(prices::of("anthropic", "claude-opus-5-5").expect("listed"), of);
    let trace = room.talker.traces().read(9).remove(0);
    assert_eq!((trace.rounds.len(), trace.usage.input), (4, 1_000_030));
    assert!((trace.cost_usd.expect("priced") - price(&trace.usage)).abs() < 1e-9, "{trace:?}");
    assert_eq!(left.usage.cost_usd, None, "as its other rounds are");

    // Its provider prices each answer: this one goes in at the list's.
    let costs: Round = says(|| {
        let BackendEvent::Finished { stop, turn, text, served, .. } = finished(StopReason::ToolUse, vec![call("c1")])
        else {
            unreachable!()
        };
        let usage = Some(Usage { cost_usd: Some(2.0), ..used(10, 2) });
        BackendEvent::Finished { stop, turn, usage, text, served }
    });
    let (last, waiting) = hangs(vec![BackendEvent::Begun(used(1_000_000, 0))]);
    let (talk, _wakes) = room.begin(&asking("Go"), vec![costs, last]);
    waiting.recv().expect("asked");
    let left = talk.stop().expect("it ran");
    let is = 2.0 + price(&used(1_000_000, 2));
    let trace = room.talker.traces().recent().pop().expect("one");
    for cost in [left.usage.cost_usd, trace.cost_usd] {
        assert!((cost.expect("priced") - is).abs() < 1e-9, "{cost:?} for {is}");
    }

    // A plan's model that has no price: its tokens, and no word of what they cost.
    let mut plan = Room::new();
    plan.own_loop = true;
    let (first, waiting) = hangs(Vec::new());
    let (talk, _wakes) = plan.begin(&asking("Go"), vec![first]);
    waiting.recv().expect("asked");
    let left = talk.stop().expect("it ran");
    let trace = plan.talker.traces().read(9).remove(0);
    assert!(left.usage.read() > 0 && left.usage.cost_usd.is_none() && trace.cost_usd.is_none(), "{trace:?}");
}

/// A window smaller than the instructions and the tools alone: nothing is gained by a summary of a few short turns, and every one of them is
/// sent. Once the turns themselves are too many they are summed up, as ever.
#[test]
fn a_small_window_keeps_what_was_said() {
    for window in [Some(32_000), Some(60_000)] {
        let mut room = Room::new();
        room.connection.window = window;
        let mut session = asking("Question 0");
        session.system = "An instruction. ".repeat(12_000);
        let counts = |said: &'static str| -> Round {
            Box::new(move |request, stop, emit| {
                // As a provider counts: all that it was sent.
                let all = written(request).iter().map(String::len).sum::<usize>() / 4;
                let mut done = finished(StopReason::End, vec![Part::of_text(said)]);
                if let BackendEvent::Finished { usage: Some(usage), .. } = &mut done {
                    usage.input = i64::try_from(all).expect("few");
                }
                let _ = stop;
                emit(done)
            })
        };
        for n in 1..6 {
            let told = room.all(&session, vec![counts("Noted.")]);
            assert_eq!((over(&told).0, room.asked().len()), (None, n), "{window:?}");
            session = last(&told).clone();
            assert_eq!(session.summarized, 0, "{window:?}, message {n}");
            session.turns.push(ChatTurn::user(&format!("Question {n}"), None, 3, Vec::new()));
        }
        let sent = written(room.asked().last().expect("asked")).join(" ");
        assert!((0..5).all(|n| sent.contains(&format!("Question {n}"))), "{window:?}");
        // So much said that it does not fit beside them.
        session.turns.last_mut().expect("one").parts = vec![Part::of_text(&"word ".repeat(80_000))];
        session.turns.push(ChatTurn::new(Role::Assistant, vec![Part::of_text("So.")], 4));
        session.turns.push(ChatTurn::user("And then?", None, 5, Vec::new()));
        session.context = 0;
        let told = room.all(&session, vec![answer("Made-up summary."), counts("Noted.")]);
        assert!(last(&told).summarized > 0, "{window:?}");
    }
}

/// And one that was made there stands for a while: it is not made again with each message, and no message is asked about twice in a row.
#[test]
fn a_summary_in_a_small_window_stands_for_a_while() {
    let mut room = Room::new();
    room.connection.window = Some(32_000);
    let mut session = asking("Question 0");
    session.system = "An instruction. ".repeat(12_000);
    let mut made = Vec::new();
    for n in 1..60 {
        let before = (room.asked().len(), session.summarized);
        let rounds: Vec<Round> = vec![Box::new(move |request, stop, emit| {
            let sums = request.tools.is_empty() && request.history.len() == 1 && n > 1;
            answer(if sums { "Made-up summary." } else { "Noted." })(request, stop, emit)
        })];
        let told = room.all(&session, rounds);
        session = last(&told).clone();
        // The count of a provider that reads all it is sent.
        session.context = i64::from(compaction::estimate(&session.system, &session.sent(), &[]));
        if session.summarized > before.1 {
            made.push(n);
        }
        assert!(room.asked().len() - before.0 <= 2, "message {n}");
        session.turns.push(ChatTurn::user(&format!("Question {n}: {}", "word ".repeat(700)), None, 3, Vec::new()));
    }
    println!("{made:?}");
    assert!(made.len() >= 2 && made.windows(2).all(|two| two[1] - two[0] >= 3), "{made:?}");
}

/// A summary that broke off is counted though the answer goes on without it.
#[test]
fn a_summary_that_broke_off_is_counted_beside_the_answer() {
    let mut room = Room::new();
    room.connection.window = Some(6_000);
    let mut session = long(12, 200);
    session.context = 5_900;
    let lost: Round = Box::new(move |_, _, emit| {
        emit(BackendEvent::Begun(used(300, 1)))?;
        emit(BackendEvent::Lost { usage: None, whole: false })?;
        emit(BackendEvent::Failed { message: "It broke off.".into(), auth: false, retryable: false })
    });
    let told = room.all(&session, vec![lost, answer("Done.")]);
    assert_eq!((room.asked().len(), &last(&told).usage), (2, &used(310, 3)));
    let traces = room.talker.traces().read(9);
    assert_eq!(traces.iter().map(|t| t.usage.input).collect::<Vec<_>>(), [300, 10]);
}

/// A summary counts in its own way: one that is answered is counted once though it is stopped then, one that is not is reckoned, in a fresh
/// start as in a compacting.
#[test]
fn a_summary_that_is_stopped_is_counted_once() {
    for work in [Work::Fresh, Work::Summary { focus: None }] {
        for answered in [true, false] {
            let room = Room::new();
            let first = if answered {
                vec![finished(StopReason::End, vec![Part::of_text("Made-up summary.")])]
            } else {
                vec![BackendEvent::Begun(used(400, 1))]
            };
            let (first, waiting) = hangs(first);
            let (talk, _wakes) = room.begin_with(&long(4, 400), vec![first], two(), work.clone());
            waiting.recv().expect("asked");
            let left = talk.stop().expect("it ran");
            waiting.recv().expect("let go");
            thread::sleep(Duration::from_millis(50));
            let is = if answered { used(10, 2) } else { used(400, 1) };
            assert_eq!((&left.usage, &room.kept(&left.id).usage), (&is, &is), "{work:?}, {answered}");
            let traces = room.talker.traces().read(9);
            assert_eq!((traces.len(), traces[0].rounds.len(), &traces[0].usage), (1, 1, &is));
        }
    }
}

/// Wherever it waits, a stop is answered at once and settles what was said and asked.
#[test]
fn a_stop_is_answered_at_once_in_every_state() {
    let at_once = |talk: &Talk| {
        let began = Instant::now();
        let left = talk.stop().expect("it ran");
        let took = began.elapsed();
        assert_eq!(talk.stop(), None, "once");
        (left, took)
    };
    // In the middle of a word.
    quick(Duration::from_millis(200), || {
        let room = Room::new();
        let begun = vec![
            BackendEvent::ReasoningDelta("Hm.".to_string()),
            BackendEvent::ToolSeen { name: "web_search".to_string(), summary: "newts".to_string() },
            BackendEvent::TextDelta("The first ha".to_string()),
        ];
        let (first, waiting) = hangs(begun);
        let (talk, _wakes) = room.begin(&asking("Go"), vec![first]);
        waiting.recv().expect("asked");
        let (left, took) = at_once(&talk);
        let kept = left.turns.last().expect("what was said");
        assert_eq!((kept.role, kept.text().as_str()), (Role::Assistant, "The first ha \u{2026}"));
        assert!(matches!(&kept.parts[0], Part::Activity(a) if a.name == "web_search"));
        assert_eq!(room.kept(&left.id), left);
        took
    });

    // In a tool, the second of three.
    quick(Duration::from_millis(200), || {
        let room = Room::new();
        let (reached, waiting) = channel();
        let (let_go, late) = channel::<()>();
        let tools = Tools(Box::new(move |call| {
            if call.id == "c2" {
                reached.send(()).expect("told");
                let _ = late.recv();
            }
            Ok(ToolResult::new(&call.id, &call.name, "2"))
        }));
        let (talk, _wakes) = room.begin_with(&asking("Go"), vec![calls(&["c1", "c2", "c3"])], tools, Work::Answer);
        waiting.recv().expect("running");
        let (left, took) = at_once(&talk);
        let results = left.turns.last().expect("the results").tool_results().into_iter().cloned().collect::<Vec<_>>();
        assert_eq!(results.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["c1", "c2", "c3"]);
        assert_eq!(
            (results[0].content.as_str(), results[0].is_error),
            ("2", false),
            "the one that ran keeps its answer"
        );
        assert!(
            results[1].content.starts_with("Interrupted while it ran, by the person's Stop") && results[1].is_error
        );
        assert_eq!(results[2].content, "Stopped by the person before it ran.");
        // The tool comes back late, and nothing comes of it.
        let_go.send(()).expect("let go");
        thread::sleep(Duration::from_millis(100));
        assert_eq!((room.asked().len(), talk.next(), room.kept(&left.id)), (1, None, left));
        took
    });

    // In the wait before another try.
    quick(Duration::from_millis(200), || {
        let room = Room::new();
        let stumbles = || BackendEvent::Failed { message: "Busy".to_string(), auth: false, retryable: true };
        let (talk, wakes) = room.begin(&asking("Go"), vec![says(stumbles)]);
        until((&talk, &wakes), |t| matches!(t, Told::Event(AgentEvent::Status(_))));
        let (left, took) = at_once(&talk);
        assert_eq!(left.turns.len(), 1);
        thread::sleep(Duration::from_millis(100));
        assert_eq!(room.asked().len(), 1, "it is not tried again");
        took
    });
}

#[test]
fn one_let_go_of_is_stopped() {
    let room = Room::new();
    let (first, waiting) = hangs(vec![BackendEvent::TextDelta("Half".to_string())]);
    let run = room.begin(&asking("Go"), vec![first]);
    waiting.recv().expect("asked");
    drop(run);
    assert_eq!(room.kept("made-up-talk").turns.last().expect("said").text(), "Half \u{2026}");
}

#[test]
fn a_failure_is_said_at_the_end_and_what_was_written_is_kept() {
    let room = Room::new();
    let fails = |message: &'static str| -> Round {
        Box::new(move |_, _, emit| {
            emit(BackendEvent::TextDelta("So far".to_string()))?;
            emit(BackendEvent::Failed { message: message.to_string(), auth: true, retryable: false })
        })
    };
    let told = room.all(&asking("Go"), vec![fails("The key is wrong.")]);
    let problem = |message: &str| Some(Problem { message: message.to_string(), auth: true });
    assert_eq!(over(&told), (problem("The key is wrong."), false));
    assert_eq!(last(&told).turns.last().expect("said").text(), "So far \u{2026}");
    assert!(!told.iter().any(|t| matches!(t, Told::Event(AgentEvent::Failed { .. }))), "once");
    // A model that was shown a picture and cannot see says so in its own words: said plainly.
    let mut session = asking("Look");
    let picture =
        Image { file: "images/made-up/a.png".into(), mime: "image/png".into(), width: 1, height: 1, data: None };
    session.turns[0].parts.push(Part::Image(picture));
    let told = room.all(&session, vec![fails("this model does not support image input")]);
    let said = over(&told).0.expect("a problem").message;
    assert!(said.starts_with("This model can't see pictures."), "{said}");
}

#[test]
fn a_provider_that_stumbles_is_asked_again_with_the_same_words() {
    let room = Room::new();
    let busy = || BackendEvent::Failed { message: "Busy".to_string(), auth: false, retryable: true };
    let told = room.all(&asking("Go"), vec![says(busy), answer("Here.")]);
    assert_eq!(over(&told), (None, false));
    let asked = room.asked();
    assert_eq!((asked.len(), &asked[0]), (2, &asked[1]));
    let trace = room.talker.traces().recent();
    assert_eq!((trace.len(), trace[0].retries, trace[0].end.as_str()), (1, 1, "done"));
}

#[test]
fn one_that_goes_on_past_its_rounds_says_so_and_leaves_no_call_unanswered() {
    let mut room = Room::new();
    room.connection.window = Some(1_000_000);
    let told = room.all(&asking("Go"), vec![calls(&["c1"])]);
    assert_eq!(over(&told), (None, true));
    assert_eq!(room.asked().len(), 24);
    assert!(last(&told).turns.last().expect("a turn").is_tool_results());
}

#[test]
fn a_fault_of_the_apps_own_ends_the_run_and_not_the_app() {
    let room = Room::new();
    let breaks: Round = Box::new(|_, _, emit| {
        emit(BackendEvent::TextDelta("So far".to_string()))?;
        std::panic::resume_unwind(Box::new("planted"));
    });
    let told = room.all(&asking("Go"), vec![breaks]);
    let problem = over(&told).0.expect("a problem");
    assert!(problem.message.starts_with("Ai's answer broke off in the app itself."), "{problem:?}");
    assert_eq!(last(&told).turns.last().expect("said").text(), "So far \u{2026}");
}

/// A conversation of `pairs` exchanges, each message `size` words long.
fn long(pairs: usize, size: usize) -> AiSession {
    let mut session = asking("First, the Main Deck");
    for n in 0..pairs {
        session.turns.push(ChatTurn::assistant(&format!("Answer {n}: {}", "word ".repeat(size)), 2));
        session.turns.push(ChatTurn::user(&format!("Question {n}: {}", "word ".repeat(size)), None, 3, Vec::new()));
    }
    session
}

/// What a request holds, byte for byte, turn by turn.
fn written(request: &TurnRequest) -> Vec<String> {
    let turns = request.history.iter().map(|t| kotlinx::encode(t, &SESSION_JSON).expect("written"));
    std::iter::once(request.system.clone()).chain(turns).collect()
}

/// The instructions are frozen and history is only added to, over a long run: with tools, words queued, a summary, another
/// model in the middle and Stops, each request begins with the one before it, byte for byte; only a summary may stand for
/// the turns it was made of.
#[test]
fn a_request_never_carries_an_earlier_turn_changed() {
    let mut room = Room::new();
    room.connection.window = Some(6_000);
    room.guide = "\n\n(Still in force after the summary.)\n\nMade-up guide.";
    let mut session = asking("Question 0");
    let mut summaries = 0;
    let mut before: Vec<String> = Vec::new();
    for n in 1..30 {
        if n == 12 {
            // Another model, on the same conversation.
            room.connection.model = "made-up-other".to_string();
        }
        room.queue.put(&format!("Queued {n}"));
        let rounds = vec![calls(&["c1"]), answer("Noted, and here is what I think of it: word word word.")];
        let summary: Round = Box::new(|request, stop, emit| {
            if request.tools.is_empty() {
                answer("Made-up summary.")(request, stop, emit)
            } else {
                panic!("no summary")
            }
        });
        let from = room.asked().len();
        // Whether this one is summarised first is the run's to say: a summary asks with no tools.
        let mut rounds: VecDeque<Round> = rounds.into();
        let mut summary = Some(summary);
        let scripted: Round = Box::new(move |request, stop, emit| {
            if request.tools.is_empty() {
                return summary.as_mut().expect("once")(request, stop, emit);
            }
            rounds.pop_front().expect("a round")(request, stop, emit)
        });
        let told = room.all(&session, vec![uncounted(scripted)]);
        assert_eq!(over(&told).0, None);
        let next = last(&told).clone();
        assert_eq!(next.system, session.system);
        assert_eq!(next.turns[..session.turns.len()], session.turns[..], "the conversation is only added to");
        let asked = room.asked();
        let mut within: Vec<Vec<String>> = Vec::new();
        for request in asked[from..].iter().filter(|r| !r.tools.is_empty()) {
            let now = written(request);
            if next.summarized == session.summarized || before.is_empty() || now.starts_with(&before) {
                assert!(now.starts_with(&before), "turn {n}: an earlier turn was changed");
            }
            before = now;
            within.push(before.clone());
        }
        assert!(within.len() == 2 && within[1].starts_with(&within[0]), "in one run too, summarised or not");
        if next.summarized > session.summarized {
            summaries += 1;
            let sent = &asked.last().expect("a request").history[0];
            let Part::Context(note) = &sent.parts[0] else { panic!("{sent:?}") };
            assert!(note.text.contains("Made-up summary.") && note.text.ends_with("Made-up guide."), "{}", note.text);
        }
        session = next;
        session.turns.push(ChatTurn::user(&format!("Question {n}: {}", "word ".repeat(200)), None, 3, Vec::new()));
    }
    assert!(summaries >= 2, "{summaries}");
    assert_eq!(room.queue.left(), 0);
    let all: Vec<String> = session.turns.iter().flat_map(ChatTurn::person_words).collect();
    assert!(
        (1..30).all(|n| all.contains(&format!("Queued {n}"))),
        "every word queued is the person's, and none is lost"
    );
}

#[test]
fn a_summary_is_made_a_piece_at_a_time_and_never_with_a_hole_in_it() {
    let mut room = Room::new();
    room.connection.window = Some(200_000);
    room.guide = " Made-up guide.";
    let session = long(12, 3_000);
    let said: Round = Box::new(|request, _, emit| {
        let ask = request.history[0].text();
        emit(finished(
            StopReason::End,
            vec![Part::of_text(if ask.contains("Summary so far: ") { "Two." } else { "One." })],
        ))
    });
    let (talk, wakes) =
        room.begin_with(&session, vec![said], two(), Work::Summary { focus: Some(" the side deck ".to_string()) });
    let told = to_the_end((talk, wakes));
    let next = last(&told);
    assert_eq!(next.summary, "Two. Made-up guide.");
    assert_eq!(next.summarized, 20, "all but the last quarter of it");
    assert!(next.context == 0 && next.turns == session.turns);
    let asked = room.asked();
    assert!(asked.len() > 1 && asked.iter().all(|r| r.effort == "low" && r.tools.is_empty() && r.history.len() == 1));
    let ask = asked[0].history[0].text();
    assert!(ask.contains("The person asked that the summary keep: the side deck\n\n"), "{ask}");
    let words: Vec<&str> = told
        .iter()
        .filter_map(|t| match t {
            Told::Event(AgentEvent::Status(w) | AgentEvent::Notice(w)) => Some(w.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(words[0], "Summarising the start of this conversation to fit");
    assert_eq!(words[1], format!("Summarising the start of this conversation to fit (1 of {})", asked.len()));
    assert_eq!(words[words.len() - 2], "", "it is over");
    let wanted =
        format!("The start of the conversation was summarised: {} messages in a few paragraphs.", next.summarized);
    assert_eq!(words[words.len() - 1], wanted);
    assert_eq!(room.talker.traces().recent().len(), asked.len(), "each a run of its own in the traces");
    // A piece that comes to nothing ends it: the conversation stays as it was.
    let nothing: Round = Box::new(|request, _, emit| {
        let first = !request.history[0].text().contains("Summary so far");
        emit(finished(StopReason::End, vec![Part::of_text(if first { "One." } else { " " })]))
    });
    let told = to_the_end(room.begin_with(&session, vec![nothing], two(), Work::Summary { focus: None }));
    assert_eq!((last(&told).summary.as_str(), last(&told).summarized), ("", 0));
    // A short one has nothing to summarise, and a command-line app keeps its own.
    let told = to_the_end(room.begin_with(&asking("Hi"), vec![answer("x")], two(), Work::Summary { focus: None }));
    assert_eq!(told[0], Told::Event(AgentEvent::Notice("There was not enough to summarise yet.".to_string())));
    room.own_loop = true;
    let told = to_the_end(room.begin_with(&session, vec![answer("x")], two(), Work::Summary { focus: None }));
    let Told::Event(AgentEvent::Notice(said)) = &told[0] else { panic!("{told:?}") };
    assert!(said.ends_with(" keeps its own history and compacts it itself."), "{said}");
}

/// A summary that was cut off, or that the model refused, stands for nothing: every turn is still sent, and the person is told (B1519).
#[test]
fn a_summary_that_did_not_come_whole_is_kept_nowhere() {
    let notices = |told: &[Told]| {
        let said =
            told.iter().filter_map(|t| if let Told::Event(AgentEvent::Notice(w)) = t { Some(w.clone()) } else { None });
        said.collect::<Vec<_>>()
    };
    let unsummed = ["The start of the conversation could not be summarised whole, so it stays as it was."];
    for stop in [StopReason::MaxTokens, StopReason::Refusal] {
        // The first piece, and the second after a first that was whole.
        for first_is_whole in [false, true] {
            let mut room = Room::new();
            room.connection.window = Some(200_000);
            let cut = || -> Round {
                Box::new(move |request, _, emit| {
                    let whole = first_is_whole && !request.history[0].text().contains("Summary so far: ");
                    emit(finished(if whole { StopReason::End } else { stop }, vec![Part::of_text("The person wants")]))
                })
            };
            let mut session = long(12, 3_000);
            session.summary = "Made before.".into();
            let told = to_the_end(room.begin_with(&session, vec![cut()], two(), Work::Summary { focus: None }));
            assert_eq!((last(&told).summary.as_str(), last(&told).summarized), ("Made before.", 0), "{stop:?}");
            assert_eq!(notices(&told), unsummed);
            let told = to_the_end(room.begin_with(&session, vec![cut()], two(), Work::Fresh));
            assert!(told.contains(&Told::Summed(None)), "{stop:?}: {told:?}");
        }
        // Made by itself before an answer: the answer is made with everything, as if none had been asked for.
        let mut room = Room::new();
        room.connection.window = Some(6_000);
        let mut session = long(12, 200);
        session.context = 5_900;
        let cut: Round = Box::new(move |_, _, emit| emit(finished(stop, vec![Part::of_text("The person wants")])));
        let told = room.all(&session, vec![cut, answer("Done.")]);
        assert_eq!((last(&told).summary.as_str(), last(&told).summarized), ("", 0), "{stop:?}");
        assert_eq!(last(&told).turns.last().map(ChatTurn::text).as_deref(), Some("Done."));
        assert_eq!(notices(&told), unsummed);
        let sent = &room.asked()[1].history;
        assert!(sent.len() >= session.turns.len() && !sent.iter().any(|t| t.text().contains("The person wants")));
    }
}

/// A model that would not sum a long conversation up is not asked for it again before each answer: it is paid for each time. It is after a few
/// more turns, another model is at once, and so is the same one where only the line had broken down.
#[test]
fn a_model_that_gives_no_summary_is_not_asked_before_each_answer() {
    let refuses =
        || -> Round { Box::new(|_, _, emit| emit(finished(StopReason::Refusal, vec![Part::of_text("I cannot.")]))) };
    let breaks = || -> Round {
        Box::new(|_, _, emit| {
            emit(BackendEvent::Failed { message: "It broke off.".into(), auth: false, retryable: false })
        })
    };
    let mut room = Room::new();
    room.connection.window = Some(6_000);
    let mut session = long(12, 200);
    session.context = 5_900;
    let asks = |room: &Room, session: &AiSession, rounds: Vec<Round>| {
        let before = room.asked().len();
        let told = room.all(session, rounds);
        let mut next = last(&told).clone();
        (next.context, next.summary) = (5_900, String::new());
        next.turns.push(ChatTurn::user("And then?", None, 1, Vec::new()));
        (room.asked().len() - before, next)
    };
    let (n, mut session) = asks(&room, &session, vec![breaks(), answer("One.")]);
    assert_eq!(n, 2);
    let mut asked = Vec::new();
    for _ in 0..5 {
        // It answers whatever it is asked; the first of two rounds is the summary's.
        let tries = room.asked().len();
        let rounds: Vec<Round> = vec![Box::new(move |request, stop, emit| {
            let sums = request.tools.is_empty() && request.history.len() == 1;
            if sums { refuses()(request, stop, emit) } else { answer("So.")(request, stop, emit) }
        })];
        let (_, next) = asks(&room, &session, rounds);
        asked.push(room.asked().len() - tries);
        session = next;
    }
    assert_eq!(asked, [2, 1, 1, 2, 1], "two turns a message, and again after six");
    room.connection.model = "another".into();
    let (n, _) = asks(&room, &session, vec![refuses(), answer("So.")]);
    assert_eq!(n, 2, "another model may do it");
}

#[test]
fn a_trace_holds_no_word_of_the_conversation() {
    let mut room = Room::new();
    let planted = [
        "Newtish question",
        "Newtish instructions",
        "newtish thought",
        "newtish answer",
        "newtish result",
        "newtish queue",
    ];
    let mut session = asking(planted[0]);
    session.system = planted[1].to_string();
    room.queue.put(planted[5]);
    room.connection.id = "made-up-connection".to_string();
    let first: Round = Box::new(move |_, _, emit| {
        emit(BackendEvent::ReasoningDelta(planted[2].to_string()))?;
        emit(finished(StopReason::ToolUse, vec![Part::of_text(planted[3]), call("c1")]))
    });
    let tools = Tools(Box::new(move |call| Ok(ToolResult::new(&call.id, &call.name, planted[4]))));
    let told = to_the_end(room.begin_with(&session, vec![first, answer(planted[3])], tools, Work::Answer));
    let kept = kotlinx::encode(last(&told), &SESSION_JSON).expect("written");
    assert!(planted.iter().all(|word| kept.contains(word)), "the conversation has them all");
    let trace = room.root.read("ai/traces/2099-01-02.jsonl").expect("the day's traces");
    let trace = String::from_utf8(trace).expect("words").to_lowercase();
    assert!(trace.contains("calculate") && trace.lines().count() == 1, "{trace}");
    assert!(!trace.contains("newtish"), "{trace}");
    let read = room.talker.traces().read(14);
    assert_eq!((read.len(), read[0].rounds.len(), read[0].tools.len(), read[0].usage.input), (1, 2, 1, 20));
}

#[test]
fn a_run_under_way_is_counted_and_a_stopped_one_is_said_to_be() {
    let room = Room::new();
    let (second, waiting) = hangs(Vec::new());
    let (talk, _wakes) = room.begin(&asking("Go"), vec![calls(&["c1"]), second]);
    waiting.recv().expect("asked");
    let live = room.talker.traces().live();
    assert_eq!((live.len(), live[0].usage.input, room.talker.traces().recent().len()), (1, 10, 0));
    talk.stop();
    let ended = room.talker.traces().recent();
    assert_eq!((ended.len(), ended[0].end.as_str(), room.talker.traces().live().len()), (1, "stopped", 0));
}

#[test]
fn what_ai_thought_and_did_elsewhere_stands_before_what_it_said() {
    let room = Room::new();
    let round: Round = Box::new(|_, _, emit| {
        emit(BackendEvent::Session("made-up-session".to_string()))?;
        emit(BackendEvent::ReasoningDelta(" So. ".to_string()))?;
        emit(BackendEvent::ToolSeen { name: "web_search".to_string(), summary: "newts".to_string() })?;
        emit(BackendEvent::TextDelta("Here.".to_string()))?;
        emit(finished(StopReason::End, vec![Part::of_text("Here.")]))
    });
    let told = room.all(&asking("Go"), vec![round]);
    let session = last(&told);
    assert_eq!((session.turns.len(), session.resume.as_deref()), (2, Some("made-up-session")));
    let parts = &session.turns[1].parts;
    assert!(matches!(&parts[0], Part::Reasoning(r) if r.text == "So."), "{parts:?}");
    assert!(matches!(&parts[1], Part::Activity(a) if a.name == "web_search" && a.summary == "newts"));
    assert_eq!((parts.len(), session.turns[1].text().as_str()), (3, "Here."));
}

#[test]
fn an_advisor_once_offered_stays_the_same_one() {
    let mut room = Room::new();
    room.connection.model = "claude-sonnet-5-5".to_string();
    room.connection.advisor = "claude-opus-5-5".to_string();
    let told = room.all(&asking("Go"), vec![answer("One.")]);
    let mut session = last(&told).clone();
    assert_eq!(session.advisor.as_deref(), Some("claude-opus-5-5"));
    room.connection.advisor = "claude-opus-5".to_string();
    session.turns.push(ChatTurn::user("And?", None, 1, Vec::new()));
    room.all(&session, vec![answer("Two.")]);
    assert!(room.asked().iter().all(|r| r.advisor.as_deref() == Some("claude-opus-5-5")));
}

#[test]
fn a_picture_is_sent_whole_and_never_kept_in_the_conversation() {
    let room = Room::new();
    room.root.create_dir("ai/images/made-up").expect("made");
    room.root.write("ai/images/made-up/a.png", b"foob").expect("written");
    let mut session = asking("Look");
    room.root.write("ai/MEMORY.md", b"foob").expect("written");
    for file in [
        "images/made-up/a.png",
        "images/made-up/gone.png",
        "MEMORY.md",
        "images/../MEMORY.md",
        "images",
        "images/",
        "/images/made-up/a.png",
        "sessions/made-up-talk.json",
    ] {
        let picture = Image { file: file.into(), mime: "image/png".into(), width: 1, height: 1, data: None };
        session.turns[0].parts.push(Part::Image(picture));
    }
    let told = room.all(&session, vec![answer("Seen.")]);
    let sent: Vec<_> = room.asked()[0].history[0].images().into_iter().map(|i| i.data.clone()).collect();
    assert_eq!(sent[0].as_deref(), Some("Zm9vYg=="));
    assert!(sent.len() == 8 && sent[1..].iter().all(Option::is_none), "{sent:?}");
    assert!(last(&told).turns[0].images().iter().all(|i| i.data.is_none()));
    room.talker.talks().settle();
    assert!(
        !String::from_utf8(room.root.read("ai/sessions/made-up-talk.json").expect("kept"))
            .expect("words")
            .contains("Zm9v")
    );
}

#[test]
fn how_long_and_how_hard_is_the_modes() {
    let room = Room::new();
    let paced = |mode: &str, against: bool, rounds: Option<usize>| {
        let mut session = AiSession::new("x");
        session.mode = mode.to_string();
        session.against_id = against.then(|| "d".to_string());
        pace(&session, &room.prefs, &room.connection, "fast", rounds)
    };
    let usual = paced("chat", true, None);
    assert_eq!(usual.1, 24, "an opponent is a deck's alone");
    assert_eq!(paced("chat", false, Some(200)).1, 200);
    assert_eq!(paced("study", false, Some(200)), ("high".to_string(), 60));
    assert_eq!(paced("study", true, None).1, 90);
    assert_eq!((paced("tune", false, None).1, paced("tune", true, None).1), (44, 68));
    assert_eq!(
        (paced("write", false, None).1, paced("world", false, None).1, paced("effects", false, None).1),
        (120, 48, 72)
    );
    assert_eq!(paced("duel", false, None), ("low".to_string(), 24));
    let mut hard = room.prefs.clone();
    hard.effort = "max".to_string();
    assert_eq!(pace(&AiSession::new("x"), &hard, &room.connection, "", None).0, "max");
    let mut window_said = room.connection.clone();
    window_said.window = Some(5);
    assert_eq!(window(&window_said), 5);
    window_said.window = Some(0);
    assert!(window(&window_said) > 5);
}

#[test]
fn what_is_offered_is_what_the_mode_and_the_person_leave_open() {
    let room = Room::new();
    let tools: Vec<ToolSpec> = ["card_info", "duel_act", "tell_claude", "web_search", "edit_deck"]
        .map(|name| ToolSpec::new(name, "", Object::default(), ToolGroup::App))
        .to_vec();
    let names = |mode: &str, prefs: &AiPrefs| -> Vec<String> {
        offered(&tools, mode, prefs, &room.connection, false).into_iter().map(|t| t.name).collect()
    };
    let chat = names(chat::MODE_CHAT, &room.prefs);
    assert!(chat.contains(&"edit_deck".to_string()) && !chat.contains(&"tell_claude".to_string()), "{chat:?}");
    let table = names(chat::MODE_DUEL, &room.prefs);
    assert!(table.contains(&"duel_act".to_string()) && !table.contains(&"edit_deck".to_string()), "{table:?}");
    let mut shut = room.prefs.clone();
    shut.tiers.outward = "off".to_string();
    assert!(!names(chat::MODE_CHAT, &shut).contains(&"web_search".to_string()));
}

#[test]
fn conversations_are_kept_listed_and_deleted() {
    let room = Room::new();
    let talks = room.talker.talks();
    for n in 0..5 {
        for turn in 0..20 {
            let mut session = asking(&format!("Question {turn}"));
            session.id = format!("talk {n}");
            session.updated_at = n * 100 + turn;
            talks.save(&session);
        }
    }
    let newest = |n: i64| n * 100 + 19;
    assert_eq!(talks.stored("talk 3").expect("kept").updated_at, newest(3), "the newest, on the disk or not");
    talks.settle();
    let listed = talks.summaries();
    assert_eq!(listed.iter().map(|s| s.updated_at).collect::<Vec<_>>(), (0..5).rev().map(newest).collect::<Vec<_>>());
    assert_eq!((listed[0].id.as_str(), listed[0].messages), ("talk 4", 1));
    room.root.write("ai/sessions/broken.json", b"{").expect("written");
    let again = Talks::new(room.root.clone());
    assert_eq!(again.summaries(), listed, "one that does not read is passed by");
    assert_eq!(again.for_ai().len(), 5);
    room.root.create_dir("ai/images/talk_4").expect("made");
    room.root.write("ai/images/talk_4/a.png", b"x").expect("written");
    talks.delete("talk 4");
    assert_eq!(talks.stored("talk 4"), None);
    talks.settle();
    assert_eq!(again.stored("talk 4"), None);
    assert!(room.root.read("ai/images/talk_4/a.png").is_err(), "its pictures went with it");
    assert_eq!(talks.summaries().len(), 4);
}

/// A provider may use an id again in a later round: a call that was stopped is not given the earlier one's answer.
#[test]
fn a_stopped_call_is_not_given_an_earlier_ones_answer() {
    let room = Room::new();
    let (reached, waiting) = channel();
    let (let_go, late) = channel::<()>();
    let mut ran = 0;
    let tools = Tools(Box::new(move |call| {
        ran += 1;
        if ran == 2 {
            reached.send(()).expect("told");
            let _ = late.recv();
        }
        Ok(ToolResult::new(&call.id, &call.name, "2"))
    }));
    let (talk, _wakes) = room.begin_with(&asking("Go"), vec![calls(&["call_0"])], tools, Work::Answer);
    waiting.recv().expect("running");
    let left = talk.stop().expect("it ran");
    let results: Vec<ToolResult> = left.turns.iter().flat_map(ChatTurn::tool_results).cloned().collect();
    assert_eq!((results.len(), results[0].content.as_str()), (2, "2"));
    assert!(results[1].content.starts_with("Interrupted while it ran") && results[1].is_error, "{results:?}");
    drop(let_go);
}

#[test]
fn a_conversation_under_way_is_changed_by_its_run_alone() {
    let room = Room::new();
    let (first, open) = gated(answer("Done."));
    let (talk, wakes) = room.begin(&asking("Go"), vec![first]);
    assert!(talk.change(|s| s.title = "Made-up title".to_string()));
    assert_eq!(room.kept("made-up-talk").title, "Made-up title", "at once");
    open.send(()).expect("opened");
    let mut told = until((&talk, &wakes), |t| matches!(t, Told::Over { .. }));
    assert_eq!(last(&told).title, "Made-up title", "and its next save does not write over it");
    assert_eq!(room.kept("made-up-talk").title, "Made-up title");
    assert!(!talk.change(|s| s.title.clear()), "over");
    told.clear();
    assert_eq!((talk.next(), room.kept("made-up-talk").title.as_str()), (None, "Made-up title"));
}

/// What a request says beside its words: how the person left the web, and the session a command-line app goes on with.
#[test]
fn a_request_says_what_the_person_allows_and_where_it_goes_on() {
    let mut room = Room::new();
    let mut session = asking("Go");
    session.resume = Some("made-up-session".to_string());
    for (outward, wanted) in [("allow", true), ("ask", false), ("off", false)] {
        room.prefs.tiers.outward = outward.to_string();
        room.all(&session, vec![answer("Done.")]);
        let asked = room.asked();
        let asked = asked.last().expect("asked");
        assert_eq!((asked.server_web, asked.resume.as_deref()), (wanted, Some("made-up-session")), "{outward}");
    }
}

/// One that runs its own loop keeps its own history: it is never summarised here, its count is of a whole run and says
/// nothing of the window, and a line of what it did before the person's words came in stands with the answer after them.
#[test]
fn a_command_line_apps_own_loop_is_left_to_it() {
    let mut room = Room::new();
    room.own_loop = true;
    room.connection.window = Some(100);
    let run = |read: bool| -> Round {
        Box::new(move |_, _, emit| {
            emit(BackendEvent::ToolSeen { name: "web_search".to_string(), summary: "newts".to_string() })?;
            let queued = [Queued { text: "Shorter".to_string() }];
            emit(BackendEvent::Delivered(neue_core::ai::queued::turn(&queued, 5)))?;
            if !read {
                emit(BackendEvent::TextDelta("Let me look".to_string()))?;
                return emit(BackendEvent::Failed { message: "It broke".to_string(), auth: false, retryable: false });
            }
            emit(BackendEvent::Taken(0))?;
            emit(finished(StopReason::End, vec![Part::of_text("Here.")]))
        })
    };
    let session = long(4, 400);
    // One that ended before it had read them: what it had said stands before them, and they go with the next message.
    let left = last(&room.all(&session, vec![run(false)])).turns.clone();
    let [.., said, waiting] = &left[..] else { panic!("{left:?}") };
    assert!(said.role == Role::Assistant && said.text().starts_with("Let me look"), "{said:?}");
    assert!(waiting.has_queued() && !waiting.taken, "{waiting:?}");
    let asked = [left.clone(), vec![ChatTurn::new(Role::User, vec![Part::of_text("Go on")], 0)]].concat();
    assert_eq!(neue_core::ai::cli::unheard(&asked), [waiting]);
    let told = room.all(&session, vec![run(true)]);
    let next = last(&told);
    assert_eq!((room.asked().len(), next.summarized, next.context), (2, 0, 0));
    assert_eq!(next.usage.input, 10);
    let answer = next.turns.last().expect("an answer");
    assert!(matches!(&answer.parts[0], Part::Activity(a) if a.summary == "newts"), "{answer:?}");
    assert!(next.turns[next.turns.len() - 2].has_queued());
}

/// A summary begins the count of the window anew, or the next message would be summarised again; and it is priced where the
/// conversation's rounds are.
#[test]
fn a_summary_is_counted_and_the_window_begins_anew() {
    let mut room = Room::new();
    room.connection.window = Some(6_000);
    room.connection.model = "claude-opus-5-5".to_string();
    let mut session = long(12, 200);
    session.context = 5_900;
    session.usage = Usage { input: 1, cost_usd: Some(1.0), ..Usage::default() };
    let (second, waiting) = hangs(Vec::new());
    let (talk, wakes) = room.begin(&session, vec![answer("Made-up summary."), second]);
    waiting.recv().expect("asked");
    let left = talk.stop().expect("it ran");
    drop(wakes);
    assert_eq!((left.context, left.summary.as_str(), room.asked().len()), (0, "Made-up summary.", 2));
    let spent = left.usage.cost_usd.expect("priced");
    assert!(spent > 1.0 && spent < 1.01, "{spent}");
    // What the provider counted, and the newest turns since: not the whole of it again.
    let counted = Room::new();
    let mut small = session.clone();
    small.context = 100;
    let mut connection = room.connection.clone();
    connection.window = Some(6_000);
    let counted = Room { connection, ..counted };
    let told = counted.all(&small, vec![answer("Done.")]);
    assert_eq!((last(&told).summarized, counted.asked().len()), (0, 1));
    // How full it is afterwards is what the provider counts, and the next message is asked at once.
    let told = room.all(&left, vec![answer("Done.")]);
    assert_eq!((last(&told).context, room.asked().len()), (10, 3));
}

#[test]
fn a_try_that_failed_leaves_no_thought() {
    let room = Room::new();
    let thinks = |thought: &'static str, then: BackendEvent| -> Round {
        Box::new(move |_, _, emit| {
            emit(BackendEvent::ReasoningDelta(thought.to_string()))?;
            emit(then.clone())
        })
    };
    let busy = BackendEvent::Failed { message: "Busy".to_string(), auth: false, retryable: true };
    let done = finished(StopReason::End, vec![Part::of_text("Here.")]);
    let told = room.all(&asking("Go"), vec![thinks("Once.", busy), thinks("Twice.", done)]);
    let Part::Reasoning(thought) = &last(&told).turns[1].parts[0] else { panic!("{told:?}") };
    assert_eq!(thought.text, "Twice.");
}

/// What Ai may not read back it is not given, what is deleted leaves nothing, and a file another device wrote is read again.
#[test]
fn conversations_are_listed_as_they_are_on_the_disk() {
    let room = Room::new();
    let talks = room.talker.talks();
    let mut seat = asking("Mine alone");
    seat.id = "made-up-seat".to_string();
    seat.mode = chat::MODE_MATCH.to_string();
    let mut other = asking("Hello");
    other.title = "Deck A".to_string();
    talks.save(&seat);
    talks.save(&other);
    talks.settle();
    assert_eq!(talks.for_ai().iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["made-up-talk"]);
    let titles = || talks.summaries().into_iter().filter(|s| s.id == "made-up-talk").map(|s| s.title).next();
    assert_eq!((talks.summaries().len(), titles().as_deref()), (2, Some("Deck A")));
    // As sync writes it: another title, as long as the one before.
    let file = "ai/sessions/made-up-talk.json";
    let text = String::from_utf8(room.root.read(file).expect("kept")).expect("words");
    thread::sleep(Duration::from_millis(50));
    room.root.write(file, text.replace("Deck A", "Deck B").as_bytes()).expect("written");
    assert_eq!(titles().as_deref(), Some("Deck B"));
    for folder in ["images", "crews"] {
        room.root.create_dir(&format!("ai/{folder}/made-up-talk")).expect("made");
        room.root.write(&format!("ai/{folder}/made-up-talk/a.txt"), b"x").expect("written");
        room.root.create_dir(&format!("ai/{folder}/made-up-seat")).expect("made");
        room.root.write(&format!("ai/{folder}/made-up-seat/a.txt"), b"x").expect("written");
    }
    talks.delete("made-up-talk");
    talks.settle();
    assert_eq!(room.root.files("ai/images").expect("read"), ["ai/images/made-up-seat/a.txt"]);
    assert_eq!(room.root.files("ai/crews").expect("read").len(), 2, "its crew's are the crews' to let go of");
    assert_eq!((titles(), talks.stored("made-up-talk")), (None, None));
}

#[test]
fn old_traces_go_and_this_launchs_are_bounded() {
    let room = Room::new();
    room.root.create_dir("ai/traces").expect("made");
    for day in ["2098-11-01", "2099-01-01"] {
        room.root.write(&format!("ai/traces/{day}.jsonl"), b"x\n").expect("written");
    }
    let traces = room.talker.traces();
    for n in 0..205 {
        // One let go of without its end was stopped, and is written all the same.
        let tracing = traces.begin("chat", &format!("s{n}"), &room.connection);
        if n % 2 == 0 { tracing.end(false) } else { drop(tracing) }
    }
    let mut left = room.root.list("ai/traces").expect("there");
    left.sort();
    assert_eq!(left, ["2099-01-01.jsonl", "2099-01-02.jsonl"]);
    let recent = traces.recent();
    assert_eq!((recent.len(), recent[0].session.as_str(), recent[199].session.as_str()), (200, "s5", "s204"));
    assert_eq!((recent[0].end.as_str(), recent[199].end.as_str()), ("stopped", "done"));
    assert_eq!(traces.read(14).len(), 205, "the day's file has them all");
}

/// The red team's R11: at the table a correction is a word to the player.
#[test]
fn a_correction_at_the_table_moves_nothing() {
    let mut room = Room::new();
    room.tools = ["duel_state", "duel_act", "ask_user"]
        .map(|name| ToolSpec::new(name, "", Object::default(), ToolGroup::App))
        .to_vec();
    let acts = || -> Round {
        says(|| {
            let Part::ToolUse(mut one) = call("c1") else { unreachable!() };
            one.name = "mcp__neue__duel_act".to_string();
            finished(StopReason::ToolUse, vec![Part::ToolUse(one)])
        })
    };
    let ran = Arc::new(Mutex::new(0));
    let said = |mode: &str, work: Work| {
        let mut session = asking("Go");
        session.mode = mode.to_string();
        let ran = ran.clone();
        let tools = Tools(Box::new(move |call| {
            *ran.lock().expect("ran") += 1;
            Ok(ToolResult::new(&call.id, &call.name, "Moved."))
        }));
        let told = to_the_end(room.begin_with(&session, vec![acts(), answer("**Correction:** once.")], tools, work));
        let asked = room.asked();
        let offered: Vec<String> = asked[asked.len() - 2].tools.iter().map(|t| t.name.clone()).collect();
        (offered, last(&told).turns[2].tool_results()[0].content.clone())
    };
    let (offered, result) = said(chat::MODE_DUEL, Work::Correction);
    assert_eq!(offered, ["duel_state", "ask_user"]);
    assert_eq!(result, "A correction is a word to the player: it moves, peeks and watches nothing on the table.");
    assert_eq!(*ran.lock().expect("ran"), 0);
    assert_eq!(
        said(chat::MODE_DUEL, Work::Answer),
        (vec!["duel_state".into(), "duel_act".into(), "ask_user".into()], "Moved.".into())
    );
    assert_eq!(said(chat::MODE_CHAT, Work::Correction).1, "Moved.");
}

/// A picture is a file of the pictures' own folder, though a link in it leads elsewhere.
#[cfg(unix)]
#[test]
fn a_link_among_the_pictures_leads_nowhere_else() {
    let room = Room::new();
    room.root.create_dir("ai/images/made-up").expect("made");
    room.root.write("ai/MEMORY.md", b"foob").expect("written");
    room.root.write("ai/images/made-up/a.png", b"foob").expect("written");
    let at = room.root.file_path("ai/images/made-up").expect("a folder");
    std::os::unix::fs::symlink("../../MEMORY.md", at.join("b.png")).expect("a link");
    std::os::unix::fs::symlink("a.png", at.join("c.png")).expect("a link");
    let mut session = asking("Look");
    for file in ["images/made-up/b.png", "images/made-up/c.png"] {
        let picture = Image { file: file.into(), mime: "image/png".into(), width: 1, height: 1, data: None };
        session.turns[0].parts.push(Part::Image(picture));
    }
    room.all(&session, vec![answer("Seen.")]);
    let sent: Vec<_> = room.asked()[0].history[0].images().into_iter().map(|i| i.data.is_some()).collect();
    assert_eq!(sent, [false, true]);
}

/// `startFresh`: the whole of it summed up for a new conversation, and itself left as it was.
#[test]
fn a_fresh_start_is_told_the_whole_of_it_in_short() {
    let mut room = Room::new();
    let mut session = long(4, 400);
    (session.summary, session.summarized) = ("What came before.".to_string(), 3);
    let fresh = |room: &Room, session: &AiSession, rounds| {
        let told = to_the_end(room.begin_with(session, rounds, two(), Work::Fresh));
        assert_eq!(over(&told), (None, false));
        let summed = told.iter().find_map(|t| if let Told::Summed(s) = t { Some(s.clone()) } else { None });
        (told, summed.expect("told"))
    };
    let (told, summed) = fresh(&room, &session, vec![answer(" All of it. ")]);
    assert_eq!(summed.as_deref(), Some("All of it."));
    let ask = room.asked()[0].history[0].text();
    assert!(ask.contains("Summary so far: What came before.") && ask.contains("Question 3"), "{ask}");
    assert!(!ask.contains("First, the Main Deck"), "what the summary stands for is not told twice");
    let spent = last(&told);
    assert_eq!((spent.turns == session.turns, spent.summarized, spent.usage.input), (true, 3, 10));
    let (_, none) = fresh(&room, &session, vec![answer(" ")]);
    assert_eq!(none, None);
    assert_eq!(fresh(&room, &AiSession::new("made-up-empty"), vec![answer("x")]).1, None);
    room.own_loop = true;
    assert_eq!(fresh(&room, &session, vec![answer("x")]).1, None);
    assert_eq!(room.asked().len(), 2, "a command-line app's own history is its own");
}

/// `putImage`: one picture is one file, and is sent as it was shown.
#[test]
fn a_picture_shown_twice_is_one_file() {
    let room = Room::new();
    let talks = room.talker.talks();
    let one = talks.put_picture("made-up/talk", b"abc", "image/png", (3, 4)).expect("kept");
    assert_eq!(
        one.file,
        format!(
            "images/{}/a9993e364706816aba3e25717850c26c9cd0d89d.png",
            neue_core::ai::memory::ai_memory::safe_id("made-up/talk")
        )
    );
    assert_eq!((one.mime.as_str(), one.width, one.height, &one.data), ("image/png", 3, 4, &None));
    assert_eq!(talks.put_picture("made-up/talk", b"abc", "image/png", (3, 4)).expect("kept"), one);
    let kinds = ["image/webp", "image/gif", "image/jpeg", "image/heic"].map(|mime| {
        let kept = talks.put_picture("made-up/talk", b"abcd", mime, (1, 1)).expect("kept").file;
        kept.rsplit_once('.').expect("a kind").1.to_string()
    });
    assert_eq!(kinds, ["webp", "gif", "jpg", "jpg"]);
    assert_eq!(room.root.files("ai/images").expect("read").len(), 4);
    let mut turn = ChatTurn::user("Look", None, 1, Vec::new());
    turn.parts.push(Part::Image(one));
    assert_eq!(talks.hydrated(vec![turn])[0].images()[0].data.as_deref(), Some("YWJj"));
}

/// A clock that stands.
struct Still;

impl Clock for Still {
    fn now(&self) -> i64 {
        1_000
    }

    fn today(&self) -> String {
        "2099-01-02".into()
    }
}

/// B1270: agents begun together are all of the crew's one conversation: one that ends leaves the others' spend counted.
#[test]
fn runs_begun_at_once_are_each_counted() {
    let folder = DataRoot::scratch().expect("a folder");
    let traces = Traces::new(folder.root().clone(), Arc::new(Still));
    let on = kotlinx::decode(r#"{"id":"c-1","provider":"anthropic","model":"scripted"}"#, &SESSION_JSON);
    let on: AiConnection = on.expect("reads");
    let mut runs: Vec<_> = (0..3).map(|_| traces.begin("agent:scout", "crew", &on)).collect();
    let other = traces.begin("chat", "another", &on);
    runs.remove(0).end(false);
    let mut ids: Vec<String> = traces.read_known(7).expect("read").into_iter().map(|t| t.id).collect();
    ids.sort();
    assert_eq!(ids, ["another-1000", "crew-1000", "crew-1000-2", "crew-1000-3"]);
    drop((runs, other));
}
