//! The World's page pressed as a window presses it: the desktop's windows, icons and taskbar, the launcher, the Editor and the
//! Terminal, the keys, and a phone's dock. What a picture cannot say: what a press, a key and a moment do.

use neue_pages_common as common;

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use common::quick::quick;
use common::window::Window;
use common::worlds;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::avatar_status;
use neue_core::world::desk::avatar_target::Anchor;
use neue_core::world::desk::desk_model::{DeskOp, WindowMode};
use neue_core::world::desk::geometry::{DeskPoint, DeskRect};
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::desk::world_notices::{self, WorldNotices};
use neue_core::world::world::{AI, YOU};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Holding, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::{App, Drawn, PageId};
use neue_pages::world::{LineKind, Worlds};

#[path = "../../../shipped.rs"]
mod shipped;

const SIZE: (i32, i32) = (1366, 768);

fn over(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::bare(form, size, density);
    worlds::seed(&mut w.hands.app, false);
    w.go(PageId::World);
    w
}

fn desk() -> Window {
    over(Form::Desk, SIZE, 1.0)
}

fn phone() -> Window {
    over(Form::Phone { tall: true }, (1080, 2400), 2.625)
}

fn world<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    let done = w.hands.app.with(does);
    w.hands.lay_out();
    done
}

/// A clock that says a later moment each time it is asked. The walk goes by when each window was last in front, and two opened
/// within one millisecond of the real clock would be as recent as each other.
fn ticking() -> i64 {
    static NOW: AtomicI64 = AtomicI64::new(5_000_000);
    NOW.fetch_add(1, Ordering::Relaxed)
}

/// Opened by their icons' keys, the last in front.
fn open(w: &mut Window, apps: &[BuiltInApp]) {
    world(w, |x, _| apps.iter().for_each(|app| x.desk.open(&app.app())));
}

fn front(w: &mut Window) -> Option<String> {
    world(w, |x, _| x.desk.desk.front.clone())
}

fn rect(w: &mut Window, app: &str) -> DeskRect {
    world(w, |x, _| x.desk.desk.window(app).expect("open").rect(&x.desk.area).expect("a place"))
}

fn mode(w: &mut Window, app: &str) -> WindowMode {
    world(w, |x, _| x.desk.desk.window(app).expect("open").mode)
}

fn drag(w: &mut Window, from: (f32, f32), to: (f32, f32)) {
    hold(w, from, to);
    w.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    w.hands.clock += 1_000;
}

/// Pressed at `from` and carried to `to`, not let go yet: a first step past the slop, then the rest.
fn hold(w: &mut Window, from: (f32, f32), to: (f32, f32)) {
    w.point(from);
    w.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for t in [0.5_f32, 1.0] {
        w.hands.dispatch(Input::Moved(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
}

fn double(w: &mut Window, name: &str) {
    let at = w.at(name);
    w.point(at);
    for _ in 0..2 {
        w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        w.hands.clock += 60;
        w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        w.hands.clock += 60;
    }
    w.hands.clock += 1_000;
}

fn ctrl(w: &mut Window, key: &str) {
    w.hands.dispatch(Input::Key(key, true, false, false));
}

fn holding(w: &mut Window, ctrl: bool) {
    w.hands.dispatch(Input::Holding(Holding { ctrl, ..Holding::default() }));
}

fn wheel(w: &mut Window, notches: f32) {
    let wheel = Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 3.0 };
    w.hands.dispatch(Input::Wheel(wheel));
}

/// A long file in the editor, and as many lines in the Terminal.
fn long(w: &mut Window) {
    let text = (0..200).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n") + "\n";
    world(w, |x, app| {
        x.write(app, "long.js", &text, YOU).expect("written");
        x.open_in_editor(app, "long.js");
        (0..200).for_each(|i| x.line(LineKind::Out, format!("out {i}")));
    });
}

fn heard(w: &mut Window) {
    let until = Instant::now() + Duration::from_mins(1);
    while world(w, |x, _| x.running().is_some()) {
        assert!(Instant::now() < until, "the run never ended");
        std::thread::sleep(Duration::from_millis(3));
        w.hands.dispatch(Input::Tick);
    }
    w.settled();
}

// ---- Windows ----

#[test]
fn a_window_follows_the_hand_on_its_bar_and_lands_at_an_edge() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    let was = rect(&mut w, "files");
    let bar = w.at("world:title:files");
    // The hand's first way to the slop is not the window's: Compose begins the drag there.
    drag(&mut w, bar, (bar.0 + 120.0, bar.1 + 60.0));
    let now = rect(&mut w, "files");
    assert_eq!((now.x - was.x, now.y - was.y), (120.0, 60.0), "both steps were past it");
    assert_eq!((now.w, now.h), (was.w, was.h));
    let bar = w.at("world:title:files");
    hold(&mut w, bar, (2.0, 300.0));
    assert!(
        w.has("world:title:files") && !w.hands.page.targets("world:snap").is_empty(),
        "where it will land is shown"
    );
    w.hands.dispatch(Input::Released(2.0, 300.0, Button::Primary));
    assert!(w.hands.page.targets("world:snap").is_empty());
    assert_eq!(mode(&mut w, "files"), WindowMode::Snapped);
    let (half, full) = (rect(&mut w, "files"), world(&mut w, |x, _| x.desk.area.full));
    assert_eq!((half.x, half.y, half.h), (0.0, 0.0, full.h));
    // The index came out as the hand reached the window's edge, and goes once it has left it.
    w.point((900.0, 500.0));
    w.hands.clock += 1_000;
    w.settled();
    // Pulled off the edge it is as large as it was.
    let bar = w.at("world:title:files");
    drag(&mut w, bar, (bar.0 + 300.0, bar.1 + 200.0));
    assert_eq!((mode(&mut w, "files"), rect(&mut w, "files").w), (WindowMode::Normal, was.w));
}

#[test]
fn a_press_that_does_not_go_far_is_no_drag_and_two_make_it_as_large_as_it_goes() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    let (was, bar) = (rect(&mut w, "files"), w.at("world:title:files"));
    drag(&mut w, bar, (bar.0 + 12.0, bar.1 + 8.0));
    assert_eq!(rect(&mut w, "files"), was);
    double(&mut w, "world:title:files");
    assert_eq!(mode(&mut w, "files"), WindowMode::Maximised);
    // As large as the desktop it has no edges to pull.
    assert!(!w.hands.page.presses().iter().any(|(p, _)| p.name.starts_with("world:edge:")));
    double(&mut w, "world:title:files");
    assert_eq!((mode(&mut w, "files"), rect(&mut w, "files")), (WindowMode::Normal, was));
}

#[test]
fn an_edge_and_a_corner_size_a_window_and_its_opposite_side_stays() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Editor]);
    let was = rect(&mut w, "editor");
    let at = w.at("world:edge:LEFT:editor");
    drag(&mut w, at, (at.0 + 80.0, at.1 + 40.0));
    let now = rect(&mut w, "editor");
    assert_eq!((now.x - was.x, now.y, now.right(), now.h), (80.0, was.y, was.right(), was.h));
    let at = w.at("world:edge:BOTTOM_RIGHT:editor");
    drag(&mut w, at, (at.0 - 60.0, at.1 - 50.0));
    let less = rect(&mut w, "editor");
    assert_eq!((less.x, less.y, now.w - less.w, now.h - less.h), (now.x, now.y, 60.0, 50.0));
}

#[test]
fn a_press_anywhere_in_a_window_brings_it_forward_and_does_what_it_does() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files, BuiltInApp::Editor]);
    assert_eq!(front(&mut w).as_deref(), Some("editor"));
    // Its own part, where the other does not cover it.
    let bar = w.at("world:minimise:files");
    let body = rect(&mut w, "files");
    w.click_at((body.x as f32 + 20.0, body.bottom() as f32 + 48.0 - 10.0), Button::Primary);
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    assert_eq!(w.at("world:minimise:files"), bar, "it did not move");
    // A right-click brings one forward too, and opens the menu of what it is on.
    open(&mut w, &[BuiltInApp::Editor]);
    let file = w.at("world:file:README.md");
    w.click_at((body.x as f32 + 30.0, file.1), Button::Secondary);
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    assert_eq!(w.menu()[0], "Open | As a page");
    w.key("escape");
    // The desktop itself: nothing is in front, and every window stays.
    w.click_at((700.0, 700.0), Button::Primary);
    assert_eq!(front(&mut w), None);
    assert_eq!(world(&mut w, |x, _| x.desk.desk.visible().len()), 2);
}

#[test]
fn the_wheel_never_reaches_a_list_under_another_window() {
    let mut w = desk();
    long(&mut w);
    open(&mut w, &[BuiltInApp::Editor]);
    let r = rect(&mut w, "editor");
    let middle = (r.center().x as f32, r.center().y as f32 + 48.0);
    w.point(middle);
    wheel(&mut w, 2.0);
    let down = w.hands.app.scrolled("scroll:world:code");
    assert!(down > 0, "the one on top scrolls");
    // Files over it, as large as the desktop: its own list is short, and the editor's under it stays where it is.
    open(&mut w, &[BuiltInApp::Files]);
    double(&mut w, "world:title:files");
    w.point(middle);
    wheel(&mut w, 2.0);
    w.point((middle.0, 60.0));
    wheel(&mut w, 2.0);
    assert_eq!(w.hands.app.scrolled("scroll:world:code"), down);
    // Nor through the launcher's veil.
    world(&mut w, |x, _| x.desk.close("files"));
    w.click("world:apps");
    w.point(middle);
    wheel(&mut w, 2.0);
    assert_eq!(w.hands.app.scrolled("scroll:world:code"), down);
}

#[test]
fn the_window_s_own_words_put_it_down_and_away_and_its_menu_does_the_rest() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files, BuiltInApp::Terminal]);
    w.click("world:minimise:terminal");
    assert!(world(&mut w, |x, _| x.desk.desk.window("terminal").expect("open").minimised));
    assert!(!w.has("world:title:terminal"));
    w.click("world:maximise:files");
    assert_eq!(mode(&mut w, "files"), WindowMode::Maximised);
    w.right_click("world:title:files");
    let said = ["Minimise", "Restore", "Snap left | Alt Shift \u{2190}", "Snap right | Alt Shift \u{2192}"];
    assert_eq!(w.menu()[..4], said);
    assert_eq!(w.menu()[4..], ["Keep | Never put away", "Close"]);
    w.click("menu:world:right");
    assert_eq!(mode(&mut w, "files"), WindowMode::Snapped);
    w.click("world:close:files");
    assert!(world(&mut w, |x, _| !x.desk.desk.is_open("files")));
}

#[test]
fn at_the_window_s_own_edges_a_bar_is_still_a_bar() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    double(&mut w, "world:title:files");
    let [_, top, right, _] = w.hands.page.press_at("world:close:files").expect("its close");
    assert_eq!((top, right), (48.0, 1366.0), "against the bar and the edge of the glass");
    w.click_at((1365.0, 48.0), Button::Primary);
    assert!(world(&mut w, |x, _| !x.desk.desk.is_open("files")));
    // A hand that carries a window off the glass lets go of it there, and it can still be taken hold of.
    open(&mut w, &[BuiltInApp::Files]);
    let bar = w.at("world:title:files");
    drag(&mut w, bar, (1900.0, 1500.0));
    let r = rect(&mut w, "files");
    let full = world(&mut w, |x, _| x.desk.area.full);
    assert!(r.right() <= full.right() && r.bottom() <= full.bottom(), "{r:?}");
}

// ---- Icons and the taskbar ----

#[test]
fn a_click_picks_an_icon_and_a_double_click_opens_it() {
    let mut w = desk();
    w.click("world:icon:terminal");
    assert_eq!(front(&mut w), None);
    assert_eq!(world(&mut w, |x, _| x.desk.selected_icon.clone()).as_deref(), Some("terminal"));
    double(&mut w, "world:icon:terminal");
    assert_eq!(front(&mut w).as_deref(), Some("terminal"));
    // Two slow clicks are two clicks.
    w.click("world:close:terminal");
    w.click("world:icon:terminal");
    w.click("world:icon:terminal");
    assert_eq!(front(&mut w), None);
}

#[test]
fn an_icon_is_dragged_to_a_cell_and_put_back_in_order() {
    let mut w = desk();
    let was = w.at("world:icon:files");
    drag(&mut w, was, (was.0 + 2.0 * 96.0 + 10.0, was.1 + 28.0 + 3.0 * 80.0 - 12.0));
    let cell = world(&mut w, |x, _| x.desk.desk.icons.iter().map(|c| (c.app.clone(), c.col, c.row)).next());
    assert_eq!(cell, Some(("files".to_string(), 2, 3)));
    let now = w.at("world:icon:files");
    assert_eq!((now.0 - was.0, now.1 - was.1), (192.0, 28.0 + 240.0));
    w.click_at((700.0, 700.0), Button::Secondary);
    assert_eq!(w.menu()[2], "Tidy icons");
    w.click("menu:world:tidy");
    assert_eq!(w.at("world:icon:files"), was);
    w.click_at((700.0, 700.0), Button::Secondary);
    assert_eq!(w.menu()[..2], ["[Show desktop | Minimise every window]", "[Put windows away | All but the kept]"]);
}

#[test]
fn every_icon_stands_over_the_taskbar_in_a_short_window() {
    // The least size a window has, and one a little larger; with an icon put far off on a larger screen (B325, B341).
    for size in [(1024, 680), (1280, 720)] {
        let mut w = over(Form::Desk, size, 1.0);
        world(&mut w, |x, _| x.desk.apply(&DeskOp::MoveIcon { app: "files".into(), col: 14, row: 9 }));
        let foot = world(&mut w, |x, _| x.desk.area.full.h) as f32 + 48.0;
        for app in BuiltInApp::ENTRIES {
            let (x, y) = w.at(&format!("world:icon:{}", app.id()));
            assert!(x + 44.0 <= size.0 as f32 && y + 40.0 <= foot, "{} at {x}, {y} on {size:?}", app.id());
        }
        // The last of them is pressed where it stands, not the taskbar over it.
        double(&mut w, "world:icon:effects");
        assert_eq!(front(&mut w).as_deref(), Some("effects"));
    }
}

#[test]
fn the_taskbar_s_names_open_bring_forward_put_down_and_close() {
    let mut w = desk();
    assert!(!w.has("world:cell:library"), "only what is pinned, and what is open");
    w.click("world:cell:files");
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    w.click("world:cell:editor");
    w.click("world:cell:files");
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    w.click("world:cell:files");
    assert!(world(&mut w, |x, _| x.desk.desk.window("files").expect("open").minimised));
    let at = w.at("world:cell:editor");
    w.click_at(at, Button::Middle);
    assert!(world(&mut w, |x, _| !x.desk.desk.is_open("editor")));
    // The middle button is nobody else's: what it is on is not pressed.
    w.click_at(w.at("world:cell:terminal"), Button::Middle);
    w.click_at(w.at("world:apps"), Button::Middle);
    assert!(world(&mut w, |x, _| !x.desk.desk.is_open("terminal") && !x.desk.launcher_open));
}

#[test]
fn what_is_pinned_is_this_device_s() {
    let mut w = desk();
    w.right_click("world:icon:library");
    assert_eq!(w.menu(), ["Open", "Pin | To the taskbar"]);
    w.click("menu:world:pin");
    assert!(w.has("world:cell:library"));
    assert_eq!(w.hands.app.settings().world.pinned.last().map(String::as_str), Some("library"));
    w.right_click("world:cell:library");
    assert_eq!(w.menu()[..3], ["Open", "Unpin | To the taskbar", "[Close]"]);
    w.click("menu:world:pin");
    assert!(!w.has("world:cell:library"));
}

// ---- The launcher, the notices and the keys ----

#[test]
fn the_launcher_opens_with_the_keys_in_its_search_and_enter_opens_the_first_found() {
    let mut w = desk();
    w.alt("0");
    w.typed("term");
    assert!(w.says("App") && w.says("Terminal"));
    w.key("enter");
    assert_eq!(front(&mut w).as_deref(), Some("terminal"));
    assert!(!w.has("world:field:search"));
    // It opens empty again, and Esc puts it away before anything else.
    w.click("world:apps");
    assert!(w.says("Worlds"));
    w.typed("plan");
    assert!(w.says("notes/plan.md"));
    w.key("escape");
    assert!(!w.has("world:field:search"));
    assert_eq!(front(&mut w).as_deref(), Some("terminal"), "never a window");
    w.click("world:apps");
    w.typed("nothing of the kind");
    assert!(w.says("Nothing here is called that."));
    w.click_at((1_200.0, 200.0), Button::Primary);
    assert!(!w.has("world:field:search"), "a press on the veil closes it");
    assert_eq!(front(&mut w).as_deref(), Some("terminal"), "and goes no further");
}

#[test]
fn a_new_world_is_made_opened_and_opened_again_next_time() {
    let mut w = desk();
    w.click("world:bar:new");
    let made = world(&mut w, |x, _| x.open.clone().expect("a world"));
    assert_eq!(made.title, "deck study", "about the deck in the builder");
    assert_eq!(made.scope.as_deref(), Some("deck:made-up"));
    assert_eq!(w.hands.app.settings().world.open.as_ref(), Some(&made.id));
    w.click("world:bar:worlds");
    assert_eq!(w.menu(), ["[deck study | 0 pages]", "deck openings | 16 pages", "New world | Alt N"]);
    w.click("menu:worlds:wstudio");
    assert_eq!(world(&mut w, |x, _| x.open.clone().expect("a world").id), "wstudio");
}

