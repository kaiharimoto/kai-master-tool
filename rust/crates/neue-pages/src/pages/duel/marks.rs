//! The duel's marks (`DuelTable.kt`'s frames, arrows and rings, `CardMarks.kt`): what is drawn on the play surface and on its
//! cards, never on chrome, so this one file is named for them in the look's law.

use std::rc::Rc;

use neue_core::layout::slot::Slot;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node, Painter, Rect};
use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, ClipOp, Color, Paint, PaintStyle, PathBuilder, PathEffect};

use crate::faces::skia_rect;

/// A battle plate's other number, and its stroke, on ink.
const QUIET_ON_INK: f32 = 0.6;
/// A token's face narrower than this says its name in Label, dp.
const SMALL_FACE: f32 = 72.0;

/// A line drawn from one point of the table to another, in pixels, and how it is drawn: the paper under it, its own width
/// and its head's, in dp, and half the head's angle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shaft {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub under: f32,
    pub line: f32,
    pub head: f32,
    pub half: f32,
}

fn stroke(colour: Color, width: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint
}

/// Outlines a dp wide at exact places, in pixels from the box's own corner: every zone and pile of the table.
pub(super) fn outlines(kit: &Kit, boxes: Vec<[f32; 4]>) -> Painter {
    let line = stroke(kit.colors.quiet, kit.density);
    Painter(Rc::new(move |canvas: &Canvas, at: Rect| {
        for [x, y, w, h] in &boxes {
            canvas.draw_rect(skia_safe::Rect::from_xywh(at.x as f32 + x, at.y as f32 + y, *w, *h), &line);
        }
    }))
}

/// `Modifier.border(width, colour)`: a stroke its own width wide inside the box's edge.
pub(super) fn border(kit: &Kit, width: f32, colour: Color) -> Modifier {
    let line = (width * kit.density).ceil();
    let paint = stroke(colour, line);
    Modifier::Draw(Painter(Rc::new(move |canvas: &Canvas, at: Rect| {
        let (r, half) = (skia_rect(at), line / 2.0);
        canvas.draw_rect(skia_safe::Rect::new(r.left + half, r.top + half, r.right - half, r.bottom - half), &paint);
    })))
}

/// A block of one colour behind what stands on a card.
pub(super) fn block(colour: Color) -> Modifier {
    Modifier::Draw(Painter(Rc::new(move |canvas: &Canvas, at: Rect| {
        let mut paint = Paint::default();
        paint.set_color(colour);
        canvas.draw_rect(skia_rect(at), &paint);
    })))
}

/// The table's arrows: ink over a paper edge, so they read on any art, each with its head at what it points at.
pub(super) fn arrows(kit: &Kit, shafts: Vec<Shaft>) -> Painter {
    let (ink, paper, density) = (kit.colors.ink, kit.colors.paper, kit.density);
    Painter(Rc::new(move |canvas: &Canvas, at: Rect| {
        let on = |p: (f32, f32)| (at.x as f32 + p.0, at.y as f32 + p.1);
        for s in &shafts {
            let (from, to) = (on(s.from), on(s.to));
            canvas.draw_line(from, to, &stroke(paper, s.under * density));
            canvas.draw_line(from, to, &stroke(ink, s.line * density));
            let (angle, head) = ((to.1 - from.1).atan2(to.0 - from.0), s.head * density);
            let wing = |turn: f32| (to.0 - head * (angle + turn).cos(), to.1 - head * (angle + turn).sin());
            let mut path = PathBuilder::new();
            path.move_to(to);
            path.line_to(wing(-s.half));
            path.line_to(wing(s.half));
            path.close();
            let mut fill = Paint::default();
            fill.set_anti_alias(true);
            fill.set_color(ink);
            canvas.draw_path(&path.detach(), &fill);
        }
    }))
}

/// How a dashed line on the table is broken, dp on and off.
const DASHES: [f32; 2] = [6.0, 4.0];

/// A slot grown by `by` dp each way, in the canvas's own pixels.
fn grown(kit_density: f32, at: Rect, slot: &Slot, by: f32) -> skia_safe::Rect {
    let r = slot.inflated(by);
    let d = kit_density;
    let (x, y) = (at.x as f32, at.y as f32);
    skia_safe::Rect::new(x + r.left * d, y + r.top * d, x + r.right() * d, y + r.bottom() * d)
}

/// A line broken as `dashes` say, dp.
fn dashed(mut line: Paint, dashes: [f32; 2], density: f32) -> Paint {
    line.set_path_effect(PathEffect::dash(&dashes.map(|dp| dp * density), 0.0));
    line
}

