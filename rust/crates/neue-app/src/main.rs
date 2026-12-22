//! Neue (Rust preview) (`docs/rust/R3.md`): the app's window, showing the builder page at the window's size and scale,
//! from the preview's own pool and deck, or from a made-up scene with `--scene <folder>`. Everything that can be tested
//! without a screen lives in the kit, the pages and the host ([`neue_host`], which Android's activity hosts too), so this
//! file only opens the window, passes its pointer, wheel and keys to the builder's hands ([`neue_pages::desk`], the same
//! dispatch the tests play scripts through), draws a frame when something changed, and fetches the pictures of the
//! cards it draws.

mod keys;
mod pictures;
mod pointer;
mod pool;

use std::num::NonZeroU32;
use std::rc::Rc;

use neue_host::Host;
use neue_host::builder;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::tokens::{Look, tokens};
use neue_pages::cursor;
use neue_pages::desk::{Button, Input, Outcome, Wheel, WheelSystem};
use neue_pages::menus::Ask;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowId};

/// The window's title: the preview's own name, never the Kotlin app's.
const TITLE: &str = "Neue (Rust preview)";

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

/// What the window hears from its other threads.
enum AppEvent {
    /// The card pool's.
    Pool(pool::PoolEvent),
    /// The pictures'.
    Picture(pictures::PictureEvent),
    /// A page's own thread's: the page reads what it has on the tick that follows (`Host::tick`).
    Woken,
}

/// The window and what draws into it, once the system has given one.
struct Shown {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

struct App {
    fonts: Fonts,
    shown: Option<Shown>,
    /// The look and the scale the triangle was last drawn in.
    worn: Option<(Look, bool, f32)>,
    /// Where the builder's cards come from.
    source: builder::Source,
    /// The builder, hosted.
    host: Host,
    /// The modifiers held now.
    modifiers: ModifiersState,
    /// Whether every input is said on the terminal.
    trace: bool,
}

impl App {
    /// The host told the window's size and scale now, as the page is laid out against them.
    fn measure(&mut self) -> bool {
        let Some(shown) = &self.shown else { return false };
        let size = shown.window.inner_size();
        self.host.set_window(size.width, size.height, shown.window.scale_factor() as f32);
        true
    }

    /// A frame asked for when something drawn changed.
    fn ask_frame(&mut self) {
        if self.host.take_redraw()
            && let Some(shown) = &self.shown
        {
            shown.window.request_redraw();
        }
    }

    /// One frame: the page as laid out, drawn on the CPU, then handed over.
    fn draw(&mut self) {
        if !self.measure() || self.host.lay_out().is_none() {
            return;
        }
        let (Some(shown), Some(laid)) = (&mut self.shown, self.host.laid()) else { return };
        let (width, height) = laid.size;
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else { return };
        if shown.surface.resize(w, h).is_err() {
            return;
        }
        let info = ImageInfo::new((width as i32, height as i32), ColorType::BGRA8888, AlphaType::Premul, None);
        let Some(mut canvas) = surfaces::raster(&info, None, None) else { return };
        self.host.paint(canvas.canvas());
        let Ok(mut buffer) = shown.surface.buffer_mut() else { return };
        if let Some(pixels) = canvas.peek_pixels()
            && let Some(bytes) = pixels.bytes()
        {
            // BGRA in memory is 0xAARRGGBB as a little-endian word; softbuffer takes 0x00RRGGBB.
            for (out, px) in buffer.iter_mut().zip(bytes.chunks_exact(4)) {
                *out = u32::from_le_bytes([px[0], px[1], px[2], px[3]]) & 0x00ff_ffff;
            }
        }
        let _ = buffer.present();
    }

    /// A file is held over the window, or no longer is.
    fn dropping(&mut self, dropping: bool) {
        if std::mem::replace(&mut self.host.app.dropping, dropping) != dropping {
            self.host.invalidate();
        }
    }

    /// A file dropped on the window: a deck, or a picture for a card. One too large to be either is not read.
    fn dropped(&mut self, path: &std::path::Path) {
        const MOST: u64 = 64 * 1024 * 1024;
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let read = std::fs::metadata(path).ok().filter(|file| file.is_file() && file.len() <= MOST);
        if let Some(bytes) = read.and_then(|_| std::fs::read(path).ok()) {
            self.host.app.given(&name, &bytes);
        } else {
            self.host.app.dropping = false;
            self.host.app.note(format!("{name} could not be read"));
        }
        self.host.invalidate();
        self.host.edited(Outcome { edited: self.host.app.builder.dirty, ..Outcome::default() });
    }

