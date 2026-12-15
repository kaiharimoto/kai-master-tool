//! Draws the builder page on the made-up scene (`fixtures/ui/builder/`) as `cargo xtask builder-page` compares it with
//! the studio's: `cargo run -p neue-pages --example builder_page -- <folder>` writes one picture a shot
//! (`neue_pages::scene::Shot`), `<folder>/plain.png` and the rest.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::scene::Shot;
use neue_pages::{builder, scene};
use skia_safe::{AlphaType, ColorType, EncodedImageFormat, ImageInfo, surfaces};

fn main() -> ExitCode {
    let Some(out) = std::env::args().nth(1) else {
        eprintln!("builder_page: the folder to write into");
        return ExitCode::FAILURE;
    };
    match draw(Path::new(&out)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("builder_page: {why}");
            ExitCode::FAILURE
        }
    }
}

fn draw(out: &Path) -> Result<(), String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let read = |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let (pool, deck) = (read("pool.json")?, read("deck.ydkx")?);
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    for shot in Shot::ALL {
        let (mut state, faces) = scene::builder(&pool, &deck, "deck.ydkx", "2026-12-15", |passcode| {
            fs::read(dir.join(format!("art/{passcode}.png"))).ok()
        })?;
        let kit = Kit::new(Fonts::new()?, *tokens().colors(Look::Light, false), 1.0);
        let (width, height) = (1920, 1080);
        shot.settle(&kit, &mut state, &faces, width, height);
        let mut placed =
            measure(&builder::page(&kit, &state, &faces, width, height), Constraints::fixed(width, height));
        let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
        let mut surface = surfaces::raster(&info, None, None).ok_or("no surface")?;
        neue_kit::grounds::page(surface.canvas(), kit.colors.paper);
        placed.paint(surface.canvas());
        let png = surface
            .image_snapshot()
            .encode(None, EncodedImageFormat::PNG, None)
            .ok_or("the picture does not encode")?;
        fs::write(out.join(format!("{}.png", shot.name())), png.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}
