//! The window's pointer: the triangle, drawn by the pages as pixels, handed to the system as its own pointer over the
//! window, so a pointer crossing a still page asks for no frame (`NeueCursor.kt`'s `CursorIconBox`, `CursorImages`).

use neue_pages::cursor::PointerImage;
use winit::event_loop::ActiveEventLoop;
use winit::window::{CustomCursor, Window};

/// `image` worn as the window's pointer; where the system cannot take it, its own arrow stays.
pub fn wear(window: &Window, event_loop: &ActiveEventLoop, (pixels, width, height, (x, y)): PointerImage) {
    if let Ok(source) = CustomCursor::from_rgba(pixels, width, height, x, y) {
        window.set_cursor(event_loop.create_custom_cursor(source));
    }
}
