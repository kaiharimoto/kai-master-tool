//! The trial's scene drawn on a raster surface, at a phone's and a tablet's size, so the drawing can be judged on a
//! machine with no emulator. Only the shell (the GPU, touch, the keyboard, the surface's life) is left to the device.
//!
//! ```text
//! cargo run --release --example picture -- <folder>
//! ```

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use skia_safe::{EncodedImageFormat, surfaces};
use trial::scene::{self, Hit, Ime, Kit, State, Touch};

fn main() -> ExitCode {
    let Some(out) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: picture <folder>");
        return ExitCode::FAILURE;
    };
    let kit = match Kit::new() {
        Ok(kit) => kit,
        Err(why) => {
            eprintln!("kit: {why}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(why) = fs::create_dir_all(&out) {
        eprintln!("{}: {why}", out.display());
        return ExitCode::FAILURE;
    }
    // The emulator walk's two screens: a Pixel 7 upright and a Pixel Tablet lying down.
    for (name, size, density) in [("phone", (1080, 2400), 2.625_f32), ("tablet", (2560, 1600), 2.0)] {
        let field = scene::field(size.0, density);
        let state = State {
            focused: true,
            keys: "neue".to_owned(),
            ime: Some(Ime { text: "neue café".to_owned(), selection: (9, 9), compose: Some((5, 9)) }),
            touch: Some(Touch { x: field.center_x(), y: field.center_y(), phase: "ended", hit: Hit::Field }),
            surface: 2,
            frame: 7,
            renderer: "raster (host)".to_owned(),
            size,
            density,
        };
        let Some(mut surface) = surfaces::raster_n32_premul(size) else {
            eprintln!("{name}: no raster surface");
            return ExitCode::FAILURE;
        };
        scene::draw(surface.canvas(), &kit, &state);
        let image = surface.image_snapshot();
        let Some(png) = image.encode(None, EncodedImageFormat::PNG, None) else {
            eprintln!("{name}: PNG");
            return ExitCode::FAILURE;
        };
        let path = out.join(format!("{name}.png"));
        if let Err(why) = fs::write(&path, png.as_bytes()) {
            eprintln!("{}: {why}", path.display());
            return ExitCode::FAILURE;
        }
        println!("{}", path.display());
    }
    ExitCode::SUCCESS
}
