//! `WorldAppsTest.kt`, the tests of its apps by their names, over a folder of the test's own; and what the plan asks of the apps
//! Ai makes: each shut in with its own storage, two at once, one closed in the middle of a call, one that never answers.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::json::Element;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::apps::app_runner::Failed;
use neue_core::world::apps::ui_node::{CHANGE, PRESS, Ui};
use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::world::{AI, EventKind, YOU};
use neue_pages::builder::Form;
use neue_pages::shell::App;
use neue_pages::world::{AppHost, Worlds, Written};
use neue_script::store::AppStore;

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
    let end = Instant::now() + Duration::from_mins(1);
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

/// Whether another was seen to go on while it was at its event. It is stopped after a second of its own, which may be over before
/// it is looked at on a computer that stands still for a moment.
fn others_go_on_while_one_never_answers() -> bool {
    let mut w = window();
    let stuck = COUNTER.replace("s.n = s.n + 1;", "while (true) {}");
    made(&mut w, "stuck", &stuck);
    made(&mut w, "counter", COUNTER);
    let began = Instant::now();
    let before = on(&mut w, |x, _| x.now());
    press(&mut w, "stuck", "add");
    let after = on(&mut w, |x, _| x.now());
    assert!(!live(&mut w, "stuck", |h| h.busy(before)) && live(&mut w, "stuck", |h| h.busy(after + 200)));
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    let still = !live(&mut w, "stuck", AppHost::idle) && began.elapsed() < Duration::from_secs(5);
    let words = fails(&mut w, "stuck");
    assert!(words.contains("Stopped: past"), "{words}");
    assert!(!live(&mut w, "stuck", |h| h.busy(i64::MAX)));
    assert_eq!(stat(&mut w, "stuck").0, "0");
    still
}

#[test]
fn one_that_never_answers_is_busy_then_stopped_and_the_others_go_on() {
    assert!((0..10).any(|_| others_go_on_while_one_never_answers()), "the others waited for it");
}