#[test]
fn a_notice_stays_while_the_pointer_is_on_it_and_goes_in_its_time_without_it() {
    let mut w = desk();
    world(&mut w, |x, _| {
        x.desk.clock = || 5_000_000;
        x.clock = x.desk.clock;
        x.desk.notify(world_notices::run_finished("a.js", 4_000, 0, 1, false));
    });
    let r = w.hands.rect("scroll:wall:toast");
    w.point((r[0] + 6.0, r[1] + 6.0));
    world(&mut w, |x, _| {
        x.clock = || 5_060_000;
        x.desk.clock = x.clock;
    });
    w.settled();
    assert!(w.says("Run finished"), "held");
    w.point((700.0, 300.0));
    world(&mut w, |x, _| {
        x.clock = || 5_120_000;
        x.desk.clock = x.clock;
    });
    w.settled();
    assert!(!w.says("Run finished"));
    // It is in the tray, unread until that is opened.
    assert!(w.says("1"));
    w.click("world:notices");
    assert!(w.says("Run finished") && !w.says("1"));
    w.click("world:notice:tray:1");
    assert_eq!(front(&mut w).as_deref(), Some("terminal"));
}

#[test]
fn the_desk_s_keys_open_walk_and_place_the_windows() {
    let mut w = desk();
    world(&mut w, |x, _| x.desk.clock = ticking);
    w.alt("1");
    w.alt("2");
    w.alt("3");
    assert_eq!(front(&mut w).as_deref(), Some("terminal"));
    // Held, the key walks them, and its letting go chooses.
    holding(&mut w, true);
    ctrl(&mut w, "backquote");
    ctrl(&mut w, "backquote");
    assert_eq!(front(&mut w).as_deref(), Some("terminal"), "not yet");
    holding(&mut w, false);
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    let snap = |w: &mut Window, key: &str| {
        w.hands.dispatch(Input::Key(key, false, true, true));
    };
    snap(&mut w, "left");
    assert_eq!(mode(&mut w, "files"), WindowMode::Snapped);
    snap(&mut w, "up");
    assert_eq!(mode(&mut w, "files"), WindowMode::Maximised);
    ctrl(&mut w, "m");
    assert!(world(&mut w, |x, _| x.desk.desk.window("files").expect("open").minimised));
    let next = front(&mut w).expect("the next is in front");
    ctrl(&mut w, "w");
    assert!(world(&mut w, |x, _| !x.desk.desk.is_open(&next)));
}

#[test]
fn with_nothing_in_front_the_arrows_walk_the_icons_and_enter_opens_one() {
    let mut w = desk();
    w.key("down");
    w.key("down");
    w.key("right");
    w.key("up");
    assert_eq!(world(&mut w, |x, _| x.desk.selected_icon.clone()).as_deref(), Some("editor"));
    w.key("enter");
    assert_eq!(front(&mut w).as_deref(), Some("editor"));
    // A window in front has the keys.
    w.key("down");
    assert_eq!(world(&mut w, |x, _| x.desk.selected_icon.clone()).as_deref(), Some("editor"));
}

// ---- Files, the Editor and the Terminal ----

#[test]
fn a_file_is_picked_opened_renamed_and_deleted() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    w.click("world:file:engine.py");
    assert_eq!(world(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("openings.js"));
    double(&mut w, "world:file:engine.py");
    assert_eq!(world(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("engine.py"));
    world(&mut w, |x, _| x.desk.close("editor"));
    w.right_click("world:file:engine.py");
    w.click("menu:world:rename");
    assert!(w.says("Rename engine.py"));
    w.typed("3");
    w.key("enter");
    assert!(world(&mut w, |x, _| x.files.contains(&"engine.py3".to_string())), "Enter makes it so, and closes it");
    assert!(!w.says("Rename engine.py"));
    w.right_click("world:file:engine.py3");
    assert_eq!(w.menu()[2], "[Run]", "only what runs is run");
    w.click("menu:world:delete");
    w.click("world:dialog:do");
    assert!(world(&mut w, |x, _| !x.files.contains(&"engine.py3".to_string())));
    w.click("world:files:new");
    w.hands.chooses("a file's name");
    (0..2).for_each(|_| w.key("backspace"));
    assert_eq!(w.why_not("world:dialog:do").as_deref(), Some("Give it a name"));
    // A path a world cannot have makes nothing.
    w.typed("a b.js");
    w.click("world:dialog:do");
    assert_eq!(world(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("README.md"));
    w.hands.dispatch(Input::Key("a", true, false, false));
    w.typed("lib/b.js");
    w.click("world:dialog:do");
    assert_eq!(world(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("lib/b.js"));
    assert_eq!(front(&mut w).as_deref(), Some("editor"));
}

#[test]
fn the_editor_is_typed_into_and_saved_as_it_lets_go_of_the_keys() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Editor]);
    let r = w.hands.page.press_at("world:field:code").expect("the code");
    // The caret goes where it was pressed: the start of the second line.
    w.click_at((r[0] + 1.0, r[1] + 30.0), Button::Primary);
    w.typed("x");
    assert!(world(&mut w, |x, _| x.editor_text.split('\n').nth(1) == Some("xvar deck = ygo.deck();")));
    assert!(w.says("Edited"));
    for key in ["down", "end", "enter"] {
        w.key(key);
    }
    w.typed("y");
    assert!(world(&mut w, |x, _| x.editor_text.split('\n').nth(3) == Some("y")));
    // Its letters are letters: `f` would follow Ai, were nothing written.
    let follow = w.hands.app.settings().world.follow;
    w.key("f");
    assert_eq!(w.hands.app.settings().world.follow, follow);
    let on_disk = |w: &mut Window| world(w, |x, _| x.peek("openings.js").expect("the file"));
    assert!(!on_disk(&mut w).contains("xvar"));
    w.click_at((700.0, 700.0), Button::Primary);
    assert!(on_disk(&mut w).contains("xvar"), "kept as the keys leave it");
    assert!(w.says("Saved"));
}

/// Only the lines near what is in view are laid out of a long file: the caret and what is chosen are the whole text's all the
/// same, and up and down go on past what is laid out.
#[test]
fn far_down_a_long_file_the_caret_is_the_whole_text_s() {
    let mut w = desk();
    let text = (0..900).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
    world(&mut w, |x, app| {
        x.write(app, "long.js", &text, YOU).expect("written");
        x.open_in_editor(app, "long.js");
    });
    let code = "world:field:code";
    let line = |w: &mut Window, i: usize| world(w, |x, _| x.editor_text.split('\n').nth(i).map(str::to_string));
    w.hands.app.scrolls.insert("scroll:world:code".into(), 3_000.0);
    w.hands.lay_out();
    let (first, end) = w.hands.page.part_of(code).expect("the code");
    let long = world(&mut w, |x, _| x.editor_text.len());
    assert!(first > 0 && end < long, "a part of it: {first} to {end} of {long}");
    let view = w.hands.page.targets("scroll:world:code").first().expect("its view").1;
    let at = (w.hands.page.press_at(code).expect("the code")[0] + 1.0, view[1] + 90.0);
    w.click_at(at, Button::Primary);
    let near = {
        let place = w.hands.page.caret_at(code, at.0, at.1).expect("a letter");
        world(&mut w, |x, _| x.editor_text[..place].matches('\n').count())
    };
    assert!((140..180).contains(&near), "far down: {near}");
    w.typed("x");
    assert_eq!(line(&mut w, near), Some(format!("xline {near}")));
    // Down two and to its start, then the line's words chosen and typed over.
    for key in ["down", "down", "home"] {
        w.key(key);
    }
    w.hands.dispatch(Input::Key("end", false, true, false));
    w.typed("all of it");
    assert_eq!(line(&mut w, near + 2).as_deref(), Some("all of it"));
    // Scrolled away from it, the lines round the caret are not laid out, and up is still the line over it.
    w.hands.app.scrolls.insert("scroll:world:code".into(), 0.0);
    w.hands.lay_out();
    assert!(w.hands.page.caret_place().is_none(), "the caret is not in view");
    w.key("up");
    w.typed("y");
    assert!(line(&mut w, near + 1).is_some_and(|line| line.contains('y')), "{:?}", line(&mut w, near + 1));
    // All of it chosen is all of the file's.
    ctrl(&mut w, "a");
    w.key("delete");
    assert_eq!(world(&mut w, |x, _| x.editor_text.clone()), "");
}

#[test]
fn while_ai_types_the_editor_is_not_the_person_s_until_they_take_it() {
    let mut w = desk();
    w.hands.app.update_settings(|s| s.world.typing = 90);
    let text = "print(1);\n".repeat(200);
    world(&mut w, |x, app| {
        x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("slow.js".into()));
        x.write(app, "slow.js", &text, neue_core::world::world::AI).expect("typing");
    });
    w.settled();
    assert!(world(&mut w, |x, _| x.is_typing()));
    assert_eq!(w.why_not("world:field:code").as_deref(), Some("Ai is still typing"));
    w.click("world:editor:take");
    assert!(world(&mut w, |x, _| !x.is_typing() && x.editor_text == text));
    let r = w.hands.page.press_at("world:field:code").expect("the code");
    w.click_at((r[0] + 1.0, r[1] + 10.0), Button::Primary);
    w.typed("// mine ");
    let refused = world(&mut w, |x, app| x.write(app, "slow.js", "theirs", neue_core::world::world::AI));
    assert!(refused.is_err(), "what they changed is not written over");
}

/// B948: what a window held of its own goes as it is put away, and all of them as the page is left.
#[test]
fn a_file_picked_and_half_a_line_go_with_their_windows_and_with_the_page() {
    for closes in [true, false] {
        let mut w = desk();
        open(&mut w, &[BuiltInApp::Files, BuiltInApp::Terminal]);
        let begins = |w: &mut Window| {
            world(w, |x, _| x.desk.focus("files"));
            w.click("world:file:engine.py");
            assert_eq!(world(w, |x, _| x.picked.clone()).as_deref(), Some("engine.py"));
            world(w, |x, _| x.desk.focus("terminal"));
            w.click("world:field:prompt");
            w.typed("half a line");
            assert!(w.says("half a line"));
        };
        begins(&mut w);
        if closes {
            // One of the two leaves the other's as it is.
            world(&mut w, |x, _| x.desk.close("files"));
            assert_eq!(world(&mut w, |x, _| x.picked.clone()), None);
            assert!(w.says("half a line"));
            world(&mut w, |x, _| x.desk.close("terminal"));
            open(&mut w, &[BuiltInApp::Files, BuiltInApp::Terminal]);
        } else {
            w.go(PageId::Builder);
            w.go(PageId::World);
        }
        assert_eq!(world(&mut w, |x, _| x.picked.clone()), None, "closes {closes}");
        assert!(!w.says("half a line"), "closes {closes}");
        begins(&mut w);
    }
}

#[test]
fn a_line_typed_at_the_terminal_runs_and_is_brought_back() {
    let mut w = desk();
    world(&mut w, |x, _| x.terminal = Vec::new());
    open(&mut w, &[BuiltInApp::Terminal]);
    w.click("world:field:prompt");
    w.typed("js print('<b>2 + 2</b> = ' + (2 + 2))");
    w.key("enter");
    heard(&mut w);
    assert!(w.says("<b>2 + 2</b> = 4"), "what a script prints is words");
    w.typed("ls lib");
    w.key("enter");
    assert!(w.says("lib/hands.js"));
    w.key("up");
    w.key("up");
    w.key("down");
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("ls lib"));
    for _ in 0.."ls lib".len() {
        w.key("backspace");
    }
    w.typed("cat REA");
    w.key("tab");
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("cat README.md"));
}

#[test]
fn the_terminal_keeps_up_with_its_last_line_only_while_its_reader_is_there() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Terminal]);
    long(&mut w);
    open(&mut w, &[BuiltInApp::Terminal]);
    w.settled();
    let end = |w: &Window| w.hands.page.scroll("scroll:world:terminal").expect("its lines");
    // Its window opened on more than it holds is at its last line, and goes on with it (B670).
    let (at, most) = end(&w);
    assert!(most > 0 && at == most, "{at} of {most}");
    world(&mut w, |x, _| x.line(LineKind::Out, "followed at once"));
    w.settled();
    assert!(end(&w).0 > at && end(&w).0 == end(&w).1);
    let r = rect(&mut w, "terminal");
    w.point((r.center().x as f32, r.center().y as f32 + 48.0));
    wheel(&mut w, 100.0);
    world(&mut w, |x, _| x.line(LineKind::Out, "followed"));
    w.settled();
    let (at, most) = end(&w);
    assert_eq!(at, most);
    wheel(&mut w, -3.0);
    let read = end(&w).0;
    assert!(read < most);
    world(&mut w, |x, _| x.line(LineKind::Out, "one more"));
    w.settled();
    assert_eq!(end(&w).0, read, "never under the reader's hand");
    wheel(&mut w, 100.0);
    world(&mut w, |x, _| x.line(LineKind::Out, "and another"));
    w.settled();
    assert_eq!(end(&w).0, end(&w).1);
}

/// The terminal holds two thousand lines and goes on: its last is in sight though it grows no more, and not while its reader is
/// further up (B670).
#[test]
fn a_terminal_that_holds_its_most_lines_still_shows_the_newest() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Terminal]);
    world(&mut w, |x, _| (0..2_000).for_each(|i| x.line(LineKind::Out, format!("line {i}"))));
    w.settled();
    assert!(w.says("line 1999"));
    world(&mut w, |x, _| x.line(LineKind::Out, "the newest\nof two lines"));
    w.settled();
    let (at, most) = w.hands.page.scroll("scroll:world:terminal").expect("its lines");
    assert_eq!(at, most, "{:?}", w.said());
    let r = rect(&mut w, "terminal");
    w.point((r.center().x as f32, r.center().y as f32));
    wheel(&mut w, -8.0);
    let read = w.hands.page.scroll("scroll:world:terminal").expect("its lines").0;
    world(&mut w, |x, _| x.line(LineKind::Out, "one more"));
    w.settled();
    assert!(w.hands.page.scroll("scroll:world:terminal").expect("its lines").0 <= read);
}

/// A name a world refuses is said in its dialog, which stays with what was typed (B669).
#[test]
fn a_name_refused_is_said_and_its_dialog_stays() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    let files = world(&mut w, |x, _| x.files.clone());
    w.click("world:files:new");
    w.typed("../out.md");
    w.click("world:dialog:do");
    assert!(w.mentions("is not a path inside the world"), "{:?}", w.said());
    assert!(w.says("New file"), "it stays with what was typed");
    w.typed("x");
    assert!(!w.mentions("is not a path inside the world"), "another name is not refused yet");
    assert_eq!(world(&mut w, |x, _| x.files.clone()), files);
    w.key("escape");
    w.right_click("world:file:engine.py");
    w.click("menu:world:rename");
    w.hands.dispatch(Input::Key("a", true, false, false));
    w.typed("openings.js");
    w.key("enter");
    assert!(w.says("Rename engine.py") && w.says("There is a openings.js already."));
    assert_eq!(world(&mut w, |x, _| x.files.clone()), files);
    w.hands.dispatch(Input::Key("a", true, false, false));
    w.typed("lib/engine.py");
    w.key("enter");
    assert!(!w.says("Rename engine.py"));
    assert!(world(&mut w, |x, _| x.files.contains(&"lib/engine.py".to_string())));
}

// ---- By itself ----

#[test]
fn at_rest_the_page_asks_for_its_clock_alone_and_off_it_for_nothing() {
    let mut w = desk();
    world(&mut w, |x, _| {
        x.clock = || 5_000_000;
        x.desk.clock = x.clock;
    });
    open(&mut w, &[BuiltInApp::Files, BuiltInApp::Editor]);
    w.hands.wait(2_000);
    let (mut frames, end) = (0, w.hands.clock + 600_000);
    while let Some(at) = w.hands.shell.wakes(&w.hands.app, w.hands.clock).filter(|at| *at <= end) {
        w.hands.clock = w.hands.clock.max(at) + 1;
        // The wall's clock stands still here, so a minute's turn is always as far off as it was.
        frames += i32::from(w.hands.dispatch(Input::Tick).redraw);
        assert!(at > w.hands.clock - 60_002);
        if w.hands.clock > end - 540_000 {
            break;
        }
    }
    assert_eq!(frames, 0);
    w.go(PageId::Decks);
    assert_eq!(w.hands.shell.wakes(&w.hands.app, w.hands.clock), None);
}

#[test]
fn ai_goes_to_its_icon_then_rests_and_the_ring_breathes_only_while_somebody_is_there() {
    let mut w = desk();
    w.hands.app.ambient.input(w.hands.clock);
    world(&mut w, |x, app| x.arrive(app, BuiltInApp::Editor, &AiDoes::Write("a.js".into())));
    w.settled();
    assert!(!w.has("world:title:editor"), "it goes there first");
    let from = world(&mut w, |x, _| x.desk.avatar.pose.at);
    w.hands.wait(700);
    assert_ne!(world(&mut w, |x, _| x.desk.avatar.pose.at), from);
    w.hands.wait(3_000);
    assert!(world(&mut w, |x, _| x.desk.avatar.wakes().is_none()), "it is where it was going, and asks for no more");
    assert!(w.has("world:title:editor"), "it got to the icon, and the window opened");
    // It waits on the person.
    world(&mut w, |x, app| x.waiting(app));
    w.hands.wait(3_000);
    let waits = !w.hands.page.targets("world:ring").is_empty();
    assert!(!waits, "a question is Ai's to have asked, and there is no Ai here to ask one");
}

thread_local! {
    static CLOCK: std::cell::Cell<i64> = const { std::cell::Cell::new(5_000_000) };
}

