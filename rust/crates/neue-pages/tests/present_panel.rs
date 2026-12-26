//! Everything in the editor's panel pressed, one thing after another over the same talk, and what of the talk each press
//! changes: a line a press in `present_panel.txt`, read against `PropsPanel.kt` as it was written. `NEUE_PANEL_WRITE=1`
//! writes it again; a line that moved is to be read against Kotlin before it is kept.

use neue_pages_common as common;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::sweep::{changes, talk};
use common::window::Window;
use neue_core::present::present_model::Presentation;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::present::holder::{Presentations, Tab};
use neue_pages::shell::PageId;

const PANEL: &str = "present:prop:";
const KEPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/present_panel.txt");

fn present(window: &Window) -> &Presentations {
    window.hands.app.held::<Presentations>().expect("Present")
}

fn waited(window: &mut Window) {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        window.settled();
        let present = present(window);
        if present.loaded && present.job.is_none() && present.made.is_none() {
            return window.settled();
        }
        assert!(Instant::now() < until, "Present never ended what it was at");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The camera is what is picked.
const CAMERA: &[&str] = &["(camera)"];

/// The talk with a slide of it and what is `picked` of that in view, in `tab`.
struct State {
    called: &'static str,
    slide: &'static str,
    picked: &'static [&'static str],
    tab: Tab,
}

const fn state(called: &'static str, slide: &'static str, picked: &'static [&'static str], tab: Tab) -> State {
    State { called, slide, picked, tab }
}

const STATES: &[State] = &[
    state("nothing", "one", &[], Tab::Element),
    state("words", "one", &["words"], Tab::Element),
    state("shape", "one", &["edged"], Tab::Element),
    state("faded", "one", &["faded"], Tab::Element),
    state("line", "one", &["line"], Tab::Element),
    state("group", "one", &["first", "second"], Tab::Element),
    state("three", "one", &["words", "faded", "code"], Tab::Element),
    state("picture", "one", &["picture"], Tab::Element),
    state("card", "one", &["card"], Tab::Element),
    state("cards", "one", &["cards"], Tab::Element),
    state("number", "one", &["stat"], Tab::Element),
    state("table", "one", &["table"], Tab::Element),
    state("chart", "one", &["chart"], Tab::Element),
    state("code", "one", &["code"], Tab::Element),
    state("deck", "one", &["deck"], Tab::Element),
    state("camera", "two", CAMERA, Tab::Element),
    state("builds", "one", &["faded", "code"], Tab::Animate),
    state("slide", "one", &[], Tab::Slide),
    state("faded ground", "three", &[], Tab::Slide),
    state("plain ground", "four", &[], Tab::Slide),
    state("step", "two", &[], Tab::Deck),
    state("no step", "one", &[], Tab::Deck),
    state("theme", "two", &[], Tab::Theme),
];

/// Whether the one open is `p`, but for when it was written.
fn alike(present: &Presentations, p: &Presentation) -> bool {
    let open = present.open().expect("one open");
    Presentation { updated_at: p.updated_at, ..Presentation::clone(open) } == *p
}

fn put(window: &mut Window, p: &Arc<Presentation>, state: &State) {
    let app = &mut window.hands.app;
    (app.menu, app.asked) = (None, Vec::new());
    for _ in 0..3 {
        window.key("escape");
    }
    window.hands.app.with(|present: &mut Presentations, _| {
        present.playing = None;
        while !alike(present, p) && present.undo() {}
        present.turn_to(Some(state.slide));
        present.seal();
        let camera = state.picked == CAMERA;
        present.selection = if camera { Vec::new() } else { state.picked.iter().map(ToString::to_string).collect() };
        (present.camera_picked, present.naming_section, present.writing) = (camera, None, None);
        present.tab = state.tab;
    });
    window.settled();
    assert!(!window.hands.app.dialog_open());
    assert!(alike(present(window), p), "as it was");
}

/// Something to press in the panel.
struct Thing {
    name: String,
    words: String,
    off: bool,
    field: bool,
}

