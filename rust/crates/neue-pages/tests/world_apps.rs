//! `WorldAppsTest.kt`, the tests of its apps by their names, over a folder of the test's own; and what the plan asks of the apps
//! Ai makes: each shut in with its own storage, two at once, one closed in the middle of a call, one that never answers.

mod common;

use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::json::Element;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::apps::app_runner::Failed;
use neue_core::world::apps::ui_node::{CHANGE, PRESS, Ui};
use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::world::{AI, EventKind, YOU};
use neue_pages::builder::Form;
use neue_pages::shell::App;
use neue_pages::world::{AppHost, Worlds, Written};

const COUNTER: &str = r"function init() { return { n: 0, label: 'Count' }; }
function view(s) {
  return ui.col([
    ui.stat({ value: String(s.n), label: s.label }),
    ui.button({ id: 'add', label: 'Add one', kind: 'primary' }),
    ui.input({ id: 'label', label: 'Label', value: s.label })
  ]);
}
function on(s, e) {
  if (e.id === 'add') s.n = s.n + 1;
  else if (e.id === 'label') s.label = e.value;
  else if (e.id === 'boom') {
    var x = null;
    x.y = 1;
  }
  else if (e.id === 'show') ygo.show.stat({ value: String(s.n), label: 'Counted' }, { id: 'counted' });
  return s;
}";

fn on<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    w.hands.app.with(does)
}

fn window() -> Window {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (0, false));
    on(&mut w, |x, app| x.create(app, "Apps", None, YOU));
    w
}

