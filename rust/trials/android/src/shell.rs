//! The Android shell: GameActivity hands `android_main` its app, winit runs the event loop on it, glutin makes a GLES
//! context through EGL, and Skia draws the scene on the window's surface. The surface goes when the activity goes to
//! the background and a new one is made when it comes back; the context, Skia's context and everything typed stay.
//!
//! Text comes two ways and both are kept apart, so the trial shows which one Android used: key events with text
//! (winit's `KeyboardInput`), and the input method's own state (GameTextInput), which winit 0.30 drops as an unknown
//! event and is read here from `AndroidApp::text_input_state` after each batch of events.

use std::ffi::{CStr, CString, c_char};
use std::num::NonZeroU32;

use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, PossiblyCurrentGlContext,
    Version,
};
use glutin::display::{Display, DisplayApiPreference, GlDisplay};
use glutin::surface::{GlSurface, Surface as GlSurfaceOf, SurfaceAttributesBuilder, WindowSurface};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use skia_safe::gpu::gl::{Format, FramebufferInfo, Interface};
use skia_safe::gpu::{self, DirectContext, SurfaceOrigin, backend_render_targets, direct_contexts};
use skia_safe::{AlphaType, Color, ColorType, FontMgr, ImageInfo, Surface};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::input::{ImeOptions, InputType, TextInputAction};
use winit::window::{Window, WindowId};

use crate::logcat::{self, FRAME, IME, KEY, LIFE, START, SURFACE, TOUCH, say};
use crate::scene::{self, Hit, Ime, Kit, State, Touch};