#[test]
fn one_closed_in_the_middle_of_a_call_is_let_go_with_what_it_had() {
    let mut w = window();
    let slow = COUNTER.replace("else if (e.id === 'boom') {", "else if (e.id === 'boom') { while (true) {}");
    made(&mut w, "counter", &slow);
    // The clock stands still: what it had is kept half a second after its last event, which has not gone by here.
    on(&mut w, |x, _| (x.desk.avatar.shown, x.clock) = (true, || 5_000_000));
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

// ---- What Ai reads of its apps, and what it is refused ----

/// An app whose beginning throws when it is opened, though it ran as it was tried.
const LATE: &str = r"function init() { return { n: 0 }; }
function view(s) {
  if (s.n > 0) throw new Error('no more');
  return ui.col([ui.stat({ value: String(s.n), label: 'Left' }), ui.button({ id: 'add', label: 'Add', kind: 'primary' })]);
}
function on(s, e) { s.n = s.n + 1; return s; }";

fn put(w: &mut Window, at: &str, text: &str) {
    let id = on(w, |x, _| x.open.as_ref().expect("a world").id.clone());
    w.hands
        .app
        .folder
        .as_ref()
        .expect("a folder")
        .write(&format!("world/{id}/{at}"), text.as_bytes())
        .expect("written");
}

fn asked(w: &mut Window, slug: &str, id: &str) -> Result<String, String> {
    on(w, |x, app| x.press_app(app, slug, id, PRESS, Element::literal("true")))?;
    until(w, "the press", |x| x.apps.pressed.is_some());
    on(w, |x, _| x.apps.pressed.take()).expect("it came")
}

#[test]
fn ai_reads_the_desktop_in_words_and_what_threw_once() {
    let mut w = window();
    let none = on(&mut w, |x, _| x.describe_desk());
    assert!(
        none.starts_with("\nApps: none yet. world_app make builds one when the person will use it again.\n"),
        "{none}"
    );
    assert!(!none.contains("Apps that threw"), "{none}");

    let told = AppManifest {
        name: "Tally".into(),
        kind: "tracker".into(),
        description: "Counts things".into(),
        ..AppManifest::new("tally")
    };
    on(&mut w, |x, app| x.make_app(app, &told, COUNTER)).expect("begun");
    until(&mut w, "the app tried", |x| x.apps.made.is_some());
    on(&mut w, |x, _| x.apps.made.take()).expect("tried").expect("it runs");
    made(&mut w, "counter", COUNTER);
    on(&mut w, |x, _| x.desk.open(&AppRef::Made("counter".into())));
    press(&mut w, "counter", "boom");
    let why = fails(&mut w, "counter");

    let words = on(&mut w, |x, _| x.describe_desk());
    let lines: Vec<&str> = words.lines().collect();
    assert_eq!(lines[..2], ["", "Apps (world://apps/<slug> opens one):"]);
    assert!(lines.contains(&"- tally | Tally | tracker | v1 \u{2014} Counts things"), "{words}");
    assert!(lines.contains(&"- counter | Counter | tracker | v1 | open"), "{words}");
    let open = lines.iter().find(|l| l.starts_with("Windows open: ")).expect("the windows");
    assert!(open.ends_with("app:counter") && !open.contains("app:tally"), "{open}");
    let at = lines.iter().position(|l| l.starts_with("Apps that threw since you last looked")).expect("what threw");
    assert_eq!(lines[at + 1..], [format!("- Counter (counter): {why}")]);
    assert!(!on(&mut w, |x, _| x.describe_desk()).contains("Apps that threw"), "said once");
}

#[test]
fn ai_is_told_why_an_app_is_not_made_or_changed() {
    let mut w = window();
    let bad = make(&mut w, "Not A Slug", COUNTER);
    let slug = "an app's slug is a-z, 0-9 and -, at most 32: \u{201c}Not A Slug\u{201d}";
    assert_eq!(bad, Err(slug.into()));
    assert_eq!(make(&mut w, "counter", "  "), Err("an app's code is empty".into()));
    let none = on(&mut w, |x, app| x.change_app(app, "counter", COUNTER, None));
    assert_eq!(none, Err("There is no app \u{201c}counter\u{201d}. world_state lists the apps.".into()));
    let back = on(&mut w, |x, app| x.app_back(app, "counter", 1, AI));
    assert_eq!(back, Err("There is no app \u{201c}counter\u{201d}.".into()));

    made(&mut w, "counter", COUNTER);
    let m = AppManifest::new("second");
    on(&mut w, |x, app| x.make_app(app, &m, COUNTER)).expect("begun");
    let two = on(&mut w, |x, app| x.change_app(app, "counter", COUNTER, None));
    assert_eq!(two, Err("Another app is being tried: wait for it.".into()));
    until(&mut w, "the second", |x| x.apps.made.is_some());
    assert!(matches!(on(&mut w, |x, _| x.apps.made.take()), Some(Ok(m)) if m.by == AI));

    on(&mut w, |x, app| x.change_app(app, "counter", "function init() { return nothing; }", None)).expect("begun");
    until(&mut w, "the change tried", |x| x.apps.made.is_some());
    let why = on(&mut w, |x, _| x.apps.made.take()).expect("tried").expect_err("it does not run");
    assert!(why.starts_with("The new code did not run: ") && why.ends_with(". The app is unchanged."), "{why}");
    assert_eq!(on(&mut w, |x, _| x.app_versions("counter")), Vec::<i32>::new(), "nothing was written");
    let next = COUNTER.replace("Add one", "Add 1");
    on(&mut w, |x, app| x.change_app(app, "counter", &next, None)).expect("begun");
    until(&mut w, "the change made", |x| x.apps.made.is_some());
    let made = on(&mut w, |x, _| x.apps.made.take()).expect("tried").expect("it runs");
    assert_eq!((made.version, on(&mut w, |x, _| x.app_versions("counter"))), (2, vec![1]));
}

#[test]
fn nothing_is_made_with_no_world_open() {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    let m = AppManifest::new("counter");
    assert!(on(&mut w, |x, app| x.make_app(app, &m, COUNTER)).is_err());
    assert_eq!(on(&mut w, |x, app| x.change_app(app, "counter", COUNTER, None)), Err("No world is open.".into()));
    assert_eq!(on(&mut w, |x, app| x.app_back(app, "counter", 1, AI)), Err("No world is open.".into()));
    assert_eq!(on(&mut w, |x, app| x.delete_app(app, "counter", AI)), Err("No world is open.".into()));
}

#[test]
fn a_press_on_an_app_that_cannot_start_says_so_and_so_does_its_screen() {
    let mut w = window();
    make(&mut w, "late", LATE).expect("it ran as it was tried");
    put(&mut w, "apps/late/state.json", "{\"n\": 3}");
    let why = asked(&mut w, "late", "add").expect_err("it cannot start");
    assert!(why.starts_with("The app could not start: ") && why.contains("no more"), "{why}");
    let screen = on(&mut w, |x, app| x.app_screen_now(app, "late")).expect("said");
    assert_eq!(screen, why.replace("The app could not start: ", "It did not start: "));

    made(&mut w, "counter", COUNTER);
    let good = on(&mut w, |x, app| x.app_screen_now(app, "counter")).expect("said");
    assert!(good.starts_with("Its screen:\nstat: 0 \u{2014} Count"), "{good}");
    press(&mut w, "counter", "boom");
    let why = fails(&mut w, "counter");
    let bad = on(&mut w, |x, app| x.app_screen_now(app, "counter")).expect("said");
    assert_eq!(bad, format!("The last call failed: {why}\n{good}"));
    // One press later the fault is over.
    assert!(asked(&mut w, "counter", "add").expect("pressed").starts_with("Pressed. The screen now:\nstat: 1"));
    assert!(on(&mut w, |x, app| x.app_screen_now(app, "counter")).expect("said").starts_with("Its screen:"));
}

#[test]
fn a_press_on_an_app_not_open_yet_waits_for_its_first_screen() {
    let mut w = window();
    make(&mut w, "counter", COUNTER).expect("it runs");
    assert!(on(&mut w, |x, _| x.apps.live("counter").is_none()));
    assert_eq!(on(&mut w, |x, app| x.app_screen_now(app, "counter")), None, "still to come");
    let said = asked(&mut w, "counter", "add").expect("pressed");
    assert!(said.starts_with("Pressed. The screen now:\nstat: 1 \u{2014} Count"), "{said}");
}

#[test]
fn a_state_too_big_to_keep_is_refused_and_the_one_before_stays() {
    let mut w = window();
    let big = COUNTER.replace("else if (e.id === 'show')", "else if (e.id === 'big') { var t = 'x'; while (t.length < 4000000) t = t + t; s.label = t; }\n  else if (e.id === 'show')");
    made(&mut w, "counter", &big);
    press(&mut w, "counter", "big");
    let why = fails(&mut w, "counter");
    assert!(why.starts_with("on(press big) failed") && why.contains("an app keeps at most"), "{why}");
    assert_eq!(stat(&mut w, "counter"), said("0", "Count"));
    let kept = on(&mut w, |x, _| x.app_state_for_ai("counter")).expect("its state");
    assert!(kept.len() < 1_000, "{}", kept.len());
}

#[test]
fn starting_afresh_reaches_the_disk_and_a_closed_app_has_nothing_to_start() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    on(&mut w, |x, app| x.start_app_fresh(app, "counter"));
    until(&mut w, "a fresh start", |x| x.apps.live("counter").is_some_and(AppHost::idle));
    assert_eq!(stat(&mut w, "counter"), said("0", "Count"));
    on(&mut w, |x, _| x.close_app("counter"));
    let kept = file(&mut w, "apps/counter/state.json").expect("written");
    assert!(kept.replace(' ', "").contains("\"n\":0"), "{kept}");
    on(&mut w, |x, app| x.start_app_fresh(app, "counter"));
    assert!(on(&mut w, |x, _| x.apps.live("counter").is_none()), "it is not opened by it");
}