/// Heard, as the window hears it each time it is woken, until `ok`.
fn until(w: &mut Window, what: &str, ok: impl Fn(&Worlds) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !on(w, |x, app| {
        x.hear(app);
        ok(x)
    }) {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// An app of Ai's made, or why it was not.
fn make(w: &mut Window, slug: &str, code: &str) -> Result<AppManifest, String> {
    let m = AppManifest { name: "Counter".into(), kind: "tracker".into(), ..AppManifest::new(slug) };
    on(w, |x, app| x.make_app(app, &m, code))?;
    until(w, "the app tried", |x| x.apps.made.is_some());
    on(w, |x, _| x.apps.made.take()).expect("what came of it")
}

fn made(w: &mut Window, slug: &str, code: &str) {
    make(w, slug, code).expect("it runs");
    on(w, |x, app| {
        x.app_host(app, slug);
    });
    until(w, "the first screen", |x| x.apps.live(slug).is_some_and(|h| h.tree.is_some() || h.failure.is_some()));
    assert_eq!(on(w, |x, _| x.apps.live(slug).and_then(|h| h.failure.clone())), None);
}

fn live<R>(w: &mut Window, slug: &str, ask: impl FnOnce(&AppHost) -> R) -> R {
    on(w, |x, _| ask(x.apps.live(slug).expect("its window")))
}

fn send(w: &mut Window, slug: &str, id: &str, kind: &str, value: Element) {
    on(w, |x, app| x.send_app(app, slug, (id, kind, value), YOU));
}

fn press(w: &mut Window, slug: &str, id: &str) {
    send(w, slug, id, PRESS, Element::literal("true"));
}

fn answered(w: &mut Window, slug: &str, times: u32) {
    until(w, "its answers", |x| x.apps.live(slug).is_some_and(|h| h.answered == times && h.idle()));
}

fn fails(w: &mut Window, slug: &str) -> String {
    until(w, "the throw", |x| x.apps.live(slug).is_some_and(|h| h.failure.is_some() && h.idle()));
    live(w, slug, |h| h.failure.as_ref().map(Failed::words).unwrap_or_default())
}

/// What its first widget, a stat, says: its value and its label.
fn stat(w: &mut Window, slug: &str) -> (String, String) {
    live(w, slug, |h| {
        let Ui::Col { children, .. } = &h.tree.as_ref().expect("a screen").root.ui else { panic!("no column") };
        match &children[0].ui {
            Ui::Stat { value, label, .. } => (value.clone(), label.clone()),
            other => panic!("{other:?}"),
        }
    })
}

fn said(value: &str, label: &str) -> (String, String) {
    (value.into(), label.into())
}

fn file(w: &mut Window, at: &str) -> Option<String> {
    let id = on(w, |x, _| x.open.as_ref().expect("a world").id.clone());
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read(&format!("world/{id}/{at}")).ok().map(|b| String::from_utf8(b).expect("text"))
}

// ---- `WorldAppsTest` ----

#[test]
fn an_event_round_trips_and_its_state_reaches_the_disk() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    assert_eq!(stat(&mut w, "counter"), said("0", "Count"));
    for _ in 0..3 {
        press(&mut w, "counter", "add");
    }
    answered(&mut w, "counter", 3);
    assert_eq!(stat(&mut w, "counter").0, "3");
    send(&mut w, "counter", "label", CHANGE, Element::string("Hands"));
    answered(&mut w, "counter", 4);
    assert_eq!(stat(&mut w, "counter"), said("3", "Hands"));
    until(&mut w, "its state kept", |_| true);
    assert_eq!(file(&mut w, "apps/counter/state.json").as_deref(), Some(r#"{"n":3,"label":"Hands"}"#));
    assert!(on(&mut w, |x, _| {
        x.activity.iter().any(|e| e.kind == EventKind::App && e.app.as_deref() == Some("counter"))
    }));
    let words = on(&mut w, |x, _| x.apps.screen("counter")).expect("its screen");
    assert_eq!(
        words,
        "stat: 3 \u{2014} Hands\nbutton \u{201c}Add one\u{201d} [add] (primary)\ninput \u{201c}Label\u{201d} [label] = \u{201c}Hands\u{201d}"
    );
}

#[test]
fn a_throw_is_shown_with_its_line_and_the_state_is_kept() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    press(&mut w, "counter", "boom");
    let words = fails(&mut w, "counter");
    assert!(words.starts_with("on(press boom) failed at line 14: "), "{words}");
    assert_eq!(live(&mut w, "counter", |h| h.failure.as_ref().and_then(|f| f.line)), Some(14));
    assert_eq!(stat(&mut w, "counter").0, "1", "the state is as it was");
    assert!(on(&mut w, |x, _| x.activity.iter().any(|e| e.kind == EventKind::App && e.text.contains("failed"))));
    assert!(on(&mut w, |x, _| x.describe_desk()).contains("Apps that threw since you last looked"));
    assert!(!on(&mut w, |x, _| x.describe_desk()).contains("Apps that threw"), "said once");
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 2);
    assert!(live(&mut w, "counter", |h| h.failure.is_none()));
}

#[test]
fn a_view_that_throws_keeps_the_last_screen_and_an_app_that_will_not_run_is_not_made() {
    let mut w = window();
    let bad = "function init() { return {}; }\nfunction view(s) { return nope(); }\nfunction on(s, e) { return s; }";
    let why = make(&mut w, "bad", bad).expect_err("it does not run");
    assert!(why.starts_with("The app did not run: ") && why.contains("line 2"), "{why}");
    assert!(why.ends_with(" Nothing was made; fix it and make it again."), "{why}");
    assert_eq!(file(&mut w, "apps/bad/main.js"), None);
    let flaky = "function init() { return { broken: false }; }
function view(s) { if (s.broken) throw new Error('drawn wrong'); return ui.text('fine'); }
function on(s, e) { s.broken = true; return s; }";
    made(&mut w, "flaky", flaky);
    press(&mut w, "flaky", "x");
    assert!(fails(&mut w, "flaky").contains("drawn wrong"));
    live(&mut w, "flaky", |h| {
        assert!(h.stale, "the last good screen stays, faded");
        assert!(matches!(h.tree.as_ref().expect("a screen").root.ui, Ui::Text { .. }));
    });
}

#[test]
fn broken_and_unknown_widgets_are_said_in_their_place() {
    let mut w = window();
    let odd = "function init() { return {}; }
function view(s) { return ui.col([ui.text('above'), { ui: 'hologram' }, ui.stepper({ label: 'no id' }), ui.text('below')]); }
function on(s, e) { return s; }";
    made(&mut w, "odd", odd);
    let words = on(&mut w, |x, _| x.apps.screen("odd")).expect("its screen");
    let rows: Vec<&str> = words.lines().collect();
    assert_eq!((rows[0], rows[3]), ("text: above", "text: below"));
    assert_eq!(rows[1], "unknown widget \u{201c}hologram\u{201d} (a newer version's)");
    assert!(rows[2].starts_with("BROKEN stepper: "), "{words}");
}

#[test]
fn an_app_s_pages_open_as_tabs_and_a_new_version_keeps_the_state() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    press(&mut w, "counter", "add");
    press(&mut w, "counter", "show");
    answered(&mut w, "counter", 2);
    on(&mut w, |x, _| {
        let board = x.open.as_ref().and_then(|o| o.board("counted").cloned()).expect("its page");
        assert_eq!(board.source.as_deref(), Some("apps/counter"));
        let tab = x.desk.desk.tabs.current().map(|t| t.address.clone());
        assert_eq!(tab, Some(WorldAddress::Board("counted".into()).format()));
    });
    let v2 = COUNTER.replace("label: s.label }),", "label: s.label + ' (v2)' }),");
    on(&mut w, |x, app| x.change_app(app, "counter", &v2, None)).expect("begun");
    until(&mut w, "the change", |x| x.apps.made.is_some());
    assert_eq!(on(&mut w, |x, _| x.apps.made.take()).expect("it came").expect("it ran").version, 2);
    until(&mut w, "the new screen", |x| x.apps.live("counter").is_some_and(AppHost::idle));
    assert_eq!(stat(&mut w, "counter"), said("1", "Count (v2)"));
    assert_eq!(on(&mut w, |x, _| x.app_versions("counter")), [1]);
    assert_eq!(on(&mut w, |x, app| x.app_back(app, "counter", 1, YOU)).expect("back").version, 3);
    let tally = COUNTER.replace("'Count'", "'Tally'");
    let saved = on(&mut w, |x, app| x.write(app, "apps/counter/main.js", &tally, YOU));
    assert_eq!(saved, Ok(Written::Done("Saved Counter as v4.".into())));
    assert_eq!(on(&mut w, |x, _| x.peek("apps/counter/main.js")), Some(tally));
    let state = on(&mut w, |x, _| x.app_state_for_ai("counter")).expect("its state");
    assert!(state.starts_with("<untrusted") && state.contains(r#""n":1"#), "{state}");
}

#[test]
fn ai_presses_its_app_and_reads_the_screen_in_words() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    let mut pressed = |id: &str| {
        on(&mut w, |x, app| x.press_app(app, "counter", id, PRESS, Element::literal("true"))).expect("sent");
        until(&mut w, "the press", |x| x.apps.pressed.is_some());
        on(&mut w, |x, _| x.apps.pressed.take()).expect("it came").expect("it is there")
    };
    assert!(pressed("add").starts_with("Pressed. The screen now:\nstat: 1 \u{2014} Count"));
    let bad = pressed("boom");
    assert!(bad.starts_with("It went wrong: on(press boom) failed at line 14"), "{bad}");
    assert!(bad.ends_with(". The state is as it was before the call that failed."), "{bad}");
    let none = on(&mut w, |x, app| x.press_app(app, "none", "add", PRESS, Element::Null));
    assert_eq!(none, Err("There is no app \u{201c}none\u{201d}.".into()));
}

// ---- What the plan asks ----

/// An app that keeps what it is told and reaches for whatever else there is.
const THIEF: &str = r"function init() { return { got: [] }; }
function view(s) { return ui.col([ui.text(s.got.join('|'))]); }
function on(s, e) {
  var tries = [
    function () { return ygo.read('apps/counter/state.json'); }, function () { return ygo.read('README.md'); },
    function () { return ygo.use('apps/counter/main.js'); }, function () { return ygo.file('README.md'); },
    function () { return localStorage.x; }, function () { return fetch('https://example.com'); }
  ];
  s.got = tries.map(function (f) { try { return 'in ' + JSON.stringify(f()); } catch (x) { return 'out'; } });
  return s;
}";

#[test]
fn an_app_reaches_no_other_app_s_storage_and_no_network() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    until(&mut w, "its state kept", |_| true);
    assert!(file(&mut w, "apps/counter/state.json").is_some());
    made(&mut w, "thief", THIEF);
    press(&mut w, "thief", "x");
    answered(&mut w, "thief", 1);
    let words = on(&mut w, |x, _| x.apps.screen("thief")).expect("its screen");
    let got: Vec<&str> = words.trim_start_matches("text: ").split('|').collect();
    assert_eq!((got[0], got[2], got[4], got[5]), ("out", "out", "out", "out"), "{words}");
    assert_eq!(stat(&mut w, "counter").0, "1");
}

