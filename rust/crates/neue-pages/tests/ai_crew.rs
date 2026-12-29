//! A crew's start and the editor of what its agents run on: what is said of each choice, why Start waits, what is typed kept to
//! what may be, and that the person's press begins nothing here and nobody else's could.

use neue_pages_common as common;

use common::ai::{DESK, Made, called, connection, open};
use common::window::Window;
use neue_core::stored::generated::AiPrefs;
use neue_pages::ai::crew::start::{self, Proposal};
use neue_pages::ai::{AiState, Standing};
use neue_pages::builder::Form;
use neue_pages::library;

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2400), 1.0);

fn asked() -> (Window, Made) {
    let (mut w, made) = open(TALL);
    begin(&mut w);
    (w, made)
}

fn begin(w: &mut Window) {
    start::open(&mut w.hands.app, None);
    w.hands.lay_out();
}

/// The row of the menu open whose own name is `row`.
fn pick(w: &mut Window, row: &str) {
    let name = called(w, "menu:").into_iter().find(|name| name.ends_with(&format!(":{row}"))).expect("its row");
    w.click(&name);
}

fn set(w: &mut Window, change: impl FnOnce(&mut AiPrefs)) {
    w.hands.app.update_settings(|s| change(&mut s.ai));
    w.settled();
}

fn write(w: &mut Window, field: &str, words: &str) {
    w.click(field);
    w.typed(words);
    w.hands.lay_out();
}

const WHY: &str = "ai:start:start";

#[test]
fn a_crew_waits_until_it_is_told_what_to_do_within_what() {
    let (mut w, made) = asked();
    assert!(w.says("Start a swarm") && w.mentions("What they may do and spend is yours, set here"));
    assert_eq!(w.why_not(WHY).as_deref(), Some("Say what the swarm should do."));
    assert!(!w.says("Say what the swarm should do."), "nothing is said of a form not yet begun");
    write(&mut w, "ai:start:brief", "Read the newest lists.");
    assert_eq!(w.why_not(WHY), None);
    w.is_set(&[("tm", "Look only"), ("tm", "Minutes"), ("tm", "Ask me"), ("tm", "Start the swarm")]);
    w.click("ai:start:minutes");
    w.key("backspace");
    w.key("backspace");
    w.hands.lay_out();
    assert!(w.says("Say how many minutes it may take."));
    w.typed("9x90000");
    w.hands.lay_out();
    assert!(w.says("9900") && w.says("At most 24 hours."), "four figures and no more: {:?}", w.said());
    for _ in 0..4 {
        w.key("backspace");
    }
    w.typed("\u{6f4}\u{6f5}");
    w.hands.lay_out();
    assert_eq!(w.why_not(WHY), None, "figures of another script are a number too (B1200)");
    for _ in 0..2 {
        w.key("backspace");
    }
    w.typed("9900");
    w.click("ai:start:kind:1");
    write(&mut w, "ai:start:dollars", ",50");
    assert!(w.says("2,50") && w.says("$2.50"), "what is typed stays, and what it comes to is said: {:?}", w.said());
    assert!(w.has("ai:start:dollars") && !w.has("ai:start:minutes"));
    write(&mut w, "ai:start:dollars", "x");
    assert!(w.says("2,50x") && !w.says("$2.50"), "nothing typed is let go of, or guessed at: {:?}", w.said());
    assert!(w.why_not(WHY).is_some(), "a model whose price is unknown has no budget in dollars");
    w.click("ai:start:kind:2");
    assert!(!w.has("ai:start:dollars"));
    w.click("ai:start:kind:0");
    assert_eq!(w.why_not(WHY).as_deref(), Some("At most 24 hours."), "what was typed stays through another kind");
    assert!(made.0.borrow().begun.is_empty());
}

#[test]
fn each_preset_says_what_it_may_do() {
    let (mut w, _) = asked();
    write(&mut w, "ai:start:brief", "Read.");
    let says =
        "Reads the app and nothing else. Never more than Settings \u{203a} Assistant \u{203a} Permissions allows.";
    assert!(w.says(says));
    w.click("ai:start:preset:1");
    assert!(w.mentions("Writes about the open deck and reaches the web") && !w.says(says));
    assert_eq!(w.why_not(WHY).as_deref(), Some("Study this deck needs a saved deck open in the builder."));
    library::save_builder(&mut w.hands.app).expect("saved");
    w.hands.lay_out();
    assert_eq!(w.why_not(WHY), None);
    w.click("ai:start:preset:2");
    assert!(w.mentions("Writes and reaches the web anywhere; asks before deleting."));
    assert!(!w.mentions("without asking you") && w.mentions("you are asked once whether to go on"));
    w.click("ai:start:preset:3");
    assert!(w.mentions("Runs unattended for hours."));
    assert!(w.mentions("to the end of its minutes without asking you") && !w.mentions("you are asked once"));
    // It begins on a night's time and not on the others' half hour, unless the person typed another (B1399).
    assert!(w.says("480"), "{:?}", w.said());
    w.click("ai:start:preset:0");
    assert!(w.says("30"), "{:?}", w.said());
    write(&mut w, "ai:start:minutes", "5");
    w.click("ai:start:preset:3");
    assert!(w.says("305"), "{:?}", w.said());
    w.click("ai:start:kind:2");
    assert_eq!(w.why_not(WHY).as_deref(), Some("Overnight runs to a time you set: choose minutes."));
}