#[test]
fn a_window_waits_for_an_avatar_that_never_comes_seven_tenths_of_a_second() {
    let mut w = desk();
    world(&mut w, |x, app| {
        x.clock = || CLOCK.get();
        x.desk.clock = x.clock;
        // Kept where it is, so that only the time is left to open it.
        x.desk.avatar.frozen = true;
        x.arrive(app, BuiltInApp::Editor, &AiDoes::Write("a.js".into()));
    });
    CLOCK.set(5_000_699);
    w.settled();
    assert!(!w.has("world:title:editor"));
    CLOCK.set(5_000_700);
    w.hands.wait(20);
    w.settled();
    assert!(w.has("world:title:editor"));
}

#[test]
fn a_run_ends_whatever_page_is_on_show_and_leaves_nothing_running() {
    quick(Duration::from_secs(1), ended_from_another_page);
}

fn ended_from_another_page() -> Duration {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Terminal]);
    w.click("world:field:prompt");
    w.typed("js for (;;) {}");
    w.key("enter");
    assert!(w.has("world:stop") && world(&mut w, |x, _| x.running().is_some()));
    w.go(PageId::Decks);
    world(&mut w, |x, _| x.stop());
    let began = Instant::now();
    heard(&mut w);
    let took = began.elapsed();
    w.go(PageId::World);
    assert!(!w.has("world:stop"));
    took
}

// ---- A finger, and a phone ----

#[test]
fn a_finger_opens_at_a_tap_moves_a_window_by_its_bar_and_holds_for_a_menu() {
    let mut w = over(Form::Tablet, (2560, 1600), 2.0);
    w.tap("world:icon:files");
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    assert!(!w.hands.page.presses().iter().any(|(p, _)| p.name.starts_with("world:edge:")), "no edges to a finger");
    let (was, bar) = (rect(&mut w, "files"), w.at("world:title:files"));
    w.hands.drag(bar, (bar.0 + 200.0, bar.1 + 100.0), 10);
    let now = rect(&mut w, "files");
    assert!((90.0..=100.0).contains(&(now.x - was.x)), "{was:?} {now:?}");
    let bar = w.at("world:title:files");
    w.hands.finger(0, FingerPhase::Down, bar);
    w.hands.wait(700);
    assert_eq!(w.menu()[0], "Minimise");
    w.hands.finger(0, FingerPhase::Up, bar);
    assert_eq!(w.menu()[0], "Minimise", "the lift is not a press of anything");
    // A tap on a file opens it; a finger along the list runs it.
    w.key("escape");
    w.tap("world:file:engine.py");
    assert_eq!(world(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("engine.py"));
}

#[test]
fn a_phone_has_one_app_at_a_time_and_its_dock() {
    let mut w = phone();
    assert!(w.has("world:field:search"), "with nothing open the launcher is the page");
    w.tap("world:open:apps:editor");
    w.tap("world:dock:apps");
    w.tap("world:open:apps:files");
    assert!(w.says("Files") && w.says("files/"));
    // Across the dock, the next app that is open.
    let dock = w.at("world:dock:switch");
    w.hands.drag(dock, (dock.0 - 300.0, dock.1), 8);
    w.hands.clock += 1_000;
    assert_eq!(front(&mut w).as_deref(), Some("editor"));
    // Up it, the launcher.
    w.hands.drag(dock, (dock.0, dock.1 - 300.0), 8);
    w.hands.clock += 1_000;
    assert!(world(&mut w, |x, _| x.desk.launcher_open));
    assert!(w.hands.shell.back(&mut w.hands.app), "Back closes it");
    w.settled();
    w.tap("world:dock:switch");
    assert!(w.says("Open apps") && w.says("Swipe a row left to close it."));
    let row = w.at("world:row:editor");
    w.hands.drag(row, (row.0 - 200.0, row.1), 6);
    w.hands.clock += 1_000;
    assert!(world(&mut w, |x, _| x.desk.desk.is_open("editor")), "not far enough");
    w.hands.drag(row, (row.0 - 330.0, row.1), 6);
    w.hands.clock += 1_000;
    assert!(world(&mut w, |x, _| !x.desk.desk.is_open("editor")));
    w.tap("world:row:files");
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    assert!(!world(&mut w, |x, _| x.desk.phone_switcher));
}

// ---- A hand, more closely ----

/// Two clicks at `from` and `to`, the second down so long after the first came up.
fn twice(w: &mut Window, from: (f32, f32), to: (f32, f32), apart: i64) {
    for (at, then) in [(from, apart), (to, 2_000)] {
        w.point(at);
        w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        w.hands.clock += then;
    }
}

#[test]
fn two_clicks_are_one_double_click_only_near_each_other_soon_and_on_one_thing() {
    let mut w = desk();
    let icon = w.at("world:icon:files");
    twice(&mut w, icon, icon, 300);
    assert_eq!(front(&mut w), None, "too long after");
    twice(&mut w, icon, (icon.0 + 37.0, icon.1), 100);
    assert_eq!(front(&mut w), None, "too far away");
    let other = w.at("world:icon:editor");
    twice(&mut w, icon, other, 100);
    assert_eq!((front(&mut w), world(&mut w, |x, _| x.desk.selected_icon.clone())), (None, Some("editor".into())));
    twice(&mut w, icon, (icon.0 + 30.0, icon.1), 299);
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    // A third click soon after is the first of another two.
    let mut w = desk();
    twice(&mut w, icon, icon, 100);
    w.hands.clock -= 1_950;
    world(&mut w, |x, _| x.desk.close("files"));
    w.click_at(icon, Button::Primary);
    assert_eq!(front(&mut w), None);
}

#[test]
fn a_press_on_the_desktop_puts_away_what_stands_over_it_and_ends_the_receding() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    world(&mut w, |x, app| {
        x.arrive_now(app, &BuiltInApp::Terminal.app(), &AiDoes::Run("a.js".into()));
        x.desk.selected_icon = Some("editor".into());
        x.desk.recede_broken = false;
        x.desk.last_input = 0;
    });
    // Beside everything: the desktop's own ground.
    let [_, top, right, _] = w.hands.rect("world:desktop");
    let ground = (right - 4.0, top + 4.0);
    w.click_at(ground, Button::Primary);
    world(&mut w, |x, _| {
        assert!(x.desk.selected_icon.is_none());
        assert!(x.desk.recede_broken && x.desk.last_input > 0 && x.desk.desk.front.is_none());
        (x.desk.recede_broken, x.desk.last_input) = (false, 0);
        x.desk.launcher_open = true;
    });
    w.click_at(ground, Button::Primary);
    assert!(!world(&mut w, |x, _| std::mem::replace(&mut x.desk.tray_open, true) || x.desk.launcher_open));
    w.click_at(ground, Button::Primary);
    assert!(!world(&mut w, |x, _| x.desk.tray_open));
    // An icon picked, dragged or a bar pulled is the person's hand as well.
    let touched = |w: &mut Window| {
        world(w, |x, _| std::mem::take(&mut x.desk.recede_broken) && std::mem::take(&mut x.desk.last_input) > 0)
    };
    w.click("world:icon:editor");
    assert!(touched(&mut w));
    let icon = w.at("world:icon:library");
    hold(&mut w, icon, (icon.0 + 40.0, icon.1 + 40.0));
    assert!(touched(&mut w) && world(&mut w, |x, _| x.desk.selected_icon.as_deref() == Some("library")));
    w.hands.dispatch(Input::Released(icon.0 + 40.0, icon.1 + 40.0, Button::Primary));
    let bar = w.at("world:title:files");
    hold(&mut w, bar, (bar.0 + 40.0, bar.1 + 40.0));
    assert!(touched(&mut w));
    w.hands.dispatch(Input::Released(bar.0 + 40.0, bar.1 + 40.0, Button::Primary));
    let edge = w.at("world:edge:LEFT:files");
    hold(&mut w, edge, (edge.0 + 40.0, edge.1));
    assert!(touched(&mut w));
}

#[test]
fn ai_is_picked_up_and_goes_back_to_its_work_when_it_is_let_go() {
    let mut w = desk();
    world(&mut w, |x, app| x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("a.js".into())));
    w.settled();
    w.hands.wait(3_000);
    let at = w.at("world:avatar");
    let stands = |w: &mut Window| world(w, |x, _| x.desk.avatar.pose.at);
    let was = stands(&mut w);
    hold(&mut w, at, (at.0 + 200.0, at.1 + 100.0));
    let now = stands(&mut w);
    assert_eq!((now.x - was.x, now.y - was.y), (200.0, 100.0), "it is under the hand");
    w.hands.wait(500);
    assert_eq!(stands(&mut w), now, "and stays there");
    w.hands.dispatch(Input::Released(at.0 + 200.0, at.1 + 100.0, Button::Primary));
    w.hands.wait(3_000);
    assert_eq!(stands(&mut w), was);
    // Turned from while it is held, it is let go.
    hold(&mut w, at, (at.0 + 200.0, at.1));
    w.go(PageId::Decks);
    assert!(!world(&mut w, |x, _| x.desk.avatar.held));
    w.go(PageId::World);
    w.hands.dispatch(Input::Released(at.0 + 200.0, at.1, Button::Primary));
    w.hands.wait(3_000);
    // A click on it opens what it thinks.
    w.click("world:avatar");
    assert_eq!(front(&mut w).as_deref(), Some("thoughts"));
}

#[test]
fn one_hand_at_a_time_and_a_finger_that_rested_or_strayed_opens_nothing() {
    let mut w = over(Form::Tablet, (2560, 1600), 2.0);
    let (files, editor) = (w.at("world:icon:files"), w.at("world:icon:editor"));
    w.hands.finger(0, FingerPhase::Down, files);
    w.hands.finger(1, FingerPhase::Down, editor);
    w.hands.finger(1, FingerPhase::Up, editor);
    assert_eq!(front(&mut w), None, "the second finger is nobody's");
    w.hands.finger(0, FingerPhase::Up, files);
    assert_ne!(front(&mut w).as_deref(), Some("editor"));
    let mut w = over(Form::Tablet, (2560, 1600), 2.0);
    w.hands.finger(0, FingerPhase::Down, files);
    w.hands.finger(0, FingerPhase::Moved, (files.0 + 50.0, files.1));
    w.hands.finger(0, FingerPhase::Up, (files.0 + 50.0, files.1));
    assert_eq!(front(&mut w), None, "it strayed");
    w.hands.finger(0, FingerPhase::Down, files);
    w.hands.clock += 1_500;
    w.hands.finger(0, FingerPhase::Up, files);
    assert_eq!(front(&mut w), None, "it rested");
    w.hands.finger(0, FingerPhase::Down, files);
    w.hands.clock += 100;
    w.hands.finger(0, FingerPhase::Up, files);
    assert_eq!(front(&mut w).as_deref(), Some("files"));
}

// ---- The page's own acts ----

/// One of the World's acts, as the palette asks for it.
fn act(w: &mut Window, action: DeskAction) {
    w.hands.app.run(action);
    w.settled();
}

#[test]
fn the_browser_s_tabs_go_by_their_keys_and_only_with_it_in_front() {
    let mut w = desk();
    let tabs = |w: &mut Window| {
        world(w, |x, _| {
            let t = &x.desk.desk.tabs;
            let at = t.tabs.iter().position(|tab| Some(&tab.id) == t.selected.as_ref());
            (t.current().map(|t| t.address.clone()).unwrap_or_default(), at, t.tabs.len())
        })
    };
    act(&mut w, DeskAction::WorldTabNew);
    assert_eq!((front(&mut w).as_deref(), tabs(&mut w)), (Some("browser"), ("world://home".to_string(), Some(0), 1)));
    for board in ["b1", "b2"] {
        world(&mut w, |x, _| x.open_address(&WorldAddress::Board(board.into())));
    }
    let on = |w: &mut Window| tabs(w).1;
    assert_eq!(on(&mut w), Some(2));
    act(&mut w, DeskAction::WorldTabNext);
    assert_eq!(on(&mut w), Some(0), "round to the first");
    act(&mut w, DeskAction::WorldTabPrevious);
    assert_eq!(on(&mut w), Some(2));
    act(&mut w, DeskAction::WorldTab2);
    assert_eq!(on(&mut w), Some(1));
    world(&mut w, |x, _| {
        let t = &x.desk.desk.tabs;
        let next = t.go(t.selected.as_deref().expect("one"), "world://boards/b5");
        x.desk.apply(&DeskOp::Tabs(next));
    });
    act(&mut w, DeskAction::WorldTabBack);
    assert_eq!(tabs(&mut w).0, "world://boards/b1");
    act(&mut w, DeskAction::WorldTabForward);
    assert_eq!(tabs(&mut w).0, "world://boards/b5");
    act(&mut w, DeskAction::WorldClose);
    assert_eq!((tabs(&mut w).2, front(&mut w).as_deref()), (2, Some("browser")), "a tab, and not the window");
    // With another window in front they are nobody's, but a number brings the Browser.
    open(&mut w, &[BuiltInApp::Files]);
    let was = tabs(&mut w);
    for action in [
        DeskAction::WorldTabNext,
        DeskAction::WorldTabPrevious,
        DeskAction::WorldTabBack,
        DeskAction::WorldTabForward,
        DeskAction::WorldTabAddress,
    ] {
        act(&mut w, action);
        assert_eq!((tabs(&mut w), front(&mut w).as_deref()), (was.clone(), Some("files")), "{action:?}");
    }
    act(&mut w, DeskAction::WorldTab1);
    assert_eq!((on(&mut w), front(&mut w).as_deref()), (Some(0), Some("browser")));
}

#[test]
fn the_world_s_acts_run_stop_follow_and_put_away() {
    let mut w = desk();
    let said = |w: &Window| w.hands.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
    world(&mut w, |x, _| x.show_file(None));
    act(&mut w, DeskAction::WorldRun);
    assert_eq!(said(&w), "Open a file first");
    world(&mut w, |x, app| {
        x.write(app, "a.js", "for (;;) {}", YOU).expect("a file");
        x.show_file(Some("a.js".into()));
    });
    act(&mut w, DeskAction::WorldRun);
    assert!(world(&mut w, |x, _| x.running().is_some()));
    act(&mut w, DeskAction::WorldStop);
    heard(&mut w);
    let follows = |w: &Window| w.hands.app.settings().world.follow;
    let was = follows(&w);
    for on in [!was, was] {
        act(&mut w, DeskAction::WorldFollow);
        let words = if on {
            "Following Ai: its window comes forward as it arrives"
        } else {
            "The desktop stays where you leave it"
        };
        assert_eq!((follows(&w), said(&w).as_str()), (on, words));
    }
    world(&mut w, |x, app| {
        app.update_settings(|s| s.world.typing = 1);
        x.write(app, "b.js", &"x".repeat(5_000), AI).expect("begun");
    });
    act(&mut w, DeskAction::WorldSkip);
    assert!(world(&mut w, |x, _| !x.is_typing()));
    // The windows, by the acts no key test above asks.
    for app in [BuiltInApp::Files, BuiltInApp::Editor, BuiltInApp::Terminal] {
        std::thread::sleep(Duration::from_millis(2));
        open(&mut w, &[app]);
    }
    act(&mut w, DeskAction::WorldPreviousWindow);
    assert_eq!(front(&mut w).as_deref(), Some("files"), "the one longest behind");
    let full = world(&mut w, |x, _| x.desk.area.full);
    act(&mut w, DeskAction::WorldSnapRight);
    assert!((rect(&mut w, "files").x - full.w / 2.0).abs() < 1e-9);
    act(&mut w, DeskAction::WorldSnapDown);
    assert_eq!(mode(&mut w, "files"), WindowMode::Normal);
    // What stands over the desktop goes a thing at a time, the last to have come first.
    world(&mut w, |x, _| {
        x.desk.notices = WorldNotices::default();
        x.desk.notify(Some(world_notices::waiting()));
        (x.desk.tray_open, x.desk.launcher_open) = (true, true);
    });
    let over =
        |w: &mut Window| world(w, |x, _| (x.desk.launcher_open, x.desk.tray_open, x.desk.notices.toast.is_some()));
    for left in [(false, true, true), (false, false, true), (false, false, false)] {
        w.key("escape");
        assert_eq!(over(&mut w), left);
    }
    assert!(front(&mut w).is_some(), "and never a window");
}

#[test]
fn a_new_world_is_about_the_deck_that_is_open_and_the_menu_has_them_all() {
    let mut w = Window::bare(Form::Desk, SIZE, 1.0);
    w.go(PageId::World);
    w.hands.app.builder.deck_id = None;
    let title = |w: &mut Window| world(w, |x, _| x.open.as_ref().map(|o| (o.title.clone(), o.scope.clone())));
    let shown = |w: &mut Window| {
        w.click("world:bar:worlds");
        w.menu()
    };
    assert_eq!(shown(&mut w), ["No worlds yet", "New world | Alt N"]);
    w.key("escape");
    act(&mut w, DeskAction::WorldNew);
    assert_eq!(title(&mut w), Some(("World 1".to_string(), None)));
    w.hands.app.builder.deck_id = Some("d1".into());
    w.hands.app.builder.name = "Lamp deck".into();
    act(&mut w, DeskAction::WorldNew);
    assert_eq!(title(&mut w), Some(("Lamp deck study".to_string(), Some("deck:d1".to_string()))));
    world(&mut w, |x, app| {
        x.show_file(Some("README.md".into()));
        x.person_edited("mine".into());
        app.builder.dirty = false;
    });
    assert_eq!(shown(&mut w), ["[Lamp deck study | 0 pages]", "World 1 | 0 pages", "New world | Alt N"]);
    let first = world(&mut w, |x, _| x.list[1].id.clone());
    w.click(&format!("menu:worlds:{first}"));
    assert_eq!(title(&mut w).map(|t| t.0).as_deref(), Some("World 1"));
    world(&mut w, |x, app| {
        let id = x.list.iter().find(|o| o.title == "Lamp deck study").expect("it is there").id.clone();
        x.open_world(app, &id);
        assert_eq!(x.peek("README.md").as_deref(), Some("mine"), "what was typed is kept as it is left");
    });
}

