//! `cargo xtask traced [--check] [--from <folder>]`: Ai's head and Chessy's ears as traced, written into the port.
//!
//! Kotlin's `AvatarGeometry` and `ChessyEars` are written by scripts from the approved drawings (`tools/avatar/gen.py`,
//! `tools/chessy/ears.py`). The `traced-art` lane records every number of both, and this writes them down for Rust from
//! `fixtures/parity/traced-art.json`, so none is typed by hand and a drawing traced again moves both languages.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::args::{Args, Takes};
use crate::repository;

const HEAD: &str = "rust/crates/neue-core/src/ai/avatar/avatar_geometry.rs";
const EARS: &str = "rust/crates/neue-core/src/ai/chessy/chessy_ears.rs";
const FIXTURE: &str = "traced-art.json";

/// Writes both files from the fixture, or with `--check` says whether they are what the fixture makes.
///
/// # Errors
///
/// An argument it does not take, a fixture it cannot read, or with `--check`, a file that is not what it makes.
pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("traced", args, &[("--check", Takes::Nothing), ("--from", Takes::One)])?;
    let root = repository();
    let folder = args.one("--from").map_or_else(|| root.join("fixtures/parity"), PathBuf::from);
    for (file, written) in made(&folder)? {
        let target = root.join(file);
        if args.has("--check") {
            let found = fs::read_to_string(&target).map_err(|e| format!("{file}: {e}"))?;
            if found != written {
                return Err(format!("{file} is not what {FIXTURE} makes: run `cargo xtask traced` and commit it"));
            }
            println!("traced: {file} is what the fixture makes");
        } else {
            fs::write(&target, &written).map_err(|e| format!("{file}: {e}"))?;
            println!("traced: wrote {file}");
        }
    }
    Ok(())
}

fn made(folder: &std::path::Path) -> Result<[(&'static str, String); 2], String> {
    let fixture = folder.join(FIXTURE);
    let text = fs::read_to_string(&fixture).map_err(|e| format!("{}: {e}", fixture.display()))?;
    let lane: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", fixture.display()))?;
    let case = |name: &str| {
        let cases = lane["cases"].as_array().ok_or("no cases")?;
        cases.iter().find(|c| c["name"] == name).map(|c| &c["expect"]).ok_or(format!("{FIXTURE} has no case {name}"))
    };
    Ok([(HEAD, head(case("head")?)?), (EARS, ears(case("ears")?)?)])
}

/// A number as Kotlin writes a float, checked to be one.
fn number(text: &str) -> Result<&str, String> {
    match text.parse::<f32>() {
        Ok(x) if x.is_finite() && text.contains('.') => Ok(text),
        _ => Err(format!("{text:?} is not a float")),
    }
}

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key].as_str().ok_or(format!("{FIXTURE} holds no text {key}"))
}

/// A run of floats, twelve to a line.
fn run_of(numbers: &str, indent: &str) -> Result<String, String> {
    let all: Vec<&str> = numbers.split(' ').map(number).collect::<Result<_, _>>()?;
    let lines: Vec<String> = all.chunks(12).map(|line| format!("{indent}{},\n", line.join(", "))).collect();
    Ok(lines.concat())
}

/// Named fields of one shape, from its numbers in order.
fn fields(names: &[&str], numbers: &str) -> Result<String, String> {
    let all: Vec<&str> = numbers.split(' ').map(number).collect::<Result<_, _>>()?;
    if all.len() != names.len() {
        return Err(format!("{numbers:?} is not {} numbers", names.len()));
    }
    Ok(names.iter().zip(all).map(|(name, x)| format!("{name}: {x}")).collect::<Vec<_>>().join(", "))
}

