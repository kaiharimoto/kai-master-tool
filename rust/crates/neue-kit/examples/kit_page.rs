//! The kit's own specimen page drawn by the kit (`docs/rust/R3.md`), in Light and Dark, as `kit-light.png` and
//! `kit-dark.png`, for `cargo xtask kit-page --candidate` to hold to the studio's (`fixtures/ui/kit/`).
//!
//! ```text
//! cargo run -p neue-kit --release --example kit_page -- --out <folder>
//! ```

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::kit_page::page;
use neue_kit::layout::{Constraints, measure};
use neue_kit::tokens::{Look, tokens};
use skia_safe::{EncodedImageFormat, surfaces};

fn draw(look: Look, out: &std::path::Path, name: &str) -> Result<(), String> {
    let kit = Kit::new(Fonts::new()?, *tokens().colors(look, false), 1.0);
    let mut placed = measure(&page(&kit), Constraints::fixed(1920, 1080));
    let mut surface = surfaces::raster_n32_premul((1920, 1080)).ok_or("no surface")?;
    let canvas = surface.canvas();
    canvas.clear(kit.colors.paper);
    placed.paint(canvas);
    let pixels = surface.peek_pixels().ok_or("the surface's pixels cannot be read")?;
    let png = pixels.encode(EncodedImageFormat::PNG, None).ok_or("the picture could not be encoded")?;
    fs::write(out.join(format!("{name}.png")), png).map_err(|e| e.to_string())
}

fn run() -> Result<(), String> {
    if std::env::var_os("FREETYPE_PROPERTIES").is_some() {
        return Err("FREETYPE_PROPERTIES is set, and it would change every glyph: unset it and run again".into());
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [flag, folder] = args.as_slice() else { return Err("the page takes --out <folder>".into()) };
    if flag != "--out" {
        return Err("the page takes --out <folder>".into());
    }
    let out = PathBuf::from(folder);
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    draw(Look::Light, &out, "kit-light")?;
    draw(Look::Dark, &out, "kit-dark")
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => {
            println!("kit page: kit-light.png and kit-dark.png drawn by the kit");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("kit page: {why}");
            ExitCode::FAILURE
        }
    }
}
