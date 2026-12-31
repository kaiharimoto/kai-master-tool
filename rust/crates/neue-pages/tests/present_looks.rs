//! The small pictures a look is chosen by: a colour that is seen through, and a style's own cards.

use neue_pages_common as common;

use neue_core::present::present_model::Presentation;
use neue_core::present::themes;
use neue_kit::layout::{Painter, Rect};
use neue_pages::present::paint::{looks, shapes};
use skia_safe::{Color, surfaces};

/// What `painter` leaves on white paper at each of `points`.
fn at(painter: &Painter, (w, h): (i32, i32), points: &[(f32, f32)]) -> Vec<Color> {
    let mut surface = surfaces::raster_n32_premul((w, h)).expect("a surface");
    surface.canvas().clear(Color::WHITE);
    painter.draw(surface.canvas(), Rect { x: 0, y: 0, width: w, height: h });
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

#[test]
fn a_theme_is_its_ground_a_heading_a_line_and_its_four_accents() {
    let kit = common::kit();
    let theme = themes::all().iter().find(|theme| theme.background_to.is_none()).expect("one on a plain ground");
    let points = [(0.95, 0.5), (0.3, 0.28), (0.25, 0.475), (0.15, 0.75), (0.28, 0.75), (0.41, 0.75), (0.54, 0.75)];
    let points = points.map(|(x, y)| (x * 200.0, y * 100.0));
    let drawn = at(&looks::theme(&kit, theme, false), (200, 100), &points);
    let own = ["@bg", "@text", "@muted", "@accent", "@accent2", "@accent3", "@accent4"];
    assert_eq!(drawn, own.map(|token| shapes::or(Some(token), "#000000", theme)));
}

#[test]
fn the_hues_go_round_and_a_shade_grows_whiter_and_darker() {
    let near = |a: Color, b: Color| {
        let apart = |a: u8, b: u8| a.abs_diff(b) <= 6;
        assert!(apart(a.r(), b.r()) && apart(a.g(), b.g()) && apart(a.b(), b.b()), "{a:?} for {b:?}");
    };
    // The mark of the one chosen stands at the far end, out of the way.
    let third = |n: f32| (600.0 * n / 6.0, 5.0);
    let drawn = at(&looks::hues(0.95), (600, 10), &[third(1.0), third(2.0), third(3.0), third(4.0)]);
    for (a, b) in drawn.into_iter().zip([Color::YELLOW, Color::GREEN, Color::CYAN, Color::BLUE]) {
        near(a, b);
    }
    let corners = [(0.0, 0.0), (199.0, 0.0), (0.0, 199.0), (199.0, 199.0)];
    let drawn = at(&looks::shades(0.0, (0.5, 0.5)), (200, 200), &corners);
    for (a, b) in drawn.into_iter().zip([Color::WHITE, Color::RED, Color::BLACK, Color::BLACK]) {
        near(a, b);
    }
}
