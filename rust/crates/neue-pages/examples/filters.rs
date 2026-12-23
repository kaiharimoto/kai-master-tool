//! The pool's filters on a desk and a phone, closed, with a facet open and with some in use: `cargo run -p neue-pages
//! --example filters -- <folder>` (`docs/improve/filters.md`). Made-up cards only.

use std::fs;
use std::path::Path;

use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use skia_safe::{AlphaType, ColorType, EncodedImageFormat, ImageInfo, surfaces};

#[path = "../tests/common/mod.rs"]
mod common;

use common::hands::Hands;

fn write(hands: &mut Hands, file: &Path) {
    let info = ImageInfo::new(hands.size, ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    neue_kit::grounds::page(surface.canvas(), hands.kit.colors.paper, None);
    hands.page.paint(surface.canvas());
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a PNG");
    fs::write(file, png.as_bytes()).expect("written");
}

fn press(hands: &mut Hands, name: &str) {
    let Some(at) = hands.page.press_at(name) else { return println!("{name} is not in sight") };
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    if hands.app.builder.form.touch() {
        hands.tap((x, y));
    } else {
        hands.dispatch(Input::Moved(x, y));
        hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
        hands.dispatch(Input::Released(x, y, Button::Primary));
    }
    hands.wait(400);
    hands.lay_out();
}

fn main() {
    let out = std::env::args().nth(1).expect("filters: the folder to write into");
    let out = Path::new(&out);
    fs::create_dir_all(out).expect("the folder");
    let tall = Form::Phone { tall: true };
    for (name, form, (width, height), density) in [
        ("desk", Form::Desk, (1440, 900), 1.0),
        ("tablet", Form::Tablet, (2560, 1600), 2.0),
        ("phone", tall, (1080, 2400), 2.625),
        ("small", tall, (1080, 1920), 3.0),
        ("lying", Form::Phone { tall: false }, (1920, 1080), 3.0),
    ] {
        let mut hands = Hands::new(form, width, height, density);
        write(&mut hands, &out.join(format!("{name}-before.png")));
        press(&mut hands, "pool:filters");
        write(&mut hands, &out.join(format!("{name}.png")));
        press(&mut hands, "pool:filter:row:Level or rank");
        write(&mut hands, &out.join(format!("{name}-open.png")));
        press(&mut hands, "pool:filter:level:4");
        write(&mut hands, &out.join(format!("{name}-level.png")));
        press(&mut hands, "pool:filter:row:Type");
        write(&mut hands, &out.join(format!("{name}-type.png")));
        press(&mut hands, "pool:filter:row:ATK");
        write(&mut hands, &out.join(format!("{name}-atk.png")));
        press(&mut hands, "pool:filter:more");
        write(&mut hands, &out.join(format!("{name}-more.png")));
    }
}
