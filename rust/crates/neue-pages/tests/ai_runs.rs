//! What Ai runs by itself, in Settings: what each kind of agent runs on, how a sleep with Ai runs, and the schedules, which are
//! paused, deleted and said yes to by the person's press alone (`RunSettings`).

use neue_pages_common as common;

use common::ai::connection;
use common::crews::{Acts, TALL, choose, desk, until};
use common::window::Window;
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::crew::schedules::{DAY, Schedule};
use neue_core::ai::tool_tiers::ASK;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::crews::Standing;
use neue_pages::shell::PageId;

fn window() -> (Window, Acts) {
    let (mut w, _, acts) = desk(TALL);
    w.hands.app.update_settings(|s| {
        let on = |id: &str| AiConnection { id: id.into(), label: id.to_uppercase(), ..connection(id) };
        s.ai.connections = vec![on("a"), on("b")];
        s.ai.active = Some("a".into());
    });
    (w, acts)
}

fn runs(w: &mut Window) {
    w.go(PageId::Settings);
    let topic = SettingsTopic::Runs;
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
}

fn profile() -> RunProfile {
    run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None)
}

fn schedule(id: &str, (here, runs, paused): (bool, bool, bool)) -> Standing {
    let schedule = Schedule {
        version: 1,
        id: id.into(),
        brief: format!("{id} {}", "x".repeat(90)),
        profile: profile(),
        every_minutes: DAY,
        desk: "d".into(),
        desk_name: if id == "far" { "Attic".into() } else { String::new() },
        created_at: 1,
        paused,
        last_run: 0,
        last_conversation: String::new(),
    };
    Standing { schedule, here, runs }
}

/// What was asked so far, once there is any of it.
fn asked(w: &mut Window, acts: &Acts) -> Vec<String> {
    let all = std::cell::RefCell::new(Vec::new());
    until(w, "it is asked", |_| {
        all.borrow_mut().extend(acts.done());
        !all.borrow().is_empty()
    });
    all.into_inner()
}

#[test]
fn a_schedule_says_where_it_runs_and_waits_for_a_yes_of_the_person_s() {
    let (mut w, acts) = window();
    runs(&mut w);
    until(&mut w, "none", |w| w.says("None yet."));
    acts.changes(|kept| {
        kept.schedules = vec![
            schedule("near", (true, true, false)),
            schedule("changed", (true, false, true)),
            schedule("far", (false, false, false)),
            schedule("nowhere", (false, false, false)),
        ];
    });
    until(&mut w, "they are read again by themselves", |w| w.mentions("near xx"));
    let said = w.said();
    let line = |id: &str| said.iter().find(|s| s.starts_with(&format!("{id} x"))).cloned().unwrap_or_default();
    let budget = profile().budget.words();
    let name = profile().name;
    let brief = format!("near {}", "x".repeat(75));
    assert_eq!(line("near"), format!("{brief} \u{b7} every day \u{b7} '{name}', {budget}"));
    assert!(line("changed").ends_with(" \u{b7} changed on another device: confirm again to run it \u{b7} paused"));
    assert!(line("far").ends_with(" \u{b7} made on Attic, runs there"), "{}", line("far"));
    assert!(line("nowhere").ends_with(" \u{b7} made on another computer, runs there"));
    let has = |of: &str| {
        ["near", "changed", "far", "nowhere"]
            .into_iter()
            .filter(|id| w.has(&format!("settings:schedule:{of}:{id}")))
            .collect::<Vec<_>>()
    };
    assert_eq!(has("confirm"), ["changed"]);
    assert_eq!(has("resume"), ["changed"]);
    assert_eq!(has("here"), ["far", "nowhere"]);
    assert_eq!(has("pause").len() + has("delete").len(), 7);
    acts.done();
    for (press, does) in [
        ("confirm:changed", "confirm changed"),
        ("resume:changed", "pause changed false"),
        ("pause:far", "pause far true"),
        ("here:far", "take over far for This computer"),
        ("delete:near", "delete near"),
    ] {
        w.click(&format!("settings:schedule:{press}"));
        assert_eq!(asked(&mut w, &acts), [does]);
    }
    acts.at(|kept| kept.refuses = Some("The disk is full.".into()));
    w.click("settings:schedule:delete:near");
    until(&mut w, "why is said", |w| w.mentions("The disk is full."));
}

#[test]
fn a_sleep_with_ai_runs_as_the_person_chose() {
    let (mut w, _) = window();
    runs(&mut w);
    assert!(
        w.says("10 min \u{b7} merges and distils \u{b7} on the panel's connection, thinking medium"),
        "{:?}",
        w.said()
    );
    for (menu, words) in
        [("minutes", "30 min"), ("dollars", "At most $0.50"), ("connection", "B"), ("thinks", "Thinking high")]
    {
        w.click(&format!("settings:sleep:{menu}"));
        choose(&mut w, words);
        w.settled();
    }
    w.click("settings:sleep:does:2");
    let ai = &w.hands.app.settings().ai;
    assert_eq!((ai.sleep.minutes, ai.sleep.merges, ai.sleep.distils), (30, false, true));
    assert!((ai.sleep.dollars - 0.5).abs() < 1e-9);
    assert_eq!((ai.sleep_connection.as_str(), ai.sleep.connection.as_str()), ("b", ""), "this device's own alone");
    assert!(w.says("30 min, at most $0.50 \u{b7} distils \u{b7} on B, thinking high"), "{:?}", w.said());
    // One chosen elsewhere keeps its place among them.
    w.hands.app.update_settings(|s| s.ai.sleep.minutes = 45);
    w.settled();
    w.click("settings:sleep:minutes");
    let all = w.menu();
    let place = |of: &str| all.iter().position(|row| row == of);
    assert!(place("30 min") < place("45 min") && place("45 min") < place("60 min"), "{all:?}");
}

#[test]
fn each_kind_of_agent_runs_on_what_the_person_sets_by_hand() {
    let (mut w, acts) = window();
    runs(&mut w);
    assert!(!w.has("agents:route:on:scout"));
    acts.at(|kept| kept.models = vec!["paper-lamp-3".into()]);
    acts.done();
    w.click("settings:ai:agents");
    choose(&mut w, "Your own");
    w.settled();
    assert_eq!(asked(&mut w, &acts), ["models a"], "the panel's is asked once for them all");
    w.click("agents:route:kind:scout");
    choose(&mut w, "A model of its list");
    until(&mut w, "its list", |w| w.has("agents:route:model:scout"));
    w.click("agents:route:model:scout");
    choose(&mut w, "paper-lamp-3");
    w.settled();
    let route =
        |w: &Window| w.hands.app.settings().ai.routes.roles.0.iter().find(|(r, _)| r == "scout").map(|r| r.1.clone());
    assert_eq!(route(&w).expect("set").model, "paper-lamp-3");
    // Where a connection cannot say, a model is typed.
    acts.at(|kept| kept.models = Vec::new());
    w.click("agents:route:on:scout");
    choose(&mut w, "B");
    w.settled();
    assert_eq!(asked(&mut w, &acts), ["models b"]);
    w.click("agents:route:kind:scout");
    choose(&mut w, "A model of its list");
    w.settled();
    w.click("agents:route:id:scout");
    w.typed("moth-1");
    w.settled();
    assert_eq!(route(&w).expect("set").model, "moth-1");
    let own = &w.hands.app.settings().ai.route_connections.0;
    assert!(own.contains(&("scout".into(), "b".into())), "the connection is this device's: {own:?}");
    assert!(route(&w).expect("set").connection.is_empty());
}
