//! The slides' own window while a presentation is shown (`Main.kt`): an ordinary one a recorder can take, or one that covers the
//! other screen, while the app's is the presenter's. What it draws and what a press on it does are the page's
//! ([`neue_host::Host::beside`]).

use neue_host::Host;
use neue_pages::desk::{Button, Input};
use neue_pages::shell::{Beside, Pointer};
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{CursorIcon, Window, WindowId};

use crate::shown::Shown;

/// How much of a screen's height is left for its own bars and the window's title, in dp: winit says neither.
const BARS: f64 = 110.0;
/// The largest the slides' window opens: 1280 by 720, in sixteenths and ninths.
const MOST: f64 = 80.0;

/// The window, and what was last asked of it.
pub struct Slides {
    shown: Shown,
    of: Beside,
    pointer: Option<(f32, f32)>,
}

/// The slides' size in dp on a screen of `width` by `height`: whole sixteenths and ninths, so a recorder's sixteen by nine takes
/// no strip of anything else.
fn sized(width: f64, height: f64) -> LogicalSize<f64> {
    let scale = (width / 16.0).min((height - BARS) / 9.0).floor().clamp(1.0, MOST);
    LogicalSize::new(scale * 16.0, scale * 9.0)
}

/// The screen the app's window is not on, else the last.
fn other(event_loop: &ActiveEventLoop, main: &Window) -> Option<MonitorHandle> {
    let mine = main.current_monitor();
    let mut screens: Vec<_> = event_loop.available_monitors().collect();
    let at = screens.iter().position(|screen| Some(screen) != mine.as_ref());
    at.map(|at| screens.swap_remove(at)).or_else(|| screens.pop())
}

impl Slides {
    /// The window `of` asks for, beside `main`; none where the system gives none.
    pub fn open(event_loop: &ActiveEventLoop, main: &Window, of: Beside, app: &str) -> Option<Self> {
        let window = Window::default_attributes().with_title(format!("{app} \u{b7} {}", of.title));
        let window = if of.covers {
            let screen = other(event_loop, main)?;
            let at: PhysicalPosition<i32> = screen.position();
            let window = window.with_decorations(false).with_resizable(false).with_active(false);
            window.with_position(at).with_inner_size(screen.size())
        } else {
            let size = main.current_monitor().map(|screen| screen.size().to_logical::<f64>(screen.scale_factor()));
            let size = size.map_or(LogicalSize::new(1_280.0, 720.0), |size| sized(size.width, size.height));
            window.with_inner_size(size)
        };
        let shown = Shown::open(event_loop, window)?;
        let slides = Slides { shown, of, pointer: None };
        slides.wear();
        Some(slides)
    }

    /// Whether it is the window `id`.
    pub fn is(&self, id: WindowId) -> bool {
        self.shown.window.id() == id
    }

    /// Whether it is what is asked for now but for its pointer, which it then wears.
    pub fn follows(&mut self, asked: Beside) -> bool {
        if (self.of.title, self.of.covers) != (asked.title, asked.covers) {
            return false;
        }
        if self.of != asked {
            self.of = asked;
            self.wear();
        }
        true
    }

    fn wear(&self) {
        self.shown.window.set_cursor(CursorIcon::Default);
        self.shown.window.set_cursor_visible(self.of.pointer != Pointer::Hidden);
    }

    /// A frame asked for.
    pub fn ask(&self) {
        self.shown.window.request_redraw();
    }

    fn size(&self) -> (u32, u32) {
        let size = self.shown.window.inner_size();
        (size.width, size.height)
    }

    /// One of its own events but a key's.
    pub fn heard(&mut self, host: &mut Host, event: &WindowEvent) {
        let size = self.size();
        match event {
            WindowEvent::CloseRequested => host.dispatch_beside(None, size),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.ask(),
            WindowEvent::RedrawRequested => {
                let density = self.shown.window.scale_factor() as f32;
                self.shown.present(size, |canvas| host.paint_beside(canvas, size, density));
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as f32, position.y as f32);
                self.pointer = Some((x, y));
                host.dispatch_beside(Some(Input::Moved(x, y)), size);
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = None;
                host.dispatch_beside(Some(Input::Left), size);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => Button::Primary,
                    MouseButton::Right => Button::Secondary,
                    _ => return,
                };
                let Some((x, y)) = self.pointer else { return };
                let input = match state {
                    ElementState::Pressed => Input::Pressed(x, y, button, false),
                    ElementState::Released => Input::Released(x, y, button),
                };
                host.dispatch_beside(Some(input), size);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slides_window_is_sixteen_by_nine_and_fits_its_screen() {
        assert_eq!(sized(2_560.0, 1_440.0), LogicalSize::new(1_280.0, 720.0));
        assert_eq!(sized(1_280.0, 720.0), LogicalSize::new(1_072.0, 603.0));
        assert_eq!(sized(900.0, 1_600.0), LogicalSize::new(896.0, 504.0));
        assert_eq!(sized(100.0, 50.0), LogicalSize::new(16.0, 9.0), "never none");
    }
}
