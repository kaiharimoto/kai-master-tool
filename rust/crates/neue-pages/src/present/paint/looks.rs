//! Colours to choose from (`SlideColors.kt`) and a style as a tiny picture of what it does (`StyleDiagram`): a slide's own
//! colours, shown where they are chosen.

use std::rc::Rc;

use neue_core::model::hsb;
use neue_core::present::present_model::Presentation;
use neue_core::present::themes::Theme;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Painter, Rect as Bounds};
use skia_safe::gradient_shader::{self, Flags};
use skia_safe::{Canvas, Color, Paint, Rect, TileMode};

use super::shapes;

/// Ready colours beyond the theme's: a spread a creator reaches for.
pub const SPREAD: [&str; 18] = [
    "#000000", "#3D3D3D", "#7A7A7A", "#B5B5B5", "#E6E6E6", "#FFFFFF", "#E5383B", "#F77F00", "#FCBF49", "#2A9D8F",
    "#3A86FF", "#8338EC", "#FF006E", "#06D6A0", "#118AB2", "#FFD166", "#8D5524", "#00B140",
];

fn painter(draw: impl Fn(&Canvas, f32, f32) + 'static) -> Painter {
    Painter::still(Rc::new(move |canvas: &Canvas, b: Bounds| {
        canvas.save();
        canvas.translate((b.x as f32, b.y as f32));
        canvas.clip_rect(Rect::from_iwh(b.width, b.height), None, true);
        draw(canvas, b.width as f32, b.height as f32);
        canvas.restore();
    }))
}

/// An edge `wide` pixels inside a box.
fn edge(canvas: &Canvas, w: f32, h: f32, colour: Color, wide: f32) {
    canvas.draw_rect(Rect::from_wh(w, h).with_inset((wide / 2.0, wide / 2.0)), &shapes::line(colour, wide));
}

/// A dp of faint ink inside a colour's field, or of `ink` round the ways to another.
pub fn field(kit: &Kit, ink: bool) -> Painter {
    let (faint, wide) = chosen_edge(kit, false);
    let ring = if ink { kit.colors.ink } else { faint };
    painter(move |canvas, w, h| edge(canvas, w, h, ring, wide))
}

/// The edge of something to choose: a dp of faint ink, or two of ink for the one chosen.
fn chosen_edge(kit: &Kit, chosen: bool) -> (Color, f32) {
    let wide = if chosen { 2.0 } else { 1.0 };
    (if chosen { kit.colors.ink } else { kit.colors.ink25 }, (wide * kit.density).round().max(1.0))
}

/// `Swatch(color, selected)`: a colour, a checker under one that is seen through, and a stroke for none.
pub fn swatch(kit: &Kit, colour: Option<Color>, chosen: bool) -> Painter {
    let (ring, wide) = chosen_edge(kit, chosen);
    painter(move |canvas, w, h| {
        match colour {
            None => {
                canvas.draw_rect(Rect::from_wh(w, h), &shapes::ink(Color::WHITE));
                canvas.draw_line((0.0, h), (w, 0.0), &shapes::line(shapes::faded(Color::BLACK, 0.5), 1.5));
            }
            Some(colour) => {
                let side = w / 4.0;
                for (i, j) in (0..4_u8).flat_map(|i| (0..4_u8).map(move |j| (i, j))).filter(|_| colour.a() < 255) {
                    let square = Rect::from_xywh(f32::from(i) * side, f32::from(j) * side, side, side);
                    let dark = shapes::faded(Color::BLACK, 0.15);
                    canvas.draw_rect(square, &shapes::ink(if (i + j).is_multiple_of(2) { Color::WHITE } else { dark }));
                }
                canvas.draw_rect(Rect::from_wh(w, h), &shapes::ink(colour));
            }
        }
        edge(canvas, w, h, ring, wide);
    })
}

/// `ThemeSwatch`: a theme's ground, a line of its words and its four accents.
pub fn theme(kit: &Kit, theme: &Theme, chosen: bool) -> Painter {
    let (ring, wide) = chosen_edge(kit, chosen);
    let theme = theme.clone();
    painter(move |canvas, w, h| {
        let own = |token: &str| shapes::ink(shapes::or(Some(token), "#000000", &theme));
        let to = theme.background_to.as_deref().and_then(|to| shapes::read(to, &theme));
        let ground = match to {
            Some(to) => ramp(&[shapes::or(Some("@bg"), "#000000", &theme), to], (0.0, 0.0), (w, h)),
            None => own("@bg"),
        };
        canvas.draw_rect(Rect::from_wh(w, h), &ground);
        canvas.draw_rect(Rect::from_xywh(w * 0.1, h * 0.22, w * 0.5, h * 0.12), &own("@text"));
        canvas.draw_rect(Rect::from_xywh(w * 0.1, h * 0.44, w * 0.35, h * 0.07), &own("@muted"));
        for (i, token) in (0..4_u8).zip(["@accent", "@accent2", "@accent3", "@accent4"]) {
            let left = w * (0.1 + f32::from(i) * 0.13);
            canvas.draw_rect(Rect::from_xywh(left, h * 0.68, w * 0.1, h * 0.14), &own(token));
        }
        edge(canvas, w, h, ring, wide);
    })
}

