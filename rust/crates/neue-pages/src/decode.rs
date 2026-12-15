//! The sizes a card's picture is decoded at and drawn in, as the Kotlin app arrives at them: `DecodeSize`
//! (`core/layout/DecodeSize.kt`) chooses the width to ask for, Coil 3.5's desktop decoder (`makeFromImage`,
//! `DecodeUtils.computeSizeMultiplier`, read from its classes) decides the bitmap that comes back, and Coil's painter
//! with `ContentScale.Fit` (`AbstractContentPainterNode`, `BitmapPainter`) the box it is drawn into.
//!
//! These want a parity lane of their own; until one is written they are held by the tests below, which were worked
//! out from Kotlin's code by hand.

/// `DecodeSize.STEP`: a decode grows in steps of this many pixels.
pub const STEP: i32 = 64;

/// `DecodeSize.FLOOR`: the narrowest decode.
pub const FLOOR: i32 = 128;

/// `SMALL_WIDTH` (`NeueCard.kt`): the small render's width, the most a small picture is asked for.
pub const SMALL_WIDTH: i32 = 268;

/// `DecodeSize.width`: the width to decode at for a card drawn `drawn` pixels wide that has already decoded at
/// `previous` (0 for never), from a source `cap` pixels wide (0 for unknown).
pub fn width(drawn: i32, previous: i32, cap: i32) -> i32 {
    if drawn <= previous || drawn <= 0 {
        return previous;
    }
    let stepped = FLOOR.max((drawn + STEP - 1) / STEP * STEP);
    let capped = if cap > 0 { stepped.min(cap) } else { stepped };
    capped.max(previous)
}

/// `DecodeSize.height`: the height that goes with `width` at a card's ratio, 59 by 86, rounded up.
pub fn height(width: i32) -> i32 {
    (f64::from(width) * (86.0 / 59.0)).ceil() as i32
}

/// The small render's decode width for a card drawn `drawn` pixels wide, as `NeueCardFace` asks for it: the box's
/// reach in `DecodeSize`'s steps, then that reach held to the small render's width.
pub fn small_width(drawn: i32) -> i32 {
    width(width(drawn, 0, 0), 0, SMALL_WIDTH)
}

/// The bitmap Coil's desktop decoder hands back for a source `source` pixels in size asked for at `asked`, with
/// `Scale.FIT` and `Precision.INEXACT`: scaled by the smaller of the two ratios, never above one, each side truncated.
pub fn bitmap(source: (i32, i32), asked: (i32, i32)) -> (i32, i32) {
    let (sw, sh) = (f64::from(source.0), f64::from(source.1));
    let multiplier = (f64::from(asked.0) / sw).min(f64::from(asked.1) / sh).min(1.0);
    ((multiplier * sw) as i32, (multiplier * sh) as i32)
}

/// Where a bitmap `bitmap` pixels in size is drawn in a box `box_size` pixels in size with `ContentScale.Fit`, centred:
/// its offset and size in whole pixels, as Coil's painter aligns the rounded scaled size and `BitmapPainter` draws it.
pub fn fitted(bitmap: (i32, i32), box_size: (i32, i32)) -> (i32, i32, i32, i32) {
    let (bw, bh) = (bitmap.0 as f32, bitmap.1 as f32);
    let (w, h) = (box_size.0 as f32, box_size.1 as f32);
    let scale = (w / bw).min(h / bh);
    let width = kotlin_round(bw * scale);
    let height = kotlin_round(bh * scale);
    let x = kotlin_round((box_size.0 - width) as f32 / 2.0);
    let y = kotlin_round((box_size.1 - height) as f32 / 2.0);
    (x, y, width, height)
}

/// `Float.roundToInt()`: half rounds up.
fn kotlin_round(value: f32) -> i32 {
    (value + 0.5).floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decode_grows_in_steps_never_below_the_floor_nor_past_the_source() {
        assert_eq!(width(0, 0, 0), 0);
        assert_eq!(width(75, 0, 0), 128);
        assert_eq!(width(112, 0, 0), 128);
        assert_eq!(width(129, 0, 0), 192);
        assert_eq!(width(140, 0, 0), 192);
        assert_eq!(width(300, 0, 268), 268);
        // Only up: drawn smaller, the sharper decode is kept.
        assert_eq!(width(100, 192, 0), 192);
        assert_eq!(height(128), 187);
        assert_eq!(height(192), 280);
    }

    #[test]
    fn the_scene_s_pictures_come_back_as_coil_hands_them_over() {
        // A deck card 112 wide asks for 128 × 187 of a 168 × 246 picture: smaller, by the height's ratio.
        assert_eq!(small_width(112), 128);
        assert_eq!(bitmap((168, 246), (128, 187)), (127, 187));
        // A pool card 140 wide asks for 192 × 280: larger than the picture, which INEXACT leaves as it is.
        assert_eq!(small_width(140), 192);
        assert_eq!(bitmap((168, 246), (192, 280)), (168, 246));
    }

    #[test]
    fn a_picture_is_fitted_and_centred_in_its_box() {
        assert_eq!(fitted((127, 187), (112, 163)), (1, 0, 111, 163));
        assert_eq!(fitted((168, 246), (140, 204)), (1, 0, 139, 204));
        assert_eq!(fitted((127, 187), (74, 109)), (0, 0, 74, 109));
    }
}
