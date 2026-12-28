//! Where the window opens and what is kept of where it was left (`Main.kt`'s `windowState`), in dp of its screen.

use std::time::Duration;

use neue_core::stored::generated::WindowBounds;
use neue_pages::phone_preview::Viewport;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowAttributes};

/// How large the window opens the first time, and the smallest it is made, in dp.
const FIRST: (f64, f64) = (1440.0, 900.0);
const LEAST: (f64, f64) = (1024.0, 680.0);
/// What of a screen's height is the system's own, in dp: its bar and the window's.
const BARS: f64 = 80.0;
/// The largest it is opened, in dp: past any screen, and a size every system can be asked for.
const MOST: f64 = 16_384.0;

/// How long the window has stood still before where it stands is kept (`delay(600)`).
pub const SETTLES: Duration = Duration::from_millis(600);

/// A screen there is: its corner and its size in pixels, and its pixels a dp.
#[derive(Debug, Clone, Copy)]
pub struct Screen {
    /// Its corner, among all the screens.
    pub at: (i32, i32),
    /// Its size.
    pub size: (u32, u32),
    /// Its pixels a dp.
    pub scale: f64,
}

impl From<MonitorHandle> for Screen {
    fn from(screen: MonitorHandle) -> Self {
        let (at, size) = (screen.position(), screen.size());
        Screen { at: (at.x, at.y), size: (size.width, size.height), scale: screen.scale_factor() }
    }
}

impl Screen {
    /// Its size in dp.
    fn room(&self) -> (f64, f64) {
        (f64::from(self.size.0) / self.scale, f64::from(self.size.1) / self.scale)
    }
}

/// The screens there are now, the system's own first one before the others.
pub fn screens(event_loop: &ActiveEventLoop) -> (Option<Screen>, Vec<Screen>) {
    (event_loop.primary_monitor().map(Screen::from), event_loop.available_monitors().map(Screen::from).collect())
}

/// How much of a window's bar has to stand on a screen for it to be taken hold of, in dp: across and down.
const HOLD: (f64, f64) = (96.0, 24.0);

/// The one of `screens` on which a window left at `kept` can be taken hold of. The one it was left on may have been taken away
/// since, and a window opened there is one nobody can reach. What is kept is in the dp of its own screen, and so may be read as a
/// place on another: of two, it is the one that shows more of it, by which the system chose its scale too.
fn reachable<'a>(kept: &WindowBounds, screens: &'a [Screen]) -> Option<&'a Screen> {
    let shown = |screen: &Screen| {
        let scale = screen.scale;
        let shared = |from: f64, long: f64, corner: i32, size: u32| {
            let (start, end) = (f64::from(corner), f64::from(corner) + f64::from(size));
            (from + long).min(end) - from.max(start)
        };
        let (x, y) = (f64::from(kept.x) * scale, f64::from(kept.y) * scale);
        let (width, height) = (f64::from(kept.width) * scale, f64::from(kept.height) * scale);
        let across = shared(x, width, screen.at.0, screen.size.0);
        let held =
            across >= HOLD.0 * scale && shared(y, HOLD.1 * scale, screen.at.1, screen.size.1) >= HOLD.1 * scale / 2.0;
        held.then(|| across * shared(y, height, screen.at.1, screen.size.1) / (width * height))
    };
    // No place at all is on no screen: what is no number is passed over by `min` and `max`.
    let screens = if kept.x.is_finite() && kept.y.is_finite() { screens } else { &[] };
    let held = screens.iter().filter_map(|screen| Some((screen, shown(screen)?)));
    held.reduce(|best, next| if next.1 > best.1 { next } else { best }).map(|(screen, _)| screen)
}

/// How far a window may reach past its screen with nothing of it lost, in dp: its frame, which the system counts to it.
const EDGE: f64 = 16.0;

