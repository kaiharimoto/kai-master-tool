//! The kit's page against the studio's pictures, element by element (`docs/rust/R3.md`), and the controls that prove
//! the comparison notices a control drawn in the wrong state. Linux only: the reference is Linux's text.
#![cfg(target_os = "linux")]

use std::fs;
use std::path::PathBuf;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::kit_page::{PageState, page_with};
use neue_kit::layout::{Constraints, measure};
use neue_kit::tokens::{Look, tokens};
use neue_specimen::page;
use neue_specimen::picture::Picture;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

fn reference() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/kit")
}

fn drawn(state: PageState) -> Picture {
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
    let mut placed = measure(&page_with(&kit, state), Constraints::fixed(1920, 1080));
    let info = ImageInfo::new((1920, 1080), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(kit.colors.paper);
    placed.paint(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels");
    Picture::new(1920, 1080, pixels.bytes().expect("bytes").to_vec()).expect("a picture")
}

fn element(name: &str) -> [u32; 4] {
    let text = fs::read_to_string(reference().join("bounds.json")).expect("the bounds");
    let named: std::collections::BTreeMap<String, [f64; 4]> = serde_json::from_str(&text).expect("JSON");
    named[name].map(|v| v as u32)
}

#[test]
fn a_control_in_another_state_is_noticed_and_the_right_page_is_not() {
    let studio = Picture::decode(&fs::read(reference().join("kit-light.png")).expect("the studio's")).expect("a PNG");
    let right = drawn(PageState::default());
    for name in ["choice play", "toggle groups"] {
        let raster = page::compare_within(&studio, &right, element(name)).expect("compared");
        assert!(raster.element_within_bound(), "{name} as the studio draws it: {raster:?}");
    }
    let wrong_choice = drawn(PageState { play: 1, ..PageState::default() });
    let raster = page::compare_within(&studio, &wrong_choice, element("choice play")).expect("compared");
    assert!(!raster.element_within_bound(), "OCG chosen instead of TCG went unnoticed: {raster:?}");
    let groups_off = drawn(PageState { groups: false, ..PageState::default() });
    let raster = page::compare_within(&studio, &groups_off, element("toggle groups")).expect("compared");
    assert!(!raster.element_within_bound(), "Groups drawn off went unnoticed: {raster:?}");
    // The whole page's share notices Groups drawn off only by a hair (12.05 % of its ink against 12 %, measured on
    // 15 December 2026), which is why each element is judged within its own bounds.
}
