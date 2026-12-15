//! R0's type specimen drawn by the kit (`docs/rust/R3.md`): each brief `cargo xtask specimen --brief` writes, drawn
//! with the kit's own fonts and text, and written as a picture and a sidecar `cargo xtask specimen --candidate` reads.
//!
//! ```text
//! cargo run -p neue-kit --release --example specimen -- --brief <folder> --out <folder>
//! ```
//!
//! The specimen is content, not chrome: its swatches are filled squares, which Neue UI's law refuses in the kit itself.
//! `FreeType` reads `FREETYPE_PROPERTIES` as it starts, and a setting there would change every glyph, so a run with it
//! set is refused rather than drawn.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use neue_kit::fonts::Fonts;
use neue_kit::text::{self, Raster};
use neue_kit::tokens::{self, TypeRole};
use serde::{Deserialize, Serialize, Serializer};
use skia_safe::textlayout::Paragraph;
use skia_safe::{EncodedImageFormat, Paint, Rect, surfaces};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Brief {
    name: String,
    density: f32,
    canvas: Canvas,
    tokens: BTreeMap<String, String>,
    styles: BTreeMap<String, Style>,
    lines: Vec<Line>,
    swatches: Vec<Swatch>,
    drawn_with: DrawnWith,
}

#[derive(Deserialize)]
struct Canvas {
    width: i32,
    height: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Style {
    font: String,
    size: f32,
    line_height: f32,
    letter_spacing_thousandths_of_em: f32,
    line_height_alignment: String,
    line_height_trim: String,
    weight: i32,
}

#[derive(Deserialize)]
struct Line {
    text: String,
    style: String,
    colour: String,
    x: f32,
    y: f32,
}

#[derive(Deserialize)]
struct Swatch {
    layers: Vec<String>,
    size: f32,
    x: f32,
    y: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DrawnWith {
    smoothing: String,
    hinting: String,
    subpixel_positioning: bool,
    auto_hinting_forced: bool,
}

impl Brief {
    fn token(&self, name: &str) -> Result<skia_safe::Color, String> {
        tokens::color(self.tokens.get(name).ok_or_else(|| format!("no token named {name}"))?)
    }

    fn role(&self, name: &str) -> Result<TypeRole, String> {
        let style = self.styles.get(name).ok_or_else(|| format!("no style named {name}"))?;
        if style.line_height_alignment != "center" || style.line_height_trim != "none" {
            return Err(format!("style {name}: the kit draws centred line heights, untrimmed"));
        }
        Ok(TypeRole {
            font: style.font.clone(),
            weight: style.weight,
            size: style.size,
            line_height: style.line_height,
            letter_spacing_thousandths_of_em: style.letter_spacing_thousandths_of_em,
        })
    }
}

#[derive(Serialize)]
struct Sidecar<'a> {
    name: &'a str,
    renderer: Renderer,
    settings: Vec<String>,
    lines: Vec<Measures>,
}

#[derive(Serialize)]
struct Renderer {
    name: &'static str,
    version: &'static str,
}

#[derive(Serialize)]
struct Measures {
    #[serde(rename = "box")]
    bounds: Pair,
    measured: Measured,
}

#[derive(Serialize)]
struct Pair {
    #[serde(serialize_with = "number")]
    width: f64,
    #[serde(serialize_with = "number")]
    height: f64,
}

#[derive(Serialize)]
struct Measured {
    #[serde(serialize_with = "number")]
    width: f64,
    #[serde(serialize_with = "number")]
    baseline: f64,
}

/// A whole number without a fraction, anything else in full, and what is not a number as null.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn number<S: Serializer>(value: &f64, to: S) -> Result<S::Ok, S::Error> {
    if value.fract() == 0.0 && value.abs() < 1e15 { to.serialize_i64(*value as i64) } else { to.serialize_f64(*value) }
}

fn measures(paragraph: &mut Paragraph) -> Measures {
    let (width, baseline) = match paragraph.get_line_metrics().as_slice() {
        [line] => (line.width, line.baseline),
        _ => (f64::NAN, f64::NAN),
    };
    Measures {
        bounds: Pair { width: paragraph.max_width().into(), height: paragraph.height().into() },
        measured: Measured { width, baseline },
    }
}

