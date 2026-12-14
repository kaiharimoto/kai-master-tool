//! The reference: what Kotlin's studio drew and measured, read whole or refused.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::picture::{Picture, distance, parse_argb, parse_rgb, sha256, show_rgb};
use crate::{BAND_MARGIN_DP, CANVAS_DP, FORMAT, INK_LEVEL, MANIFEST, SPECIMEN};

/// `manifest.json`: every file of the reference by its hash.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The format's number, [`FORMAT`].
    pub format: u32,
    /// Which specimen this is, [`SPECIMEN`].
    pub specimen: String,
    /// What wrote it, for a person.
    pub generator: String,
    /// The commit the Kotlin app was at when it was drawn.
    pub commit: String,
    /// The pictures, in the order they were drawn.
    pub pictures: Vec<Entry>,
    /// The pictures drawn wrong on purpose.
    pub controls: Vec<ControlEntry>,
}

/// A picture in the manifest.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The picture's name: its files are `<name>.png` and `<name>.json`.
    pub name: String,
    /// The SHA-256 of the PNG file.
    pub png: String,
    /// The SHA-256 of the sidecar.
    pub sidecar: String,
    /// The SHA-256 of the pixels.
    pub pixels: String,
}

/// A wrong picture in the manifest.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlEntry {
    /// The fault's word: its files are in `controls/<fault>/`.
    pub fault: String,
    /// What is wrong with it, for a person.
    pub what: String,
    /// The picture it stands in for.
    pub name: String,
    /// The SHA-256 of the PNG file.
    pub png: String,
    /// The SHA-256 of the sidecar.
    pub sidecar: String,
    /// The SHA-256 of the pixels.
    pub pixels: String,
}

/// A picture's sidecar: the specimen's description and what Kotlin measured when it drew it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidecar {
    /// The format's number, [`FORMAT`].
    pub format: u32,
    /// Which specimen this is, [`SPECIMEN`].
    pub specimen: String,
    /// The picture's name.
    pub name: String,
    /// The fault, in a picture drawn wrong on purpose.
    #[serde(default)]
    pub fault: Option<String>,
    /// `light`, `dark` or `material`.
    pub look: String,
    /// Whether High contrast is on.
    pub high: bool,
    /// Pixels to a dp: 1 or 2.
    pub density: u32,
    /// The picture's size.
    pub canvas: Canvas,
    /// The look's colours as `#AARRGGBB`, by name.
    pub tokens: BTreeMap<String, String>,
    /// The type styles, by name.
    pub styles: BTreeMap<String, Style>,
    /// The lines of text, from the top.
    pub lines: Vec<Line>,
    /// The squares of colour.
    pub swatches: Vec<Swatch>,
    /// The page's own colour as it came out, `#RRGGBB`.
    #[serde(rename = "paperDrawn")]
    pub paper_drawn: String,
    /// The font files by name, each its SHA-256.
    pub fonts: BTreeMap<String, String>,
    /// What drew the picture and how it sets text.
    pub renderer: Value,
    /// The pixels' hash.
    pub pixels: Pixels,
}

/// A picture's size, in pixels and in dp.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Dp across.
    #[serde(rename = "widthDp")]
    pub width_dp: u32,
    /// Dp down.
    #[serde(rename = "heightDp")]
    pub height_dp: u32,
}

/// A type style: one cut at one size on one line height.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Style {
    /// The font file's name.
    pub font: String,
    /// The weight: 400 or 500.
    pub weight: u32,
    /// The size in sp, which at font scale 1 is dp.
    pub size: u32,
    /// The line's height in sp.
    #[serde(rename = "lineHeight")]
    pub line_height: u32,
    /// Tracking in thousandths of an em.
    #[serde(rename = "letterSpacingThousandthsOfEm")]
    pub tracking: i32,
}

/// One line of text and what it measured.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// The words.
    pub text: String,
    /// Its style, a key of [`Sidecar::styles`].
    pub style: String,
    /// Its colour, a key of [`Sidecar::tokens`].
    pub colour: String,
    /// The left of its box, in dp.
    pub x: u32,
    /// The top of its box, in dp.
    pub y: u32,
    /// The box the line took, in pixels.
    #[serde(rename = "box")]
    pub frame: Frame,
    /// What its layout measured, in pixels from the box's corner.
    pub measured: Measured,
}

/// A box's size in pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
}