fn things_to_press(window: &Window) -> Vec<Thing> {
    let page = &window.hands.page;
    let readings = page.readings();
    let mut out = Vec::new();
    for (press, b) in page.presses() {
        // An amount's figure is dragged, not pressed.
        if !press.name.starts_with(PANEL) || press.handed || b[2] <= b[0] || b[3] <= b[1] {
            continue;
        }
        let inside =
            |r: &[f32; 4]| r[0] >= b[0] - 1.0 && r[1] >= b[1] - 1.0 && r[2] <= b[2] + 1.0 && r[3] <= b[3] + 1.0;
        let said = readings.iter().find(|r| inside(&r.exact)).map(|r| r.value.clone());
        let words = press.label.clone().or(said).unwrap_or_default();
        out.push(Thing { name: press.name.clone(), words, off: press.off, field: press.text });
    }
    out
}

/// What a press came to, but for what it changed: what is picked, a dialog, what is asked for or said.
fn beside(window: &Window, state: &State) -> Vec<String> {
    let (present, app) = (present(window), &window.hands.app);
    let camera = state.picked == CAMERA;
    let picked: &[&str] = if camera { &[] } else { state.picked };
    let mut out = Vec::new();
    if present.selection != picked {
        out.push(format!("picks {}", present.selection.join(", ")));
    }
    if present.camera_picked != camera {
        out.push(if camera { "lets go of the camera" } else { "picks the camera" }.into());
    }
    for (is, words) in [
        (present.writing.is_some(), "writes"),
        (present.naming_section.is_some(), "names the section"),
        (present.playing.is_some(), "shows it"),
        (app.dialog_open(), "asks"),
    ] {
        if is {
            out.push(words.into());
        }
    }
    out.extend(app.asked.iter().map(|ask| format!("wants {ask:?}")));
    out
}

/// `thing` pressed, and row `row` of the menu it opened when it opened one: what came of it, and that menu's rows.
fn pressed(
    window: &mut Window,
    thing: &Thing,
    state: &State,
    (p, row): (&Presentation, usize),
) -> (String, Vec<String>) {
    assert!(window.has(&thing.name), "{}: {} is gone: {:#?}", state.called, thing.words, window.said());
    window.click(&thing.name);
    if thing.field {
        let number = thing.words.parse::<f32>().is_ok();
        window.hands.dispatch(Input::Query(if number { "77" } else { "Made up: 8, 9.5 | b" }));
        window.key("enter");
    }
    let rows = window.menu();
    if !rows.is_empty() {
        window.click(&format!("menu:prop:{row}"));
    }
    let mut came = beside(window, state);
    if window.has("colour:ready:#E5383B") {
        came = vec![if window.has("colour:none") { "a colour or none" } else { "a colour" }.into()];
        window.click("colour:ready:#E5383B");
        window.click("colour:done");
    }
    came.push(changes(p, present(window).open().expect("one")));
    came.retain(|words| !words.is_empty());
    (came.join("; "), rows)
}

/// Everything in the panel of `state` pressed, a line for each press.
fn swept(window: &mut Window, p: &Arc<Presentation>, state: &State) -> String {
    put(window, p, state);
    let mut said = format!("== {}\n", state.called);
    for thing in things_to_press(window) {
        let words = thing.words.replace('\n', " / ");
        if thing.off {
            let _ = writeln!(said, "{words}: not now. {}", window.why_not(&thing.name).unwrap_or_default());
            continue;
        }
        let (came, rows) = pressed(window, &thing, state, (p, 0));
        put(window, p, state);
        let Some(first) = rows.first() else {
            let _ = writeln!(said, "{words}: {came}");
            continue;
        };
        let _ = writeln!(said, "{words} \u{203a} {first}: {came}");
        for (i, row) in rows.iter().enumerate().skip(1) {
            let (came, _) = pressed(window, &thing, state, (p, i));
            let _ = writeln!(said, "{words} \u{203a} {row}: {came}");
            put(window, p, state);
        }
    }
    said
}

