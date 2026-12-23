//! Hue, saturation and brightness (`Hsb.kt`), the same single-precision arithmetic in the same order: `core/model/Hsb.kt`
//! follows Java's own colour arithmetic to the bit, and so does this.
//!
//! Parity lane: `hsb`.

/// A colour's red, green and blue, each of 0 to 255, as its hue (a turn, 0 to 1), saturation and brightness.
pub fn of_colour(r: u8, g: u8, b: u8) -> [f32; 3] {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let brightness = f32::from(most) / 255.0;
    let span = f32::from(most - least);
    let saturation = if most == 0 { 0.0 } else { span / f32::from(most) };
    if most == least {
        return [0.0, saturation, brightness];
    }
    let [red, green, blue] = [r, g, b].map(|part| f32::from(most - part) / span);
    let hue = if r == most {
        blue - green
    } else if g == most {
        2.0 + red - blue
    } else {
        4.0 + green - red
    } / 6.0;
    [if hue < 0.0 { hue + 1.0 } else { hue }, saturation, brightness]
}

/// A part of a colour, 0 to 1, as one of 256 steps, a half up (`(v * 255f + 0.5f).toInt()`).
#[allow(clippy::as_conversions, clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "never under 0")]
fn part(v: f32) -> u32 {
    (v * 255.0 + 0.5) as u32
}

/// A hue (a turn, any number), a saturation and a brightness as an opaque colour, `0xAARRGGBB`.
pub fn colour_of(hue: f32, saturation: f32, brightness: f32) -> u32 {
    let of = |r: f32, g: f32, b: f32| 0xFF00_0000 | (part(r) << 16) | (part(g) << 8) | part(b);
    if saturation == 0.0 {
        return of(brightness, brightness, brightness);
    }
    let turn = (hue - hue.floor()) * 6.0;
    let along = turn - turn.floor();
    let low = brightness * (1.0 - saturation);
    let falling = brightness * (1.0 - saturation * along);
    let rising = brightness * (1.0 - saturation * (1.0 - along));
    match turn {
        t if t < 1.0 => of(brightness, rising, low),
        t if t < 2.0 => of(falling, brightness, low),
        t if t < 3.0 => of(low, brightness, rising),
        t if t < 4.0 => of(low, falling, brightness),
        t if t < 5.0 => of(rising, low, brightness),
        t if t < 6.0 => of(brightness, low, falling),
        _ => 0xFF00_0000,
    }
}