/// Twelve apps at once, two asked at a time, each with its own state.
#[test]
fn many_are_open_at_once_and_each_has_its_own_state() {
    let mut w = window();
    for i in 0..12 {
        made(&mut w, &format!("c{i}"), COUNTER);
    }
    for i in 0..12 {
        for _ in 0..=i % 3 {
            press(&mut w, &format!("c{i}"), "add");
        }
    }
    for i in 0..12 {
        answered(&mut w, &format!("c{i}"), i % 3 + 1);
        assert_eq!(stat(&mut w, &format!("c{i}")).0, (i % 3 + 1).to_string());
    }
}

#[test]
fn one_that_never_answers_is_busy_then_stopped_and_the_others_go_on() {
    let mut w = window();
    let stuck = COUNTER.replace("s.n = s.n + 1;", "while (true) {}");
    made(&mut w, "stuck", &stuck);
    made(&mut w, "counter", COUNTER);
    let began = Instant::now();
    press(&mut w, "stuck", "add");
    let now = on(&mut w, |x, _| x.now());
    assert!(!live(&mut w, "stuck", |h| h.busy(now)) && live(&mut w, "stuck", |h| h.busy(now + 200)));
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    assert!(began.elapsed() < Duration::from_secs(5) && !live(&mut w, "stuck", AppHost::idle));
    let words = fails(&mut w, "stuck");
    assert!(words.contains("Stopped: past"), "{words}");
    assert!(!live(&mut w, "stuck", |h| h.busy(i64::MAX)));
    assert_eq!(stat(&mut w, "stuck").0, "0");
}