fn draw(brief_file: &Path, out: &Path) -> Result<(), String> {
    let json = fs::read(brief_file).map_err(|e| format!("{}: {e}", brief_file.display()))?;
    let brief: Brief = serde_json::from_slice(&json).map_err(|e| format!("{}: {e}", brief_file.display()))?;
    if brief.drawn_with.auto_hinting_forced {
        return Err("SkParagraph has no setting that forces auto-hinting".into());
    }
    let raster =
        Raster::named(&brief.drawn_with.smoothing, &brief.drawn_with.hinting, brief.drawn_with.subpixel_positioning)?;
    // Made anew for every picture, so no picture depends on the glyphs or shapes of the ones before it.
    let fonts = Fonts::new()?;
    let density = brief.density;
    let size = (brief.canvas.width, brief.canvas.height);
    let mut surface = surfaces::raster_n32_premul(size).ok_or("no raster surface of the canvas's size")?;
    let canvas = surface.canvas();
    canvas.clear(brief.token("paper")?);
    for swatch in &brief.swatches {
        let edge = swatch.size * density;
        let square = Rect::from_xywh(swatch.x * density, swatch.y * density, edge, edge);
        for layer in &swatch.layers {
            let mut paint = Paint::default();
            paint.set_color(brief.token(layer)?);
            canvas.draw_rect(square, &paint);
        }
    }
    let mut lines = Vec::new();
    for (index, line) in brief.lines.iter().enumerate() {
        let role = brief.role(&line.style)?;
        let mut paragraph = text::words(&fonts, &role, brief.token(&line.colour)?, density, raster, &line.text);
        if paragraph.line_number() != 1 || paragraph.unresolved_glyphs() != Some(0) {
            return Err(format!("{}: line {} is not one line of the role's own glyphs", brief.name, index + 1));
        }
        paragraph.paint(canvas, (line.x * density, line.y * density));
        lines.push(measures(&mut paragraph));
    }
    let pixels = surface.peek_pixels().ok_or("the surface's pixels cannot be read")?;
    let png = pixels.encode(EncodedImageFormat::PNG, None).ok_or("the picture could not be encoded")?;
    fs::write(out.join(format!("{}.png", brief.name)), png).map_err(|e| e.to_string())?;
    let sidecar = Sidecar {
        name: &brief.name,
        renderer: Renderer {
            name: "neue-kit: SkParagraph on a CPU raster surface",
            version: "skia-safe 0.93.1, Skia m145",
        },
        settings: vec![format!(
            "the kit's own text (neue_kit::text::words) at the brief's raster settings: {:?}, {:?}, subpixel {}",
            raster.edging, raster.hinting, raster.subpixel
        )],
        lines,
    };
    let mut text = serde_json::to_string_pretty(&sidecar).map_err(|e| e.to_string())?;
    text.push('\n');
    fs::write(out.join(format!("{}.json", brief.name)), text).map_err(|e| e.to_string())
}

fn run() -> Result<usize, String> {
    if std::env::var_os("FREETYPE_PROPERTIES").is_some() {
        return Err("FREETYPE_PROPERTIES is set, and it would change every glyph: unset it and run again".into());
    }
    let mut args = std::env::args().skip(1);
    let (mut briefs, mut out) = (None, None);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--brief" => briefs = args.next().map(PathBuf::from),
            "--out" => out = args.next().map(PathBuf::from),
            other => return Err(format!("{other}: the specimen takes --brief <folder> --out <folder>")),
        }
    }
    let (Some(briefs), Some(out)) = (briefs, out) else {
        return Err("the specimen takes --brief <folder> --out <folder>".into());
    };
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut files: Vec<PathBuf> = fs::read_dir(&briefs)
        .map_err(|e| format!("{}: {e}", briefs.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for file in &files {
        draw(file, &out)?;
    }
    Ok(files.len())
}

fn main() -> ExitCode {
    match run() {
        Ok(drawn) => {
            println!("specimen: {drawn} pictures drawn by the kit");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("specimen: {why}");
            ExitCode::FAILURE
        }
    }
}
