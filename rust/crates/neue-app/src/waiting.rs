//! The first start on the Kotlin app's data (`neue_store::start`), and its window where that takes longer than a moment
//! ([`neue_host::waiting`]): a copy of many files on a slow disk takes a minute, and nobody waits that long for nothing.
//!
//! The copy is made on a thread of its own. The window is the first of the event loop's two runs, the app's the second. Closed, it
//! stops the copy and the app does not open.
//!
//! The same window waits for a library that another program has ([`library`]).

use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::time::{Duration, Instant};

use neue_host::waiting::{self, HELD_SIZE, LOOKS, SHOWN_AFTER, SIZE};
use neue_kit::fonts::Fonts;
use neue_profile::DataRoot;
use neue_store::OpenError;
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
    let (own, named) = (root.clone(), version.to_string());
    let began = stands(
        "the first start",
        move |watch| start::begin_watched(&own, &named, watch),
        (|far| waiting::words(far, true), SIZE),
        event_loop,
    );
    if matches!(began, Err(Stops::Asked)) {
        // A quit as any other, or what keeps Neue running would begin the copy again.
        crashes::quit(root);
    }
    began
}

/// What `does` gives on a thread called `name`, and the window that says what it does where that takes longer than a moment.
///
/// # Errors
///
/// As `does`'s; [`Stops::Asked`] where the window was closed.
pub fn stands<T: Send + 'static>(
    name: &str,
    does: impl FnOnce(&Watch) -> Result<T, Stops> + Clone + Send + 'static,
    (says, size): (impl Fn(Far) -> [String; 3] + 'static, (f64, f64)),
    event_loop: &mut Option<EventLoop<AppEvent>>,
) -> Result<T, Stops> {
    let watch = Watch::default();
    let (tell, ended) = channel();
    let (own, told) = (does.clone(), watch.clone());
    let run = move || {
        let _ = tell.send(own(&told));
    };
    if std::thread::Builder::new().name(name.into()).spawn(run).is_err() {
        return does(&watch);
    }
    match ended.recv_timeout(SHOWN_AFTER) {
        Ok(came) => return came,
        Err(RecvTimeoutError::Disconnected) => return Err(died()),
        Err(RecvTimeoutError::Timeout) => {}
    }
    let mut page = Page::new(watch, ended, says, size);
    page.stands(event_loop);
    page.ends()
}

/// The library of `root`, which another program has as `why` says, waited for in a window until it lets go (LATER 35): on the day of
/// the switch the old app is often still ending, and a backup or a virus scanner reads the file for a moment. Nothing is written
/// meanwhile, and the folder is not held yet.
///
/// # Errors
///
/// None where the window was closed; else why it still does not open.
pub fn library(
    root: &DataRoot,
    why: OpenError,
    event_loop: &mut Option<EventLoop<AppEvent>>,
) -> Result<(), Option<OpenError>> {
    let watch = Watch::default();
    let (tell, ended) = channel();
    let (own, told) = (root.clone(), watch.clone());
    let asks = move || {
        if let Some(opens) = lets_go(&own, &told) {
            let _ = tell.send(opens);
        }
    };
    if std::thread::Builder::new().name("the library".into()).spawn(asks).is_err() {
        return Err(Some(why));
    }
    let mut page = Page::new(watch, ended, |_| waiting::held(), HELD_SIZE);
    page.stands(event_loop);
    if page.watch.stopping() {
        return Err(None);
    }
    // With no window to wait in, it is said as it was.
    page.came.map_or(Err(Some(why)), |opens| opens.map_err(Some))
}

/// How long after one asking the library is asked again (`Opening.AGAIN_MS`). Each asking waits for it too, inside SQLite.
const AGAIN: Duration = Duration::from_millis(250);

/// Whether the library opens, once no other program has it; none where the person stopped waiting.
fn lets_go(root: &DataRoot, watch: &Watch) -> Option<Result<(), OpenError>> {
    while !watch.stopping() {
        match start::opens(root) {
            Err(why) if start::busy(&why) => std::thread::sleep(AGAIN),
            opens => return Some(opens),
        }
    }
    None
}

/// The thread ended without a word.
fn died() -> Stops {
    Stops::Io("the first start ended without a word".to_string())
}

/// A window that says what is waited for, until it has come or the window is closed.
struct Page<T> {
    watch: Watch,
    ended: Receiver<T>,
    /// What came.
    came: Option<T>,
    /// Its words, by how far a copy is.
    says: Box<dyn Fn(Far) -> [String; 3]>,
    size: (f64, f64),
    fonts: Option<Fonts>,
    shown: Option<Shown>,
    /// How far the copy was as it was last drawn.
    drawn: Option<Far>,
    /// The system's screen reader, and whether one listens.
    reader: Option<accesskit_winit::Adapter>,
    listened: bool,
    proxy: Option<EventLoopProxy<AppEvent>>,
}