/// A line's layout, in pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Measured {
    /// From the line's left to its right: the sum of its glyphs' advances, kerning and tracking in.
    pub width: f64,
    /// Where the line starts.
    pub left: f64,
    /// The line's top.
    pub top: f64,
    /// The baseline, from the box's top.
    pub baseline: f64,
    /// The line's bottom.
    pub bottom: f64,
}

/// A square of colour: its layers, the first drawn first.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Swatch {
    /// What it shows, for a person.
    pub name: String,
    /// Its left, in dp.
    pub x: u32,
    /// Its top, in dp.
    pub y: u32,
    /// Its side, in dp.
    pub size: u32,
    /// The tokens drawn, the first at the bottom.
    pub layers: Vec<String>,
    /// The colour it came out as, `#RRGGBB`.
    pub drawn: String,
}

/// A picture's pixels by their hash.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pixels {
    /// The SHA-256 of the pixels as [`Picture`] holds them.
    pub sha256: String,
    /// How the hashed bytes are laid out, for a person.
    pub layout: String,
}

/// A picture with its sidecar.
#[derive(Clone, Debug)]
pub struct Shot {
    /// What Kotlin said about it.
    pub sidecar: Sidecar,
    /// The sidecar's bytes, as they are on disk.
    pub sidecar_bytes: Vec<u8>,
    /// What Kotlin drew.
    pub picture: Picture,
}

/// A picture drawn wrong on purpose.
#[derive(Clone, Debug)]
pub struct Control {
    /// The fault's word.
    pub fault: String,
    /// What is wrong, for a person.
    pub what: String,
    /// The wrong picture, under the name of the one it stands in for.
    pub shot: Shot,
}

/// The whole reference, read and checked.
#[derive(Clone, Debug)]
pub struct Reference {
    /// The manifest.
    pub manifest: Manifest,
    /// The pictures by name.
    pub shots: BTreeMap<String, Shot>,
    /// The pictures drawn wrong on purpose.
    pub controls: Vec<Control>,
}

/// The names a reference must hold: three looks, standard and High contrast, at density 1 and 2.
pub fn expected_names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for look in ["light", "dark", "material"] {
        for high in ["", "-high"] {
            for density in [1, 2] {
                names.insert(format!("specimen-{look}{high}-{density}x"));
            }
        }
    }
    names
}

/// The rows a line's comparison covers: its box and [`BAND_MARGIN_DP`] above and below, across the whole page.
pub fn band(line: &Line, density: u32) -> (u32, u32) {
    let top = (line.y.saturating_sub(BAND_MARGIN_DP)) * density;
    let bottom = line.y * density + line.frame.height + BAND_MARGIN_DP * density;
    (top, bottom)
}

/// A swatch's square in pixels: left, top, right, bottom.
pub fn square(swatch: &Swatch, density: u32) -> (u32, u32, u32, u32) {
    (swatch.x * density, swatch.y * density, (swatch.x + swatch.size) * density, (swatch.y + swatch.size) * density)
}

