//! The Duel Companion worked by the studio's scripts and laid out where the studio laid it out (`docs/rust/R5.md`, R5.3):
//! after every step that takes a shot, each node of Kotlin's semantics tree that carries words stands at the same pixels in
//! the Rust page, and the Rust page says nothing else, nothing twice.

use neue_pages_common as common;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use common::Read;
use neue_kit::layout::Property;
use neue_pages::companion::script::Stage;
use neue_pages::scene;
#[cfg(target_os = "linux")]
use neue_specimen::{page, picture::Picture};

/// How many pixels a word's top and bottom may stand from the studio's. The references are Linux's text. Windows' own font
/// engine, hinted as Compose hints it there, rounds a line's height another way: at 2.625 pixels to a dp most lines come
/// out a pixel apart, and three under a paragraph of four. Left and right edges never differ, and on Linux and the Macs
/// nothing does.
const APART: i64 = if cfg!(windows) { 3 } else { 0 };

/// The readings of `theirs` that `ours` does not say, and the readings `ours` says beside them. One of ours answers one
/// of theirs at most: the same property and words, between the same left and right, no more than `apart` pixels up or
/// down.
fn unmatched(theirs: &BTreeSet<Read>, ours: &BTreeSet<Read>, apart: i64) -> (Vec<Read>, BTreeSet<Read>) {
    let mut left = ours.clone();
    let mut missing: Vec<Read> = theirs.iter().filter(|r| !left.remove(*r)).cloned().collect();
    missing.retain(|t| {
        let off = |o: &Read| (o.2[1] - t.2[1]).abs().max((o.2[3] - t.2[3]).abs());
        let near = left
            .iter()
            .filter(|o| (&o.0, &o.1, o.2[0], o.2[2]) == (&t.0, &t.1, t.2[0], t.2[2]) && off(o) <= apart * 1000)
            .min_by_key(|o| off(o))
            .cloned();
        near.is_none_or(|o| !left.remove(&o))
    });
    (missing, left)
}

#[test]
fn a_word_may_only_rise_or_fall_and_only_where_it_is_said_to() {
    let at = |words: &str, b: [i32; 4]| ("Text".to_string(), words.to_string(), common::milli(b));
    let theirs = BTreeSet::from([at("Done", [10, 20, 50, 40]), at("Undo", [60, 20, 90, 40])]);
    let told = |ours: &[Read], apart| {
        let (missing, more) = unmatched(&theirs, &ours.iter().cloned().collect(), apart);
        (missing.len(), more.len())
    };
    let undo = at("Undo", [60, 20, 90, 40]);
    assert_eq!(told(&[at("Done", [10, 17, 50, 39]), undo.clone()], 3), (0, 0), "three up is near enough");
    assert_eq!(told(&[at("Done", [10, 17, 50, 39]), undo.clone()], 0), (1, 1), "and nowhere else is it");
    assert_eq!(told(&[at("Done", [10, 16, 50, 39]), undo.clone()], 3), (1, 1), "four is not");
    assert_eq!(told(&[at("Done", [11, 20, 50, 40]), undo.clone()], 3), (1, 1), "nor is one to the side");
    assert_eq!(told(&[at("Undo", [10, 20, 50, 40]), undo.clone()], 3), (1, 1), "nor another word");
    let both = [at("Done", [10, 19, 50, 40]), at("Done", [10, 21, 50, 40]), undo];
    assert_eq!(told(&both, 3), (0, 1), "one reading answers one");
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/companion")
}

fn stage(form: &str) -> Stage {
    let (_, size, density) = scene::COMPANION_FORMS.into_iter().find(|f| f.0 == form).expect("a form");
    let app = common::studio_scene();
    Stage::new(app.builder, app.faces, size, density).expect("the stage")
}

/// What the studio's tree of a shot says, each reading once for a box.
fn theirs_of(form: &str, name: &str) -> BTreeSet<Read> {
    common::semantics_at(&folder().join(form).join(format!("{name}.semantics.jsonl")))
}

