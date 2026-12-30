//! Test scores opened as a person opens it: each set's last score and what it means, what a run would spend before it is asked,
//! another connection's scores, and what is measured with no connection at all.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use common::ai::{connection, window};
use common::window::Window;
use neue_core::ai::eval::{self, EvalRun, EvalSet, ItemOutcome, eval_sets, trust_words};
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::exams::{Examines, Exams, Sitting, Told, Trial, Trying};
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::desk::Input;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 6000), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (945, 2100), 2.625);

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    let path = format!("ai/{path}");
    root.create_dir(path.rsplit_once('/').map_or("ai", |(folder, _)| folder)).expect("a folder");
    root.write(&path, text.as_bytes()).expect("written");
}

/// A run of `set` at `at` whose first `missed` items were got wrong.
fn run(set: &EvalSet, of: &str, at: i64, missed: usize) -> EvalRun {
    let item = |(i, item): (usize, &eval::EvalItem)| ItemOutcome {
        id: item.id.clone(),
        passes: i32::from(i >= missed),
        tries: 1,
        first_pass: i >= missed,
        read: if i >= missed { "right".into() } else { "12.0% (expected 34.5%)".into() },
        answer: String::new(),
        ms: 5,
    };
    EvalRun {
        set: set.id.clone(),
        connection: of.into(),
        model: "paper-lamp-2".into(),
        at,
        tries: 1,
        items: set.items.iter().enumerate().map(item).collect(),
        tokens_in: 1_250_000,
        tokens_out: 4_200,
        stopped_early: false,
    }
}

fn odds() -> EvalSet {
    eval_sets::by_id(eval_sets::HAND_ODDS).expect("the set")
}

/// Test scores open once its questions are there, over what `runs` keeps.
fn open(at: (Form, (i32, i32), f32), runs: &[EvalRun]) -> Window {
    let (mut w, _) = window(at);
    if let Some(first) = runs.first() {
        put(&w, &eval::path(&first.connection), &eval::write(runs).expect("json"));
    }
    hands::open_scores(&mut w.hands.app);
    read(&mut w);
    w
}