/// GameActivity's entry, on its own thread. It may be called again if the activity is destroyed and made anew in the
/// same process; winit 0.30 refuses a second event loop then, which is said and ends this call.
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    logcat::start();
    let empty = FontMgr::custom_empty().is_some();
    say(
        START,
        &format!(
            "android_main: GameActivity, winit 0.30.13, skia-safe 0.93.1; custom_empty font manager {}",
            yes(empty)
        ),
    );
    let kit = match Kit::new() {
        Ok(kit) => kit,
        Err(why) => {
            say(START, &format!("kit failed: {why}"));
            return;
        }
    };
    say(
        START,
        &format!("kit: Instrument Sans read, specimen of {} lines and {} swatches", kit.lines(), kit.swatches().len()),
    );
    let event_loop = match EventLoop::builder().with_android_app(app.clone()).build() {
        Ok(event_loop) => event_loop,
        Err(why) => {
            say(LIFE, &format!("event loop refused: {why}"));
            return;
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut trial =
        Trial { app, kit, state: State::default(), window: None, gl: None, target: None, ime: Ime::default() };
    match event_loop.run_app(&mut trial) {
        Ok(()) => say(LIFE, "event loop ended"),
        Err(why) => say(LIFE, &format!("event loop failed: {why}")),
    }
}

fn yes(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

/// What lasts as long as the process: the EGL display, the config, the context and Skia's context on it.
struct Gl {
    display: Display,
    config: Config,
    context: PossiblyCurrentContext,
    skia: DirectContext,
    framebuffer: FramebufferInfo,
}

/// What lasts as long as a window surface: GameActivity's surface view between its creation and its loss.
struct Target {
    window: GlSurfaceOf<WindowSurface>,
    skia: Surface,
}

struct Trial {
    app: AndroidApp,
    kit: Kit,
    state: State,
    window: Option<Window>,
    gl: Option<Gl>,
    target: Option<Target>,
    /// The input method's state as last read, to tell a change.
    ime: Ime,
}

impl Trial {
    /// Makes whatever is missing for drawing: the window handle, GL once, then this surface.
    fn begin(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        if self.window.is_none() {
            let window = event_loop.create_window(Window::default_attributes()).map_err(|e| format!("window: {e}"))?;
            self.window = Some(window);
        }
        let (raw_window, size, scale) = {
            let window = self.window.as_ref().ok_or("no window")?;
            let raw = window.window_handle().map_err(|e| format!("window handle: {e}"))?.as_raw();
            (raw, window.inner_size(), window.scale_factor())
        };
        let (width, height) =
            (NonZeroU32::new(size.width).ok_or("zero width")?, NonZeroU32::new(size.height).ok_or("zero height")?);

        if self.gl.is_none() {
            let raw_display = event_loop.display_handle().map_err(|e| format!("display handle: {e}"))?.as_raw();
            // SAFETY: the display handle is the event loop's, which outlives the display.
            let display = unsafe { Display::new(raw_display, DisplayApiPreference::Egl) }
                .map_err(|e| format!("EGL display: {e}"))?;
            let template = ConfigTemplateBuilder::new().with_alpha_size(8).build();
            // SAFETY: the template is a plain value; the configs belong to the display.
            let config = unsafe { display.find_configs(template) }
                .map_err(|e| format!("EGL configs: {e}"))?
                .min_by_key(|c| (c.num_samples(), u8::MAX - c.stencil_size()))
                .ok_or("no EGL config with alpha")?;
            let attributes = |version| {
                ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(version)).build(Some(raw_window))
            };
            // SAFETY: the config is this display's.
            let not_current = unsafe { display.create_context(&config, &attributes(Some(Version::new(3, 0)))) }
                .or_else(|_| unsafe { display.create_context(&config, &attributes(None)) })
                .map_err(|e| format!("GLES context: {e}"))?;
            let surface = window_surface(&display, &config, raw_window, width, height)?;
            let context = not_current.make_current(&surface).map_err(|e| format!("make current: {e}"))?;
            let load = |name: &str| CString::new(name).map_or(std::ptr::null(), |name| display.get_proc_address(&name));
            let interface = Interface::new_load_with(load).ok_or("Skia's GL interface")?;
            let skia = direct_contexts::make_gl(interface, None).ok_or("Skia's GL context")?;
            let framebuffer = FramebufferInfo { fboid: 0, format: Format::RGBA8.into(), ..Default::default() };
            let renderer = gl_string(&display, GL_RENDERER);
            let version = gl_string(&display, GL_VERSION);
            say(
                SURFACE,
                &format!(
                    "GL made: {version}; renderer {renderer}; config samples {} stencil {} alpha {}",
                    config.num_samples(),
                    config.stencil_size(),
                    config.alpha_size()
                ),
            );
            self.state.renderer = renderer;
            self.gl = Some(Gl { display, config, context, skia, framebuffer });
            self.target = Some(Target { skia: self.skia_surface(width, height)?, window: surface });
        } else {
            let gl = self.gl.as_mut().ok_or("no GL")?;
            let surface = window_surface(&gl.display, &gl.config, raw_window, width, height)?;
            gl.context.make_current(&surface).map_err(|e| format!("make current: {e}"))?;
            // Skia tracks GL's state; after the context moved to a new surface it reads it afresh.
            gl.skia.reset(None);
            self.target = Some(Target { skia: self.skia_surface(width, height)?, window: surface });
        }
        self.state.surface += 1;
        self.state.frame = 0;
        self.state.size = (size.width as i32, size.height as i32);
        self.state.density = scale as f32;
        say(
            SURFACE,
            &format!(
                "surface {} made: {}x{} at density {:.3}; GL context and Skia context {}",
                self.state.surface,
                size.width,
                size.height,
                self.state.density,
                if self.state.surface == 1 { "new" } else { "kept from before" }
            ),
        );
        self.redraw();
        Ok(())
    }

    fn skia_surface(&mut self, width: NonZeroU32, height: NonZeroU32) -> Result<Surface, String> {
        let gl = self.gl.as_mut().ok_or("no GL")?;
        let target = backend_render_targets::make_gl(
            (width.get() as i32, height.get() as i32),
            gl.config.num_samples() as usize,
            gl.config.stencil_size() as usize,
            gl.framebuffer,
        );
        gpu::surfaces::wrap_backend_render_target(
            &mut gl.skia,
            &target,
            SurfaceOrigin::BottomLeft,
            ColorType::RGBA8888,
            None,
            None,
        )
        .ok_or_else(|| "Skia could not wrap the window's framebuffer".to_owned())
    }

    /// Lets the surface go: Skia's first, then EGL's, with the context let go of it, before the window is taken away.
    fn end(&mut self) {
        if let Some(target) = self.target.take() {
            drop(target.skia);
            if let Some(gl) = self.gl.as_mut() {
                gl.skia.flush_and_submit();
                if let Err(why) = gl.context.make_not_current_in_place() {
                    say(SURFACE, &format!("make not current: {why}"));
                }
            }
            drop(target.window);
            say(SURFACE, &format!("surface {} let go after {} frames", self.state.surface, self.state.frame));
        }
    }

    fn draw(&mut self) {
        let (Some(gl), Some(target)) = (self.gl.as_mut(), self.target.as_mut()) else { return };
        self.state.frame += 1;
        scene::draw(target.skia.canvas(), &self.kit, &self.state);
        gl.skia.flush_and_submit();
        let read = if self.state.frame == 1 {
            format!("; {}", readback(&mut target.skia, &self.kit, &self.state))
        } else {
            String::new()
        };
        if let Err(why) = target.window.swap_buffers(&gl.context) {
            say(FRAME, &format!("swap failed: {why}"));
        }
        say(
            FRAME,
            &format!(
                "surface {} frame {} drawn: {}x{}, field {}, typed {:?}{read}",
                self.state.surface,
                self.state.frame,
                self.state.size.0,
                self.state.size.1,
                if self.state.focused { "focused" } else { "not focused" },
                self.state.typed()
            ),
        );
    }

    fn redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn touch(&mut self, x: f32, y: f32, phase: TouchPhase, id: u64) {
        let field = scene::field(self.state.size.0, self.state.density);
        let inside = x >= field.left && x < field.right && y >= field.top && y < field.bottom;
        let hit = if inside { Hit::Field } else { Hit::Page };
        let phase = match phase {
            TouchPhase::Started => "started",
            TouchPhase::Moved => "moved",
            TouchPhase::Ended => "ended",
            TouchPhase::Cancelled => "cancelled",
        };
        self.state.touch = Some(Touch { x, y, phase, hit });
        if phase == "moved" {
            self.redraw();
            return;
        }
        say(
            TOUCH,
            &format!(
                "{phase} at {x:.0},{y:.0} pointer {id} on the {}",
                if hit == Hit::Field { "field" } else { "page" }
            ),
        );
        if phase == "started" {
            if hit == Hit::Field && !self.state.focused {
                self.state.focused = true;
                self.app.set_ime_editor_info(
                    InputType::TYPE_CLASS_TEXT,
                    TextInputAction::Done,
                    ImeOptions::IME_FLAG_NO_FULLSCREEN,
                );
                // Explicitly (no SHOW_IMPLICIT): winit's `set_ime_allowed` asks only implicitly, which Android may
                // decline.
                self.app.show_soft_input(false);
                say(IME, "keyboard asked for: the field has focus");
            } else if hit == Hit::Page && self.state.focused {
                self.state.focused = false;
                self.app.hide_soft_input(false);
                say(IME, "keyboard put away: the field lost focus");
            }
        }
        self.redraw();
    }

    /// Reads the input method's state and says it when it changed.
    fn poll_ime(&mut self) {
        let now = self.app.text_input_state();
        let ime = Ime {
            text: now.text,
            selection: (now.selection.start, now.selection.end),
            compose: now.compose_region.map(|span| (span.start, span.end)),
        };
        if ime == self.ime {
            return;
        }
        say(
            IME,
            &format!(
                "state: text {:?} selection {}..{} composing {}",
                ime.text,
                ime.selection.0,
                ime.selection.1,
                ime.compose.map_or("none".to_owned(), |(s, e)| format!("{s}..{e}"))
            ),
        );
        self.ime = ime.clone();
        self.state.ime = Some(ime);
        self.redraw();
    }
}

impl ApplicationHandler for Trial {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if cause == StartCause::Init {
            say(LIFE, "event loop started");
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        say(LIFE, &format!("resumed: the window is back (surfaces so far {})", self.state.surface));
        if let Err(why) = self.begin(event_loop) {
            say(SURFACE, &format!("surface failed: {why}"));
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        say(LIFE, &format!("suspended: the window is going; typed so far {:?}", self.state.typed()));
        self.end();
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(size) => {
                say(SURFACE, &format!("resized to {}x{}", size.width, size.height));
                if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                    && let (Some(gl), Some(target)) = (&self.gl, &self.target)
                {
                    target.window.resize(&gl.context, w, h);
                    match self.skia_surface(w, h) {
                        Ok(skia) => {
                            if let Some(target) = self.target.as_mut() {
                                target.skia = skia;
                            }
                            self.state.size = (size.width as i32, size.height as i32);
                        }
                        Err(why) => say(SURFACE, &format!("resize failed: {why}")),
                    }
                }
                self.redraw();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.state.density = scale_factor as f32;
                say(SURFACE, &format!("density now {scale_factor:.3}"));
                self.redraw();
            }
            WindowEvent::Focused(on) => say(LIFE, &format!("focus {}", if on { "gained" } else { "lost" })),
            WindowEvent::Touch(touch) => {
                self.touch(touch.location.x as f32, touch.location.y as f32, touch.phase, touch.id)
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => {
                        self.state.keys.pop();
                    }
                    Key::Named(NamedKey::Enter) => {}
                    _ => {
                        if let Some(text) = &event.text {
                            self.state.keys.push_str(text);
                        }
                    }
                }
                say(
                    KEY,
                    &format!(
                        "pressed {:?} text {:?}; keys now {:?}",
                        event.logical_key,
                        event.text.as_deref().unwrap_or(""),
                        self.state.keys
                    ),
                );
                self.redraw();
            }
            WindowEvent::CloseRequested | WindowEvent::Destroyed => say(LIFE, &format!("{event:?}")),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        self.poll_ime();
    }

    fn memory_warning(&mut self, _event_loop: &ActiveEventLoop) {
        say(LIFE, "memory warning");
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        say(LIFE, "exiting");
        self.end();
    }
}

fn window_surface(
    display: &Display,
    config: &Config,
    raw_window: raw_window_handle::RawWindowHandle,
    width: NonZeroU32,
    height: NonZeroU32,
) -> Result<GlSurfaceOf<WindowSurface>, String> {
    let attributes = SurfaceAttributesBuilder::<WindowSurface>::new().build(raw_window, width, height);
    // SAFETY: the window handle is GameActivity's live surface, between `resumed` and `suspended`.
    unsafe { display.create_window_surface(config, &attributes) }.map_err(|e| format!("EGL window surface: {e}"))
}

const GL_RENDERER: u32 = 0x1F01;
const GL_VERSION: u32 = 0x1F02;

/// `glGetString(name)`, on the current context.
fn gl_string(display: &Display, name: u32) -> String {
    let address = display.get_proc_address(c"glGetString");
    if address.is_null() {
        return "unknown (no glGetString)".to_owned();
    }
    // SAFETY: glGetString's signature, loaded from the current context's own library.
    let get: extern "system" fn(u32) -> *const c_char = unsafe { std::mem::transmute(address) };
    let text = get(name);
    if text.is_null() {
        return "unknown".to_owned();
    }
    // SAFETY: GL returns a static NUL-terminated string.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

/// Reads pixels back from the GPU surface: the paper beside the specimen and each swatch's middle, each against what the
/// tokens say it should be.
fn readback(surface: &mut Surface, kit: &Kit, state: &State) -> String {
    let d = state.density;
    let mut points = vec![("paper".to_owned(), (4.0 * d, (scene::TOP + 4.0) * d), kit.paper())];
    for (i, swatch) in kit.swatches().iter().enumerate() {
        let middle = ((swatch.x + swatch.size / 2.0) * d, (scene::TOP + swatch.y + swatch.size / 2.0) * d);
        points.push((format!("swatch{}", i + 1), middle, kit.swatch_colour(swatch)));
    }
    let info = ImageInfo::new((1, 1), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut right = 0;
    let mut words = Vec::new();
    for (name, (x, y), want) in &points {
        let mut pixel = [0u8; 4];
        if !surface.read_pixels(&info, &mut pixel, 4, (*x as i32, *y as i32)) {
            words.push(format!("{name} unread"));
            continue;
        }
        let got = Color::from_argb(pixel[3], pixel[0], pixel[1], pixel[2]);
        if got == *want {
            right += 1;
        }
        words.push(format!("{name} {} want {}", hex(got), hex(*want)));
    }
    format!("readback {right}/{} right: {}", points.len(), words.join(", "))
}

fn hex(colour: Color) -> String {
    format!("#{:02X}{:02X}{:02X}{:02X}", colour.a(), colour.r(), colour.g(), colour.b())
}
