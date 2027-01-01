//! Ai's own settings pressed as a person presses them: whether it is there, its connection and its limit, what it may do by
//! itself, its name and the brain's switches, and that nothing else of the app writes what is the person's alone.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::ai::{Made, ai, connection, send, window};
use common::window::Window;
use neue_core::ai::wire::unreachable::NoList;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::{AiConnection, AiPrefs, TierCeiling};
use neue_pages::ai::AiState;
use neue_pages::ai::hands;
use neue_pages::ai::setup::{Ran, Ways, secret_name};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_store::secrets::{Seal, Secrets};

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (945, 2100), 2.625);

/// Settings on `topic`, with one connection made and the panel away.
fn on(topic: SettingsTopic) -> (Window, Made) {
    let (mut w, made) = window(DESK);
    w.go(PageId::Settings);
    turn(&mut w, topic);
    (w, made)
}

fn turn(w: &mut Window, topic: SettingsTopic) {
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    if w.has("settings:topics") {
        w.click("settings:topics");
        w.settled();
    }
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.settled();
    w.click(&format!("settings:topic:{place}"));
    w.settled();
}

fn prefs(w: &Window) -> &AiPrefs {
    &w.hands.app.settings().ai
}

fn set(w: &mut Window, change: impl FnOnce(&mut AiPrefs)) {
    w.hands.app.update_settings(|s| change(&mut s.ai));
    w.settled();
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

/// The row of the menu that says `words`, chosen.
fn pick(w: &mut Window, words: &str) {
    let at = w.menu().iter().position(|row| row == words).unwrap_or_else(|| panic!("no {words}: {:?}", w.menu()));
    let menu = w.hands.app.menu.as_ref().expect("a menu");
    let name = format!("menu:{}:{}", menu.name, menu.rows[at].key);
    press(w, &name);
}

/// Connections as a service that can be told how hard to think, and may ask a stronger model.
fn claude(id: &str, model: &str) -> AiConnection {
    AiConnection { provider: "anthropic".into(), label: String::new(), model: model.into(), ..connection(id) }
}

#[test]
fn off_nothing_of_it_is_left_and_what_ran_is_stopped() {
    let (mut w, made) = on(SettingsTopic::Connections);
    press(&mut w, "ai:badge");
    send(&mut w, "Which cards here are limited?");
    assert!(ai(&w).running() && made.0.borrow().stops == 0);
    press(&mut w, "settings:ai:on:off");
    assert!(!prefs(&w).enabled && !ai(&w).running());
    assert!(made.0.borrow().stops == 1, "the run itself was told");
    assert!(w.says("Ai is off, which stopped its answer."), "{:?}", w.said());
    for gone in ["ai:badge", "ai:box", "settings:ai:set-up", "settings:ai:quick"] {
        assert!(!w.has(gone), "{gone}");
    }
    assert!(w.says("Off: nothing of the assistant shows anywhere in the app. Turn it on to set it up."));
    press(&mut w, "settings:ai:on:on");
    assert!(prefs(&w).enabled && w.has("ai:badge"));
    let key = if cfg!(target_os = "macos") { "\u{2318}I" } else { "Ctrl I" };
    assert!(w.mentions(&format!("Ai is on: in the bar, on {key}, beside every page.")), "{:?}", w.said());
    // That it ends what Ai is doing is said where it is turned off (LATER 63).
    assert!(w.mentions("Off stops it and hides every trace of it; what it remembers is kept."), "{:?}", w.said());
}

#[test]
fn its_files_are_shown_in_their_own_folder() {
    let (mut w, _made) = on(SettingsTopic::Memory);
    press(&mut w, "settings:ai:folder");
    let asked = &w.hands.app.asked;
    assert!(matches!(&asked[..], [Ask::Show(path)] if path.ends_with("ai") && path.is_dir()), "{asked:?}");
}

#[test]
fn a_connection_is_chosen_from_those_made_and_changed_in_the_setup() {
    let (mut w, _) = on(SettingsTopic::Connections);
    assert!(!w.has("settings:ai:connection"), "one alone is not a choice");
    let two = AiConnection { label: "Second Lamp".into(), model: String::new(), ..connection("two") };
    set(&mut w, |ai| ai.connections.push(two));
    press(&mut w, "settings:ai:connection");
    assert_eq!(
        (w.menu(), w.chosen()),
        (
            vec!["Paper Lamp \u{b7} paper-lamp-2".to_string(), "Second Lamp".to_string()],
            vec!["Paper Lamp \u{b7} paper-lamp-2".to_string()],
        )
    );
    pick(&mut w, "Second Lamp");
    assert_eq!(prefs(&w).active.as_deref(), Some("two"));
    press(&mut w, "settings:ai:set-up");
    assert!(prefs(&w).panel_open && w.says("Your connections"), "{:?}", w.said());
}

/// A machine nothing is asked of.
struct Nothing;

impl Ways for Nothing {
    fn runs_apps(&self) -> bool {
        false
    }
    fn os(&self) -> neue_core::ai::providers::providers::Os {
        neue_core::ai::providers::providers::Os::Linux
    }
    fn env(&self, _: &str) -> Option<String> {
        None
    }
    fn which(&self, _: &str, _: Option<&str>) -> Option<String> {
        None
    }
    fn run(&self, _: &[&str], _: u64) -> Ran {
        Ran { exit: 1, out: String::new(), err: String::new() }
    }
    fn open_terminal(&self, _: &str) -> bool {
        false
    }
    fn models(
        &self,
        _: &'static neue_core::ai::providers::providers::Provider,
        _: &str,
        _: Option<&str>,
    ) -> Result<Vec<String>, NoList> {
        Ok(Vec::new())
    }
    fn calls_tools(
        &self,
        _: &'static neue_core::ai::providers::providers::Provider,
        _: &str,
        _: &str,
        _: &str,
    ) -> bool {
        false
    }
    fn watches(&self, _: &str) -> Result<String, String> {
        Err("nobody there".into())
    }
}

/// A device's own shutting, which can be told to refuse, and to have lost what it shut with.
#[derive(Clone, Default)]
struct Shut {
    refuses: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
}

impl Seal for Shut {
    fn shut(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok(plain.iter().map(|b| b ^ 0x5a).collect())
    }
    fn open(&self, kept: &[u8]) -> Result<Vec<u8>, String> {
        if self.refuses.load(Ordering::SeqCst) {
            return Err("The device is locked.".into());
        }
        Ok(kept.iter().map(|b| b ^ 0x5a).collect())
    }
    fn lost(&self, _: &[u8]) -> bool {
        self.lost.load(Ordering::SeqCst)
    }
}

#[test]
fn a_connection_forgotten_takes_its_key_with_it_and_one_whose_key_will_not_go_stays() {
    let (mut w, _) = on(SettingsTopic::Connections);
    let root = w.hands.app.folder.clone().expect("a folder");
    let seal = Shut::default();
    let secrets = Secrets::new(root, Some(Box::new(seal.clone())));
    let keys = secrets.clone();
    w.hands.app.with(|ai: &mut AiState, _| ai.reaches(Arc::new(Nothing), Some(keys)));
    set(&mut w, |ai| ai.connections.push(connection("two")));
    for id in ["one", "two"] {
        secrets.put(&secret_name(id), "sk-made-up").expect("kept");
    }
    seal.refuses.store(true, Ordering::SeqCst);
    press(&mut w, "settings:ai:forget");
    assert_eq!(prefs(&w).connections.len(), 2, "its key is still there, so it is too");
    seal.refuses.store(false, Ordering::SeqCst);
    press(&mut w, "settings:ai:forget");
    assert_eq!(prefs(&w).connections.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["two"]);
    assert_eq!((secrets.get(&secret_name("one")), secrets.get(&secret_name("two"))), (None, Some("sk-made-up".into())));
    // A key nobody can open again holds no connection.
    seal.refuses.store(true, Ordering::SeqCst);
    seal.lost.store(true, Ordering::SeqCst);
    press(&mut w, "settings:ai:forget");
    assert!(prefs(&w).connections.is_empty());
    assert!(!w.has("settings:ai:forget") && w.says("Set up"));
}

#[test]
fn how_hard_it_thinks_and_whom_it_may_ask_are_offered_where_the_model_can_be_told() {
    let (mut w, _) = on(SettingsTopic::Connections);
    assert!(!w.says("Thinking") && !w.mentions("Advisor on"));
    set(&mut w, |ai| ai.connections = vec![claude("one", "claude-sonnet-5")]);
    assert!(w.says("Advisor on Anthropic"), "{:?}", w.said());
    press(&mut w, "settings:ai:efforts");
    let efforts = w.menu();
    assert_eq!((efforts[0].as_str(), w.chosen()), ("Default", vec!["Default".to_string()]));
    pick(&mut w, "Extra high");
    assert_eq!(prefs(&w).effort, "xhigh");
    press(&mut w, "settings:ai:advisor");
    assert_eq!(w.chosen(), ["None"]);
    let stronger = w.menu()[1].clone();
    pick(&mut w, &stronger);
    assert_eq!(prefs(&w).connections[0].advisor, stronger);
    assert!(w.mentions(&stronger));
    // It is of the one in use, and of no other.
    set(&mut w, |ai| {
        ai.connections.push(claude("two", "claude-sonnet-5"));
        ai.active = Some("two".into());
    });
    press(&mut w, "settings:ai:advisor");
    pick(&mut w, &stronger);
    press(&mut w, "settings:ai:advisor");
    pick(&mut w, "None");
    let advisors: Vec<&str> = prefs(&w).connections.iter().map(|c| c.advisor.as_str()).collect();
    assert_eq!(advisors, [stronger.as_str(), ""]);
    // One of no more than five is a row.
    set(&mut w, |ai| {
        ai.connections = vec![AiConnection { provider: "openai".into(), ..connection("one") }];
        ai.effort = String::new();
    });
    press(&mut w, "settings:ai:effort:3");
    assert_eq!(prefs(&w).effort, "high");
    press(&mut w, "settings:ai:effort:0");
    assert_eq!(prefs(&w).effort, "");
    for (at, word) in ["folded", "open", "hidden"].into_iter().enumerate().rev() {
        press(&mut w, &format!("settings:ai:reasoning:{at}"));
        assert_eq!(prefs(&w).show_reasoning, word);
    }
}

#[test]
fn each_of_the_three_tiers_is_allowed_asked_first_or_off_and_no_other_changes() {
    let (mut w, _) = on(SettingsTopic::Permissions);
    let now = |w: &Window| {
        let ai = prefs(w);
        let tiers = &ai.tiers;
        (tiers.write.clone(), tiers.destructive.clone(), tiers.outward.clone(), ai.always_allow)
    };
    let of = |write: &str, destructive: &str, outward: &str, always: bool| {
        (write.to_string(), destructive.to_string(), outward.to_string(), always)
    };
    assert_eq!(now(&w), of("allow", "ask", "allow", false));
    let pressed = [
        ("0:1", of("ask", "ask", "allow", false)),
        ("0:2", of("off", "ask", "allow", false)),
        ("0:0", of("allow", "ask", "allow", false)),
        // Deleting allowed is asked no more, and turned off or asked again is allowed no longer.
        ("1:0", of("allow", "ask", "allow", true)),
        ("1:2", of("allow", "off", "allow", false)),
        ("1:0", of("allow", "ask", "allow", true)),
        ("1:1", of("allow", "ask", "allow", false)),
        ("2:2", of("allow", "ask", "off", false)),
        ("2:1", of("allow", "ask", "ask", false)),
    ];
    for (name, expect) in pressed {
        press(&mut w, &format!("settings:ai:tier:{name}"));
        assert_eq!(now(&w), expect, "{name}");
    }
}

#[test]
fn a_connection_s_own_limit_only_makes_a_tier_stricter_and_says_so() {
    let (mut w, _) = on(SettingsTopic::Permissions);
    assert!(w.says("Limit on Paper Lamp") && !w.mentions("With Paper Lamp"));
    press(&mut w, "settings:ai:limit");
    assert_eq!(
        (w.menu(), w.chosen()),
        (["No limit", "Ask me first", "No web", "Read only"].map(String::from).to_vec(), vec!["No limit".to_string()],)
    );
    pick(&mut w, "No web");
    let of = |write: &str, outward: &str, destructive: &str| TierCeiling {
        write: write.into(),
        outward: outward.into(),
        destructive: destructive.into(),
    };
    assert_eq!(prefs(&w).connections[0].ceiling, of("allow", "off", "allow"));
    let notes = |w: &Window| w.said().into_iter().filter(|said| said.starts_with("With ")).collect::<Vec<_>>();
    assert_eq!(notes(&w), ["With Paper Lamp \u{b7} Off"]);
    assert_eq!(prefs(&w).tiers.outward, "allow", "what was chosen stays as it was");
    press(&mut w, "settings:ai:limit");
    pick(&mut w, "Ask me first");
    // Deleting is asked already.
    assert_eq!(notes(&w), ["With Paper Lamp \u{b7} Ask me first"; 2]);
    press(&mut w, "settings:ai:limit");
    pick(&mut w, "Read only");
    assert_eq!(prefs(&w).connections[0].ceiling, of("off", "off", "off"));
    assert_eq!(notes(&w).len(), 3);
    // It is of the one in use, wherever that stands among them, and of no other.
    set(&mut w, |ai| {
        ai.connections.push(connection("two"));
        ai.active = Some("two".into());
    });
    press(&mut w, "settings:ai:limit");
    pick(&mut w, "No web");
    let limits: Vec<TierCeiling> = prefs(&w).connections.iter().map(|c| c.ceiling.clone()).collect();
    assert_eq!(limits, [of("off", "off", "off"), of("allow", "off", "allow")]);
    set(&mut w, |ai| {
        ai.connections.truncate(1);
        ai.active = Some("one".into());
    });
    set(&mut w, |ai| ai.connections[0].ceiling = of("ask", "off", "allow"));
    assert!(w.mentions("Custom"));
    set(&mut w, |ai| ai.connections.clear());
    assert!(!w.mentions("Limit on") && notes(&w).is_empty());
}

#[test]
fn on_a_phone_each_tier_is_a_menu_and_the_whole_row_is_ai_s_switch() {
    let (mut w, _) = window(PHONE);
    w.go(PageId::Settings);
    turn(&mut w, SettingsTopic::Permissions);
    w.tap("settings:ai:tier:1");
    w.settled();
    assert_eq!(
        (w.menu(), w.chosen()),
        (["Allow", "Ask me first", "Off"].map(String::from).to_vec(), vec!["Ask me first".to_string()],)
    );
    pick(&mut w, "Off");
    assert_eq!(prefs(&w).tiers.destructive, "off");
    turn(&mut w, SettingsTopic::Connections);
    w.tap("settings:ai:on:");
    w.settled();
    assert!(!prefs(&w).enabled);
}

#[test]
fn its_name_is_typed_and_given_with_enter_or_its_button_and_never_nothing() {
    let (mut w, _) = on(SettingsTopic::Teaching);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai").expect("a folder");
    root.write("ai/SOUL.md", b"# Ai\n\nYou are Ai, and you like chess.\n").expect("written");
    assert!(!w.has("settings:ai:rename"));
    press(&mut w, "settings:ai:name");
    w.hands.dispatch(Input::Query(" Lantern of a very long name "));
    w.settled();
    assert!(w.has("settings:ai:rename"));
    press(&mut w, "settings:ai:rename");
    assert_eq!(prefs(&w).name, "Lantern of a very long", "no longer than a name may be");
    assert!(!w.has("settings:ai:rename"));
    let soul = String::from_utf8(root.read("ai/SOUL.md").expect("read")).expect("words");
    assert!(soul.contains("You are Lantern of a very long"), "{soul}");
    press(&mut w, "settings:ai:name");
    w.hands.dispatch(Input::Query("  "));
    w.key("enter");
    w.settled();
    assert_eq!(prefs(&w).name, "Lantern of a very long", "nothing is no name");
    w.hands.dispatch(Input::Query("Wick"));
    w.key("enter");
    w.settled();
    assert_eq!((prefs(&w).name.as_str(), w.hands.shell.page()), ("Wick", PageId::Settings));
    // Left without being given, it is still there to give.
    press(&mut w, "settings:ai:name");
    w.typed("s");
    w.click_at((1900.0, 1060.0), Button::Primary);
    w.settled();
    assert!(prefs(&w).name == "Wick" && w.has("settings:ai:rename"));
}

#[test]
fn the_brain_s_switches_change_their_own_setting_alone() {
    let (mut w, _) = on(SettingsTopic::Memory);
    let reads = |w: &Window| {
        let ai = prefs(w);
        [ai.code_proofs, ai.brain_insights, ai.brain_retrieval, ai.sleep_cue_cooling]
    };
    for (at, name) in ["code", "insights", "retrieval", "cooling"].into_iter().enumerate() {
        let mut expect = reads(&w);
        for (way, on) in [("on", true), ("off", false)] {
            press(&mut w, &format!("settings:ai:{name}:{way}"));
            expect[at] = on;
            assert_eq!(reads(&w), expect, "{name} {way}");
        }
    }
}

/// Every file of Rust under `dir`, and its text.
fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source file");
            out.push((path.to_string_lossy().replace('\\', "/"), text));
        }
    }
}

