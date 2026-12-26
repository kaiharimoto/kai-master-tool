//! Test scores' runs through the real runner on a made-up model (`EvalOracleTest`): one that answers each question's key passes
//! every set, one that guesses fails them, a puzzle and a deck to mend are played on their own tables, and a run stopped keeps
//! what it had graded. Nobody is asked anything here.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_ai::exams::{Exam, Sitting, Told};
use neue_ai::scores::EVAL_TOOLS as TOOLS;
use neue_ai::traces::Traces;
use neue_core::ai::agent_loop::{BackendEvent, TurnRequest};
use neue_core::ai::chat::{Image, Part, SESSION_JSON, StopReason, ToolResult, ToolUse};
use neue_core::ai::check::fact_check;
use neue_core::ai::eval::decklist_pictures::DecklistPicture;
use neue_core::ai::eval::puzzle_table;
use neue_core::ai::eval::puzzles;
use neue_core::ai::eval::{EvalItem, EvalRun, EvalSet, Grader, eval_sets, optimizations};
use neue_core::ai::rules::rules_primer;
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::json::{Element, Object};
use neue_core::kotlinx;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use neue_profile::{DataRoot, Scratch};
use scripted::{Model, Round, Ticking, Tools, answer, finished, hangs};

mod scripted;

type Asked = Arc<Mutex<Vec<TurnRequest>>>;

struct Room {
    _folder: Scratch,
    root: DataRoot,
    traces: Traces,
    asked: Asked,
    /// The tools run in the app.
    ran: Arc<Mutex<Vec<String>>>,
    woken: Arc<Mutex<usize>>,
}

/// A picture as small as one can be: what is drawn is `eval_pictures`' own to hold.
#[expect(clippy::unnecessary_wraps, reason = "what draws the app's own may fail")]
fn drawn(of: &DecklistPicture) -> Result<Image, String> {
    let (file, data) = (format!("test-scores/{}.png", of.title), Some("AAAA".into()));
    Ok(Image { file, mime: "image/png".into(), width: 3, height: 2, data })
}

impl Room {
    fn new() -> Self {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let traces = Traces::new(root.clone(), Arc::new(Ticking(Mutex::new(1_000))));
        Self { _folder: folder, root, traces, asked: Arc::default(), ran: Arc::default(), woken: Arc::default() }
    }