fn begun() -> (Window, Arc<Presentation>) {
    let mut window = Window::over(Form::Desk, (1920, 4000), 1.0, PageId::Present);
    waited(&mut window);
    window.click("present:new");
    window.click("presentnew:make");
    waited(&mut window);
    window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |p, _| talk(p));
        present.seal();
    });
    window.settled();
    let p = Arc::clone(present(&window).open().expect("one open"));
    (window, p)
}

#[test]
fn everything_in_the_panel_does_what_kotlins_does() {
    // Each state is its own, so several windows share them out.
    let (next, all) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let (mut window, p) = begun();
                while let Some((i, state)) =
                    Some(next.fetch_add(1, Ordering::SeqCst)).and_then(|i| Some((i, STATES.get(i)?)))
                {
                    let said = swept(&mut window, &p, state);
                    all.lock().expect("a list").insert(i, said);
                }
            });
        }
    });
    let said: String = all.into_inner().expect("a list").into_values().collect();
    if std::env::var("NEUE_PANEL_WRITE").is_ok() {
        std::fs::write(KEPT, &said).expect("written");
    }
    let kept = std::fs::read_to_string(KEPT).expect("what was read");
    let moved = kept.lines().zip(said.lines()).find(|(kept, said)| kept != said);
    assert_eq!(moved, None, "kept, and pressed now");
    assert_eq!(kept.lines().count(), said.lines().count());
}

#[test]
fn an_amount_is_dragged_by_its_number_as_one_step_to_undo() {
    let (mut window, p) = begun();
    put(&mut window, &p, STATES.iter().find(|state| state.called == "faded").expect("the state"));
    // The figure of the angle: a whole turn in steps of fifteen degrees.
    let figure = |window: &Window| {
        let all = window.hands.page.presses();
        let own = all.into_iter().find(|(press, _)| press.handed && press.caption.as_deref() == Some("Angle"));
        own.map(|(_, r)| r).expect("the angle's figure")
    };
    let angle = |window: &Window| changes(&p, present(window).open().expect("one"));
    let r = figure(&window);
    let (y, wide) = (f32::midpoint(r[1], r[3]), r[2] - r[0]);
    let x = r[0] + 2.0;
    let turned = |degrees: f32| x + degrees / 360.0 * wide;
    let to = |window: &mut Window, x: f32, y: f32| _ = window.hands.dispatch(Input::Moved(x, y));
    to(&mut window, x, y);
    window.hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
    to(&mut window, x, y + 30.0);
    assert_eq!(angle(&window), "", "only what is across counts");
    to(&mut window, turned(46.0) + 0.125, y);
    assert_eq!(angle(&window), "one.elements/faded.fill.angle nothing > 135.0");
    to(&mut window, turned(3_600.0), y);
    assert_eq!(angle(&window), "one.elements/faded.fill.angle nothing > 360.0", "no further than its end");
    to(&mut window, turned(-31.0) - 0.125, y);
    assert_eq!(
        angle(&window),
        "one.elements/faded.fill.angle nothing > 60.0",
        "from where it was, not from where it is"
    );
    window.hands.dispatch(Input::Released(x, y, Button::Primary));
    to(&mut window, turned(90.0), y);
    assert_eq!(angle(&window), "one.elements/faded.fill.angle nothing > 60.0", "let go of");
    window.hands.app.with(|present: &mut Presentations, _| assert!(present.undo()));
    window.settled();
    assert_eq!(angle(&window), "", "all of it one step");
    // A finger's is past its slop first, and that is no part of it.
    let slop = 8.0;
    window.hands.finger(1, FingerPhase::Down, (x, y));
    window.hands.finger(1, FingerPhase::Moved, (x + slop - 1.0, y));
    assert_eq!(angle(&window), "");
    window.hands.finger(1, FingerPhase::Moved, (turned(46.0) + slop, y));
    assert_eq!(angle(&window), "one.elements/faded.fill.angle nothing > 135.0");
    window.hands.finger(1, FingerPhase::Up, (turned(46.0) + slop, y));
}