impl Reference {
    /// Reads the folder, or says what is wrong with it.
    ///
    /// Refused: a file the manifest does not name, a file whose hash is not the manifest's, a set of pictures that
    /// is not [`expected_names`], a picture that is not what its sidecar says (its size, its pixels' hash, its
    /// swatches, its page), sidecars that do not describe one specimen, and ink outside the lines' bands.
    pub fn read(dir: &Path) -> Result<Self, String> {
        let manifest: Manifest = parse(&read(&dir.join(MANIFEST))?, MANIFEST)?;
        if manifest.format != FORMAT || manifest.specimen != SPECIMEN {
            return Err(format!(
                "{MANIFEST} is format {} of specimen {:?}: this reads format {FORMAT} of {SPECIMEN:?}",
                manifest.format, manifest.specimen
            ));
        }
        let names: Vec<&str> = manifest.pictures.iter().map(|entry| entry.name.as_str()).collect();
        let listed: BTreeSet<String> = names.iter().map(|&name| name.to_owned()).collect();
        if listed.len() != names.len() || listed != expected_names() {
            return Err(format!("{MANIFEST} lists {names:?}: a reference is exactly {:?}", expected_names()));
        }
        let mut known: BTreeSet<String> = BTreeSet::from([MANIFEST.to_owned()]);
        let mut shots = BTreeMap::new();
        for entry in &manifest.pictures {
            let shot = read_shot(dir, "", &entry.name, &entry.png, &entry.sidecar, &entry.pixels, None)?;
            known.insert(format!("{}.png", entry.name));
            known.insert(format!("{}.json", entry.name));
            shots.insert(entry.name.clone(), shot);
        }
        let mut controls = Vec::new();
        let mut faults = BTreeSet::new();
        for entry in &manifest.controls {
            if !faults.insert(entry.fault.clone()) || !entry.fault.bytes().all(|b| b.is_ascii_lowercase()) {
                return Err(format!("{MANIFEST} names the control {:?} twice, or it is not a plain word", entry.fault));
            }
            if !shots.contains_key(&entry.name) {
                return Err(format!(
                    "the control {:?} stands in for {:?}, which is not a picture",
                    entry.fault, entry.name
                ));
            }
            let folder = format!("controls/{}/", entry.fault);
            let shot =
                read_shot(dir, &folder, &entry.name, &entry.png, &entry.sidecar, &entry.pixels, Some(&entry.fault))?;
            known.insert(format!("{folder}{}.png", entry.name));
            known.insert(format!("{folder}{}.json", entry.name));
            controls.push(Control { fault: entry.fault.clone(), what: entry.what.clone(), shot });
        }
        let present = files(dir, "")?;
        if let Some(extra) = present.difference(&known).next() {
            return Err(format!("{extra} is in {} and the manifest does not name it", dir.display()));
        }
        let reference = Self { manifest, shots, controls };
        reference.one_specimen()?;
        Ok(reference)
    }

    /// The picture every other is checked against for the specimen's description.
    fn first(&self) -> &Shot {
        self.shots.values().next().expect("a reference holds twelve pictures")
    }

    /// Every sidecar describes the same lines, swatches, styles and fonts: there is one specimen. A picture drawn
    /// wrong on purpose says the same words in the same places; its styles are its fault's to change.
    fn one_specimen(&self) -> Result<(), String> {
        let first = &self.first().sidecar;
        let same_words =
            |side: &Sidecar| {
                let lines = side.lines.len() == first.lines.len()
                    && side.lines.iter().zip(&first.lines).all(|(a, b)| {
                        (&a.text, &a.style, &a.colour, a.x, a.y) == (&b.text, &b.style, &b.colour, b.x, b.y)
                    });
                let swatches =
                    side.swatches.len() == first.swatches.len()
                        && side.swatches.iter().zip(&first.swatches).all(|(a, b)| {
                            (&a.name, a.x, a.y, a.size, &a.layers) == (&b.name, b.x, b.y, b.size, &b.layers)
                        });
                lines && swatches && side.fonts == first.fonts
            };
        for side in self.shots.values().map(|shot| &shot.sidecar) {
            if !same_words(side) || side.styles != first.styles {
                return Err(format!("{} describes another specimen than {}", side.name, first.name));
            }
        }
        for wrong in &self.controls {
            if !same_words(&wrong.shot.sidecar) {
                return Err(format!(
                    "the wrong picture {:?} describes another specimen than {}",
                    wrong.fault, first.name
                ));
            }
        }
        Ok(())
    }

    /// Holds the reference to `fixtures/ui/tokens.json`, the file Kotlin's own tests keep true, and to the font
    /// files in the tree: the specimen was drawn with the tokens and the cuts the app has now.
    pub fn check_tokens(&self, tokens: &Value, fonts: &Path) -> Result<(), String> {
        for shot in self.shots.values() {
            let side = &shot.sidecar;
            let key = format!("{}{}", side.look, if side.high { "-high" } else { "" });
            let look =
                tokens.pointer(&format!("/looks/{key}")).ok_or_else(|| format!("tokens.json has no look {key:?}"))?;
            for (name, colour) in &side.tokens {
                if look.get(name).and_then(Value::as_str) != Some(colour.as_str()) {
                    return Err(format!(
                        "{}: {name} is {colour}, and tokens.json says {}",
                        side.name,
                        look.get(name).unwrap_or(&Value::Null)
                    ));
                }
            }
        }
        let first = &self.first().sidecar;
        for (name, style) in &first.styles {
            let held =
                tokens.pointer(&format!("/type/{name}")).ok_or_else(|| format!("tokens.json has no style {name:?}"))?;
            let number = |key: &str| held.get(key).and_then(Value::as_i64);
            let same = held.get("font").and_then(Value::as_str) == Some(style.font.as_str())
                && number("weight") == Some(i64::from(style.weight))
                && number("size") == Some(i64::from(style.size))
                && number("lineHeight") == Some(i64::from(style.line_height))
                && number("letterSpacingThousandthsOfEm") == Some(i64::from(style.tracking));
            if !same {
                return Err(format!("the style {name:?} is {style:?}, and tokens.json says {held}"));
            }
        }
        for (name, hash) in &first.fonts {
            let held = tokens.pointer(&format!("/fonts/{name}/sha256")).and_then(Value::as_str);
            if held != Some(hash.as_str()) {
                return Err(format!("the specimen was drawn with {name} {hash}, and tokens.json says {held:?}"));
            }
            let file = read(&fonts.join(name))?;
            if sha256(&file) != *hash {
                return Err(format!(
                    "{} is not the file the specimen was drawn with ({hash})",
                    fonts.join(name).display()
                ));
            }
        }
        Ok(())
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse<T: for<'a> Deserialize<'a>>(bytes: &[u8], what: &str) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("{what}: {e}"))
}

