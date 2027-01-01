//! Neue (Rust preview) (`docs/rust/R3.md`): the app's window, showing the builder page at the window's size and scale,
//! from the preview's own pool and deck, or from a made-up scene with `--scene <folder>`. Everything that can be tested
//! without a screen lives in the kit, the pages and the host ([`neue_host`], which Android's activity hosts too), so this
//! file only opens the window, passes its pointer, wheel and keys to the builder's hands ([`neue_pages::desk`], the same
//! dispatch the tests play scripts through), draws a frame when something changed, and fetches the pictures of the
//! cards it draws. When the last two runs each closed as they started, the crash report's own window is shown first, and
//! nothing of the app is read until it is told to go on.

// Windows gives a program built for its console a black window of its own beside the app's.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod asks;
mod beside;
mod crashes;
mod ends;
mod folder;
mod icon;
mod keys;
mod last_resort;
mod launch;
mod left_tunnel;
mod load;
mod lounge;
mod memory;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Only a Mac draws the bar; what it says is tested everywhere.
mod menu;
mod operator;
mod pictures;
mod place;
mod pointer;
mod pool;
mod remote;
mod report;
mod second;
mod share;
mod shown;
#[cfg(test)]
mod soak;
mod study;
mod system;
mod times;
mod versions;
mod waiting;
mod ways;
mod zone;

use std::sync::Arc;
use std::time::Instant;

use neue_core::files::open_there::{NO_LOCK, no_file};
use neue_core::stored::generated::{NeuePreferences, NeueTheme};
use neue_devices::sound::{SystemMicrophones, SystemSpeaker};
use neue_devices::whisper::Whisper;
use neue_host::builder;
use neue_host::companion::Matches;
use neue_host::fullscreen::FullScreen;
use neue_host::guard::Guard;
use neue_host::health::Memory;
use neue_host::last;
use neue_host::share::EVERY;
use neue_host::share_opens::No;
use neue_host::{Host, Leaves};
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::tokens::{Look, tokens};
use neue_net::tunnel::Tunnel;
use neue_operator::desk::{CrewRuns, CrewWrites};
use neue_pages::cursor;
use neue_pages::desk::{Button, Holding, Input, Outcome, Wheel, WheelSystem};
use neue_pages::mapper::training;
use neue_pages::pages::duel::net::Network;
use neue_pages::phone_preview::Viewport;
use neue_pages::seminars::here::Here;
use neue_pages::shell::{Note, PageId, Pointer};
use neue_pages::{backups, effects, offline, start, updates};
use neue_profile::lock::Hold;
use neue_sound::aloud::Aloud;
use neue_sound::desk::DeskVoice;
use neue_sound::models::{Models, Unfetched};
use neue_store::OpenError;
use neue_store::adopt::Stops;
use neue_store::secrets::Secrets;
use neue_store::start::Began;
use neue_takes::capture::Desk;
use neue_takes::program::Program;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
use winit::window::{CursorIcon, Fullscreen, Theme, Window, WindowId};

/// Built with `--workspace` a release takes in what the tests ask of the data folder's rules, and would open nobody's data.
const _: () = assert!(
    !neue_profile::FOR_TESTS || cfg!(debug_assertions),
    "a release of the app is built by itself: cargo build --release -p neue-app"
);

use crate::beside::Slides;
use crate::report::{Ended, Report};
use crate::second::Taken;
use crate::shown::Shown;

/// The window's title: the preview's own name, never the Kotlin app's.
const TITLE: &str = neue_core::edition::NAME;
/// The version it was packaged as, which an update's script looks for in `alive.json`; the workspace's own where it was not
/// packaged.
const VERSION: &str = match option_env!("NEUE_VERSION") {
    Some(version) if !version.is_empty() => version,
    _ => env!("CARGO_PKG_VERSION"),
};

/// The word after the program's name where no person begins it: what keeps Neue running, on a folder on a share, where a start may have to ask.
const BY_ITSELF: &str = "--kept-running";

/// How long a start waits for another that is closing before it says that Neue is open. Kotlin waits twenty seconds and then
/// leaves without a word (BUGS B24); an update's script starts this only once the old app has ended.
const OTHER_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Whose scroll configuration Compose's desktop would use here, and the lines a notch AWT's wheel event says: X11's is
/// 3 (`sun.awt.X11.XWindow`, read from the JDK's class), Windows' the system's setting, whose default is 3 (not read
/// from the system here), and the Mac's 1.
const WHEEL: (WheelSystem, f32) = if cfg!(target_os = "windows") {
    (WheelSystem::Windows, 3.0)
} else if cfg!(target_os = "macos") {
    (WheelSystem::Mac, 1.0)
} else {
    (WheelSystem::Linux, 3.0)
};

/// How often the screens are counted while Present is on show (`Main.kt`'s five seconds), when something wakes the window.
const SCREENS: std::time::Duration = std::time::Duration::from_secs(5);

/// What the window hears from its other threads.
enum AppEvent {
    /// The card pool's.
    Pool(pool::PoolEvent),
    /// The pictures'.
    Picture(pictures::PictureEvent),
    /// How a file dialog ended.
    Answered(neue_host::system::Answer),
    /// An action chosen from the Mac's menu bar.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Only a Mac has the bar.
    Chosen(neue_core::input::desk_shortcuts::DeskAction),
    /// A minute went by, and this is the memory now.
    Minute(Memory),
    /// The system asked the app to stop.
    #[cfg_attr(not(unix), allow(dead_code))] // Windows asks no program without a console.
    Stopped,
    /// A page's own thread's: the page reads what it has on the tick that follows (`Host::tick`).
    Woken,
    /// A second start of the app, which asks for this one's window.
    Second(second::Asks),
    /// The system's screen reader's: it began to listen, asked for something, or left.
    Reader(accesskit_winit::WindowEvent),
}

impl From<accesskit_winit::Event> for AppEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        // The crash report has no reader's tree of its own, so there is one window to say them of.
        AppEvent::Reader(event.window_event)
    }
}

struct App {
    fonts: Fonts,
    shown: Option<Shown>,
    /// A presentation's slides in a window of their own, while it has one.
    slides: Option<Slides>,
    /// When the screens were last counted.
    counted: Option<Instant>,
    /// The system's screen reader, once the window stands: it costs nothing until one listens.
    reader: Option<accesskit_winit::Adapter>,
    /// Where a reader's asks are sent from the thread they come on.
    proxy: EventLoopProxy<AppEvent>,
    /// The pointer over the window, and the look and the scale the triangle was last drawn in, and whether it was Chessy's paw,
    /// pressed or not.
    worn: Option<(Pointer, Look, bool, f32, Option<bool>)>,
    /// Whether the window wears Ai's mark; none until it is open.
    marked: Option<bool>,
    /// What light the Mac's title bar was last given.
    titled: Option<Theme>,
    /// How long each press takes to be answered, where that is measured.
    times: Option<times::Times>,
    /// Which field the system's input method was last let into, and where the caret stood; none while it is kept out.
    writes: Option<(Option<String>, [i32; 4])>,
    /// Where the builder's cards come from.
    source: builder::Source,
    /// The builder, hosted.
    host: Host,
    /// The modifiers held now.
    modifiers: ModifiersState,
    /// Whether every input is said on the terminal.
    trace: bool,
    /// What the window was told of immersive mode.
    full: FullScreen,
    /// Whether the system says nothing of the window is seen: covered whole, or the screen locked or asleep.
    covered: bool,
    /// Claude at the person's desk; none for a scene.
    operator: Option<operator::Operator>,
    /// The memory guard; none for a scene.
    guard: Option<Guard>,
    /// Whether the app is to end now and start again.
    again: bool,
    /// How Claude at the desk told it to go: no quit of the person's.
    goes: Option<Leaves>,
    /// When where the window stands is next kept, once it has stood still a moment.
    stands_at: Option<Instant>,
    /// How much smaller than itself the window draws its page: a phone's preview on a small screen.
    scale: f32,
    /// The phone's preview while it is open, or the main window while the preview is the one heard.
    beside: Option<Beside>,
}

/// The other window: what of [`App`] is one window's own.
struct Beside {
    shown: Option<Shown>,
    worn: Option<(Pointer, Look, bool, f32, Option<bool>)>,
    writes: Option<(Option<String>, [i32; 4])>,
    modifiers: ModifiersState,
    full: FullScreen,
    covered: bool,
    stands_at: Option<Instant>,
    scale: f32,
    /// What the preview was last made for.
    view: Viewport,
}

/// How large `shown`'s window is, in pixels.
fn size_of(shown: &Shown) -> (u32, u32) {
    let size = shown.window.inner_size();
    (size.width, size.height)
}

impl App {
    /// The host told the window's size and scale now, as the page is laid out against them.
    fn measure(&mut self) -> bool {
        let Some(shown) = &self.shown else { return false };
        let size = shown.window.inner_size();
        self.host.set_window(size.width, size.height, shown.window.scale_factor() as f32 * self.scale);
        true
    }

    /// A frame asked for when something drawn changed; not while the window is to have another size at any moment.
    fn ask_frame(&mut self) {
        if let Some(shown) = &self.shown
            && !self.full.waits(size_of(shown), Instant::now())
            && self.host.take_redraw()
        {
            if let Some(times) = &mut self.times {
                times.asks();
            }
            shown.window.request_redraw();
        }
    }

    /// Nobody can see the window while it is minimised, covered whole or its screen is locked or asleep, as far as the system
    /// says so (a Mac says all of it; Windows and Linux only that it is minimised, and there a lock takes the focus): it draws
    /// nothing then, whatever asks (`MinimisedStop.kt`, `SessionRest.kt`).
    fn follow_hidden(&mut self) {
        let Some(shown) = &mut self.shown else { return };
        let (size, down) = (size_of(shown), shown.window.is_minimized() == Some(true));
        let hidden = self.covered || down || size.0 == 0 || size.1 == 0;
        if hidden {
            shown.loses();
        }
        self.host.set_hidden(hidden);
        self.ask_frame();
    }

    /// The window made to fill the screen, or put back as it was, when the app says otherwise than it was last told; and
    /// immersive mode left when something else took the window out of it.
    fn follow_full_screen(&mut self) {
        let Some(shown) = &self.shown else { return };
        let (size, now) = (size_of(shown), Instant::now());
        // On Windows nothing but the app itself changes it (`Main.kt`, `!borderless`).
        if !cfg!(target_os = "windows") {
            let screen = shown.window.current_monitor().map(|screen| (screen.size().width, screen.size().height));
            if self.full.left(shown.window.fullscreen().is_some(), screen == Some(size)) {
                self.host.left_full_screen();
            }
        }
        if let Some(full) = self.full.follow(self.host.app.immersive(), size, now) {
            shown.window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
        }
    }

