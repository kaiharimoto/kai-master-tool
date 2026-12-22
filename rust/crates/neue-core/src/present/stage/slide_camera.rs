//! `core/present/stage/SlideCamera.kt`: the camera on one slide. There is one camera and one zone: a slide moves it to a
//! preset or to a box of its own, and an old Camera element is read as that box.
//!
//! Parity lane: `present-stage`.

use crate::layout::coerce;
use crate::present::present_codec::geometry;
use crate::present::present_model::{Element, Presentation, Slide};
use crate::present::stage::webcam_layout::{self, Box};

/// `MIN`: the smallest a camera's box is dragged to.
pub const MIN: f32 = 120.0;

/// `BIG`: the Big camera layout's box.
#[must_use]
pub fn big() -> Box {
    Box::new(96.0, 140.0, 1100.0, 800.0)
}

/// `zone(p, slide)`: where the camera stands on it.
#[must_use]
pub fn zone(p: &Presentation, slide: &Slide) -> Option<Box> {
    webcam_layout::zone(&p.webcam, &slide.camera, slide.camera_box.as_ref())
}

/// `moved(slide, box)`: with its camera in a box of its own.
#[must_use]
pub fn moved(slide: Slide, to: &Box) -> Slide {
    Slide { camera: Slide::CAMERA_CUSTOM.to_string(), camera_box: Some(clamp(to)), ..slide }
}

/// `clamp(box)`: kept on the canvas and no smaller than [`MIN`] a side.
#[must_use]
pub fn clamp(b: &Box) -> Box {
    let canvas = Box::canvas();
    let w = coerce(b.w, MIN, canvas.w);
    let h = coerce(b.h, MIN, canvas.h);
    Box::new(coerce(b.x, 0.0, canvas.w - w), coerce(b.y, 0.0, canvas.h - h), w, h)
}

/// `fold(p)`: every Camera element made its slide's own box.
#[must_use]
pub fn fold(p: Presentation) -> Presentation {
    Presentation { slides: p.slides.into_iter().map(fold_slide).collect(), ..p }
}

/// `fold(slide)`: the topmost Camera element its camera's box, and every one of them taken off.
#[must_use]
pub fn fold_slide(mut slide: Slide) -> Slide {
    let Some(camera) = slide.elements.iter().rfind(|e| e.kind == Element::CAMERA) else { return slide };
    // One anchored to the stage was a fraction of the room beside the zone it was meant to replace: the safe area.
    let to = geometry::of(camera, &webcam_layout::safe());
    slide.elements.retain(|e| e.kind != Element::CAMERA);
    moved(slide, &to)
}