#[test]
fn the_ring_breathes_while_ai_waits_on_the_person_and_somebody_is_there() {
    let mut w = desk();
    w.hands.app.ambient.input(w.hands.clock);
    world(&mut w, |x, app| {
        app.update_settings(|s| s.world.python = false);
        x.arrive_now(app, &BuiltInApp::Terminal.app(), &AiDoes::Run("snippet.py".into()));
    });
    w.hands.wait(3_000);
    assert!(w.hands.page.targets("world:ring").is_empty(), "it is at work");
    world(&mut w, |x, app| {
        x.run(app, None, Some("print(1)"), Some("py"), 5, AI).expect_err("it is off");
    });
    // What it says is said for a while by the wall's clock, which stands still from here.
    world(&mut w, |x, _| {
        CLOCK.set(x.now());
        x.clock = || CLOCK.get();
        x.desk.clock = x.clock;
    });
    w.settled();
    assert!(!w.hands.page.targets("world:ring").is_empty(), "it waits for Python to be allowed");
    // A frame of it is all that is drawn, several a second, and none once nobody has touched anything for a while.
    let frames = |w: &mut Window, ms: i64| {
        let end = w.hands.clock + ms;
        let mut drawn = 0;
        while let Some(at) = w.hands.shell.wakes(&w.hands.app, w.hands.clock).filter(|at| *at <= end) {
            w.hands.clock = w.hands.clock.max(at) + 1;
            drawn += i32::from(w.hands.dispatch(Input::Tick).redraw);
        }
        w.hands.clock = end;
        drawn
    };
    let a_second = frames(&mut w, 1_000);
    assert!((5..=60).contains(&a_second), "{a_second}");
    frames(&mut w, 120_000);
    assert_eq!(frames(&mut w, 1_000), 0, "it rests with the person");
    w.hands.app.ambient.input(w.hands.clock);
    assert!(frames(&mut w, 1_000) >= 5);
}

// ---- What is pressed, one by one ----

/// The palette's rows that `words` finds, as they are in sight.
fn found(w: &mut Window, words: &str) -> Vec<String> {
    ctrl(w, "k");
    w.typed(words);
    let said = w.said();
    w.key("escape");
    said
}

#[test]
fn the_palette_has_the_world_s_own_rows_and_two_of_them_anywhere() {
    let mut w = desk();
    let rows = [
        ("run the file", "Run the file in the editor"),
        ("stop the run", "Stop the run"),
        ("skip ahead", "Skip ahead: Ai's typing and travel finish at once"),
        ("the launcher", "The launcher: apps and worlds"),
        ("world files", "Files"),
        ("world editor", "Editor"),
        ("world terminal", "Terminal"),
        ("world browser", "Browser"),
        ("world thoughts", "Thoughts"),
        ("world instruments", "Instruments"),
        ("everything ai knows", "Library: everything Ai knows"),
        ("asking for more", "Effects: the written effects, and asking for more"),
        ("the next window", "The next window"),
        ("close the tab", "Close the tab, else the window"),
        ("minimise", "Minimise the window"),
        ("maximise", "Maximise the window, or restore it"),
        ("snap the window l", "Snap the window left"),
        ("snap the window r", "Snap the window right"),
    ];
    let new = ("new world", "New world");
    let goldfish = ("goldfish", "Goldfish: how often the open deck reaches an end board");
    for (typed, row) in rows.into_iter().chain([new, goldfish]) {
        assert!(found(&mut w, typed).iter().any(|said| said == row), "{row}");
    }
    let follow = |w: &mut Window, on: bool| {
        w.hands.app.update_settings(|s| s.world.follow = on);
        let said = found(w, "following ai").into_iter().chain(found(w, "follow ai"));
        said.filter(|s| s.starts_with("Stay put") || s.starts_with("Follow Ai to")).collect::<Vec<_>>()
    };
    assert_eq!(follow(&mut w, true), ["Stay put: stop following Ai"]);
    assert_eq!(follow(&mut w, false), ["Follow Ai to the window it works in"]);
    // Away from the World, a new one and the goldfish are still a word away, and what only its desktop does is not.
    w.go(PageId::Decks);
    assert!(found(&mut w, "goldfish").iter().any(|said| said == goldfish.1));
    assert!(!found(&mut w, "stop the run").iter().any(|said| said == "Stop the run"));
    let many = world(&mut w, |x, _| x.list.len());
    ctrl(&mut w, "k");
    w.typed("new world");
    w.key("enter");
    assert_eq!(world(&mut w, |x, _| x.list.len()), many + 1);
    assert_eq!(w.hands.shell.page(), PageId::World);
}

#[test]
fn the_launcher_shows_five_worlds_then_all_and_opens_what_is_pressed() {
    let mut w = desk();
    world(&mut w, |x, app| {
        for i in 1..=8 {
            x.create(app, &format!("w{i}"), None, YOU);
            std::thread::sleep(Duration::from_millis(2));
        }
        x.open_in_editor(app, "README.md");
        x.person_edited("mine".into());
    });
    w.click("world:apps");
    assert!(w.has("world:worlds:all") && !w.has("world:show:wstudio"));
    w.click("world:worlds:all");
    assert!(!w.has("world:worlds:all"));
    let was = world(&mut w, |x, _| x.open.clone().expect("open").id);
    w.click("world:show:wstudio");
    assert!(!w.has("world:field:search"), "it closes behind what it opened");
    assert_eq!(world(&mut w, |x, _| x.open.clone().expect("open").id), "wstudio");
    world(&mut w, |x, app| {
        x.open_world(app, &was);
        assert_eq!(x.peek("README.md").as_deref(), Some("mine"), "what was typed was kept first");
        x.open_world(app, "wstudio");
    });
    w.click("world:apps");
    assert!(w.has("world:worlds:all"), "it is folded again next time");
    // Another of what is found, by a press.
    w.typed("hands.js");
    w.click("world:found:0");
    assert!(!w.has("world:field:search"));
    assert_eq!(world(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("lib/hands.js"));
    w.click("world:apps");
    w.click("world:open:apps:files");
    assert!(!w.has("world:field:search"));
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    w.click("world:apps");
    // Its settings are there while Ai is on, and the press leads to them (B1722).
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.click("world:settings");
    assert_eq!(w.hands.shell.page(), PageId::Settings);
    w.settled();
    assert!(w.says("Typing"), "{:?}", w.said());
    w.go(PageId::World);
    assert!(!w.has("world:field:search"));
}

#[test]
fn the_editor_s_own_words_save_run_open_and_list_the_files() {
    let mut w = desk();
    world(&mut w, |x, app| {
        x.write(app, "a.js", "print('ran a')\n", YOU).expect("a file");
        x.open_in_editor(app, "a.js");
        x.person_edited("print('ran b')\n".into());
    });
    w.click("world:editor:save");
    assert_eq!(world(&mut w, |x, _| x.peek("a.js")).as_deref(), Some("print('ran b')\n"));
    w.click("world:editor:run");
    heard(&mut w);
    assert!(world(&mut w, |x, _| x.terminal.iter().any(|line| line.text == "ran b")));
    open(&mut w, &[BuiltInApp::Editor]);
    w.click("world:editor:files");
    let menu = w.menu();
    assert!(menu.contains(&"[a.js]".to_string()) && menu.contains(&"lib/hands.js".to_string()), "{menu:?}");
    assert_eq!(menu.len(), world(&mut w, |x, _| x.files.len()));
    w.click("menu:files:lib/hands.js");
    assert_eq!(world(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("lib/hands.js"));
    // One too long to be written in here is read, and opened as a page.
    world(&mut w, |x, app| {
        x.write(app, "big.txt", &"a line of it\n".repeat(90_000), YOU).expect("a file");
        x.open_in_editor(app, "big.txt");
    });
    assert!(w.says("Over a megabyte: read-only here."));
    w.click("world:editor:page");
    let shown = world(&mut w, |x, _| x.desk.desk.tabs.tabs.iter().any(|t| t.address.contains("big.txt")));
    assert!(shown, "a tab of the Browser's");
    assert_eq!(front(&mut w).as_deref(), Some("browser"));
    open(&mut w, &[BuiltInApp::Terminal]);
    w.click("world:terminal:clear");
    assert!(world(&mut w, |x, _| x.terminal.is_empty()));
}

#[test]
fn the_taskbar_s_words_follow_skip_clear_and_say_what_ran() {
    let mut w = desk();
    let was = w.hands.app.settings().world.follow;
    world(&mut w, |x, app| {
        app.update_settings(|s| s.world.typing = 1);
        x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("b.js".into()));
        x.write(app, "b.js", &"x".repeat(5_000), AI).expect("begun");
    });
    if w.has("world:follow") {
        w.click("world:follow");
        assert_eq!(w.hands.app.settings().world.follow, !was);
    }
    w.click("world:skip");
    assert!(world(&mut w, |x, _| !x.is_typing()));
    world(&mut w, |x, _| x.desk.notify(Some(world_notices::waiting())));
    w.click("world:notices");
    w.click("world:tray:clear");
    assert!(world(&mut w, |x, _| x.desk.notices.tray.is_empty() && !x.desk.tray_open));
    world(&mut w, |x, app| {
        x.write(app, "a.js", "for (;;) {}", YOU).expect("a file");
        x.show_file(Some("a.js".into()));
        x.run_editor(app);
        x.desk.close("terminal");
    });
    w.click("world:stop");
    w.click("world:ran");
    heard(&mut w);
    assert_eq!(front(&mut w).as_deref(), Some("terminal"));
}

#[test]
fn turned_from_the_page_lets_everything_go_and_keeps_the_desktop() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Editor]);
    std::thread::sleep(Duration::from_millis(2));
    open(&mut w, &[BuiltInApp::Files]);
    // In the middle of a walk through the windows, with the pointer down on a bar.
    holding(&mut w, true);
    act(&mut w, DeskAction::WorldNextWindow);
    assert!(world(&mut w, |x, _| x.desk.switching.is_some()));
    w.go(PageId::Decks);
    assert!(world(&mut w, |x, _| x.desk.switching.is_none() && !x.desk.avatar.shown));
    holding(&mut w, false);
    w.go(PageId::World);
    assert!(world(&mut w, |x, _| x.desk.avatar.shown));
    // What was typed is saved as the page is turned, its keys with it.
    open(&mut w, &[BuiltInApp::Editor]);
    let r = w.hands.page.press_at("world:field:code").expect("the code");
    w.click_at((r[0] + 1.0, r[1] + 10.0), Button::Primary);
    w.typed("// kept ");
    w.go(PageId::Decks);
    assert!(world(&mut w, |x, _| x.peek("openings.js").expect("the file").starts_with("// kept ")));
    w.go(PageId::World);
    assert_eq!(w.hands.shell.field(&w.hands.app), None);
    // A window half carried stays where it was let go of.
    open(&mut w, &[BuiltInApp::Files]);
    let bar = w.at("world:title:files");
    hold(&mut w, bar, (bar.0 + 80.0, bar.1 + 40.0));
    let at = rect(&mut w, "files");
    w.go(PageId::Decks);
    w.go(PageId::World);
    w.hands.dispatch(Input::Moved(300.0, 300.0));
    assert_eq!(rect(&mut w, "files"), at);
}

#[test]
fn a_window_put_away_is_read_from_its_top_again() {
    let mut w = desk();
    long(&mut w);
    open(&mut w, &[BuiltInApp::Editor]);
    let at = |w: &Window| w.hands.page.scroll("scroll:world:code").map(|(at, _)| at);
    let r = rect(&mut w, "editor");
    w.point((r.center().x as f32, r.center().y as f32 + 48.0));
    wheel(&mut w, 5.0);
    let read = at(&w).expect("its lines");
    assert!(read > 0);
    // Another in front of it leaves it where it was.
    open(&mut w, &[BuiltInApp::Files]);
    open(&mut w, &[BuiltInApp::Editor]);
    assert_eq!(at(&w), Some(read));
    world(&mut w, |x, _| x.desk.close("editor"));
    w.settled();
    open(&mut w, &[BuiltInApp::Editor]);
    assert_eq!(at(&w), Some(0));
}

#[test]
fn while_ai_types_its_last_line_is_kept_in_sight() {
    let mut w = desk();
    w.hands.app.update_settings(|s| s.world.typing = 90);
    let text = (0..300).map(|i| format!("print({i});")).collect::<Vec<_>>().join("\n");
    world(&mut w, |x, app| {
        x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("slow.js".into()));
        x.write(app, "slow.js", &text, AI).expect("typing");
    });
    w.settled();
    let until = Instant::now() + Duration::from_mins(1);
    while world(&mut w, |x, _| x.editor_text.lines().count() < 80) {
        assert!(Instant::now() < until, "it never typed that far");
        std::thread::sleep(Duration::from_millis(5));
        w.hands.dispatch(Input::Tick);
    }
    w.settled();
    let (at, most) = w.hands.page.scroll("scroll:world:code").expect("its lines");
    assert!(most > 0 && most - at <= 60, "{at} of {most}");
    // The place kept is where the lines are, not somewhere past their end; and the wheel turned back is felt at once.
    assert_eq!(w.hands.app.scrolled("scroll:world:code"), at);
    let (x, y) = w.at("world:field:code");
    w.hands.dispatch(Input::Moved(x, y));
    let turned = Wheel { notches: -1.0, shift: false, system: WheelSystem::Windows, lines: 3.0 };
    w.hands.dispatch(Input::Wheel(turned));
    let (back, _) = w.hands.page.scroll("scroll:world:code").expect("its lines");
    assert!(back < at && at - back < 400, "{back}, from {at}");
}

/// Ai stood still over the bare desktop at `at`, running a file.
fn stood(w: &mut Window, at: DeskPoint) {
    world(w, |x, _| {
        let runs = avatar_status::of(&AiDoes::Run("a.js".into()));
        x.desk.avatar.freeze(at, at, 1.0, ("Running a.js", Some("terminal")), runs);
    });
}

#[test]
fn what_stands_beside_ai_is_its_sign_alone_once_the_person_is_at_work() {
    let mut w = desk();
    open(&mut w, &[]);
    world(&mut w, |x, app| {
        app.update_settings(|s| s.world.recede = true);
        x.desk.recede_broken = false;
    });
    stood(&mut w, DeskPoint::new(700.0, 400.0));
    let face = w.at("world:avatar");
    let page = w.hands.page.targets("world:page")[0].1;
    assert_eq!((face.0 - page[0], face.1 - page[1]), (700.0, 400.0));
    assert!(w.says("Running") && w.says("a.js"));
    let words = w.hands.page.readings().into_iter().find(|r| r.value == "Running").expect("its words").exact;
    assert!(words[0] > page[0] + 714.0, "on its right");
    let one_by_one = [(false, true, true), (true, false, true), (true, true, false)];
    for (recede, at_work, all) in one_by_one {
        world(&mut w, |x, app| {
            app.update_settings(|s| s.world.recede = recede);
            x.desk.recede_broken = at_work;
        });
        assert_eq!(w.says("Running"), all, "{recede} {at_work}");
        assert!(w.has("world:avatar"));
    }
    w.hands.app.update_settings(|s| s.world.avatar = false);
    w.settled();
    assert!(!w.has("world:avatar") && !w.says("Running"));
}

#[test]
fn the_ring_is_a_square_round_ai_and_wider_as_it_breathes_out() {
    let mut w = desk();
    stood(&mut w, DeskPoint::new(700.0, 400.0));
    assert!(w.hands.page.targets("world:ring").is_empty());
    // Nobody is there: it stands breathed in, clear of the face, which is 14 to each side. What Ai needs is said for a while by the world's clock, which stands still here.
    world(&mut w, |x, _| {
        (x.clock, x.desk.clock) = (|| 5_000_000, || 5_000_000);
        let now = x.now();
        x.desk.avatar.ran("a.py", Err("Python is off on this computer"), now);
    });
    let ring = w.hands.page.targets("world:ring")[0].1;
    let (cx, cy) = (ring[0].midpoint(ring[2]), ring[1].midpoint(ring[3]));
    assert_eq!((ring[2] - ring[0], ring[3] - ring[1]), (52.0, 52.0));
    assert_eq!((cx, cy), w.at("world:avatar"));
    let (cx, cy) = (cx as i32, cy as i32);
    let edge =
        |w: &Window| (14..26).filter(|by| w.darkest_of([cx - by - 1, cy, cx - by, cy + 1]) < 128).collect::<Vec<i32>>();
    assert_eq!(edge(&w), [17, 18], "four past it on each side");
    w.hands.app.ambient.input(w.hands.clock);
    w.hands.dispatch(Input::Tick);
    let mut most = 0;
    for _ in 0..100 {
        w.hands.wait(50);
        most = most.max(edge(&w).into_iter().max().unwrap_or(0));
    }
    assert_eq!(most, 23, "and ten as it breathes out: a dp and a half of line, paler, round the 24th");
    // The plate stands clear of it.
    let plate = w.hands.page.readings().into_iter().find(|r| r.value == "Needs").map(|r| r.exact[0]);
    assert!(plate.is_none_or(|left| left > cx as f32 + 24.0));
    w.hands.app.update_settings(|s| s.world.avatar = false);
    assert_eq!(w.hands.shell.wakes(&w.hands.app, w.hands.clock).filter(|at| *at < w.hands.clock + 100), None);
}