    /// The window moved, or has another size: where it stands is kept once it has stood still a moment. Never a scene's, and
    /// never while it fills the screen, which is a mode, not a place to open at.
    fn moved(&mut self) {
        // The preview stands where it is put each time.
        let kept = matches!(self.source, builder::Source::Own) && !self.host.app.previewing();
        self.stands_at = kept.then(|| Instant::now() + place::SETTLES);
    }

    fn keep_place(&mut self) {
        if self.stands_at.is_none_or(|at| Instant::now() < at) {
            return;
        }
        self.stands_at = None;
        if !self.full.told()
            && let Some(bounds) = self.shown.as_ref().and_then(|shown| place::standing(&shown.window))
        {
            self.host.stands(bounds);
        }
    }

    /// One frame: the page as laid out, drawn on the CPU, then handed over.
    fn draw(&mut self) {
        if let Some(shown) = &self.shown
            && self.full.waits(size_of(shown), Instant::now())
        {
            // The last frame stays up; the next is drawn at the size the window is to have.
            return;
        }
        let began = Instant::now();
        if !self.measure() || self.host.lay_out().is_none() {
            return;
        }
        let laid_out = Instant::now();
        let (Some(shown), Some(laid)) = (&mut self.shown, self.host.laid()) else { return };
        let size = laid.size;
        let host = &mut self.host;
        // Laid out, and at this size. What is painted whole begins with a ground over all of it.
        let changed = host.changed();
        shown.present_changed(size, changed, |canvas, boxes| host.paint_changed(canvas, boxes));
        crashes::drew();
        if let Some(times) = &mut self.times {
            times.drawn(began, laid_out, self.host.shell.on().title());
        }
    }

    /// A file is held over the window, or no longer is.
    fn dropping(&mut self, dropping: bool) {
        if std::mem::replace(&mut self.host.app.dropping, dropping) != dropping {
            self.host.invalidate();
        }
    }

    /// A file dropped on the window: a deck, or a picture for a card. One too large to be either is not read.
    fn dropped(&mut self, path: &std::path::Path) {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        match system::read(path, neue_host::system::Opens::Deck.most()) {
            Ok(bytes) => self.host.app.given(&name, &bytes),
            Err(why) => {
                self.host.app.dropping = false;
                self.host.app.note(format!("{name} could not be read: {why}"));
            }
        }
        self.host.invalidate();
        self.host.edited(Outcome { edited: self.host.app.builder.dirty, ..Outcome::default() });
    }

    /// One input to the builder's hands, against the page as it is drawn; then a frame asked for if it changed.
    fn dispatch(&mut self, input: Input<'_>) -> Outcome {
        if !self.measure() {
            return Outcome::default();
        }
        let typing_a_key = self.host.shell.hides(&mut self.host.app);
        let outcome = self.host.dispatch(input);
        // `NEUE_PREVIEW_TRACE=1`: every input but a move, and what it did, said on the terminal; never what goes into the
        // field a key or a password is typed in, asked before it is sent and after it, since Tab and Enter leave the field.
        if self.trace
            && !typing_a_key
            && !self.host.shell.hides(&mut self.host.app)
            && !matches!(input, Input::Moved(..) | Input::Tick)
        {
            eprintln!("{TITLE}: {input:?} -> {outcome:?}");
        }
        self.ask_frame();
        outcome
    }

    /// The triangle, at the window's scale, as the system's own pointer over the window (`CursorImages`): the page
    /// draws only its caption, so a pointer crossing a still page asks for no frame. Where the system cannot take one,
    /// its own arrow stays.
    fn wear_triangle(&mut self, event_loop: &ActiveEventLoop) {
        let Some(shown) = &self.shown else { return };
        let (look, high) = self.host.app.look();
        let scale = shown.window.scale_factor() as f32 * self.scale * self.host.app.settings().scale;
        let paw = self.host.shell.paw(&self.host.app);
        let worn = (self.host.pointer(), look, high, scale, paw);
        if self.worn.replace(worn) == Some(worn) {
            return;
        }
        shown.window.set_cursor_visible(worn.0 != Pointer::Hidden);
        if worn.0 != Pointer::Triangle {
            shown.window.set_cursor(CursorIcon::Default);
            return;
        }
        let kit = Kit::new(self.fonts.clone(), *tokens().colors(look, high), scale);
        let image = match paw {
            Some(pressed) => cursor::paw_image(&kit, pressed),
            None => cursor::triangle_image(&kit),
        };
        if let Some(image) = image {
            pointer::wear(&shown.window, event_loop, image);
        }
    }

    /// The window's picture, and with it the taskbar's: Ai's mark, or the plain one while Ai is off.
    fn wear_mark(&mut self) {
        let Some(shown) = &self.shown else { return };
        let ai = self.host.app.settings().ai.enabled;
        if self.marked.replace(ai) != Some(ai) {
            shown.window.set_window_icon(icon::icon(ai));
        }
    }

    /// What of the app the Mac's menu bar is drawn from now.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Only the Mac has a bar.
    fn bar_shows(&self) -> menu::Shows {
        let app = &self.host.app;
        menu::Shows::of(app.settings(), app.assistant())
    }

    /// The Mac's title bar dark with the dark looks and light with the others (`MacTitleBar`). The other systems draw theirs as they did.
    fn wear_light(&mut self) {
        let Some(shown) = self.shown.as_ref().filter(|_| cfg!(target_os = "macos")) else { return };
        let theme = titled(self.host.app.settings());
        if self.titled.replace(theme) != Some(theme) {
            shown.window.set_theme(Some(theme));
        }
    }

    /// The slides' window opened, changed or closed as the page on show asks, and drawn when something on it changed.
    fn follow_slides(&mut self, event_loop: &ActiveEventLoop) {
        let Some(shown) = &self.shown else { return };
        if self.host.shell.page() == PageId::Present && self.counted.is_none_or(|at| at.elapsed() >= SCREENS) {
            self.counted = Some(Instant::now());
            let screens = event_loop.available_monitors().count().max(1);
            if std::mem::replace(&mut self.host.app.screens, screens) != screens {
                self.host.invalidate();
            }
        }
        let changed = self.host.take_beside_redraw();
        let Some(asked) = self.host.beside() else {
            self.slides = None;
            return;
        };
        if self.slides.as_mut().is_some_and(|slides| slides.follows(asked)) {
            if let Some(slides) = self.slides.as_ref().filter(|_| changed) {
                slides.ask();
            }
            return;
        }
        self.slides = Slides::open(event_loop, &shown.window, asked, TITLE);
        if self.slides.is_none() {
            // The system gives no window: as if it had been closed.
            self.host.dispatch_beside(None, size_of(shown));
        }
    }

    /// How far a wheel was turned, in notches, down the page for a positive turn.
    fn notches(&self, delta: MouseScrollDelta) -> f32 {
        match delta {
            // winit's lines are up the page for a positive turn, AWT's down: the sign turned, and a turn across (the Mac's Shift
            // and wheel, a tilted wheel) taken as Compose takes it (`scrollDelta.y` else `.x`).
            MouseScrollDelta::LineDelta(x, y) => -(if y == 0.0 { x } else { y }),
            // A touchpad's pixels, as notches of the Mac's 10 dp, so the Mac scrolls the pixels it was given.
            MouseScrollDelta::PixelDelta(at) => {
                let scale = self.shown.as_ref().map_or(1.0, |shown| shown.window.scale_factor());
                (-(if at.y == 0.0 { at.x } else { at.y }) / (10.0 * scale)) as f32
            }
        }
    }

    /// The pointer's place now, for a button that went down or up.
    fn pointer(&self) -> Option<(f32, f32)> {
        self.host.shell.pointer()
    }
}

impl App {
    /// `does` done to the phone's preview, while it is open: its window in this one's place, in the host too.
    fn in_preview(&mut self, does: impl FnOnce(&mut Self)) {
        if self.beside.is_some() && self.swap_windows() {
            does(self);
            self.swap_windows();
        }
    }

    fn swap_windows(&mut self) -> bool {
        let Some(beside) = &mut self.beside else { return false };
        std::mem::swap(&mut self.shown, &mut beside.shown);
        std::mem::swap(&mut self.worn, &mut beside.worn);
        std::mem::swap(&mut self.modifiers, &mut beside.modifiers);
        std::mem::swap(&mut self.full, &mut beside.full);
        std::mem::swap(&mut self.covered, &mut beside.covered);
        std::mem::swap(&mut self.stands_at, &mut beside.stands_at);
        std::mem::swap(&mut self.scale, &mut beside.scale);
        std::mem::swap(&mut self.writes, &mut beside.writes);
        self.host.swap_windows()
    }

    /// Whether the window called `id` is the phone's preview.
    fn is_preview(&self, id: WindowId) -> bool {
        self.beside.as_ref().and_then(|beside| beside.shown.as_ref()).is_some_and(|shown| shown.window.id() == id)
    }

    /// The phone's preview opened, turned or closed as the app says (`PhonePreview`): a window of its own at the right of the
    /// main one's screen, of one size, drawn smaller where the screen has no room for it.
    fn follow_preview(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = self.host.follow_preview() else {
            self.beside = None;
            return;
        };
        if self.beside.as_ref().is_some_and(|beside| beside.view == view) {
            return;
        }
        let Some(main) = &self.shown else { return };
        let screen = main.window.current_monitor().or_else(|| main.window.primary_monitor());
        let (scale, size, at) = place::beside(view, screen.as_ref());
        let title = view.title(TITLE);
        if let Some(beside) = &mut self.beside {
            (beside.view, beside.scale, beside.worn) = (view, scale, None);
            if let Some(shown) = &beside.shown {
                shown.window.set_title(&title);
                let _ = shown.window.request_inner_size(size);
                shown.window.set_outer_position(at);
                shown.window.request_redraw();
            }
            return;
        }
        let window = Window::default_attributes().with_title(title).with_resizable(false);
        let window = window.with_inner_size(size).with_position(at);
        let Some(shown) = Shown::open(event_loop, window) else {
            // No window to be had: the app is told, and nothing is held for one.
            self.host.app.preview = None;
            self.host.follow_preview();
            self.host.app.note("The phone preview could not open a window");
            return;
        };
        self.beside = Some(Beside {
            shown: Some(shown),
            worn: None,
            writes: None,
            modifiers: ModifiersState::empty(),
            full: FullScreen::default(),
            covered: false,
            stands_at: None,
            scale,
            view,
        });
    }

