//! The editor's marks over a slide (`SlideMarks.kt`), named content: a slide is a play surface, and what the editor draws on it
//! to work it is a mark on it, in ink and paper.
//!
//! - a slide's edge wherever it stands on the page, a dp of quiet, or of ink for the one in view;
//! - the safe margin, a dashed ink line over a paper one, so it reads on any slide;
//! - what is selected: 3 px of paper under 1.5 of ink, turned with it, eight handles and the one that turns;
//! - the picked camera's frame, dashed;
//! - the guides while something moves, and the box being dragged.

use neue_core::present::edit::snap::Guide;
use neue_core::present::edit::transform::{self, Handle};
use neue_core::present::stage::webcam_layout::{self, Box};
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Painter, Rect as Bounds};
use skia_safe::paint::Style;
use skia_safe::{Canvas, Color, Paint, PathEffect, Rect};
use std::rc::Rc;

/// A resize handle's side, in pixels.
const HANDLE: f32 = 9.0;
/// How far above its top edge the handle that turns it stands, in pixels, and how large it is.
const LIFT: f32 = 30.0;
const KNOB: f32 = 7.0;

/// `slideEdge(chosen)`: `node`, a slide or a picture of one `size` pixels large, with its edge drawn inside it.
pub fn edged(kit: &Kit, node: Node, size: (i32, i32), chosen: bool) -> Node {
    let (wide, colour) = (kit.density.max(1.0).round(), if chosen { kit.colors.ink } else { kit.colors.quiet });
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, b: Bounds| {
        let r = Rect::from_xywh(b.x as f32, b.y as f32, b.width as f32, b.height as f32);
        canvas.draw_rect(r.with_inset((wide / 2.0, wide / 2.0)), &stroke(colour, wide));
    }));
    let edge = Node::space().outside(vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Draw(draw)]);
    Node::stack((neue_kit::layout::Bias::START, neue_kit::layout::Bias::START), vec![node, edge])
}

fn fill(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(colour);
    paint
}

fn stroke(colour: Color, wide: f32) -> Paint {
    let mut paint = fill(colour);
    paint.set_style(Style::Stroke).set_stroke_width(wide);
    paint
}

fn faint(colour: Color, alpha: f32) -> Color {
    colour.with_a((alpha * 255.0 + 0.5) as u8)
}

/// `rotateHandle(b, rotation, s)`: where the handle that turns it stands, on the slide.
pub fn knob(b: &Box, rotation: f32, s: f32) -> (f32, f32) {
    let turned = rotation.to_radians();
    let lift = b.h / 2.0 + LIFT / s;
    (b.cx() + lift * turned.sin(), b.cy() - lift * turned.cos())
}

/// What is selected on a slide, and how it may be held.
#[derive(Debug, Clone, PartialEq)]
pub struct Selected {
    /// Where it stands.
    pub at: Box,
    /// How it is turned.
    pub rotation: f32,
}

/// Everything drawn over the slide being made.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    /// What is selected.
    pub selected: Vec<Selected>,
    /// Whether the one selected has its handles.
    pub handles: bool,
    /// The camera, when it is picked.
    pub camera: Option<Box>,
    /// The guides.
    pub guides: Vec<Guide>,
    /// The box being dragged.
    pub marquee: Option<Box>,
    /// Words written in place.
    pub writing: Option<Written>,
}

/// The caret and what is picked of words written where they stand, in their box's own units.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// Their box.
    pub at: Box,
    /// How it is turned.
    pub rotation: f32,
    /// What is picked, a box a line.
    pub picked: Vec<Rect>,
    /// The caret.
    pub caret: Rect,
}

