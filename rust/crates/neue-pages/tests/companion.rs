//! The Duel Companion worked by the studio's scripts and laid out where the studio laid it out (`docs/rust/R5.md`, R5.3):
//! after every step that takes a shot, each node of Kotlin's semantics tree that carries words stands at the same pixels in
//! the Rust page, and the Rust page says nothing else, nothing twice.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use common::Read;
use neue_kit::layout::Property;
use neue_pages::companion::script::Stage;
use neue_pages::scene;
#[cfg(target_os = "linux")]
use neue_specimen::{page, picture::Picture};

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/companion")
}

fn stage(form: &str) -> Stage {
    let (_, size, density) = scene::COMPANION_FORMS.into_iter().find(|f| f.0 == form).expect("a form");
    let (builder, faces) = common::scene();
    Stage::new(builder, faces, size, density).expect("the stage")
}

/// What the studio's tree of a shot says, each reading once for a box.
fn theirs(form: &str, name: &str) -> BTreeSet<Read> {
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
                let theirs = theirs(form, name);
                assert!(theirs.len() >= 5, "{form}/{name} holds {} readings", theirs.len());
                let ours: Vec<Read> = common::ours(placed);
                let said: BTreeSet<Read> = ours.iter().cloned().collect();
                for r in theirs.difference(&said) {
                    let near: Vec<String> =
                        said.iter().filter(|(p, v, _)| (p, v) == (&r.0, &r.1)).map(|r| common::pixels(r.2)).collect();
                    report.push(format!("{form}/{name}: {} {:?} at {}: ours {near:?}", r.0, r.1, common::pixels(r.2)));
                }
                for r in said.difference(&theirs) {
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
                let png = fs::read(folder().join(form).join(format!("{name}.png"))).expect("the studio's picture");
                let theirs = Picture::decode(&png).expect("the studio's picture");
                let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
                let mut surface = surfaces::raster(&info, None, None).expect("a surface");
                neue_kit::grounds::page(surface.canvas(), kit.colors.paper);
                placed.paint(surface.canvas());
                let bytes = surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec();
                let ours = Picture::new(size.0 as u32, size.1 as u32, bytes).expect("a picture");
                let near = page::compare(&theirs, &ours).expect("compared");
                assert!(near.ink > 1_000, "{form}/{name} shows something");
                let most = near.max;
                if most > MOST {
                    report.push(format!("{form}/{name}: {most} levels"));
                }
            })
            .unwrap_or_else(|why| panic!("{form}: {why}"));
    }
    assert_eq!(shots, 28, "every shot of the studio's was compared");
    assert!(report.is_empty(), "off by more than {MOST}: {}", report.join(", "));
}
