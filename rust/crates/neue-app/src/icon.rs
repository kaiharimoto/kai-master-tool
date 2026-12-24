//! The window's own picture (`WindowIcons.kt`).

use skia_safe::image::CachingHint;
use skia_safe::{AlphaType, ColorType, Data, IPoint, Image, ImageInfo};
use winit::window::Icon;

/// The app's own picture, for the window's title and the taskbar on Windows and Linux; a Mac takes its bundle's.
const PICTURE: &[u8] = include_bytes!("../../../../app/neue/icons/neue-ai.png");

/// The picture as the window system takes it; none where it does not read, and the system's plain one stands.
pub fn icon() -> Option<Icon> {
    let image = Image::from_encoded(Data::new_copy(PICTURE))?;
    let (width, height) = (image.width(), image.height());
    let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let row = usize::try_from(width).ok()? * 4;
    let mut pixels = vec![0; row * usize::try_from(height).ok()?];
    let read = image.read_pixels(&info, &mut pixels, row, IPoint::new(0, 0), CachingHint::Disallow);
    read.then(|| Icon::from_rgba(pixels, u32::try_from(width).ok()?, u32::try_from(height).ok()?).ok())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_app_s_picture_reads() {
        assert!(super::icon().is_some());
    }
}
