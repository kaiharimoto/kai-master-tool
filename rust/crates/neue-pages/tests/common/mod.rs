//! The builder's made-up scene (`fixtures/ui/builder/`), read from its files as the studio's `--scene` reads them, and
//! the studio's reference shots of it.

#![allow(dead_code)]

pub mod gestures;
pub mod hands;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, Property, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{self, BuilderState};
use neue_pages::faces::Faces;
use neue_pages::scene::{self, Shot};

/// The day the scene is opened on: its cards have no release dates, so any day reads them the same.
pub const TODAY: &str = "2026-12-15";

/// The window the studio shoots, in pixels.
pub const WIDTH: i32 = 1920;
pub const HEIGHT: i32 = 1080;

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder")
}

/// The builder as the studio opens it on the scene.
pub fn scene() -> (BuilderState, Faces) {
    let dir = folder();
    let pool = fs::read_to_string(dir.join("pool.json")).expect("the pool");
    let deck = fs::read_to_string(dir.join("deck.ydkx")).expect("the deck");
    scene::builder(&pool, &deck, "deck.ydkx", TODAY, |passcode| fs::read(dir.join(format!("art/{passcode}.png"))).ok())
        .expect("the scene")
}

pub fn kit() -> Kit {
    kit_in(Look::Light)
}

/// The kit in `look`, at the studio's density.
pub fn kit_in(look: Look) -> Kit {
    Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(look, false), 1.0)
}

/// The builder as the studio shoots it for `shot`: settled as it opens, then set.
pub fn shot(shot: Shot) -> (BuilderState, Faces) {
    let (mut state, faces) = scene();
    shot.settle(&kit_in(shot.look()), &mut state, &faces, WIDTH, HEIGHT);
    (state, faces)
}

/// The page laid out.
pub fn laid_out(state: &BuilderState, faces: &Faces) -> Placed {
    laid_out_in(Look::Light, state, faces)
}

/// The page laid out in `look`.
pub fn laid_out_in(look: Look, state: &BuilderState, faces: &Faces) -> Placed {
    let kit = kit_in(look);
    measure(&builder::page(&kit, state, faces, WIDTH, HEIGHT), Constraints::fixed(WIDTH, HEIGHT))
}

/// The page laid out in a window `width` × `height` pixels at `density`.
pub fn laid_out_at(state: &BuilderState, faces: &Faces, width: i32, height: i32, density: f32) -> Placed {
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), density);
    measure(&builder::page(&kit, state, faces, width, height), Constraints::fixed(width, height))
}

/// One thing read of a box: its property's name, its words and its bounds, left, top, right and bottom, in thousandths of
/// a pixel (a box in a layer, such as the selected card, stands a fraction of a pixel off the grid).
pub type Read = (String, String, [i64; 4]);

/// Whole pixels as thousandths.
pub fn milli(b: [i32; 4]) -> [i64; 4] {
    b.map(|v| i64::from(v) * 1000)
}

/// Thousandths as the whole pixels that cover them.
pub fn covering(b: [i64; 4]) -> [i32; 4] {
    [b[0].div_euclid(1000), b[1].div_euclid(1000), -(-b[2]).div_euclid(1000), -(-b[3]).div_euclid(1000)]
        .map(|v| v as i32)
}

/// Thousandths written as pixels.
pub fn pixels(b: [i64; 4]) -> String {
    let one = |v: i64| if v % 1000 == 0 { (v / 1000).to_string() } else { format!("{:.3}", v as f64 / 1000.0) };
    format!("[{}, {}, {}, {}]", one(b[0]), one(b[1]), one(b[2]), one(b[3]))
}

fn thousandths(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

/// What the Rust page says of itself, in the tree's order, each box as often as it is read.
pub fn ours(placed: &Placed) -> Vec<Read> {
    placed
        .readings()
        .into_iter()
        .map(|r| (r.property.name().to_string(), r.value, r.exact.map(|v| thousandths(f64::from(v)))))
        .collect()
}

/// What the studio's semantics tree says of the page (`shots/<name>.semantics.jsonl`): every node's `Text`,
/// `ContentDescription` and `EditableText`, the lists' brackets taken off, each once for a box (a card's face is read
/// by its box and by its picture, with the same bounds).
pub fn reference(name: &str) -> BTreeSet<Read> {
    semantics(&format!("shots/{name}.semantics.jsonl"))
}

/// What the studio's semantics tree says of the page a gesture script ended on (`gestures/<name>.semantics.jsonl`).
pub fn gesture_reference(name: &str) -> BTreeSet<Read> {
    semantics(&format!("gestures/{name}.semantics.jsonl"))
}

/// A semantics tree of the scene's folder, read as [`reference`] reads one.
fn semantics(path: &str) -> BTreeSet<Read> {
    semantics_at(&folder().join(path))
}

/// A semantics tree the studio wrote, read as [`reference`] reads one.
pub fn semantics_at(file: &std::path::Path) -> BTreeSet<Read> {
    let mut out = BTreeSet::new();
    for line in fs::read_to_string(file).expect("the semantics").lines() {
        let node: serde_json::Value = serde_json::from_str(line).expect("a node");
        let bounds: Vec<f64> =
            node["bounds"].as_array().expect("bounds").iter().map(|v| v.as_f64().expect("a number")).collect();
        let bounds = [bounds[0], bounds[1], bounds[2], bounds[3]].map(thousandths);
        for property in [Property::Text, Property::ContentDescription, Property::EditableText] {
            let Some(value) = node["props"][property.name()].as_str() else { continue };
            let value = match property {
                Property::EditableText => value.to_string(),
                _ => value.strip_prefix('[').and_then(|v| v.strip_suffix(']')).expect("a list").to_string(),
            };
            out.insert((property.name().to_string(), value, bounds));
        }
    }
    out
}

/// The studio's picture.
pub fn picture(name: &str) -> Vec<u8> {
    fs::read(folder().join(format!("shots/{name}.png"))).expect("the studio's picture")
}

/// The studio's picture of the page a gesture script ended on.
pub fn gesture_picture(name: &str) -> Vec<u8> {
    fs::read(folder().join(format!("gestures/{name}.png"))).expect("the studio's picture")
}