/// Every file under `dir`, by its path from it with `/` between the parts.
fn files(dir: &Path, prefix: &str) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type().map_err(|e| format!("{name}: {e}"))?.is_dir() {
            found.extend(files(&entry.path(), &format!("{name}/"))?);
        } else {
            found.insert(name);
        }
    }
    Ok(found)
}

fn read_shot(
    dir: &Path,
    folder: &str,
    name: &str,
    png: &str,
    sidecar: &str,
    pixels: &str,
    fault: Option<&str>,
) -> Result<Shot, String> {
    let what = format!("{folder}{name}");
    let png_bytes = read(&dir.join(format!("{what}.png")))?;
    let sidecar_bytes = read(&dir.join(format!("{what}.json")))?;
    if sha256(&png_bytes) != png {
        return Err(format!("{what}.png is not the file the manifest names"));
    }
    if sha256(&sidecar_bytes) != sidecar {
        return Err(format!("{what}.json is not the file the manifest names"));
    }
    let side: Sidecar = parse(&sidecar_bytes, &format!("{what}.json"))?;
    let picture = Picture::decode(&png_bytes).map_err(|why| format!("{what}.png: {why}"))?;
    if picture.sha256() != pixels || side.pixels.sha256 != pixels {
        return Err(format!("{what}: its pixels are not the ones its sidecar and the manifest name"));
    }
    if side.format != FORMAT || side.specimen != SPECIMEN || side.name != name || side.fault.as_deref() != fault {
        return Err(format!(
            "{what}.json says it is {:?} of {:?} with fault {:?}",
            side.name, side.specimen, side.fault
        ));
    }
    let shot = Shot { sidecar: side, sidecar_bytes, picture };
    check_shot(&shot).map_err(|why| format!("{what}: {why}"))?;
    Ok(shot)
}

/// A picture is what its own sidecar says it is.
fn check_shot(shot: &Shot) -> Result<(), String> {
    let (side, picture) = (&shot.sidecar, &shot.picture);
    let k = side.density;
    let named = format!("specimen-{}{}-{k}x", side.look, if side.high { "-high" } else { "" });
    if side.name != named || !(k == 1 || k == 2) {
        return Err(format!(
            "it says it is {} at density {k}{}",
            side.look,
            if side.high { ", High contrast" } else { "" }
        ));
    }
    let canvas =
        Canvas { width: CANVAS_DP.0 * k, height: CANVAS_DP.1 * k, width_dp: CANVAS_DP.0, height_dp: CANVAS_DP.1 };
    if side.canvas != canvas || (picture.width(), picture.height()) != (canvas.width, canvas.height) {
        return Err(format!(
            "the page is {:?} and the picture {} x {}",
            side.canvas,
            picture.width(),
            picture.height()
        ));
    }
    let paper = parse_rgb(&side.paper_drawn)?;
    if token(side, "paper")? != (255, paper) {
        return Err(format!(
            "the page came out {} and the paper token is {:?}",
            side.paper_drawn,
            side.tokens.get("paper")
        ));
    }
    if side.lines.is_empty() || side.swatches.is_empty() {
        return Err("no lines, or no swatches".to_owned());
    }
    let bands = check_lines(shot, paper)?;
    let squares = check_swatches(shot, paper, &bands)?;
    // Everything else is the page: a line whose ink left its band would be compared as something it is not.
    for y in 0..canvas.height {
        if bands.iter().any(|&(a, b)| a <= y && y < b) {
            continue;
        }
        for x in 0..canvas.width {
            if squares.iter().any(|&(l, t, r, b)| l <= x && x < r && t <= y && y < b) {
                continue;
            }
            if picture.rgb(x, y) != paper {
                return Err(format!(
                    "{x},{y} is {} outside every line's band and every swatch",
                    show_rgb(picture.rgb(x, y))
                ));
            }
        }
    }
    Ok(())
}