#[test]
fn the_desktop_s_menus_say_what_can_be_done_with_each_thing_on_it() {
    let mut w = desk();
    world(&mut w, |x, app| {
        let root = app.folder.clone().expect("a folder");
        let made = "world/wstudio/apps/lamp";
        root.create_dir(made).expect("made");
        root.write(&format!("{made}/main.js"), b"1").expect("written");
        x.desk.refresh_apps();
    });
    let menu = |w: &mut Window, name: Option<&str>| {
        match name {
            Some(name) => w.right_click(name),
            None => w.click_at((700.0, 640.0), Button::Secondary),
        }
        let rows = w.menu();
        w.key("escape");
        rows
    };
    let bare = |off: bool| {
        let row = |words: &str| if off { format!("[{words}]") } else { words.to_string() };
        [
            row("Show desktop | Minimise every window"),
            row("Put windows away | All but the kept"),
            row("Tidy icons"),
            "New world | Alt N".into(),
            "World settings | Python, typing, the avatar".into(),
        ]
    };
    assert_eq!(menu(&mut w, None), bare(true));
    assert_eq!(menu(&mut w, Some("world:icon:files")), ["Open", "Unpin | To the taskbar"]);
    assert_eq!(menu(&mut w, Some("world:icon:library")), ["Open", "Pin | To the taskbar"]);
    let lamp = ["Open", "Pin | To the taskbar", "Show code | apps/lamp/main.js"];
    assert_eq!(menu(&mut w, Some("world:icon:app:lamp")), lamp);
    w.right_click("world:icon:app:lamp");
    w.click("menu:world:code");
    assert_eq!(front(&mut w).as_deref(), Some("files"));
    world(&mut w, |x, _| {
        x.desk.apply(&DeskOp::MoveIcon { app: "files".into(), col: 6, row: 1 });
        x.desk.apply(&DeskOp::MoveIcon { app: "library".into(), col: 7, row: 2 });
    });
    assert_eq!(menu(&mut w, None), bare(false));
    w.click_at((700.0, 640.0), Button::Secondary);
    w.click("menu:world:tidy");
    let places = |w: &mut Window| {
        let mut all =
            world(w, |x, _| x.desk.desk.icons.iter().map(|c| (c.app.clone(), c.col, c.row)).collect::<Vec<_>>());
        all.sort();
        all
    };
    assert_eq!(places(&mut w), []);
    w.click_at((700.0, 640.0), Button::Secondary);
    w.click("menu:world:show");
    assert_eq!(mode(&mut w, "files"), WindowMode::Normal);
    assert!(world(&mut w, |x, _| x.desk.desk.window("files").expect("open").minimised));
    w.click_at((700.0, 640.0), Button::Secondary);
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.click("menu:world:settings");
    assert_eq!(w.hands.shell.page(), PageId::Settings);
    w.settled();
    assert!(w.says("Typing"), "{:?}", w.said());
}

#[test]
fn a_long_file_is_read_as_it_is_scrolled_a_line_at_a_time() {
    let mut w = desk();
    world(&mut w, |x, app| {
        let text = (1..=130_000).map(|i| format!("row {i}")).collect::<Vec<_>>().join("\n");
        x.write(app, "big.txt", &text, YOU).expect("a file");
        x.open_in_editor(app, "big.txt");
    });
    let rows =
        |w: &Window| w.said().iter().filter_map(|s| s.strip_prefix("row ")?.parse::<i32>().ok()).collect::<Vec<i32>>();
    assert_eq!(rows(&w)[..2], [1, 2]);
    let room = w.hands.page.targets("scroll:world:large")[0].1;
    w.point((room[0].midpoint(room[2]), room[1].midpoint(room[3])));
    wheel(&mut w, 3.0);
    let at = w.hands.page.scroll("scroll:world:large").expect("its lines");
    let read = rows(&w);
    assert_eq!(read[0], at.0 / 20 + 1);
    let shown = i32::try_from(read.len()).expect("a few");
    assert!((shown - (room[3] - room[1]) as i32 / 20).abs() <= 2 && read.windows(2).all(|two| two[1] == two[0] + 1));
    // Each is where it says it is: its number beside it, a line under the last.
    let tops = |w: &Window, words: &str| {
        w.hands.page.readings().into_iter().find(|r| r.value == words).map(|r| r.exact[1]).expect("it is in sight")
    };
    let second = read[1];
    assert!((tops(&w, &format!("row {second}")) - tops(&w, &format!("row {}", second + 1)) + 20.0).abs() < 0.01);
    assert!((tops(&w, &second.to_string()) - tops(&w, &format!("row {second}"))).abs() < 0.01);
    wheel(&mut w, 100_000.0);
    assert_eq!(rows(&w).last(), Some(&130_000));
}

#[test]
fn with_ai_on_the_desktop_offers_what_it_could_be_asked() {
    let mut w = Window::bare(Form::Desk, SIZE, 1.0);
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.go(PageId::World);
    for i in 0..3 {
        assert!(w.has(&format!("world:suggest:{i}")), "{i}");
    }
    assert!(w.has("world:field:plate") && w.has("world:ai"));
    world(&mut w, |x, app| x.create(app, "Lamps", None, YOU));
    assert!(w.has("world:field:plate"));
    world(&mut w, |x, app| {
        x.write(app, "a.js", "1", YOU).expect("a file");
    });
    assert!(w.has("world:what") && w.mentions("did last"));
    w.click("world:what");
    assert_eq!(front(&mut w).as_deref(), Some("thoughts"));
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    world(&mut w, |x, _| x.desk.close("thoughts"));
    assert!(!w.has("world:field:plate") && !w.has("world:what") && !w.has("world:ai"));
}

#[test]
fn a_file_s_name_is_typed_trimmed_and_may_be_let_go_of() {
    let mut w = desk();
    let named = |w: &Window| w.hands.shell.field(&w.hands.app).map(str::to_string);
    open(&mut w, &[BuiltInApp::Files]);
    let many = world(&mut w, |x, _| x.files.len());
    w.click("world:files:new");
    w.key("enter");
    assert_eq!(named(&w).as_deref(), Some(""), "it waits for a name");
    w.typed("  ");
    w.key("enter");
    assert_eq!(named(&w).as_deref(), Some("  "));
    w.click("world:dialog:cancel");
    assert_eq!(named(&w), None);
    w.click("world:files:new");
    // What an input method or a paste puts in it is one line.
    w.hands.dispatch(Input::Query("a\nb"));
    assert_eq!(named(&w).as_deref(), Some("a b"));
    for _ in 0..3 {
        w.key("backspace");
    }
    w.typed(" new.js ");
    assert_eq!(world(&mut w, |x, _| x.files.len()), many, "and no key of it makes anything");
    w.key("enter");
    assert_eq!(world(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("new.js"));
    open(&mut w, &[BuiltInApp::Files]);
    w.right_click("world:file:new.js");
    w.click("menu:world:delete");
    w.click("world:dialog:cancel");
    assert_eq!(world(&mut w, |x, _| x.files.len()), many + 1);
}

#[test]
fn a_notice_s_word_opens_what_it_is_about() {
    let mut w = desk();
    world(&mut w, |x, _| x.desk.tray_open = true);
    assert!(w.says("Nothing new."));
    let board = WorldAddress::Board("b2".into()).format();
    let notices = [
        (world_notices::new_pages(1, false, Some(&board)), "browser", Some("b2")),
        (Some(world_notices::ai_is_in("files", "Files")), "files", None),
        (Some(world_notices::waiting()), "thoughts", None),
        (Some(world_notices::app_made("Lamp", "lamp")), "app:lamp", None),
        (Some(world_notices::run_failed("a.js", "no", 0)), "terminal", None),
    ];
    for (notice, app, page) in notices {
        std::thread::sleep(Duration::from_millis(2));
        let id = world(&mut w, |x, _| {
            x.desk.notices = WorldNotices::default();
            x.desk.notify(notice);
            x.desk.tray_open = true;
            x.desk.notices.tray[0].id
        });
        w.click(&format!("world:notice:tray:{id}"));
        assert_eq!(front(&mut w).as_deref(), Some(app));
        assert!(!world(&mut w, |x, _| x.desk.tray_open));
        if page.is_some() {
            assert_eq!(world(&mut w, |x, _| x.selected_board.clone()).as_deref(), page);
        }
    }
}

#[test]
fn a_world_and_a_page_are_found_and_opened() {
    let mut w = desk();
    world(&mut w, |x, app| {
        x.create(app, "Second lamp", None, YOU);
        x.open_in_editor(app, "README.md");
        x.person_edited("mine".into());
    });
    let made = world(&mut w, |x, _| x.open.clone().expect("a world").id);
    w.alt("0");
    w.typed("deck openings");
    assert!(w.says("World"));
    w.key("enter");
    assert_eq!(world(&mut w, |x, _| x.open.clone().expect("a world").id), "wstudio");
    let kept = w.hands.app.folder.as_ref().and_then(|f| f.read(&format!("world/{made}/files/README.md")).ok());
    assert_eq!(kept.as_deref(), Some(&b"mine"[..]));
    w.alt("0");
    w.typed("  who FINDS ");
    assert!(w.says("Page"));
    w.click("world:found:0");
    assert_eq!(front(&mut w).as_deref(), Some("browser"));
    assert_eq!(world(&mut w, |x, _| x.selected_board.clone()).as_deref(), Some("b5"));
}

#[test]
fn whatever_the_hand_does_says_the_person_is_at_work() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    let asks = |does: &str, w: &mut Window, act: &dyn Fn(&mut Window)| {
        world(w, |x, _| x.desk.last_input = 0);
        act(w);
        assert!(world(w, |x, _| x.desk.last_input) > 0, "{does}");
    };
    asks("a press on the desktop", &mut w, &|w| w.click_at((700.0, 640.0), Button::Primary));
    asks("a press on an icon", &mut w, &|w| w.click("world:icon:library"));
    asks("the launcher", &mut w, &|w| w.click("world:apps"));
    w.key("escape");
    asks("a window's word", &mut w, &|w| w.click("world:maximise:files"));
    asks("a double-click on its bar", &mut w, &|w| double(w, "world:title:files"));
    asks("its cell", &mut w, &|w| w.click("world:cell:files"));
    asks("and again", &mut w, &|w| w.click("world:cell:files"));
}

#[test]
fn what_is_asked_of_ai_waits_in_its_field_until_ai_is_here() {
    let mut w = desk();
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.settled();
    let said = |w: &Window| w.hands.app.notes.said().is_some();
    w.click("world:field:plate");
    w.typed("  ");
    w.key("enter");
    assert!(!said(&w), "nothing was asked");
    w.typed("hello");
    w.key("enter");
    assert!(said(&w));
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("  hello"));
    // Each field keeps its own words.
    w.alt("0");
    assert_eq!(w.hands.shell.field(&w.hands.app), Some(""));
    w.click("world:field:ask");
    w.typed("later");
    w.key("escape");
    w.click("world:field:plate");
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("  hello"));
}

#[test]
fn what_is_typed_while_ai_types_is_nobody_s() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Editor]);
    let r = w.hands.page.press_at("world:field:code").expect("the code");
    w.click_at((r[0] + 1.0, r[1] + 10.0), Button::Primary);
    w.hands.app.update_settings(|s| s.world.typing = 1);
    world(&mut w, |x, app| x.write(app, "slow.js", &"x".repeat(5_000), AI)).expect("typing");
    w.typed("mine");
    assert!(world(&mut w, |x, _| x.is_typing() && !x.editor_text.contains("mine") && !x.edited));
    act(&mut w, DeskAction::WorldSkip);
    assert_eq!(world(&mut w, |x, _| x.editor_text.len()), 5_000);
}

#[test]
fn the_caret_stays_in_sight_as_the_editor_is_walked() {
    let mut w = desk();
    long(&mut w);
    open(&mut w, &[BuiltInApp::Editor]);
    let r = w.hands.page.press_at("world:field:code").expect("the code");
    w.click_at((r[0] + 1.0, r[1] + 10.0), Button::Primary);
    let at = |w: &Window| w.hands.page.scroll("scroll:world:code").expect("its lines").0;
    assert_eq!(at(&w), 0);
    for _ in 0..60 {
        w.key("down");
    }
    let room = w.hands.page.targets("scroll:world:code")[0].1;
    let tall = (room[3] - room[1]) as i32;
    assert_eq!(at(&w), 61 * 20 + 20 - tall, "the line, and the edge round the text");
    for _ in 0..10 {
        w.key("up");
    }
    assert_eq!(at(&w), 61 * 20 + 20 - tall, "still in sight");
    for _ in 0..40 {
        w.key("up");
    }
    assert_eq!(at(&w), 10 * 20);
}

/// Of a long file only the lines in sight are laid out, and it is edited, walked and read as one that is laid out whole.
#[test]
fn a_long_file_is_edited_where_it_is_looked_at() {
    let mut w = desk();
    let line = |i: usize| if i == 4_321 { "w".repeat(400) } else { format!("line {i}") };
    let text = (0..5_000).map(line).collect::<Vec<_>>().join("\n");
    world(&mut w, |x, app| {
        x.write(app, "long.js", &text, YOU).expect("written");
        x.open_in_editor(app, "long.js");
    });
    open(&mut w, &[BuiltInApp::Editor]);
    let room = w.hands.page.targets("scroll:world:code")[0].1;
    w.hands.app.scrolls.insert("scroll:world:code".into(), 3_000.0 * 20.0);
    w.hands.lay_out();
    let numbers: Vec<String> = w.said().into_iter().filter(|s| s.starts_with("29") && s.contains('\n')).collect();
    assert_eq!(numbers.len(), 1, "one text of the numbers in sight");
    let lines = numbers[0].lines().count();
    assert!((60..220).contains(&lines), "{lines} numbers laid out");
    assert!(numbers[0].lines().any(|n| n == "3001"));
    // Ten lines down from the top of the view, whose first is after the edge round the text.
    let r = w.hands.page.press_at("world:field:code").expect("the code");
    w.click_at((r[0] + 1.0, room[1] + 10.0 * 20.0 + 5.0), Button::Primary);
    w.typed("// ");
    let now = world(&mut w, |x, _| x.editor_text.clone());
    let changed: Vec<&str> = now.lines().filter(|l| l.starts_with("// ")).collect();
    assert_eq!(changed, ["// line 3009"]);
    assert_eq!(now.len(), text.len() + 3);
    // As far across as its longest line, wherever that is.
    let (_, most) = w.hands.page.scroll("scroll:across:world:code").expect("across");
    assert!(most > 2_000, "{most}");
    // To its end and back by the keys.
    let at = |w: &Window| w.hands.page.scroll("scroll:world:code").expect("its lines").0;
    w.hands.app.scrolls.insert("scroll:world:code".into(), 1_000_000.0);
    w.hands.lay_out();
    let end = at(&w);
    assert_eq!(end, 5_000 * 20 + 20 - (room[3] - room[1]) as i32);
    assert!(w.said().iter().any(|s| s.ends_with("\n5000")));
    w.key("up");
    assert!((at(&w) - 3_008 * 20).abs() < 200, "the caret is brought back into sight: {}", at(&w));
    let whole =
        w.hands.page.readings().into_iter().find(|r| r.value.len() > 40_000).expect("the text as a reader hears it");
    assert_eq!(whole.value, now);
}

#[test]
fn a_phone_s_back_puts_away_one_thing_at_a_time_and_its_dock_is_swiped_both_ways() {
    let mut w = phone();
    for app in [BuiltInApp::Files, BuiltInApp::Editor, BuiltInApp::Terminal] {
        std::thread::sleep(Duration::from_millis(2));
        open(&mut w, &[app]);
    }
    let dock = w.at("world:dock:switch");
    let swipe = |w: &mut Window, by: f32| {
        w.hands.drag(dock, (dock.0 + by, dock.1), 8);
        w.hands.clock += 1_000;
        front(w).expect("one")
    };
    assert_eq!(swipe(&mut w, -300.0), "files", "past the last is the first");
    assert_eq!(swipe(&mut w, 300.0), "terminal");
    // They stand in the order they last came forward: the one before this is the one just left.
    assert_eq!(swipe(&mut w, 300.0), "files");
    assert_eq!(swipe(&mut w, 100.0), "files", "not far enough");
    world(&mut w, |x, _| (x.desk.launcher_open, x.desk.phone_switcher) = (true, true));
    let over = |w: &mut Window| world(w, |x, _| (x.desk.launcher_open, x.desk.phone_switcher));
    assert!(w.hands.shell.back(&mut w.hands.app));
    assert_eq!(over(&mut w), (false, true));
    assert!(w.hands.shell.back(&mut w.hands.app));
    assert_eq!(over(&mut w), (false, false));
    assert!(front(&mut w).is_some());
    // The launcher stands where the switcher stood.
    world(&mut w, |x, _| x.desk.phone_switcher = true);
    act(&mut w, DeskAction::WorldLauncher);
    assert_eq!(over(&mut w), (true, false));
}

