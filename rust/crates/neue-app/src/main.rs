//! Neue (Rust preview) (`docs/rust/R3.md`): the app's window, showing the builder page at the window's size and scale,
//! from the preview's own pool and deck, or from a made-up scene with `--scene <folder>`. Everything that can be tested
//! without a screen lives in the kit and the pages, so this file only opens the window, draws frames into it and
//! passes its events on.

mod builder;
mod pool;

use std::num::NonZeroU32;
use std::rc::Rc;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{BuilderState, page};
use neue_pages::faces::Faces;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

/// The window's title: the preview's own name, never the Kotlin app's.
const TITLE: &str = "Neue (Rust preview)";

/// The window and what draws into it, once the system has given one.
struct Shown {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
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
}

impl App {
    /// One frame: the page laid out at the window's size in pixels and its scale, drawn on the CPU, then handed over.
    fn draw(&mut self) {
        let Some(shown) = &mut self.shown else { return };
        let size = shown.window.inner_size();
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        if shown.surface.resize(width, height).is_err() {
            return;
        }
        let density = shown.window.scale_factor() as f32;
        let kit = Kit::new(self.fonts.clone(), *tokens().colors(Look::Light, false), density);
        let (width, height) = (size.width as i32, size.height as i32);
        let mut placed =
            measure(&page(&kit, &self.state, &self.faces, width, height), Constraints::fixed(width, height));
        let info =
            ImageInfo::new((size.width as i32, size.height as i32), ColorType::BGRA8888, AlphaType::Premul, None);
        let Some(mut canvas) = surfaces::raster(&info, None, None) else { return };
        neue_kit::grounds::page(canvas.canvas(), kit.colors.paper);
        placed.paint(canvas.canvas());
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
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(shown) = &self.shown {
                    shown.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.draw(),
            _ => {}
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
    let fonts = match Fonts::new() {
        Ok(fonts) => fonts,
        Err(why) => {
            eprintln!("{TITLE}: the fonts did not load: {why}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let source = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => builder::Source::Own,
        [flag, folder] if flag == "--scene" => builder::Source::Scene(folder.clone()),
        _ => {
            eprintln!("usage: neue-preview [--scene <folder>]");
            return std::process::ExitCode::FAILURE;
        }
    };
    let (state, faces) = match builder::load(&source) {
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
    let mut app = App { fonts, shown: None, pool: String::new(), source, state, faces };
    match event_loop.run_app(&mut app) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{TITLE}: {why}");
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
