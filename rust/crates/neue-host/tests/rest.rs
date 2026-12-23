//! The app at rest (`docs/PERFORMANCE.md` §1 and §2.2; Kotlin's `OvernightRestTest`, `AmbientLoopsTest` and
//! `MinimisedStopTest`): with nobody there it draws nothing, on every page there is, on a desk, a tablet and a phone; a window
//! nobody can see draws nothing whatever changes, and the first frame back holds all of it.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::desk::Input;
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
    (dir, root)
}

fn open(root: &DataRoot, (_, width, height, density, android): (&str, u32, u32, f32, bool)) -> (Host, Surface) {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    host.app.android = android;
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

/// The frames asked for over a hundred looks at a window left alone, and whether it goes to sleep with nothing to wake it.
fn at_rest(host: &mut Host, surface: &mut Surface) -> (usize, Option<Instant>) {
    let mut next = None;
    let frames = (0..100).filter(|_| {
        next = host.tick();
        frame(host, surface)
    });
    (frames.count(), next)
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
            assert_eq!(at_rest(&mut host, &mut surface), (0, None), "{what}, a minute on");
            // Another window in front.
            host.set_focused(true);
            settle(&mut host, &mut surface, &what);
            host.set_focused(false);
            assert_eq!(at_rest(&mut host, &mut surface), (0, None), "{what}, behind another");
            host.set_focused(true);
        }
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
}