fn head(v: &Value) -> Result<String, String> {
    let mut out = String::from(
        "//! `core/ai/avatar/AvatarGeometry.kt`: Ai's head as traced and redrawn, in pixels of the 465 x 352 reference.\n\
         //! Written by `cargo xtask traced` from what the `traced-art` lane recorded of Kotlin's. Never edit it by hand.\n\
         //!\n\
         //! Parity lane: `traced-art`.\n\n\
         #![allow(clippy::excessive_precision, clippy::unreadable_literal)]\n\n\
         use super::eye_shape::{EyeBase, Oval, Vein};\n",
    );
    for (name, what) in [
        ("WIDTH", "The reference's width."),
        ("HEIGHT", "The reference's height."),
        ("PIVOT_X", "Where the head leans about, across."),
        ("PIVOT_Y", "Where it leans about, down."),
        ("RING_X", "The mask ring's middle, across."),
        ("RING_Y", "The mask ring's middle, down."),
        ("RING_TILT", "The ring's tilt, in degrees."),
        ("RING_DEPTH", "How far the ring's flat bottom is from its middle."),
    ] {
        let _ = write!(out, "\n/// {what}\npub const {name}: f32 = {};\n", number(text(v, name)?)?);
    }
    let _ = write!(
        out,
        "\n/// `body`: the silhouette, a closed run of cubics: `x0, y0`, then `c1x, c1y, c2x, c2y, x, y` for each.\n\
         #[rustfmt::skip]\npub static BODY: &[f32] = &[\n{}];\n",
        run_of(text(v, "body")?, "    ")?
    );
    out +=
        "\n/// `veins`: the net, stroked and clipped to the body.\n#[rustfmt::skip]\npub static VEINS: &[Vein] = &[\n";
    for vein in v["veins"].as_array().ok_or("no veins")? {
        let _ = write!(
            out,
            "    Vein {{\n        name: {:?},\n        path: &[\n{}        ],\n        width: {},\n        closed: {},\n    }},\n",
            text(vein, "name")?,
            run_of(text(vein, "path")?, "            ")?,
            number(text(vein, "width")?)?,
            vein["closed"].as_bool().ok_or("closed is no yes or no")?
        );
    }
    out +=
        "];\n\n/// `cheeks`: the two ovals the net's spokes meet.\n#[rustfmt::skip]\npub const CHEEKS: [Oval; 2] = [\n";
    let cheeks = v["cheeks"].as_array().ok_or("no cheeks")?;
    if cheeks.len() != 2 {
        return Err("a head has two cheeks".to_string());
    }
    for cheek in cheeks {
        let of = fields(&["cx", "cy", "rx", "ry", "tilt"], cheek.as_str().ok_or("a cheek is no text")?)?;
        let _ = writeln!(out, "    Oval {{ {of} }},");
    }
    out += "];\n";
    for (key, name, what) in [("eyeL", "EYE_L", "left"), ("eyeR", "EYE_R", "right")] {
        let of = fields(&["cx", "cy", "rx", "ry", "tilt", "n"], text(v, key)?)?;
        let _ = write!(
            out,
            "\n/// `{key}`: the {what} eye as fitted, drawn at 95 %.\n#[rustfmt::skip]\n\
             pub const {name}: EyeBase = EyeBase {{ {of} }};\n"
        );
    }
    Ok(out)
}

fn ears(v: &Value) -> Result<String, String> {
    Ok(format!(
        "//! `core/ai/chessy/ChessyEars.kt`: the outline of each of Chessy's ears where it shows above her head, as x, y pairs\n\
         //! in one box whose width is 1 and whose height is [`HEIGHT`]. Drawn filled, in ink. Written by `cargo xtask traced`\n\
         //! from what the `traced-art` lane recorded of Kotlin's. Never edit it by hand.\n\
         //!\n\
         //! Parity lane: `traced-art`.\n\n\
         #![allow(clippy::excessive_precision, clippy::unreadable_literal)]\n\n\
         /// The box's height, of its width.\npub const HEIGHT: f32 = {};\n\n\
         /// `LEFT`: her left ear.\n#[rustfmt::skip]\npub static LEFT: &[f32] = &[\n{}];\n\n\
         /// `RIGHT`: her right ear.\n#[rustfmt::skip]\npub static RIGHT: &[f32] = &[\n{}];\n",
        number(text(v, "HEIGHT")?)?,
        run_of(text(v, "LEFT")?, "    ")?,
        run_of(text(v, "RIGHT")?, "    ")?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_files_are_what_the_fixture_makes() {
        let root = repository();
        for (file, written) in made(&root.join("fixtures/parity")).expect("the fixture reads") {
            let found = fs::read_to_string(root.join(file)).expect("the file is there");
            assert_eq!(found, written, "{file}: run `cargo xtask traced` and commit it");
        }
    }

    #[test]
    fn a_number_is_a_float_with_a_point() {
        assert_eq!(number("205.5"), Ok("205.5"));
        for wrong in ["", "x", "1", "NaN"] {
            assert!(number(wrong).is_err(), "{wrong}");
        }
        assert!(fields(&["a", "b"], "1.0").is_err());
    }
}