/// A token of the sidecar's: how opaque it is, and its colour.
fn token(side: &Sidecar, name: &str) -> Result<(u8, [u8; 3]), String> {
    side.tokens.get(name).ok_or_else(|| format!("no token {name:?}")).and_then(|text| parse_argb(text))
}

/// Lines: each on its style's line height, inside the page, holding ink, its band clear of the next one's. Answers
/// the bands.
fn check_lines(shot: &Shot, paper: [u8; 3]) -> Result<Vec<(u32, u32)>, String> {
    let (side, picture) = (&shot.sidecar, &shot.picture);
    let k = side.density;
    let mut bands: Vec<(u32, u32)> = Vec::new();
    for (i, line) in side.lines.iter().enumerate() {
        let style = side
            .styles
            .get(&line.style)
            .ok_or_else(|| format!("line {} is set in {:?}, which is not a style", i + 1, line.style))?;
        token(side, &line.colour)?;
        let (top, bottom) = band(line, k);
        let inside =
            line.x * k + line.frame.width <= picture.width() && bottom <= picture.height() && line.y >= BAND_MARGIN_DP;
        if line.frame.height != style.line_height * k || !inside {
            return Err(format!(
                "line {} is {:?} at {},{}: not one line of its style inside the page",
                i + 1,
                line.frame,
                line.x,
                line.y
            ));
        }
        if bands.last().is_some_and(|&(_, last)| top < last) {
            return Err(format!("line {}'s band begins before the band above it ends", i + 1));
        }
        let inked = (top..bottom).any(|y| (0..picture.width()).any(|x| distance(picture.rgb(x, y), paper) > INK_LEVEL));
        if !inked {
            return Err(format!("line {} has no ink in its band", i + 1));
        }
        bands.push((top, bottom));
    }
    Ok(bands)
}

/// Swatches: each one flat colour, the colour its layers come to, clear of every line's band. Answers their squares.
fn check_swatches(shot: &Shot, paper: [u8; 3], bands: &[(u32, u32)]) -> Result<Vec<(u32, u32, u32, u32)>, String> {
    let (side, picture) = (&shot.sidecar, &shot.picture);
    let mut squares = Vec::new();
    for swatch in &side.swatches {
        let (left, top, right, bottom) = square(swatch, side.density);
        let outside = right > picture.width() || bottom > picture.height();
        if outside || bands.iter().any(|&(a, b)| top < b && a < bottom) {
            return Err(format!("the swatch {:?} is outside the page or inside a line's band", swatch.name));
        }
        let drawn = parse_rgb(&swatch.drawn)?;
        for y in top..bottom {
            for x in left..right {
                if picture.rgb(x, y) != drawn {
                    return Err(format!(
                        "the swatch {:?} is {} at {x},{y}, not {}",
                        swatch.name,
                        show_rgb(picture.rgb(x, y)),
                        swatch.drawn
                    ));
                }
            }
        }
        let mut expected = paper.map(f64::from);
        for layer in &swatch.layers {
            let (alpha, colour) = token(side, layer)?;
            let a = f64::from(alpha) / 255.0;
            for (channel, colour) in expected.iter_mut().zip(colour) {
                *channel = f64::from(colour) * a + *channel * (1.0 - a);
            }
        }
        // One level of room: how a renderer rounds eight-bit blending is its own, and the reference is Skia's.
        if drawn.iter().zip(expected).any(|(&drawn, expected)| (f64::from(drawn) - expected).abs() > 1.0) {
            return Err(format!(
                "the swatch {:?} came out {} and its layers come to {expected:?}",
                swatch.name, swatch.drawn
            ));
        }
        squares.push((left, top, right, bottom));
    }
    Ok(squares)
}
