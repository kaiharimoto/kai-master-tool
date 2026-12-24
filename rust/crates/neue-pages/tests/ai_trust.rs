//! Test scores opened as a person opens it: each set's last score and what it means, what a run would spend before it is asked,
//! another connection's scores, and what is measured with no connection at all.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

mod common;

use common::ai::{connection, window};
use common::window::Window;
use neue_core::ai::eval::{self, EvalRun, EvalSet, ItemOutcome, eval_sets, trust_words};
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::hands;
use neue_pages::builder::Form;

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
    for _ in 0..4_000 {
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
    assert!(w.mentions("Asking a model the questions is not in this version yet"));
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
