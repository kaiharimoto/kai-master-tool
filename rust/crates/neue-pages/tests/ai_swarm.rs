//! Heavy Swarm on screen: its settings, the card a campaign is started from and the advisor's journal. A campaign's log is
//! read and never written by the page; only the person's own press agrees, taps, starts, keeps or undoes.

use neue_pages_common as common;

use common::ai::{Made, called, connection, open};
use common::crews::{Acts, choose, over};
use common::window::Window;
use neue_core::ai::crew::crew_review::EntryChange;
use neue_core::ai::feedback;
use neue_core::ai::playbook::playbook::{Kind, Play};
use neue_core::ai::swarm::keep::draft::{self, Draft, Who};
use neue_core::ai::swarm::keep::keep_journal::{self, DecidedBy, JournalEntry, JournalOutcome};
use neue_core::ai::swarm::swarm_paths;
use neue_core::kotlinx;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::{AiConnection, AiPrefs, PrepDoc, TestGame};
use neue_pages::ai::swarm::{campaigns, journal, start};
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
    w.until("it came", done);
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
    w.click("settings:swarm:heavy:off");
    assert_eq!((w.hands.app.settings().ai.heavy_swarm, stands(&w)), (false, 0));
}

/// What was asked so far, once there is any of it.
fn asked(w: &mut Window, acts: &Acts) -> Vec<String> {
    let all = std::cell::RefCell::new(Vec::new());
    until(w, |_| {
        all.borrow_mut().extend(acts.done());
        !all.borrow().is_empty()
    });
    all.into_inner()
}

#[test]
fn each_press_of_its_settings_is_asked_of_whatever_runs_it() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    let deck = w.hands.app.builder.deck_id.clone().expect("saved");
    memory(&mut w);
    acts.done();
    w.click("settings:swarm:heavy:on");
    assert_eq!(asked(&mut w, &acts), ["switched true true"], "and it knows by then that it is on");
    w.click("settings:swarm:line");
    assert_eq!(asked(&mut w, &acts), [format!("line {deck}")]);
    acts.changes(|kept| kept.last = "Kept: a line of lanterns".into());
    until(&mut w, |w| w.says("Kept: a line of lanterns"));
    w.click("settings:swarm:awake:on");
    assert_eq!(asked(&mut w, &acts), ["awake true"]);
    assert!(w.hands.app.settings().ai.swarm_keep_awake);
    acts.changes(|kept| kept.refuses = Some("The system would not say.".into()));
    until(&mut w, |w| w.says("The system would not say."));
    // Said to be so by whoever asked the system, and never by the press.
    w.click("settings:swarm:login:on");
    assert_eq!(asked(&mut w, &acts), ["login true"]);
    assert!(!w.hands.app.settings().ai.swarm_login_start);
    w.hands.app.update_settings(|s| s.ai.swarm_login_start = true);
    w.settled();
    w.click("settings:swarm:login:off");
    assert_eq!(asked(&mut w, &acts), ["login false"]);
    let let_go = "The system did not let go of it.";
    until(&mut w, |w| w.hands.app.notes.said().map(neue_pages::shell::Note::words) == Some(let_go));
    w.click("settings:swarm:heavy:off");
    assert_eq!(asked(&mut w, &acts), ["switched false false"]);
}

