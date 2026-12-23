//! A window on screen and what draws into it: a frame drawn by Skia on the CPU, handed over by softbuffer.

use std::num::NonZeroU32;
use std::rc::Rc;

use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo, surfaces};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

/// The window and what draws into it.
pub struct Shown {
    /// The window.
    pub window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

impl Shown {
    /// The window `attributes` asks for, or none where the system gives none.
    pub fn open(event_loop: &ActiveEventLoop, attributes: WindowAttributes) -> Option<Self> {
        let window = Rc::new(event_loop.create_window(attributes).ok()?);
        let context = softbuffer::Context::new(window.clone()).ok()?;
        let surface = softbuffer::Surface::new(&context, window.clone()).ok()?;
        Some(Shown { window, surface })
    }

    /// One frame of `size` pixels, painted by `paint`.
    pub fn present(&mut self, size: (u32, u32), paint: impl FnOnce(&Canvas)) {
        let (width, height) = size;
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else { return };
        if self.surface.resize(w, h).is_err() {
            return;
        }
        let info = ImageInfo::new((width as i32, height as i32), ColorType::BGRA8888, AlphaType::Premul, None);
        let Some(mut canvas) = surfaces::raster(&info, None, None) else { return };
        paint(canvas.canvas());
        let Ok(mut buffer) = self.surface.buffer_mut() else { return };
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
