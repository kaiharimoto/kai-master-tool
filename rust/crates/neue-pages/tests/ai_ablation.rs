//! Test scores' Shootout section: it reads what was kept for the deck and target Shootout is on, says what a run costs before
//! one, and begins none but by the person's own two presses.

mod common;

use common::ai::{DESK, connection, open};
use common::shootout::{Ask, demo};
use common::window::Window;
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::teach::judge_ablation::{self, AblationLog, HANDS, Run, Variant};
use neue_kit::kit::Kit;
use neue_kit::layout::Node;
use neue_pages::ai::ablation;
use neue_pages::library;
use neue_pages::shell::{After, App, Dialog};
use neue_pages::shootout::{Shootouts, View};

/// The section where its dialog will have it, the eleventh.
struct Scores;

impl Dialog for Scores {
    fn title(&self, _: &App) -> String {
        "Test scores".to_string()
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        Some(ablation::draw(kit, app, 11))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        assert!(ablation::chose(app, name), "{name}");
        After::Stays
    }
}

/// The section over the builder's deck with this many hands judged by the person.
fn over(answers: usize) -> (Window, String) {
    let (mut w, _) = open(DESK);
    let app = &mut w.hands.app;
    library::save_builder(app).expect("saved");
    let deck = app.builder.deck_id.clone().expect("a deck");
    demo(app, &deck, None, &Ask::of(answers, View::Setup));
    (w, deck)
}

fn opened(w: &mut Window) {
    ablation::read(&mut w.hands.app);
    w.hands.app.open_dialog(Scores);
    w.hands.lay_out();
}

/// A run as a model might answer: everything right but a few, and more wrong without each piece.
fn kept(w: &Window, deck: &str, failed: i32, model: Option<&str>) {
    let s = w.hands.app.held::<Shootouts>().expect("Shootout");
    let held = judge_ablation::pick(&s.log.as_ref().expect("a log").trials, HANDS).expect("enough");
    let wrong = |v| if v == Variant::Full { 4 } else { 9 };
    let said = held.iter().enumerate().flat_map(|(i, t)| {
        Variant::ENTRIES.map(|v| {
            let mut said = judge_ablation::said(t, v, t.answer.as_deref(), t.prefer.as_deref(), Some(0.8));
            said.agrees = i >= wrong(v);
            said
        })
    });
    let run = Run {
        id: "a1".into(),
        at: 1,
        model: model.map(str::to_string),
        connection: Some("Paper Lamp".into()),
        hands: held.iter().map(|t| t.id.clone()).collect(),
        said: said.collect(),
        failed,
        deck_print: None,
    };
    let log = AblationLog { version: 1, deck: deck.into(), opponent: None, runs: vec![run] };
    let root = w.hands.app.folder.as_ref().expect("a folder");
    let path = shootout_paths::ablation(deck, None);
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(&path, judge_ablation::encode(&log).expect("written").as_bytes()).expect("kept");
}

#[test]
fn it_waits_for_a_deck_and_for_enough_blind_answers() {
    let (mut w, _) = open(DESK);
    opened(&mut w);
    assert!(w.says("11") && w.says("What helps Ai judge your Shootout hands"));
    assert!(w.says("Open Shootout on a saved deck: this is measured on its hands.") && !w.has("ai:ablation:run"));
    let (mut w, _) = over(20);
    opened(&mut w);
    assert!(w.mentions("deck \u{b7} the deck alone: your 20 newest blind answers held out, each judged by Ai"));
    assert!(w.says("Not run yet."));
    let why = w.why_not("ai:ablation:run").expect("too few");
    assert!(
        why.starts_with("It needs ") && why.ends_with(" more of your blind answers on this deck and target first."),
        "{why}"
    );
    assert!(ablation::chose(&mut w.hands.app, "ai:ablation:run") && !ablation::chose(&mut w.hands.app, "ai:send"));
    w.hands.lay_out();
    assert!(!w.has("ai:ablation:really"), "a run that cannot begin is not asked about");
}

#[test]
fn a_run_says_its_cost_and_begins_by_the_person_s_second_press_alone() {
    let (mut w, _) = over(60);
    opened(&mut w);
    assert_eq!(w.why_not("ai:ablation:run"), None);
    w.click("ai:ablation:run");
    assert!(w.says("80 judged hands, about 400k tokens.") && !w.has("ai:ablation:run"));
    w.is_set(&[("tm", "Run it"), ("t", "Cancel")]);
    w.click("ai:ablation:cancel");
    assert!(w.has("ai:ablation:run") && !w.mentions("tokens"));
    w.click("ai:ablation:run");
    w.click("ai:ablation:really");
    assert!(
        w.mentions("Judging your Shootout hands again asks a model, and this window was given no way to one.")
            && w.has("ai:ablation:run")
    );
    w.click("ai:ablation:run");
    opened(&mut w);
    assert!(!w.mentions("tokens"), "opened again it asks afresh");
}

#[test]
fn what_was_kept_is_read_for_the_deck_it_was_kept_for() {
    let (mut w, deck) = over(60);
    kept(&w, &deck, 2, Some("paper-lamp-2"));
    opened(&mut w);
    assert!(w.says("paper-lamp-2, 20 hands, 2 answers failed"), "{:?}", w.said());
    assert!(!w.says("Not run yet."));
    let words = |v: Variant| v.words().to_string();
    let rows: Vec<String> = w.said().into_iter().filter(|s| s.contains(" of 20 within a step")).collect();
    assert_eq!(rows.len(), 4);
    assert!(rows[0].starts_with(&words(Variant::Full)) && rows[0].contains("16 of 20"));
    assert!(rows[1].starts_with(&words(Variant::NoRubric)) && rows[1].contains("11 of 20"));
    let set = w.set();
    assert!(set.iter().any(|s| s.starts_with("tm") && s.contains("16 of 20")), "everything stands out: {set:?}");
    assert!(!set.iter().any(|s| s.starts_with("tm") && s.contains("11 of 20")));
    kept(&w, &deck, 0, Some(" "));
    opened(&mut w);
    assert!(w.says("Paper Lamp, 20 hands"), "a blank model is said by its connection");
    w.hands.app.with(|s: &mut Shootouts, _| s.deck_id = Some("another".into()));
    w.hands.lay_out();
    assert!(w.says("Not run yet."), "another deck's run is not this one's");
}

#[test]
fn a_connection_that_reads_the_disk_is_refused() {
    let (mut w, _) = over(60);
    w.hands.app.update_settings(|s| {
        s.ai.connections = vec![connection("one")];
        s.ai.connections[0].provider = "codex".into();
    });
    opened(&mut w);
    let why = w.why_not("ai:ablation:run").expect("refused");
    assert!(why.starts_with("Is it better? does not run on Codex"), "{why}");
}
