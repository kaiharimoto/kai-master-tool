//! The app at rest (`docs/PERFORMANCE.md` §1 and §2.2; Kotlin's `OvernightRestTest`, `AmbientLoopsTest` and
//! `MinimisedStopTest`): with nobody there it draws nothing, on every page there is, on a desk, a tablet and a phone; a window
//! nobody can see draws nothing whatever changes, and the first frame back holds all of it.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_core::ai::avatar::expression::Expression;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::{hold_still, worn};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::diagnostics;
use neue_pages::shell::{FrameMeter, PageId};
use neue_profile::DataRoot;
use skia_safe::Surface;

/// The windows the app is used in: a desk's, a tablet's, and a phone's both ways.
const WINDOWS: [(&str, u32, u32, f32, bool); 4] = [
    ("desk", 1600, 900, 1.0, false),
    ("tablet", 2560, 1600, 2.0, true),
    ("phone", 1080, 2400, 2.625, true),
    ("phone lying down", 2400, 1080, 2.625, true),
];

fn root() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    // The first look at a screen for a finger says what a finger does, and stands twelve seconds: this is a later one.
    let library = neue_store::open(&root).expect("the database");
    let mut settings = neue_store::prefs::neue_ui(&library).expect("the settings").value;
    settings.touch_intro_seen = true;
    neue_store::prefs::save_neue_ui(&library, &settings).expect("the settings");
    (dir, root)
}

fn open(root: &DataRoot, (_, width, height, density, android): (&str, u32, u32, f32, bool)) -> (Host, Surface) {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.app.android = android;
    host.app.builder.form = Form::of(width as f32 / density, height as f32 / density, android);
    host.set_window(width, height, density);
    let surface = skia_safe::surfaces::raster_n32_premul((64, 64)).expect("a canvas");
    (host, surface)
}

/// A frame drawn if one is asked for, as the window draws one. Whether one was.
fn frame(host: &mut Host, surface: &mut Surface) -> bool {
    let asked = host.take_redraw();
    if asked {
        host.lay_out().expect("a page");
        host.paint(surface.canvas());
    }
    asked
}

/// The wall clock, in milliseconds.
fn wall() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970");
    i64::try_from(since.as_millis()).expect("a time")
}

/// Ticked and drawn until it asks for nothing within a second, as a window left alone.
fn settle(host: &mut Host, surface: &mut Surface, what: &str) {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let next = host.tick();
        let drew = frame(host, surface);
        if !drew && next.is_none_or(|at| at > Instant::now() + Duration::from_secs(1)) {
            return;
        }
        assert!(Instant::now() < until, "{what} never settles");
        let wait = next.map_or(Duration::ZERO, |at| at.saturating_duration_since(Instant::now()));
        std::thread::sleep(wait.min(Duration::from_millis(50)));
    }
}

/// Looked at until it has asked for nothing for a hundred looks on end, with nothing to wake it. What a page began on a thread
/// ends when it ends, and shows that in a frame of its own, so a few frames may come first; what draws by itself never stops.
fn rests(host: &mut Host, surface: &mut Surface, what: &str) {
    let (mut frames, mut still) = (0, 0);
    while still < 100 {
        let next = host.tick();
        if frame(host, surface) {
            (frames, still) = (frames + 1, 0);
        } else {
            still += 1;
        }
        assert!(frames <= 5, "{what}: it goes on drawing");
        // The World's taskbar, which a phone has not, has a clock: the page is woken as each minute begins, and at no other time.
        let turns = |at: Instant| {
            let ahead = i64::try_from(at.saturating_duration_since(Instant::now()).as_millis()).expect("a while");
            what.starts_with("World on a")
                && !what.contains("phone")
                && (wall() + ahead + 500).rem_euclid(60_000) < 1_000
        };
        assert!(still == 0 || next.is_none_or(turns), "{what}: it is woken again with nothing drawn");
        std::thread::sleep(Duration::from_micros(500));
    }
}

