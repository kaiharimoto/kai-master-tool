//! What is blurred in deep zen (`zen/ZenShadows.kt`): the shadow under a floating card, **kai's one exception to "no
//! shadows"**, and the faint light round a group's pieces. Neue UI's law names this file for its blur and no other.
//!
//! Both are the platform's own blur of a rectangle, in the look's ink: black on paper, and on ink the exact inversion, a
//! faint light under each card, for a black shadow on black says nothing.

use neue_core::motion::zen::ZenShadow;
use skia_safe::{BlurStyle, Canvas, Color, MaskFilter, Paint, Rect};

use crate::markers;

/// `color.copy(alpha = alpha)`, as Compose packs it.
fn seen(colour: Color, alpha: f32) -> Color {
    colour.with_a((alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// `blurRect`: a rectangle blurred with a Gaussian of `sigma` pixels.
fn blurred(canvas: &Canvas, at: Rect, colour: Color, sigma: f32) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(colour);
    paint.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, sigma, None));
    canvas.draw_rect(at, &paint);
}

/// `zenShadow`: the shadow `card` casts, floating `lift` card widths high, `amount` of the way into zen.
pub(crate) fn shadow(canvas: &Canvas, card: Rect, lift: f32, amount: f32, ink: Color) {
    if amount <= 0.001 || card.width() <= 0.0 {
        return;
    }
    let s = ZenShadow::of(lift);
    let width = card.width();
    let at = card.with_offset((s.dx * width, s.dy * width));
    blurred(canvas, at, seen(ink, s.alpha * amount), (s.blur * width / 2.0).max(0.5));
}

/// `zenGlow`: a soft band of a group's `colour` along each of `card`'s `sides` that is on its piece's outline (left, top,
/// right, bottom), its hue swung a little by where it is and by the float's `time`, so the light runs round the piece.
pub(crate) fn glow(
    canvas: &Canvas,
    card: Rect,
    sides: [bool; 4],
    colour: Color,
    (amount, time): (f32, f32),
    wide: f32,
) {
    if amount <= 0.001 || card.width() <= 0.0 {
        return;
    }
    let band = (wide * 0.035).max(2.0);
    let strips = [
        Rect::new(card.left - band, card.top - band, card.left, card.bottom + band),
        Rect::new(card.left - band, card.top - band, card.right + band, card.top),
        Rect::new(card.right, card.top - band, card.right + band, card.bottom + band),
        Rect::new(card.left - band, card.bottom, card.right + band, card.bottom + band),
    ];
    for (at, _) in strips.into_iter().zip(sides).filter(|(_, on)| *on) {
        let phase = time * 1.3 + (at.left + at.top) / (wide * 1.7);
        blurred(canvas, at, seen(markers::shimmer(colour, phase), 0.62 * amount), band * 1.4);
    }
}