    /// One input to the builder's hands, against the page as it is drawn; then a frame asked for if it changed.
    fn dispatch(&mut self, input: Input<'_>) -> Outcome {
        if !self.measure() {
            return Outcome::default();
        }
        let outcome = self.host.dispatch(input);
        // `NEUE_PREVIEW_TRACE=1`: every input but a move, and what it did, said on the terminal.
        if self.trace && !matches!(input, Input::Moved(..) | Input::Tick) {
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
        let scale = shown.window.scale_factor() as f32 * self.host.app.settings().scale;
        if self.worn == Some((look, high, scale)) {
            return;
        }
        self.worn = Some((look, high, scale));
        let kit = Kit::new(self.fonts.clone(), *tokens().colors(look, high), scale);
        if let Some(image) = cursor::triangle_image(&kit) {
            pointer::wear(&shown.window, event_loop, image);
        }
    }

    /// The pointer's place now, for a button that went down or up.
    fn pointer(&self) -> Option<(f32, f32)> {
        self.host.shell.pointer()
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shown.is_some() {
            return;
        }
        let attributes =
            Window::default_attributes().with_title(TITLE).with_inner_size(winit::dpi::LogicalSize::new(1600.0, 900.0));
        let Ok(window) = event_loop.create_window(attributes) else {
            event_loop.exit();
            return;
        };
        let window = Rc::new(window);
        let Ok(context) = softbuffer::Context::new(window.clone()) else {
            event_loop.exit();
            return;
        };
        let Ok(surface) = softbuffer::Surface::new(&context, window.clone()) else {
            event_loop.exit();
            return;
        };
        self.shown = Some(Shown { window, surface });
        self.wear_triangle(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                // As Kotlin's desktop closes (`Main.kt:428-434`, `NeueEffects.kt:178-186`): it writes its settings, the
                // Prep page, the duel, the slides and the seminar, and not the deck. A change made within Auto save's
                // second and a half of the close is not saved, there as here; only the APK saves a changed deck as it
                // leaves the screen (`MainActivity.kt:472`).
                self.host.keep_settings();
                event_loop.exit();
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.host.invalidate();
                self.ask_frame();
            }
            WindowEvent::Focused(focused) => self.host.set_focused(focused),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => {
                self.dispatch(Input::Moved(position.x as f32, position.y as f32));
            }
            WindowEvent::HoveredFile(_) => self.dropping(true),
            WindowEvent::HoveredFileCancelled => self.dropping(false),
            WindowEvent::DroppedFile(path) => self.dropped(&path),
            WindowEvent::CursorLeft { .. } => {
                self.dispatch(Input::Left);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    // winit's lines are up the page for a positive turn, AWT's down: the sign turned, and a turn across
                    // (the Mac's Shift and wheel, a tilted wheel) taken as Compose takes it (`scrollDelta.y` else `.x`).
                    MouseScrollDelta::LineDelta(x, y) => -(if y == 0.0 { x } else { y }),
                    // A touchpad's pixels, as notches of the Mac's 10 dp, so the Mac scrolls the pixels it was given.
                    MouseScrollDelta::PixelDelta(at) => {
                        let scale = self.shown.as_ref().map_or(1.0, |shown| shown.window.scale_factor());
                        (-(if at.y == 0.0 { at.x } else { at.y }) / (10.0 * scale)) as f32
                    }
                };
                let (system, lines) = WHEEL;
                let shift = self.modifiers.shift_key();
                self.dispatch(Input::Wheel(Wheel { notches, shift, system, lines }));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => Button::Primary,
                    MouseButton::Right => Button::Secondary,
                    _ => return,
                };
                let Some((x, y)) = self.pointer() else { return };
                let shift = self.modifiers.shift_key();
                self.dispatch(match state {
                    ElementState::Pressed => Input::Pressed(x, y, button, shift),
                    ElementState::Released => Input::Released(x, y, button),
                });
            }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => {
                if self.trace {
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
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Asleep until something happens, but for a press held for a hold, a note that is to go or a save that is owed.
        let next = if self.measure() { self.host.tick() } else { None };
        for asked in self.host.take_window_asks() {
            // A desk's file dialogs and its clipboard need a library that is not one of ours yet: what is written out goes
            // to the preview's own folder, and a file is brought in by dropping it on the window.
            match asked {
                Ask::Keep { name, text } => self.host.export(&name, text.as_bytes()),
                Ask::KeepPicture { name, png, .. } => self.host.export(&name, &png),
                Ask::ImportFile | Ask::ChoosePicture => {
                    self.host.app.note("Drop the file on the window: the preview has no file dialog yet");
                }
                Ask::Copy { .. } => self.host.app.missing("Copying a deck"),
                Ask::PastePicture => self.host.app.missing("Pasting a picture"),
                _ => self.host.app.missing("Reading a deck's code"),
            }
            self.host.invalidate();
        }
        // The look or the size may be another since the last event.
        self.wear_triangle(event_loop);
        self.ask_frame();
        match next {
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: AppEvent) {
        let event = match event {
            AppEvent::Woken => return,
            AppEvent::Pool(event) => event,
            AppEvent::Picture(picture) => {
                // A picture landed, or failed: the page is laid out again with it, and drawn.
                match picture {
                    pictures::PictureEvent::Arrived(passcode, image) => self.host.picture(passcode, Some(image)),
                    pictures::PictureEvent::Failed(passcode) => self.host.picture(passcode, None),
                }
                self.ask_frame();
                return;
            }
        };
        match event {
            pool::PoolEvent::Step(step) => self.host.pool_step(&step),
            pool::PoolEvent::Done(ended) => {
                // The pool brought up to date is the builder's, unless it shows a scene.
                if ended.changed
                    && matches!(self.source, builder::Source::Own)
                    && let Err(why) = builder::reload_pool(&mut self.host.app.builder)
                {
                    eprintln!("{TITLE}: the card pool: {why}");
                }
                self.host.pool_ended(&ended);
            }
        }
        self.ask_frame();
    }
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // §3's check on a copy of a data folder (`docs/rust/R2.md`), carried by the installed preview so kai can run it
    // without building anything: no window, no fonts, the same words as `cargo xtask copy-check`.
    if let [flag, folder] = args.as_slice()
        && flag == "--copy-check"
    {
        return copy_check(folder);
    }
    let fonts = match Fonts::new() {
        Ok(fonts) => fonts,
        Err(why) => {
            eprintln!("{TITLE}: the fonts did not load: {why}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let source = match args.as_slice() {
        [] => builder::Source::Own,
        [flag, folder] if flag == "--scene" => builder::Source::Scene(folder.clone()),
        _ => {
            eprintln!("usage: neue-preview [--scene <folder> | --copy-check <a copy of a data folder>]");
            return std::process::ExitCode::FAILURE;
        }
    };
    let loaded = match builder::load(&source) {
        Ok(loaded) => loaded,
        Err(why) => {
            eprintln!("{TITLE}: the builder could not be read: {why}");
            return std::process::ExitCode::FAILURE;
        }
    };
    if let Some(said) = &loaded.said {
        eprintln!("{said}");
    }
    let Ok(event_loop) = EventLoop::<AppEvent>::with_user_event().build() else {
        eprintln!("{TITLE}: this system has no window to open");
        return std::process::ExitCode::FAILURE;
    };
    let proxy: EventLoopProxy<AppEvent> = event_loop.create_proxy();
    let waking = std::sync::Mutex::new(proxy.clone());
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
    if own {
        start_pool(proxy);
    }
    let say = Box::new(|words: &str| eprintln!("{TITLE}: {words}"));
    let mut host = Host::new(fonts.clone(), loaded, pictures, say);
    host.app.version = env!("CARGO_PKG_VERSION").to_string();
    host.app.waker.bind(move || {
        // The window may have closed; then there is no one to wake.
        let _ = waking.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_event(AppEvent::Woken);
    });
    let mut app = App {
        fonts,
        shown: None,
        worn: None,
        source,
        host,
        modifiers: ModifiersState::empty(),
        trace: std::env::var_os("NEUE_PREVIEW_TRACE").is_some(),
    };
    match event_loop.run_app(&mut app) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{TITLE}: {why}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// The copy check on `folder`, its lines printed, passing or not.
fn copy_check(folder: &str) -> std::process::ExitCode {
    match neue_store::check::verdict(std::path::Path::new(folder)) {
        Ok(said) => {
            for line in said {
                println!("{line}");
            }
            std::process::ExitCode::SUCCESS
        }
        Err(said) => {
            for line in said {
                eprintln!("{line}");
            }
            std::process::ExitCode::FAILURE
        }
    }
}

/// The pool brought up to date on a thread of its own, each step told to the window.
fn start_pool(proxy: EventLoopProxy<AppEvent>) {
    pool::start(move |event| {
        if let pool::PoolEvent::Done(ended) = &event {
            eprintln!("{TITLE}: the card pool: {}", ended.said);
        }
        // The window may have closed; then there is no one to tell.
        let _ = proxy.send_event(AppEvent::Pool(event));
    });
}