/// The time the person gave their last night wins over the 480; the half hour the dialog used to leave there is not theirs (B1399).
#[test]
fn overnight_begins_on_the_last_nights_time() {
    for (kept, shown) in [(200, "200"), (30, "480")] {
        let (mut w, _) = open(TALL);
        let root = w.hands.app.folder.clone().expect("a folder");
        root.create_dir("ai/run").expect("made");
        root.write("ai/run/start-minutes.json", format!(r#"{{"overnight":{kept}}}"#).as_bytes()).expect("written");
        begin(&mut w);
        w.click("ai:start:preset:3");
        assert!(w.says(shown), "after {kept}: {:?}", w.said());
        w.click("ai:start:preset:2");
        assert!(w.says("30") && !w.says(shown), "after {kept}: {:?}", w.said());
    }
}

#[test]
fn start_begins_nothing_where_nobody_runs_them_and_says_so() {
    let (mut w, made) = asked();
    write(&mut w, "ai:start:brief", "Read.");
    w.click(WHY);
    assert!(w.says("This window keeps nothing, so no swarm can run in it."), "{:?}", w.said());
    assert!(w.says("Read.") && w.has(WHY), "what was written stays");
    let root = w.hands.app.folder.as_ref().expect("a folder");
    assert!(root.read("ai/run/routes-seen.json").is_err(), "nothing was begun, so nothing was seen begun");
    assert!(made.0.borrow().begun.is_empty());
    w.hands
        .app
        .with(|ai: &mut AiState, _| ai.stand(Standing { working: Some("Reading".into()), ..Standing::default() }));
    w.hands.lay_out();
    assert_eq!(w.why_not(WHY).as_deref(), Some("Wait for the answer under way."));
    assert!(w.says("Wait for the answer under way."), "in words, where a finger has no hover: {:?}", w.said());
    set(&mut w, |ai| ai.connections.clear());
    assert_eq!(w.why_not(WHY).as_deref(), Some("Set up a connection first."));
    assert!(w.says("None set up\u{2026}") || w.says("None set up"), "{:?}", w.said());
    assert!(w.says("Reading what each resolves to\u{2026}"));
    w.click("ai:start:cancel");
    assert!(!w.has(WHY));
}

#[test]
fn what_ai_proposes_only_fills_it_in() {
    let (mut w, made) = open(TALL);
    let proposal =
        Proposal { brief: "Read three lists.".into(), preset: "overnight".into(), minutes: None, dollars: Some(3.5) };
    start::open(&mut w.hands.app, Some(proposal));
    w.hands.lay_out();
    assert!(w.says("Ai proposes a swarm") && w.says("Read three lists.") && w.says("$3.50"));
    w.is_set(&[("tm", "Overnight"), ("tm", "Dollars"), ("tm", "Off")]);
    assert!(made.0.borrow().begun.is_empty());
    w.click("ai:start:cancel");
    let proposal = Proposal { preset: "made-up".into(), minutes: Some(12), dollars: Some(3.0), ..Proposal::default() };
    start::open(&mut w.hands.app, Some(proposal));
    w.hands.lay_out();
    w.is_set(&[("tm", "Look only"), ("tm", "Minutes")]);
    assert!(w.says("12"));
}

#[test]
fn nothing_from_outside_and_effects_are_the_person_s() {
    let (mut w, _) = asked();
    assert!(w.mentions("Off: it may read outside as its preset"));
    w.click("ai:start:inside:0");
    assert!(w.mentions("No web, no rulings or community lists"));
    w.click("ai:start:inside:1");
    assert!(w.mentions("Off: it may read outside"));
    assert!(w.mentions("It asks in the Questions tray") && !w.has("ai:start:cards"));
    w.click("ai:start:effects:2");
    assert!(w.mentions("It writes no card effects"));
    w.click("ai:start:effects:0");
    assert!(w.mentions("without asking you first. The swarm asks;"));
    write(&mut w, "ai:start:cards", "1a234");
    assert!(w.says("123") && w.mentions("without asking you first \u{2014} up to 123 cards, "), "{:?}", w.said());
}

#[test]
fn who_orchestrates_is_the_panel_s_and_is_changed_here_too() {
    let (mut w, _) = asked();
    set(&mut w, |ai| {
        let mut second = connection("two");
        (second.label, second.model) = ("Tin Lamp".into(), "tin-lamp-1".into());
        ai.connections.push(second);
    });
    w.click("ai:quick:connection");
    assert_eq!(w.menu(), ["Paper Lamp \u{b7} paper-lamp-2", "Tin Lamp \u{b7} tin-lamp-1"]);
    pick(&mut w, "two");
    assert_eq!(w.hands.app.settings().ai.active.as_deref(), Some("two"));
    w.settled();
    assert!(w.says("tin-lamp-1"), "its model's field follows: {:?}", w.said());
    write(&mut w, "ai:quick:typed", "-b");
    w.click("ai:quick:use");
    assert_eq!(w.hands.app.settings().ai.connection().map(|c| c.model.as_str()), Some("tin-lamp-1-b"));
    w.click("ai:quick:typed");
    w.typed("c");
    w.key("enter");
    assert_eq!(w.hands.app.settings().ai.connection().map(|c| c.model.as_str()), Some("tin-lamp-1-bc"));
    assert!(w.says("Orchestrator's model \u{b7} OpenAI-compatible") || w.mentions("Orchestrator's model \u{b7} "));
}

#[test]
fn what_agents_run_on_is_edited_a_role_at_a_time() {
    let (mut w, _) = asked();
    set(&mut w, |ai| {
        let mut second = connection("two");
        (second.label, second.model) = ("Tin Lamp".into(), "tin-lamp-1".into());
        ai.connections.push(second);
    });
    assert!(w.says("Scouts: paper-lamp-2 \u{b7} price unknown") && !w.has("agents:route:on:scout"));
    w.click("ai:start:agents");
    assert_eq!(w.menu(), ["Same as the panel", "Balanced", "Best", "Cheapest", "Your own"]);
    assert_eq!(w.chosen(), ["Same as the panel"]);
    pick(&mut w, "custom");
    w.hands.lay_out();
    assert!(w.says("Workers (agents that write)") && w.says("its own model on the panel's connection"));
    w.click("agents:route:on:scout");
    assert_eq!(w.menu(), ["The panel's", "Paper Lamp", "Tin Lamp"]);
    pick(&mut w, "two");
    w.hands.lay_out();
    assert!(w.says("Scouts: tin-lamp-1 \u{b7} price unknown"), "{:?}", w.said());
    let ai = |w: &Window| w.hands.app.settings().ai.clone();
    assert_eq!(ai(&w).route_connections.0, [("scout".to_string(), "two".to_string())]);
    assert!(
        ai(&w).routes.roles.0.iter().all(|(_, route)| route.connection.is_empty()),
        "a connection is this device's own"
    );
    w.click("agents:route:kind:scout");
    assert_eq!(w.menu(), ["Its own model", "A model of its list"], "no families but Claude's");
    pick(&mut w, "pinned");
    w.hands.lay_out();
    write(&mut w, "agents:route:id:scout", "tin-lamp-mini");
    assert!(w.says("Scouts: tin-lamp-mini \u{b7} price unknown"));
    w.key("enter");
    w.click("agents:route:thinks:scout");
    assert_eq!(w.menu().len(), 6);
    pick(&mut w, "low");
    w.hands.lay_out();
    assert!(w.says("tin-lamp-mini on connection 'two', thinking low"), "{:?}", w.said());
    w.click("agents:route:on:scout");
    pick(&mut w, "one");
    w.hands.lay_out();
    assert!(!w.has("agents:route:id:scout") && w.says("its own model on connection 'one', thinking low"));
    w.click("agents:route:kind:scout");
    pick(&mut w, "pinned");
    w.hands.lay_out();
    assert!(w.has("agents:route:id:scout"));
    w.click("ai:start:cancel");
    begin(&mut w);
    assert!(!w.has("agents:route:id:scout"), "a model never typed was never chosen");
    set(&mut w, |ai| ai.connections[0].provider = "anthropic".into());
    w.click("agents:route:kind:worker");
    assert_eq!(w.menu()[1..3], ["Newest Haiku".to_string(), "Newest Sonnet".to_string()]);
    pick(&mut w, "haiku");
    w.hands.lay_out();
    let why = w.why_not(WHY).expect("it waits");
    assert!(why.starts_with("The workers' model: The models Paper Lamp offers could not be read"), "{why}");
}

#[test]
fn a_model_that_moved_since_the_last_start_is_said() {
    let (mut w, _) = open(DESK);
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir("ai/run").expect("a folder");
    let seen = r#"{"look-only":{"scout":"old-lamp","worker":"paper-lamp-2"},"study":{"worker":"older"}}"#;
    root.write("ai/run/routes-seen.json", seen.as_bytes()).expect("kept");
    start::open(&mut w.hands.app, None);
    w.hands.lay_out();
    let said = "Changed since you last started this: scouts now run on paper-lamp-2, not old-lamp.";
    let all: Vec<String> = w.hands.page.readings().into_iter().map(|r| r.value).collect();
    assert!(all.iter().any(|s| s == said) && !all.iter().any(|s| s.contains("not older")), "{all:?}");
}
