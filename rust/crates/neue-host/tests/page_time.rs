//! A page's own time, as a window keeps it: asleep while nothing is asked, ticked when the page said and not before, at rest
//! when nobody is there, and woken by a page's thread. The page is a toy.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use neue_core::input::desk_mouse;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::Node;
use neue_pages::ai::face::hold_still;
use neue_pages::desk::{Button, Input, Outcome};
use neue_pages::shell::{App, Drawn, Held, Page, PageId, Room, Shell};
use quick::quick;

/// The made-up scene in a desk's window, on the builder.
fn scene() -> Host {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let loaded =
        builder::load(&builder::Source::Scene(folder.display().to_string())).unwrap_or_else(|why| panic!("{why}"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.set_window(1600, 900, 1.0);
    host
}

/// The toy's own state: when it asks to be ticked, the ticks it was given, and what its threads found.
struct Toy {
    due: Option<i64>,
    drift: Option<i64>,
    ticks: Vec<i64>,
    found: Vec<u32>,
    sent: Receiver<u32>,
    sender: Sender<u32>,
}

impl Held for Toy {
    fn make(_: &App) -> Self {
        let (sender, sent) = channel();
        Toy { due: None, drift: None, ticks: Vec::new(), found: Vec::new(), sent, sender }
    }
}

struct ToyPage;

impl Page for ToyPage {
    fn id(&self) -> PageId {
        PageId::Decks
    }
    fn body(&self, kit: &Kit, _: &App, _: Room) -> Node {
        kit.words("A toy", false, false)
    }
    fn open(&mut self, app: &mut App, _: Option<&str>) {
        app.with(|_: &mut Toy, _| ());
    }
    fn input(&mut self, app: &mut App, _: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        app.with(|toy: &mut Toy, _| match input {
            // A key asks for a tick 65 ms on.
            Input::Key("t", ..) => {
                toy.due = Some(time + 65);
                Outcome::done()
            }
            Input::Tick => {
                toy.ticks.push(time);
                toy.due = toy.due.filter(|at| time < *at);
                toy.drift = toy.drift.map(|at| if time < at { at } else { time + 65 });
                let before = toy.found.len();
                toy.found.extend(toy.sent.try_iter());
                Outcome { redraw: toy.found.len() > before, ..Outcome::default() }
            }
            _ => Outcome::default(),
        })
    }
    fn wakes(&self, app: &App) -> Option<i64> {
        app.held::<Toy>()?.due
    }
    fn ambient(&self, app: &App) -> Option<i64> {
        app.held::<Toy>()?.drift
    }
}

/// The same on the toy, drawn once.
fn open() -> Host {
    let mut host = scene();
    host.shell = Shell::new().with_page(Box::new(ToyPage));
    host.shell.go(&mut host.app, PageId::Decks, None);
    host.invalidate();
    host.lay_out();
    host.take_redraw();
    host
}

fn toy(host: &Host) -> &Toy {
    host.app.held().expect("the toy")
}

/// The window's loop until `done`, sleeping as long as it is told to; how many times it looked.
fn run(host: &mut Host, done: impl Fn(&Toy) -> bool) -> usize {
    for looked in 1..1_000 {
        let next = host.tick();
        if done(toy(host)) {
            return looked;
        }
        std::thread::sleep(next.expect("it is to look again").saturating_duration_since(Instant::now()));
    }
    panic!("it never came");
}

#[test]
fn a_page_that_asks_for_nothing_is_never_woken() {
    let mut host = open();
    assert_eq!((host.tick(), host.tick()), (None, None));
    assert!(toy(&host).ticks.is_empty() && !host.take_redraw());
}

#[test]
fn a_page_that_asks_for_65_ms_is_ticked_then_and_not_before() {
    let mut host = open();
    let before = Instant::now();
    assert!(host.dispatch(Input::Key("t", false, false, false)).handled);
    let due = toy(&host).due.expect("asked");
    let looked = run(&mut host, |toy| !toy.ticks.is_empty());
    // The page's clock counts whole milliseconds, so 65 of them on it are more than 64 on this one.
    assert!(before.elapsed() > Duration::from_millis(64));
    assert!(looked <= 2, "it slept through to it: {looked}");
    let ticks = &toy(&host).ticks;
    assert!(ticks.len() == 1 && ticks[0] >= due, "{ticks:?}, due {due}");
    assert_eq!(host.tick(), None, "and asleep again");
    assert_eq!(toy(&host).ticks.len(), 1);
}

#[test]
fn what_moves_by_itself_rests_while_nobody_looks() {
    let mut host = open();
    host.app.with(|toy: &mut Toy, _| toy.drift = Some(i64::MIN));
    run(&mut host, |toy| toy.ticks.len() == 3);
    let ticks = toy(&host).ticks.clone();
    assert!(ticks.windows(2).all(|two| two[1] - two[0] >= 65), "at its own pace: {ticks:?}");
    host.set_focused(false);
    assert_eq!((host.tick(), toy(&host).ticks.len()), (None, 3), "its last frame stands");
    // What was asked for is not held back.
    host.app.with(|toy: &mut Toy, _| toy.due = Some(i64::MIN));
    assert_eq!((host.tick(), toy(&host).ticks.len()), (None, 4));
    std::thread::sleep(Duration::from_millis(70));
    assert_eq!((host.tick(), toy(&host).ticks.len()), (None, 4));
    host.set_focused(true);
    assert!(host.tick().is_some(), "looked at again, it goes on");
    assert_eq!(toy(&host).ticks.len(), 5);
}

#[test]
fn a_thread_that_finishes_wakes_the_window_once_and_its_page_sees_what_it_found() {
    let mut host = open();
    let woken = Arc::new(AtomicUsize::new(0));
    // A studio has no window to wake: nothing happens, and the page reads it whenever it is next drawn.
    host.app.waker.wake();
    assert_eq!((host.tick(), toy(&host).ticks.len()), (None, 1));
    let window = Arc::clone(&woken);
    host.app.waker.bind(move || {
        window.fetch_add(1, Ordering::SeqCst);
    });
    let (waker, sender) = (host.app.waker.clone(), toy(&host).sender.clone());
    let thread = std::thread::spawn(move || {
        for found in [7, 8] {
            sender.send(found).expect("the page is there");
            waker.wake();
        }
    });
    thread.join().expect("the thread");
    assert_eq!(woken.load(Ordering::SeqCst), 1, "once, for all it found");
    assert!(toy(&host).found.is_empty() && !host.take_redraw());
    assert_eq!(host.tick(), None);
    assert!(host.take_redraw());
    assert_eq!(toy(&host).found, [7, 8]);
    assert_eq!((host.tick(), toy(&host).ticks.len(), woken.load(Ordering::SeqCst)), (None, 2, 1));
    // The next time it is woken again.
    toy(&host).sender.send(9).expect("the page is there");
    host.app.waker.wake();
    host.tick();
    assert_eq!((toy(&host).found.len(), woken.load(Ordering::SeqCst)), (3, 2));
}

#[test]
fn a_press_held_still_is_a_hold_at_its_time_and_the_window_sleeps_after_it() {
    quick(Duration::from_secs(5), || {
        let mut host = scene();
        assert_eq!(host.tick(), None);
        let (x, y) = {
            let placed = &host.lay_out().expect("a page").placed;
            let cards = placed.targets("card:pool:");
            let r = cards.first().expect("a card in the pool").1;
            (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
        };
        host.dispatch(Input::Moved(x, y));
        let pressed = Instant::now();
        host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        let hold = Duration::from_millis(desk_mouse::HOLD_MS.unsigned_abs());
        // The card rises as its hold runs, painted again each time and never laid out: the window looks a frame at a time.
        while host.app.desk.viewing.is_none() {
            assert!(host.tick().is_some(), "still rising, or held");
            assert!(host.take_redraw() && host.laid().is_some());
            if pressed.elapsed() >= hold + Duration::from_secs(5) {
                return pressed.elapsed();
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        // The hands' clock counts whole milliseconds, so the press is on it up to one before it was made.
        assert!(pressed.elapsed() + Duration::from_millis(1) >= hold, "not before its time");
        let late = pressed.elapsed().saturating_sub(hold);
        let opened = Instant::now();
        while host.tick().is_some() {
            if opened.elapsed() >= Duration::from_secs(5) {
                return opened.elapsed();
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        late.max(opened.elapsed())
    });
}