#[test]
fn only_the_last_twenty_faults_are_told() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    for _ in 0..22 {
        assert!(asked(&mut w, "counter", "boom").expect("pressed").starts_with("It went wrong: "));
    }
    assert_eq!(on(&mut w, |x, _| x.apps.take_unheard()).len(), 20);
    assert!(on(&mut w, |x, _| x.apps.take_unheard()).is_empty());
}

#[test]
fn what_changes_an_app_is_in_the_log_with_who_did_it() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    let had = on(&mut w, |x, _| x.activity.len());
    on(&mut w, |x, app| x.put_app(app, "counter", &COUNTER.replace("Add one", "Add 1"), None, YOU)).expect("written");
    let back = on(&mut w, |x, app| x.app_back(app, "counter", 1, YOU)).expect("gone back");
    assert_eq!(back.version, 3);
    on(&mut w, |x, app| x.delete_app(app, "counter", YOU)).expect("deleted");
    let by: Vec<String> = on(&mut w, |x, _| x.activity[had..].iter().map(|e| e.by.clone()).collect());
    assert_eq!(by, [YOU, YOU, YOU]);
    assert!(on(&mut w, |x, _| x.desk.apps.is_empty()));
    let again = on(&mut w, |x, app| x.delete_app(app, "counter", YOU));
    assert!(again.is_err(), "{again:?}");
}