    /// The window opened, where the last one was left.
    fn open(&mut self, event_loop: &ActiveEventLoop) {
        if self.shown.is_some() {
            return;
        }
        let window = Window::default_attributes().with_title(TITLE);
        let (first, screens) = place::screens(event_loop);
        let window = place::placed(window, self.host.app.settings().window.as_ref(), (first, &screens));
        // Out of sight until the system's accessibility is told of it, which has to come before it is first seen.
        self.shown = Shown::open(event_loop, window.with_visible(false));
        let Some(shown) = &self.shown else {
            event_loop.exit();
            return;
        };
        let proxy = self.proxy.clone();
        self.reader = Some(accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &shown.window, proxy));
        self.wear_mark();
        self.wear_light();
        let Some(shown) = &self.shown else { return };
        shown.window.set_visible(true);
        last_resort::puts_away(&shown.window);
        if let Some(rate) = shown.window.current_monitor().and_then(|screen| screen.refresh_rate_millihertz()) {
            self.host.set_frames(f64::from(rate) / 1_000.0);
        }
        self.wear_triangle(event_loop);
    }

    /// A button of the mouse gone down or come up.
    fn pressed(&mut self, state: ElementState, button: MouseButton) {
        let button = match button {
            MouseButton::Left => Button::Primary,
            MouseButton::Right => Button::Secondary,
            MouseButton::Middle => Button::Middle,
            _ => return,
        };
        let Some((x, y)) = self.pointer() else {
            // Let go of outside the window, with no move after it left: what the button held is put back.
            if state == ElementState::Released {
                self.dispatch(Input::Lost);
            }
            return;
        };
        let shift = self.modifiers.shift_key();
        self.dispatch(match state {
            ElementState::Pressed => Input::Pressed(x, y, button, shift),
            ElementState::Released => Input::Released(x, y, button),
        });
    }

    /// The deck and the settings kept before all else as the app closes. Where the drive takes its time the window says so, and stands.
    fn keeps_first(&mut self) {
        if self.host.keeps_slowly(last::SOON) {
            self.draw();
            // The loop is over, and on X11 a frame is handed on by the next thing asked of the window: its title says the same.
            if let Some(shown) = &self.shown {
                shown.window.set_title(&format!("{TITLE}: {}", last::SLOW));
            }
        }
        self.host.keeps_first();
    }

    /// The app is closing, by its window, the menu's Quit or the system. As Kotlin's desktop closes (`Main.kt:428-434`,
    /// `NeueEffects.kt:178-186`): it writes its settings, the Prep page, the duel, the slides and the seminar. The deck too,
    /// while Auto save owes it: Kotlin's desktop loses a change made within its second and a half of the close, and only the
    /// APK saves a changed deck as it leaves the screen (`MainActivity.kt:472`).
    ///
    /// The trainer is told last: it is given the time to keep its checkpoint, and none of the person's Python is left behind.
    ///
    /// The deck and the settings are kept before all of it ([`Host::keeps_first`]), and what each step waits for is named, for the
    /// last line of the log.
    fn closing(&mut self) {
        let last = self.host.last.clone();
        last.at("the Lounge");
        neue_pages::lounge::center::shut(&mut self.host.app);
        last.at("a study");
        // A study stops where it is and goes on from there; its browser goes with the app.
        neue_pages::study::shut(&mut self.host.app);
        neue_net::browser::close_all();
        last.at("the lab");
        neue_pages::lab::shut(&mut self.host.app);
        last.at("a seminar");
        if neue_pages::seminars::owes(&self.host.app) {
            last.owes(last::SEMINAR);
        }
        let kept = neue_pages::seminars::shut(&mut self.host.app);
        last.done(last::SEMINAR, !kept);
        // Before what is half written to Ai is kept: what waited behind its answer is put back with it.
        neue_pages::ai::hands::shut(&mut self.host.app);
        self.host.closing();
        last.at("the sound");
        neue_pages::sound::closing(&mut self.host.app);
        last.at("the operator");
        if let Some(operator) = &self.operator {
            operator.close();
        }
        last.at("the trainer");
        training::close(&self.host.app);
    }

    /// One of the windows' events: the slides' own hears its pointer, and its keys are this one's.
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(times) = &mut self.times {
            times.begins(&event, self.host.shell.on().title());
        }
        self.hears(event_loop, id, event);
        if let Some(times) = &mut self.times {
            times.done();
        }
    }

    fn hears(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let keys = matches!(event, WindowEvent::KeyboardInput { .. } | WindowEvent::ModifiersChanged(_));
        if self.shown.as_ref().is_some_and(|shown| shown.window.id() != id) && !keys {
            if let Some(slides) = self.slides.as_mut().filter(|slides| slides.is(id)) {
                slides.heard(&mut self.host, &event);
                self.ask_frame();
            }
            return;
        }
        if let (Some(reader), Some(shown)) = (&mut self.reader, &self.shown) {
            reader.process_event(&shown.window, &event);
        }
        match event {
            WindowEvent::CloseRequested if self.host.app.previewing() => self.host.app.preview = None,
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Moved(_) => self.moved(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.shown.as_mut().into_iter().for_each(Shown::loses);
                self.moved();
                self.host.invalidate();
                self.ask_frame();
            }
            WindowEvent::Focused(focused) => {
                // A button let go of over another window is never told to this one.
                if !focused {
                    self.host.composes("");
                    self.dispatch(Input::Lost);
                }
                self.host.set_focused(focused);
            }
            WindowEvent::Occluded(hidden) => {
                self.covered = hidden;
                self.follow_hidden();
            }
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::ModifiersChanged(modifiers) => {
                let m = modifiers.state();
                self.modifiers = m;
                let ctrl = m.control_key() || m.super_key();
                self.dispatch(Input::Holding(Holding { ctrl, shift: m.shift_key(), alt: m.alt_key() }));
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.dispatch(Input::Moved(position.x as f32, position.y as f32));
            }
            // Files alone: a picture dragged in from a web browser as its address (Kotlin's `droppedLink`) never comes here.
            // winit 0.30 takes a drop only as file paths: `CF_HDROP` on Windows, `NSFilenamesPboardType` on the Mac, and
            // `file://` addresses under X11. Such a picture is copied and pasted, or saved and dropped, until it hands links on.
            WindowEvent::HoveredFile(_) => self.dropping(true),
            WindowEvent::HoveredFileCancelled => self.dropping(false),
            WindowEvent::DroppedFile(path) => self.dropped(&path),
            WindowEvent::CursorLeft { .. } => {
                self.dispatch(Input::Left);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = self.notches(delta);
                let (system, lines) = WHEEL;
                let shift = self.modifiers.shift_key();
                self.dispatch(Input::Wheel(Wheel { notches, shift, system, lines }));
            }
            WindowEvent::MouseInput { state, button, .. } => self.pressed(state, button),
            // What lasts as long as its key is held ends here.
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Released => {
                if let Some(name) = keys::name(event.physical_key) {
                    self.dispatch(Input::LetGo(Some(name)));
                }
            }
            // A key that goes into words being made is the input method's: no shortcut, and no letter.
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && self.host.is_making() => {}
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => {
                if self.trace && !self.host.shell.hides(&mut self.host.app) {
                    eprintln!("{TITLE}: key {:?} text {:?}", event.physical_key, event.text);
                }
                let m = self.modifiers;
                // Control and Command (or the Windows key, or Super) are one modifier on every system, as Kotlin's
                // `DeskKeys.chord` reads a key (`ctrl = event.isCtrlPressed || event.isMetaPressed`, `DeskKeys.kt:96`):
                // only the shortcuts' labels and the Mac's menu bar say Command.
                let ctrl = m.control_key() || m.super_key();
                let (shift, alt) = (m.shift_key(), m.alt_key());
                let pressed = |name| {
                    if event.repeat { Input::Again(name, ctrl, shift, alt) } else { Input::Key(name, ctrl, shift, alt) }
                };
                let handled = keys::name(event.physical_key).is_some_and(|name| self.dispatch(pressed(name)).handled);
                if !handled
                    && !ctrl
                    && let Some(text) = &event.text
                {
                    self.dispatch(Input::Typed(text));
                }
            }
            WindowEvent::Ime(Ime::Preedit(words, _)) => self.made(|host| host.composes(&words)),
            WindowEvent::Ime(Ime::Commit(words)) => self.made(|host| host.composed(&words)),
            WindowEvent::Ime(Ime::Disabled) => self.made(|host| host.composes("")),
            _ => {}
        }
    }

    /// Something an input method made, put into the field.
    fn made(&mut self, puts: impl FnOnce(&mut Host)) {
        if self.measure() {
            puts(&mut self.host);
            self.ask_frame();
        }
    }

    /// The system's input method let in while a field has the keys, its window by the caret, and kept out while none has: then a key
    /// is an action. For another field it is put out and let in again, so it forgets the half word it had in the last.
    fn follow_writing(&mut self) {
        let writes = self.host.writes().map(|at| (at.field, at.caret.map(|v| v.round() as i32)));
        let Some(shown) = &self.shown else { return };
        if self.writes == writes {
            return;
        }
        let field = |of: &Option<(Option<String>, [i32; 4])>| of.as_ref().map(|(field, _)| field.clone());
        if field(&self.writes) != field(&writes) {
            if self.writes.is_some() {
                shown.window.set_ime_allowed(false);
            }
            if writes.is_some() {
                shown.window.set_ime_allowed(true);
            }
        }
        if let Some((_, [x, y, _, high])) = writes {
            let size = winit::dpi::PhysicalSize::new(1, high.max(1));
            shown.window.set_ime_cursor_area(winit::dpi::PhysicalPosition::new(x, y), size);
        }
        self.writes = writes;
    }

    /// Every event there was has been heard.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.follow_hidden();
        self.keep_place();
        self.follow_full_screen();
        self.follow_preview(event_loop);
        let waits = self.shown.as_ref().is_some_and(|shown| self.full.waits(size_of(shown), Instant::now()));
        // Asleep until something happens, but for a press held for a hold, a note that is to go or a save that is owed; and
        // nothing is laid out while the window is to have another size at any moment.
        let next = if !waits && self.measure() { self.host.tick() } else { None };
        // Between two events, never inside a frame: a dialog runs the system's own loop.
        self.host.answer_asks();
        if let Some(operator) = &mut self.operator {
            operator.follow(&mut self.host);
        }
        if let Some(guard) = &mut self.guard {
            self.again |= self.host.start_again(guard, memory::read);
        }
        self.goes = self.goes.or_else(|| self.host.leaving());
        self.again |= self.goes == Some(Leaves::Again);
        if self.again || self.goes.is_some() {
            event_loop.exit();
            return;
        }
        // The look or the size may be another since the last event.
        self.wear_triangle(event_loop);
        self.wear_mark();
        self.wear_light();
        if !waits {
            self.follow_writing();
        }
        self.follow_slides(event_loop);
        if !waits
            && let Some(reader) = &mut self.reader
            && let Some(page) = self.host.telling()
        {
            reader.update_if_active(|| page);
        }
        self.ask_frame();
        self.in_preview(|phone| {
            phone.follow_hidden();
            phone.follow_full_screen();
            phone.wear_triangle(event_loop);
            if phone.measure() {
                phone.follow_writing();
            }
            phone.ask_frame();
        });
        crashes::at(self.host.shell.page().title());
        match next.into_iter().chain(self.stands_at).chain(self.full.until()).min() {
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }

    /// Something from another thread, or the Mac's menu bar.
    fn user_event(&mut self, event: AppEvent) {
        let event = match event {
            // Heard before the app is asked ([`Preview::user_event`]).
            AppEvent::Woken | AppEvent::Stopped | AppEvent::Second(_) => return,
            AppEvent::Minute(memory) => {
                if let Some(guard) = &mut self.guard {
                    self.again |= self.host.guard(guard, &memory);
                }
                self.host.quiet();
                self.ask_frame();
                return;
            }
            AppEvent::Chosen(action) => {
                self.dispatch(Input::Chosen(action));
                return;
            }
            AppEvent::Reader(said) => {
                // The page itself is told once every event is heard (`about_to_wait`).
                match said {
                    accesskit_winit::WindowEvent::InitialTreeRequested => self.host.listens(true),
                    accesskit_winit::WindowEvent::AccessibilityDeactivated => self.host.listens(false),
                    accesskit_winit::WindowEvent::ActionRequested(asked) => {
                        // What is written with it is nobody's to read.
                        if self.trace {
                            eprintln!("{TITLE}: a reader asks {:?}", asked.action);
                        }
                        self.host.asked_by_reader(&asked);
                    }
                }
                self.ask_frame();
                return;
            }
            AppEvent::Answered(answer) => {
                self.host.answered(answer);
                self.ask_frame();
                return;
            }
            AppEvent::Pool(event) => event,
            AppEvent::Picture(picture) => {
                // A picture landed, or failed: the page is laid out again with it, and drawn.
                match picture {
                    pictures::PictureEvent::Arrived(passcode, image) => self.host.picture(passcode, Some(image)),
                    pictures::PictureEvent::Failed(passcode) => self.host.picture(passcode, None),
                    pictures::PictureEvent::Missed(passcode) => self.host.picture_missed(passcode),
                }
                self.ask_frame();
                return;
            }
        };
        match event {
            pool::PoolEvent::Step(step) => self.host.pool_step(&step),
            pool::PoolEvent::Checked(check) => self.host.pool_checked(check),
            // The pool brought up to date is the builder's, unless it shows a scene.
            pool::PoolEvent::Done(ended, fresh) => {
                self.host.pool_ended(&ended, fresh.filter(|_| matches!(self.source, builder::Source::Own)));
            }
        }
        self.ask_frame();
    }
}

