//! Where the window opens and what is kept of where it was left (`Main.kt`'s `windowState`), in dp of its screen.

use std::time::Duration;

use neue_core::stored::generated::WindowBounds;
use neue_pages::phone_preview::Viewport;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowAttributes};

/// How large the window opens the first time, and the smallest it is made, in dp.
const FIRST: (f64, f64) = (1440.0, 900.0);
const LEAST: (f64, f64) = (1024.0, 680.0);
/// The largest it is opened, in dp: past any screen, and a size every system can be asked for.
const MOST: f64 = 16_384.0;

/// How long the window has stood still before where it stands is kept (`delay(600)`).
pub const SETTLES: Duration = Duration::from_millis(600);

/// The size to open at: the one kept, no smaller than the least.
fn size(kept: Option<&WindowBounds>) -> (f64, f64) {
    let Some(kept) = kept else { return FIRST };
    let within = |n: f32, least: f64| if n.is_nan() { least } else { f64::from(n).clamp(least, MOST) };
    (within(kept.width, LEAST.0), within(kept.height, LEAST.1))
}

/// `window` opened where the last one was left, or where the system puts it.
pub fn placed(window: WindowAttributes, kept: Option<&WindowBounds>) -> WindowAttributes {
    let (width, height) = size(kept);
    let window = window
        .with_min_inner_size(LogicalSize::new(LEAST.0, LEAST.1))
        .with_inner_size(LogicalSize::new(width, height))
        .with_maximized(kept.is_some_and(|kept| kept.maximised));
    match kept.filter(|kept| kept.x.is_finite() && kept.y.is_finite()) {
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
            placed(Window::default_attributes(), Some(&WindowBounds { maximised: true, ..kept(1100.0, 700.0) }));
        assert_eq!(
            opened.position,
            Some(Position::Logical(LogicalPosition::new(-300.0, 40.0))),
            "on the screen beside"
        );
        assert_eq!(opened.inner_size, Some(Size::Logical(LogicalSize::new(1100.0, 700.0))));
        assert!(opened.maximized);
        let first = placed(Window::default_attributes(), None);
        assert!(first.position.is_none() && !first.maximized, "the system's own place");
        assert_eq!(first.min_inner_size, Some(Size::Logical(LogicalSize::new(1024.0, 680.0))));
        let nowhere = WindowBounds { x: f32::NAN, ..kept(1100.0, 700.0) };
        assert!(placed(Window::default_attributes(), Some(&nowhere)).position.is_none());
    }
}
