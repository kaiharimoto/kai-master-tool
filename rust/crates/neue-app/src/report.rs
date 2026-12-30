//! The crash report's own window (`Main.kt`), shown in place of the app's when the last two runs each closed as they
//! started: nothing of the app is read or drawn until Continue is pressed. What it draws is
//! [`neue_host::crash_screen`]'s, which knows neither the kit nor the theme.

use neue_core::edition::NAME as TITLE;
use neue_host::crash_report;
use neue_host::crash_screen::{CrashScreen, SIZE, Verb};
use neue_host::system::System;
use neue_pages::updates;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::Window;

use crate::shown::Shown;
use crate::system::Desk;

/// How the report's window ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The person wants the app after all.
    Continue,
    /// Its window was closed: the app is not opened.
    Closed,
}

/// The report, and its window once the system has given one.
pub struct Report {
    screen: CrashScreen,
    shown: Option<Shown>,
    at: (f32, f32),
    modifiers: ModifiersState,
    version: String,
}

impl Report {
    /// Its window, once it is open.
    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// The report of `trace`, from the preview `version`: what is shown is what Copy and Report take, and no more.
    pub fn new(trace: &str, version: &str) -> Self {
        Report {
            screen: CrashScreen::new(TITLE, crash_report::named(trace)),
            shown: None,
            at: (-1.0, -1.0),
            modifiers: ModifiersState::empty(),
            version: version.to_string(),
        }
    }

    /// Its window opened. Whether there is one.
    pub fn open(&mut self, event_loop: &ActiveEventLoop) -> bool {
        if self.shown.is_none() {
            let size = LogicalSize::new(SIZE.0, SIZE.1);
            let window = Window::default_attributes().with_title(TITLE).with_inner_size(size);
            self.shown = Shown::open(event_loop, window);
        }
        self.shown.is_some()
    }

    fn draw(&mut self) {
        let Some(shown) = &mut self.shown else { return };
        let (size, density) = (shown.window.inner_size(), shown.window.scale_factor() as f32);
        let (width, height) = (size.width as f32, size.height as f32);
        let screen = &mut self.screen;
        shown.present((size.width, size.height), |canvas| screen.paint(canvas, (width, height), density));
    }

    /// One of its window's events; `desk` copies the trace and opens the browser. How it ended, when it did.
    pub fn heard(&mut self, event: &WindowEvent, desk: &mut Desk) -> Option<Ended> {
        let again = match event {
            WindowEvent::CloseRequested => return Some(Ended::Closed),
            WindowEvent::RedrawRequested => {
                self.draw();
                false
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => true,
            WindowEvent::CursorMoved { position, .. } => {
                self.at = (position.x as f32, position.y as f32);
                self.screen.moved(self.at.0, self.at.1)
            }
            WindowEvent::ModifiersChanged(held) => {
                self.modifiers = held.state();
                false
            }
            // What is picked out of the trace, by the system's own keys for it.
            WindowEvent::KeyboardInput { event, .. } => {
                let mac = cfg!(target_os = "macos");
                let copies = if mac { self.modifiers.super_key() } else { self.modifiers.control_key() };
                let copies = copies && event.state == ElementState::Pressed && !event.repeat;
                if copies
                    && event.physical_key == PhysicalKey::Code(KeyCode::KeyC)
                    && let Some(words) = self.screen.words()
                {
                    tell(desk.copy(&words));
                }
                false
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scale = self.shown.as_ref().map_or(1.0, |shown| shown.window.scale_factor() as f32);
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y,
                    MouseScrollDelta::PixelDelta(at) => -(at.y as f32) / (64.0 * scale),
                };
                self.screen.wheel(notches, scale)
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let (x, y) = self.at;
                let mut again = false;
                if *state == ElementState::Pressed {
                    again = self.screen.down(x, y);
                } else {
                    match self.screen.up(x, y) {
                        Some(Verb::Copy) => tell(desk.copy(&self.screen.trace)),
                        Some(Verb::Report) => {
                            tell(desk.browse(&updates::issue(&self.version, Some(&self.screen.trace), &folders())));
                        }
                        Some(Verb::Continue) => return Some(Ended::Continue),
                        None => {}
                    }
                }
                again
            }
            _ => false,
        };
        if again && let Some(shown) = &self.shown {
            shown.window.request_redraw();
        }
        None
    }
}

/// The folders whose names say who the person is, and what stands for each in what goes to a public page.
fn folders() -> Vec<(String, &'static str)> {
    let homes = ["HOME", "USERPROFILE"].into_iter().filter_map(|name| std::env::var(name).ok());
    let mut folders: Vec<(String, &'static str)> = homes.map(|home| (home, "<home>")).collect();
    folders.push((std::env::temp_dir().to_string_lossy().into_owned(), "<temp>"));
    folders
}

/// What could not be done, on the terminal: the report has nowhere else to say it.
fn tell(done: Result<(), String>) {
    if let Err(why) = done {
        eprintln!("{TITLE}: {why}");
    }
}

#[cfg(test)]
mod tests {
    /// What the window shows is all that Copy and Report can take: never the trace itself.
    #[test]
    fn the_window_shows_the_report_and_not_the_trace() {
        let shown = super::Report::new("Neue 1.0.0\n\npanic: a deck called Made-up Harbour", "1.0.0").screen.trace;
        assert!(shown.contains("(its words stay on this device)") && !shown.contains("Harbour"), "{shown}");
    }
}
