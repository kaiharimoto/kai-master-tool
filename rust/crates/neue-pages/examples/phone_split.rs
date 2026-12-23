//! The phone's builder upright, with the deck and the pool side by side, on two sizes of phone: `cargo run -p neue-pages
//! --example phone_split -- <folder>` (`docs/improve/phone-split.md`). Made-up cards only.

use std::fs;
use std::path::Path;

use neue_pages::builder::Form;
use skia_safe::{AlphaType, ColorType, EncodedImageFormat, ImageInfo, surfaces};

#[path = "../tests/common/mod.rs"]
mod common;

use common::hands::Hands;

fn main() {
    let out = std::env::args().nth(1).expect("phone_split: the folder to write into");
    let out = Path::new(&out);
    fs::create_dir_all(out).expect("the folder");
    for (name, (width, height), density) in [("tall", (1080, 2400), 2.625), ("small", (1080, 1920), 3.0)] {
        let mut hands = Hands::new(Form::Phone { tall: true }, width, height, density);
        hands.wait(1_000);
        let at = |hands: &Hands, name: &str| hands.page.press_at(name).map(|r| r.map(|v| (v / density).round() as i32));
        let dock = at(&hands, "dock:HALF").expect("the dock");
        let first = hands.page.targets("card:pool:").first().map(|(_, r)| r.map(|v| (v / density).round() as i32));
        let shown = hands.page.targets("card:pool:").len();
        println!("{name}: dock {dock:?}, first card {first:?}, {shown} cards, window {}", height as f32 / density);
        let info = ImageInfo::new(hands.size, ColorType::RGBA8888, AlphaType::Premul, None);
        let mut surface = surfaces::raster(&info, None, None).expect("a surface");
        neue_kit::grounds::page(surface.canvas(), hands.kit.colors.paper, None);
        hands.page.paint(surface.canvas());
        let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a PNG");
        fs::write(out.join(format!("{name}.png")), png.as_bytes()).expect("written");
    }
}
