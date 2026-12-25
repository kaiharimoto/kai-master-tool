//! The window's own picture (`WindowIcons.kt`).

use skia_safe::image::CachingHint;
use skia_safe::{AlphaType, ColorType, Data, IPoint, Image, ImageInfo};
use winit::window::Icon;

/// The app's own picture, for the window's title and the taskbar on Windows and Linux; a Mac takes its bundle's.
const PICTURE: &[u8] = include_bytes!("../../../../app/neue/icons/neue-ai.png");
/// The plain mark, while Ai is off (`NeuePreferences.logoInForce`): there is no trace of it then.
const PLAIN: &[u8] = include_bytes!("../../../../app/neue/icons/neue.png");

/// The picture as the window system takes it, Ai's mark or the plain one; none where it does not read, and the system's plain
/// one stands.
pub fn icon(ai: bool) -> Option<Icon> {
    let image = Image::from_encoded(Data::new_copy(if ai { PICTURE } else { PLAIN }))?;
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
    fn the_app_s_pictures_read_and_are_two() {
        assert!(super::icon(true).is_some() && super::icon(false).is_some());
        assert_ne!(super::PICTURE, super::PLAIN);
    }
}
