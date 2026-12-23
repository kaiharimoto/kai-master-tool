//! The day of the made-up event, and one of its rounds pressed: `cargo run -p neue-pages --example round_mended -- <folder>`
//! (`docs/improve/round-mended.md`).

use std::fs;
use std::path::Path;

use neue_pages::builder::Form;
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;
use skia_safe::{AlphaType, ColorType, EncodedImageFormat, ImageInfo, surfaces};

#[path = "../tests/common/mod.rs"]
mod common;

use common::window::Window;

fn write(window: &mut Window, file: &Path) {
    let hands = &mut window.hands;
    let info = ImageInfo::new(hands.size, ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    neue_kit::grounds::page(surface.canvas(), hands.kit.colors.paper, None);
    hands.page.paint(surface.canvas());
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a PNG");
    fs::write(file, png.as_bytes()).expect("written");
}

fn main() {
    let out = std::env::args().nth(1).expect("round_mended: the folder to write into");
    let out = Path::new(&out);
    fs::create_dir_all(out).expect("the folder");
    let mut window = Window::over(Form::Desk, (1440, 900), 1.0, PageId::Builder);
    common::demo::prep(&mut window.hands.app);
    window.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Day);
    window.go(PageId::Prep);
    write(&mut window, &out.join("day.png"));
    window.click("prep:mend:r2");
    write(&mut window, &out.join("mending.png"));
}
