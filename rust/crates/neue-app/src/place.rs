//! Where the window opens and what is kept of where it was left (`Main.kt`'s `windowState`), in dp of its screen.

use std::time::Duration;

use neue_core::stored::generated::WindowBounds;
use neue_pages::phone_preview::Viewport;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowAttributes};

/// How large the window opens the first time, and the smallest it is made, in dp.
const FIRST: (f64, f64) = (1440.0, 900.0);
const LEAST: (f64, f64) = (1024.0, 680.0);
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

/// The screens there are now.
pub fn screens(event_loop: &ActiveEventLoop) -> Vec<Screen> {
    let one = |screen: winit::monitor::MonitorHandle| {
        let (at, size) = (screen.position(), screen.size());
        Screen { at: (at.x, at.y), size: (size.width, size.height), scale: screen.scale_factor() }
    };
    event_loop.available_monitors().map(one).collect()
}

/// How much of a window's bar has to stand on a screen for it to be taken hold of, in dp: across and down.
const HOLD: (f64, f64) = (96.0, 24.0);

/// Whether a window left at `kept` can be taken hold of on one of `screens`. The one it was left on may have been taken away
/// since, and Kotlin's window then opens where nobody can reach it. Where the system names no screen it is taken at its word.
fn reachable(kept: &WindowBounds, screens: &[Screen]) -> bool {
    let within = |screen: &Screen| {
        let scale = screen.scale;
        let shared = |from: f64, long: f64, corner: i32, size: u32| {
            let (start, end) = (f64::from(corner), f64::from(corner) + f64::from(size));
            (from + long).min(end) - from.max(start)
        };
        let (x, y) = (f64::from(kept.x) * scale, f64::from(kept.y) * scale);
        shared(x, f64::from(kept.width) * scale, screen.at.0, screen.size.0) >= HOLD.0 * scale
            && shared(y, HOLD.1 * scale, screen.at.1, screen.size.1) >= HOLD.1 * scale / 2.0
    };
    screens.is_empty() || screens.iter().any(within)
}

/// The size to open at: the one kept, no smaller than the least.
fn size(kept: Option<&WindowBounds>) -> (f64, f64) {
    let Some(kept) = kept else { return FIRST };
    let within = |n: f32, least: f64| if n.is_nan() { least } else { f64::from(n).clamp(least, MOST) };
    (within(kept.width, LEAST.0), within(kept.height, LEAST.1))
}

/// `window` opened where the last one was left while that is on one of `screens`, or where the system puts it.
pub fn placed(window: WindowAttributes, kept: Option<&WindowBounds>, screens: &[Screen]) -> WindowAttributes {
    let (width, height) = size(kept);
    let window = window
        .with_min_inner_size(LogicalSize::new(LEAST.0, LEAST.1))
        .with_inner_size(LogicalSize::new(width, height))
        .with_maximized(kept.is_some_and(|kept| kept.maximised));
    match kept.filter(|kept| kept.x.is_finite() && kept.y.is_finite() && reachable(kept, screens)) {
        Some(kept) => window.with_position(LogicalPosition::new(kept.x, kept.y)),
        None => window,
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
        assert_eq!(size(None), FIRST);
        assert_eq!(size(Some(&kept(1600.0, 1000.0))), (1600.0, 1000.0));
        assert_eq!(size(Some(&kept(200.0, 1000.0))), (1024.0, 1000.0));
        assert_eq!(size(Some(&kept(f32::NAN, -5.0))), LEAST);
        assert_eq!(size(Some(&kept(f32::INFINITY, 900.0))), (MOST, 900.0));
        let opened =
            placed(Window::default_attributes(), Some(&WindowBounds { maximised: true, ..kept(1100.0, 700.0) }), &[]);
        assert_eq!(
            opened.position,
            Some(Position::Logical(LogicalPosition::new(-300.0, 40.0))),
            "on the screen beside"
        );
        assert_eq!(opened.inner_size, Some(Size::Logical(LogicalSize::new(1100.0, 700.0))));
        assert!(opened.maximized);
        let first = placed(Window::default_attributes(), None, &[]);
        assert!(first.position.is_none() && !first.maximized, "the system's own place");
        assert_eq!(first.min_inner_size, Some(Size::Logical(LogicalSize::new(1024.0, 680.0))));
        let nowhere = WindowBounds { x: f32::NAN, ..kept(1100.0, 700.0) };
        assert!(placed(Window::default_attributes(), Some(&nowhere), &[]).position.is_none());
    }

    #[test]
    fn a_window_left_on_a_screen_that_is_gone_opens_where_the_system_puts_it() {
        let main = Screen { at: (0, 0), size: (1920, 1080), scale: 1.0 };
        let left = Screen { at: (-2560, 0), size: (2560, 1440), scale: 2.0 };
        let at = |x: f32, y: f32| WindowBounds { x, y, ..kept(1100.0, 700.0) };
        let opens = |kept: &WindowBounds, screens: &[Screen]| {
            placed(Window::default_attributes(), Some(kept), screens).position.is_some()
        };
        assert!(opens(&at(-1200.0, 40.0), &[main, left]) && !opens(&at(-1200.0, 40.0), &[main]));
        assert!(opens(&at(-1200.0, 40.0), &[]), "a system that names none");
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
        // Its size is kept wherever it opens.
        let gone = placed(Window::default_attributes(), Some(&at(9_000.0, 40.0)), &[main]);
        assert_eq!(gone.inner_size, Some(Size::Logical(LogicalSize::new(1100.0, 700.0))));
    }
}
