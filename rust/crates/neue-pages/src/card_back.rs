//! The back of a card (`CardBackArt.kt`): the app's own artwork, the classic app's back, a crimson field of speckle inside a
//! white margin with a tall black ellipse, drawn as it is. Never a recreation, and never the game's own back.
//!
//! It fills its box, a four per cent squeeze against a card's 59 by 86 that nobody can see, where a crop would take pixels
//! off the margin that is part of the card.

use std::cell::OnceCell;
use std::rc::Rc;

use neue_kit::layout::{Painter, Rect};
use skia_safe::{Data, FilterMode, Image, MipmapMode, Paint, SamplingOptions};

use crate::faces::skia_rect;

/// kai's own artwork, as the app of Kotlin had it.
pub const ART: &[u8] = include_bytes!("../../../../app/table/src/commonMain/composeResources/drawable/card_back.png");

thread_local! {
    /// The picture, decoded once, on the thread that draws.
    static BACK: OnceCell<Option<Image>> = const { OnceCell::new() };
}

/// The artwork itself.
pub(crate) fn picture() -> Option<Image> {
    BACK.with(|kept| {
        kept.get_or_init(|| {
            Image::from_encoded(Data::new_copy(ART)).and_then(|image| image.make_raster_image(None, None))
        })
        .clone()
    })
}

/// The back over the whole of a box, `opacity` of it seen: a set card wears it half see-through over its own face.
pub(crate) fn back(opacity: f32) -> Painter {
    let art = picture();
    Painter::still(Rc::new(move |canvas: &skia_safe::Canvas, bounds: Rect| {
        let Some(art) = &art else { return };
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_alpha_f(opacity);
        // Kotlin asks for `FilterQuality.Medium`, and is drawn four texels to a point all the same: its picture has no smaller
        // copies to be drawn from.
        let sampling = SamplingOptions::new(FilterMode::Linear, MipmapMode::None);
        canvas.draw_image_rect_with_sampling_options(art, None, skia_rect(bounds), sampling, &paint);
    }))
}
