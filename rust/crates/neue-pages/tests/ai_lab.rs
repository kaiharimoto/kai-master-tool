//! The harness lab on screen: its settings and the person's pick. The budget is what the person typed and nothing else's to
//! change; a pick is one tap's, the sides never named, and nothing reaches the guide from here yet.

mod common;

use common::ai::{Made, called, open};
use common::window::Window;
use neue_core::ai::lab::lab_judge::Pick;
use neue_core::ai::lab::lab_log::{self, LabEvent};
use neue_core::ai::lab::lab_trial::LabPaths;
use neue_core::ai::{ai_settings, ai_tools};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlinx;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::LabPrefs;
use neue_pages::builder::Form;
use neue_pages::shell::PageId;
use serde_json::Value;

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2400), 1.0);
const RUN: &str = "settings:lab:run";
const RUN_DOLLARS: &str = "settings:lab:run-dollars";
const ALL: &str = "settings:lab:all";

fn write(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("kept");
}

fn kept(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    Some(String::from_utf8(root.read(path).ok()?).expect("words"))
}

/// Ticks until `done`, since the lab is read on a thread of its own.
fn until(w: &mut Window, done: impl Fn(&Window) -> bool) {
    for _ in 0..600 {
        w.settled();
        if done(w) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it never came: {:?}", w.said());
}

/// The made-up trial the studio's pictures are of, in the window's folder.
fn trial(w: &Window, name: &str) {
    let text =
        std::fs::read_to_string(common::folder().join("../ai").join(format!("{name}.talk.json"))).expect("the talk");
    let talk: Value = serde_json::from_str(&text).expect("json");
    for (path, text) in talk["files"].as_object().expect("files") {
        write(w, path, text.as_str().expect("a text"));
    }
}

/// Ai's runs in Settings, as they are opened.
fn runs(w: &mut Window) {
    w.go(PageId::Builder);
    w.go(PageId::Settings);
    let topic = SettingsTopic::Runs;
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
}

fn shown() -> (Window, Made) {
    let (mut w, made) = open(TALL);
    runs(&mut w);
    (w, made)
}

fn lab(w: &Window) -> LabPrefs {
    w.hands.app.settings().lab.clone()
}

fn wipe(w: &mut Window, many: usize) {
    for _ in 0..many {
        w.key("backspace");
    }
    w.hands.lay_out();
}

#[test]
fn trials_are_allowed_by_the_person_alone_and_nothing_runs() {
    let (mut w, made) = shown();
    assert!(!lab(&w).allowed && w.says("Nothing running"));
    let before = lab(&w);
    w.click("settings:lab:allow:on");
    assert!(lab(&w).allowed);
    w.click("settings:lab:allow:off");
    assert_eq!(lab(&w), before);
    assert!(made.0.borrow().begun.is_empty());
    // `LabLawTest.aiCanNeitherStartReadNorGradeATrial`.
    assert!(ai_settings::INTERNAL.contains(&"lab"));
    assert!(
        ai_tools::all()
            .iter()
            .all(|tool| !tool.name.split('_').any(|part| part == "lab") && !tool.name.contains("trial"))
    );
    let named = |action: &DeskAction| action.name().split('_').any(|part| ["LAB", "LABS", "TRIAL"].contains(&part));
    assert!(!DeskAction::ENTRIES.iter().any(named));
}

#[test]
fn the_budget_is_kept_as_enter_is_pressed_or_the_field_is_left() {
    let (mut w, _) = shown();
    assert!(w.says("8") && w.says("2.00") && w.says("60") && w.says("10.00") && w.says("20.00"));
    w.click(RUN);
    wipe(&mut w, 1);
    w.typed("1x2");
    assert_eq!(lab(&w).run_tokens, 8_000_000, "nothing is kept while it is typed");
    w.key("enter");
    assert_eq!(lab(&w).run_tokens, 12_000_000);
    w.typed("345");
    w.click(RUN_DOLLARS);
    assert_eq!(lab(&w).run_tokens, 1_234_000_000, "four figures, kept as the next is pressed");
    wipe(&mut w, 4);
    w.typed("a3.5");
    w.click("settings:lab:allow:on");
    assert_eq!((lab(&w).run_cents, lab(&w).allowed), (350, true), "one press never costs the other");
    w.hands.lay_out();
    assert!(w.says("3.50"), "said as money is once it is kept: {:?}", w.said());
    w.click(ALL);
    wipe(&mut w, 5);
    w.typed(".");
    w.go(PageId::Builder);
    assert_eq!(lab(&w).total_cents, 2_000, "no number leaves it as it was");
    runs(&mut w);
    assert!(w.says("20.00"));
    w.click(ALL);
    wipe(&mut w, 5);
    w.typed("5");
    w.go(PageId::Builder);
    assert_eq!(lab(&w).total_cents, 500, "a page left keeps what was typed");
}

#[test]
fn a_slash_typed_in_the_budget_is_not_the_search() {
    let (mut w, _) = shown();
    w.click(RUN);
    w.key("slash");
    w.typed("7");
    w.key("enter");
    assert_eq!(lab(&w).run_tokens, 87_000_000);
    w.click("settings:find");
    w.typed("lab");
    assert!(w.has("settings:result:0"));
}

#[test]
fn what_was_spent_is_read_from_its_own_record() {
    let (mut w, _) = shown();
    write(&w, "lab/spend.json", r#"{"date":"2001-01-01","tokens":9,"cents":9.9,"allTokens":5,"allCents":123.9}"#);
    runs(&mut w);
    until(&mut w, |w| w.says("Spent in all: 1.23 of 20.00 dollars"));
    assert!(w.says("Spent today: 0.0 M tokens, 0.00 dollars"), "another day's is not today's");
}

fn asked(name: &str) -> Window {
    let (mut w, _) = shown();
    trial(&w, name);
    runs(&mut w);
    until(&mut w, |w| w.says("Trial paper"));
    w
}

fn picks(w: &Window) -> Vec<Pick> {
    let text = kept(w, "lab/trials/paper/picks.json").expect("picks");
    kotlinx::decode(&text, &LabPaths::JSON).expect("picks")
}

const COMPARE: &str = "settings:lab:compare:paper";

#[test]
fn a_pair_is_picked_by_one_tap_and_its_ways_are_never_named() {
    let mut w = asked("lab");
    assert!(w.mentions("baseline and short: 2 pairs of books for you to compare."));
    w.click(COMPARE);
    assert!(w.says("Which book teaches better?") && w.says("Pair 1") && w.mentions("2 to compare."));
    let over: Vec<String> = w.said().into_iter().skip_while(|said| said != "Which book teaches better?").collect();
    assert!(!over.iter().any(|said| said.contains("baseline") || said.contains("short")), "{over:?}");
    w.click("ai:lab:read");
    assert!(w.mentions("Reading two books side by side"));
    w.click("ai:lab:reads:left");
    w.click("ai:lab:why");
    w.typed("Clearer");
    // Not now is kept, and the same pair stays with what was said of it.
    w.click("ai:lab:later");
    assert_eq!((picks(&w)[0].chosen.clone(), picks(&w)[0].why.as_str()), (None, "Clearer"));
    assert!(w.says("Pair 1") && w.says("Clearer"));
    w.click("ai:lab:right");
    let first = picks(&w)[0].clone();
    assert_eq!((first.pair, first.chosen.as_ref(), first.reads.as_ref()), (0, Some(&first.right), Some(&first.left)));
    assert!(w.says("Pair 2") && !w.says("Clearer"), "the next is asked of afresh: {:?}", w.said());
    w.click("ai:lab:left");
    let all = picks(&w);
    assert_eq!((all.len(), all[1].reads.clone(), all[1].why.as_str()), (2, None, ""));
    assert!(w.mentions("Every pair of this trial is picked."));
    let log: Vec<LabEvent> = lab_log::read(kept(&w, "lab/log.jsonl").as_deref());
    let said: Vec<(&str, &str)> = log.iter().map(|e| (e.run.as_str(), e.words.as_str())).collect();
    assert_eq!(said, [("pair 0", "not now"), ("pair 0", "a book chosen"), ("pair 1", "a book chosen")]);
    // The books chosen offer the chapters their runs wrote, never the one they were handed.
    until(&mut w, |w| called(w, "ai:lab:keep:").len() == 4);
    assert!(!w.says("The old start"));
    let keep = called(&w, "ai:lab:keep:")[0].clone();
    w.click(&keep);
    assert!(w.mentions("A trial's chapter in your guide"));
    assert_eq!(kept(&w, "lab/kept.jsonl"), None, "nothing reaches the guide yet");
    w.click("ai:lab:close");
    assert!(!w.has(COMPARE) && w.says("picked \u{b7} paper \u{b7} pair 1 \u{b7} a book chosen"));
}

#[test]
fn picks_that_do_not_read_are_never_written_over() {
    let mut w = asked("lab");
    let path = "lab/trials/paper/picks.json";
    write(&w, path, "[{\"pair\":0,\"le");
    w.click(COMPARE);
    w.click("ai:lab:left");
    assert!(w.mentions("Your pick could not be kept") && w.says("Pair 1"));
    assert_eq!(kept(&w, path).as_deref(), Some("[{\"pair\":0,\"le"));
}

#[test]
fn a_chapter_kept_already_says_so() {
    let mut w = asked("lab-picked");
    w.click(COMPARE);
    assert!(w.says("Pair 2") && w.mentions("1 to compare."));
    assert_eq!(called(&w, "ai:lab:keep:"), ["ai:lab:keep:01-short:Going second, short"]);
    assert!(w.has("ai:lab:undo:01-short:What to side") && w.says("Kept"));
}

#[test]
fn a_run_that_does_not_count_makes_no_pair() {
    let (mut w, _) = shown();
    trial(&w, "lab");
    let run = "lab/trials/paper/runs/02-short/run.json";
    let text = kept(&w, run).expect("a run").replace("\"done\"", "\"void\"");
    write(&w, run, &text);
    write(&w, "lab/trials/torn/trial.json", "{\"id\":");
    runs(&mut w);
    until(&mut w, |w| w.says("Trial paper"));
    assert!(w.mentions(": 1 pairs of books"), "{:?}", w.said());
}