#[test]
fn what_is_carried_moves_alone_and_goes_back_or_lands_where_it_is_let_go() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Editor]);
    std::thread::sleep(Duration::from_millis(2));
    open(&mut w, &[BuiltInApp::Files]);
    let places = |w: &Window| (w.at("world:title:files"), w.at("world:title:editor"), w.at("world:icon:library"));
    let was = places(&w);
    hold(&mut w, was.0, (was.0.0 + 90.0, was.0.1 + 40.0));
    let now = places(&w);
    let by = (now.0.0 - was.0.0, now.0.1 - was.0.1);
    assert_eq!((by, now.1, now.2), ((90.0, 40.0), was.1, was.2));
    w.hands.dispatch(Input::Released(was.0.0 + 90.0, was.0.1 + 40.0, Button::Primary));
    assert_eq!(places(&w).0, now.0, "it lands where it was seen");
    w.hands.clock += 1_000;
    // An icon too, and then nothing is left of the last carry.
    let icon = was.2;
    hold(&mut w, icon, (icon.0 + 300.0, icon.1 - 90.0));
    let now = places(&w);
    assert_eq!((now.2.0 - icon.0, now.2.1 - icon.1, now.1), (300.0, -90.0, was.1));
    w.hands.dispatch(Input::Released(icon.0 + 300.0, icon.1 - 90.0, Button::Primary));
    w.hands.clock += 1_000;
    let bar = w.at("world:title:files");
    hold(&mut w, bar, (bar.0 + 90.0, bar.1));
    assert!((w.at("world:title:files").0 - bar.0 - 90.0).abs() < 0.01);
}

#[test]
fn the_mouse_does_not_move_what_a_finger_has() {
    let mut w = over(Form::Tablet, (2560, 1600), 2.0);
    open(&mut w, &[BuiltInApp::Files]);
    let bar = w.at("world:title:files");
    w.hands.finger(0, FingerPhase::Down, bar);
    w.hands.finger(0, FingerPhase::Moved, (bar.0 + 200.0, bar.1 + 100.0));
    let carried = w.at("world:title:files");
    assert!(carried.0 > bar.0 + 100.0);
    w.hands.dispatch(Input::Moved(300.0, 900.0));
    assert_eq!(w.at("world:title:files"), carried);
    w.hands.finger(0, FingerPhase::Moved, (bar.0 + 220.0, bar.1 + 100.0));
    assert!((w.at("world:title:files").0 - carried.0 - 20.0).abs() < 0.01, "it is still in the first hand");
    w.hands.finger(0, FingerPhase::Up, (bar.0 + 220.0, bar.1 + 100.0));
}

#[test]
fn a_row_follows_the_finger_that_swipes_it_and_no_other_does() {
    let mut w = phone();
    for app in [BuiltInApp::Files, BuiltInApp::Editor] {
        std::thread::sleep(Duration::from_millis(2));
        open(&mut w, &[app]);
    }
    w.tap("world:dock:switch");
    let right = |w: &Window, name: &str| {
        w.hands.page.readings().into_iter().find(|r| r.value == name).expect("its row").exact[2]
    };
    let (editor, files) = (right(&w, "Editor"), right(&w, "Files"));
    let at = w.at("world:row:editor");
    w.hands.finger(0, FingerPhase::Down, at);
    for by in [40.0, 80.0, 120.0] {
        w.hands.finger(0, FingerPhase::Moved, (at.0 - by, at.1));
    }
    assert!(right(&w, "Editor") < editor - 60.0 && (right(&w, "Files") - files).abs() < 0.01);
    w.hands.finger(0, FingerPhase::Up, (at.0 - 120.0, at.1));
    assert!((right(&w, "Editor") - editor).abs() < 0.01, "not far enough: it goes back");
}

/// The desktop with the wall's clock in the test's hand, at `at`, and nothing of its own under way.
fn still(at: i64) -> Window {
    let mut w = desk();
    CLOCK.set(at);
    world(&mut w, |x, _| {
        x.clock = || CLOCK.get();
        x.desk.clock = x.clock;
        x.desk.notices = WorldNotices::default();
        x.desk.flush();
    });
    w.hands.wait(3_000);
    w
}

/// Whether the window is drawn again once the wall's clock is `ms` on.
fn drawn_after(w: &mut Window, ms: i64) -> bool {
    CLOCK.set(CLOCK.get() + ms);
    w.hands.clock += ms;
    w.hands.dispatch(Input::Tick).redraw
}

#[test]
fn what_says_the_time_is_drawn_again_as_it_says_another() {
    // Twenty seconds into a minute: the taskbar's clock.
    let mut w = still(60_000 * 1_000 + 20_000);
    assert!(!drawn_after(&mut w, 1_000));
    assert!(!drawn_after(&mut w, 38_999));
    assert!(drawn_after(&mut w, 1));
    assert!(!drawn_after(&mut w, 59_999));
    assert!(drawn_after(&mut w, 1));
    // A run says its tenths.
    world(&mut w, |x, app| x.run(app, None, Some("for (;;) {}"), None, 30, YOU)).expect("begun");
    drawn_after(&mut w, 0);
    assert!(!drawn_after(&mut w, 99));
    assert!(drawn_after(&mut w, 1));
    assert!(!drawn_after(&mut w, 99));
    act(&mut w, DeskAction::WorldStop);
    heard(&mut w);
    // The strip comes out once the key that walks the windows has been held a while.
    world(&mut w, |x, _| x.desk.notices = WorldNotices::default());
    open(&mut w, &[BuiltInApp::Files]);
    CLOCK.set(CLOCK.get() + 5);
    open(&mut w, &[BuiltInApp::Editor]);
    drawn_after(&mut w, 5);
    holding(&mut w, true);
    act(&mut w, DeskAction::WorldNextWindow);
    let strip = |w: &Window| w.has("world:walked:0");
    assert!(!strip(&w));
    let mut waited = 0;
    while !drawn_after(&mut w, 10) {
        waited += 10;
        assert!(waited < 1_000, "it never came");
    }
    assert!(strip(&w) && waited == 190, "after {waited} ms and ten more");
    // Esc lets the walk go, and nothing under it.
    w.key("escape");
    assert!(world(&mut w, |x, _| x.desk.switching.is_none()));
    assert_eq!(front(&mut w).as_deref(), Some("editor"));
}

#[test]
fn the_desk_is_written_in_its_time_whatever_else_is_going_on() {
    let mut w = still(5_000_000);
    let at = "world/wstudio/desk.json";
    let kept = |w: &Window| {
        let read = w.hands.app.folder.as_ref().and_then(|f| f.read(at).ok()).unwrap_or_default();
        String::from_utf8_lossy(&read).contains("\"files\"")
    };
    world(&mut w, |x, _| x.desk.open(&BuiltInApp::Files.app()));
    assert!(!kept(&w));
    drawn_after(&mut w, 399);
    assert!(!kept(&w));
    drawn_after(&mut w, 1);
    assert!(kept(&w));
}

#[test]
fn a_file_ai_ran_is_one_it_has_read() {
    let mut w = desk();
    let writes = |w: &mut Window| world(w, |x, app| x.write(app, "a.js", "2", AI)).is_ok();
    let ran = |w: &mut Window, by: &str| {
        world(w, |x, app| x.run(app, Some("a.js"), None, None, 30, by)).expect("begun");
        heard(w);
    };
    w.hands.app.update_settings(|s| s.world.typing = 0);
    world(&mut w, |x, app| x.write(app, "a.js", "1", YOU)).expect("the person's");
    ran(&mut w, YOU);
    assert!(!writes(&mut w), "the person's own run shows Ai nothing");
    ran(&mut w, AI);
    assert!(writes(&mut w));
}

#[test]
fn on_a_phone_ai_goes_to_the_bar_s_face_and_the_dock_s_switch() {
    let mut w = phone();
    open(&mut w, &[BuiltInApp::Files]);
    w.settled();
    let page = w.hands.page.targets("world:page")[0].1;
    let wide = f64::from(page[2] - page[0]) / 2.625;
    let r = w.hands.page.press_at("world:dock:switch").expect("the switch");
    world(&mut w, |x, _| {
        let at = |app: Option<&str>, anchor| x.desk.avatar.targets.rect(app, anchor, None).expect("a place");
        let home = at(None, Anchor::Home);
        assert!((home.x - (wide - 78.0)).abs() < 0.01 && (home.y, home.w, home.h) == (-38.0, 28.0, 28.0), "{home:?}");
        let cell = at(Some("files"), Anchor::Cell);
        let left = f64::from(r[0] - page[0]) / 2.625;
        assert!((cell.x - left).abs() < 0.01 && cell.y > 500.0, "{cell:?}");
        let (title, body) = (at(Some("files"), Anchor::Title), at(Some("files"), Anchor::Body));
        assert!((title.h - 32.0).abs() < 1e-9 && (title.y - body.y).abs() < 1e-9, "its top stands for its title");
    });
    // The face in the bar is that one: gone from there while it is down in the app on screen, and no longer.
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.settled();
    assert!(w.has("ai:badge"));
    let there = DeskPoint::new(200.0, 300.0);
    world(&mut w, |x, _| x.desk.avatar.freeze(there, there, 1.0, ("Writing a.js", Some("files")), None));
    w.settled();
    assert!(w.has("world:avatar") && !w.has("ai:badge"));
    open(&mut w, &[BuiltInApp::Editor]);
    w.settled();
    assert!(w.has("ai:badge"), "in another app than the one on screen");
    open(&mut w, &[BuiltInApp::Files]);
    w.settled();
    assert!(!w.has("ai:badge"));
    w.hands.app.update_settings(|s| s.world.avatar = false);
    w.settled();
    assert!(w.has("ai:badge") && !w.has("world:avatar"), "kept at home");
    w.hands.app.update_settings(|s| s.world.avatar = true);
    w.settled();
    assert!(!w.has("ai:badge"));
    w.go(PageId::Decks);
    assert!(w.has("ai:badge"), "any other page has it, wherever Ai is in the World");
}

#[test]
fn the_arrows_are_the_field_s_while_one_is_written_in() {
    let mut w = desk();
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.settled();
    w.click("world:field:plate");
    w.typed("ab");
    for key in ["left", "down", "right"] {
        w.key(key);
    }
    assert_eq!(world(&mut w, |x, _| x.desk.selected_icon.clone()), None);
    // What a line of the Terminal was goes as it is run, and one brought back stays.
    open(&mut w, &[BuiltInApp::Terminal]);
    let line = |w: &Window| w.hands.shell.field(&w.hands.app).map(str::to_string);
    w.click("world:field:prompt");
    w.typed("help");
    w.key("enter");
    w.click("world:title:terminal");
    w.key("escape");
    w.click("world:field:prompt");
    assert_eq!(line(&w).as_deref(), Some(""));
    w.key("up");
    w.key("escape");
    w.click("world:field:prompt");
    assert_eq!(line(&w).as_deref(), Some("help"));
}

#[test]
fn a_phone_s_more_has_the_world_s_own_rows_first() {
    let mut w = phone();
    let more = |w: &mut Window| {
        w.tap("action:more");
        w.menu().into_iter().take(5).collect::<Vec<String>>()
    };
    let follow = w.hands.app.settings().world.follow;
    assert!(follow);
    let rows = ["Worlds\u{2026} | deck openings", "New world", "Stop following Ai", "[Skip ahead]", "[Close this app]"];
    assert_eq!(more(&mut w), rows);
    w.tap("menu:more:follow");
    assert!(!w.hands.app.settings().world.follow);
    open(&mut w, &[BuiltInApp::Files]);
    let rows = more(&mut w);
    assert_eq!((rows[2].as_str(), rows[4].as_str()), ("Follow Ai", "Close this app"));
    w.tap("menu:more:closeapp");
    assert!(world(&mut w, |x, _| !x.desk.desk.is_open("files")));
    world(&mut w, |x, app| {
        app.update_settings(|s| s.world.typing = 1);
        x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("b.js".into()));
        x.write(app, "b.js", &"x".repeat(5_000), AI).expect("begun");
    });
    assert_eq!(more(&mut w)[3], "Skip ahead");
    w.tap("menu:more:skip");
    assert!(world(&mut w, |x, _| !x.is_typing()));
    more(&mut w);
    w.tap("menu:more:newworld");
    assert_eq!(world(&mut w, |x, _| x.list.len()), 2);
    more(&mut w);
    w.tap("menu:more:worlds");
    assert_eq!(w.menu(), ["[deck study | 0 pages]", "deck openings | 16 pages", "New world | Alt N"]);
    w.tap("menu:worlds:wstudio");
    assert!(w.says("deck openings"));
}

#[test]
fn a_phone_s_dock_opens_says_and_stops() {
    let mut w = phone();
    let over = |w: &mut Window| world(w, |x, _| (x.desk.launcher_open, x.desk.phone_switcher, x.desk.tray_open));
    assert!(!w.says("Notices") && w.says("Switch") && w.says("0"));
    w.tap("world:dock:switch");
    assert!(w.says("Nothing is open. Apps opens one.") && w.says("Open apps"));
    w.tap("world:dock:apps");
    assert_eq!(over(&mut w), (true, false, false));
    w.tap("world:dock:switch");
    assert_eq!(over(&mut w), (false, true, false));
    w.tap("world:dock:switch");
    assert_eq!(over(&mut w), (false, false, false));
    open(&mut w, &[BuiltInApp::Files]);
    world(&mut w, |x, _| x.desk.notify(Some(world_notices::run_failed("a.js", "no such lamp", 0))));
    // The notice stands over the dock, and is pressed whole.
    assert!(w.says("Notices") && w.mentions("no such lamp"));
    let toast = w.hands.page.targets("scroll:wall:toast")[0].1;
    w.hands.tap((toast[0] + 60.0, toast[1] + 30.0));
    w.hands.clock += 1_000;
    assert_eq!(front(&mut w).as_deref(), Some("terminal"));
    assert_eq!(over(&mut w), (false, false, false));
    w.tap("world:dock:status");
    assert_eq!(over(&mut w), (false, false, true));
    w.tap("world:dock:status");
    assert_eq!(over(&mut w), (false, false, false));
    // While something runs that cell stops it.
    world(&mut w, |x, app| x.run(app, None, Some("for (;;) {}"), None, 30, YOU)).expect("begun");
    assert!(w.says("Stop"));
    w.tap("world:dock:status");
    heard(&mut w);
    assert!(!over(&mut w).2);
    // Ai at work in another app than the one on screen: the cell says where, and goes there.
    world(&mut w, |x, app| {
        app.update_settings(|s| s.world.follow = false);
        x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("b.js".into()));
        x.desk.open(&BuiltInApp::Files.app());
        let at = DeskPoint::new(100.0, 100.0);
        x.desk.avatar.freeze(at, at, 1.0, ("Writing b.js", Some("editor")), None);
    });
    assert!(w.says("Ai \u{b7} Editor"), "{:?}", w.said());
    w.tap("world:dock:switch");
    assert_eq!(front(&mut w).as_deref(), Some("editor"));
    assert!(w.says("Switch"));
    // A swipe down it is nothing, and one mostly up it is the launcher.
    let dock = w.at("world:dock:switch");
    w.hands.drag((dock.0, dock.1), (dock.0 + 60.0, dock.1 + 40.0), 6);
    w.hands.clock += 1_000;
    assert_eq!(over(&mut w), (false, false, false));
    world(&mut w, |x, _| x.desk.phone_switcher = true);
    w.hands.drag(dock, (dock.0 + 100.0, dock.1 - 320.0), 8);
    w.hands.clock += 1_000;
    assert_eq!(over(&mut w), (true, false, false));
}

#[test]
fn while_ai_works_the_taskbar_says_so_and_its_words_follow_skip_and_put_it_away() {
    let mut w = desk();
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.settled();
    assert!(!w.has("world:follow") && !w.has("world:skip"), "it is not at work");
    w.right_click("world:ai");
    let resting = w.menu();
    assert_eq!(resting[1], "Stop following | F");
    assert_eq!((resting[2].as_str(), resting[4].as_str()), ("[Skip ahead | Shift F]", "Keep Ai at home"));
    w.key("escape");
    world(&mut w, |x, app| {
        app.update_settings(|s| s.world.typing = 1);
        x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("b.js".into()));
        x.write(app, "b.js", &"x".repeat(5_000), AI).expect("begun");
    });
    assert!(w.has("world:follow") && w.has("world:skip"));
    let follows = |w: &Window| w.hands.app.settings().world.follow;
    let was = follows(&w);
    w.click("world:follow");
    assert_eq!(follows(&w), !was);
    w.right_click("world:ai");
    assert_eq!(w.menu()[1], "Follow | F");
    w.click("menu:world:follow");
    assert_eq!(follows(&w), was);
    w.right_click("world:ai");
    assert_eq!(w.menu()[2], "Skip ahead | Shift F");
    w.click("menu:world:skip");
    assert!(world(&mut w, |x, _| !x.is_typing()));
    w.right_click("world:ai");
    w.click("menu:world:avatar");
    assert!(!w.hands.app.settings().world.avatar);
    w.right_click("world:ai");
    assert_eq!(w.menu()[4], "Show Ai on the desktop");
    w.click("menu:world:thoughts");
    assert_eq!(front(&mut w).as_deref(), Some("thoughts"));
    // What it opened is put away together, and what the person keeps is not.
    open(&mut w, &[BuiltInApp::Files]);
    w.right_click("world:cell:files");
    assert_eq!(w.menu(), ["Bring forward", "Unpin | To the taskbar", "Close", "Close Ai's windows"]);
    w.click("menu:world:ais");
    let left = world(&mut w, |x, _| x.desk.desk.windows.iter().map(|w| w.app.clone()).collect::<Vec<_>>());
    assert!(left.contains(&"files".to_string()) && !left.contains(&"editor".to_string()), "{left:?}");
}

#[test]
fn a_field_whose_window_is_gone_has_no_keys() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Terminal]);
    w.click("world:field:prompt");
    w.typed("ls");
    world(&mut w, |x, _| x.desk.close("terminal"));
    w.settled();
    assert_eq!(w.hands.shell.field(&w.hands.app), None);
    // What a script writes in the file that is open is seen in the editor, the keys still in it.
    open(&mut w, &[BuiltInApp::Editor]);
    let r = w.hands.page.press_at("world:field:code").expect("the code");
    w.click_at((r[0] + 1.0, r[1] + 10.0), Button::Primary);
    world(&mut w, |x, _| x.editor_text = "other".into());
    w.settled();
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("other"));
}

