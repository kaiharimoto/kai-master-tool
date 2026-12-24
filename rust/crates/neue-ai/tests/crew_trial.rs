//! A crew against one loop through the real runner on made-up models (`CrewTrialRunTest`): a lead that knows nothing and sends
//! scouts, scouts that look the answer up, and one loop that knows half. The crew passes only where its scouts' reports
//! crossed, the scouts are the lead's alone to send, and a question past the budget is never passed.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_ai::crew_trial::{Arms, Trial, Trying};
use neue_ai::scores::EVAL_TOOLS as TOOLS;
use neue_ai::traces::Traces;
use neue_core::ai::agent_loop::{BackendEvent, TurnRequest};
use neue_core::ai::chat::{Part, SESSION_JSON, StopReason, ToolUse, Usage};
use neue_core::ai::eval::trials::{self, BUDGET};
use neue_core::ai::eval::{EvalItem, EvalSet, Grader, eval_sets};
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::json::{Element, Object};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use neue_profile::{DataRoot, Scratch};
use scripted::{Model, Round, Ticking, Tools, two};

mod scripted;

const SOUL: &str = "You are Wick, a quiet lamplighter.";

fn set() -> EvalSet {
    eval_sets::by_id(eval_sets::HAND_ODDS).expect("the set")
}

/// The question `asked` is: the longest its set holds, since a set's questions may share their openings.
fn item_of(set: &EvalSet, asked: &str) -> EvalItem {
    let of = set.items.iter().filter(|item| asked.contains(&item.prompt));
    of.max_by_key(|item| item.prompt.len()).expect("one of it").clone()
}

fn key(item: &EvalItem) -> String {
    match &item.grader {
        Grader::Percent { expected, decimals, .. } => {
            format!("ANSWER: {:.*}%", usize::try_from(*decimals).expect("a few"), expected * 100.0)
        }
        other => panic!("no odds: {other:?}"),
    }
}

fn said(words: impl AsRef<str>, usage: Usage) -> BackendEvent {
    BackendEvent::Finished {
        stop: StopReason::End,
        turn: Some(neue_core::ai::chat::ChatTurn::new(
            neue_core::ai::chat::Role::Assistant,
            vec![Part::of_text(words.as_ref())],
            0,
        )),
        usage: Some(usage),
        text: String::new(),
        served: String::new(),
    }
}

fn used(input: i64, output: i64) -> Usage {
    Usage { input, output, ..Usage::default() }
}

/// What each of them was asked, by who it is.
#[derive(Clone, Default)]
struct Room {
    lead: Arc<Mutex<Vec<TurnRequest>>>,
    alone: Arc<Mutex<Vec<TurnRequest>>>,
    scouts: Arc<Mutex<Vec<TurnRequest>>>,
}

/// The last result handed to it, if any.
fn result(request: &TurnRequest) -> Option<String> {
    let parts = request.history.iter().flat_map(|turn| &turn.parts);
    parts.filter_map(|part| if let Part::ToolResult(r) = part { Some(r.content.clone()) } else { None }).next_back()
}

/// Sends `questions` scouts out with the question it was asked, then says the last answer their reports held.
fn lead(questions: usize, usage: Usage) -> Round {
    Box::new(move |request, _, emit| {
        let Some(result) = result(request) else {
            let mut input = Object::default();
            let asked = Element::string(request.history[0].text());
            input.put("questions", Element::Array(vec![asked; questions]));
            let (extra, extra_from) = (None, String::new());
            let call = ToolUse { id: "s1".into(), name: "scouts".into(), input, extra, extra_from };
            let mut event = said("", used(1_000, 50));
            if let BackendEvent::Finished { stop, turn, .. } = &mut event {
                *stop = StopReason::ToolUse;
                turn.as_mut().expect("a turn").parts = vec![Part::ToolUse(call)];
            }
            return emit(event);
        };
        let found = result.rfind("ANSWER: ").map(|at| result[at..].lines().next().unwrap_or_default().to_string());
        emit(said(found.unwrap_or_else(|| "ANSWER: none".into()), usage.clone()))
    })
}

struct Bench {
    folder: Scratch,
    room: Room,
    traces: Traces,
}

