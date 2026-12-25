//! OpenGL ES 3 over EGL, and Skia's GL backend on it (`docs/rust/R5.md`, decided from the trial): what lasts as long as
//! the process ([`Gl`]: the display, the context, Skia's context) and what lasts as long as a window ([`Target`]: the
//! native window, EGL's surface on it, Skia's surface on that). The window goes when the activity leaves the screen and
//! a new one comes back on the same contexts.

use std::ffi::CString;
use std::num::NonZeroU32;

use android_activity::ndk::native_window::NativeWindow;
use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, PossiblyCurrentGlContext,
    Version,
};
use glutin::display::{Display, GlDisplay};
use glutin::surface::{GlSurface, Surface as EglSurface, WindowSurface};
use skia_safe::gpu::gl::{Format, FramebufferInfo, Interface};
use skia_safe::gpu::{self, ContextOptions, DirectContext, SurfaceOrigin, backend_render_targets, direct_contexts};
use skia_safe::{ColorType, Surface};

use crate::platform;

/// `GL_RENDERER` and `GL_VERSION`.
const GL_RENDERER: u32 = 0x1F01;
const GL_VERSION: u32 = 0x1F02;

/// What lasts as long as the process: the EGL display, the config, the context and Skia's context on it.
pub struct Gl {
    display: Display,
    config: Config,
    context: PossiblyCurrentContext,
    /// Skia's context.
    pub skia: DirectContext,
    framebuffer: FramebufferInfo,
    /// GL's own words for itself: its version and renderer.
    pub said: String,
}

/// What lasts as long as a window: the activity's native window, EGL's surface on it and Skia's surface on that.
pub struct Target {
    /// The window, kept while the surfaces on it are.
    window: NativeWindow,
    surface: EglSurface<WindowSurface>,
    /// Skia's surface on the window's framebuffer.
    pub skia: Surface,
    /// Its size, in pixels.
    pub size: (i32, i32),
}

fn sizes(window: &NativeWindow) -> Result<(NonZeroU32, NonZeroU32), String> {
    let width = NonZeroU32::new(window.width().max(0) as u32).ok_or("the window has no width")?;
    let height = NonZeroU32::new(window.height().max(0) as u32).ok_or("the window has no height")?;
    Ok((width, height))
}

impl Gl {
    /// EGL's display, a config with alpha, a GLES 3 context (else whatever GLES the device has) made current on a first
    /// surface on `window`, and Skia's GL context on it.
    pub fn new(window: NativeWindow) -> Result<(Gl, Target), String> {
        let display = platform::egl_display()?;
        let template = ConfigTemplateBuilder::new().with_alpha_size(8).build();
        let config = platform::egl_configs(&display, template)?
            .into_iter()
            .min_by_key(|c| (c.num_samples(), u8::MAX - c.stencil_size()))
            .ok_or("no EGL config with alpha")?;
        let handle = platform::window_handle(&window);
        let attributes =
            |version| ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(version)).build(Some(handle));
        let not_current = platform::egl_context(&display, &config, &attributes(Some(Version::new(3, 0))))
            .or_else(|_| platform::egl_context(&display, &config, &attributes(None)))?;
        let (width, height) = sizes(&window)?;
        let surface = platform::egl_surface(&display, &config, handle, width, height)?;
        let context = not_current.make_current(&surface).map_err(|e| format!("make current: {e}"))?;
        let load = |name: &str| CString::new(name).map_or(std::ptr::null(), |name| display.get_proc_address(&name));
        let interface = Interface::new_load_with(load).ok_or("Skia's GL interface")?;
        let mut options = ContextOptions::default();
        options.disable_tessellation_path_renderer = !crate::TESSELLATES;
        let skia = direct_contexts::make_gl(interface, Some(&options)).ok_or("Skia's GL context")?;
        let framebuffer = FramebufferInfo { fboid: 0, format: Format::RGBA8.into(), ..Default::default() };
        let said = format!(
            "{}; renderer {}; config samples {} stencil {} alpha {}",
            platform::gl_string(&display, GL_VERSION),
            platform::gl_string(&display, GL_RENDERER),
            config.num_samples(),
            config.stencil_size(),
            config.alpha_size()
        );
        let mut gl = Gl { display, config, context, skia, framebuffer, said };
        let skia = gl.skia_surface(width, height)?;
        let size = (width.get() as i32, height.get() as i32);
        Ok((gl, Target { window, surface, skia, size }))
    }

    /// A new surface on `window` for the contexts kept from before.
    pub fn target(&mut self, window: NativeWindow) -> Result<Target, String> {
        let (width, height) = sizes(&window)?;
        let surface =
            platform::egl_surface(&self.display, &self.config, platform::window_handle(&window), width, height)?;
        self.context.make_current(&surface).map_err(|e| format!("make current: {e}"))?;
        // Skia tracks GL's state; after the context moved to a new surface it reads it afresh.
        self.skia.reset(None);
        let skia = self.skia_surface(width, height)?;
        Ok(Target { window, surface, skia, size: (width.get() as i32, height.get() as i32) })
    }

    /// `target` at the window's size now, when it changed; whether it did.
    pub fn resize(&mut self, target: &mut Target) -> Result<bool, String> {
        let (width, height) = sizes(&target.window)?;
        let size = (width.get() as i32, height.get() as i32);
        if size == target.size {
            return Ok(false);
        }
        target.surface.resize(&self.context, width, height);
        target.skia = self.skia_surface(width, height)?;
        target.size = size;
        Ok(true)
    }

    fn skia_surface(&mut self, width: NonZeroU32, height: NonZeroU32) -> Result<Surface, String> {
        let target = backend_render_targets::make_gl(
            (width.get() as i32, height.get() as i32),
            self.config.num_samples() as usize,
            self.config.stencil_size() as usize,
            self.framebuffer,
        );
        gpu::surfaces::wrap_backend_render_target(
            &mut self.skia,
            &target,
            SurfaceOrigin::BottomLeft,
            ColorType::RGBA8888,
            None,
            None,
        )
        .ok_or_else(|| "Skia could not wrap the window's framebuffer".to_owned())
    }

    /// What was drawn put on the screen.
    pub fn present(&mut self, target: &Target) -> Result<(), String> {
        self.skia.flush_and_submit();
        target.surface.swap_buffers(&self.context).map_err(|e| format!("swap: {e}"))
    }

    /// `target` let go: Skia's surface first, then EGL's, with the context let go of it, before the window is.
    pub fn end(&mut self, target: Target) -> Result<(), String> {
        let Target { window, surface, skia, .. } = target;
        drop(skia);
        self.skia.flush_and_submit();
        // Out of sight the pictures on the GPU are let go of, as Android's own renderer does: they are drawn there again from memory,
        // and of the apps nobody looks at Android ends the largest first.
        self.skia.free_gpu_resources();
        let made = self.context.make_not_current_in_place().map_err(|e| format!("make not current: {e}"));
        drop(surface);
        drop(window);
        made
    }
}