#[test]
fn every_page_draws_nothing_with_nobody_there() {
    let (_dir, root) = root();
    for window in WINDOWS {
        let (mut host, mut surface) = open(&root, window);
        for page in PageId::ALL {
            let what = format!("{} on a {}", page.title(), window.0);
            host.app.go(page, None);
            host.dispatch(Input::Tick);
            assert_eq!(host.shell.page(), page);
            // The pointer over the page and out of the window again, as it is left.
            host.dispatch(Input::Moved(300.0, 300.0));
            host.dispatch(Input::Left);
            settle(&mut host, &mut surface, &what);
            // A minute gone by, with the window still looked at.
            host.app.ambient.input(host.now() - 60_000);
            assert!(!host.app.ambient.awake(host.now()));
            rests(&mut host, &mut surface, &format!("{what}, a minute on"));
            // Another window in front.
            host.set_focused(true);
            settle(&mut host, &mut surface, &what);
            host.set_focused(false);
            rests(&mut host, &mut surface, &format!("{what}, behind another"));
            host.set_focused(true);
        }
    }
}

#[test]
fn the_assistant_s_face_falls_asleep_and_then_draws_nothing() {
    let (_dir, root) = root();
    for window in WINDOWS {
        let (mut host, mut surface) = open(&root, window);
        settle(&mut host, &mut surface, window.0);
        hold_still(&mut host.app, false);
        let soon = |next: Option<Instant>| next.is_some_and(|at| at < Instant::now() + Duration::from_millis(100));
        host.dispatch(Input::Tick);
        assert!(soon(host.tick()), "{}: it is alive while somebody is there", window.0);
        host.app.ambient.input(host.now() - 60_000);
        settle(&mut host, &mut surface, window.0);
        assert_eq!(worn(&host.app), Expression::Sleeping);
        rests(&mut host, &mut surface, window.0);
        // Behind another window it holds as it was.
        host.set_focused(true);
        host.dispatch(Input::Moved(300.0, 300.0));
        assert_eq!(worn(&host.app), Expression::Waking);
        host.set_focused(false);
        settle(&mut host, &mut surface, window.0);
        rests(&mut host, &mut surface, window.0);
    }
}

#[test]
fn a_window_nobody_can_see_draws_nothing_and_the_first_frame_back_holds_all_that_changed() {
    let (_dir, root) = root();
    let (mut host, mut surface) = open(&root, WINDOWS[0]);
    settle(&mut host, &mut surface, "the builder");
    host.set_hidden(true);
    assert!(host.app.ambient.away(host.now()), "nobody is there");
    let mut drew = 0;
    for change in 1..=40 {
        host.app.note(format!("change {change}"));
        host.invalidate();
        host.tick();
        drew += usize::from(frame(&mut host, &mut surface));
    }
    // Even the frame meter, which asks for every frame.
    host.app.meter = Some(FrameMeter::default());
    let next = host.tick();
    assert!(next.is_none_or(|at| at > Instant::now() + Duration::from_millis(500)), "it is not woken for one");
    assert_eq!(drew + usize::from(frame(&mut host, &mut surface)), 0);
    host.app.meter = None;
    host.set_hidden(false);
    assert!(!host.app.ambient.away(host.now()) && host.app.ambient.awake(host.now()));
    assert!(frame(&mut host, &mut surface), "at once");
    assert!(host.laid().expect("a page").placed.readings().iter().any(|r| r.value == "change 40"), "the latest");
    // Said again it is no news, and a window that was seen all along owes no frame.
    settle(&mut host, &mut surface, "the builder");
    host.set_hidden(false);
    assert!(!host.take_redraw());
    // One that was covered is drawn whole when it is seen again, though nothing changed: the system may have kept none of it.
    host.set_hidden(true);
    host.set_hidden(false);
    assert!(host.take_redraw());
}