#[test]
fn a_minimised_app_is_not_started_and_its_window_shown_starts_it() {
    let mut w = window();
    make(&mut w, "counter", COUNTER).expect("it runs");
    w.go(neue_pages::shell::PageId::World);
    let key = AppRef::Made("counter".into()).key();
    on(&mut w, |x, _| {
        x.desk.open(&AppRef::Made("counter".into()));
        x.desk.apply(&DeskOp::Minimise(key.clone()));
    });
    w.settled();
    w.hands.wait(20);
    assert!(on(&mut w, |x, _| x.apps.live("counter").is_none()));
    on(&mut w, |x, _| x.desk.open(&AppRef::Made("counter".into())));
    w.settled();
    w.hands.wait(20);
    assert!(on(&mut w, |x, _| x.apps.live("counter").is_some()));
}

#[test]
fn a_version_whose_migration_throws_offers_a_fresh_start_and_one_that_reads_goes_on() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    let bad = format!("{COUNTER}\nfunction migrate(s, from) {{ throw new Error('no way from ' + from); }}");
    on(&mut w, |x, app| x.put_app(app, "counter", &bad, None, YOU)).expect("written");
    let why = fails(&mut w, "counter");
    assert!(why.contains("migrate") && why.contains("no way from 1"), "{why}");
    assert!(live(&mut w, "counter", |h| h.offer_fresh));
    assert_eq!(stat(&mut w, "counter"), said("1", "Count"), "the last good screen");
    let good = format!("{COUNTER}\nfunction migrate(s, from) {{ s.n = s.n + 10 * from; return s; }}");
    on(&mut w, |x, app| x.put_app(app, "counter", &good, None, YOU)).expect("written");
    until(&mut w, "the next version", |x| x.apps.live("counter").is_some_and(AppHost::idle));
    live(&mut w, "counter", |h| assert!(!h.offer_fresh && h.failure.is_none() && !h.stale));
    assert_eq!(stat(&mut w, "counter"), said("21", "Count"));
}

