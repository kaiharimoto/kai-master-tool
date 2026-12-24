//! A slide's pictures (`drawCover`, `ImageBlock`, `CardPrint`'s pinned prints).

use neue_core::present::present_model::Element;
use neue_kit::layout::kotlin_round;
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{Canvas, FilterMode, Image, MipmapMode, Paint, Rect, SamplingOptions};

use super::View;
use super::shapes;

/// `drawCover`: `image`, cut to `crop` first (left, top, right and bottom as shares of it), filling a box of `w` by `h`, or
/// wholly inside it when it is to be `contain`ed.
pub fn cover(canvas: &Canvas, image: &Image, (w, h): (f32, f32), crop: &[f32], contain: bool) {
    let side = |at: usize, none: f32| crop.get(at).copied().filter(|v| !v.is_nan()).unwrap_or(none);
    let (left, top) = (side(0, 0.0).clamp(0.0, 0.95), side(1, 0.0).clamp(0.0, 0.95));
    let (right, bottom) = (side(2, 1.0).clamp(left + 0.01, 1.0), side(3, 1.0).clamp(top + 0.01, 1.0));
    let (wide, tall) = (image.width() as f32, image.height() as f32);
    let (mut x, mut y, mut across, mut down) = (wide * left, tall * top, wide * (right - left), tall * (bottom - top));
    let (room, shape) = (w / h, across / down);
    let mut to = (0.0, 0.0, w, h);
    if contain {
        let dw = if shape > room { w } else { h * shape };
        let dh = dw / shape;
        to = ((w - dw) / 2.0, (h - dh) / 2.0, dw, dh);
    } else if shape > room {
        let kept = down * room;
        x += (across - kept) / 2.0;
        across = kept;
    } else {
        let kept = across / room;
        y += (down - kept) / 2.0;
        down = kept;
    }
    let whole = |(x, y, w, h): (f32, f32, f32, f32)| {
        let least = |side: f32| kotlin_round(side).max(1) as f32;
        Rect::from_xywh(kotlin_round(x) as f32, kotlin_round(y) as f32, least(w), least(h))
    };
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    canvas.draw_image_rect_with_sampling_options(
        image,
        Some((&whole((x, y, across, down)), SrcRectConstraint::Strict)),
        whole(to),
        SamplingOptions::new(FilterMode::Linear, MipmapMode::None),
        &paint,
    );
}

/// `ImageBlock`: a picture in its shape, `w` by `h` pixels, its lines `s` pixels to the slide's unit.
pub fn image(canvas: &Canvas, view: &View<'_>, e: &Element, (w, h): (f32, f32), s: f32) {
    let Some(picture) = e.media.as_deref().and_then(|name| view.shows.picture(name)) else {
        if view.editing || e.media.is_none() {
            super::camera::placeholder(canvas, view, (w, h), s, if e.media.is_none() { "Picture" } else { "…" });
        }
        return;
    };
    let theme = view.theme;
    let path = shapes::outline(&e.shape, w, h, if theme.flat { 0.0 } else { e.corner * s });
    if let Some(under) = e.shadow.as_ref().filter(|_| !theme.flat) {
        canvas.save();
        canvas.translate((under.dx * s, under.dy * s));
        shapes::shadow(canvas, &path, shapes::or(Some(&under.color), "#66000000", theme), under.blur * s);
        canvas.restore();
    }
    canvas.save();
    canvas.clip_path(&path, None, true);
    cover(canvas, &picture, (w, h), &e.crop, e.image_fit == Element::FIT_CONTAIN);
    canvas.restore();
    if let Some(edge) = &e.stroke {
        canvas.draw_path(&path, &shapes::stroke_at(edge, shapes::or(Some(&edge.color), "@line", theme), s));
    }
}