/// The file to send is gathered on a thread of its own: the window sleeps meanwhile, and shows what came of it.
#[test]
fn what_a_thread_ends_with_is_drawn_when_it_comes() {
    let (_dir, root) = root();
    let (mut host, mut surface) = open(&root, WINDOWS[0]);
    settle(&mut host, &mut surface, "the builder");
    diagnostics::save(&mut host.app);
    let until = Instant::now() + Duration::from_secs(20);
    let mut drawn = false;
    while diagnostics::working(&host.app).is_some() {
        assert!(Instant::now() < until, "it never came");
        assert!(!frame(&mut host, &mut surface) || drawn, "nothing came yet");
        std::thread::sleep(Duration::from_millis(1));
        host.tick();
        drawn = !host.app.asked.is_empty();
    }
    assert!(frame(&mut host, &mut surface), "the setting offers it again");
}

/// A glide asks for its next frame at once. In a window that is let draw whenever it likes, it takes as many steps as its screen shows frames
/// and no more; in one whose system says when to draw, each of them.
#[test]
fn a_glide_is_drawn_no_oftener_than_the_screen_shows() {
    let (_dir, root) = root();
    let glides = |paces: bool| {
        let (mut host, mut surface) = open(&root, WINDOWS[0]);
        if paces {
            host.paces();
            host.set_frames(20.0);
        }
        settle(&mut host, &mut surface, "the builder");
        let out = host.app.builder.groups_on;
        host.app.builder.set_groups(!out);
        host.invalidate();
        let (began, mut steps, mut spins) = (Instant::now(), Vec::new(), 0);
        while began.elapsed() < Duration::from_secs(2) {
            let next = host.tick();
            // Asked before the frame is drawn: what a slow one takes is no word of the window's.
            spins += usize::from(next.is_some_and(|at| at <= Instant::now()));
            if frame(&mut host, &mut surface) {
                steps.push(began.elapsed());
            }
            // Woken again and again, as a window is by everything else that is said to it.
            let waits = next.map_or(Duration::from_millis(5), |at| at.saturating_duration_since(Instant::now()));
            std::thread::sleep(waits.min(Duration::from_millis(5)));
        }
        steps.retain(|at| *at < Duration::from_millis(300));
        (steps.len(), spins)
    };
    let ((own, at_once), (paced, spins)) = (glides(false), glides(true));
    assert!((3..=8).contains(&paced), "one every fifty milliseconds and the one that set it off, in 300 ms: {paced}");
    assert!(spins < 3, "it waits for the next of them, and does not ask at once {spins} times");
    // How many it draws is the machine's affair: that it asks for the next at once after each is what is held.
    println!("{own} steps of its own, {at_once} asked for at once; {paced} paced, {spins}");
    assert!(own > 1 && at_once >= own, "{own} steps of its own, and the next asked for at once {at_once} times");
}

/// Covered or minimised in the middle of a glide, a window comes to rest as one in sight does, and its first frame back has the end of it.
#[test]
fn a_glide_in_a_window_nobody_can_see_comes_to_its_end() {
    let (_dir, root) = root();
    let (mut host, mut surface) = open(&root, WINDOWS[0]);
    host.paces();
    settle(&mut host, &mut surface, "the builder");
    let out = host.app.builder.groups_on;
    host.app.builder.set_groups(!out);
    host.invalidate();
    for _ in 0..3 {
        host.tick();
        frame(&mut host, &mut surface);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(host.tick().is_some_and(|at| at < Instant::now() + Duration::from_millis(100)), "it is on its way");
    host.set_hidden(true);
    let (began, mut looks) = (Instant::now(), 0);
    while let Some(next) = host.tick().filter(|at| *at < Instant::now() + Duration::from_secs(1)) {
        assert!(began.elapsed() < Duration::from_secs(5), "it never rests");
        assert!(!frame(&mut host, &mut surface), "nobody can see it");
        looks += 1;
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    assert!(looks < 60, "woken {looks} times for the rest of 320 ms");
    host.set_hidden(false);
    assert!(frame(&mut host, &mut surface));
    settle(&mut host, &mut surface, "the builder in sight again");
}