#[test]
fn every_word_stands_where_the_studio_put_it() {
    let mut report = Vec::new();
    let mut shots = 0;
    for (form, ..) in scene::COMPANION_FORMS {
        let script = fs::read_to_string(folder().join(format!("{form}.txt"))).expect("the script");
        stage(form)
            .play(&script, |name, placed, _| {
                shots += 1;
                let theirs = theirs_of(form, name);
                assert!(theirs.len() >= 5, "{form}/{name} holds {} readings", theirs.len());
                let ours: Vec<Read> = common::ours(placed);
                let said: BTreeSet<Read> = ours.iter().cloned().collect();
                let (missing, more) = unmatched(&theirs, &said, APART);
                for r in &missing {
                    let near: Vec<String> =
                        said.iter().filter(|(p, v, _)| (p, v) == (&r.0, &r.1)).map(|r| common::pixels(r.2)).collect();
                    report.push(format!("{form}/{name}: {} {:?} at {}: ours {near:?}", r.0, r.1, common::pixels(r.2)));
                }
                for r in &more {
                    report.push(format!(
                        "{form}/{name}: {} {:?} at {}: not the studio's",
                        r.0,
                        r.1,
                        common::pixels(r.2)
                    ));
                }
            })
            .unwrap_or_else(|why| panic!("{form}: {why}\n{}", report.join("\n")));
    }
    // Written with its picture, below.
    let report = if common::answers::writing() { Vec::new() } else { report };
    assert!(report.is_empty(), "{} readings differ:\n{}", report.len(), report.join("\n"));
    assert_eq!(shots, 28, "every shot of the studio's was compared");
    assert_eq!(Property::Text.name(), "Text");
}

/// Every shot's picture, pixel for pixel: words within a level of the studio's, and a card's picture or its foil within a
/// few, where the two Skias round a sampled colour apart. Linux only: the references are Linux's text.
#[cfg(target_os = "linux")]
#[test]
fn every_pixel_is_the_studios_within_a_rounding() {
    use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

    /// The most any channel of any pixel may be off: 17 is what a card's foil comes to.
    const MOST: u8 = 20;
    let mut shots = 0;
    let mut report = Vec::new();
    for (form, size, _) in scene::COMPANION_FORMS {
        let script = fs::read_to_string(folder().join(format!("{form}.txt"))).expect("the script");
        stage(form)
            .play(&script, |name, placed, kit| {
                shots += 1;
                let png = fs::read(common::answers::kept(&folder().join(form).join(format!("{name}.png"))))
                    .expect("the studio's picture");
                let theirs = Picture::decode(&png).expect("the studio's picture");
                let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
                let mut surface = surfaces::raster(&info, None, None).expect("a surface");
                neue_kit::grounds::page(surface.canvas(), kit.colors.paper, None);
                placed.paint(surface.canvas());
                let bytes = surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec();
                let ours = Picture::new(size.0 as u32, size.1 as u32, bytes).expect("a picture");
                let near = page::compare(&theirs, &ours).expect("compared");
                assert!(near.ink > 1_000, "{form}/{name} shows something");
                let (most, reads) = (near.max, common::ours(placed));
                let stem = folder().join(form).join(name);
                let again =
                    common::answers::own(&stem).then(|| common::answers::redrawn_whole(&theirs, &ours)).flatten();
                let differs =
                    most > MOST || again.is_some() || theirs_of(form, name) != reads.iter().cloned().collect();
                if common::answers::picture(&stem, differs, || ours, &reads) {
                    return;
                }
                report.extend(again.map(|why| format!("{form}/{name}: {why}")));
                if most > MOST {
                    report.push(format!("{form}/{name}: {most} levels"));
                }
            })
            .unwrap_or_else(|why| panic!("{form}: {why}"));
    }
    assert_eq!(shots, 28, "every shot of the studio's was compared");
    assert!(report.is_empty(), "off by more than {MOST}: {}", report.join(", "));
}
