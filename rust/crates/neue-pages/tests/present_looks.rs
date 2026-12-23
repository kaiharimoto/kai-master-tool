//! The small pictures a look is chosen by: a colour that is seen through, and a style's own cards.

mod common;

use neue_core::present::present_model::Presentation;
use neue_kit::layout::{Painter, Rect};
use neue_pages::present::paint::looks;
use skia_safe::{Color, surfaces};

/// What `painter` leaves on white paper at each of `points`.
fn at(painter: &Painter, (w, h): (i32, i32), points: &[(f32, f32)]) -> Vec<Color> {
    let mut surface = surfaces::raster_n32_premul((w, h)).expect("a surface");
    surface.canvas().clear(Color::WHITE);
    (painter.0)(surface.canvas(), Rect { x: 0, y: 0, width: w, height: h });
    let pixels = surface.peek_pixels().expect("its pixels");
    points.iter().map(|(x, y)| pixels.get_color((*x as i32, *y as i32))).collect()
}

#[test]
fn a_colour_that_is_seen_through_has_a_checker_under_it() {
    let kit = common::kit();
    let middles = |shown: Color| {
        let points: Vec<_> =
            (0..16_u8).map(|n| (f32::from(n / 4) * 10.0 + 5.0, f32::from(n % 4) * 10.0 + 5.0)).collect();
        at(&looks::swatch(&kit, Some(shown), false), (40, 40), &points)
    };
    for (n, square) in middles(Color::TRANSPARENT).into_iter().enumerate() {
        let light = (n / 4 + n % 4).is_multiple_of(2);
        assert_eq!(square == Color::WHITE, light, "square {n}: {square:?}");
    }
    assert_eq!(middles(Color::RED), [Color::RED; 16]);
}

#[test]
fn a_build_up_is_ten_cards_and_the_four_that_come() {
    let kit = common::kit();
    let (w, h) = (130.0_f32, 80.0_f32);
    let pad = w * 0.08;
    let (across, down) = ((w - pad * 2.0) / 10.0, (h - pad * 2.0) / 4.0);
    let middle = |i: u8| {
        let (x, y) = (f32::from(i % 7) * across * 1.3, f32::from(i / 7) * down * 1.3);
        (pad * 2.0 + x + across * 0.55, pad * 2.0 + y + down * 0.55)
    };
    let points: Vec<_> = (0..14).map(middle).collect();
    let drawn = at(&looks::style(&kit, Presentation::STYLE_BUILD_UP), (130, 80), &points);
    assert_eq!(drawn[..10], [kit.colors.ink; 10]);
    // Quiet is ink seen through: on paper it is neither.
    assert!(drawn[10..].iter().all(|c| ![kit.colors.ink, Color::WHITE].contains(c)), "{drawn:?}");
}