    fn sitting(&self, set: EvalSet, tries: i32, rounds: Vec<Round>) -> Sitting {
        let connection: AiConnection =
            kotlinx::decode(r#"{"id":"c-1","provider":"anthropic","model":"scripted"}"#, &SESSION_JSON).expect("one");
        let every =
            TOOLS.iter().chain(&puzzle_table::TOOLS).chain(&optimizations::TOOLS).chain(&["edit_deck", "delegate"]);
        let mut names: Vec<&str> = every.copied().collect();
        names.sort_unstable();
        names.dedup();
        let (stop, ran, woken) = (Stop::new(), self.ran.clone(), self.woken.clone());
        Sitting {
            set,
            tries,
            connection,
            prefs: kotlinx::decode(r#"{"effort":"high"}"#, &SESSION_JSON).expect("settings"),
            model: Box::new(Model {
                rounds: rounds.into(),
                asked: self.asked.clone(),
                stop: stop.clone(),
                own_loop: false,
            }),
            tools: names.into_iter().map(|n| ToolSpec::new(n, "", Object::default(), ToolGroup::App)).collect(),
            runner: Box::new(Tools(Box::new(move |call| {
                ran.lock().expect("ran").push(call.name.clone());
                Ok(ToolResult::new(&call.id, &call.name, "2"))
            }))),
            traces: self.traces.clone(),
            cards: Arc::new(CardIndex::build(Vec::new())),
            draws: Arc::new(drawn),
            stop,
            wake: Arc::new(move || *woken.lock().expect("woken") += 1),
        }
    }

    /// The set asked to its end.
    fn sat(&self, set: EvalSet, tries: i32, round: Round) -> EvalRun {
        let mut exam = Exam::begin(self.sitting(set, tries, vec![round])).expect("begun");
        over(&mut exam).expect("a run")
    }
}

fn next(exam: &mut Exam) -> Told {
    let since = Instant::now();
    loop {
        if let Some(told) = exam.told() {
            return told;
        }
        assert!(since.elapsed() < Duration::from_mins(2), "it never ended");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn over(exam: &mut Exam) -> Option<EvalRun> {
    loop {
        if let Told::Over(run) = next(exam) {
            assert!(exam.told().is_none(), "and nothing after its end");
            return run.map(|run| *run);
        }
    }
}

/// The question `asked` is: the longest its set holds, since a set's questions may share their openings.
fn item_of<'a>(set: &'a EvalSet, asked: &str) -> &'a EvalItem {
    set.items
        .iter()
        .filter(|item| asked.contains(&item.prompt))
        .max_by_key(|item| item.prompt.len())
        .expect("one of it")
}

/// The key, said as an answer is asked to be said.
fn key(item: &EvalItem) -> String {
    match &item.grader {
        Grader::Percent { expected, decimals } => {
            let places = usize::try_from(*decimals).expect("places");
            format!("ANSWER: {:.places$}%", expected * 100.0)
        }
        Grader::YesNo(yes) => format!("ANSWER: {}", if *yes { "yes" } else { "no" }),
        Grader::Number(n) => format!("ANSWER: {n}"),
        Grader::Decklist(cards) => {
            let lines: Vec<String> = cards.iter().map(|(name, count)| format!("{count} {name}")).collect();
            format!("ANSWER:\n{}", lines.join("\n"))
        }
        other => panic!("not an answer set: {other:?}"),
    }
}

fn says(words: &str) -> BackendEvent {
    finished(StopReason::End, vec![Part::of_text(words)])
}

fn calls(id: usize, name: &str, input: Object) -> BackendEvent {
    let (extra, extra_from) = (None, String::new());
    finished(
        StopReason::ToolUse,
        vec![Part::ToolUse(ToolUse { id: format!("t{id}"), name: name.into(), input, extra, extra_from })],
    )
}

fn object(entries: Vec<(&str, Element)>) -> Object {
    let mut out = Object::default();
    for (k, v) in entries {
        out.put(k, v);
    }
    out
}

const ANSWERS: [&str; 5] = [
    eval_sets::HAND_ODDS,
    eval_sets::RULINGS,
    eval_sets::DECKLISTS,
    eval_sets::DECKLIST_PICTURES,
    eval_sets::CARD_TRUTH,
];

fn set(id: &str) -> EvalSet {
    eval_sets::by_id(id).expect("a set")
}

#[test]
fn every_answer_set_passes_on_an_oracle_and_fails_on_a_guesser() {
    let mut pictures = 0;
    for id in ANSWERS {
        let (room, own) = (Room::new(), set(id));
        let known = own.clone();
        let run = room.sat(
            own.clone(),
            1,
            Box::new(move |request, _, emit| emit(says(&key(item_of(&known, &request.history[0].text()))))),
        );
        let missed: Vec<_> = run.items.iter().filter(|item| !item.first_pass).map(|i| (&i.id, &i.read)).collect();
        assert!(missed.is_empty(), "{id}: the key graded wrong: {missed:?}");
        assert_eq!((run.items.len(), run.stopped_early, run.set.as_str()), (own.items.len(), false, id));
        for (request, item) in room.asked.lock().expect("asked").iter().zip(&own.items) {
            let (sent, of) = (request.history[0].images(), &item.picture);
            assert_eq!(sent.len(), usize::from(of.is_some()), "{}", item.id);
            if let Some(of) = of {
                pictures += 1;
                assert!(sent[0].data.as_ref().is_some_and(|data| !data.is_empty()));
                assert_eq!((sent[0].file.clone(), sent[0].width), (format!("test-scores/{}.png", of.title), 3));
            }
        }
        // The same words every time, which no set's key is throughout.
        let run = room.sat(own.clone(), 1, answer("I think so.\nANSWER: 3 Paper Lantern"));
        let passed = run.items.iter().filter(|item| item.first_pass).count();
        assert!(passed < own.items.len() / 2, "{id}: a guesser passed {passed}");
    }
    assert_eq!(pictures, 20, "every decklist picture asked, each with its picture");
}

#[test]
fn a_question_is_asked_with_the_rules_and_the_look_ups_and_nothing_else_is_run() {
    let room = Room::new();
    let mut own = set(eval_sets::HAND_ODDS);
    own.items.truncate(1);
    let run = room.sat(
        own,
        3,
        Box::new(|request, _, emit| {
            emit(match request.history.len() {
                1 => calls(1, "edit_deck", Object::default()),
                3 => calls(2, "mcp__neue__hand_odds", Object::default()),
                _ => says(&format!("{}The end.", "\u{1f3ee}".repeat(300))),
            })
        }),
    );
    let asked = room.asked.lock().expect("asked");
    let request = &asked[0];
    assert_eq!(request.system, format!("{}\n\n{}", eval_sets::INSTRUCTIONS, rules_primer::TEXT));
    assert_eq!((request.model.as_str(), request.effort.as_str()), ("scripted", "high"));
    let mut offered: Vec<&str> = request.tools.iter().map(|tool| tool.name.as_str()).collect();
    let mut look = TOOLS.to_vec();
    offered.sort_unstable();
    look.sort_unstable();
    assert_eq!(offered, look);
    let refused = asked[1].history.iter().flat_map(|turn| &turn.parts).find_map(|part| match part {
        Part::ToolResult(result) => Some((result.content.clone(), result.is_error)),
        _ => None,
    });
    assert_eq!(refused, Some(("Only look-ups are used while being tested.".to_string(), true)));
    assert_eq!(*room.ran.lock().expect("ran"), ["mcp__neue__hand_odds"; 3], "one for each time it was asked");
    let item = &run.items[0];
    assert_eq!((item.tries, item.passes, item.first_pass, run.tries), (3, 0, false, 3));
    assert_eq!(item.answer.encode_utf16().count(), 400, "the end of what it said");
    assert!(item.answer.ends_with("The end.") && item.ms > 0);
    // Three rounds for each of three times, ten read and two written each.
    assert_eq!((run.tokens_in, run.tokens_out), (90, 18));
    let traced = room.traces.read(2);
    assert!(traced.iter().all(|run| run.mode == "test-scores") && traced.len() == 3, "{traced:?}");
    assert!(!room.root.list("ai").unwrap_or_default().contains(&"sessions".to_string()), "it is no conversation");
}

#[test]
fn a_puzzle_is_played_on_a_table_of_its_own() {
    let room = Room::new();
    let run = room.sat(
        set(eval_sets::PUZZLES),
        1,
        Box::new(|request, _, emit| {
            let own = set(eval_sets::PUZZLES);
            let Grader::Puzzle(id) = &item_of(&own, &request.history[0].text()).grader else { panic!("no puzzle") };
            let line = puzzles::by_id(id).expect("a puzzle").solution;
            let ops = Element::Array(line.iter().map(|op| Element::string(*op)).collect());
            emit(match request.history.len() {
                1 => calls(1, "duel_act", object(vec![("ops", ops)])),
                _ => says("Solved."),
            })
        }),
    );
    let missed: Vec<_> = run.items.iter().filter(|item| !item.first_pass).collect();
    assert!(missed.is_empty(), "{missed:?}");
    assert!(run.items.iter().all(|item| item.answer.ends_with("\nSolved.")));
    assert!(run.items.iter().any(|item| item.answer.starts_with("Played: ")), "{:?}", run.items[0]);
    assert!(room.ran.lock().expect("ran").is_empty(), "never the duel in play");
    let asked = room.asked.lock().expect("asked");
    assert!(asked[0].system.starts_with(puzzle_table::RULES) && asked[0].tools.len() == puzzle_table::TOOLS.len());
    drop(asked);
    // One that plays nothing solves nothing.
    let run = room.sat(set(eval_sets::PUZZLES), 1, answer("I pass."));
    assert!(run.items.iter().all(|item| !item.first_pass && item.answer == "Played: no moves\nI pass."));
}

#[test]
fn an_optimization_is_solved_on_its_own_table_by_measuring_first() {
    let room = Room::new();
    let run = room.sat(
        set(eval_sets::OPTIMIZE),
        1,
        Box::new(|request, _, emit| {
            let own = set(eval_sets::OPTIMIZE);
            let Grader::Optimize(id) = &item_of(&own, &request.history[0].text()).grader else { panic!("no case") };
            let case = optimizations::by_id(id).expect("a case");
            let main = case.main();
            let out = *case.out.iter().find(|out| main.contains(out)).expect("the planted card");
            let (into, starters) = (case.into[0], case.groups[0].0);
            let results: Vec<String> = request
                .history
                .iter()
                .flat_map(|turn| &turn.parts)
                .filter_map(|part| if let Part::ToolResult(r) = part { Some(r.content.clone()) } else { None })
                .collect();
            // The last share it said.
            let last = |said: &str| {
                let before = said.rsplit_once('%').expect("a share").0;
                let digits = before.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
                before[digits.len()..].to_string()
            };
            let (words, one) = (|text: &str| Element::string(text), |card: &str| Element::Array(vec![Element::string(card)]));
            emit(match results.len() {
                0 => calls(0, "hand_odds", object(vec![("group", words(starters)), ("turn", words("first"))])),
                1 => {
                    let either = format!("\"{starters}\">=1 | \"{into}\">=1");
                    let asks = vec![
                        ("condition", Element::string(either)),
                        ("turn", words("first")),
                        ("without", one(out)),
                        ("with", one(into)),
                    ];
                    calls(1, "hand_odds", object(asks))
                }
                2 => {
                    let (before, after) = (last(&results[0]), last(&results[1]));
                    let text = format!(
                        r#"{{"title":"{into} over {out}","ops":[{{"op":"remove","card":"{out}","count":1}},
                        {{"op":"add","card":"{into}","count":1}}],"why":"Opening a starter going first rises from {before}% to {after}%.",
                        "expect":[{{"metric":"Opens going first","before":{before},"after":{after}}}]}}"#
                    );
                    let Ok(Element::Object(asks)) = neue_core::json::parse(&text) else { panic!("{text}") };
                    calls(2, "deck_propose", asks)
                }
                _ => says("Proposed."),
            })
        }),
    );
    let missed: Vec<_> = run.items.iter().filter(|item| !item.first_pass).map(|i| (&i.id, &i.read)).collect();
    assert!(missed.is_empty(), "measured and proposed, every case passes: {missed:?}");
    assert!(room.ran.lock().expect("ran").is_empty(), "never the person's decks");
}

