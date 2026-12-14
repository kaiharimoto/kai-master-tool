//! What a trial is handed: what to draw, and nothing Kotlin measured or drew.
//!
//! A render that is given the reference's pictures and measures can hand them back. So a trial's program reads a
//! brief, one file a picture, which holds the page, the tokens, the styles, each line's words and place and each
//! swatch's layers, and none of the answers: no measured width or baseline, no drawn colour, no pixels.
//!
//! It also says what Kotlin's picture was drawn with (`drawnWith`: the engine and its text settings, as the studio
//! read them from Compose) and how each style sets its line height, from `fixtures/ui/tokens.json`. Those are what a
//! render aims at, and a render that leaves its toolkit's defaults where they differ is measuring the defaults.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use crate::reference::{Reference, Shot};

/// The keys of a sidecar that say what to draw.
const PAGE: [&str; 10] =
    ["format", "specimen", "name", "look", "high", "density", "canvas", "tokens", "styles", "fonts"];
/// A line's: its words, its style and colour by name, and where its box begins, in dp.
const LINE: [&str; 5] = ["text", "style", "colour", "x", "y"];
/// A swatch's: where it is, in dp, and the tokens laid over one another, the first opaque.
const SWATCH: [&str; 5] = ["name", "x", "y", "size", "layers"];

/// The keys of a sidecar that are answers. A brief holds none of them, at any depth.
pub const ANSWERS: [&str; 5] = ["box", "measured", "drawn", "paperDrawn", "pixels"];

/// How a style sets its line height: kept in the tokens file, beside the style's size.
const LINE_HEIGHT: [&str; 2] = ["lineHeightAlignment", "lineHeightTrim"];

/// One picture's brief. `tokens` is `fixtures/ui/tokens.json`, which the reference has been held to.
pub fn brief(shot: &Shot, tokens: &Value) -> Result<Value, String> {
    let name = &shot.sidecar.name;
    let whole: Value = serde_json::from_slice(&shot.sidecar_bytes).map_err(|e| format!("{name}.json: {e}"))?;
    let mut brief = keep(&whole, &PAGE, name)?;
    for (style, held) in brief.get_mut("styles").and_then(Value::as_object_mut).into_iter().flatten() {
        let rules =
            tokens.pointer(&format!("/type/{style}")).ok_or_else(|| format!("tokens.json has no style {style:?}"))?;
        let held = held.as_object_mut().ok_or_else(|| format!("{name}.json: the style {style:?} is not an object"))?;
        held.extend(keep(rules, &LINE_HEIGHT, "tokens")?);
    }
    let drawn_with = whole.get("renderer").ok_or_else(|| format!("{name}.json has no \"renderer\""))?;
    brief.insert("drawnWith".to_owned(), drawn_with.clone());
    for (key, keys) in [("lines", &LINE), ("swatches", &SWATCH)] {
        let entries = whole.get(key).and_then(Value::as_array).ok_or_else(|| format!("{name}.json has no {key}"))?;
        let kept: Result<Vec<Value>, String> =
            entries.iter().map(|entry| keep(entry, keys, name).map(Value::Object)).collect();
        brief.insert(key.to_owned(), Value::Array(kept?));
    }
    Ok(Value::Object(brief))
}

fn keep(from: &Value, keys: &[&str], name: &str) -> Result<Map<String, Value>, String> {
    keys.iter()
        .map(|&key| {
            let value = from.get(key).ok_or_else(|| format!("{name}.json has no {key:?}"))?;
            Ok((key.to_owned(), value.clone()))
        })
        .collect()
}

/// Writes `<name>.json` for each of the reference's twelve pictures into `dir`, which it makes.
pub fn write(reference: &Reference, tokens: &Value, dir: &Path) -> Result<usize, String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, shot) in &reference.shots {
        let text = serde_json::to_string_pretty(&brief(shot, tokens)?).map_err(|e| format!("{name}: {e}"))?;
        let file = dir.join(format!("{name}.json"));
        fs::write(&file, text + "\n").map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(reference.shots.len())
}