/// Whether Ai is there, its tiers and a connection's limit are written by the person's own controls and nothing else.
#[test]
fn nothing_but_the_person_s_own_controls_writes_what_ai_may_do() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = Vec::new();
    for of in ["neue-pages", "neue-ai", "neue-app", "neue-runs", "neue-host", "neue-android"] {
        sources(&crates.join(of).join("src"), &mut all);
    }
    // What a file brings in for its tests alone stands in a file of its own, in the folder of its name.
    let of_tests: Vec<String> = all
        .iter()
        .flat_map(|(file, text)| {
            let names = text.split("#[cfg(test)]\nmod ").skip(1).filter_map(|rest| rest.split_once(';'));
            let names = names.filter(|(name, _)| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            let folder = file.strip_suffix(".rs").expect("a source");
            names.map(move |(name, _)| format!("{folder}/{name}.rs"))
        })
        .collect();
    all.retain(|(file, _)| !of_tests.contains(file));
    let written = [
        ("ai.enabled = ", &["ai/hands.rs"][..]),
        ("always_allow = ", &["ai/quick.rs", "ai/setup.rs", "rows/assistant.rs"]),
        ("tiers.write = ", &["rows/assistant.rs"]),
        ("tiers.outward = ", &["rows/assistant.rs"]),
        ("tiers.destructive = ", &["rows/assistant.rs"]),
        (".ceiling = ", &["rows/assistant.rs"]),
        ("hands::enable }", &["rows/assistant.rs"]),
        // The first setup's own step, pressed by the person.
        ("hands::enable(", &["neue-pages/src/start.rs"]),
    ];
    for (words, own) in written {
        for (file, text) in &all {
            let mine = own.iter().any(|own| file.ends_with(own));
            if file.ends_with("_tests.rs") {
                continue;
            }
            let shipped = text.split("#[cfg(test)]").next().unwrap_or(text);
            assert!(mine || !shipped.contains(words), "{file} writes {words:?}");
        }
        for own in own {
            assert!(all.iter().any(|(file, text)| file.ends_with(own) && text.contains(words)), "{own} no longer does");
        }
    }
}

