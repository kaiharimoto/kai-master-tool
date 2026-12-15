//! The builder page against the studio's picture of it (`docs/rust/R3.md`): the whole page within R3's raster bound and
//! every element the studio's semantics tree names within its own, and the controls that prove the comparison notices
//! a card in the wrong cell and a copy count drawn wrong. Linux only: the reference is Linux's text.
#![cfg(target_os = "linux")]

mod common;

use neue_core::model::card::CardId;
use neue_kit::layout::{Constraints, measure};
use neue_pages::builder::{self, BuilderState};
use neue_pages::faces::Faces;
use neue_specimen::page;
use neue_specimen::picture::Picture;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

fn drawn(state: &BuilderState, faces: &Faces) -> Picture {
    let kit = common::kit();
    let (width, height) = (common::WIDTH, common::HEIGHT);
    let mut placed = measure(&builder::page(&kit, state, faces, width, height), Constraints::fixed(width, height));
    let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    neue_kit::grounds::page(surface.canvas(), kit.colors.paper);
    placed.paint(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels");
    Picture::new(width as u32, height as u32, pixels.bytes().expect("bytes").to_vec()).expect("a picture")
}

fn studio() -> Picture {
    Picture::decode(&common::picture("plain")).expect("the studio's PNG")
}

fn within(r: [i32; 4]) -> [u32; 4] {
    r.map(|v| v as u32)
}

#[test]
fn the_page_and_every_element_are_within_the_bound() {
    let (state, faces) = common::scene();
    let (studio, ours) = (studio(), drawn(&state, &faces));
    let whole = page::compare(&studio, &ours).expect("compared");
    println!(
        "builder: of {} ink pixels {:.2}% differ, {:.2}% by more than 64 levels, mean {:.2}, largest {}",
        whole.ink,
        whole.share_differ() * 100.0,
        whole.share_over64() * 100.0,
        whole.mean(),
        whole.max
    );
    let mut outside = Vec::new();
    let mut worst: Option<(String, page::PageRaster)> = None;
    for (property, value, bounds) in common::reference("plain") {
        if bounds[2] <= bounds[0] || bounds[3] <= bounds[1] {
            continue;
        }
        let raster = page::compare_within(&studio, &ours, within(bounds)).expect("compared");
        let name = format!("{property} {value:?} {bounds:?}");
        if !raster.element_within_bound() {
            outside.push(format!("{name}: {raster:?}"));
        }
        if worst.as_ref().is_none_or(|(_, w)| raster.share_over64() > w.share_over64()) {
            worst = Some((name, raster));
        }
    }
    if let Some((name, raster)) = &worst {
        println!(
            "builder: the worst element is {name}: {:.2}% of its ink more than 64 levels off, mean {:.2}",
            raster.share_over64() * 100.0,
            raster.mean()
        );
    }
    assert!(whole.within_bound(), "the page is outside the bound: {whole:?}");
    assert!(outside.is_empty(), "outside their bound:\n  {}", outside.join("\n  "));
}

#[test]
fn a_card_in_the_wrong_cell_and_a_wrong_count_are_noticed() {
    let (state, faces) = common::scene();
    let studio = studio();
    // The Main Deck's first two cards, two different pictures, swapped.
    let first = [400, 80, 512, 243];
    let mut swapped = common::scene().0;
    swapped.deck.main.swap(0, 1);
    assert_ne!(swapped.deck.main[0], state.deck.main[0]);
    let raster = page::compare_within(&studio, &drawn(&swapped, &faces), within(first)).expect("compared");
    assert!(!raster.element_within_bound(), "a card in the wrong cell went unnoticed: {raster:?}");
    // The first pool card's count, ×1, drawn ×2: a copy of it put in the Side Deck in place of a card the pool does not
    // show on screen.
    let chip = [192, 377, 206, 393];
    let right = page::compare_within(&studio, &drawn(&state, &faces), within(chip)).expect("compared");
    assert!(right.element_within_bound(), "the count as the studio draws it: {right:?}");
    let mut counted = common::scene().0;
    let first_pool = state.results().0[0].id;
    let away = counted.deck.side[0];
    assert!(state.results().0.iter().take(10).all(|card| card.id != away), "{away:?} is on screen");
    counted.deck.side[0] = CardId(first_pool.0);
    assert_eq!(counted.copies_in_deck(counted.cards.by_id(first_pool).expect("a card")), 2);
    let raster = page::compare_within(&studio, &drawn(&counted, &faces), within(chip)).expect("compared");
    assert!(!raster.element_within_bound(), "a count drawn ×2 for ×1 went unnoticed: {raster:?}");
}
