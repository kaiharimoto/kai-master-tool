//! The pictures of the README (`docs/shots/`), drawn from the app over the made-up cards of the tests: no card, deck or art that
//! is anybody's. Each push draws them and holds that none is empty; they are written, 1600 by 900, where `NEUE_SHOTS_OUT` says:
//!
//! ```text
//! NEUE_SHOTS_OUT=../../../docs/shots cargo test -p neue-pages --test readme_shots       (in rust/)
//! ```
//!
//! Linux only: the text of the pictures is Linux's.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use common::decks::Shot;
use neue_specimen::picture::Picture;
use skia_safe::{CubicResampler, EncodedImageFormat, Paint, Rect, surfaces};

/// Drawn at twice a window of 1920 by 1080, and made smaller.
const WINDOW: [&str; 3] = ["--width=3840", "--height=2160", "--density=2.0"];
const SIZE: (i32, i32) = (1600, 900);

/// Each picture, the state it is of, and the fewest colours it has: a page of cards has thousands, an empty one a handful.
const PICTURES: [(&str, &str, usize); 6] = [
    ("neue-builder", "--page=builder --groups=true", 2_000),
    ("neue-builder-ink", "--page=builder --groups=true --theme=ink", 2_000),
    ("neue-search", "--page=builder --studio=deck --query=made-up", 2_000),
    ("neue-decks", "--page=decks --save=true", 64),
    ("neue-duel", "--page=duel --duel=two", 2_000),
    ("neue-zen", "--page=builder --zen=deep --zen-seconds=4 --groups=true", 2_000),
];

fn drawn(name: &str, state: &str) -> Picture {
    let page = state.split_whitespace().find_map(|arg| arg.strip_prefix("--page=")).expect("a page");
    let args = state.split_whitespace().chain(WINDOW).chain(["--scene-foil=true"]).map(String::from).collect();
    let shot = Shot { page: page.to_string(), name: name.to_string(), args };
    let mut scene = shot.scene();
    // What was said as the scene was made is over by the time anybody looks.
    scene.framed.app.builder.toast = None;
    scene.drawn()
}

/// `drawn` as the README shows it.
fn smaller(drawn: &Picture) -> Vec<u8> {
    let png = drawn.encode().expect("a PNG");
    let large = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(&png)).expect("a picture");
    let mut surface = surfaces::raster_n32_premul(SIZE).expect("a canvas");
    let whole = Rect::from_iwh(SIZE.0, SIZE.1);
    let sampling = CubicResampler::mitchell();
    surface.canvas().draw_image_rect_with_sampling_options(large, None, whole, sampling, &Paint::default());
    let small = surface.image_snapshot();
    small.encode(None, EncodedImageFormat::PNG, None).expect("a PNG").as_bytes().to_vec()
}

#[test]
fn the_readmes_pictures_are_of_the_app_and_of_made_up_cards() {
    let out = std::env::var("NEUE_SHOTS_OUT").ok();
    for (name, state, colours) in PICTURES {
        let png = smaller(&drawn(name, state));
        let small = Picture::decode(&png).expect("a picture");
        assert_eq!((small.width() as i32, small.height() as i32), SIZE, "{name}");
        let places = (0..small.height()).flat_map(|y| (0..small.width()).map(move |x| (x, y)));
        let seen: HashSet<_> = places.map(|(x, y)| small.rgb(x, y)).collect();
        assert!(seen.len() >= colours, "{name}: {} colours, an empty page", seen.len());
        if let Some(out) = &out {
            std::fs::write(Path::new(out).join(format!("{name}.png")), png).expect("written");
        }
    }
}

/// Every picture the README shows is one of these, and each of these is shown.
#[test]
fn the_readme_shows_these() {
    let readme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../README.md");
    let readme = std::fs::read_to_string(readme).expect("the README");
    let shown: BTreeSet<&str> =
        readme.split("docs/shots/").skip(1).filter_map(|rest| rest.split_once(".png").map(|(name, _)| name)).collect();
    assert_eq!(shown, PICTURES.iter().map(|(name, ..)| *name).collect());
}
