//! Ai's still mark in each of its twenty faces, held to Kotlin's studio (`tools/shoot.sh --chessy=marks`), at a size with its
//! net and its marks and at the glyph's. The bounds were stated before the first comparison and are not widened.
#![cfg(target_os = "linux")]

use std::path::PathBuf;

use neue_core::ai::avatar::expression::Expression;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::ai_face;
use neue_specimen::picture::{Picture, distance};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, surfaces};

/// The most one face may differ on average, in levels of 255, over its whole cell.
const MEAN: f64 = 1.0;
/// A point this far off is seen.
const SEEN: u8 = 32;
/// The most of a cell's points that may be.
const SHARE: f64 = 0.005;

const DENSITY: f32 = 2.0;

fn drawn(size: f32, expression: Expression) -> Picture {
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), DENSITY);
    let wide = kit.px(size);
    let mut placed = measure(&ai_face::mark(&kit, size, expression, "Ai"), Constraints::fixed(wide, wide));
    let info = ImageInfo::new((wide, wide), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(Color::WHITE);
    placed.paint(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels");
    Picture::new(wide as u32, wide as u32, pixels.bytes().expect("bytes").to_vec()).expect("a picture")
}

/// How far `ours` is from the cell of `sheet` at `(x, y)`: on average, and the share of its points that are seen to be off.
fn off(sheet: &Picture, ours: &Picture, (x, y): (u32, u32)) -> (f64, f64) {
    let (mut sum, mut seen) = (0.0, 0.0);
    for py in 0..ours.height() {
        for px in 0..ours.width() {
            let most = distance(sheet.rgb(x + px, y + py), ours.rgb(px, py));
            sum += f64::from(most);
            seen += f64::from(u8::from(most > SEEN));
        }
    }
    let all = f64::from(ours.width() * ours.height());
    (sum / all, seen / all)
}

fn sheet(name: &str) -> Picture {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/ai").join(name);
    Picture::decode(&std::fs::read(&path).expect("the studio's sheet")).expect("a PNG")
}

#[test]
fn every_face_is_drawn_as_kotlin_draws_it() {
    let mut wrong = Vec::new();
    for (size, name) in [(120.0, "marks-120.png"), (28.0, "marks-28.png")] {
        let sheet = sheet(name);
        let step = ((size + 16.0) * DENSITY) as u32;
        let at = |i: usize| (i as u32 % 5 * step + 16, i as u32 / 5 * step + 16);
        for (i, expression) in Expression::ENTRIES.into_iter().enumerate() {
            let ours = drawn(size, expression);
            let (mean, share) = off(&sheet, &ours, at(i));
            if mean > MEAN || share > SHARE {
                wrong.push(format!("{expression:?} at {size}: {mean:.3} on average, {:.3} % seen", share * 100.0));
            }
            // And the sheet tells one face from the next.
            let (_, other) = off(&sheet, &ours, at((i + 1) % 20));
            assert!(other > SHARE, "{expression:?} passes for the face after it");
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