impl Marks {
    /// Drawn over a slide whose corner the canvas stands at, `s` pixels to its unit.
    pub fn draw(&self, canvas: &Canvas, s: f32, (ink, paper): (Color, Color)) {
        let of = |b: &Box| Rect::from_xywh(b.x * s, b.y * s, b.w * s, b.h * s);
        let mut dashed = stroke(ink, 1.5);
        dashed.set_path_effect(PathEffect::dash(&[6.0, 6.0], 0.0));
        let safe = of(&webcam_layout::safe());
        canvas.draw_rect(safe, &stroke(faint(paper, 0.5), 2.5));
        let mut margin = dashed.clone();
        margin.set_stroke_width(1.0).set_color(faint(ink, 0.45));
        canvas.draw_rect(safe, &margin);
        for one in &self.selected {
            canvas.save();
            canvas.rotate(one.rotation, Some((one.at.cx() * s, one.at.cy() * s).into()));
            let round = of(&one.at).with_outset((1.0, 1.0));
            canvas.draw_rect(round, &stroke(paper, 3.0));
            canvas.draw_rect(round, &stroke(ink, 1.5));
            canvas.restore();
        }
        if let [one] = &self.selected[..]
            && self.handles
        {
            handles(canvas, &one.at, one.rotation, s, (ink, paper));
            let top = transform::handle_point(&one.at, one.rotation, Handle::Top);
            let (x, y) = knob(&one.at, one.rotation, s);
            canvas.draw_line((top.0 * s, top.1 * s), (x * s, y * s), &stroke(ink, 1.5));
            canvas.draw_circle((x * s, y * s), KNOB, &fill(paper));
            canvas.draw_circle((x * s, y * s), KNOB, &stroke(ink, 1.5));
        }
        if let Some(words) = &self.writing {
            canvas.save();
            canvas.rotate(words.rotation, Some((words.at.cx() * s, words.at.cy() * s).into()));
            canvas.translate((words.at.x * s, words.at.y * s));
            let of = |r: &Rect| Rect::new(r.left * s, r.top * s, r.right * s, r.bottom * s);
            for r in &words.picked {
                canvas.draw_rect(of(r), &fill(faint(ink, 0.2)));
            }
            let caret = of(&words.caret);
            let caret = Rect::from_xywh(caret.left - 1.0, caret.top, 2.0, caret.height());
            canvas.draw_rect(caret.with_outset((1.0, 1.0)), &fill(faint(paper, 0.8)));
            canvas.draw_rect(caret, &fill(ink));
            canvas.restore();
        }
        if let Some(camera) = &self.camera {
            let round = of(camera).with_outset((1.0, 1.0));
            canvas.draw_rect(round, &stroke(paper, 3.0));
            canvas.draw_rect(round, &dashed);
            handles(canvas, camera, 0.0, s, (ink, paper));
        }
        for g in &self.guides {
            let ends = if g.vertical { [(g.at, g.from), (g.at, g.to)] } else { [(g.from, g.at), (g.to, g.at)] };
            let [from, to] = ends.map(|(x, y)| (x * s, y * s));
            canvas.draw_line(from, to, &stroke(paper, 3.0));
            canvas.draw_line(from, to, &stroke(ink, 1.0));
        }
        if let Some(dragged) = &self.marquee {
            canvas.draw_rect(of(dragged), &fill(faint(ink, 0.08)));
            canvas.draw_rect(of(dragged), &stroke(ink, 1.0));
        }
    }
}

fn handles(canvas: &Canvas, b: &Box, rotation: f32, s: f32, (ink, paper): (Color, Color)) {
    for handle in Handle::ENTRIES {
        let (x, y) = transform::handle_point(b, rotation, handle);
        let square = Rect::from_xywh(x * s - HANDLE / 2.0, y * s - HANDLE / 2.0, HANDLE, HANDLE);
        canvas.draw_rect(square, &fill(paper));
        canvas.draw_rect(square, &stroke(ink, 1.5));
    }
}

/// `pictureSelection(…)`: `image` filling `size`, what is outside `crop` under a veil of ink, and the edge and corners of the
/// rest, each corner `handle` to its middle.
pub fn framed(
    canvas: &Canvas,
    image: &skia_safe::Image,
    (w, h): (f32, f32),
    crop: [f32; 4],
    handle: f32,
    (ink, paper): (Color, Color),
) {
    let mut smooth = Paint::default();
    smooth.set_anti_alias(true);
    let sampling = skia_safe::SamplingOptions::from(skia_safe::FilterMode::Linear);
    canvas.draw_image_rect_with_sampling_options(image, None, Rect::from_wh(w, h), sampling, &smooth);
    let [left, top, right, foot] = [crop[0] * w, crop[1] * h, crop[2] * w, crop[3] * h];
    let veil = fill(faint(ink, 0.52));
    for side in [
        Rect::new(0.0, 0.0, w, top),
        Rect::new(0.0, foot, w, h),
        Rect::new(0.0, top, left, foot),
        Rect::new(right, top, w, foot),
    ] {
        canvas.draw_rect(side, &veil);
    }
    let round = Rect::new(left, top, right, foot).with_outset((1.0, 1.0));
    canvas.draw_rect(round, &stroke(paper, 3.0));
    canvas.draw_rect(round, &stroke(ink, 1.5));
    for (x, y) in [(left, top), (left, foot), (right, top), (right, foot)] {
        let corner = Rect::from_xywh(x - handle, y - handle, handle * 2.0, handle * 2.0);
        canvas.draw_rect(corner, &fill(paper));
        canvas.draw_rect(corner, &stroke(ink, 1.5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    #[test]
    fn the_caret_turns_with_its_words_about_the_middle_of_their_box() {
        neue_kit::fonts::draws_its_fastest();
        let written = |rotation: f32| Written {
            at: Box::new(200.0, 100.0, 200.0, 80.0),
            rotation,
            picked: Vec::new(),
            caret: Rect::from_xywh(0.0, 0.0, 0.0, 80.0),
        };
        let ink_at = |rotation: f32, (x, y): (i32, i32)| {
            let mut surface = surfaces::raster_n32_premul((400, 300)).expect("a surface");
            surface.canvas().clear(Color::WHITE);
            let marks = Marks { writing: Some(written(rotation)), ..Marks::default() };
            marks.draw(surface.canvas(), 0.5, (Color::BLACK, Color::WHITE));
            surface.peek_pixels().expect("its pixels").get_color((x, y)).r() < 128
        };
        // At half size the box is 100, 50 to 200, 90 and its middle 150, 70: the caret goes from its left edge to its top.
        assert!(ink_at(0.0, (100, 80)) && !ink_at(0.0, (160, 20)));
        assert!(ink_at(90.0, (160, 20)) && !ink_at(90.0, (100, 80)));
    }
}
