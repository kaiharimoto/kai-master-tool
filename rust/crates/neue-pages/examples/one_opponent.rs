//! Siding on an opponent made by name, before and after it is put in the field, the field with it, and the event with a share
//! pressed: `cargo run -p neue-pages --example one_opponent -- <folder>`. Made-up cards and decks only
//! (`docs/improve/one-opponent.md`).

use std::fs;
use std::path::Path;

use neue_pages::builder::Form;
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;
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
    let out = std::env::args().nth(1).expect("one_opponent: the folder to write into");
    let out = Path::new(&out);
    fs::create_dir_all(out).expect("the folder");
    let mut window = Window::over(Form::Desk, (1440, 900), 1.0, PageId::Format);
    let (first, second) = (window.ids()[0].clone(), window.ids()[1].clone());
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &first, None));
    window.settled();
    window.click("siding:to:m:m-river");
    write(&mut window, &out.join("siding.png"));
    if window.has("siding:join") {
        window.click("siding:join");
        window.settled();
        write(&mut window, &out.join("joined.png"));
    }
    window.go(PageId::Format);
    write(&mut window, &out.join("field.png"));
    window.click("format:view:1");
    window.settled();
    write(&mut window, &out.join("event.png"));
    let share = format!("format:room:{second}");
    if window.has(&share) {
        window.click(&share);
        window.settled();
        write(&mut window, &out.join("share.png"));
    }
}