/// The veil over all of the table but for `holes`, each grown by 4 dp, as one shape: two that overlap are one hole.
fn veiled(canvas: &Canvas, kit: (Color, f32), at: Rect, holes: &[Slot]) {
    let (veil, density) = kit;
    let mut path = PathBuilder::new();
    for hole in holes {
        path.add_rect(grown(density, at, hole, 4.0), None, None);
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(veil);
    canvas.save();
    canvas.clip_path(&path.detach(), ClipOp::Difference, true);
    canvas.draw_rect(skia_rect(at), &paint);
    canvas.restore();
}

/// `SpotlightDim`: the table dimmed but for the cards `lit`, each with the selected card's line, and the places they go,
/// each with a dashed one.
pub(super) fn spot_dim(kit: &Kit, lit: Vec<Slot>, dest: Vec<Slot>) -> Painter {
    let (ink, veil, density) = (kit.colors.ink, kit.colors.veil, kit.density);
    let holes: Vec<Slot> = lit.iter().chain(&dest).copied().collect();
    Painter(Rc::new(move |canvas: &Canvas, at: Rect| {
        veiled(canvas, (veil, density), at, &holes);
        let line = stroke(ink, 2.0 * density);
        for slot in &lit {
            canvas.draw_rect(grown(density, at, slot, 5.0), &line);
        }
        let line = dashed(line, DASHES, density);
        for slot in &dest {
            canvas.draw_rect(grown(density, at, slot, 3.0), &line);
        }
    }))
}

/// A monster's battle numbers as the table shows them, and whether the second battles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stats {
    pub atk: String,
    pub def: Option<String>,
    pub defense: bool,
}

/// `StatPlate`: a monster's ATK and DEF, paper numerals on an ink plate `width` dp wide, the one that battles in full.
pub(super) fn plate(kit: &Kit, stats: &Stats, width: f32) -> Node {
    let line = stats.def.as_ref().map_or_else(|| stats.atk.clone(), |def| format!("{} / {def}", stats.atk));
    let fits = kit.width_of(&line, Role::TextMedium) as f32 / kit.density <= width - 8.0;
    let role = if fits { Role::TextMedium } else { Role::Label };
    let paper = kit.colors.paper;
    let faint = paper.with_a((QUIET_ON_INK * 255.0 + 0.5) as u8);
    let said = |words: &str, colour: Color| kit.nu_text(words, role, colour, Some(1), TextAlign::Left);
    let mut parts = vec![said(&stats.atk, if stats.defense && stats.def.is_some() { faint } else { paper })];
    if let Some(def) = &stats.def {
        parts.push(said(" / ", faint));
        parts.push(said(def, if stats.defense { paper } else { faint }));
    }
    let thin = kit.px(1.0);
    Node::row_along(0, Along::At(Bias::CENTER), Bias::CENTER, parts).outside(vec![
        Modifier::FillMaxWidth,
        block(kit.colors.ink),
        Modifier::Padding(0, thin, 0, thin),
    ])
}

/// `SetTag`: "Set", in paper on ink.
pub(super) fn set_tag(kit: &Kit) -> Node {
    let inset = kit.px(4.0);
    kit.nu_text("Set", Role::Label, kit.colors.paper, Some(1), TextAlign::Left)
        .outside(vec![block(kit.colors.ink), Modifier::Padding(inset, 0, inset, 0)])
}

/// `TokenFace`: the face of what has none, its name on paper with an ink edge, `width` dp across.
pub(super) fn token_face(kit: &Kit, name: &str, token: bool, width: f32) -> Node {
    let inset = kit.px(4.0);
    let small = width - 8.0 < SMALL_FACE;
    let (role, lines) = if small { (Role::Label, 4) } else { (Role::Text, 3) };
    let mut said = Vec::new();
    if token && !small {
        said.push(kit.nu_text("Token", Role::Label, kit.colors.quiet, Some(1), TextAlign::Left));
    }
    said.push(kit.nu_text(name, role, kit.colors.ink, Some(lines), TextAlign::Center));
    Node::stack((Bias::CENTER, Bias::CENTER), vec![Node::column(0, Bias::CENTER, said)]).outside(vec![
        Modifier::FillMaxSize,
        block(kit.colors.paper),
        border(kit, 1.0, kit.colors.ink),
        Modifier::Padding(inset, inset, inset, inset),
    ])
}
