//! `core/model/Hsb.kt`: a colour as its hue, how full it is and how bright, and back, in the arithmetic of `java.awt.Color`.
//!
//! Parity lane: `hsb`.

use crate::layout::{float, float_to_int, narrow};

/// `fromRgb(r, g, b)`: three channels from 0 to 255 as a hue (a turn, 0 to 1), a saturation and a brightness.
#[must_use]
#[allow(clippy::many_single_char_names)] // The colour's own letters.
pub fn from_rgb(r: i32, g: i32, b: i32) -> [f32; 3] {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let brightness = float(most) / 255.0;
    let saturation = if most == 0 { 0.0 } else { float(most - least) / float(most) };
    if saturation == 0.0 {
        return [0.0, saturation, brightness];
    }
    let span = float(most - least);
    let [red, green, blue] = [r, g, b].map(|channel| float(most - channel) / span);
    let turn = if r == most {
        blue - green
    } else if g == most {
        2.0 + red - blue
    } else {
        4.0 + green - red
    };
    let hue = turn / 6.0;
    [if hue < 0.0 { hue + 1.0 } else { hue }, saturation, brightness]
}

/// `of(argb, hue)`: an ARGB as [`from_rgb`] reads it, a grey keeping `hue`: it has none of its own (B651).
#[must_use]
pub fn of(argb: u32, hue: f32) -> [f32; 3] {
    let [_, r, g, b] = argb.to_be_bytes().map(i32::from);
    let [own, saturation, brightness] = from_rgb(r, g, b);
    [if saturation == 0.0 { hue } else { own }, saturation, brightness]
}

/// `toRgb(hue, saturation, brightness)`: the three channels, any number a hue.
#[must_use]
#[allow(clippy::many_single_char_names)] // `java.awt.Color.HSBtoRGB`'s own names.
pub fn to_rgb(hue: f32, saturation: f32, brightness: f32) -> [u8; 3] {
    let channel = |v: f32| u8::try_from(float_to_int(v * 255.0 + 0.5) & 0xff).unwrap_or(0);
    if saturation == 0.0 {
        return [channel(brightness); 3];
    }
    let whole = |v: f32| narrow(f64::from(v).floor());
    let h = (hue - whole(hue)) * 6.0;
    let f = h - whole(h);
    let p = brightness * (1.0 - saturation);
    let q = brightness * (1.0 - saturation * f);
    let t = brightness * (1.0 - saturation * (1.0 - f));
    match float_to_int(h) {
        0 => [brightness, t, p],
        1 => [q, brightness, p],
        2 => [p, brightness, t],
        3 => [p, q, brightness],
        4 => [t, p, brightness],
        5 => [brightness, p, q],
        _ => return [0; 3],
    }
    .map(channel)
}