/// The system's own dialogs, whose ends are told to `answers`, and what puts a newer version over this app, where it is an installed one on
/// its `own` data.
fn the_system(app: &mut neue_pages::shell::App, own: bool, answers: EventLoopProxy<AppEvent>) -> system::Desk {
    let launch = app.folder.clone().filter(|_| own).map(launch::Launches::new).filter(launch::Launches::updates_itself);
    updates::goes_over(app, launch.is_some());
    let desk = system::Desk::new(move |answer| {
        // The window may have closed; then there is no one to tell.
        let _ = answers.send_event(AppEvent::Answered(answer));
    });
    desk.updated_by(launch)
}

/// What is opened: the app's own folder, which is [`folder::own`]'s and no second one, or a scene.
fn loaded(source: &builder::Source) -> Result<builder::Loaded, String> {
    match source {
        builder::Source::Own => {
            let root = folder::own().map_err(|why| format!("the data folder cannot be used: {why}"));
            Ok(builder::own(root.as_ref()))
        }
        builder::Source::Scene(_) => builder::load(source),
    }
}

/// The app read and hosted, its window not opened yet; or why it could not be.
fn hosted(
    source: builder::Source,
    proxy: &EventLoopProxy<AppEvent>,
    crashed: Option<&str>,
    began: &Began,
) -> Result<App, String> {
    let fonts = Fonts::for_a_person().map_err(|why| format!("the fonts did not load: {why}"))?;
    let loaded = loaded(&source).map_err(|why| format!("the builder could not be read: {why}"))?;
    if let Some(said) = &loaded.said {
        eprintln!("{said}");
        crashes::event(said);
    }
    // What came between the look at the start ([`refused`]) and now, or a library that could not be brought up to date.
    if let Some(why) = unkept(neue_core::edition::SWITCHED, &loaded) {
        system::say(TITLE, &why);
        crashes::was_told();
        return Err(why);
    }
    // A scene is drawn from its own files: the network is not asked.
    let own = matches!(source, builder::Source::Own);
    let pictures = own.then(|| {
        let proxy = proxy.clone();
        let pictures = pictures::Pictures::start(move |event| {
            // The window may have closed; then there is no one to tell.
            let _ = proxy.send_event(AppEvent::Picture(event));
        });
        Box::new(pictures) as Box<dyn neue_host::Pictures>
    });
    let say = Box::new(|words: &str| {
        eprintln!("{TITLE}: {words}");
        crashes::event(words);
    });
    let mut host = Host::new(fonts.clone(), loaded, pictures, say);
    host.last = last_resort::last();
    let desk = the_system(&mut host.app, own, proxy.clone());
    host.set_system(Box::new(desk));
    host.app.version = VERSION.to_string();
    host.app.zone = zone::ahead;
    host.app.device = system::device_name();
    host.app.memory = Some(Arc::new(crashes::health));
    host.app.load = Some(Arc::new(load::read));
    let waking = std::sync::Mutex::new(proxy.clone());
    host.app.waker.bind(move || {
        // The window may have closed; then there is no one to wake.
        let _ = waking.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_event(AppEvent::Woken);
    });
    neue_host::background::HERE.wakes(host.app.waker.clone());
    host.app.builder.away = Some(host.app.waker.clone());
    backups::began(&mut host.app, began);
    if let Some(trace) = crashed {
        host.app.notes.beside(neue_host::crash::note(trace));
    }
    // One store of keys for all that ask: two would each write the file over the other's.
    let secrets = host.app.folder.clone().map(|root| Secrets::new(root, None));
    if secrets.as_ref().is_some_and(|secrets| neue_pages::saved_keys::looked_at(&mut host.app, secrets)) {
        crashes::event("the saved keys cannot be read: nothing is written over them");
    }
    // One tunnel for both doors that friends and Claude may come in by: neither stops it while the other wants it.
    let kept = host.app.folder.clone().filter(|_| own).zip(secrets.clone());
    let tunnel = kept.map(|(root, secrets)| lounge::tunnel(root, secrets));
    neue_runs::logs_to(crashes::event);
    let reached = if own {
        keep_match(&mut host, proxy);
        // Every card's original, in the preview's own folder.
        host.opens_art(Arc::new(ways::Originals));
        reaching_out(&mut host.app, proxy, secrets.as_ref(), tunnel.clone())
    } else {
        None
    };
    let (runs, writes) = reached.unzip();
    let crews_there = runs.clone().map(|runs| Arc::new(neue_runs::desk_crews::AtDesk(runs)) as Arc<dyn CrewRuns>);
    let operator = tunnel
        .zip(secrets)
        .and_then(|(tunnel, secrets)| operator::begin(&mut host.app, proxy, secrets, tunnel, (writes, crews_there)));
    if let Some(runs) = runs {
        if let Some(operator) = &operator {
            let center = operator.center();
            runs.tells_by(move |kind, words, about| center.tell(kind, words, about));
        }
        neue_pages::ai::crews::goes_with_ai(&mut host.app);
    }
    let guard = own.then(crashes::guard).flatten();
    if let Some(folder) = host.app.folder.clone().filter(|_| guard.is_some()) {
        host.restarted(&folder);
        crashes::copies(host.standing());
    }
    Ok(App {
        fonts,
        shown: None,
        slides: None,
        counted: None,
        reader: None,
        proxy: proxy.clone(),
        worn: None,
        marked: None,
        titled: None,
        times: times::Times::asked(),
        writes: None,
        source,
        host,
        modifiers: ModifiersState::empty(),
        trace: std::env::var_os("NEUE_PREVIEW_TRACE").is_some(),
        full: FullScreen::default(),
        covered: false,
        operator,
        guard,
        again: false,
        goes: None,
        stands_at: None,
        scale: 1.0,
        beside: None,
    })
}

/// The Duel Companion's match kept in the preview's folder, as Android's is; where the folder cannot be used the companion
/// says that it is not.
fn keep_match(host: &mut Host, proxy: &EventLoopProxy<AppEvent>) {
    let Some(root) = host.app.folder.clone() else { return };
    let waking = std::sync::Mutex::new(proxy.clone());
    let matches = Matches::open(&Arc::new(root), move || {
        // The window may have closed; then there is no one to wake.
        let _ = waking.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_event(AppEvent::Woken);
    });
    host.keep_matches(matches, Box::new(neue_host::wall), false, zone::ahead);
}

