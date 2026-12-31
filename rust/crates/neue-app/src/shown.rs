//! A window on screen and what draws into it: a frame drawn by Skia on the CPU, handed over by softbuffer.

use std::num::NonZeroU32;
use std::sync::Arc;

use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo, surfaces};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

/// The window and what draws into it.
pub struct Shown {
    /// The window.
    pub window: Arc<Window>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
}

impl Shown {
    /// The window `attributes` asks for, or none where the system gives none.
    pub fn open(event_loop: &ActiveEventLoop, attributes: WindowAttributes) -> Option<Self> {
        let window = Arc::new(event_loop.create_window(attributes).ok()?);
        let context = softbuffer::Context::new(window.clone()).ok()?;
        let surface = softbuffer::Surface::new(&context, window.clone()).ok()?;
        Some(Shown { window, surface })
    }

    /// One frame of `size` pixels, painted by `paint`.
    pub fn present(&mut self, size: (u32, u32), paint: impl FnOnce(&Canvas)) {
        self.presents(size, false, paint);
    }

    /// The same by one that paints every pixel of it: what was there is not wiped away first, which for a large window costs as
    /// much as painting some pages does.
    pub fn present_whole(&mut self, size: (u32, u32), paint: impl FnOnce(&Canvas)) {
        self.presents(size, true, paint);
    }

    fn presents(&mut self, size: (u32, u32), whole: bool, paint: impl FnOnce(&Canvas)) {
        let (width, height) = size;
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else { return };
        if self.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buffer) = self.surface.buffer_mut() else { return };
        if !whole {
            buffer.fill(0);
        }
        if painted(&mut buffer, size, paint) {
            let _ = buffer.present();
        }
    }
}

/// A frame of `size` pixels painted where the window takes it from, over what is there. Painted anywhere else first,
/// it is as much memory again, asked for and copied out of for every frame.
fn painted(pixels: &mut [u32], (width, height): (u32, u32), paint: impl FnOnce(&Canvas)) -> bool {
    let info = ImageInfo::new((width as i32, height as i32), ColorType::BGRA8888, AlphaType::Premul, None);
    let Some(mut surface) = surfaces::wrap_pixels(&info, bytemuck::cast_slice_mut(pixels), None, None) else {
        return false;
    };
    paint(surface.canvas());
    drop(surface);
    // BGRA in memory is 0xAARRGGBB as a little-endian word; softbuffer takes 0x00RRGGBB.
    for pixel in pixels.iter_mut() {
        *pixel &= 0x00ff_ffff;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::{Color, Paint, Rect};

    #[test]
    fn a_frame_is_painted_in_the_windows_own_order_and_its_highest_bits_are_clear() {
        let mut pixels = vec![0; 12];
        let done = painted(&mut pixels, (4, 3), |canvas| {
            canvas.draw_rect(Rect::from_xywh(0.0, 0.0, 2.0, 1.0), Paint::default().set_color(Color::from_rgb(1, 2, 3)));
            canvas.draw_rect(
                Rect::from_xywh(3.0, 2.0, 1.0, 1.0),
                Paint::default().set_color(Color::from_argb(128, 255, 0, 0)),
            );
        });
        assert!(done);
        assert_eq!(pixels[..4], [0x0001_0203, 0x0001_0203, 0, 0]);
        assert_eq!(pixels[4..11], [0; 7]);
        assert_eq!(pixels[11], 0x0080_0000);
    }

    #[test]
    fn a_window_with_too_little_room_for_its_frame_paints_none() {
        assert!(!painted(&mut [0; 11], (4, 3), |_| panic!("painted")));
    }
}