#[test]
fn what_the_runs_used_is_read_by_connection_each_time_it_is_opened() {
    let (mut w, _) = on(SettingsTopic::Connections);
    let mut paper = claude("one", "paper-lamp-2");
    paper.label = "Paper Lamp".into();
    let plan = AiConnection { provider: "claude-code".into(), label: String::new(), ..connection("two") };
    set(&mut w, |ai| ai.connections = vec![paper, plan]);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_millis();
    let run = |provider: &str, model: &str, ago: u128| {
        let started = now - ago * 3_600_000;
        format!(
            r#"{{"id":"r","provider":"{provider}","model":"{model}","started":{started},"rounds":[{{}},{{}}],
            "usage":{{"input":1000,"output":200}},"costUsd":1.25}}"#
        )
        .replace('\n', " ")
    };
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/traces").expect("a folder");
    let day = |name: &str, runs: &[String]| {
        root.write(&format!("ai/traces/{name}.jsonl"), runs.join("\n").as_bytes()).expect("written");
    };
    day("2026-01-01", &[run("anthropic", "paper-lamp-2", 30), "{broken".into()]);
    let used = |w: &mut Window, words: &str| {
        turn(w, SettingsTopic::Connections);
        turn(w, SettingsTopic::Runs);
        w.until(words, |w| w.mentions(words));
    };
    used(&mut w, "Paper Lamp: \u{2248} $1.25 this week");
    assert!(w.says("Today: Nothing in the last 24 hours.") && w.mentions("1 run, 2 rounds"), "{:?}", w.said());
    assert!(w.mentions("(a plan): No reading from the plan yet") && w.mentions("an estimate, not the plan's meter"));
    assert!(w.mentions("Spend is never refunded"));
    day("2026-01-02", &[run("anthropic", "paper-lamp-2", 1), run("anthropic", "another", 1)]);
    used(&mut w, "Paper Lamp: \u{2248} $2.50 this week");
    assert!(
        w.mentions("Today: \u{2248} $1.25 in the last 24 hours"),
        "another model's is not this one's: {:?}",
        w.said()
    );
    // What a key paid for in a plan's app is money, beside what the plan had.
    let by_key = run("claude-code", "made-up", 2).replace(r#""costUsd":1.25"#, r#""costUsd":0.75,"byKey":true"#);
    day("2026-01-03", &[run("claude-code", "made-up", 1), by_key.clone()]);
    used(&mut w, "paid by an API key: \u{2248} $0.75 this week");
    assert!(w.mentions("$0.75 in the last 24 hours") && w.mentions("2 this week (1 runs"), "{:?}", w.said());
    let guess = "No API key was named for these, so they are taken for a plan's.";
    assert!(w.mentions(guess), "{:?}", w.said());
    // Where a key paid for all of them, no plan is spoken of.
    day("2026-01-03", &[by_key]);
    turn(&mut w, SettingsTopic::Connections);
    turn(&mut w, SettingsTopic::Runs);
    w.until("no plan", |w| w.mentions("paid by an API key") && !w.mentions("(a plan)") && !w.mentions(guess));
    set(&mut w, |ai| ai.connections.clear());
    used(&mut w, "No connection is set up.");
}

#[test]
fn switched_off_ai_leaves_no_key_in_its_setup() {
    let (mut w, _) = on(SettingsTopic::Connections);
    hands::set_up(&mut w.hands.app, true);
    w.settled();
    for step in ["ai:setup:kind:1", "ai:setup:provider:0", "ai:setup:field:2"] {
        press(&mut w, step);
    }
    w.typed("sk-made-up");
    w.settled();
    assert!(ai(&w).setup_has_key() && w.mentions("\u{2022}"), "{:?}", w.said());
    press(&mut w, "settings:ai:on:off");
    assert!(!ai(&w).setup_has_key() && !w.hides());
    press(&mut w, "settings:ai:on:on");
    assert!(!w.mentions("\u{2022}"), "{:?}", w.said());
}