fn ramp(colours: &[Color], from: (f32, f32), to: (f32, f32)) -> Paint {
    let mut paint = shapes::ink(Color::BLACK);
    let mixed = Flags::INTERPOLATE_COLORS_IN_PREMUL;
    paint.set_shader(gradient_shader::linear((from, to), colours, None, TileMode::Clamp, mixed, None));
    paint
}

fn of_hue(hue: f32) -> Color {
    let [r, g, b] = hsb::to_rgb(hue, 1.0, 1.0);
    shapes::colour(i64::from(u32::from_be_bytes([0xFF, r, g, b])))
}

/// Every shade of a hue: saturation across, brightness down, and where the one chosen stands.
pub fn shades(hue: f32, (saturation, brightness): (f32, f32)) -> Painter {
    painter(move |canvas, w, h| {
        let whole = Rect::from_wh(w, h);
        canvas.draw_rect(whole, &ramp(&[Color::WHITE, of_hue(hue)], (0.0, 0.0), (w, 0.0)));
        canvas.draw_rect(whole, &ramp(&[Color::TRANSPARENT, Color::BLACK], (0.0, 0.0), (0.0, h)));
        let at = (saturation * w, (1.0 - brightness) * h);
        canvas.draw_circle(at, 7.0, &shapes::line(Color::WHITE, 2.5));
        canvas.draw_circle(at, 9.0, &shapes::line(Color::BLACK, 1.0));
    })
}

/// The hues, and the one chosen.
pub fn hues(hue: f32) -> Painter {
    painter(move |canvas, w, h| {
        let all: Vec<Color> = (0..=6_u8).map(|i| of_hue(f32::from(i) / 6.0)).collect();
        canvas.draw_rect(Rect::from_wh(w, h), &ramp(&all, (0.0, 0.0), (w, 0.0)));
        canvas.draw_rect(Rect::from_xywh(hue * w - 2.0, 0.0, 4.0, h), &shapes::ink(Color::BLACK));
    })
}

/// `StyleDiagram(style)`: the deck's cards as blocks, those talked about in ink and the rest in quiet.
pub fn style(kit: &Kit, style: &str) -> Painter {
    let (ink, quiet, style) = (shapes::ink(kit.colors.ink), shapes::ink(kit.colors.quiet), style.to_string());
    painter(move |canvas, w, h| {
        let pad = w * 0.08;
        let (across, down) = ((w - pad * 2.0) / 10.0, (h - pad * 2.0) / 4.0);
        match style.as_str() {
            Presentation::STYLE_SLIDES => {
                let tall = h * 0.7;
                let wide = tall * 0.69;
                canvas.draw_rect(Rect::from_xywh((w - wide) / 2.0, (h - tall) / 2.0, wide, tall), &ink);
            }
            Presentation::STYLE_BUILD_UP => {
                for i in 0..14_u8 {
                    let x = pad * 2.0 + f32::from(i % 7) * across * 1.3;
                    let y = pad * 2.0 + f32::from(i / 7) * down * 1.3;
                    let of = if i >= 10 { &quiet } else { &ink };
                    canvas.draw_rect(Rect::from_xywh(x, y, across * 1.1, down * 1.1), of);
                }
            }
            _ => {
                for (row, col) in (0..4_u8).flat_map(|row| (0..10_u8).map(move |col| (row, col))) {
                    let of = if row == 1 && (2..=5).contains(&col) { &ink } else { &quiet };
                    let (x, y) = (pad + f32::from(col) * across + 1.0, pad + f32::from(row) * down + 1.0);
                    canvas.draw_rect(Rect::from_xywh(x, y, across - 2.0, down - 2.0), of);
                }
            }
        }
    })
}

/// A picture whole in `size` pixels, in the middle of them; nothing while it is on its way.
pub fn print(picture: Option<skia_safe::Image>, size: (i32, i32)) -> Node {
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, b: Bounds| {
        if let Some(picture) = &picture {
            canvas.save();
            canvas.translate((b.x as f32, b.y as f32));
            super::pictures::cover(canvas, picture, (b.width as f32, b.height as f32), &[], true);
            canvas.restore();
        }
    }));
    Node::space().outside(vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Draw(draw)])
}

/// The camera's picture over a whole box, cropped to it, and mirrored or not (`CameraPicture`).
pub fn film(picture: skia_safe::Image, mirror: bool) -> Painter {
    painter(move |canvas, w, h| super::camera::film(canvas, &picture, (w, h), mirror))
}
