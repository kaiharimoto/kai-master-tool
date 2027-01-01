//! The builder's made-up scene (`fixtures/ui/builder/`), read from its files as the studio's `--scene` reads them, and
//! the studio's reference shots of it.

#![allow(dead_code)]
#![allow(missing_docs)] // Tests' own hands and scenes, which no page of documentation is made of.

pub mod afloat;
pub mod ai;
pub mod answers;
pub mod bench;
pub mod compare;
pub mod crews;
pub mod decks;
pub mod demo;
pub mod duel;
pub mod ear;
pub mod effects;
pub mod far_desk;
pub mod frame;
pub mod gestures;
pub mod hands;
pub mod lounge;
pub mod mapper;
pub mod matched;
pub mod mouth;
pub mod nobody;
pub mod place;
pub mod plainly;
pub mod players;
pub mod present;
pub mod quick;
pub mod said;
pub mod scripts;
pub mod shootout;
pub mod shortcut;
pub mod steps;
pub mod studies;
pub mod sweep;
pub mod table;
pub mod takes;
pub mod window;
pub mod worlds;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Placed, Property};
use neue_kit::tokens::{Look, tokens};
use neue_pages::scene::{self, Shot};
use neue_pages::shell::{App, Shell};

/// The day the scene is opened on: its cards have no release dates, so any day reads them the same.
pub const TODAY: &str = "2026-12-15";

/// The window the studio shoots, in pixels.
pub const WIDTH: i32 = 1920;
pub const HEIGHT: i32 = 1080;

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder")
}

/// The builder as the studio opens it on the scene.
pub fn scene() -> App {
    scene_in(&folder())
}

/// The same on the scene kept in `dir`.
pub fn scene_in(dir: &std::path::Path) -> App {
    let pool = fs::read_to_string(dir.join("pool.json")).expect("the pool");
    let deck = fs::read_to_string(dir.join("deck.ydkx")).expect("the deck");
    let art = |passcode| fs::read(dir.join(format!("art/{passcode}.png"))).ok();
    scene::builder(&pool, &deck, "deck.ydkx", TODAY, art).expect("the scene")
}

/// The same as the studio shoots it (`--ai-off=true`), but for the shots of Ai's own.
pub fn studio_scene() -> App {
    let mut app = scene();
    with_ai_off(&mut app);
    app
}

/// Ai turned off in `app`, as the studio shoots it.
pub fn with_ai_off(app: &mut App) {
    app.update_settings(|s| s.ai.enabled = false);
    app.take_unsaved();
}

pub fn kit() -> Kit {
    kit_in(Look::Light)
}

/// The kit in `look`, at the studio's density.
pub fn kit_in(look: Look) -> Kit {
    Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(look, false), 1.0)
}

/// The builder as the studio shoots it for `shot`: settled as it opens, then set.
pub fn shot(shot: Shot) -> App {
    let mut app = studio_scene();
    // The studio lets ninety frames go by: the groups' gaps are open, and the card selected stands.
    neue_pages::motion::stand_still(true);
    shot.settle(&kit_in(shot.look()), &mut app, WIDTH, HEIGHT);
    neue_pages::motion::stand_still(false);
    app
}

/// The page laid out.
pub fn laid_out(app: &App) -> Placed {
    laid_out_in(Look::Light, app)
}

/// The page laid out in `look`, whatever moves on it where it is going: the studio let ninety frames go by.
pub fn laid_out_in(look: Look, app: &App) -> Placed {
    neue_pages::motion::stand_still(true);
    let placed = Shell::new().lay_out(&kit_in(look), app, WIDTH, HEIGHT);
    neue_pages::motion::stand_still(false);
    placed
}

/// The page laid out in a window `width` × `height` pixels at `density`.
pub fn laid_out_at(app: &App, width: i32, height: i32, density: f32) -> Placed {
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), density);
    Shell::new().lay_out(&kit, app, width, height)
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
    semantics_in_order(file).into_iter().collect()
}

/// The same in the tree's own order, a word as often as it is read.
pub fn semantics_in_order(file: &std::path::Path) -> Vec<Read> {
    let mut out = Vec::new();
    // A shot nobody has drawn yet has no words, and is drawn where answers are written.
    if answers::writing() && !answers::kept(file).exists() {
        return out;
    }
    let said = fs::read_to_string(answers::kept(file)).expect("the semantics");
    for line in said.lines().filter(|line| !answers::heads(line)) {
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
            out.push((property.name().to_string(), value, bounds));
        }
    }
    out
}

/// The studio's picture.
pub fn picture(name: &str) -> Vec<u8> {
    fs::read(answers::kept(&folder().join(format!("shots/{name}.png")))).expect("the studio's picture")
}

/// The studio's picture of the page a gesture script ended on.
pub fn gesture_picture(name: &str) -> Vec<u8> {
    fs::read(answers::kept(&folder().join(format!("gestures/{name}.png")))).expect("the studio's picture")
}
