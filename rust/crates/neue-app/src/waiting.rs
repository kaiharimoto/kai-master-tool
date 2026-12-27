//! The first start on the Kotlin app's data (`neue_store::start`), and its window where that takes longer than a moment
//! ([`neue_host::waiting`]): a copy of many files on a slow disk takes a minute, and nobody waits that long for nothing.
//!
//! The copy is made on a thread of its own. The window is the first of the event loop's two runs, the app's the second. Closed, it
//! stops the copy and the app does not open.

use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::time::Instant;

use neue_host::waiting::{self, LOOKS, SHOWN_AFTER, SIZE};
use neue_kit::fonts::Fonts;
use neue_profile::DataRoot;
use neue_store::adopt::Stops;
use neue_store::start::{self, Began};
use neue_store::watch::{Far, Watch};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
use winit::window::{Window, WindowId};

use crate::shown::Shown;
use crate::{AppEvent, TITLE, crashes, icon};

/// The start of `version` on `root`, which the caller holds. `event_loop` is left with the one the window ran on, since a process
/// makes one only.
///
/// # Errors
///
/// As [`start::begin`]'s; [`Stops::Asked`] where the window was closed, once nothing half made is left.
pub fn begin(root: &DataRoot, version: &str, event_loop: &mut Option<EventLoop<AppEvent>>) -> Result<Began, Stops> {
    if !root.taken() {
        return start::begin(root, version);
    }
    let watch = Watch::default();
    let (tell, ended) = channel();
    let (own, named, told) = (root.clone(), version.to_string(), watch.clone());
    let run = move || {
        let _ = tell.send(start::begin_watched(&own, &named, &told));
    };
    if std::thread::Builder::new().name("the first start".into()).spawn(run).is_err() {
        return start::begin(root, version);
    }
    match ended.recv_timeout(SHOWN_AFTER) {
        Ok(began) => return began,
        Err(RecvTimeoutError::Disconnected) => return Err(died()),
        Err(RecvTimeoutError::Timeout) => {}
    }
    let mut page = Page {
        watch,
        ended,
        began: None,
        fonts: Fonts::for_a_person().ok(),
        shown: None,
        drawn: None,
        reader: None,
        listened: false,
        proxy: None,
    };
    *event_loop = crate::event_loop();
    page.proxy = event_loop.as_ref().map(EventLoop::create_proxy);
    if let Some(event_loop) = event_loop
        && page.fonts.is_some()
        && let Err(why) = event_loop.run_app_on_demand(&mut page)
    {
        eprintln!("{TITLE}: {why}");
    }
    let began = page.ends();
    if matches!(began, Err(Stops::Asked)) {
        // A quit as any other, or what keeps Neue running would begin the copy again.
        crashes::quit(root);
    }
    began
}

/// The thread ended without a word.
fn died() -> Stops {
    Stops::Io("the first start ended without a word".to_string())
}

struct Page {
    watch: Watch,
    ended: Receiver<Result<Began, Stops>>,
    began: Option<Result<Began, Stops>>,
    fonts: Option<Fonts>,
    shown: Option<Shown>,
    /// How far the copy was as it was last drawn.
    drawn: Option<Far>,
    /// The system's screen reader, and whether one listens.
    reader: Option<accesskit_winit::Adapter>,
    listened: bool,
    proxy: Option<EventLoopProxy<AppEvent>>,
}

impl Page {
    /// What came of the start, waited for where the window went before it. A window that was closed opens no app, whatever was done by
    /// then: a copy that was whole is found again by the next start.
    fn ends(self) -> Result<Began, Stops> {
        let began = self.began.unwrap_or_else(|| self.ended.recv().unwrap_or_else(|_| Err(died())));
        if self.watch.stopping() && began.is_ok() { Err(Stops::Asked) } else { began }
    }