/// Whether a window left at `kept` on `own` is too large for it and hangs off for that: an app that made every window as large as
/// usual left it so. One that fits hangs where somebody put it, and one spread over two of the `screens` is whole
/// (`WindowPlace.whole`).
fn hangs(kept: &WindowBounds, own: &Screen, screens: &[Screen]) -> bool {
    let scale = own.scale;
    let of = |screen: &Screen| {
        let (x, y) = (f64::from(screen.at.0), f64::from(screen.at.1));
        [x, y, x + f64::from(screen.size.0), y + f64::from(screen.size.1)]
    };
    // Whether some of the box, by its corners in pixels, is on none of the screens.
    let lost = |[x, y, right, bottom]: [f64; 4]| {
        let shared = |screen: &Screen| {
            let at = of(screen);
            (right.min(at[2]) - x.max(at[0])).max(0.0) * (bottom.min(at[3]) - y.max(at[1])).max(0.0)
        };
        screens.iter().map(shared).sum::<f64>() < (right - x) * (bottom - y) * 0.999
    };
    let (width, height) = (f64::from(kept.width), f64::from(kept.height));
    let (x, y) = (f64::from(kept.x) * scale, f64::from(kept.y) * scale);
    let (right, bottom) = (x + width * scale, y + height * scale);
    let (at, room, edge) = (of(own), own.room(), EDGE * scale);
    let across = width >= room.0 && lost([x + edge, y.max(at[1]), right - edge, bottom.min(at[3])]);
    let down = height >= room.1 - BARS && lost([x.max(at[0]), y + edge, right.min(at[2]), bottom - edge]);
    across || down
}

/// The least a window is made on `screen`: never more than it has room for (`WindowPlace.least`).
fn least(screen: Option<&Screen>) -> (f64, f64) {
    let Some((width, height)) = screen.map(Screen::room) else { return LEAST };
    (LEAST.0.min(width), LEAST.1.min(height - BARS))
}

/// The least a window is made where it may be moved from one screen to another: what the smallest has room for
/// (`WindowPlace.least` of them all).
fn least_of_all(first: Option<&Screen>, screens: &[Screen]) -> (f64, f64) {
    let all = first.into_iter().chain(screens).map(|screen| least(Some(screen)));
    all.fold(LEAST, |least, own| (least.0.min(own.0), least.1.min(own.1)))
}

/// Where a window of the usual size stands the first time, its corner in the middle of `screen`; none where it has not the room.
fn middle(screen: &Screen) -> Option<(f64, f64)> {
    let (width, height) = screen.room();
    let (x, y) = (f64::from(screen.at.0) / screen.scale, f64::from(screen.at.1) / screen.scale);
    let spare = (width - FIRST.0, height - BARS - FIRST.1);
    (spare.0 >= 0.0 && spare.1 >= 0.0).then_some((x + spare.0 / 2.0, y + spare.1 / 2.0))
}

/// The size kept, no smaller than the `least` its screen has room for.
fn size(kept: &WindowBounds, least: (f64, f64)) -> (f64, f64) {
    let within = |n: f32, least: f64| if n.is_nan() { least } else { f64::from(n).clamp(least, MOST) };
    (within(kept.width, least.0), within(kept.height, least.1))
}

/// `window` with its corner at the pixel `at` of a screen of this `scale`. In pixels, which winit would count by the scale of the
/// screen the window is made on, and not of the one it goes to. A Mac's screens share one space, in points.
fn stands(window: WindowAttributes, at: (f64, f64), scale: f64) -> WindowAttributes {
    if cfg!(target_os = "macos") {
        window.with_position(LogicalPosition::new(at.0 / scale, at.1 / scale))
    } else {
        window.with_position(PhysicalPosition::new(at.0, at.1))
    }
}

/// `window` opened where the last one was left while that is on one of `screens`, or where the system puts it. The first time it
/// is as large as usual, in the middle of the system's `first` screen, and over all of one that has not the room
/// (`WindowPlace.opening`): a window that hangs off its screen has *Next* where nobody sees it.
pub fn placed(
    window: WindowAttributes,
    kept: Option<&WindowBounds>,
    (first, screens): (Option<Screen>, &[Screen]),
) -> WindowAttributes {
    let smallest = least_of_all(first.as_ref(), screens);
    let window = window.with_min_inner_size(LogicalSize::new(smallest.0, smallest.1));
    let opens = |(width, height): (f64, f64)| window.clone().with_inner_size(LogicalSize::new(width, height));
    let Some(kept) = kept else {
        let Some(screen) = first else { return opens(FIRST) };
        return match middle(&screen) {
            Some((x, y)) => opens(FIRST).with_position(LogicalPosition::new(x, y)),
            None => opens(least(Some(&screen))).with_maximized(true),
        };
    };
    let (width, height) = size(kept, smallest);
    let own = opens((width, height)).with_maximized(kept.maximised);
    match (reachable(kept, screens), first) {
        // Over all of its screen, and in the middle of it once it is made smaller.
        (Some(screen), _) if hangs(kept, screen, screens) => {
            let (least, room) = (least(Some(screen)), screen.room());
            let middle = |corner: i32, spare: f64| f64::from(corner) + (spare / 2.0 * screen.scale).round();
            let at = (middle(screen.at.0, room.0 - least.0), middle(screen.at.1, room.1 - BARS - least.1));
            stands(opens(least), at, screen.scale).with_maximized(true)
        }
        // In pixels of the screen it goes to, and a Mac's in the points it was kept in ([`stands`]).
        (Some(screen), _) if !cfg!(target_os = "macos") => {
            let pixels = |at: f32| (f64::from(at) * screen.scale).round();
            own.with_position(PhysicalPosition::new(pixels(kept.x), pixels(kept.y)))
        }
        (Some(_), _) => own.with_position(LogicalPosition::new(kept.x, kept.y)),
        // A system that names no screen is taken at its word.
        (None, _) if screens.is_empty() && kept.x.is_finite() && kept.y.is_finite() => {
            own.with_position(LogicalPosition::new(kept.x, kept.y))
        }
        // Where the system puts it, and no larger than that screen has room for (`WindowPlace.again`).
        (None, Some(first)) => {
            let room = first.room();
            opens((width.min(room.0), height.min(room.1 - BARS))).with_maximized(kept.maximised)
        }
        (None, None) => own,
    }
}

