//! A question before the app is there ([`neue_host::question`]), in its window.

use neue_host::question::{Key, Question, SIZE};
use neue_kit::fonts::Fonts;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as Pressed, NamedKey};
use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
use winit::window::{Window, WindowId};

use crate::shown::Shown;
use crate::{AppEvent, TITLE, icon};

/// Which of `answers` is given to `words` under `title`: the first where the window is closed, or where there is none to be had. `event_loop`
/// is left with the one the window ran on.
pub fn asks(
    title: &str,
    words: &str,
    answers: [&'static str; 2],
    event_loop: &mut Option<EventLoop<AppEvent>>,
) -> usize {
    if event_loop.is_none() {
        *event_loop = crate::event_loop();
    }
    let (Some(event_loop), Ok(fonts)) = (event_loop, Fonts::for_a_person()) else { return 0 };
    let question = Question::new(title, words, answers);
    let proxy = event_loop.create_proxy();
    let mut stands = Stands { question, fonts, shown: None, reader: None, proxy, at: (-1.0, -1.0), answer: 0 };
    if let Err(why) = event_loop.run_app_on_demand(&mut stands) {
        eprintln!("{TITLE}: {why}");
        return 0;
    }
    stands.answer
}

struct Stands {
    question: Question,
    fonts: Fonts,
    shown: Option<Shown>,
    reader: Option<accesskit_winit::Adapter>,
    proxy: EventLoopProxy<AppEvent>,
    /// Where the pointer is.
    at: (f32, f32),
    answer: usize,
}

impl Stands {
    fn draw(&mut self) {
        let Some(shown) = &mut self.shown else { return };
        let (size, density) = (shown.window.inner_size(), shown.window.scale_factor() as f32);
        let (question, fonts) = (&mut self.question, &self.fonts);
        shown.present((size.width, size.height), |canvas| {
            question.paint(canvas, fonts, ((size.width as i32, size.height as i32), density));
        });
        self.tells();
    }

    fn tells(&mut self) {
        if let (Some(reader), Some(told)) = (&mut self.reader, self.question.told(TITLE)) {
            reader.update_if_active(|| told);
        }
    }

    /// Drawn again, and over where there is an `answer`.
    fn goes_on(&mut self, answer: Option<usize>, event_loop: &ActiveEventLoop) {
        if let Some(answer) = answer {
            self.answer = answer;
            // It goes at once, whatever comes next.
            (self.reader, self.shown) = (None, None);
            event_loop.exit();
        } else if let Some(shown) = &self.shown {
            shown.window.request_redraw();
        }
    }
}

impl ApplicationHandler<AppEvent> for Stands {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        if self.shown.is_some() {
            return;
        }
        let window = Window::default_attributes().with_title(TITLE).with_window_icon(icon::icon(false));
        let window = window.with_inner_size(LogicalSize::new(SIZE.0, SIZE.1));
        self.shown = Shown::open(event_loop, window.with_visible(false));
        if let Some(shown) = &self.shown {
            let proxy = self.proxy.clone();
            self.reader = Some(accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &shown.window, proxy));
            shown.window.set_visible(true);
        } else {
            event_loop.exit();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Reader(accesskit_winit::WindowEvent::InitialTreeRequested) => self.tells(),
            AppEvent::Reader(accesskit_winit::WindowEvent::ActionRequested(request)) => {
                let answer = self.question.asked(&request);
                self.goes_on(answer, event_loop);
            }
            _ => {}
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let (Some(reader), Some(shown)) = (&mut self.reader, &self.shown) {
            reader.process_event(&shown.window, &event);
        }
        match event {
            WindowEvent::CloseRequested => self.goes_on(Some(0), event_loop),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.goes_on(None, event_loop),
            WindowEvent::CursorMoved { position, .. } => self.at = (position.x as f32, position.y as f32),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let (x, y) = self.at;
                let answer = if state == ElementState::Pressed {
                    self.question.down(x, y);
                    None
                } else {
                    self.question.up(x, y)
                };
                self.goes_on(answer, event_loop);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
                let key = match event.logical_key {
                    Pressed::Named(NamedKey::Enter | NamedKey::Space) => Key::Takes,
                    Pressed::Named(NamedKey::Escape) => Key::Leaves,
                    Pressed::Named(
                        NamedKey::Tab
                        | NamedKey::ArrowLeft
                        | NamedKey::ArrowRight
                        | NamedKey::ArrowUp
                        | NamedKey::ArrowDown,
                    ) => Key::Other,
                    _ => return,
                };
                let answer = self.question.key(key);
                self.goes_on(answer, event_loop);
            }
            _ => {}
        }
    }
}
