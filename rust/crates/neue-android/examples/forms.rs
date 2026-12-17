//! The builder as the Android app lays it out, drawn on the host with no emulator: the made-up scene
//! (`fixtures/ui/builder/`) on a Pixel Tablet lying down, a Pixel 7 upright (and again while the search has the keys)
//! and a Pixel 7 lying down, each a PNG in the folder given.
//!
//!     cargo run -p neue-android --example forms -- <folder>

use std::fs;
use std::path::PathBuf;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{Form, page};
use neue_pages::scene;
use skia_safe::{EncodedImageFormat, surfaces};

fn main() -> Result<(), String> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("usage: forms <folder>")?);
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let read = |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let fonts = Fonts::new()?;
    // Each device's window in pixels and its density, as the emulators' profiles have them.
    for (name, width, height, density, typing) in [
        ("tablet", 2560, 1600, 2.0_f32, false),
        ("phone-upright", 1080, 2400, 2.625, false),
        ("phone-upright-typing", 1080, 2400, 2.625, true),
        ("phone-lying", 2400, 1080, 2.625, false),
    ] {
        let (mut state, faces) =
            scene::builder(&read("pool.json")?, &read("deck.ydkx")?, "deck.ydkx", "2026-12-17", |p| {
                fs::read(dir.join(format!("art/{p}.png"))).ok()
            })?;
        state.form = Form::of(width as f32 / density, height as f32 / density, true);
        // The search with the keys: an upright phone's dock takes the screen.
        state.search_focused = typing;
        let kit = Kit::new(fonts.clone(), *tokens().colors(Look::Light, false), density);
        let mut placed = measure(&page(&kit, &state, &faces, width, height), Constraints::fixed(width, height));
        let mut surface = surfaces::raster_n32_premul((width, height)).ok_or("a surface")?;
        neue_kit::grounds::page(surface.canvas(), kit.colors.paper);
        placed.paint(surface.canvas());
        let image = surface.image_snapshot();
        let data = image.encode(None, EncodedImageFormat::PNG, None).ok_or("PNG")?;
        let file = out.join(format!("{name}.png"));
        fs::write(&file, data.as_bytes()).map_err(|e| e.to_string())?;
        println!("{}: {} ({width}x{height} at {density})", file.display(), state.form.name());
    }
    Ok(())
}