/// What the preview's own window asks of the network and of its folder as it opens, and the ways it asks from then on; a
/// scene asks nothing. The crews, and their writes for whoever else decides them.
fn reaching_out(
    app: &mut neue_pages::shell::App,
    proxy: &EventLoopProxy<AppEvent>,
    secrets: Option<&Secrets>,
    tunnel: Option<Tunnel>,
) -> Option<(Arc<neue_runs::crews::Runs>, Arc<dyn CrewWrites>)> {
    start_pool(pool::Work::Launch, proxy.clone());
    // The banlists and where cards were printed, for the preview's own pool, and the field when somebody asks for it.
    neue_pages::banlists::fetched_by(app, Arc::new(neue_net::text));
    neue_pages::field::fetched_by(app, Arc::new(neue_net::text));
    // The printed sets, for the newest one's name on a picture of the deck.
    neue_pages::shot::fetched_by(app, Arc::new(neue_net::text));
    // A duel with somebody on the same network, once the person opens or joins a table.
    let (open, dial, talk) = (neue_net::table::open, neue_net::table::dial, neue_net::table::talk);
    neue_pages::pages::duel::net::table_over(app, Network { open, dial, talk });
    // The Mapper's networks: trained by the person's own Python once they switch it on, and run on this computer.
    training::train_over(app, Arc::new(neue_prior::Desk::default()));
    let ears = sounding(app);
    recording(app);
    // The models of two seats that play each other, their conversations kept in the preview's folder.
    if let Some((root, secrets)) = app.folder.clone().zip(secrets) {
        neue_runs::seats::sit(app, root, secrets.clone(), true);
    }
    // Ai, in the panel, and its crews; and both doors, each listening to nothing until the person opens it: the one for their
    // paired phones, which reaches the crews, and the Lounge's, which also carries a phone from outside to it while they have
    // that on.
    let runs = app.folder.clone().zip(secrets).map(|(root, secrets)| {
        let login: neue_runs::StartsAtLogin = |root, on| launch::Launches::new(root).login_start(on);
        let here = neue_runs::Place { login: Some(login), ..neue_runs::Place::desk() };
        let runs = neue_runs::talk::answers(app, root.clone(), secrets.clone(), &here);
        let phones = Arc::new(remote::Door::new(&runs, secrets.clone(), crashes::event));
        neue_pages::remote::desk_by(app, phones.clone());
        // The Lounge's door, once the person sets a passcode and opens it.
        if let Some(tunnel) = tunnel {
            let lounge = lounge::Desk::new(root.clone(), tunnel, phones.clone());
            neue_pages::lounge::center::opened_by(app, Box::new(lounge), secrets.clone());
        }
        // A course studied in the person's own browser, once they ask for it.
        let desk = Arc::new(study::Desk::new(root, secrets.clone(), VERSION, ears));
        neue_pages::study::opened_by(app, desk.clone());
        neue_pages::study::goes_with_ai(app);
        // Its trials, once the person allows them.
        neue_pages::lab::opened_by(app, desk);
        (runs, phones as Arc<dyn CrewWrites>)
    });
    let asked = std::sync::Mutex::new(proxy.clone());
    offline::worked_by(
        app,
        Arc::new(move |job| {
            let proxy = asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            start_pool(pool::Work::Asked(job), proxy);
        }),
    );
    // Only the preview's own releases are ever asked after (`Track::PREVIEW`).
    updates::fetched_by(app, Arc::new(|| neue_net::releases::newest().map_err(|why| neue_net::releases::said(&why))));
    updates::installers_by(
        app,
        Arc::new(|url, from, on_piece| {
            neue_net::releases::installer(url, from, on_piece).map_err(|why| neue_net::releases::said(&why))
        }),
    );
    backups::opened(app);
    // A seminar the app closed on is kept now.
    let here = Here::new(app, crashes::event);
    neue_pages::seminars::opened_by(app, Arc::new(here));
    // Sync: the app itself where the Kotlin app synced, and the preview with a place that one never used (`own_place`).
    if let Some((root, secrets)) = app.folder.clone().zip(secrets) {
        if let Some(said) = neue_pages::sync::reached_by(app, Arc::new(ways::Desk::new()), secrets.clone()) {
            crashes::event(&said);
        }
        // Nothing goes to the person's site but by their own click.
        neue_pages::site::reached_by(app, Arc::new(ways::ToSite(root)), secrets.clone());
    }
    effects::start(app);
    start::offer(app, false);
    updates::came_back(app);
    updates::check(app, false);
    runs
}

/// This computer's microphone, speech and speaker, for the pages: nothing is opened until somebody listens or plays. What a course's video is
/// listened to with is given back: the same models and the same Whisper, which reads one once.
fn sounding(app: &mut neue_pages::shell::App) -> Option<study::Ears> {
    // The models are fetched for this computer.
    let data = app.folder.as_ref()?.of_this_computer().ok()?;
    let fetch = |url: &str, piece: &mut dyn FnMut(&[u8]) -> bool| {
        neue_net::speech::model(url, piece).map_err(|why| match why {
            neue_net::NetError::Status(code) => Unfetched::Status(code),
            other => Unfetched::Failed(neue_net::speech::said(&other, url)),
        })
    };
    neue_devices::sound::logged_by(crashes::event);
    let microphones = Box::new(SystemMicrophones);
    let (models, words) = (Models::new(data, fetch), Arc::new(Whisper::default()));
    let voice = DeskVoice::new(models.clone(), microphones, words.clone(), Aloud::here());
    neue_pages::sound::sound_over(app, Arc::new(voice), Arc::new(SystemSpeaker));
    Some(study::Ears { models, words, ffmpeg: ffmpeg(), cannot: neue_devices::whisper::cannot_run })
}

/// What a take is recorded with: this computer's microphones, and its cameras through the `FFmpeg` beside the app.
fn recording(app: &mut neue_pages::shell::App) {
    let desk = Desk {
        os: neue_core::present::record::encoder_pick::os_of(std::env::consts::OS),
        program: ffmpeg(),
        ears: Arc::new(SystemMicrophones),
    };
    neue_pages::present::takes::recorded_with(app, Arc::new(desk));
}

/// The `FFmpeg` the installers put beside the app (`rust/packaging/README.md`): in its own folder, and nowhere else.
fn ffmpeg() -> Option<Program> {
    let own = launch::program()?;
    let folder = own.parent()?;
    Program::at(&if cfg!(target_os = "macos") {
        folder.parent()?.join("Resources/ffmpeg")
    } else {
        folder.join("ffmpeg")
    })
}

/// The light a window's title bar is drawn in: dark for ink and light for paper, whatever ground lies over them, as Kotlin's Mac asks.
fn titled(settings: &NeuePreferences) -> Theme {
    if settings.theme == NeueTheme::Ink { Theme::Dark } else { Theme::Light }
}

/// The window's events, heard by the crash report while it stands and by the app from then on.
struct Preview {
    /// The report, while the app waits for it.
    report: Option<Report>,
    /// What the report copies with, kept until the end: on X11 what was copied is given out by whoever copied it.
    desk: Option<system::Desk>,
    app: Option<App>,
    /// Where the app's builder comes from, until it is read.
    source: Option<builder::Source>,
    /// The file it was opened with, until it is taken in.
    handed: Option<std::path::PathBuf>,
    /// The last run's crash, to be said in a note when no report stood for it.
    crashed: Option<String>,
    /// The last run was closed, and not all of it could be kept in time.
    cut_short: bool,
    /// What this start did with the Kotlin app's data, said once the window is open.
    began: Began,
    proxy: EventLoopProxy<AppEvent>,
    #[cfg(target_os = "macos")]
    bar: Option<menu::MenuBar>,
    failed: bool,
    /// The system asked the app to stop.
    stopped: bool,
    /// Its ear for a second start, until it closes.
    second: Option<second::Listens>,
    /// The folder's hold where it lies on a share, and what it says of this computer, until the app is there to look after both. Of the two the hold is let
    /// go last.
    share: Option<(share::Said, Hold)>,
}

impl Preview {
    /// The app read, unless it was already, and its window opened; the loop ends where either cannot be.
    fn begin(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(source) = self.source.take() {
            match hosted(source, &self.proxy, self.crashed.take().as_deref(), &self.began) {
                Ok(mut app) => {
                    if let Some((said, hold)) = self.share.take()
                        && let Some(mine) = said.handed()
                        && let Err(why) = app.host.sits_on_a_share(hold, mine, EVERY)
                    {
                        eprintln!("{TITLE}: {why}");
                        system::say(TITLE, &no_file(&why));
                        self.failed = true;
                        event_loop.exit();
                        return;
                    }
                    if self.cut_short {
                        app.host.app.notes.beside(Note::new(last::UNKEPT.to_string()).lasting(20_000));
                    }
                    if let Some(file) = self.handed.take() {
                        app.dropped(&file);
                    }
                    self.app = Some(app);
                }
                Err(why) => {
                    eprintln!("{TITLE}: {why}");
                    crashes::event(&why);
                    self.failed = true;
                    event_loop.exit();
                }
            }
        }
        #[cfg(target_os = "macos")]
        if self.app.is_some() && self.bar.is_none() {
            let proxy = std::sync::Mutex::new(self.proxy.clone());
            let shows = self.app.as_ref().map_or(menu::Shows { assistant: None }, App::bar_shows);
            self.bar = menu::MenuBar::up(TITLE, shows, move |action| {
                let proxy = proxy.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let _ = proxy.send_event(AppEvent::Chosen(action));
            });
        }
        if let Some(app) = &mut self.app {
            app.open(event_loop);
        }
    }
}