    fn draw(&mut self) {
        let far = self.watch.far();
        let (Some(shown), Some(fonts)) = (&mut self.shown, &self.fonts) else { return };
        let (size, density) = (shown.window.inner_size(), shown.window.scale_factor() as f32);
        let words = waiting::words(far, true);
        shown.present((size.width, size.height), |canvas| {
            let size = (size.width as i32, size.height as i32);
            waiting::paint(canvas, fonts, (size, density), (0, 0, 0, 0), &words);
        });
        self.drawn = Some(far);
        self.tells(far);
    }

    /// The page told to a screen reader that listens.
    fn tells(&mut self, far: Far) {
        let (Some(reader), Some(shown), Some(fonts), true) =
            (&mut self.reader, &self.shown, &self.fonts, self.listened)
        else {
            return;
        };
        let size = shown.window.inner_size();
        let room = ((size.width as i32, size.height as i32), shown.window.scale_factor() as f32);
        reader.update_if_active(|| waiting::told(fonts, room, &waiting::words(far, true), TITLE));
    }
}

impl ApplicationHandler<AppEvent> for Page {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shown.is_none() {
            // The plain mark: whether Ai is off is written in what is being copied, and has not been read.
            let window = Window::default_attributes().with_title(TITLE).with_window_icon(icon::icon(false));
            let window = window.with_inner_size(LogicalSize::new(SIZE.0, SIZE.1));
            // Out of sight until the system's accessibility is told of it, as the app's own is.
            self.shown = Shown::open(event_loop, window.with_visible(false));
            if let (Some(shown), Some(proxy)) = (&self.shown, self.proxy.clone()) {
                self.reader = Some(accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &shown.window, proxy));
                shown.window.set_visible(true);
            }
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Reader(accesskit_winit::WindowEvent::InitialTreeRequested) => {
                self.listened = true;
                self.tells(self.watch.far());
            }
            AppEvent::Reader(accesskit_winit::WindowEvent::AccessibilityDeactivated) => self.listened = false,
            _ => {}
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let (Some(reader), Some(shown)) = (&mut self.reader, &self.shown) {
            reader.process_event(&shown.window, &event);
        }
        match event {
            WindowEvent::CloseRequested => {
                self.watch.stop();
                // It goes at once; the half copy is removed behind it.
                (self.reader, self.shown) = (None, None);
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(shown) = &self.shown {
                    shown.window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        match self.ended.try_recv() {
            Ok(began) => self.began = Some(began),
            Err(TryRecvError::Disconnected) => self.began = Some(Err(died())),
            Err(TryRecvError::Empty) => {}
        }
        if self.began.is_some() {
            event_loop.exit();
            return;
        }
        if let Some(shown) = &self.shown
            && self.drawn != Some(self.watch.far())
        {
            shown.window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + LOOKS));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(closed: bool, came: Option<Result<Began, Stops>>) -> Page {
        let (tell, ended) = channel();
        if let Some(came) = came {
            tell.send(came).expect("heard");
        }
        let watch = Watch::default();
        if closed {
            watch.stop();
        }
        Page {
            watch,
            ended,
            began: None,
            fonts: None,
            shown: None,
            drawn: None,
            reader: None,
            listened: false,
            proxy: None,
        }
    }

    #[test]
    fn a_window_that_was_closed_opens_no_app() {
        assert!(matches!(page(false, Some(Ok(Began::AsEver))).ends(), Ok(Began::AsEver)));
        assert!(matches!(page(true, Some(Err(Stops::Asked))).ends(), Err(Stops::Asked)));
        assert!(
            matches!(page(true, Some(Ok(Began::AsEver))).ends(), Err(Stops::Asked)),
            "even if it was whole by then"
        );
        assert!(matches!(page(true, Some(Err(Stops::Open))).ends(), Err(Stops::Open)), "what went wrong is still said");
        assert!(matches!(page(false, None).ends(), Err(Stops::Io(_))));
    }

    #[test]
    fn a_folder_of_the_previews_own_is_begun_at_once() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut early = None;
        assert!(matches!(begin(&root, "1.0.0", &mut early), Ok(Began::AsEver)) && early.is_none());
    }
}
