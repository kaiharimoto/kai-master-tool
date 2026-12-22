//! Draws the Duel Companion on the made-up scene as the studio shot it (`fixtures/ui/companion/`), the same scripts played
//! through the Rust companion's own hands: `cargo run -p neue-pages --example companion_page -- <folder>` writes
//! `<folder>/phone/match.png` and the rest, to lay beside the studio's.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use neue_pages::companion::script::Stage;
use neue_pages::scene;
use skia_safe::{AlphaType, ColorType, EncodedImageFormat, ImageInfo, surfaces};

fn main() -> ExitCode {
    let Some(out) = std::env::args().nth(1) else {
        eprintln!("companion_page: the folder to write into");
        return ExitCode::FAILURE;
    };
    match draw(Path::new(&out)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("companion_page: {why}");
            ExitCode::FAILURE
        }
    }
}

fn draw(out: &Path) -> Result<(), String> {
    let ui = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui");
    let read = |path: PathBuf| fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()));
    let (pool, deck) = (read(ui.join("builder/pool.json"))?, read(ui.join("builder/deck.ydkx"))?);
    for (form, size, density) in scene::COMPANION_FORMS {
        let folder = out.join(form);
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let app = scene::builder(&pool, &deck, "deck.ydkx", "2026-12-21", |passcode| {
            fs::read(ui.join(format!("builder/art/{passcode}.png"))).ok()
        })?;
        let mut stage = Stage::new(app.builder, app.faces, size, density)?;
        let mut wrong = None;
        stage.play(&read(ui.join(format!("companion/{form}.txt")))?, |name, placed, kit| {
            let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
            let drawn = surfaces::raster(&info, None, None).and_then(|mut surface| {
                neue_kit::grounds::page(surface.canvas(), kit.colors.paper, None);
                placed.paint(surface.canvas());
                surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None)
            });
            let written =
                drawn.is_some_and(|png| fs::write(folder.join(format!("{name}.png")), png.as_bytes()).is_ok());
            if !written {
                wrong = Some(format!("{form}/{name} was not drawn"));
            }
        })?;
        if let Some(why) = wrong {
            return Err(why);
        }
    }
    Ok(())
}
