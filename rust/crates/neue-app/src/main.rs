//! Neue (Rust preview) (`docs/rust/R3.md`): the app's window, showing the builder page at the window's size and scale,
//! from the preview's own pool and deck, or from a made-up scene with `--scene <folder>`. Everything that can be tested
//! without a screen lives in the kit and the pages, so this file only opens the window, passes its pointer and keys to
//! the builder's hands ([`neue_pages::desk`], the same dispatch the tests play scripts through), draws a frame when
//! something changed, and saves the deck as Kotlin's Auto save does.

mod builder;
mod keys;
mod pointer;
mod pool;

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{BuilderState, Frame, page};
use neue_pages::cursor;
use neue_pages::desk::{Button, Desk, Input, Outcome, View};
use neue_pages::faces::Faces;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowId};

/// The window's title: the preview's own name, never the Kotlin app's.
const TITLE: &str = "Neue (Rust preview)";

/// Auto save (kai, 1.0.18): a changed deck is saved this long after the last change.
const AUTO_SAVE: Duration = Duration::from_millis(1_500);

/// How often a held press is looked at, for a hold.
const HOLD_TICK: Duration = Duration::from_millis(50);

/// The window and what draws into it, once the system has given one.
struct Shown {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

/// The page as last laid out, for drawing and for finding what the pointer is over.
struct Laid {
    placed: Placed,
    frame: Frame,
    kit: Kit,
    size: (u32, u32),
}

struct App {
    fonts: Fonts,
    shown: Option<Shown>,
    /// The pool's last words, said in the title until the builder has a place for them.
    pool: String,
    /// Where the builder's cards come from.
    source: builder::Source,
    /// The builder's state and its cards' pictures.
    state: BuilderState,
    faces: Faces,
    /// Where the deck is saved: the preview's own library; none for a scene.
    store: Option<builder::Store>,
    /// The builder's hands.
    desk: Desk,
    /// The page as last laid out; none once something changed.
    laid: Option<Laid>,
    /// When a changed deck is next saved.
    save_at: Option<Instant>,
    /// The modifiers held now.
    modifiers: ModifiersState,
    /// When the app started: the hands' clock.
    started: Instant,
    /// Whether every input is said on the terminal.
    trace: bool,
}

impl App {
    /// The page laid out at the window's size in pixels and its scale, unless it is laid out already.
    fn lay_out(&mut self) -> Option<&Laid> {
        let shown = self.shown.as_ref()?;
        let size = shown.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return None;
        }
        if self.laid.as_ref().is_some_and(|laid| laid.size != (size.width, size.height)) {
            self.laid = None;
        }
        if self.laid.is_none() {
            let density = shown.window.scale_factor() as f32;
            let kit = Kit::new(self.fonts.clone(), *tokens().colors(Look::Light, false), density);
            let (width, height) = (size.width as i32, size.height as i32);
            let placed =
                measure(&page(&kit, &self.state, &self.faces, width, height), Constraints::fixed(width, height));
            let frame = Frame::of(&self.state, width, height, density);
            self.laid = Some(Laid { placed, frame, kit, size: (size.width, size.height) });
        }
        self.laid.as_ref()
    }

    /// One frame: the page as laid out, drawn on the CPU, then handed over.
    fn draw(&mut self) {
        if self.lay_out().is_none() {
            return;
        }
        let (Some(shown), Some(laid)) = (&mut self.shown, &mut self.laid) else { return };
        let (width, height) = laid.size;
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else { return };
        if shown.surface.resize(w, h).is_err() {
            return;
        }
        let info = ImageInfo::new((width as i32, height as i32), ColorType::BGRA8888, AlphaType::Premul, None);
        let Some(mut canvas) = surfaces::raster(&info, None, None) else { return };
        neue_kit::grounds::page(canvas.canvas(), laid.kit.colors.paper);
        laid.placed.paint(canvas.canvas());
        // The cursor's caption over everything; the triangle is the system's own pointer.
        if let Some(caption) = &self.desk.caption {
            cursor::draw_caption(canvas.canvas(), &laid.kit, caption, (width as i32, height as i32));
        }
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

    /// One input to the builder's hands, against the page as it is drawn; then the page laid out again and drawn if it
    /// changed, and the deck's save put off until the edits stop.
    fn dispatch(&mut self, input: Input<'_>) -> Outcome {
        let time = i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX);
        if self.lay_out().is_none() {
            return Outcome::default();
        }
        let Some(laid) = &self.laid else { return Outcome::default() };
        let outcome =
            self.desk.dispatch(&mut self.state, &View { page: &laid.placed, frame: &laid.frame }, input, time);
        // `NEUE_PREVIEW_TRACE=1`: every input but a move, and what it did, said on the terminal.
        if self.trace && !matches!(input, Input::Moved(..) | Input::Tick) {
            eprintln!("{TITLE}: {input:?} -> {outcome:?}");
        }
        if outcome.redraw {
            self.laid = None;
            // The card under a pointer that did not move, once the page is laid out again.
            if self.lay_out().is_some()
                && let Some(laid) = &self.laid
                && self.desk.settle(&mut self.state, &View { page: &laid.placed, frame: &laid.frame })
            {
                self.laid = None;
            }
            if let Some(shown) = &self.shown {
                shown.window.request_redraw();
            }
        }
        if outcome.edited && self.store.is_some() && self.state.prefs.auto_save {
            self.save_at = Some(Instant::now() + AUTO_SAVE);
        }
        if outcome.save {
            self.save();
        }
        outcome
    }