#[test]
fn a_campaign_says_what_its_log_says() {
    // What was spent is said of the day it was spent on.
    common::said::in_one_day(|| {
        let (mut w, _) = window();
        let acts = over(&mut w);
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
        // Twenty drafts held for the person in each: only the one that runs waits for their review.
        for (id, n) in ["a", "b"].into_iter().flat_map(|id| (1..=20).map(move |n| (id, n))) {
            let of = format!(r#"{{"id":"d{n}","campaign":"{id}","resource":"playbook:elsewhere","state":"held"}}"#);
            write(&w, &format!("ai/{}", swarm_paths::draft(id, &format!("d{n}"))), &of);
        }
        set(&mut w, |ai| ai.heavy_swarm = true);
        memory(&mut w);
        until(&mut w, |w| w.mentions("Lantern:"));
        let review = "Waiting for you: 20 drafts to review";
        assert_eq!(w.said().iter().filter(|words| *words == review).count(), 1, "{:?}", w.said());
        assert!(
            w.says("Lantern: running \u{b7} 0 running \u{b7} 0 ended \u{b7} Today: $12.5, over your $10 line"),
            "{:?}",
            w.said()
        );
        assert!(w.mentions("Paused one: paused") && !w.mentions("Over:"));
        assert!(w.has("settings:swarm:pause:a") && w.has("settings:swarm:go:b") && !w.has("settings:swarm:stop:c"));
        acts.done();
        for (press, does) in [("pause:a", "pause a"), ("go:b", "go on b"), ("stop:a", "stop a")] {
            w.click(&format!("settings:swarm:{press}"));
            assert_eq!(asked(&mut w, &acts), [format!("campaign {does}")]);
        }
        acts.changes(|kept| kept.refuses = Some("It could not be written down.".into()));
        w.click("settings:swarm:pause:a");
        until(&mut w, |w| w.mentions("It could not be written down."));
        // One that ends in the meantime is read again by itself.
        campaign(&w, "b", "elsewhere", "Paused one", &[&format!(r#"{{"n":1,"at":{now},"kind":"stopped"}}"#)]);
        acts.changes(|_| ());
        until(&mut w, |w| !w.mentions("Paused one:"));
        // Another on the same deck is not offered.
        assert!(w.has("settings:swarm:start"));
        campaign(&w, "d", &deck, "Here", &[]);
        w.go(PageId::Builder);
        memory(&mut w);
        until(&mut w, |w| w.mentions("Here:"));
        assert!(!w.has("settings:swarm:start"));
    });
}

/// A campaign that runs does nothing without the cards, and an app that never got any says what brings them (LATER 70).
#[test]
fn a_campaign_that_waits_for_the_cards_says_so() {
    let waits = "It waits until the app has its cards. If they do not come, connect to the internet and press Update now by Card pool, in Data & offline.";
    let (mut w, _) = window();
    let now = library::now();
    campaign(&w, "a", "elsewhere", "Lantern", &[]);
    set(&mut w, |ai| ai.heavy_swarm = true);
    memory(&mut w);
    until(&mut w, |w| w.mentions("Lantern:"));
    assert!(!w.says(waits));
    let cards = std::mem::take(&mut w.hands.app.builder.cards);
    w.settled();
    assert!(w.says(waits), "{:?}", w.said());
    w.hands.app.builder.cards = cards;
    w.settled();
    assert!(!w.says(waits));
    // One that is paused waits for the person.
    campaign(&w, "a", "elsewhere", "Lantern", &[&format!(r#"{{"n":1,"at":{now},"kind":"paused"}}"#)]);
    w.hands.app.builder.cards = std::sync::Arc::default();
    w.go(PageId::Builder);
    memory(&mut w);
    until(&mut w, |w| w.mentions("Lantern: paused"));
    assert!(!w.says(waits));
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
    w.click("ai:campaign:cancel");
    let acts = over(&mut w);
    acts.at(|kept| kept.models = vec!["paper-lamp-3".into(), "paper-lamp-4".into()]);
    start::open(&mut w.hands.app);
    w.hands.lay_out();
    let mut first = Vec::new();
    until(&mut w, |_| acts.at(|kept| kept.did.len()) == 2);
    first.extend(acts.done());
    first.sort_unstable();
    assert_eq!(first, ["models a", "models b"], "each connection is asked for its list as the card opens");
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
    // The lists it asked for come in their own time.
    for _ in 0..12_000 {
        w.click("ai:campaign:model:1:1");
        if w.menu().len() == 3 {
            break;
        }
        w.key("escape");
        std::thread::sleep(std::time::Duration::from_millis(5));
        w.settled();
    }
    assert_eq!(w.menu().len(), 3, "its own, and what it lists: {:?}", w.menu());
    let last = w.menu().pop().expect("the last");
    choose(&mut w, &last);
    w.settled();
    assert!(acts.done().is_empty(), "nothing is begun by choosing");
    w.click(START);
    assert!(!w.has(START), "the card closes as it is pressed");
    let deck = w.hands.app.builder.deck_id.clone().expect("saved");
    let name = w.hands.app.builder.name.clone();
    let done = asked(&mut w, &acts);
    assert_eq!(done.len(), 1, "{done:?}");
    assert!(done[0].starts_with(&format!("start {deck}|{name}|")), "{done:?}");
    assert!(done[0].ends_with("|b/paper-lamp-4") || done[0].ends_with("|a/paper-lamp-4"), "{done:?}");
    assert!(made.0.borrow().begun.is_empty(), "the panel's own run is not it");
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
    assert!(w.says("Heavy Swarm does not run here."), "nothing runs it, and it says so");
    assert_eq!(self::kept(&w, &path), before);
    let acts = over(&mut w);
    w.click("ai:journal:agree:1:one");
    until(&mut w, |w| w.says("Marked as looked at."));
    assert!(
        acts.done().contains(&"agree one 1".to_string()),
        "what writes the journal is asked, and nothing beside it"
    );
    assert_eq!(self::kept(&w, &path), before);
    acts.at(|kept| kept.refuses = Some("The disk is full.".into()));
    w.click("ai:journal:agree:1:one");
    until(&mut w, |w| w.says("That could not be marked. The disk is full."));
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
    let acts = over(&mut w);
    journal(&mut w, &[decided(1, 10, JournalOutcome::Kept)]);
    until(&mut w, |w| w.mentions("Draft 1"));
    // Another campaign's own first decision, newer than it.
    let other =
        JournalEntry { campaign: "two".into(), title: "Another's".into(), ..decided(1, 20, JournalOutcome::Kept) };
    let path = format!("ai/{}", swarm_paths::journal("two"));
    write(&w, &path, &format!("{}\n", keep_journal::line(&other).expect("a line")));
    acts.done();
    for turn in 0..2 {
        w.click("ai:journal:agree:1:one");
        assert_eq!(asked(&mut w, &acts), ["agree one 1"], "never the one above it: {turn}");
        until(&mut w, |w| w.mentions("Another's"));
    }
}

/// What is pressed one after another is done in that order, though each is done away from the window.
#[test]
fn quick_presses_are_done_in_their_order() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    memory(&mut w);
    acts.done();
    acts.at(|kept| kept.slow = 30);
    let mut all = Vec::new();
    for turn in 0..6 {
        let on = turn % 2 == 0;
        w.click(&format!("settings:swarm:heavy:{}", if on { "on" } else { "off" }));
        all.push(format!("switched {on} "));
    }
    until(&mut w, |_| acts.at(|kept| kept.did.len()) == all.len());
    let did = acts.done();
    assert!(did.iter().zip(&all).all(|(did, all)| did.starts_with(all.as_str())), "{did:?}");
}

#[test]
fn a_decision_is_turned_round_by_the_person_and_the_gates_are_asked_again() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    acts.done();
    let held = JournalEntry {
        undo: vec![EntryChange { id: "p1".into(), before: None, after: None }],
        ..decided(3, 5, JournalOutcome::Held)
    };
    journal(&mut w, &[decided(1, 10, JournalOutcome::Kept), decided(2, 20, JournalOutcome::Undone), held]);
    until(&mut w, |w| w.mentions("Draft 1"));
    for (press, does) in [("undo:1", "1 false"), ("keep:2", "2 true"), ("undo:3", "3 false"), ("keep:3", "3 true")] {
        w.click(&format!("ai:journal:{press}:one"));
        assert_eq!(asked(&mut w, &acts), [format!("reverse one {does}")]);
        until(&mut w, |w| w.says("The gates said so."));
    }
}

#[test]
fn the_journal_is_read_again_once_one_was_turned_round() {
    let (mut w, _) = window();
    let _acts = over(&mut w);
    let kept = decided(1, 10, JournalOutcome::Kept);
    journal(&mut w, std::slice::from_ref(&kept));
    until(&mut w, |w| w.mentions("Draft 1"));
    let after = decided(2, 20, JournalOutcome::Undone);
    let after = JournalEntry { draft: kept.draft.clone(), ..after };
    let lines = [&kept, &after].map(|e| keep_journal::line(e).expect("a line")).join("\n");
    write(&w, &format!("ai/{}", swarm_paths::journal("one")), &format!("{lines}\n"));
    w.click("ai:journal:undo:1:one");
    until(&mut w, |w| w.has("ai:journal:keep:2:one") && !w.has("ai:journal:undo:1:one"));
}

/// Whoever deletes a deck, Heavy Swarm is told (B1320): with its switch off too, since a campaign it left running is taken up again.
#[test]
fn a_deck_deleted_is_studied_no_more() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    library::delete(&mut w.hands.app, &deck).expect("deleted");
    common::crews::until(&mut w, "told", |_| acts.done().contains(&format!("deck gone {deck}")));
}

/// So does a crew that was started on that deck alone, and its schedule is paused (B1304).
#[test]
fn a_deck_deleted_ends_the_crews_started_on_it() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let its = format!("s-{deck}");
    acts.at(|kept| {
        kept.profiled = vec![its.clone(), "s-other".into()];
        kept.working = vec![(its.clone(), 1), ("s-other".into(), 1)];
    });
    library::delete(&mut w.hands.app, &deck).expect("deleted");
    assert!(w.hands.app.notes.said().is_some_and(|said| said.words().ends_with("stopped: the deck was deleted.")));
    common::crews::until(&mut w, "asked", |_| acts.at(|kept| kept.did.contains(&format!("unscheduled {deck}"))));
    let stopped: Vec<String> = acts.done().into_iter().filter(|did| did.starts_with("stop ")).collect();
    assert_eq!(stopped, [format!("stop {its}")]);
}

/// A Keep's thread hands the window a playbook made from what it read; the person's lesson is written before the window comes to
/// it, and is not written over (B1367).
#[test]
fn a_lesson_taught_as_a_keep_is_saved_is_never_written_over() {
    use neue_core::ai::playbook::playbook::{self, Kind, Play, Playbook};
    let (mut w, _) = window();
    let acts = over(&mut w);
    let wishes = acts.at(|kept| kept.wishes.clone()).expect("its wishes");
    let root = w.hands.app.folder.clone().expect("a folder");
    let holds = |id: &str| Playbook {
        entries: vec![Play::new(id, Kind::Principle, "Hold the lantern")],
        ..Playbook::new("deck-two-hands")
    };
    let path = format!("ai/{}", playbook::path("deck-two-hands"));
    let was = Playbook::new("deck-two-hands");
    let save = |was: Playbook, book: Playbook| {
        let (wishes, root) = (wishes.clone(), root.clone());
        std::thread::spawn(move || neue_pages::brain_work::save(&wishes, &root, &was, &book))
    };
    let came = |w: &mut Window, saving: std::thread::JoinHandle<Result<bool, String>>| {
        until(w, |_| saving.is_finished());
        saving.join().expect("it ran").expect("the disk took it")
    };

    let saving = save(was.clone(), holds("kept"));
    write(&w, &path, &playbook::write(&holds("mine")).expect("written"));
    assert!(!came(&mut w, saving), "it reads otherwise");
    assert_eq!(playbook::read(Some(&kept(&w, &path)), "deck-two-hands"), Some(holds("mine")));

    let saving = save(holds("mine"), holds("both"));
    assert!(came(&mut w, saving));
    assert_eq!(playbook::read(Some(&kept(&w, &path)), "deck-two-hands"), Some(holds("both")));
}

/// What a Keep measures is measured on one deck: where that changes while it runs, nothing of it is kept, and that is said.
#[test]
fn what_is_measured_as_the_deck_changes_is_not_kept() {
    use neue_core::ai::brain::brain_checks;
    use neue_core::ai::playbook::playbook::{self, Kind, Play, Playbook};
    use neue_pages::brain_work;
    let (mut w, _) = window();
    let acts = over(&mut w);
    let wishes = acts.at(|kept| kept.wishes.clone()).expect("its wishes");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let ruling = Play { body: "It resolves without effect.".into(), ..Play::new("ruling-1", Kind::Ruling, "One") };
    let book = Playbook { entries: vec![ruling], ..Playbook::new(&deck) };
    write(&w, &format!("ai/{}", playbook::path(&deck)), &playbook::write(&book).expect("written"));
    let path = format!("ai/{}", brain_checks::path(&deck));
    let root = w.hands.app.folder.clone().expect("a folder");
    let mut proves = |moves: bool| {
        let (wishes, of) = (wishes.clone(), deck.clone());
        let proving = std::thread::spawn(move || brain_work::prove(&wishes, &of, &["ruling-1".to_string()]));
        while !proving.is_finished() {
            w.settled();
            if moves {
                // Another copy at every frame.
                let card = w.hands.app.builder.deck.main[0];
                w.hands.app.builder.deck.main.push(card);
            }
        }
        proving.join().expect("it ran")
    };
    // Where both readings of the deck fell in one frame it was the same one: then it is kept, rightly, and asked again.
    let mut why = proves(true);
    for _ in 0..20 {
        if why.is_some() {
            break;
        }
        root.remove_file(&path).expect("kept, and taken away");
        why = proves(true);
    }
    assert!(why.as_ref().is_some_and(|why| why.starts_with("The deck changed while they ran")), "{why:?}");
    assert!(root.read(&path).is_err(), "what was measured of two decks is kept");
    assert_eq!(proves(false), None);
    assert!(root.read(&path).is_ok());
}

/// A unit is told a goal that was asked for on this device, as a swarm's own folder here says, and none from a book that does not read.
#[test]
fn a_study_is_told_the_goals_asked_for_here() {
    use neue_core::ai::goal::manager::{self, GoalRun};
    use neue_core::ai::goal::record::{self, GoalBook};
    let (mut w, _) = window();
    let acts = over(&mut w);
    let wishes = acts.at(|kept| kept.wishes.clone()).expect("its wishes");
    let told = |w: &mut Window| {
        let wishes = wishes.clone();
        let asks = std::thread::spawn(move || neue_pages::goals::asked_here(&wishes, "deck-a"));
        until(w, |_| asks.is_finished());
        asks.join().expect("it ran")
    };
    assert_eq!(told(&mut w), Some((GoalBook::new("deck-a"), std::collections::BTreeMap::new())));
    let mut book = GoalBook::new("deck-a");
    book.goals.insert("g1".into(), record::goal(record::PERSON, "Go second", "", "", 5));
    let path = format!("ai/{}", record::path("deck-a"));
    write(&w, &path, &record::write(&book).expect("written"));
    for (conversation, deck, first) in [("c1", "deck-a", "g1"), ("c2", "deck-b", "g2"), ("c3", "deck-a", "")] {
        let run = GoalRun { first: first.into(), asked: "Go second".into(), ..GoalRun::about(deck) };
        write(&w, &format!("ai/{}", manager::path(conversation)), &manager::write(&run));
    }
    let asked = std::collections::BTreeMap::from([("g1".to_string(), "Go second".to_string())]);
    assert_eq!(told(&mut w), Some((book, asked)));
    write(&w, &path, r#"{"deckId":"deck-a","version":99,"goals":{}}"#);
    assert_eq!(told(&mut w), None, "a later app's book says nothing here");
}

/// What Heavy Swarm is told that the app has counted: the openings mapped on this very list, and the person's own judged decisions with
/// the deck across. A duel Ai still plays is left out whole: its review could name what the person holds.
#[test]
fn a_study_is_told_what_the_app_has_counted_and_nothing_of_a_duel_in_play() {
    use neue_core::duel::log::{DuelCodec, DuelGame};
    use neue_pages::brain_work;
    use neue_pages::pages::duel::Duels;
    let (mut w, _) = window();
    let acts = over(&mut w);
    let wishes = acts.at(|kept| kept.wishes.clone()).expect("its wishes");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let card = w.hands.app.builder.deck.main[0];
    let name = w.hands.app.builder.cards.by_id(card).expect("a card").name.clone();
    let told = |w: &mut Window| {
        let (wishes, of) = (wishes.clone(), deck.clone());
        let asks =
            std::thread::spawn(move || (brain_work::deck_print(&wishes, &of), brain_work::counted(&wishes, &of)));
        until(w, |_| asks.is_finished());
        asks.join().expect("it ran")
    };

    let table = |print: &str| {
        format!(
            r#"{{"deck":"{print}","rows":[{{"cards":[{0}],"ends":["a board"],"odds":0.4}},{{"cards":[{0},{0}],"odds":0.1}}]}}"#,
            card.0
        )
    };
    let starters = format!("effects/{}", neue_core::duel::mapper::mapper_files::starters(&deck, true));
    write(&w, &starters, &table("another list"));
    let replay = format!(
        r#"{{"name":"One","header":{{"id":"duel-1","seed":1,"seats":[{{"name":"A","deckName":"Mine","deckId":"{deck}"}},{{"name":"B","deckName":"Theirs","deckId":"deck-b"}}]}},"entries":[]}}"#
    );
    let record = DuelCodec::decode(&replay).expect("a replay");
    write(&w, "duel/replays/r1.json", &replay);
    let one = |at: i32, by: &str, mark: &str| {
        format!(
            r#"{{"at":{at},"seat":0,"by":"{by}","played":"Set it","best":"Attack","drop":18.0,{mark}"turn":3,"phase":"Main 1"}}"#
        )
    };
    let blunder = r#""mark":"BLUNDER","#;
    let decisions = [one(1, "person", blunder), one(2, "person", ""), one(3, "ai", blunder)].join(",");
    write(
        &w,
        "duel/coach/r1.json",
        &format!(r#"{{"replay":"r1","duel":"duel-1","played":7,"decisions":[{decisions}]}}"#),
    );

    let (print, counted) = told(&mut w);
    assert!(counted.openings.is_empty(), "a table of another list says nothing of this one");
    assert_eq!(counted.decisions.len(), 2, "the person's alone: {counted:?}");
    let first = &counted.decisions[0];
    assert_eq!((first.against.as_str(), first.gave_up, first.at), ("deck-b", Some(18.0), 7));
    assert_eq!(first.words, "turn 3, Main 1: played Set it; better was Attack");
    assert_eq!(counted.decisions[1].gave_up, None);

    write(&w, &starters, &table(&print));
    let openings = told(&mut w).1.openings;
    assert_eq!(openings.len(), 1, "one that reaches no board is no opening");
    assert_eq!((openings[0].cards.clone(), openings[0].share), (vec![name], 0.4));

    // A drawn game is neither won nor lost: it is left out, not counted as a loss.
    let game = |id: &str, result: &str| TestGame {
        id: id.into(),
        deck_id: Some(deck.clone()),
        opponent: "deck-b".into(),
        result: result.into(),
        ..kotlinx::constant(r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#)
    };
    w.prepare(PrepDoc { games: vec![game("1", "W"), game("2", "D"), game("3", "L")], ..kotlinx::constant("{}") });
    let games = told(&mut w).1.games;
    let won: Vec<(&str, bool)> = games.iter().map(|g| (g.against.as_str(), g.won)).collect();
    assert_eq!((won.len(), won.iter().filter(|(_, won)| *won).count()), (2, 1), "{games:?}");

    // The same duel on the table, Ai at its other seat.
    set(&mut w, |ai| ai.enabled = true);
    w.hands.app.update_settings(|s| s.duel.ai_plays = true);
    let game = DuelGame::of(&record).expect("a duel");
    w.hands.app.with(|d: &mut Duels, _| d.game = Some(game));
    assert!(told(&mut w).1.decisions.is_empty(), "what the person did there is theirs until it ends");
}

const SUM: &str = "ai:campaign:sum";

/// The amount a day is off until the person turns it on, and holds the card's Start until it says a sum.
#[test]
fn a_campaign_is_started_with_an_amount_a_day_to_stop_at() {
    let (mut w, _) = card(vec![on("a", "anthropic")]);
    w.click("ai:campaign:cancel");
    let acts = over(&mut w);
    start::open(&mut w.hands.app);
    w.hands.lay_out();
    assert!(!w.has(SUM) && w.says("Spending: a warning past $150 a day. Nothing stops on it."));
    w.click("ai:campaign:day");
    assert!(w.says("Spending: a warning past $150 a day.") && w.mentions("the next day it goes on by itself"));
    assert_eq!(w.why_not(START).as_deref(), Some("Say how many dollars a day"));
    w.click(SUM);
    w.typed("0");
    assert_eq!(w.why_not(START).as_deref(), Some("Say more than nothing, or turn it off."));
    w.key("backspace");
    w.typed("12,50");
    assert!(w.says("$12.50"));
    assert_eq!(w.why_not(START), None);
    acts.done();
    w.click(START);
    let done = asked(&mut w, &acts);
    assert!(done.last().is_some_and(|did| did.starts_with("start ") && did.ends_with("|1250")), "{done:?}");
}

/// Settings says it beside the day's spending, and changes it or takes it off by the person's press.
#[test]
fn the_amount_a_day_is_changed_in_settings() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    let now = library::now();
    let spent = format!(r#"{{"n":2,"at":{now},"kind":"spent","unit":"u1","dollars":8.0}}"#);
    campaign(&w, "a", "elsewhere", "Lantern", &[&spent]);
    write(&w, "ai/swarm/a/day-stop.json", r#"{"cents":800}"#);
    campaign(&w, "b", "elsewhere", "Torn", &[]);
    write(&w, "ai/swarm/b/day-stop.json", "{");
    set(&mut w, |ai| ai.heavy_swarm = true);
    memory(&mut w);
    until(&mut w, |w| w.mentions("Stopped for today at $8: it goes on by itself tomorrow"));
    assert!(w.mentions("could not be read, so nothing is asked for it"));
    acts.done();
    w.click("settings:swarm:day:a");
    assert!(w.says("What Lantern may spend a day") && w.says("$8.00"));
    w.click(SUM);
    for _ in 0..4 {
        w.key("backspace");
    }
    w.typed("20");
    w.click("ai:campaign:day-save");
    assert_eq!(asked(&mut w, &acts), ["campaign a stops at Some(2000)"]);
    w.click("settings:swarm:day:a");
    w.click("ai:campaign:day");
    w.click("ai:campaign:day-cancel");
    assert!(acts.done().is_empty());
    w.click("settings:swarm:day:a");
    w.click("ai:campaign:day");
    w.click("ai:campaign:day-save");
    assert_eq!(asked(&mut w, &acts), ["campaign a stops at None"]);
    // One that does not read is said to be so where it is set again: it is not off.
    w.click("settings:swarm:day:b");
    assert!(
        w.says("What Torn may spend a day")
            && w.mentions("could not be read, so nothing is asked for it. Set it again. Off")
    );
    w.click("ai:campaign:day-cancel");
}

/// Its pixels put where they are asked for (`NEUE_SHOTS_OUT`), to be looked at.
fn look(w: &Window, name: &str) {
    if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
        let (width, height) = w.hands.size;
        std::fs::write(format!("{out}/{name}.{width}x{height}.rgba"), w.picture()).expect("written");
    }
}

/// So many drafts of campaign `one` held over for the person, as its folder keeps them, and the switch turned on.
fn held_over(w: &mut Window, many: i32) {
    let deck = w.hands.app.builder.deck_id.clone().expect("saved");
    campaign(w, "one", &deck, "Lantern", &[]);
    let mut lines = Vec::new();
    for n in 1..=many {
        let play =
            Play { body: format!("Hold number {n}."), ..Play::new(&format!("principle-{n}"), Kind::Principle, "A") };
        let d = Draft {
            campaign: "one".into(),
            deck: deck.clone(),
            state: draft::HELD.into(),
            ops: vec![draft::add(&play).expect("an op")],
            outside: if n == 2 { vec!["web_fetch https://lamps.example.com".into()] } else { Vec::new() },
            ..Draft::new(&format!("d{n}"), &format!("playbook:{deck}"))
        };
        write(w, &format!("ai/{}", swarm_paths::draft("one", &d.id)), &draft::write(&d).expect("written"));
        let by = DecidedBy { keepers: vec![Who::new("c1", "ollama", "paper")], ..DecidedBy::default() };
        let e = JournalEntry {
            by: if n == 3 { DecidedBy::default() } else { by },
            reasons: vec!["the advisor held it".into()],
            ..decided(n, i64::from(n), JournalOutcome::Held)
        };
        lines.push(keep_journal::line(&e).expect("a line"));
    }
    write(w, &format!("ai/{}", swarm_paths::journal("one")), &format!("{}\n", lines.join("\n")));
    set(w, |ai| (ai.heavy_swarm, ai.panel_open) = (true, true));
    until(w, |w| w.has("ai:tray"));
}

/// What the advisor held over is a question of the tray, with what it would write and why it was held; a yes and a no are asked of whatever runs Heavy
/// Swarm, once, and the next comes meanwhile.
#[test]
fn what_the_advisor_held_over_is_asked_in_the_tray() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    held_over(&mut w, 3);
    assert!(w.mentions("3 questions for you"), "{:?}", w.said());
    acts.done();
    w.click("ai:tray");
    for words in [
        "Held by the advisor (paper).",
        "\u{201c}Draft 1\u{201d}",
        "the advisor held it",
        "Hold number 1.",
        "Yes puts it into the playbook",
        "3 left",
    ] {
        assert!(w.mentions(words), "{words}: {:?}", w.said());
    }
    w.click("tray:why");
    w.typed("It won");
    w.click("tray:yes:#1:one");
    // The second click of two is of none.
    w.hands.clock -= 900;
    w.click("tray:yes:#2:one");
    assert!(w.mentions("\u{201c}Draft 1\u{201d}: yes.") && w.mentions("Hold number 2."), "{:?}", w.said());
    assert!(w.mentions("lamps.example.com") && !w.mentions("It won") && w.mentions("2 left"), "{:?}", w.said());
    look(&w, "tray-draft-desk");
    assert_eq!(asked(&mut w, &acts), ["answer one 1 true It won"]);
    until(&mut w, |w| w.mentions("\u{201c}Draft 1\u{201d} is in the playbook now."));
    w.click("tray:later:#2:one");
    assert!(w.mentions("the advisor held it") && !w.mentions("Held by"), "nobody is named: {:?}", w.said());
    w.click("tray:no:#3:one");
    assert!(!w.has("tray:close"), "what was put off does not come by itself: {:?}", w.said());
    assert!(w.mentions("\u{201c}Draft 3\u{201d}: no."), "{:?}", w.said());
    assert_eq!(asked(&mut w, &acts), ["answer one 3 false "]);
    until(&mut w, |w| w.mentions("1 question for you"));
    assert!(!w.mentions("Undone."), "a no that was carried out is said once: {:?}", w.said());
    w.hands.app.update_settings(|s| s.ai.heavy_swarm = false);
    w.settled();
    assert!(!w.has("ai:tray"), "with Heavy Swarm off nothing of it is asked");
}

/// What the gates refuse is asked again and says why, and its answer can be given anew; one that was decided in the journal meanwhile is gone.
#[test]
fn a_yes_that_was_not_carried_out_is_asked_again() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    acts.changes(|kept| kept.answers = Some("Not kept: G3 still refuses it.".into()));
    held_over(&mut w, 1);
    w.click("ai:tray");
    w.click("tray:yes:#1:one");
    assert!(!w.has("tray:close"));
    until(&mut w, |w| w.mentions("\u{201c}Draft 1\u{201d} is asked again. Not kept: G3 still refuses it."));
    w.click("ai:tray");
    assert!(w.mentions("Your last answer was not carried out. Not kept: G3 still refuses it."), "{:?}", w.said());
    acts.changes(|kept| kept.answers = None);
    w.click("tray:no:#1:one");
    until(&mut w, |w| !w.has("ai:tray"));
}

/// Decided in the journal or on the phone while it is on show: it says so, its presses are gone, and the next is one press away.
#[test]
fn a_draft_that_was_decided_meanwhile_says_so() {
    let (mut w, _) = window();
    let acts = over(&mut w);
    held_over(&mut w, 2);
    w.click("ai:tray");
    let path = format!("ai/{}", swarm_paths::draft("one", "d1"));
    let text = kept(&w, &path).replace("\"held\"", "\"undone\"");
    write(&w, &path, &text);
    acts.done();
    campaigns::reread(&mut w.hands.app);
    until(&mut w, |w| w.mentions("This one needs no answer from you any more."));
    assert!(called(&w, "tray:yes:").is_empty() && acts.done().is_empty(), "{:?}", w.said());
    w.click("tray:next");
    assert!(w.mentions("Hold number 2."), "{:?}", w.said());
}

/// A tray's file, which a sync may bring, cannot ask about a draft nor answer one: that is this device's journal alone.
#[test]
fn no_tray_s_file_asks_about_a_draft() {
    let (mut w, _) = window();
    over(&mut w);
    held_over(&mut w, 1);
    let deck = w.hands.app.builder.deck_id.clone().expect("saved");
    let file = format!("ai/questions/{deck}.json");
    let q = r##"{"id":"#1:one","at":1,"claim":"Keep it","why":"w","changes":"c","by":{"who":"ai"},"events":[{"kind":"yes","at":2,"on":"Another","via":"desk"}]}"##;
    write(&w, &file, &format!(r##"{{"deckId":"{deck}","questions":{{"#1:one":{q}}}}}"##));
    w.settled();
    assert!(w.mentions("1 question for you"), "it waits still: {:?}", w.said());
}
