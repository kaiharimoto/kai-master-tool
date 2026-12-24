//! Heavy Swarm on screen: its settings, the card a campaign is started from and the advisor's journal. A campaign's log is
//! read and never written here; only the person's own press agrees or taps, and nothing starts, keeps or undoes yet.

mod common;

use common::ai::{Made, called, connection, open};
use common::window::Window;
use neue_core::ai::feedback;
use neue_core::ai::swarm::keep::keep_journal::{self, JournalEntry, JournalOutcome};
use neue_core::ai::swarm::swarm_paths;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_pages::ai::swarm::{journal, start};
use neue_pages::builder::Form;
use neue_pages::library;
use neue_pages::shell::PageId;

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2400), 1.0);
const SWARM: [&str; 5] =
    ["Study a line", "Campaigns", "Keep the computer awake", "Start when you log in", "The advisor's journal"];

fn write(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("kept");
}

fn kept(w: &Window, path: &str) -> String {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    String::from_utf8(root.read(path).expect("kept")).expect("words")
}

/// Ticks until `done`, since what is kept is read on threads of their own.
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

fn set(w: &mut Window, change: impl FnOnce(&mut AiPrefs)) {
    w.hands.app.update_settings(|s| change(&mut s.ai));
    w.settled();
}

fn window() -> (Window, Made) {
    let (mut w, made) = open(TALL);
    library::save_builder(&mut w.hands.app).expect("saved");
    (w, made)
}

/// Ai's memory in Settings, as it is opened.
fn memory(w: &mut Window) {
    w.go(PageId::Settings);
    let topic = SettingsTopic::Memory;
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
}