impl ApplicationHandler<AppEvent> for Preview {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.report.as_mut().is_some_and(|report| report.open(event_loop)) {
            return;
        }
        // A report with no window to stand in is no reason not to try the app.
        self.report = None;
        self.begin(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(report) = &mut self.report {
            let desk = self.desk.get_or_insert_with(|| system::Desk::new(|_| {}));
            match report.heard(&event, desk) {
                Some(Ended::Continue) => {
                    self.report = None;
                    self.begin(event_loop);
                }
                Some(Ended::Closed) => event_loop.exit(),
                None => {}
            }
        } else if let Some(app) = &mut self.app {
            if app.is_preview(id) {
                app.in_preview(|phone| phone.window_event(event_loop, id, event));
            } else {
                app.window_event(event_loop, id, event);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(app) = &mut self.app {
            app.about_to_wait(event_loop);
            #[cfg(target_os = "macos")]
            if let Some(bar) = &mut self.bar {
                bar.follow(app.bar_shows());
            }
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        if matches!(event, AppEvent::Stopped) {
            self.stopped = true;
            event_loop.exit();
            return;
        }
        if let AppEvent::Second(asks) = &event {
            let own = self.app.as_ref().and_then(|app| app.shown.as_ref());
            let shown = self.report.as_ref().map_or(own, Report::shown);
            second::does(shown.map(|shown| &*shown.window), asks);
            if let Some(app) = &mut self.app {
                app.follow_hidden();
            }
            return;
        }
        if let Some(app) = &mut self.app {
            app.user_event(event);
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        last_resort::begin();
        // From here on a start that comes waits for the folder, and opens.
        let stopped = self.second.take().map(second::Listens::stop);
        let last = last_resort::last();
        if let Some(app) = &mut self.app {
            app.keeps_first();
        }
        last.at("the note that it was closed");
        // The window's close, the crash report's, or the menu's Quit: not the app ending to start again, nor the system's word.
        let again = self.app.as_ref().is_some_and(|app| app.again || app.goes.is_some());
        if !(again || self.stopped || self.failed) {
            crashes::quitting();
        }
        if let Some(app) = &mut self.app {
            app.closing();
        }
        if let Some(stopped) = stopped {
            last.at("the word for a second start");
            stopped.tidy();
        }
        if let Some(app) = &self.app {
            last.at("the network folder");
            app.host.leaves_the_share();
        }
        crashes::closed(&last);
    }
}

/// Why the app itself (`switched`) does not start on `root`: its library is in another program's hands, a newer app's, or does not
/// read. The preview starts all the same, and says that it keeps nothing. One another program has is waited for by `waits`, whose
/// error is why it still does not open, or none where the person stopped waiting.
fn refused(
    switched: bool,
    root: &neue_profile::DataRoot,
    waits: impl FnOnce(OpenError) -> Result<(), Option<OpenError>>,
) -> Result<(), Option<String>> {
    if !switched {
        return Ok(());
    }
    let opened = match neue_store::start::opens(root) {
        Err(why) if neue_store::start::busy(&why) => waits(why),
        opened => opened.map_err(Some),
    };
    opened.map_err(|why| why.map(|why| neue_store::start::not_opened(&why)))
}

/// How a start on `root` ends whose library does not open: told why, or in silence where the person closed the window that waited for
/// it. They know, and what keeps Neue running does not begin it again; where the app runs all the same, it is that one's to keep running,
/// and no quit of its is written.
fn over_no_library(
    root: &neue_profile::DataRoot,
    early: &mut Option<EventLoop<AppEvent>>,
) -> Option<std::process::ExitCode> {
    let refused = refused(neue_core::edition::SWITCHED, root, |why| waiting::library(root, why, early));
    // One on a share is asked only once it is this app's.
    let (why, runs) = (refused.err()?, !root.on_a_share() && second::is_open(root));
    Some(match why {
        Some(why) if runs => stopped(&why),
        Some(why) => stopped_over(Some(root), &why),
        None => {
            if !runs {
                crashes::quit(root);
            }
            std::process::ExitCode::SUCCESS
        }
    })
}

/// Why what was read is not to be shown: the app itself opens over a library it can keep things in, or not at all.
fn unkept(switched: bool, loaded: &builder::Loaded) -> Option<String> {
    loaded.unkept.as_ref().filter(|_| switched).map(|why| format!("Your library could not be opened. It says: {why}."))
}

/// A start that ends before a window: why, in a window of the system's too, since nobody who came from a menu reads the terminal.
fn stopped(why: &str) -> std::process::ExitCode {
    eprintln!("{TITLE}: {why}");
    system::say(TITLE, why);
    std::process::ExitCode::FAILURE
}

/// [`stopped`] over the folder `root`, which is there: once the person has read why, that is a quit as any other, or what keeps Neue
/// running would bring the same words back for as long as nothing changed (`DeskLaunch.quitting`).
fn stopped_over(root: Option<&neue_profile::DataRoot>, why: &str) -> std::process::ExitCode {
    let code = stopped(why);
    // A folder that is away is not made again for it.
    if let Some(root) = root.filter(|root| neue_core::edition::SWITCHED && neue_store::start::is_there(root).is_ok()) {
        crashes::quit(root);
    }
    code
}

/// How a start has its folder.
#[derive(Default)]
struct Held {
    /// Whether it is held for this app alone.
    ours: bool,
    /// What holds it on this computer's own disk, until the program ends.
    hold: Option<Taken>,
    /// On a share, what the folder says of this computer, and the hold: of the two the one that is let go last.
    share: Option<(share::Said, Hold)>,
}

/// `root` on this computer's own disk, for this app.
///
/// # Errors
///
/// The start is over: another app has it, or its library does not open.
fn holds(
    root: &neue_profile::DataRoot,
    handed: Option<&std::path::Path>,
    early: &mut Option<EventLoop<AppEvent>>,
) -> Result<Held, std::process::ExitCode> {
    // Before the library is waited for: the app that is open may have it in one long write, and its window is what is wanted.
    if second::open_already(root, VERSION, OTHER_WAIT) {
        return Err(already_open(true, handed));
    }
    if let Some(ended) = over_no_library(root, early) {
        return Err(ended);
    }
    // One app on one folder: a second start leaves before it touches a file. Where the folder cannot be locked at all the app
    // starts, as Kotlin's does (`InstanceLock.take`).
    match second::take(root, OTHER_WAIT, || second::ask(root, VERSION)) {
        Ok(Taken::Open { shown }) => Err(already_open(shown, handed)),
        Ok(held) => Ok(Held { ours: true, hold: Some(held), share: None }),
        Err(_) => Ok(Held::default()),
    }
}

/// The same of one on a share (B1601). A library that is opened may be written to, so it is not before the folder is held and a backup of it
/// is on this computer. `by_itself` where no person began the start: then nobody is told.
///
/// # Errors
///
/// As [`holds`]'s; or the folder could not be held, or is not to be opened.
fn holds_there(
    root: &neue_profile::DataRoot,
    handed: Option<&std::path::Path>,
    by_itself: bool,
    early: &mut Option<EventLoop<AppEvent>>,
) -> Result<Held, std::process::ExitCode> {
    let opened = match second::take(root, share::WAITS, || second::ask(root, VERSION)) {
        Ok(Taken::Open { shown: true }) => return Err(already_open(true, handed)),
        Ok(Taken::Open { shown: false }) => Err(No::Said(share::taken(root))),
        Ok(Taken::Held(own)) => share::opens(root, by_itself, early).map(|said| (said, own)),
        Err(_) => Err(No::Said(NO_LOCK.to_string())),
    };
    let share = opened.map_err(|no| not_opened_there(root, by_itself, no))?;
    if let Some(ended) = over_no_library(root, early) {
        return Err(ended);
    }
    Ok(Held { ours: true, hold: None, share: Some(share) })
}

/// A start on `root`, a folder on a share, that opens nothing, for `no`. It is a quit as any other, and not begun again by what keeps Neue
/// running; where nobody began it nobody is told.
fn not_opened_there(root: &neue_profile::DataRoot, by_itself: bool, no: No) -> std::process::ExitCode {
    let why = match no {
        No::Known => None,
        No::Said(why) => Some(why),
        No::Library(why) => Some(unkept_copy(Some(root), &why)),
    };
    match why {
        Some(why) if !by_itself => stopped_over(Some(root), &why),
        why => {
            eprintln!("{TITLE}: {}", why.as_deref().unwrap_or("not opened"));
            crashes::quit(root);
            std::process::ExitCode::SUCCESS
        }
    }
}

/// Why the first start's copy could not be made, as the person is told it. A damaged library is named, with the way on: nothing sets it
/// aside before this app has opened the folder once, so every start would end here.
fn unkept_copy(root: Option<&neue_profile::DataRoot>, why: &Stops) -> String {
    match (why, root.and_then(|root| root.file_path(neue_store::check::DATABASE).ok())) {
        (Stops::Damaged(_), Some(library)) => format!(
            "Your library could not be read, and nothing was changed. It is this file: {}\n\nOpen Neue once more first. If this comes back, \
             move the file somewhere else, with any beside it whose name begins the same. Do not delete it. Neue then opens with an \
             empty library, and Settings \u{203a} Data & offline \u{203a} Backups & restore brings your newest backup back.",
            library.display()
        ),
        _ => why.to_string(),
    }
}

/// What is asked of the system before anything else: more files at once, and which program this is, while it is still the file it was
/// started from.
fn as_it_starts() {
    neue_net::handles::ask_for_more();
    launch::program();
}

fn main() {
    // Nothing of the app is left to let go of here.
    let ended = run();
    ends::now(u8::from(ended != std::process::ExitCode::SUCCESS));
}

/// What this program was started as: its file's own name, which its installer gave it.
fn called(first: Option<&std::ffi::OsStr>) -> String {
    let name = first.and_then(|path| std::path::Path::new(path).file_stem());
    name.map_or_else(|| neue_core::edition::THIS.agent.to_string(), |name| name.to_string_lossy().into_owned())
}

/// What is done for `args` without a window, and how that ended; none where the app is to be opened.
fn checked(args: &[String]) -> Option<std::process::ExitCode> {
    // §3's check on a copy of a data folder (`docs/rust/R2.md`), carried by the installed preview so kai can run it
    // without building anything: no window, no fonts, the same words as `cargo xtask copy-check`.
    if let [flag, folder] = args
        && flag == "--copy-check"
    {
        return Some(said(neue_store::check::verdict(std::path::Path::new(folder))));
    }
    // The move and the way back, tried on such a copy (`docs/rust/R8.md`).
    if let [flag, folder] = args
        && flag == "--move-check"
    {
        return Some(said(neue_store::trial::verdict(std::path::Path::new(folder))));
    }
    None
}

/// The app from its start to its close, and how it ended.
fn run() -> std::process::ExitCode {
    // A file's name may hold what is no letter at all, and `args` would end the program over it.
    let args: Vec<String> = std::env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    if let Some(said) = checked(&args) {
        return said;
    }
    as_it_starts();
    let by_itself = args == [BY_ITSELF];
    let Some((source, handed)) = asked(std::env::args_os().skip(1).filter(|_| !by_itself)) else {
        eprintln!(
            "usage: {} [<a deck's file> | --scene <folder> | --copy-check <a copy of a data folder> | --move-check <the same>]",
            called(std::env::args_os().next().as_deref())
        );
        return std::process::ExitCode::FAILURE;
    };
    // What the last run left and this one's log, before anything that could crash. A scene writes nothing anywhere.
    let before = match &source {
        builder::Source::Own => match folder::own() {
            Ok(root) => {
                folder::is(&root);
                Some(root)
            }
            // An app with nothing in it, over data that could not be opened, would look like every deck lost. The preview opens and
            // says that it keeps nothing.
            Err(why) if neue_core::edition::SWITCHED => return stopped(&why.to_string()),
            Err(_) => None,
        },
        builder::Source::Scene(_) => None,
    };
    if let Some(Err(why)) = before.as_ref().map(neue_store::start::is_there) {
        return stopped(&why.to_string());
    }
    let mut early = None;
    let Held { ours, hold: _hold, share } = match before.as_ref().map(|root| {
        let (handed, early) = (handed.as_deref(), &mut early);
        if root.on_a_share() { holds_there(root, handed, by_itself, early) } else { holds(root, handed, early) }
    }) {
        Some(Err(ended)) => return ended,
        held => held.and_then(Result::ok).unwrap_or_default(),
    };
    // The Kotlin app's data kept before a byte of it is written, or put back where that was asked for. What cannot be kept is not
    // opened: the program ends, so an update that waits to hear from it puts the old one back.
    let began = match before.as_ref().map_or(Ok(Began::AsEver), |root| {
        if root.taken() && !ours {
            return Err(Stops::Io("the folder could not be held for this app alone".to_string()));
        }
        waiting::begin(root, VERSION, &mut early)
    }) {
        Ok(began) => began,
        // The person closed its window: they know.
        Err(Stops::Asked) => return std::process::ExitCode::SUCCESS,
        Err(why) => return stopped_over(before.as_ref(), &unkept_copy(before.as_ref(), &why)),
    };
    let own = before.clone();
    let before =
        before.as_ref().map(|root| crashes::begun(root, VERSION, &updates::system(VERSION))).unwrap_or_default();
    if own.as_ref().is_some_and(|root| versions::puts_back(root, VERSION, &launch::Launches::new(root.clone()))) {
        // A script waits for this program to go, and starts the version before it.
        crashes::closed(&last_resort::last());
        return std::process::ExitCode::SUCCESS;
    }
    let Some(mut event_loop) = early.or_else(event_loop) else {
        eprintln!("{TITLE}: this system has no window to open");
        return std::process::ExitCode::FAILURE;
    };
    #[cfg(unix)]
    stops_when_asked(event_loop.create_proxy());
    // Not where the folder could not be held: another app may have it too, and says there where it is.
    let own = own.filter(|_| ours);
    let second = own.and_then(|root| hears_a_second(&root, event_loop.create_proxy()));
    let minutes = event_loop.create_proxy();
    crashes::watch(move |memory| {
        // The window may have closed; then there is no one to tell.
        let _ = minutes.send_event(AppEvent::Minute(memory));
    });
    let report = before.closes.map(|trace| Report::new(&trace, VERSION));
    let mut preview = Preview {
        crashed: before.trace.filter(|_| report.is_none()),
        cut_short: before.cut_short,
        began,
        report,
        desk: None,
        app: None,
        source: Some(source),
        handed,
        proxy: event_loop.create_proxy(),
        #[cfg(target_os = "macos")]
        bar: None,
        failed: false,
        stopped: false,
        second,
        share,
    };
    // Run as one that may have run before, for the window over a first start's copy: `run_app` would find that one's end and end too.
    match event_loop.run_app_on_demand(&mut preview) {
        Ok(()) if preview.failed => std::process::ExitCode::FAILURE,
        Ok(()) => {
            if preview.app.is_some_and(|app| app.again) && !launch::a_script_waits() {
                starts_again();
            }
            std::process::ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{TITLE}: {why}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// The app on `root`'s folder listening for a second start; none where it cannot, and the log says why.
fn hears_a_second(root: &neue_profile::DataRoot, proxy: EventLoopProxy<AppEvent>) -> Option<second::Listens> {
    second::Listens::begin(root, VERSION, move |asks| proxy.send_event(AppEvent::Second(asks)).is_ok())
        .map_err(|why| crashes::event(&format!("a second start cannot be answered: {why}")))
        .ok()
}

/// What the program is started on, by the words after its name: the person's own folder, and with it the file that "Open with" hands over
/// (B574); or a scene's folder. None for words that ask for nothing.
fn asked(words: impl Iterator<Item = std::ffi::OsString>) -> Option<(builder::Source, Option<std::path::PathBuf>)> {
    let words: Vec<_> = words.collect();
    match words.as_slice() {
        [] => Some((builder::Source::Own, None)),
        [flag, folder] if flag == "--scene" => {
            Some((builder::Source::Scene(folder.to_string_lossy().into_owned()), None))
        }
        // Of several files, the first: one deck is open at a time.
        [file, ..] if words.iter().all(|word| !word.to_string_lossy().starts_with("--")) => {
            Some((builder::Source::Own, Some(file.into())))
        }
        _ => None,
    }
}

/// The end of a start that found the app open, its window `shown` by it or not.
fn already_open(shown: bool, handed: Option<&std::path::Path>) -> std::process::ExitCode {
    eprintln!("{TITLE}: already open{}", if shown { ", and its window shown" } else { "" });
    // What it was to open is not opened by that.
    if !shown || handed.is_some() {
        system::say(TITLE, &still_open(handed));
    }
    std::process::ExitCode::SUCCESS
}

/// What a start says that finds the app open: where its window is, and what to do with the file it was handed.
fn still_open(handed: Option<&std::path::Path>) -> String {
    let open = "Neue is already open. Look for its window on the taskbar or in the dock.";
    let name = handed.and_then(std::path::Path::file_name).map(|name| name.to_string_lossy());
    name.map_or_else(|| open.to_string(), |name| format!("{open} Drop {name} on it to open it there."))
}

/// The windows' own loop, which a process makes once; none where the system has no windows.
fn event_loop() -> Option<EventLoop<AppEvent>> {
    let mut building = EventLoop::<AppEvent>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        // The bar at the top of the screen is the app's own (`menu`).
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        building.with_default_menu(false);
    }
    building.build().ok()
}

/// The app started once more, as this one was, now that this one has kept everything and said it closed (`DeskLaunch.restart`).
fn starts_again() {
    let me = launch::program().ok_or_else(|| std::io::Error::other("its own program is not known"));
    // Not the file it was opened with: that deck is taken in already.
    let words = std::env::args_os().skip(1).collect::<Vec<_>>();
    let words = if words.first().is_some_and(|flag| flag == "--scene") { words } else { Vec::new() };
    let started = me.and_then(|me| std::process::Command::new(me).args(words).spawn());
    if let Err(why) = started {
        crashes::event(&format!("the restart failed: {why}"));
    }
}

/// The system asking the app to stop (a logout, a shutdown, the terminal it was started from closed) closes it as its window
/// does: what is owed is kept, and the log says it closed (`DiagnosticSystem.onExit`).
#[cfg(unix)]
fn stops_when_asked(proxy: EventLoopProxy<AppEvent>) {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let Ok(mut signals) = signal_hook::iterator::Signals::new([SIGHUP, SIGINT, SIGTERM]) else { return };
    // Where it cannot be started the system ends the process itself, as it would have.
    let _ = std::thread::Builder::new().name("the closing line".into()).spawn(move || {
        for _ in signals.forever() {
            // The window's thread may be held already, and never come to its own.
            last_resort::begin();
            if proxy.send_event(AppEvent::Stopped).is_err() {
                return;
            }
        }
    });
}

/// What a check on a folder said, its lines printed, passing or not.
fn said(verdict: Result<Vec<String>, Vec<String>>) -> std::process::ExitCode {
    let ended = if verdict.is_ok() { std::process::ExitCode::SUCCESS } else { std::process::ExitCode::FAILURE };
    // All of it where a pipe reads it, a loss too: on Windows a released app has no window of words of its own, and what it said of
    // a loss went nowhere (`docs/release/kais-week.md`).
    for line in verdict.unwrap_or_else(|said| said) {
        println!("{line}");
    }
    ended
}

/// Something done for the pool on a thread of its own, each step told to the window.
fn start_pool(work: pool::Work, proxy: EventLoopProxy<AppEvent>) {
    pool::start(work, move |event| {
        if let pool::PoolEvent::Done(ended, _) = &event {
            eprintln!("{TITLE}: the card pool: {}", ended.said);
            crashes::event(&format!("the card pool: {}", ended.said));
        }
        // The window may have closed; then there is no one to tell.
        let _ = proxy.send_event(AppEvent::Pool(event));
    });
}

#[cfg(test)]
mod tests {
    use neue_host::builder;
    use neue_profile::DataRoot;

    /// This file's own words but for this. What it does wants a window, so what the host's tests stand on is held here by its
    /// lines.
    fn own() -> &'static str {
        include_str!("main.rs").split("\n#[cfg(test)]\nmod tests").next().unwrap_or_default()
    }

    /// B1552: the dark look's title bar is dark, and the others' light, a ground of Material's over the dark one or not.
    #[test]
    fn a_title_bar_is_as_dark_as_its_look() {
        use neue_core::stored::generated::{NeuePreferences, NeueTheme};
        use winit::window::Theme;

        let mut settings: NeuePreferences = neue_core::kotlinx::constant("{}");
        assert_eq!(super::titled(&settings), Theme::Light);
        for (theme, light) in [(NeueTheme::Ink, Theme::Dark), (NeueTheme::Paper, Theme::Light)] {
            settings.theme = theme;
            for (look, contrast) in [(None, "standard"), (None, "high"), (Some("material"), "standard")] {
                (settings.look, settings.contrast) = (look.map(str::to_string), contrast.to_string());
                assert_eq!(super::titled(&settings), light, "{look:?} {contrast}");
            }
        }
        // It is given as the window opens, before it is seen, and whenever something may have changed.
        let own = own();
        let opens = own.split("\n    fn open(").nth(1).expect("it opens");
        assert!(opens.find("self.wear_light();") < opens.find("set_visible(true)"));
        assert_eq!(own.matches("self.wear_light();").count(), 2);
    }

    /// B1551: the bar follows Ai as each event is over, on the one system that has it.
    #[test]
    fn the_bar_follows_the_app_after_every_event() {
        let waits = own().split("\nimpl ApplicationHandler<AppEvent> for Preview {").nth(1).expect("its events");
        let waits =
            waits.split("fn about_to_wait(").nth(1).and_then(|all| all.split("\n    fn ").next()).expect("its end");
        assert!(waits.find("app.about_to_wait(event_loop);") < waits.find("bar.follow(app.bar_shows());"));
    }

    /// B574: "Open with" on a deck's file ended the program with words for a terminal that nobody had open.
    #[test]
    fn a_file_it_is_opened_with_is_taken_in_and_said_where_it_is_open_already() {
        let words = |words: &[&str]| super::asked(words.iter().map(std::ffi::OsString::from));
        let deck = "C:\\Users\\Zo\u{eb} M\u{fc}ller\\My deck.ydk";
        assert!(matches!(words(&[deck]), Some((builder::Source::Own, Some(file))) if file.as_os_str() == deck));
        assert!(matches!(words(&[]), Some((builder::Source::Own, None))));
        assert!(matches!(words(&["--scene", "x"]), Some((builder::Source::Scene(of), None)) if of == "x"));
        assert!(
            matches!(words(&["a.ydk", "b.ydk"]), Some((builder::Source::Own, Some(file))) if file.as_os_str() == "a.ydk")
        );
        for none in [&["--scene"][..], &["--unknown"], &["a.ydk", "--unknown"]] {
            assert!(words(none).is_none(), "{none:?}");
        }
        let said = super::still_open(Some(std::path::Path::new("decks/\u{65e5}\u{672c}.ydk")));
        assert!(said.ends_with("Drop \u{65e5}\u{672c}.ydk on it to open it there."), "{said}");
        assert!(!super::still_open(None).contains("Drop"));
        // And the app takes it in as one that is let fall on its window.
        assert_eq!(own().matches("app.dropped(&file);").count(), 1);
    }

    #[test]
    fn the_window_tells_the_host_what_it_hears() {
        for line in [
            "WindowEvent::Focused(focused) => {\n                // A button let go of over another window is never told to this one.\n                if !focused {\n                    self.host.composes(\"\");\n                    self.dispatch(Input::Lost);\n                }\n                self.host.set_focused(focused);",
            "let hidden = self.covered || down || size.0 == 0 || size.1 == 0;\n        if hidden {\n            shown.loses();\n        }\n        self.host.set_hidden(hidden);",
            "ScaleFactorChanged { .. } => {\n                self.shown.as_mut().into_iter().for_each(Shown::loses);",
            "WindowEvent::Occluded(hidden) => {\n                self.covered = hidden;\n                self.follow_hidden();",
            "self.again |= self.host.guard(guard, &memory);\n                }\n                self.host.quiet();",
            "host.app.load = Some(Arc::new(load::read));",
            "self.again |= self.host.start_again(guard, memory::read);",
            "if preview.app.is_some_and(|app| app.again) && !launch::a_script_waits() {",
            "operator.follow(&mut self.host);",
            // An input method: let in where a field has the keys, its words drawn and then typed, and its keys its own.
            "if self.writes.is_some() {\n                shown.window.set_ime_allowed(false);\n            }\n            if writes.is_some() {\n                shown.window.set_ime_allowed(true);",
            "if phone.measure() {\n                phone.follow_writing();",
            "WindowEvent::Ime(Ime::Preedit(words, _)) => self.made(|host| host.composes(&words)),",
            "WindowEvent::Ime(Ime::Commit(words)) => self.made(|host| host.composed(&words)),",
            "if event.state == ElementState::Pressed && self.host.is_making() => {}",
            // What hears and speaks, for the pages.
            "\n    let ears = sounding(app);\n",
            // The same models and the same Whisper hear a course's video.
            "study::Desk::new(root, secrets.clone(), VERSION, ears)",
            // A key held to speak ends as it comes up, whether the hand or the system let go of it.
            "if event.state == ElementState::Released => {\n                if let Some(name) = keys::name(event.physical_key) {\n                    self.dispatch(Input::LetGo(Some(name)));",
            // The phone's preview is covered or not by itself.
            "std::mem::swap(&mut self.covered, &mut beside.covered);",
            "self.in_preview(|phone| {\n            phone.follow_hidden();",
        ] {
            assert_eq!(own().matches(line).count(), 1, "{line}");
        }
    }

    /// What stands in `folder`, and how large each is.
    fn stands(folder: &std::path::Path) -> Vec<(std::ffi::OsString, u64)> {
        let all = std::fs::read_dir(folder).expect("a folder").map(|one| one.expect("one"));
        let mut all: Vec<_> = all.map(|one| (one.file_name(), one.metadata().expect("its size").len())).collect();
        all.sort();
        all
    }

    /// The app itself does not start over a library that is in another program's hands, a newer app's, or does not read; it says
    /// why, and leaves the folder as it was. The preview starts, on an empty builder that says it keeps nothing.
    #[test]
    fn a_library_that_will_not_open_stops_the_app_and_not_the_preview() {
        for (what, says) in
            [("busy", "Another program has it open."), ("newer", "saved by a newer version"), ("no file", "It says: ")]
        {
            let dir = tempfile::tempdir().expect("a folder");
            let folder = dir.path().join("data");
            let root = DataRoot::open_at(&folder).expect("a data folder");
            // Nobody waits here: it is told as it is.
            let refused = |switched| super::refused(switched, &root, |why| Err(Some(why)));
            assert_eq!(refused(true), Ok(()), "somebody new");
            let library = neue_store::open(&root).expect("made");
            assert_eq!(refused(true), Ok(()), "one that opens");
            let holds = match what {
                "busy" => {
                    library.execute_batch("BEGIN EXCLUSIVE").expect("held");
                    Some(library)
                }
                "newer" => {
                    library.pragma_update(None, "user_version", 99).expect("a later app's");
                    None
                }
                _ => {
                    drop(library);
                    let file = root.file_path(neue_store::FILE).expect("its place");
                    std::fs::remove_file(&file).expect("gone");
                    std::fs::create_dir(&file).expect("what is no file");
                    None
                }
            };
            let before = stands(&folder);
            let why = refused(true).expect_err("stopped").expect("why");
            assert!(why.starts_with("Your library could not be opened, and nothing was changed. "), "{why}");
            assert!(why.contains(says), "{what}: {why}");
            assert_eq!(stands(&folder), before, "{what}: nothing was written");
            // The preview.
            assert_eq!(refused(false), Ok(()));
            // Only one in another program's hands is waited for: let go of it opens, and closed over it nothing is said.
            if what == "busy" {
                assert_eq!(super::refused(true, &root, |_| Ok(())), Ok(()));
                assert_eq!(super::refused(true, &root, |_| Err(None)), Err(None));
            } else {
                assert!(super::refused(true, &root, |_| panic!("{what}: waited for")).is_err());
            }
            let loaded = builder::own(Ok(&root));
            assert!(loaded.app.library.is_none(), "{what}: nothing is kept");
            assert_eq!(super::unkept(false, &loaded), None, "{what}: and it opens");
            assert!(
                super::unkept(true, &loaded).is_some_and(|why| why.starts_with("Your library could not be opened. "))
            );
            drop(holds);
        }
        // Damaged, it is set aside and a new one opened, in the app as in the preview (B519).
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        root.write(neue_store::FILE, &[0xA5; 8192]).expect("not a database");
        assert_eq!(super::refused(true, &root, |why| Err(Some(why))), Ok(()));
        assert_eq!(super::unkept(true, &builder::own(Ok(&root))), None);
    }

    /// Before the folder is held, the first start's copy, the log and the window.
    #[test]
    fn the_library_is_asked_before_anything_is_written() {
        let of = |name: &str| {
            let of = own().split(&format!("\nfn {name}(")).nth(1).and_then(|of| of.split("\n}\n").next());
            of.unwrap_or_else(|| panic!("{name}"))
        };
        let in_order = |name: &str, lines: &[&str]| {
            let at = |line: &str| of(name).find(line).unwrap_or_else(|| panic!("{name}: {line}"));
            assert!(lines.windows(2).all(|two| at(two[0]) < at(two[1])), "{name}");
        };
        // Whose window is open is asked first.
        in_order(
            "holds",
            &["second::open_already(root, VERSION", "over_no_library(root, early)", "second::take(root, OTHER_WAIT"],
        );
        // On a share, a library that is opened may be written to.
        in_order(
            "holds_there",
            &[
                "second::take(root, share::WAITS",
                "share::opens(root, by_itself, early)",
                "over_no_library(root, early)",
            ],
        );
        in_order(
            "run",
            &[
                "holds(root, handed, early)",
                "waiting::begin(root, VERSION, &mut early)",
                "crashes::begun(root",
                "run_app_on_demand(",
            ],
        );
        let hosted = own().split("\nfn hosted(").nth(1).expect("it is hosted");
        assert!(hosted.find("unkept(neue_core::edition::SWITCHED, &loaded)") < hosted.find("Host::new("));
    }

    #[test]
    fn only_the_persons_quit_is_written_down() {
        let exiting = own().split("    fn exiting(").nth(1).expect("it ends");
        let (before, after) = exiting.split_once("crashes::quitting();").expect("it says so");
        assert!(before.contains("if !(again || self.stopped || self.failed) {") && after.contains("app.closing();"));
        assert!(own().contains("self.stopped = true;\n            event_loop.exit();"));
        assert_eq!(own().matches("crashes::quitting()").count(), 1);
    }

    /// B1087. It is told once: what keeps Neue running would bring the same words back for ever.
    #[test]
    fn a_start_that_was_refused_is_a_quit_and_a_damaged_library_is_named_with_the_way_on() {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = dir.path().join("data");
        std::fs::create_dir(&folder).expect("made");
        let root = neue_profile::DataRoot::open_taken_at(&folder).expect("the folder");
        let said = super::unkept_copy(Some(&root), &super::Stops::Damaged("made up".into()));
        // By its own path: the way here may go by a short name, or a link.
        let library = root.file_path(neue_store::check::DATABASE).expect("a path");
        assert!(
            library.ends_with("data/kai_master_tool.db") && said.contains(&library.display().to_string()),
            "{said}"
        );
        assert!(said.contains("Do not delete it") && said.contains("Backups & restore"), "{said}");
        let open = super::unkept_copy(Some(&root), &super::Stops::Open);
        assert!(open == super::Stops::Open.to_string() && !open.contains("move"), "{open}");
        // Both ends of a start over a folder that is there go through it, and a folder that is away is left away.
        assert_eq!(own().matches("return stopped_over(before.as_ref(), ").count(), 1);
        // One of them on a share, which a person began.
        assert_eq!(own().matches("stopped_over(Some(root), &why)").count(), 2);
        assert_eq!(own().matches("system::say(TITLE, &why);\n        crashes::was_told();").count(), 1);
        assert!(own().contains("neue_store::start::is_there(root).is_ok()) {\n        crashes::quit(root);"));
    }

    #[test]
    fn the_keys_have_one_store() {
        // Two stores on one folder each read the file and write it whole: a key kept through one could be lost to the other.
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let files = std::fs::read_dir(here).expect("the sources").map(|file| file.expect("a file").path());
        let of = |text: &str| {
            text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default().matches("Secrets::new(").count()
        };
        // A file of tests makes stores of its own, on folders of its own.
        let files = files.filter(|path| !path.to_string_lossy().ends_with("_tests.rs"));
        let made: usize = files.filter_map(|path| std::fs::read_to_string(path).ok()).map(|text| of(&text)).sum();
        assert_eq!(made, 1);
    }

    #[test]
    fn closing_keeps_what_is_owed_and_shuts_the_door() {
        let closing = own().split("    fn closing(&mut self) {\n").nth(1).expect("it closes");
        let closing = closing.split("\n    }\n").next().expect("its end");
        // The deck and the settings first, whatever else may stand. The Lounge is closed then, and what runs is stopped: whatever they keep is owed like
        // anything else.
        assert!(
            closing.starts_with("        let last = self.host.last.clone();\n")
                && closing.contains("last.at(\"the Lounge\");\n        neue_pages::lounge::center::shut("),
            "{closing}"
        );
        let exiting = own().split("    fn exiting(").nth(1).expect("it ends");
        let at = |what: &str| exiting.find(what).expect("it is there");
        assert!(at("last_resort::begin();") < at("keeps_first();") && at("keeps_first();") < at("quitting();"));
        let (before, after) = closing.split_once("self.host.closing();").expect("what is owed is kept");
        for shut in ["study::shut(", "browser::close_all(", "lab::shut(", "seminars::shut(", "hands::shut("] {
            assert!(before.contains(shut) && !after.contains(shut), "{shut}: {closing}");
        }
        assert!(after.contains("operator.close();"), "{closing}");
        assert!(
            exiting.contains("            app.closing();\n        }\n        if let Some(stopped) = stopped {"),
            "whichever way it ends"
        );
    }

    #[test]
    fn the_usage_names_the_program_that_was_started() {
        for (first, name) in [("/opt/neue/NeueMasterTool", "NeueMasterTool"), ("neue-preview.exe", "neue-preview")] {
            assert_eq!(super::called(Some(first.as_ref())), name);
        }
        assert_eq!(super::called(None), neue_core::edition::THIS.agent);
    }
}
