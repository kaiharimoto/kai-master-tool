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
        let Ok(mut buffer) = self.surface.buffer_mut() else { return };
        if painted(&mut buffer, size, paint) {
            let _ = buffer.present();
        }
    }
}

/// A frame of `size` pixels painted where the window takes it from, over nothing of what was there. Painted anywhere else first,
/// it is as much memory again, asked for and copied out of for every frame.
fn painted(pixels: &mut [u32], (width, height): (u32, u32), paint: impl FnOnce(&Canvas)) -> bool {
    pixels.fill(0);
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
    fn a_frame_is_painted_whole_and_shows_nothing_of_the_one_before() {
        let mut pixels = vec![0xffab_cdef; 12];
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