fn read(w: &mut Window) {
    for _ in 0..12_000 {
        w.settled();
        if w.has("ai:trust:open:0") && !w.mentions("Reading the") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it is still being read: {:?}", w.said());
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

#[test]
fn a_set_says_how_it_did_when_and_on_what_and_opened_out_what_it_missed() {
    let set = odds();
    let all = set.items.len();
    assert_eq!(eval_sets::all()[0].id, set.id, "the first of them");
    // 3 October 2026, a little after noon; the older run is not the one shown.
    let at = 1_791_029_100_000;
    let mut w = open(DESK, &[run(&set, "one", at, 7), run(&set, "one", at - 86_400_000, 0)]);
    assert!(w.says(&set.title) && w.says(&format!("{} of {all}", all - 7)), "{:?}", w.said());
    assert!(w.says("3 Oct \u{b7} paper-lamp-2") && w.says("7 missed") && w.says("Run again") && w.says("Not run"));
    assert!(!w.says(&set.about));
    press(&mut w, "ai:trust:open:0");
    assert!(w.says(&set.about) && w.says("Less") && w.says("right first time"), "{:?}", w.said());
    assert!(w.mentions("1.3M in, 4k out \u{b7} 3 Oct, 12:05 \u{b7} paper-lamp-2"), "{:?}", w.said());
    assert!(w.mentions("answered 12.0%, right is 34.5%") && w.says("and 2 more"));
    press(&mut w, "ai:trust:open:0");
    assert!(!w.says(&set.about) && w.says("7 missed"));
}

#[test]
fn a_run_says_what_it_would_spend_and_is_never_begun_by_one_press() {
    let mut w = open(DESK, &[]);
    let questions = odds().items.len();
    press(&mut w, "ai:trust:run:0");
    assert!(w.mentions(&format!("{questions} questions \u{b7} \u{2248} {}k tokens", questions * 6)), "{:?}", w.said());
    assert!(!w.has("ai:trust:run:0") && w.has("ai:trust:run:1"));
    press(&mut w, "ai:trust:tries:3");
    assert!(w.mentions(&format!("{} questions", questions * 3)));
    press(&mut w, "ai:trust:cancel");
    assert!(w.has("ai:trust:run:0") && !w.has("ai:trust:really"));
    press(&mut w, "ai:trust:run:0");
    press(&mut w, "ai:trust:really");
    assert!(
        w.mentions("Ai cannot work in this window: the app's data folder could not be used") && w.has("ai:trust:run:0"),
        "{:?}",
        w.said()
    );
}

/// Whoever asks the model, by hand: what it is begun with, what it tells next, and whether it was stopped.
#[derive(Default)]
struct Hand {
    begun: Vec<(String, String, i32, usize)>,
    tells: VecDeque<Told>,
    stopped: bool,
    refuses: Option<String>,
    own_loop: bool,
    /// Each trial's connection, who it was told Ai is, and how many tools it had.
    tried: Vec<(String, (String, String), usize)>,
    over: Option<Result<Vec<String>, String>>,
    let_go: usize,
}

#[derive(Clone, Default)]
struct By(Rc<RefCell<Hand>>);

impl Examines for By {
    fn own_loop(&self, _: &AiConnection) -> bool {
        self.0.borrow().own_loop
    }

    fn begin(&mut self, of: Sitting) -> Result<(), String> {
        let mut own = self.0.borrow_mut();
        own.begun.push((of.set.id, of.connection.id, of.tries, of.tools.len()));
        own.refuses.clone().map_or(Ok(()), Err)
    }

    fn next(&mut self) -> Option<Told> {
        self.0.borrow_mut().tells.pop_front()
    }

    fn stop(&mut self) {
        self.0.borrow_mut().stopped = true;
    }

    fn tries(&mut self, of: Trying) -> Result<Box<dyn Trial>, String> {
        let mut own = self.0.borrow_mut();
        own.tried.push((of.connection.id, of.who, of.tools.len()));
        match own.refuses.clone() {
            Some(why) => Err(why),
            None => Ok(Box::new(Tried(self.clone()))),
        }
    }
}

/// A crew tried against one loop, by hand.
struct Tried(By);

impl Trial for Tried {
    fn over(&mut self) -> Option<Result<Vec<String>, String>> {
        self.0.0.borrow_mut().over.take()
    }
}

impl Drop for Tried {
    fn drop(&mut self) {
        self.0.0.borrow_mut().let_go += 1;
    }
}

impl By {
    fn tells(&self, w: &mut Window, told: Told) {
        self.0.borrow_mut().tells.push_back(told);
        w.hands.dispatch(Input::Tick);
        w.settled();
    }
}

fn joined(w: &mut Window) -> By {
    let by = By::default();
    let own = by.clone();
    w.hands.app.with(|exams: &mut Exams, _| exams.asked_by(Box::new(own)));
    by
}

#[test]
fn a_set_is_asked_whatever_is_on_show_stopped_and_kept() {
    let set = odds();
    let mut w = open(DESK, &[]);
    let by = joined(&mut w);
    press(&mut w, "ai:trust:tries:3");
    press(&mut w, "ai:trust:run:0");
    press(&mut w, "ai:trust:really");
    let (id, on, tries, tools) = by.0.borrow().begun[0].clone();
    assert_eq!((id, on, tries), (set.id.clone(), "one".to_string(), 3));
    assert!(tools > 0, "the app's tools go with it");
    let of = |n: usize| format!("{n} of {}", set.items.len());
    assert!(w.says("Asking") && w.says(&of(0)) && !w.has("ai:trust:run:0") && !w.has("ai:trust:really"));
    assert_eq!(w.why_not("ai:trust:run:1").as_deref(), Some("Another set is running"));
    by.tells(&mut w, Told::Graded(4));
    assert!(w.says(&of(4)));
    // The dialog put away, it goes on, and is where it came to when it is opened again.
    press(&mut w, "ai:trust:close");
    by.tells(&mut w, Told::Graded(5));
    hands::open_scores(&mut w.hands.app);
    read(&mut w);
    assert!(w.says(&of(5)) && by.0.borrow().begun.len() == 1);
    press(&mut w, "ai:trust:stop");
    assert!(by.0.borrow().stopped && w.says("Asking"), "it is over when it says so");
    let had = EvalRun { stopped_early: true, ..run(&set, "one", 1_791_029_100_000, 2) };
    by.tells(&mut w, Told::Over(Some(Box::new(had))));
    assert!(!w.says("Asking") && w.says("Run again") && w.says("2 missed"), "{:?}", w.said());
    let root = w.hands.app.folder.clone().expect("a folder");
    let path = format!("ai/{}", eval::path("one"));
    let kept = || eval::read(Some(&String::from_utf8(root.read(&path).expect("kept")).expect("words")));
    assert_eq!(kept().len(), 1);
    // Another beside it; and one of which nothing was graded leaves them as they were.
    for (over, runs) in [(Some(Box::new(run(&set, "one", 1_791_029_200_000, 0))), 2), (None, 2)] {
        press(&mut w, "ai:trust:run:0");
        press(&mut w, "ai:trust:really");
        by.tells(&mut w, Told::Over(over));
        assert_eq!(kept().len(), runs);
    }
    // A log that is there and does not read is never written over.
    root.write(&path, b"[{ lost").expect("written");
    press(&mut w, "ai:trust:run:0");
    press(&mut w, "ai:trust:really");
    by.tells(&mut w, Told::Over(Some(Box::new(run(&set, "one", 1_791_029_300_000, 0)))));
    assert_eq!(root.read(&path).expect("it"), b"[{ lost");
    assert!(w.mentions("could not be read just now, so nothing is written over it"), "{:?}", w.said());
}

#[test]
fn what_cannot_be_asked_says_why_and_nobody_is() {
    let mut w = open(DESK, &[]);
    let by = joined(&mut w);
    let pictures = eval_sets::all().iter().position(|set| set.id == eval_sets::DECKLIST_PICTURES).expect("the set");
    let asks = |w: &mut Window, n: usize| {
        press(w, &format!("ai:trust:run:{n}"));
        press(w, "ai:trust:really");
    };
    w.hands.app.update_settings(|s| s.ai.connections[0].model = "deepseek-chat".into());
    asks(&mut w, pictures);
    assert!(w.mentions("deepseek-chat does not see pictures: run them on a model that does."), "{:?}", w.said());
    by.0.borrow_mut().own_loop = true;
    asks(&mut w, 0);
    assert!(w.mentions("Test scores run on API connections") && by.0.borrow().begun.is_empty());
    *by.0.borrow_mut() = Hand { refuses: Some("No key saved for it.".into()), ..Hand::default() };
    asks(&mut w, 0);
    assert!(w.says("Could not connect to Paper Lamp. No key saved for it.") && w.has("ai:trust:run:0"));
    // Another begun takes what was said of the last one away.
    by.0.borrow_mut().refuses = None;
    asks(&mut w, 0);
    assert!(w.says("Asking") && !w.mentions("Could not connect"));
}

#[test]
fn a_score_is_its_connection_s_own() {
    let set = odds();
    let (mut w, _) = window(DESK);
    let two = AiConnection { label: "Second Lamp".into(), ..connection("two") };
    w.hands.app.update_settings(|s| s.ai.connections.push(two));
    put(&w, &eval::path("two"), &eval::write(&[run(&set, "two", 1_791_029_100_000, 0)]).expect("json"));
    hands::open_scores(&mut w.hands.app);
    read(&mut w);
    let whole = format!("{0} of {0}", set.items.len());
    assert!(!w.says(&whole));
    press(&mut w, "ai:trust:connection");
    assert_eq!(w.menu(), ["Paper Lamp \u{b7} paper-lamp-2", "Second Lamp \u{b7} paper-lamp-2"]);
    press(&mut w, "menu:ai-trust:two");
    w.settled();
    assert!(w.says(&whole) && w.says("Details"), "{:?}", w.said());
    assert_eq!(w.hands.app.settings().ai.active.as_deref(), Some("one"), "only what is read is another's");
}

#[test]
fn what_needs_no_connection_is_there_without_one() {
    let (mut w, _) = window(DESK);
    w.hands.app.update_settings(|s| s.ai.connections.clear());
    w.hands.app.builder.deck_id = None;
    let kept = r#"{"id":"p1","about":"duel","model":"paper-lamp-2","chance":0.7,"happened":true}"#;
    put(&w, "predictions.json", &format!(r#"{{"predictions":[{kept}]}}"#));
    hands::open_scores(&mut w.hands.app);
    for _ in 0..4_000 {
        w.settled();
        if !w.mentions("Reading the") && w.says("paper-lamp-2") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(w.says("Set up a connection first: test scores measure one.") && !w.has("ai:trust:run:0"));
    for title in [
        "The app's own search, on its ladder",
        "Ai's suggestions, against your games",
        "What helps Ai judge your Shootout hands",
        "Ai's predictions, against what happened",
        "Does the brain make Ai play better",
    ] {
        assert!(w.says(title), "{title}: {:?}", w.said());
    }
    assert!(w.says("paper-lamp-2"), "whose predictions they are: {:?}", w.said());
    assert!(w.mentions("Open a saved deck in the builder: its brain is measured here."));
    press(&mut w, "ai:trust:close");
    assert!(!w.has("ai:trust:close"));
}

#[test]
fn on_a_phone_its_foot_is_on_screen_and_a_set_s_run_stands_under_its_title() {
    let mut w = open(PHONE, &[run(&odds(), "one", 1_791_029_100_000, 2)]);
    assert!(w.hands.page.press_at("ai:trust:close").expect("its foot")[3] <= 2_100.0);
    let edge = |name: &str| w.hands.page.press_at(name).expect("it");
    assert!((edge("ai:trust:run:0")[1] - edge("ai:trust:open:0")[1]).abs() < 1.0, "on one line");
    // What a run would spend stands over the way to begin it, which has the width of the screen.
    press(&mut w, "ai:trust:run:0");
    let words =
        w.hands.page.readings().into_iter().find(|r| r.value.contains(" tokens on this connection")).expect("it");
    assert!(words.exact[3] <= w.hands.page.press_at("ai:trust:really").expect("it")[1], "{:?}", words.exact);
}

#[test]
fn the_fact_checker_s_false_alarms_are_counted_as_one_or_as_several() {
    let set = eval_sets::by_id(eval_sets::PLANTED).expect("the set");
    let at = eval_sets::all().iter().position(|one| one.id == set.id).expect("it");
    let alarms = |wrong: &[usize]| {
        let mut one = run(&set, "one", 1_791_029_100_000, 0);
        for i in wrong {
            (one.items[*i].passes, one.items[*i].first_pass) = (0, false);
        }
        one
    };
    let clean: Vec<usize> =
        (0..set.items.len()).filter(|i| trust_words::checker(&set, &alarms(&[*i])).alarms == 1).collect();
    for (wrong, words) in [(&clean[..1], "false alarm"), (&clean[..2], "false alarms")] {
        let mut w = open(DESK, &[alarms(wrong)]);
        press(&mut w, &format!("ai:trust:open:{at}"));
        let said = w.said().iter().any(|said| said.starts_with(&format!("{words} ")));
        assert!(said && w.says(&wrong.len().to_string()), "{words}: {:?}", w.said());
    }
}

#[test]
fn a_crew_is_tried_against_one_loop_shown_and_kept_nowhere() {
    let mut w = open(DESK, &[]);
    let by = joined(&mut w);
    put(&w, "SOUL.md", "You are Wick, a quiet lamplighter.");
    let items: usize = [eval_sets::HAND_ODDS, eval_sets::RULINGS, eval_sets::CARD_TRUTH]
        .map(|id| eval_sets::by_id(id).expect("a set").items.len())
        .iter()
        .sum();
    assert!(w.mentions(&format!("The {items} questions of hand odds")) && w.mentions("up to 3 scouts out at once"));
    assert!(w.mentions("the same 120k tokens"), "{:?}", w.said());
    press(&mut w, "ai:trust:together");
    {
        let own = by.0.borrow();
        let (on, (name, soul), tools) = &own.tried[0];
        assert_eq!((on.as_str(), name), ("one", &w.hands.app.settings().ai.name));
        assert!(soul.contains("a quiet lamplighter") && *tools > 0);
    }
    assert!(w.says("Asking") && !w.has("ai:trust:together") && w.has("ai:trust:run:0"), "a set may be asked beside it");
    by.0.borrow_mut().over = Some(Ok(vec!["Together: 9 of 10.".into(), "Alone: 8 of 10.".into()]));
    w.hands.dispatch(Input::Tick);
    w.settled();
    assert!(w.says("Together: 9 of 10.") && w.says("Alone: 8 of 10.") && w.has("ai:trust:together"), "{:?}", w.said());
    // Put away while it goes on, it stops; and what the last one came to is gone.
    press(&mut w, "ai:trust:together");
    assert_eq!(by.0.borrow().let_go, 1);
    press(&mut w, "ai:trust:close");
    assert_eq!(by.0.borrow().let_go, 2);
    hands::open_scores(&mut w.hands.app);
    read(&mut w);
    assert!(!w.says("Together: 9 of 10."));
    by.0.borrow_mut().refuses = Some("No key saved for it.".into());
    press(&mut w, "ai:trust:together");
    assert!(w.says("It did not run: No key saved for it.") && w.has("ai:trust:together"), "{:?}", w.said());
    by.0.borrow_mut().own_loop = true;
    w.settled();
    press(&mut w, "ai:trust:open:0");
    assert!(w.mentions("API connections only") && !w.has("ai:trust:together"), "{:?}", w.said());
}