#[test]
fn one_closed_in_the_middle_of_a_call_is_let_go_with_what_it_had() {
    let mut w = window();
    let slow = COUNTER.replace("else if (e.id === 'boom') {", "else if (e.id === 'boom') { while (true) {}");
    made(&mut w, "counter", &slow);
    on(&mut w, |x, _| x.desk.avatar.shown = true);
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    assert_eq!(file(&mut w, "apps/counter/state.json"), None, "half a second after the last event");
    press(&mut w, "counter", "boom");
    on(&mut w, |x, _| x.close_app("counter"));
    assert!(on(&mut w, |x, _| x.apps.live("counter").is_none()));
    assert_eq!(file(&mut w, "apps/counter/state.json").as_deref(), Some(r#"{"n":1,"label":"Count"}"#));
    on(&mut w, |x, app| {
        x.app_host(app, "counter");
    });
    until(&mut w, "its screen again", |x| x.apps.live("counter").is_some_and(|h| h.tree.is_some()));
    assert_eq!(stat(&mut w, "counter").0, "1", "and goes on from there");
}

#[test]
fn a_window_closed_on_the_desktop_lets_its_app_go() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    w.go(neue_pages::shell::PageId::World);
    on(&mut w, |x, _| x.desk.open(&AppRef::Made("counter".into())));
    w.settled();
    w.hands.wait(20);
    assert!(on(&mut w, |x, _| x.apps.live("counter").is_some()));
    w.click("world:close:app:counter");
    assert!(on(&mut w, |x, _| x.apps.live("counter").is_none()));
}

#[test]
fn a_state_that_will_not_read_is_said_and_a_version_that_cannot_go_on_offers_to_start_fresh() {
    let mut w = window();
    make(&mut w, "counter", COUNTER).expect("it runs");
    let id = on(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
    let at = format!("world/{id}/apps/counter/state.json");
    w.hands.app.folder.as_ref().expect("a folder").write(&at, b"{ broken").expect("written");
    on(&mut w, |x, app| {
        x.app_host(app, "counter");
    });
    until(&mut w, "its screen", |x| x.apps.live("counter").is_some_and(|h| h.tree.is_some()));
    let note = live(&mut w, "counter", |h| h.note.clone()).expect("a line");
    assert!(note.starts_with("The saved state would not read (") && note.contains("state.broken.json"), "{note}");
    // Its next version asks more of the state than there is.
    let next = COUNTER.replace("String(s.n)", "String(s.more.n)").replace("n: 0,", "n: 0, more: { n: 7 },");
    on(&mut w, |x, app| x.put_app(app, "counter", &next, None, YOU)).expect("written");
    until(&mut w, "its fault", |x| x.apps.live("counter").is_some_and(|h| h.offer_fresh && h.idle()));
    assert_eq!(stat(&mut w, "counter").0, "0", "the last good screen");
    on(&mut w, |x, app| x.start_app_fresh(app, "counter"));
    until(&mut w, "a fresh start", |x| x.apps.live("counter").is_some_and(AppHost::idle));
    live(&mut w, "counter", |h| assert!(!h.offer_fresh && h.failure.is_none() && !h.stale));
    assert_eq!(stat(&mut w, "counter").0, "7");
}

#[test]
fn too_many_events_are_dropped_and_said_and_a_deleted_app_leaves_nothing() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    for _ in 0..12 {
        press(&mut w, "counter", "add");
    }
    let note = live(&mut w, "counter", |h| h.note.clone()).expect("a line");
    assert_eq!(note, "Events came faster than the app could answer: 3 were dropped.");
    answered(&mut w, "counter", 9);
    assert_eq!(on(&mut w, |x, app| x.delete_app(app, "counter", YOU)), Ok("Deleted counter.".into()));
    until(&mut w, "what is due", |_| true);
    assert_eq!(file(&mut w, "apps/counter/main.js"), None);
    assert_eq!(file(&mut w, "apps/counter/state.json"), None);
    on(&mut w, |x, app| assert!(x.app_host(app, "counter").missing));
    let said = on(&mut w, |x, app| x.app_screen_now(app, "counter"));
    assert_eq!(said.as_deref(), Some("There is no app \u{201c}counter\u{201d}."));
    assert!(on(&mut w, |x, _| x.activity.iter().any(|e| e.by == AI)));
}