impl Bench {
    fn new() -> Self {
        let folder = DataRoot::scratch().expect("a folder");
        let traces = Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1_000))));
        Self { folder, room: Room::default(), traces }
    }

    /// `model` the priced or unpriced one it is asked of; the first loop made is the lead's, the second the one alone.
    fn trying(&self, (provider, model): (&str, &str), lead: impl Fn() -> Round + Send + Sync + 'static) -> Trying {
        let text = format!(r#"{{"id":"c","provider":"{provider}","model":"{model}"}}"#);
        let connection: AiConnection = kotlinx::decode(&text, &SESSION_JSON).expect("a connection");
        let (room, made, stop) = (self.room.clone(), AtomicUsize::new(0), Stop::new());
        let ends = stop.clone();
        let mut names = TOOLS.to_vec();
        names.extend(["edit_deck", "delegate"]);
        Trying {
            sets: vec![set()],
            connection,
            prefs: kotlinx::decode(r#"{"effort":"high"}"#, &SESSION_JSON).expect("settings"),
            who: ("Wick".into(), SOUL.into()),
            models: Box::new(move || {
                let (asked, round): (_, Round) = match made.fetch_add(1, Ordering::SeqCst) {
                    0 => (&room.lead, lead()),
                    1 => (
                        &room.alone,
                        Box::new(|request, _, emit| {
                            let set = set();
                            let item = item_of(&set, &request.history[0].text());
                            let at = set.items.iter().position(|i| i.id == item.id).expect("one of it");
                            let words = if at % 2 == 0 { key(&item) } else { "ANSWER: 1.0%".into() };
                            emit(said(words, used(1_000, 100)))
                        }),
                    ),
                    _ => (
                        &room.scouts,
                        Box::new(|request, _, emit| {
                            let item = item_of(&set(), &request.history[0].text());
                            emit(said(format!("**Found** {}", key(&item)), used(1_000, 100)))
                        }),
                    ),
                };
                Ok(Box::new(Model {
                    rounds: [round].into(),
                    asked: asked.clone(),
                    stop: ends.clone(),
                    own_loop: false,
                }))
            }),
            tools: names.into_iter().map(|n| ToolSpec::new(n, "", Object::default(), ToolGroup::App)).collect(),
            runners: Box::new(|| Box::new(two())),
            traces: self.traces.clone(),
            stop,
            wake: Arc::new(|| {}),
        }
    }
}

fn over(trial: &Trial) -> Arms {
    let since = Instant::now();
    loop {
        if let Some(arms) = trial.over() {
            return arms;
        }
        assert!(since.elapsed() < Duration::from_mins(2), "it never ended");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn passed(arm: &trials::Arm) -> usize {
    arm.items.iter().filter(|item| item.first_pass).count()
}

fn offered(to: &Mutex<Vec<TurnRequest>>) -> Vec<String> {
    let asked = to.lock().expect("asked");
    let mut names: Vec<String> = asked.iter().flat_map(|r| r.tools.iter().map(|t| t.name.clone())).collect();
    names.sort_unstable();
    names.dedup();
    names
}

const PRICED: (&str, &str) = ("anthropic", "claude-haiku-4-5");
const UNPRICED: (&str, &str) = ("custom", "made-up");

#[test]
fn the_scouts_reports_cross_and_the_arms_are_read_as_pairs() {
    let bench = Bench::new();
    let trial = Trial::begin(bench.trying(PRICED, || lead(2, used(1_000, 100)))).expect("begun");
    let (crew, alone) = over(&trial).expect("it ran");
    let n = set().items.len();
    assert_eq!((passed(&crew), passed(&alone)), (n, n.div_ceil(2)), "every answer of the crew's came from its scouts");
    assert_eq!((crew.asked, alone.asked), (i32::try_from(2 * n).expect("a few"), 0));
    let mut look = TOOLS.map(String::from).to_vec();
    look.sort_unstable();
    assert_eq!((offered(&bench.room.alone), offered(&bench.room.scouts)), (look.clone(), look.clone()));
    look.push("scouts".into());
    look.sort_unstable();
    assert_eq!(offered(&bench.room.lead), look);
    // Two scouts at 1,000 and 100 beside the lead's own two rounds: all of it is the crew's.
    let each = |arm: &trials::Arm| arm.dollars.expect("priced") / f64::from(u32::try_from(n).expect("a few"));
    assert!((each(&crew) / each(&alone) - (4_000.0 + 5.0 * 350.0) / (1_000.0 + 5.0 * 100.0)).abs() < 1e-9);
    let r = trials::read(&crew, &alone);
    assert_eq!(r.only, (i32::try_from(n / 2).expect("a few"), 0));
    assert!(!r.crew_words().is_empty());
    // Each is traced as what it is, so that what the trial spent can be told from Test scores' own.
    let root = bench.folder.root();
    let days = root.files("ai/traces").expect("listed");
    let traced: String =
        days.iter().map(|day| String::from_utf8(root.read(day).expect("a day")).expect("text")).collect();
    let of = |words: &str| traced.lines().filter(|line| line.contains(words)).count();
    assert_eq!((of("\"crew-trial\""), of("\"scout\""), of("\"test-scores\"")), (2 * n, 2 * n, 2 * n), "{traced}");
    // A scout is told who sent it and what it is, and its question alone.
    let scouts = bench.room.scouts.lock().expect("asked");
    assert!(scouts[0].system.contains(SOUL) && scouts[0].system.contains("## Your role: scout"));
    assert!(scouts.iter().all(|r| r.history.len() == 1));
    let leads = bench.room.lead.lock().expect("asked");
    let report = result(&leads[1]).expect("the reports");
    assert_eq!((report.matches("Scout asked: ").count(), report.matches("**Found** ").count()), (2, 2), "{report}");
}

#[test]
fn a_question_past_the_budget_is_not_passed_and_what_has_no_price_is_never_free() {
    let bench = Bench::new();
    let trial = Trial::begin(bench.trying(UNPRICED, || lead(9, used(BUDGET, 1)))).expect("begun");
    let (crew, alone) = over(&trial).expect("it ran");
    let n = i32::try_from(set().items.len()).expect("a few");
    assert_eq!((passed(&crew), crew.over_budget, crew.dollars), (0, n, None));
    assert_eq!((alone.over_budget, alone.dollars), (0, None));
    assert_eq!(crew.asked, 3 * n, "three at a time, however many it asked for");
    assert!(crew.items[0].read.starts_with("past the budget ("), "{}", crew.items[0].read);
}

#[test]
fn a_lead_that_gives_no_question_is_told_and_one_whose_scouts_spent_it_sends_no_more() {
    let bench = Bench::new();
    let trial = Trial::begin(bench.trying(UNPRICED, || lead(0, used(10, 1)))).expect("begun");
    let (crew, _) = over(&trial).expect("it ran");
    assert_eq!((crew.asked, passed(&crew)), (0, 0));
    let leads = bench.room.lead.lock().expect("asked");
    assert_eq!(result(&leads[1]).as_deref(), Some("Give each scout a question."));
}

#[test]
fn what_cannot_be_had_is_said_and_one_let_go_of_is_stopped() {
    let bench = Bench::new();
    let none = Trying {
        models: Box::new(|| Err("No key saved for it.".into())),
        ..bench.trying(UNPRICED, || lead(1, used(1, 1)))
    };
    let trial = Trial::begin(none).expect("begun");
    assert_eq!(over(&trial).err().as_deref(), Some("No key saved for it."));
    let (round, waiting) = scripted::hangs(Vec::new());
    let round = Mutex::new(Some(round));
    let hangs = move || round.lock().expect("one").take().expect("one lead");
    let trial = Trial::begin(bench.trying(UNPRICED, hangs)).expect("begun");
    waiting.recv_timeout(Duration::from_mins(1)).expect("asked");
    drop(trial);
    waiting.recv_timeout(Duration::from_mins(1)).expect("it was stopped");
}

/// Without its scouts it measures nothing: it says why, and asks nothing more.
#[test]
fn a_scout_that_cannot_be_sent_ends_it() {
    let bench = Bench::new();
    let mut trying = bench.trying(UNPRICED, || lead(2, used(1, 1)));
    let (makes, made) = (trying.models, AtomicUsize::new(0));
    trying.models =
        Box::new(
            move || {
                if made.fetch_add(1, Ordering::SeqCst) < 2 { makes() } else { Err("No key saved for it.".into()) }
            },
        );
    let trial = Trial::begin(trying).expect("begun");
    assert_eq!(over(&trial).err().as_deref(), Some("No key saved for it."));
    let asked = |of: &Mutex<Vec<TurnRequest>>| of.lock().expect("asked").len();
    assert_eq!((asked(&bench.room.lead), asked(&bench.room.alone)), (1, 0));
}

#[test]
fn nothing_but_a_look_is_answered() {
    let ran: Arc<Mutex<Vec<String>>> = Arc::default();
    let bench = Bench::new();
    let heard = ran.clone();
    let wants = || -> Round {
        Box::new(|request, _, emit| {
            if result(request).is_some() {
                return emit(said("ANSWER: none", used(1, 1)));
            }
            let (extra, extra_from) = (None, String::new());
            let input = Object::default();
            let call = ToolUse { id: "e".into(), name: "edit_deck".into(), input, extra, extra_from };
            let mut event = said("", used(1, 1));
            if let BackendEvent::Finished { stop, turn, .. } = &mut event {
                *stop = StopReason::ToolUse;
                turn.as_mut().expect("a turn").parts = vec![Part::ToolUse(call)];
            }
            emit(event)
        })
    };
    let trying = Trying {
        runners: Box::new(move || {
            let ran = heard.clone();
            Box::new(Tools(Box::new(move |call| {
                ran.lock().expect("ran").push(call.name.clone());
                Ok(neue_core::ai::chat::ToolResult::new(&call.id, &call.name, "2"))
            })))
        }),
        ..bench.trying(UNPRICED, wants)
    };
    over(&Trial::begin(trying).expect("begun")).expect("it ran");
    assert!(ran.lock().expect("ran").is_empty(), "the person's deck is nobody's to edit here");
}