#[test]
fn a_run_says_it_is_running_where_its_words_come() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Terminal]);
    world(&mut w, |x, app| {
        x.terminal.clear();
        x.write(app, "a.js", "for (;;) {}", YOU).expect("a file");
        x.run(app, Some("a.js"), None, None, 30, YOU).expect("begun");
    });
    assert!(w.says("Running a.js"), "{:?}", w.said());
    act(&mut w, DeskAction::WorldStop);
    heard(&mut w);
    assert!(!w.says("Running a.js"));
    // Tab at more than one way on says them, and the line stays as far as they agree.
    world(&mut w, |x, app| {
        for path in ["lamp1.js", "lamp2.js"] {
            x.write(app, path, "1", YOU).expect("a file");
        }
    });
    w.click("world:field:prompt");
    w.typed("cat la");
    w.key("tab");
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("cat lamp"));
    w.key("tab");
    assert!(w.says("lamp1.js   lamp2.js"), "{:?}", w.said());
}

#[test]
fn the_other_windows_stand_back_while_ai_works_and_only_as_the_person_likes_it() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    world(&mut w, |x, app| {
        x.desk.apply(&DeskOp::Unfocus);
        // Ai's own avatar would stand over what is looked at.
        app.update_settings(|s| (s.world.follow, s.world.recede, s.world.avatar) = (true, true, false));
        x.desk.last_input = 0;
        x.arrive_now(app, &BuiltInApp::Terminal.app(), &AiDoes::Run("a.js".into()));
    });
    world(&mut w, |x, _| x.desk.recede_broken = false);
    // The darkest of its words, where the window in front does not cover them.
    let back = |w: &mut Window| {
        w.settled();
        let body = w.hands.page.targets("scroll:world:files")[0].1;
        let room = [body[0] as i32 + 4, body[1] as i32 + 4, body[0] as i32 + 30, body[1] as i32 + 200];
        w.darkest_of(room) > 60
    };
    assert!(back(&mut w));
    let each: [fn(&mut Worlds, &mut App, bool); 4] = [
        |x, _, on| x.desk.desk.working = on,
        |_, app, on| app.update_settings(|s| s.world.follow = on),
        |_, app, on| app.update_settings(|s| s.world.recede = on),
        |x, _, on| x.desk.recede_broken = !on,
    ];
    for (i, change) in each.into_iter().enumerate() {
        world(&mut w, |x, app| change(x, app, false));
        assert!(!back(&mut w), "{i}");
        world(&mut w, |x, app| change(x, app, true));
        assert!(back(&mut w), "{i} again");
    }
}

#[test]
fn kept_at_home_ai_has_a_mark_on_the_window_it_works_in() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Files]);
    world(&mut w, |x, app| x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("a.js".into())));
    let marks = |w: &Window| w.hands.page.targets("world:mark").len();
    let was = marks(&w);
    w.hands.app.update_settings(|s| s.world.avatar = false);
    w.settled();
    assert_eq!(marks(&w), was + 1);
    let bar = w.hands.page.targets("world:bar:editor")[0].1;
    let on = w
        .hands
        .page
        .targets("world:mark")
        .into_iter()
        .any(|(_, r)| bar[0] <= r[0] && r[2] <= bar[2] && bar[1] <= r[1] && r[3] <= bar[3]);
    assert!(on, "on that window's own bar");
}

#[test]
fn a_window_s_menu_does_each_thing_it_says() {
    let mut w = desk();
    world(&mut w, |x, app| x.arrive_now(app, &BuiltInApp::Files.app(), &AiDoes::Write("a.js".into())));
    let says = |w: &mut Window, row: Option<&str>| {
        w.right_click("world:title:files");
        let rows = w.menu();
        match row {
            Some(row) => w.click(&format!("menu:world:{row}")),
            None => w.key("escape"),
        }
        rows
    };
    // Pressing its bar takes it from Ai.
    world(&mut w, |x, _| assert!(!x.desk.desk.window("files").expect("open").touched));
    says(&mut w, Some("maximise"));
    assert_eq!(mode(&mut w, "files"), WindowMode::Maximised);
    assert_eq!(says(&mut w, Some("maximise"))[1], "Restore");
    assert_eq!((mode(&mut w, "files"), says(&mut w, None)[1].as_str()), (WindowMode::Normal, "Maximise"));
    says(&mut w, Some("left"));
    assert_eq!((mode(&mut w, "files"), rect(&mut w, "files").x), (WindowMode::Snapped, 0.0));
    assert_eq!(says(&mut w, Some("keep"))[4], "Keep | Never put away");
    assert_eq!(says(&mut w, Some("keep"))[4], "Don't keep | Ai may put it away");
    assert_eq!(says(&mut w, Some("minimise"))[4], "Keep | Never put away");
    assert!(world(&mut w, |x, _| x.desk.desk.window("files").expect("open").minimised));
    open(&mut w, &[BuiltInApp::Files]);
    assert_eq!(says(&mut w, Some("close"))[5], "Close");
    assert!(world(&mut w, |x, _| !x.desk.desk.is_open("files")));
}

#[test]
fn the_desktop_s_link_ai_s_cell_and_the_strip_open_what_they_name() {
    let mut w = desk();
    w.click("world:plate:browser");
    assert_eq!(front(&mut w).as_deref(), Some("browser"));
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.settled();
    w.click("world:ai");
    assert_eq!(front(&mut w).as_deref(), Some("thoughts"));
    std::thread::sleep(Duration::from_millis(2));
    open(&mut w, &[BuiltInApp::Files]);
    holding(&mut w, true);
    act(&mut w, DeskAction::WorldNextWindow);
    w.hands.wait(300);
    std::thread::sleep(Duration::from_millis(250));
    w.hands.dispatch(Input::Tick);
    let names: Vec<String> = world(&mut w, |x, _| x.desk.switching.as_ref().expect("a walk").order.clone());
    let at = names.iter().position(|n| n == "browser").expect("it is among them");
    w.click(&format!("world:walked:{at}"));
    assert_eq!(front(&mut w).as_deref(), Some("browser"));
    assert!(world(&mut w, |x, _| x.desk.switching.is_none()));
}

/// The lines after a Clear are others: none of them is as tall as the one that stood in its place.
#[test]
fn the_terminal_s_lines_after_a_clear_are_as_tall_as_they_are() {
    let end = |before: usize, typed: bool| {
        let mut w = desk();
        open(&mut w, &[BuiltInApp::Terminal]);
        world(&mut w, |x, _| x.clear_terminal());
        world(&mut w, |x, _| (0..before).for_each(|i| x.line(LineKind::Out, format!("{i}"))));
        world(&mut w, |x, app| {
            if typed {
                x.type_line(app, "clear");
            } else {
                x.clear_terminal();
            }
            (0..60).for_each(|i| x.line(LineKind::Out, format!("{i} {}", "many words ".repeat(60))));
        });
        w.hands.page.scroll("scroll:world:terminal").expect("its lines").1
    };
    assert_eq!(end(50, false), end(0, false));
    assert_eq!(end(50, true), end(0, true));
}

/// The terminal keeps two thousand lines: as the first go, each of the rest keeps its own height.
#[test]
fn the_terminal_s_lines_keep_their_height_as_the_first_ones_go() {
    let tall = |i: usize| if i.is_multiple_of(7) { "many words ".repeat(60) } else { format!("{i}") };
    let end = |at_once: bool| {
        let mut w = desk();
        open(&mut w, &[BuiltInApp::Terminal]);
        world(&mut w, |x, _| x.clear_terminal());
        for part in 0..if at_once { 1 } else { 3 } {
            let many = if at_once { 0..2_400 } else { part * 800..(part + 1) * 800 };
            world(&mut w, |x, _| many.for_each(|i| x.line(LineKind::Out, tall(i))));
        }
        w.hands.page.scroll("scroll:world:terminal").expect("its lines").1
    };
    assert_eq!(end(false), end(true));
}

/// A row swiped to the right stays, and a finger drags no icon from its place.
#[test]
fn a_finger_closes_by_the_left_alone_and_moves_no_icon() {
    let mut w = phone();
    open(&mut w, &[BuiltInApp::Files]);
    world(&mut w, |x, _| x.desk.phone_switcher = true);
    let row = w.at("world:row:files");
    w.hands.drag((row.0 - 200.0, row.1), (row.0 + 200.0, row.1), 8);
    assert!(world(&mut w, |x, _| x.desk.desk.window("files").is_some()), "swiped to the right");
    let mut w = over(Form::Tablet, (2560, 1600), 2.0);
    let files = w.at("world:icon:files");
    w.hands.drag(files, (files.0 + 400.0, files.1 + 300.0), 8);
    assert!(world(&mut w, |x, _| x.desk.desk.icons.is_empty()), "an icon is the mouse's to move");
}

/// What Ai is still typing is nobody's to save, and nobody's to write on.
#[test]
fn nothing_is_typed_or_saved_while_ai_types() {
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Editor]);
    w.click("world:field:code");
    world(&mut w, |x, app| x.write(app, "openings.js", &"let a = 1;\n".repeat(400), AI).expect("begun"));
    assert!(world(&mut w, |x, _| x.is_typing()));
    let before = world(&mut w, |x, _| x.editor_text.clone());
    w.typed("mine");
    assert_eq!(world(&mut w, |x, _| x.editor_text.clone()), before);
    assert_ne!(w.hands.shell.field(&w.hands.app).map(|f| f.contains("mine")), Some(true));
}

/// Two quick clicks on two icons are no double-click on the second.
#[test]
fn a_click_on_one_icon_and_then_another_opens_neither() {
    let mut w = desk();
    let (files, editor) = (w.at("world:icon:files"), w.at("world:icon:editor"));
    // Side by side, close enough for one hand's double-click: a click each at the edge between them.
    let edge = (files.0, f32::midpoint(files.1, editor.1));
    for at in [(edge.0, edge.1 - 2.0), (edge.0, edge.1 + 2.0)] {
        w.point(at);
        w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        w.hands.clock += 60;
        w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        w.hands.clock += 60;
    }
    assert_eq!(front(&mut w), None);
    assert_eq!(world(&mut w, |x, _| x.desk.selected_icon.clone()).as_deref(), Some("editor"));
}

// ---- `WorldReadabilityTest`: its rules over the files the World is drawn by ----

/// Every file the World's page is drawn by, a line at a time without what is said beside it.
fn drawn_by() -> Vec<(String, usize, String)> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pages/world");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).expect("the page's files") {
        let path = entry.expect("a file").path();
        let name = path.file_name().expect("a name").to_string_lossy().to_string();
        let text = std::fs::read_to_string(&path).expect("text");
        let code = shipped::own(&text);
        let lines = code.lines().enumerate();
        out.extend(lines.map(|(i, l)| (name.clone(), i + 1, l.split("//").next().unwrap_or_default().to_string())));
    }
    out
}

#[test]
fn the_files_are_there() {
    let files: std::collections::BTreeSet<String> = drawn_by().into_iter().map(|(name, ..)| name).collect();
    assert!(files.len() > 15, "the test is looking in the wrong place: {files:?}");
}

/// A size of letters is on the scale: the kit's roles, and the boards' own tiers of them.
#[test]
fn every_size_is_on_the_scale() {
    let sized = |l: &str| l.contains("TypeRole") || l.contains("line_height") || l.contains("font_size");
    let off: Vec<_> = drawn_by().into_iter().filter(|(name, _, l)| name != "boards.rs" && sized(l)).collect();
    assert!(off.is_empty(), "{off:#?}");
}

/// Faint ink is a rule's and a mark's, never a word's: no call that sets words is handed it.
#[test]
fn faint_ink_never_colours_words() {
    let faint = |l: &str| ["ink25", "ink12", "ink06"].iter().any(|ink| l.contains(ink));
    let words = |l: &str| ["nu_text", "words", "label", "title(", "typed", "Words {"].iter().any(|set| l.contains(set));
    let off: Vec<_> = drawn_by().into_iter().filter(|(_, _, l)| faint(l) && words(l)).collect();
    assert!(off.is_empty(), "{off:#?}");
}

/// The file in the editor written in, and nothing let go of yet.
fn typed_into(w: &mut Window) -> (String, String) {
    open(w, &[BuiltInApp::Editor]);
    world(w, |x, app| x.open_in_editor(app, "long.js"));
    w.click("world:field:code");
    w.typed("// mine ");
    let id = world(w, |x, _| x.open.as_ref().expect("a world").id.clone());
    (id, world(w, |x, _| x.editor_text.clone()))
}

fn on_disk(w: &Window, id: &str) -> String {
    let at = w.dir.path().join("data").join("world").join(id).join("files").join("long.js");
    std::fs::read_to_string(at).expect("the file")
}

/// `B323`: the window is asked to keep the deck (`Outcome::save`) from another page alone.
#[test]
fn ctrl_s_saves_the_file_and_not_the_deck() {
    let mut w = desk();
    long(&mut w);
    let (id, text) = typed_into(&mut w);
    let save = |w: &mut Window| w.hands.dispatch(Input::Key("s", true, false, false));
    assert!(!save(&mut w).save, "the deck is not what is being written");
    w.settled();
    assert_eq!(on_disk(&w, &id), text);
    assert!(!world(&mut w, |x, _| x.edited));
    // The keys stay in the file.
    w.typed("more ");
    assert!(world(&mut w, |x, _| x.editor_text.contains("// mine more ")));
    w.go(PageId::Decks);
    assert!(save(&mut w).save);
}

type Switch = (&'static str, fn(&mut Window));

/// Every way another file takes the place of the one in the editor.
const SWITCHES: [Switch; 6] = [
    ("New world", |w| w.click("world:bar:new")),
    ("another world", |w| {
        let id = world(w, |x, _| {
            x.list.iter().map(|o| o.id.clone()).find(|id| x.open.as_ref().is_some_and(|o| o.id != *id))
        });
        w.click("world:bar:worlds");
        w.click(&format!("menu:worlds:{}", id.expect("another")));
    }),
    ("another file", |w| {
        w.click("world:editor:files");
        w.click("menu:files:openings.js");
    }),
    ("the launcher", |w| {
        w.click("world:apps");
        w.typed("engine.py");
        w.key("enter");
    }),
    ("another page", |w| w.go(PageId::Decks)),
    ("closing the app", |w| _ = neue_pages::world::keep(&mut w.hands.app)),
];

fn editor(w: &mut Window) -> (Option<String>, String, bool) {
    world(w, |x, _| (x.editor_path.clone(), x.editor_text.clone(), x.edited))
}

/// `B324`: what is typed in the editor and not saved is saved before another file takes its place, and stays where it is while
/// it cannot be.
#[test]
fn what_is_typed_is_saved_before_another_file_takes_its_place() {
    for (way, takes) in SWITCHES {
        let mut w = desk();
        long(&mut w);
        let first = world(&mut w, |x, _| x.open.as_ref().expect("a world").id.clone());
        world(&mut w, |x, app| x.create(app, "Second", None, YOU));
        world(&mut w, |x, app| assert!(x.open_world(app, &first)));
        let (id, text) = typed_into(&mut w);
        // The library's folder will not have it: a folder stands where the file did.
        let files = w.dir.path().join("data").join("world").join(&id).join("files");
        std::fs::remove_file(files.join("long.js")).expect("gone");
        std::fs::create_dir(files.join("long.js")).expect("a folder in its place");
        takes(&mut w);
        w.settled();
        assert_eq!(editor(&mut w), (Some("long.js".to_string()), text.clone(), true), "{way}");
        assert_eq!(world(&mut w, |x, _| x.open.as_ref().map(|o| o.id.clone())), Some(id.clone()), "{way}");
        let said = w.hands.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
        assert!(said.starts_with("long.js was not saved: "), "{way}: {said}");
        // Once it can be kept it is, and the other takes its place.
        std::fs::remove_dir(files.join("long.js")).expect("gone again");
        w.go(PageId::World);
        takes(&mut w);
        w.settled();
        assert_eq!(on_disk(&w, &id), text, "{way}");
    }
}

/// `B324`: Ai's own file, written while the person writes in another, leaves the editor and what is in it alone, and says so.
#[test]
fn ai_s_file_leaves_the_person_s_words_where_they_are() {
    for pace in [0, 240] {
        let mut w = desk();
        w.hands.app.update_settings(|s| s.world.typing = pace);
        long(&mut w);
        let (_, text) = typed_into(&mut w);
        let said = world(&mut w, |x, app| x.write(app, "other.js", "var other = 1;", AI)).expect("written");
        let neue_pages::world::Written::Done(said) = said else { panic!("typed over the person's words") };
        assert!(said.contains("The Editor stays on long.js"), "{said}");
        assert_eq!(world(&mut w, |x, _| x.peek("other.js")).as_deref(), Some("var other = 1;"));
        assert_eq!(editor(&mut w), (Some("long.js".to_string()), text.clone(), true));
        w.typed("still ");
        assert!(editor(&mut w).1.contains("// mine still "));
        // Nor is the file they write in taken away or written over.
        assert!(world(&mut w, |x, app| x.delete(app, "long.js", AI)).is_err());
        assert!(world(&mut w, |x, app| x.write(app, "long.js", "", AI)).is_err());
        // Saved, the editor is Ai's to show its file in again.
        world(&mut w, Worlds::save_editor);
        world(&mut w, |x, app| x.write(app, "other.js", "var other = 2;", AI)).expect("written");
        assert_eq!(editor(&mut w).0.as_deref(), Some("other.js"));
    }
}

/// `B326`: New file given the name of one that is there emptied it.
#[test]
fn a_new_file_of_a_name_that_is_there_opens_the_one_that_is() {
    let mut w = desk();
    let was = world(&mut w, |x, _| x.peek("openings.js"));
    assert!(was.as_ref().is_some_and(|text| !text.is_empty()));
    open(&mut w, &[BuiltInApp::Files]);
    let make = |w: &mut Window, name: &str| {
        w.click("world:files:new");
        w.typed(name);
        w.key("enter");
        w.settled();
    };
    make(&mut w, "openings.js");
    assert_eq!(world(&mut w, |x, _| x.peek("openings.js")), was);
    assert_eq!(editor(&mut w), (Some("openings.js".to_string()), was.clone().expect("words"), false));
    let said = |w: &Window| w.hands.app.notes.said().map(|n| n.words().to_string());
    assert_eq!(said(&w).as_deref(), Some("openings.js is there already, so it is opened as it is."));
    make(&mut w, "lib/new.js");
    assert_eq!(world(&mut w, |x, _| x.peek("lib/new.js")).as_deref(), Some(""));
    assert_eq!(editor(&mut w).0.as_deref(), Some("lib/new.js"));
}

/// A folder of the app's that a world only reads.
struct Own;

impl neue_pages::world::WorldMount for Own {
    fn prefix(&self) -> &'static str {
        "lib/own/"
    }
    fn dir(&self) -> String {
        "own".into()
    }
    fn readable(&self, _: &str) -> bool {
        true
    }
    fn writable(&self, _: &str) -> bool {
        false
    }
    fn listed(&self, _: &App) -> Vec<String> {
        vec!["own.js".into()]
    }
}