/// Where `window` stands now; none while it is minimised, or where the system does not say.
pub fn standing(window: &Window) -> Option<WindowBounds> {
    let size = window.inner_size();
    if window.is_minimized() == Some(true) || size.width == 0 || size.height == 0 {
        return None;
    }
    let scale = window.scale_factor();
    let at: LogicalPosition<f32> = window.outer_position().ok()?.to_logical(scale);
    let size: LogicalSize<f32> = size.to_logical(scale);
    Some(WindowBounds { x: at.x, y: at.y, width: size.width, height: size.height, maximised: window.is_maximized() })
}

/// Where the phone's preview of `view` stands on `screen`, the main window's: how much smaller than itself it is drawn, its size
/// and its corner. A system that names no screen gives it a laptop's.
pub fn beside(view: Viewport, screen: Option<&MonitorHandle>) -> (f32, LogicalSize<u32>, LogicalPosition<f32>) {
    let (at, room) = screen.map_or(((0.0, 0.0), (1_280.0, 720.0)), |screen| {
        let scale = screen.scale_factor();
        let (at, room) = (screen.position().to_logical::<f32>(scale), screen.size().to_logical::<f32>(scale));
        ((at.x, at.y), (room.width, room.height))
    });
    let (scale, size, at) = view.stands(at, room);
    (scale, LogicalSize::new(size.0, size.1), LogicalPosition::new(at.0, at.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::{Position, Size};

    fn kept(width: f32, height: f32) -> WindowBounds {
        WindowBounds { x: -300.0, y: 40.0, width, height, maximised: false }
    }

    #[test]
    fn a_window_opens_where_the_last_one_was_left_and_no_smaller_than_the_least() {
        assert_eq!(size(&kept(1600.0, 1000.0), LEAST), (1600.0, 1000.0));
        assert_eq!(size(&kept(200.0, 1000.0), LEAST), (1024.0, 1000.0));
        assert_eq!(size(&kept(f32::NAN, -5.0), LEAST), LEAST);
        assert_eq!(size(&kept(f32::INFINITY, 900.0), LEAST), (MOST, 900.0));
        let opened = placed(
            Window::default_attributes(),
            Some(&WindowBounds { maximised: true, ..kept(1100.0, 700.0) }),
            (None, &[]),
        );
        assert_eq!(
            opened.position,
            Some(Position::Logical(LogicalPosition::new(-300.0, 40.0))),
            "on the screen beside"
        );
        assert_eq!(opened.inner_size, Some(Size::Logical(LogicalSize::new(1100.0, 700.0))));
        assert!(opened.maximized);
        let first = placed(Window::default_attributes(), None, (None, &[]));
        assert!(first.position.is_none() && !first.maximized, "the system's own place");
        assert_eq!(first.min_inner_size, Some(Size::Logical(LogicalSize::new(1024.0, 680.0))));
        let nowhere = WindowBounds { x: f32::NAN, ..kept(1100.0, 700.0) };
        assert!(placed(Window::default_attributes(), Some(&nowhere), (None, &[])).position.is_none());
    }

    /// Kotlin's `WindowPlaceTest.theFirstWindowIsNoLargerThanItsScreen`, at each screen's own scale.
    #[test]
    fn the_first_window_is_no_larger_than_its_screen() {
        let on = |size: (u32, u32), scale: f64| {
            let opened = placed(Window::default_attributes(), None, (Some(Screen { at: (0, 0), size, scale }), &[]));
            let dp = |size: Option<Size>| match size {
                Some(Size::Logical(size)) => (size.width, size.height),
                other => panic!("{other:?}"),
            };
            let at = opened.position.map(|at| match at {
                Position::Logical(at) => (at.x, at.y),
                Position::Physical(_) => panic!("in dp"),
            });
            (dp(opened.inner_size), opened.maximized, at, dp(opened.min_inner_size))
        };
        assert_eq!(on((1920, 1080), 1.0), (FIRST, false, Some((240.0, 50.0)), LEAST));
        assert_eq!(on((1440, 980), 1.0), (FIRST, false, Some((0.0, 0.0)), LEAST));
        assert_eq!(on((3840, 2160), 2.0), (FIRST, false, Some((240.0, 50.0)), LEAST));
        for small in [(1440, 979), (1439, 1200), (1366, 768)] {
            assert_eq!(on(small, 1.0), (LEAST, true, None, LEAST), "{small:?}");
        }
        assert_eq!(on((1920, 1080), 1.5), ((1024.0, 640.0), true, None, (1024.0, 640.0)));
        assert_eq!(on((1920, 1080), 2.0), ((960.0, 460.0), true, None, (960.0, 460.0)));
        let beside = Screen { at: (-1920, 0), size: (1920, 1080), scale: 1.0 };
        assert_eq!(middle(&beside), Some((-1680.0, 50.0)));
    }

    /// Its second start hung off the screen again: it was opened no smaller than a larger screen's least.
    #[test]
    fn a_window_made_small_on_a_small_screen_opens_as_it_was_left() {
        let laptop = Screen { at: (0, 0), size: (1920, 1080), scale: 2.0 };
        let left = WindowBounds { x: 0.0, y: 0.0, ..kept(960.0, 460.0) };
        let opened = placed(Window::default_attributes(), Some(&left), (Some(laptop), &[laptop]));
        assert_eq!(opened.inner_size, Some(Size::Logical(LogicalSize::new(960.0, 460.0))));
        let laptop = Screen { scale: 1.5, ..laptop };
        let left = WindowBounds { height: 640.0, width: 1100.0, ..left };
        let opened = placed(Window::default_attributes(), Some(&left), (Some(laptop), &[laptop]));
        assert_eq!(opened.inner_size, Some(Size::Logical(LogicalSize::new(1100.0, 640.0))));
    }

    /// Kotlin's `WindowPlaceTest.oneLeftLargerThanItsScreenOpensOverAllOfIt`. It hung off its screen at every start.
    #[test]
    fn one_left_larger_than_its_screen_opens_over_all_of_it() {
        let laptop = Screen { at: (0, 0), size: (1366, 768), scale: 1.0 };
        let main = Screen { size: (1920, 1080), ..laptop };
        let left = Screen { at: (-1920, 0), size: (1920, 1080), scale: 1.5 };
        let at = |x: f32, y: f32, width: f32, height: f32| WindowBounds { x, y, width, height, maximised: false };
        let opens = |kept: &WindowBounds, screens: &[Screen]| {
            let opened = placed(Window::default_attributes(), Some(kept), (screens.first().copied(), screens));
            (opened.inner_size, opened.position, opened.maximized)
        };
        // A Mac's are points, by that screen's own scale: winit would count pixels by the main screen's.
        let over_at = |size: (f64, f64), at: (f64, f64), scale: f64| {
            let at = if cfg!(target_os = "macos") {
                Position::Logical(LogicalPosition::new(at.0 / scale, at.1 / scale))
            } else {
                Position::Physical(PhysicalPosition::new(at.0 as i32, at.1 as i32))
            };
            (Some(Size::Logical(LogicalSize::new(size.0, size.1))), Some(at), true)
        };
        let over = |size: (f64, f64), at: (f64, f64)| over_at(size, at, 1.0);
        for (x, y) in [(0.0, 0.0), (-37.0, -12.0), (26.0, 26.0), (600.0, 300.0)] {
            assert_eq!(opens(&at(x, y, 1440.0, 900.0), &[laptop]), over(LEAST, (171.0, 4.0)), "{x}, {y}");
        }
        let whole = WindowBounds { maximised: true, ..at(26.0, 26.0, 1440.0, 900.0) };
        assert_eq!(opens(&whole, &[laptop]), over(LEAST, (171.0, 4.0)), "and what it is made smaller to");
        let beside = opens(&at(-1200.0, 0.0, 1440.0, 900.0), &[left]);
        assert_eq!(beside, over_at((1024.0, 640.0), (-1728.0, 0.0), 1.5), "on the screen it is on");
        // As they were left: one that fits, wherever it stands; one half of the screen, its frame past the edge; and one over two.
        let second = Screen { at: (1920, 0), ..main };
        for (kept, screens) in [
            (at(700.0, 300.0, 1100.0, 685.0), &[laptop][..]),
            (at(-8.0, 0.0, 1040.0, 1088.0), &[main]),
            (at(100.0, 40.0, 3000.0, 900.0), &[main, second]),
        ] {
            let opened = opens(&kept, screens);
            let size = Size::Logical(LogicalSize::new(f64::from(kept.width), f64::from(kept.height)));
            assert_eq!((opened.0, opened.2), (Some(size), false), "{kept:?}");
        }
    }

    #[test]
    fn a_window_left_on_a_screen_that_is_gone_opens_where_the_system_puts_it() {
        let main = Screen { at: (0, 0), size: (1920, 1080), scale: 1.0 };
        let left = Screen { at: (-2560, 0), size: (2560, 1440), scale: 2.0 };
        let at = |x: f32, y: f32| WindowBounds { x, y, ..kept(1100.0, 700.0) };
        let opens = |kept: &WindowBounds, screens: &[Screen]| {
            placed(Window::default_attributes(), Some(kept), (None, screens)).position.is_some()
        };
        assert!(opens(&at(-1200.0, 40.0), &[main, left]) && !opens(&at(-1200.0, 40.0), &[main]));
        assert!(opens(&at(-1200.0, 40.0), &[]), "a system that names none");
        assert!(!opens(&at(f32::NAN, 40.0), &[main]) && !opens(&at(100.0, f32::NAN), &[main]), "no place at all");
        // Hanging off an edge is where some people keep it, while its bar can be taken hold of.
        assert!(opens(&at(1824.0, 40.0), &[main]) && !opens(&at(1825.0, 40.0), &[main]));
        assert!(opens(&at(-1004.0, 40.0), &[main]) && !opens(&at(-1005.0, 40.0), &[main]));
        assert!(opens(&at(100.0, -12.0), &[main]) && !opens(&at(100.0, -13.0), &[main]));
        assert!(opens(&at(100.0, 1068.0), &[main]) && !opens(&at(100.0, 1069.0), &[main]));
        // The same edges where a dp is two pixels: the screen is 1280 by 720 dp, and stands from -1280.
        assert!(opens(&at(-96.0, 40.0), &[left]) && !opens(&at(-95.0, 40.0), &[left]));
        assert!(opens(&at(-2284.0, 40.0), &[left]) && !opens(&at(-2285.0, 40.0), &[left]));
        assert!(opens(&at(-1200.0, -12.0), &[left]) && !opens(&at(-1200.0, -13.0), &[left]));
        assert!(opens(&at(-1200.0, 708.0), &[left]) && !opens(&at(-1200.0, 709.0), &[left]));
        // Its size is kept wherever it opens, where there is room for it.
        let gone = placed(Window::default_attributes(), Some(&at(9_000.0, 40.0)), (Some(main), &[main]));
        assert_eq!(gone.inner_size, Some(Size::Logical(LogicalSize::new(1100.0, 700.0))));
        let laptop = Screen { at: (0, 0), size: (1366, 768), scale: 1.0 };
        let large = WindowBounds { width: 2400.0, height: 1300.0, ..at(-2400.0, 40.0) };
        let gone = placed(Window::default_attributes(), Some(&large), (Some(laptop), &[laptop]));
        assert_eq!(gone.inner_size, Some(Size::Logical(LogicalSize::new(1366.0, 688.0))));
        assert_eq!(gone.min_inner_size, Some(Size::Logical(LogicalSize::new(1024.0, 680.0))));
    }

    /// It opened a third of the way back, on the first screen, and hung off that.
    #[test]
    fn a_window_left_on_a_screen_of_another_scale_opens_there() {
        let main = Screen { at: (0, 0), size: (1920, 1080), scale: 1.0 };
        let beside = Screen { at: (1920, 0), size: (2560, 1440), scale: 1.5 };
        // Its corner at the pixel (2400, 100), kept in the dp of its own screen.
        let left = WindowBounds { x: 1600.0, y: 100.0 / 1.5, width: 1100.0, height: 700.0, maximised: false };
        let screens = [main, beside];
        let opened = placed(Window::default_attributes(), Some(&left), (Some(main), &screens));
        let at = if cfg!(target_os = "macos") {
            Position::Logical(LogicalPosition::new(f64::from(left.x), f64::from(left.y)))
        } else {
            Position::Physical(PhysicalPosition::new(2400, 100))
        };
        assert_eq!(opened.position, Some(at));
        assert_eq!(opened.min_inner_size, Some(Size::Logical(LogicalSize::new(1024.0, 680.0))));
    }
}