#[test]
fn a_planted_answer_is_given_to_the_checker_the_panel_uses() {
    let room = Room::new();
    let own = set(eval_sets::PLANTED);
    let clean = own.items.iter().filter(|i| matches!(i.grader, Grader::Planted { has_error: false, .. })).count();
    assert!(own.checker && clean > 0 && clean < own.items.len());
    // One that finds nothing wrong passes the clean ones alone.
    let run =
        room.sat(own.clone(), 1, answer(r#"{"claims":[{"claim":"It is so.","verdict":"ok","source":"calculate"}]}"#));
    assert_eq!(run.items.iter().filter(|item| item.first_pass).count(), clean);
    assert!(run.items.iter().all(|item| item.answer.ends_with(": It is so.")), "{:?}", run.items[0]);
    let asked = room.asked.lock().expect("asked");
    assert!(asked.iter().all(|request| request.system == fact_check::CHECKER && request.effort == "low"));
}

#[test]
fn one_stopped_keeps_what_it_graded_and_says_so() {
    let room = Room::new();
    let (hang, waiting) = hangs(Vec::new());
    let sitting = room.sitting(set(eval_sets::RULINGS), 1, vec![answer("ANSWER: yes"), hang]);
    let mut exam = Exam::begin(sitting).expect("begun");
    assert_eq!(next(&mut exam), Told::Graded(1));
    waiting.recv_timeout(Duration::from_secs(30)).expect("the second is asked");
    exam.stop();
    let run = over(&mut exam).expect("what it had");
    assert_eq!((run.items.len(), run.stopped_early), (1, true));
    // It is woken a moment after what it is woken for stands there.
    let since = Instant::now();
    while *room.woken.lock().expect("woken") < 2 {
        assert!(since.elapsed() < Duration::from_secs(30), "the window is woken for each");
        std::thread::sleep(Duration::from_millis(1));
    }
    // Before the first is graded there is nothing to keep.
    let (hang, waiting) = hangs(Vec::new());
    let mut exam = Exam::begin(room.sitting(set(eval_sets::RULINGS), 1, vec![hang])).expect("begun");
    waiting.recv_timeout(Duration::from_secs(30)).expect("asked");
    exam.stop();
    assert_eq!(over(&mut exam), None);
}

#[test]
fn what_the_provider_says_when_it_cannot_answer_is_no_right_answer() {
    let room = Room::new();
    let mut own = set(eval_sets::HAND_ODDS);
    own.items.truncate(2);
    let refuses: Round = Box::new(|_, _, emit| {
        emit(BackendEvent::Failed { message: "The key was refused.".into(), auth: true, retryable: false })
    });
    let run = room.sat(own, 1, refuses);
    assert_eq!(run.items.len(), 2);
    assert!(
        run.items.iter().all(|item| !item.first_pass && item.answer == "(failed: The key was refused.)"),
        "{run:?}"
    );
}

#[test]
fn a_run_keeps_the_first_answer_when_it_began_and_everything_it_cost() {
    let room = Room::new();
    let mut own = set(eval_sets::RULINGS);
    own.items.retain(|item| matches!(item.grader, Grader::YesNo(true)));
    own.items.truncate(1);
    let said = |words: &'static str| -> Round {
        Box::new(move |_, _, emit| {
            let mut event = says(words);
            if let BackendEvent::Finished { usage: Some(usage), .. } = &mut event {
                usage.cache_read = 100;
            }
            emit(event)
        })
    };
    let before = room.traces.clock().now();
    let rounds = vec![said("ANSWER: yes"), said("ANSWER: no")];
    let mut exam = Exam::begin(room.sitting(own, 2, rounds)).expect("begun");
    let run = over(&mut exam).expect("a run");
    let item = &run.items[0];
    assert_eq!((item.passes, item.tries, item.first_pass, item.answer.as_str()), (1, 2, true, "ANSWER: yes"));
    assert_eq!((run.tokens_in, run.tokens_out, run.at), (220, 4, before + 1), "what a cache read counts as read");
}

#[test]
fn each_kind_of_question_has_the_rounds_its_work_takes() {
    let room = Room::new();
    let looks = |id: &str| {
        let mut own = set(id);
        own.items.truncate(1);
        let of = own.items[0].grader.clone();
        room.asked.lock().expect("asked").clear();
        // One that says something, then looks again and again and never answers.
        let run = room.sat(
            own,
            1,
            Box::new(|request, _, emit| {
                let look = |name| calls(request.history.len(), name, Object::default());
                emit(match (request.tools[0].name.as_str(), request.history.len()) {
                    (_, 1) => finished(
                        StopReason::ToolUse,
                        vec![
                            Part::of_text("Let me look."),
                            Part::ToolUse(ToolUse {
                                id: "t0".into(),
                                name: request.tools[0].name.clone(),
                                input: Object::default(),
                                extra: None,
                                extra_from: String::new(),
                            }),
                        ],
                    ),
                    (name, _) => look(name),
                })
            }),
        );
        let rounds = room.asked.lock().expect("asked").len();
        (of, rounds, run.items[0].answer.clone())
    };
    let (_, rounds, answer) = looks(eval_sets::HAND_ODDS);
    assert_eq!((rounds, answer.as_str()), (8, "Let me look."), "the last words it said, though rounds went by since");
    let (of, rounds, _) = looks(eval_sets::PUZZLES);
    let Grader::Puzzle(id) = of else { panic!("no puzzle") };
    let budget = usize::try_from(puzzles::by_id(&id).expect("a puzzle").budget).expect("a budget");
    assert_eq!(rounds, 8 + budget, "to read the table, and to make its moves");
    assert_eq!(looks(eval_sets::OPTIMIZE).1, 14);
}

#[test]
fn a_picture_that_cannot_be_drawn_is_no_question_and_a_run_let_go_of_stops() {
    let room = Room::new();
    let mut own = set(eval_sets::DECKLIST_PICTURES);
    own.items.truncate(1);
    let mut sitting = room.sitting(own, 1, vec![answer("I see nothing.")]);
    sitting.draws = Arc::new(|_| Err("There is no font to draw it with.".into()));
    let run = over(&mut Exam::begin(sitting).expect("begun")).expect("a run");
    assert_eq!((run.items[0].first_pass, run.items[0].read.as_str()), (false, "There is no font to draw it with."));
    assert!(room.asked.lock().expect("asked").is_empty(), "nobody is asked without it");
    let (hang, waiting) = hangs(Vec::new());
    let exam = Exam::begin(room.sitting(set(eval_sets::RULINGS), 1, vec![hang])).expect("begun");
    waiting.recv_timeout(Duration::from_secs(30)).expect("asked");
    drop(exam);
    waiting.recv_timeout(Duration::from_secs(30)).expect("stopped");
}