/// `B324`: a file that is only read takes no words, so none can be stuck in it.
#[test]
fn a_file_that_is_only_read_is_never_typed_in() {
    let mut w = desk();
    let own = w.dir.path().join("data").join("own");
    std::fs::create_dir_all(&own).expect("a folder");
    std::fs::write(own.join("own.js"), "theirs").expect("written");
    open(&mut w, &[BuiltInApp::Editor]);
    world(&mut w, |x, app| {
        assert_eq!(x.read_only(), None);
        x.mounts.push(Box::new(Own));
        x.open_in_editor(app, "lib/own/own.js");
    });
    assert!(w.says("Read only") && w.why_not("world:field:code").is_some());
    let at = w.at("world:field:code");
    w.click_at(at, Button::Primary);
    w.typed("mine");
    world(&mut w, |x, _| x.person_edited("mine".into()));
    assert_eq!(editor(&mut w), (Some("lib/own/own.js".to_string()), "theirs".to_string(), false));
    assert!(world(&mut w, |x, app| x.create(app, "Next", None, YOU)), "nothing holds it here");
}

/// `B324`: an edit that would not be saved is let go of by the person's press alone, on the note or beside Save.
#[test]
fn an_edit_that_cannot_be_saved_may_be_let_go_of() {
    for by_note in [true, false] {
        let mut w = desk();
        long(&mut w);
        let (id, text) = typed_into(&mut w);
        let file = w.dir.path().join("data").join("world").join(&id).join("files").join("long.js");
        std::fs::remove_file(&file).expect("gone");
        std::fs::create_dir(&file).expect("a folder in its place");
        assert!(!w.has("world:editor:let-go"), "nothing was refused yet");
        w.click("world:editor:save");
        w.settled();
        assert!(w.says("Not saved") && editor(&mut w).1 == text);
        if by_note {
            w.click("shell:note");
        } else {
            w.click("world:editor:let-go");
        }
        w.settled();
        assert_eq!(editor(&mut w), (Some("long.js".to_string()), String::new(), false));
        assert!(world(&mut w, |x, app| x.create(app, "Next", None, YOU)), "nothing holds it here");
    }
}

#[test]
fn ai_has_its_face_at_home_on_its_way_and_kept_at_home_and_a_hand_over_it_pets_it() {
    let mut w = desk();
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    open(&mut w, &[]);
    let said = |w: &Window| -> Vec<(String, [i32; 4])> {
        let page = &w.hands.page;
        let all = page.readings().into_iter().map(|r| (r.value.clone(), r.exact.map(|v| v.round() as i32)));
        // The bar's own face is said the same way: only what is on the page.
        let top = page.targets("world:page")[0].1[1] as i32;
        all.filter(|(words, r)| (words == "Ai" || words.starts_with("Ai, ")) && r[1] >= top).collect()
    };
    let home = |w: &Window| w.hands.page.targets("world:home")[0].1.map(|v| v.round() as i32);
    let at_home = |w: &Window| said(w).into_iter().filter(|(_, r)| *r == home(w)).map(|r| r.0).collect::<Vec<_>>();
    assert_eq!(at_home(&w), ["Ai"], "asleep, its still mark");
    let ink = |w: &Window, r: [i32; 4]| w.darkest_of(r) < 128;
    assert!(ink(&w, home(&w)));
    // Out on the desktop, its home is empty and it wears its work's face there.
    stood(&mut w, DeskPoint::new(700.0, 400.0));
    w.hands.dispatch(Input::Tick);
    w.settled();
    assert_eq!(at_home(&w), Vec::<String>::new());
    let runs = avatar_status::of(&AiDoes::Run("a.js".into())).expect("said").kind.expression().title().to_lowercase();
    let (cx, cy) = w.at("world:avatar");
    let on = |w: &Window| {
        said(w)
            .into_iter()
            .find(|(_, r)| r[0] as f32 <= cx && cx <= r[2] as f32 && r[1] as f32 <= cy && cy <= r[3] as f32)
    };
    assert_eq!(on(&w).expect("its face").0, format!("Ai, {runs}"));
    // A mouse back and forth over it, no button down, is petting: it answers with a face of its own.
    for i in 0..40 {
        w.hands.clock += 30;
        w.point((cx + if i % 2 == 0 { -8.0 } else { 8.0 }, cy));
    }
    w.settled();
    assert_ne!(on(&w).expect("its face").0, format!("Ai, {runs}"), "petted");
    // Kept at home it works there, alive.
    w.hands.app.update_settings(|s| s.world.avatar = false);
    w.settled();
    assert!(at_home(&w)[0].starts_with("Ai, "), "{:?}", at_home(&w));
}

/// Ai out on the desktop at work, let alone: where its face is.
fn out() -> (Window, (f32, f32)) {
    let mut w = desk();
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    open(&mut w, &[]);
    stood(&mut w, DeskPoint::new(700.0, 400.0));
    w.settled();
    let at = w.at("world:avatar");
    (w, at)
}

/// Whether the mouse going back and forth between two places forty times has the face answer; `between` done after each.
fn pets(w: &mut Window, [a, b]: [(f32, f32); 2], between: Option<Input<'_>>) -> bool {
    let was = neue_pages::ai::face::worn(&w.hands.app);
    for i in 0..40 {
        w.hands.clock += 30;
        w.point(if i % 2 == 0 { a } else { b });
        if let Some(input) = between {
            w.hands.dispatch(input);
        }
    }
    neue_pages::ai::face::worn(&w.hands.app) != was
}

#[test]
fn only_a_mouse_over_ai_with_no_button_down_pets_it_on_the_desktop() {
    let across = |(x, y): (f32, f32)| [(x - 8.0, y), (x + 8.0, y)];
    let (mut w, at) = out();
    assert!(pets(&mut w, across(at), None));
    let (mut w, at) = out();
    w.point(at);
    w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    assert!(!pets(&mut w, across(at), None), "it is carried");
    let (mut w, at) = out();
    assert!(!pets(&mut w, across((at.0 + 200.0, at.1 + 150.0)), None), "elsewhere on the desktop");
    let (mut w, at) = out();
    assert!(!pets(&mut w, across(at), Some(Input::Left)), "it came back from outside the window each time");
    // What stands over the whole window, her room or the takeover, is what the hand is on.
    let (mut w, _) = out();
    w.hands.app.update_settings(|s| s.ai.persona = "chessy".into());
    w.settled();
    let hands = &mut w.hands;
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    neue_pages::chessy::stage::open_petting(&mut hands.app, &drawn, hands.clock);
    w.settled();
    let at = w.at("world:avatar");
    assert!(!pets(&mut w, across(at), None), "her room is open");
    let (mut w, at) = out();
    let clock = w.hands.clock;
    neue_pages::chessy::stage::take_over(&mut w.hands.app, clock);
    w.settled();
    assert!(neue_pages::chessy::stage::covers(&w.hands.app) && !pets(&mut w, across(at), None), "the takeover plays");
}

#[test]
fn what_the_world_has_ai_wear_is_worn_there_alone() {
    // A phone's bar has its face beside the one in the World, while that is in another app than the one on screen.
    let mut w = phone();
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    open(&mut w, &[BuiltInApp::Editor]);
    stood(&mut w, DeskPoint::new(200.0, 300.0));
    w.settled();
    w.hands.dispatch(Input::Tick);
    w.settled();
    let wears = |w: &Window, spot: &str| {
        let r = w.hands.page.whole(spot).unwrap_or_else(|| panic!("no {spot}"));
        let said = w
            .hands
            .page
            .readings()
            .into_iter()
            .find(|said| said.value.starts_with("Ai, ") && said.exact.map(f32::to_bits) == r.map(f32::to_bits));
        said.unwrap_or_else(|| panic!("nothing at {r:?}")).value
    };
    let runs = avatar_status::of(&AiDoes::Run("a.js".into())).expect("said").kind.expression().title().to_lowercase();
    assert_eq!(wears(&w, "spot:face.world"), format!("Ai, {runs}"));
    let own = neue_pages::ai::face::worn(&w.hands.app).title().to_lowercase();
    assert_ne!(own, runs);
    assert_eq!(wears(&w, "spot:face.bar"), format!("Ai, {own}"));
}

#[test]
fn chessy_stands_in_the_world_s_lines_by_her_emoticon() {
    let mut w = desk();
    w.hands.app.update_settings(|s| (s.ai.enabled, s.ai.persona) = (true, "chessy".into()));
    w.settled();
    let marks = w.hands.page.targets("world:mark");
    let [left, top, right, foot] = marks.first().expect("the line to ask on").1.map(|v| v as i32);
    assert!(right - left > 20, "wider than Ai's mark: {left} to {right}");
    assert!(w.darkest_of([left, top, right, foot]) < 128);
}

/// Back and forth over its face on the desktop is petting, as in the panel; the same beside it is not.
#[test]
fn a_hand_on_ai_s_face_on_the_desktop_is_answered_and_one_beside_it_is_not() {
    let pets = |beside: f32| {
        let mut w = desk();
        w.hands.app.update_settings(|s| s.ai.enabled = true);
        neue_pages::ai::face::hold_still(&mut w.hands.app, false);
        world(&mut w, |x, app| x.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("a.js".into())));
        w.settled();
        w.hands.wait(3_000);
        let (x, y) = w.at("world:avatar");
        for step in 0..24 {
            w.hands.clock += 60;
            w.point((x + beside + if step % 2 == 0 { 9.0 } else { -9.0 }, y));
        }
        w.hands.wait(32);
        neue_pages::ai::face::worn(&w.hands.app)
    };
    let shy = neue_core::ai::avatar::expression::Expression::Shy;
    assert_eq!(pets(0.0), shy);
    assert_ne!(pets(300.0), shy);
}

/// The window that comes to the front is said, and what the Terminal answers, beside the line the keys are on.
#[test]
fn a_window_that_comes_to_the_front_and_what_the_terminal_answers_are_said() {
    let mut w = desk();
    w.hands.app.listened = true;
    w.settled();
    let heard = |w: &mut Window, does: &dyn Fn(&mut Window)| {
        let was: Vec<u64> = w.hands.app.aloud.said().iter().map(|said| said.id).collect();
        does(w);
        w.settled();
        let now = w.hands.app.aloud.said().into_iter().filter(|said| !was.contains(&said.id));
        now.map(|said| said.name).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(heard(&mut w, &|w| w.alt("1")), "Files window.");
    assert_eq!(heard(&mut w, &|w| w.alt("3")), "Terminal window.");
    let answer = heard(&mut w, &|w| {
        w.click("world:field:prompt");
        w.typed("ls");
        w.key("enter");
    });
    let last = world(&mut w, |x, _| x.terminal.last().expect("a line").text.clone());
    assert!(!last.is_empty() && answer.ends_with(&last) && !answer.contains("window"), "{answer:?}, {last:?}");
}

/// Tab comes to the Terminal's line as a pointer does: what is typed is in it, and what it answers is said.
#[test]
fn the_terminal_is_typed_in_by_the_keys_alone() {
    let mut w = desk();
    w.hands.app.listened = true;
    w.settled();
    world(&mut w, |x, _| x.terminal = Vec::new());
    w.alt("3");
    let mut met = Vec::new();
    for _ in 0..60 {
        w.key("tab");
        w.settled();
        met.extend(w.hands.shell.reads_on(&w.hands.app, &w.hands.page));
        if w.hands.shell.field(&w.hands.app).is_some() {
            break;
        }
    }
    // Nor to what only a pointer has a use for: the window itself, the bar and the edges it is dragged by.
    let told: Vec<String> = w.hands.page.said().all().iter().map(|said| said.name.clone()).collect();
    assert_eq!(
        (met.last().map(String::as_str), told.iter().filter(|t| *t == "A command").count()),
        (Some("world:field:prompt"), 1)
    );
    assert!(!told.contains(&"Resize".to_string()), "{told:?}");
    w.key("escape");
    for _ in 0..60 {
        w.key("tab");
        met.extend(w.hands.shell.reads_on(&w.hands.app, &w.hands.page));
        if w.hands.shell.field(&w.hands.app).is_some() {
            break;
        }
    }
    let dragged =
        met.iter().filter(|name| ["world:win:", "world:title:", "world:edge:"].iter().any(|p| name.starts_with(p)));
    assert_eq!(dragged.count(), 0, "{met:?}");
    assert_eq!(w.hands.shell.field(&w.hands.app), Some(""));
    w.typed("ls");
    w.settled();
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("ls"));
    w.key("enter");
    w.settled();
    let heard: Vec<String> = w.hands.app.aloud.said().into_iter().map(|said| said.name).collect();
    let last = world(&mut w, |x, _| x.terminal.last().expect("a line").text.clone());
    assert!(heard.iter().any(|said| said.ends_with(&last)), "{heard:?}, {last:?}");
}

/// A window opened by a key has the keys, the Terminal on its line; one put away gives them to the next, and the last to its icon. Never
/// one a hand opened, one that Ai brings, or one that comes while something is being written (B1616).
#[test]
fn a_window_opened_by_a_key_has_the_keys() {
    let on = |w: &Window| w.hands.shell.reads_on(&w.hands.app, &w.hands.page).unwrap_or_default();
    let mut w = desk();
    w.alt("3");
    w.settled();
    assert_eq!((on(&w).as_str(), w.hands.shell.field(&w.hands.app)), ("world:field:prompt", Some("")));
    // Nothing is written in it yet, and the next window has them too.
    w.alt("1");
    w.settled();
    assert!(w.hands.shell.field(&w.hands.app).is_none() && on(&w) != "world:field:prompt", "{}", on(&w));
    w.alt("1");
    w.settled();
    w.typed("ls");
    // What is being written has the keys whatever opens.
    w.alt("1");
    w.settled();
    assert_eq!((front(&mut w).as_deref(), w.hands.shell.field(&w.hands.app)), (Some("files"), Some("ls")));
    w.key("escape");
    w.alt("1");
    w.settled();
    assert_eq!(front(&mut w).as_deref(), Some("terminal"), "put down again");
    assert_eq!(on(&w), "world:field:prompt", "the next in front");
    w.key("escape");
    w.alt("3");
    w.settled();
    assert_eq!((front(&mut w), on(&w)), (None, "world:icon:terminal".to_string()));
    w.alt("1");
    w.settled();
    let file = on(&w);
    let (room, at) = (w.hands.page.press_at("world:win:files"), w.hands.page.press_at(&file));
    let (room, at) = (room.expect("the window"), at.expect("something in it"));
    assert!(at[0] >= room[0] && at[1] > room[1] + 20.0 && at[3] <= room[3], "{file}");
    // Ai's window, and one a pointer opened.
    let mut w = desk();
    world(&mut w, |x, app| x.arrive_now(app, &BuiltInApp::Terminal.app(), &AiDoes::Run("a.js".into())));
    w.settled();
    assert_eq!((on(&w).as_str(), w.hands.app.keys_on.is_none()), ("", true));
    let mut w = desk();
    open(&mut w, &[BuiltInApp::Terminal]);
    w.settled();
    assert_eq!(on(&w), "");
}

/// The words by the pointer are what one click does (B1725): one picks an icon or a file, and two open it; a finger's tap opens it.
#[test]
fn an_icon_and_a_file_say_what_one_click_does() {
    let says = |w: &Window, name: &str| {
        let found = w.hands.page.presses().into_iter().find(|(press, _)| press.name == name);
        found.unwrap_or_else(|| panic!("no {name}")).0.caption.clone().unwrap_or_default()
    };
    let icon = "world:icon:library";
    let mut w = desk();
    assert_eq!(says(&w, icon), "Select");
    w.click(icon);
    w.settled();
    assert_ne!(front(&mut w).as_deref(), Some("library"), "it is only picked");
    assert_eq!(says(&w, icon), "Double-click to open");
    w.click(icon);
    w.settled();
    assert_ne!(front(&mut w).as_deref(), Some("library"), "and one more click a while later picks it again");
    double(&mut w, icon);
    w.settled();
    assert_eq!(front(&mut w).as_deref(), Some("library"));
    assert_eq!(says(&over(Form::Tablet, (2560, 1600), 2.0), icon), "Open");
}