impl<T> Page<T> {
    fn new(watch: Watch, ended: Receiver<T>, says: impl Fn(Far) -> [String; 3] + 'static, size: (f64, f64)) -> Self {
        let (shown, drawn, reader, proxy) = (None, None, None, None);
        let says = Box::new(says);
        Page { watch, ended, came: None, says, size, fonts: None, shown, drawn, reader, listened: false, proxy }
    }

    /// The window put up until it ends, on the one loop a process has, which `event_loop` is left with.
    fn stands(&mut self, event_loop: &mut Option<EventLoop<AppEvent>>) {
        if event_loop.is_none() {
            *event_loop = crate::event_loop();
        }
        self.fonts = Fonts::for_a_person().ok();
        self.proxy = event_loop.as_ref().map(EventLoop::create_proxy);
        if let Some(event_loop) = event_loop
            && self.fonts.is_some()
            && let Err(why) = event_loop.run_app_on_demand(self)
        {
            eprintln!("{TITLE}: {why}");
        }
    }
    fn draw(&mut self) {
        let far = self.watch.far();
        let (Some(shown), Some(fonts)) = (&mut self.shown, &self.fonts) else { return };
        let (size, density) = (shown.window.inner_size(), shown.window.scale_factor() as f32);
        let words = (self.says)(far);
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
        reader.update_if_active(|| waiting::told(fonts, room, &(self.says)(far), TITLE));
    }

    /// What it does while nothing has come.
    fn waits(&self, event_loop: &ActiveEventLoop) {
        if let Some(shown) = &self.shown
            && self.drawn != Some(self.watch.far())
        {
            shown.window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + LOOKS));
    }
}

impl<T> Page<Result<T, Stops>> {
    /// What came of the start, waited for where the window went before it. A window that was closed opens no app, whatever was done by
    /// then: a copy that was whole is found again by the next start.
    fn ends(self) -> Result<T, Stops> {
        let began = self.came.unwrap_or_else(|| self.ended.recv().unwrap_or_else(|_| Err(died())));
        if self.watch.stopping() && began.is_ok() { Err(Stops::Asked) } else { began }
    }
}

impl<T> ApplicationHandler<AppEvent> for Page<T> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shown.is_none() {
            // The plain mark: whether Ai is off is written in what is being copied, and has not been read.
            let window = Window::default_attributes().with_title(TITLE).with_window_icon(icon::icon(false));
            let window = window.with_inner_size(LogicalSize::new(self.size.0, self.size.1));
            // Out of sight until the system's accessibility is told of it, as the app's own is.
            self.shown = Shown::open(event_loop, window.with_visible(false));
            if let (Some(shown), Some(proxy)) = (&self.shown, self.proxy.clone()) {
                self.reader = Some(accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &shown.window, proxy));
                shown.window.set_visible(true);
            }
            if self.shown.is_none() {
                // No window to be had: nothing would be on screen, nor anything to close. Who waits for it is told so.
                event_loop.exit();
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
            Ok(came) => self.came = Some(came),
            Err(TryRecvError::Disconnected) => {}
            Err(TryRecvError::Empty) => {
                self.waits(event_loop);
                return;
            }
        }
        event_loop.exit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(closed: bool, came: Option<Result<Began, Stops>>) -> Page<Result<Began, Stops>> {
        let (tell, ended) = channel();
        if let Some(came) = came {
            tell.send(came).expect("heard");
        }
        let watch = Watch::default();
        if closed {
            watch.stop();
        }
        Page::new(watch, ended, |far| waiting::words(far, true), SIZE)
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

    /// While another program has the library it is asked again and again, and opens once that lets go; the folder stays as it was.
    #[test]
    fn a_library_another_program_has_is_waited_for_and_nothing_written() {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = dir.path().join("data");
        let root = DataRoot::open_at(&folder).expect("a data folder");
        let library = neue_store::open(&root).expect("made");
        library.execute_batch("BEGIN EXCLUSIVE").expect("held");
        let stands = || {
            let all = std::fs::read_dir(&folder).expect("a folder").map(|one| one.expect("one"));
            let mut all: Vec<_> = all.map(|one| (one.file_name(), one.metadata().expect("its size").len())).collect();
            all.sort();
            all
        };
        let before = stands();
        let watch = Watch::default();
        let (tell, ended) = channel();
        let (own, told) = (root.clone(), watch.clone());
        std::thread::spawn(move || tell.send(lets_go(&own, &told).map(|opens| opens.is_ok())));
        assert!(ended.recv_timeout(Duration::from_secs(6)).is_err(), "it waits past the first asking");
        assert_eq!(stands(), before, "nothing is written while it waits");
        library.execute_batch("ROLLBACK").expect("let go");
        assert_eq!(ended.recv_timeout(Duration::from_secs(20)), Ok(Some(true)));
        // Closed, nobody asks any more, and it does not open.
        watch.stop();
        assert!(lets_go(&root, &watch).is_none());
    }

    #[test]
    fn a_folder_of_the_previews_own_is_begun_at_once() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut early = None;
        assert!(matches!(begin(&root, "1.0.0", &mut early), Ok(Began::AsEver)) && early.is_none());
    }
}