#[test]
fn after_a_sync_an_open_app_is_the_version_there_now_or_is_gone() {
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    made(&mut w, "other", COUNTER);
    // As another device would leave it: a later version of one, and the other deleted.
    let id = on(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
    let root = w.hands.app.folder.clone().expect("a folder");
    let folder = format!("world/{id}");
    let store = AppStore::new(&root, &folder);
    let next = COUNTER.replace("String(s.n)", "'v' + String(s.n)");
    store.change("counter", &next, 5, AI, None).expect("written");
    store.delete("other", 6, AI).expect("deleted");
    on(&mut w, |x, app| x.reload(app));
    until(&mut w, "the later version", |x| x.apps.live("counter").is_some_and(AppHost::idle));
    assert_eq!(stat(&mut w, "counter"), said("v0", "Count"));
    assert!(live(&mut w, "other", |h| h.missing) && !live(&mut w, "counter", |h| h.missing));
}

#[test]
fn ai_reads_a_state_kept_on_disk_and_is_told_when_there_is_none() {
    let mut w = window();
    make(&mut w, "counter", COUNTER).expect("it runs");
    let state = |w: &mut Window| on(w, |x, _| x.app_state_for_ai("counter")).expect("words");
    let none = state(&mut w);
    assert!(none.contains("(no state yet: the app has not been opened)"), "{none}");
    on(&mut w, |x, app| {
        x.app_host(app, "counter");
    });
    until(&mut w, "its screen", |x| x.apps.live("counter").is_some_and(|h| h.tree.is_some()));
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    let open = state(&mut w);
    on(&mut w, |x, _| x.close_app("counter"));
    assert_eq!(state(&mut w), open, "closed, it is read from the disk");
    assert!(open.replace(' ', "").contains("\"n\":1"), "{open}");
    assert_eq!(on(&mut w, |x, _| x.app_state_for_ai("none")), None);
}

thread_local! {
    static AT: std::cell::Cell<i64> = const { std::cell::Cell::new(5_000_000) };
}

/// The counter pressed once, what it holds refused by the disk, on that clock and off the World's page; and what is in the way.
fn refused() -> (Window, std::path::PathBuf) {
    AT.set(5_000_000);
    let mut w = window();
    made(&mut w, "counter", COUNTER);
    let id = on(&mut w, |x, _| {
        (x.clock, x.desk.avatar.shown) = (|| AT.get(), false);
        x.open.as_ref().expect("a world").id.clone()
    });
    let root = w.hands.app.folder.as_ref().expect("a folder");
    let at = root.file_path(&format!("world/{id}/apps/counter/state.json")).expect("its path");
    let _ = std::fs::remove_file(&at);
    std::fs::create_dir(&at).expect("in the way");
    press(&mut w, "counter", "add");
    answered(&mut w, "counter", 1);
    until(&mut w, "it heard", |_| true);
    (w, at)
}

const ONE: &str = r#"{"n":1,"label":"Count"}"#;

/// B1126: off the page it was tried again each time the window looked.
#[test]
fn a_state_that_was_refused_is_tried_again_after_a_while_and_not_at_every_look() {
    let (mut w, at) = refused();
    std::fs::remove_dir(&at).expect("out of the way");
    for _ in 0..5 {
        until(&mut w, "it heard", |_| true);
    }
    assert!(!at.exists(), "not before it is due");
    AT.set(5_005_000);
    until(&mut w, "it heard", |_| true);
    assert_eq!(std::fs::read_to_string(&at).expect("written"), ONE);
}

/// B1299: an app's window closed while the disk refuses: what it held was gone with it.
#[test]
fn an_app_closed_while_the_disk_refuses_keeps_its_state_until_it_is_taken() {
    let (mut w, at) = refused();
    on(&mut w, |x, _| x.close_app("counter"));
    assert!(on(&mut w, |x, _| x.apps.live("counter").is_none()), "its window is gone");
    // Opened again meanwhile, it goes on.
    on(&mut w, |x, app| {
        x.app_host(app, "counter");
    });
    assert_eq!(stat(&mut w, "counter").0, "1");
    on(&mut w, |x, _| x.close_app("counter"));
    std::fs::remove_dir(&at).expect("out of the way");
    AT.set(5_020_000);
    until(&mut w, "it heard", |_| true);
    assert_eq!(std::fs::read_to_string(&at).expect("written"), ONE);
    on(&mut w, |x, app| {
        x.app_host(app, "counter");
    });
    until(&mut w, "its screen", |x| x.apps.live("counter").is_some_and(|h| h.tree.is_some()));
    assert_eq!(live(&mut w, "counter", |h| h.answered), 0, "it was let go of, and begins from its file");
    // One whose app is gone is not waited for.
    let (mut w, at) = refused();
    let folder = at.parent().expect("its folder").to_path_buf();
    std::fs::remove_dir_all(&folder).expect("gone");
    on(&mut w, |x, _| x.close_app("counter"));
    AT.set(5_020_000);
    until(&mut w, "it heard", |_| true);
    assert!(!folder.exists(), "its folder does not come back");
}

/// B1344: another world opened while the disk refuses: what the first one's app held was gone with it.
#[test]
fn another_world_opened_while_the_disk_refuses_loses_nothing_of_the_first_ones_apps() {
    let another = |w: &mut Window| {
        on(w, |x, app| {
            let first = x.open.as_ref().expect("a world").id.clone();
            assert!(x.create(app, "Another", None, YOU) && x.apps.live("counter").is_none());
            first
        })
    };
    // It is written once the disk takes it, though its world is not the one open, and not before it is due.
    let (mut w, at) = refused();
    another(&mut w);
    assert!(neue_pages::world::owes(&w.hands.app), "the app does not close on it unasked");
    std::fs::remove_dir(&at).expect("out of the way");
    until(&mut w, "it heard", |_| true);
    assert!(!at.exists(), "not before it is due");
    AT.set(5_020_000);
    until(&mut w, "it heard", |_| true);
    assert_eq!(std::fs::read_to_string(&at).expect("written"), ONE);
    assert!(!neue_pages::world::owes(&w.hands.app));
    // Its world opened again meanwhile, the app goes on from what it held, and that is what is written.
    let (mut w, at) = refused();
    let first = another(&mut w);
    on(&mut w, |x, app| {
        assert!(x.open_world(app, &first));
        x.app_host(app, "counter");
    });
    until(&mut w, "its screen", |x| x.apps.live("counter").is_some_and(|h| h.tree.is_some()));
    assert_eq!(stat(&mut w, "counter").0, "1");
    std::fs::remove_dir(&at).expect("out of the way");
    AT.set(5_020_000);
    until(&mut w, "it heard", |_| true);
    assert_eq!(std::fs::read_to_string(&at).expect("written"), ONE);
    // Deleted there, or let go of as other files are put in their place, it is not written over what comes after it.
    for deleted in [true, false] {
        let (mut w, at) = refused();
        let first = another(&mut w);
        on(&mut w, |x, app| {
            if deleted {
                assert!(x.open_world(app, &first));
                std::fs::remove_dir(&at).expect("out of the way");
                x.delete_app(app, "counter", YOU).expect("deleted");
            } else {
                x.lets_go_of_refused();
            }
        });
        assert!(!neue_pages::world::owes(&w.hands.app), "{deleted}");
    }
}