    /// The deck saved to the preview's own library, when it has changed: never a scene's, and never an empty deck that
    /// was never saved, or starting afresh would put an empty one in the library.
    fn save(&mut self) {
        self.save_at = None;
        let Some(store) = &self.store else { return };
        if !self.state.dirty || (self.state.deck_id.is_none() && self.state.deck.total_cards() == 0) {
            return;
        }
        match store.save(&mut self.state) {
            Ok(()) => {
                self.laid = None;
                if let Some(shown) = &self.shown {
                    shown.window.request_redraw();
                }
            }
            Err(why) => eprintln!("{TITLE}: the deck was not saved: {why}"),
        }
    }

    /// The triangle, at the window's scale, as the system's own pointer over the window (`CursorImages`): the page
    /// draws only its caption, so a pointer crossing a still page asks for no frame. Where the system cannot take one,
    /// its own arrow stays.
    fn wear_triangle(&self, event_loop: &ActiveEventLoop) {
        let Some(shown) = &self.shown else { return };
        let kit =
            Kit::new(self.fonts.clone(), *tokens().colors(Look::Light, false), shown.window.scale_factor() as f32);
        if let Some(image) = cursor::triangle_image(&kit) {
            pointer::wear(&shown.window, event_loop, image);
        }
    }

    /// The pointer's place now, for a button that went down or up.
    fn pointer(&self) -> Option<(f32, f32)> {
        self.desk.pointer()
    }
}

impl ApplicationHandler<pool::PoolEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shown.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(self.title())
            .with_inner_size(winit::dpi::LogicalSize::new(1600.0, 900.0));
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
                // What Auto save still owes is written before the window goes.
                self.save();
                event_loop.exit();
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if matches!(event, WindowEvent::ScaleFactorChanged { .. }) {
                    self.wear_triangle(event_loop);
                }
                self.laid = None;
                if let Some(shown) = &self.shown {
                    shown.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => {
                self.dispatch(Input::Moved(position.x as f32, position.y as f32));
            }
            WindowEvent::CursorLeft { .. } => {
                self.dispatch(Input::Left);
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
                // Control and Command are folded together, as the shortcut table is written.
                let ctrl = m.control_key() || m.super_key();
                let handled = keys::name(event.physical_key)
                    .is_some_and(|name| self.dispatch(Input::Key(name, ctrl, m.shift_key(), m.alt_key())).handled);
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
        if self.desk.pressing() {
            self.dispatch(Input::Tick);
        }
        if self.save_at.is_some_and(|at| Instant::now() >= at) {
            self.save();
        }
        // Asleep until something happens, but for a press held for a hold or a save that is owed.
        let tick = self.desk.pressing().then(|| Instant::now() + HOLD_TICK);
        match tick.into_iter().chain(self.save_at).min() {
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: pool::PoolEvent) {
        let done = matches!(event, pool::PoolEvent::Done(_));
        let (pool::PoolEvent::Step(words) | pool::PoolEvent::Done(words)) = event;
        self.pool = words;
        // The pool brought up to date is the builder's, unless it shows a scene.
        if done
            && matches!(self.source, builder::Source::Own)
            && let Err(why) = builder::reload_pool(&mut self.state)
        {
            eprintln!("{TITLE}: the card pool: {why}");
        }
        self.laid = None;
        if let Some(shown) = &self.shown {
            shown.window.set_title(&self.title());
            shown.window.request_redraw();
        }
    }
}

impl App {
    /// The window's title, with the pool's words beside the name while there are any.
    fn title(&self) -> String {
        if self.pool.is_empty() { TITLE.to_string() } else { format!("{TITLE} \u{b7} {}", self.pool) }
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
    let (state, faces, store) = match builder::load(&source) {
        Ok(loaded) => loaded,
        Err(why) => {
            eprintln!("{TITLE}: the builder could not be read: {why}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let Ok(event_loop) = EventLoop::<pool::PoolEvent>::with_user_event().build() else {
        eprintln!("{TITLE}: this system has no window to open");
        return std::process::ExitCode::FAILURE;
    };
    let proxy: EventLoopProxy<pool::PoolEvent> = event_loop.create_proxy();
    // A scene is drawn from its own files: the network is not asked.
    if matches!(source, builder::Source::Own) {
        start_pool(proxy);
    }
    let mut app = App {
        fonts,
        shown: None,
        pool: String::new(),
        source,
        state,
        faces,
        store,
        desk: Desk::new(),
        laid: None,
        save_at: None,
        modifiers: ModifiersState::empty(),
        started: Instant::now(),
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
fn start_pool(proxy: EventLoopProxy<pool::PoolEvent>) {
    pool::start(move |event| {
        if let pool::PoolEvent::Done(words) = &event {
            eprintln!("{TITLE}: the card pool: {words}");
        }
        // The window may have closed; then there is no one to tell.
        let _ = proxy.send_event(event);
    });
}