fn campaign(w: &Window, id: &str, deck: &str, name: &str, log: &[&str]) {
    let of = format!(r#"{{"id":"{id}","name":"{name}","deck":"{deck}","profile":{{}},"warnAt":10.0}}"#);
    write(w, &format!("ai/{}", swarm_paths::campaign(id)), &of);
    write(w, &format!("ai/{}", swarm_paths::log(id)), &format!("{}\n", log.join("\n")));
}

#[test]
fn heavy_swarm_s_settings_stand_only_while_it_is_on() {
    let (mut w, _) = window();
    memory(&mut w);
    let stands =
        |w: &Window| SWARM.iter().filter(|row| w.hands.page.targets(&format!("settings:row:{row}")).len() == 1).count();
    assert_eq!(stands(&w), 0);
    assert!(w.mentions("Off, nothing of it runs."));
    w.click("settings:swarm:heavy:on");
    assert!(w.hands.app.settings().ai.heavy_swarm);
    assert_eq!(stands(&w), SWARM.len());
    w.click("settings:swarm:line");
    assert!(w.mentions("A unit of Heavy Swarm"), "{:?}", w.said());
    w.click("settings:swarm:heavy:off");
    assert_eq!((w.hands.app.settings().ai.heavy_swarm, stands(&w)), (false, 0));
}

#[test]
fn a_campaign_says_what_its_log_says() {
    let (mut w, _) = window();
    let now = library::now();
    let deck = w.hands.app.builder.deck_id.clone().expect("saved");
    let spent = format!(r#"{{"n":2,"at":{now},"kind":"spent","unit":"u1","dollars":12.5}}"#);
    let long_ago = r#"{"n":1,"at":1000,"kind":"spent","unit":"u0","dollars":99.0}"#;
    campaign(&w, "a", "elsewhere", "Lantern", &[long_ago, &spent, "half a li"]);
    campaign(
        &w,
        "b",
        "elsewhere",
        "Paused one",
        &[&format!(r#"{{"n":1,"at":{now},"kind":"paused","why":"HTTP 404"}}"#)],
    );
    campaign(&w, "c", "elsewhere", "Over", &[&format!(r#"{{"n":1,"at":{now},"kind":"stopped"}}"#)]);
    set(&mut w, |ai| ai.heavy_swarm = true);
    memory(&mut w);
    until(&mut w, |w| w.mentions("Lantern:"));
    assert!(
        w.says("Lantern: running \u{b7} 0 running \u{b7} 0 ended \u{b7} Today: $12.5, over your $10 line"),
        "{:?}",
        w.said()
    );
    assert!(w.mentions("Paused one: paused") && !w.mentions("Over:"));
    assert!(w.has("settings:swarm:pause:a") && w.has("settings:swarm:go:b") && !w.has("settings:swarm:stop:c"));
    let before = kept(&w, &format!("ai/{}", swarm_paths::log("a")));
    for press in ["settings:swarm:pause:a", "settings:swarm:go:b", "settings:swarm:stop:a"] {
        w.click(press);
        assert!(w.mentions("A campaign of Heavy Swarm"));
    }
    assert_eq!(kept(&w, &format!("ai/{}", swarm_paths::log("a"))), before, "nothing is written");
    // Another on the same deck is not offered.
    assert!(w.has("settings:swarm:start"));
    campaign(&w, "d", &deck, "Here", &[]);
    w.go(PageId::Builder);
    memory(&mut w);
    until(&mut w, |w| w.mentions("Here:"));
    assert!(!w.has("settings:swarm:start"));
}

fn on(id: &str, provider: &str) -> AiConnection {
    AiConnection { id: id.into(), label: id.to_uppercase(), provider: provider.into(), ..connection(id) }
}

fn card(connections: Vec<AiConnection>) -> (Window, Made) {
    let (mut w, made) = window();
    set(&mut w, |ai| {
        ai.active = connections.first().map(|c| c.id.clone());
        ai.connections = connections;
    });
    start::open(&mut w.hands.app);
    w.hands.lay_out();
    (w, made)
}

const START: &str = "ai:campaign:start";

#[test]
fn a_campaign_is_started_by_the_person_who_says_who_decides_and_who_writes() {
    let (mut w, made) = card(vec![on("a", "anthropic"), on("b", "openai")]);
    assert!(w.mentions("The advisor keeps or undoes what the swarm writes without asking you."));
    assert!(w.says("Spending: a warning past $150 a day. Nothing stops on it."));
    assert_eq!(w.why_not(START), None);
    w.click("ai:campaign:only:0:1");
    w.click("ai:campaign:up:0:1");
    assert!(!w.has("ai:campaign:model:0:1") && w.has("ai:campaign:model:0:0"), "only what is on has a model");
    w.click("ai:campaign:on:0:0");
    assert_eq!(w.why_not(START).as_deref(), Some("Turn on a connection that decides"));
    w.click("ai:campaign:on:0:0");
    for i in 0..2 {
        if w.has(&format!("ai:campaign:model:1:{i}")) {
            w.click(&format!("ai:campaign:on:1:{i}"));
        }
    }
    assert_eq!(w.why_not(START).as_deref(), Some("Turn on a connection that writes"));
    w.click("ai:campaign:on:1:1");
    assert_eq!(w.why_not(START), None);
    w.click(START);
    assert!(w.mentions("A campaign of Heavy Swarm"));
    assert!(made.0.borrow().begun.is_empty(), "nothing is begun");
    let root = w.hands.app.folder.as_ref().expect("a folder");
    assert!(root.list(&format!("ai/{}", swarm_paths::ROOT)).unwrap_or_default().is_empty(), "and nothing kept");
    w.click("ai:campaign:cancel");
    assert!(!w.has(START));
}

#[test]
fn a_campaign_waits_for_a_connection_and_a_deck() {
    let (w, _) = card(Vec::new());
    assert_eq!(w.why_not(START).as_deref(), Some("Set up a connection first"));
    let (mut w, _) = open(TALL);
    w.hands.app.builder.deck_id = None;
    start::open(&mut w.hands.app);
    w.hands.lay_out();
    assert!(!w.has(START), "a deck not kept is studied by nothing");
}

#[test]
fn a_campaign_s_card_keeps_its_footer_on_a_phone() {
    let (mut w, _) = open((Form::Phone { tall: true }, (1080, 2400), 3.0));
    library::save_builder(&mut w.hands.app).expect("saved");
    start::open(&mut w.hands.app);
    w.settled();
    let (_, y) = w.at(START);
    assert!(y < 2400.0, "{y}");
}

fn decided(n: i32, at: i64, outcome: JournalOutcome) -> JournalEntry {
    let entry = JournalEntry::new(n, at, "one", &format!("d{n}"), outcome);
    JournalEntry { title: format!("Draft {n}"), ..entry }
}

fn journal(w: &mut Window, entries: &[JournalEntry]) {
    let lines: Vec<String> = entries.iter().map(|e| keep_journal::line(e).expect("a line")).collect();
    write(w, &format!("ai/{}", swarm_paths::journal("one")), &format!("{}\n", lines.join("\n")));
    journal::open(&mut w.hands.app);
    w.settled();
}

/// `SwarmDialogTest.theJournalOpensWhenTheHolderIsBuiltAfterTheDialogFirstDrew`: nothing of Heavy Swarm was made when the window
/// first drew, and the journal asked for opens all the same.
#[test]
fn the_journal_opens_when_the_holder_is_built_after_the_dialog_first_drew() {
    let (mut w, _) = window();
    assert!(!w.says("The advisor's journal"));
    set(&mut w, |ai| ai.heavy_swarm = true);
    memory(&mut w);
    w.click("settings:swarm:journal");
    assert!(w.has("ai:journal:close"));
    until(&mut w, |w| w.mentions("Nothing decided yet."));
    w.click("ai:journal:close");
    assert!(!w.has("ai:journal:close"));
}

#[test]
fn each_decision_says_who_made_it_and_what_may_be_done_with_it() {
    let (mut w, _) = window();
    let kept = JournalEntry {
        sure: 4,
        same_model: true,
        outside: vec!["web".into()],
        reasons: (1..=5).map(|i| format!("Reason {i}")).collect(),
        ..decided(1, 10, JournalOutcome::Kept)
    };
    let refused = JournalEntry { why: "Too thin".into(), ..decided(2, 30, JournalOutcome::Refused) };
    journal(&mut w, &[kept, refused, decided(3, 20, JournalOutcome::Undone), decided(4, 5, JournalOutcome::Waiting)]);
    until(&mut w, |w| w.mentions("Draft 1"));
    assert!(w.says("1 kept \u{b7} 1 undone \u{b7} 0 held \u{b7} 1 refused \u{b7} 0 waiting"), "{:?}", w.said());
    let said = w.said();
    let place = |title: &str| said.iter().position(|s| s.contains(title)).expect("drawn");
    assert!(place("2. Draft 2") < place("3. Draft 3") && place("3. Draft 3") < place("1. Draft 1"), "the newest first");
    assert!(
        w.mentions("judged by the model that wrote it") && w.mentions("read from outside") && w.mentions("sure 4/5")
    );
    assert!(w.mentions("Reason 4") && !w.mentions("Reason 5"), "four reasons and no more");
    assert!(w.says("Your words: Too thin"));
    assert!(!w.mentions("Draft 4"), "what waits is no decision");
    let has = |of: &str| (1..5).filter(|n| w.has(&format!("ai:journal:{of}:{n}:one"))).collect::<Vec<_>>();
    assert_eq!((has("undo"), has("keep"), has("agree")), (vec![1], vec![3], vec![1, 2, 3]));
}

#[test]
fn agreeing_and_tapping_are_kept_and_nothing_else_is() {
    let (mut w, _) = window();
    journal(&mut w, &[decided(1, 10, JournalOutcome::Kept)]);
    until(&mut w, |w| w.mentions("Draft 1"));
    let path = format!("ai/{}", swarm_paths::journal("one"));
    let before = self::kept(&w, &path);
    w.click("ai:journal:undo:1:one");
    assert!(w.mentions("Undoing what the advisor kept"));
    assert_eq!(self::kept(&w, &path), before);
    w.click("ai:journal:agree:1:one");
    assert!(w.says("Marked as looked at."));
    let all = keep_journal::read(Some(&self::kept(&w, &path)));
    assert_eq!((all.len(), all[1].agrees, all[1].n), (2, Some(1), 2));
    w.click("ai:journal:good:1:one");
    assert!(w.says("Marked good."));
    w.click("ai:journal:bad:1:one");
    assert!(w.says("Marked not good."));
    let taps = self::kept(&w, &format!("ai/{}", feedback::FILE));
    let taps = feedback::read(Some(&taps));
    let said: Vec<(&str, &str)> = taps.iter().map(|tap| (tap.target.as_str(), tap.kind.as_str())).collect();
    let target = feedback::swarm("one", 1);
    assert_eq!(said, [(target.as_str(), feedback::GOOD), (target.as_str(), feedback::NOT_GOOD)]);
}

#[test]
fn what_is_held_is_shown_whatever_its_age_and_what_is_not_is_counted() {
    let (mut w, _) = window();
    let of = |n: i32| decided(n, i64::from(n), if n == 1 { JournalOutcome::Held } else { JournalOutcome::Refused });
    let entries: Vec<JournalEntry> = (1..=205).map(of).collect();
    journal(&mut w, &entries);
    until(&mut w, |w| w.mentions("Draft 205"));
    assert!(w.says("4 older decisions are not shown."), "{:?}", w.said());
    let at = |n: i32| called(&w, &format!("ai:journal:agree:{n}:one")).len();
    assert_eq!((at(6), at(5), at(1)), (1, 0, 1));
}

#[test]
fn a_press_is_of_the_decision_it_was_drawn_on() {
    let (mut w, _) = window();
    journal(&mut w, &[decided(1, 10, JournalOutcome::Kept)]);
    until(&mut w, |w| w.mentions("Draft 1"));
    // Another campaign's own first decision, newer than it.
    let other =
        JournalEntry { campaign: "two".into(), title: "Another's".into(), ..decided(1, 20, JournalOutcome::Kept) };
    let path = format!("ai/{}", swarm_paths::journal("two"));
    write(&w, &path, &format!("{}\n", keep_journal::line(&other).expect("a line")));
    w.click("ai:journal:agree:1:one");
    until(&mut w, |w| w.mentions("Another's"));
    w.click("ai:journal:agree:1:one");
    let mine = keep_journal::read(Some(&self::kept(&w, &format!("ai/{}", swarm_paths::journal("one")))));
    assert_eq!((mine.len(), keep_journal::read(Some(&self::kept(&w, &path))).len()), (3, 1), "never the one above it");
}

#[test]
fn a_line_cut_short_costs_itself_alone() {
    let (mut w, _) = window();
    let line = keep_journal::line(&decided(1, 10, JournalOutcome::Kept)).expect("a line");
    let path = format!("ai/{}", swarm_paths::journal("one"));
    write(&w, &path, &format!("{line}\n{{\"n\":2,\"at"));
    journal::open(&mut w.hands.app);
    until(&mut w, |w| w.mentions("Draft 1"));
    w.click("ai:journal:agree:1:one");
    let all = keep_journal::read(Some(&self::kept(&w, &path)));
    assert_eq!(all.iter().filter(|e| e.agrees == Some(1)).count(), 1, "the agreement is on a line of its own");
}
