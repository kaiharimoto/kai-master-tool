//! The brief: one JSON file a picture, saying what to draw. Lengths are in dp, and a dp is `density` pixels.
//! Only the keys the drawing reads are named here.

use serde::Deserialize;
use skia_safe::Color;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Brief {
    pub name: String,
    pub density: f32,
    pub canvas: Canvas,
    pub tokens: BTreeMap<String, String>,
    pub styles: BTreeMap<String, Style>,
    pub lines: Vec<Line>,
    pub swatches: Vec<Swatch>,
    pub drawn_with: DrawnWith,
}

/// The picture's size in pixels.
#[derive(Deserialize)]
pub struct Canvas {
    pub width: i32,
    pub height: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    /// A file in the fonts folder.
    pub font: String,
    pub size: f32,
    pub line_height: f32,
    pub letter_spacing_thousandths_of_em: f32,
    pub line_height_alignment: String,
    pub line_height_trim: String,
    pub weight: i32,
}

/// One line of text, with the top-left corner of its box.
#[derive(Deserialize)]
pub struct Line {
    pub text: String,
    pub style: String,
    pub colour: String,
    pub x: f32,
    pub y: f32,
}

/// A square filled with each token of `layers` in turn, the first at the bottom.
#[derive(Deserialize)]
pub struct Swatch {
    pub layers: Vec<String>,
    pub size: f32,
    pub x: f32,
    pub y: f32,
}

/// What drew the reference: its engine, named in the sidecar, and its text settings, which this drawing takes over.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawnWith {
    pub name: String,
    pub skia: String,
    pub skiko: String,
    pub smoothing: String,
    pub hinting: String,
    pub subpixel_positioning: bool,
    pub auto_hinting_forced: bool,
}

impl Brief {
    /// A token's colour. The brief writes `#AARRGGBB`, the alpha straight and first, which is Skia's own order.
    pub fn token(&self, name: &str) -> Result<Color, String> {
        let text = self.tokens.get(name).ok_or_else(|| format!("no token named {name}"))?;
        let hex = text.strip_prefix('#').filter(|hex| hex.len() == 8);
        let argb = hex.and_then(|hex| u32::from_str_radix(hex, 16).ok());
        argb.map(Color::new).ok_or_else(|| format!("token {name} is not #AARRGGBB: {text}"))
    }
}
