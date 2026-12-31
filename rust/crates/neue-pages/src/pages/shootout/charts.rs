//! Shootout's charts, named content (`ShootoutCharts.kt`; NEUE-UI §12): the rule at zero or at the base rate, an estimate's
//! square with its 80 % range thick and its 95 % range thin, the turn's draw as a hollow square on its 95 % range, and the
//! agreement bar's two ranges and the person's bar. In ink, quiet and paper alone; the presses on a plot, and every word
//! round it, are the page's.

use std::rc::Rc;

use neue_core::shootout::model::ratings::Estimate;
use neue_core::shootout::teach::agreement::Range;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Painter, Rect};
use skia_safe::{Canvas, Color, Paint, PaintStyle};

use super::axis::Axis;

/// The marks, in dp: a hair, the thick range, and the plot's and the bar's squares.
const HAIR: f32 = 1.0;
const THICK: f32 = 3.0;
const PLOT_SQUARE: f32 = 7.0;
const BAR_SQUARE: f32 = 6.0;

/// The canvas a chart is drawn on, `width` by `height` pixels.
struct Marks<'a> {
    canvas: &'a Canvas,
    density: f32,
    width: f32,
    height: f32,
}

impl Marks<'_> {
    fn stroke(&self, colour: Color, wide: f32, from: (f32, f32), to: (f32, f32)) {
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(colour);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(wide * self.density);
        self.canvas.draw_line(from, to, &paint);
    }

    /// A rule the whole height of the box.
    fn rule(&self, colour: Color, x: f32) {
        self.stroke(colour, HAIR, (x, 0.0), (x, self.height));
    }

    fn across(&self, colour: Color, wide: f32, (from, to): (f32, f32), y: f32) {
        self.stroke(colour, wide, (from, y), (to, y));
    }

    fn filled(&self, colour: Color, (x, y): (f32, f32), (width, height): (f32, f32)) {
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(colour);
        self.canvas.draw_rect(skia_safe::Rect::from_xywh(x, y, width, height), &paint);
    }

    fn square(&self, colour: Color, (x, y): (f32, f32), side: f32) {
        self.filled(colour, (x - side / 2.0, y - side / 2.0), (side, side));
    }

    fn hollow(&self, colour: Color, (x, y): (f32, f32), side: f32) {
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(colour);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(1.5 * self.density);
        self.canvas.draw_rect(skia_safe::Rect::from_xywh(x - side / 2.0, y - side / 2.0, side, side), &paint);
    }
}

/// A box drawn by `draws`, the colours handed to it: ink, quiet and paper.
fn drawn(kit: &Kit, draws: impl Fn(&Marks<'_>, [Color; 3]) + 'static) -> Modifier {
    let (density, colours) = (kit.density, [kit.colors.ink, kit.colors.quiet, kit.colors.paper]);
    Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        let saved = canvas.save();
        canvas.translate((at.x as f32, at.y as f32));
        draws(&Marks { canvas, density, width: at.width as f32, height: at.height as f32 }, colours);
        canvas.restore_to_count(saved);
    })))
}

/// One cell of the plot (`drawPlotCell`): the rule at zero, `open` (the opening hand) and `draw` (as the turn's draw) below it.
pub(super) fn plot_cell(kit: &Kit, axis: Axis, open: Option<Estimate>, draw: Option<Estimate>) -> Modifier {
    drawn(kit, move |on, [ink, quiet, paper]| {
        let x = |v: f64| axis.x(v) * on.width;
        let ends = |(from, to): (f64, f64)| (x(from), x(to));
        on.rule(quiet, x(0.0));
        let side = PLOT_SQUARE * on.density;
        if let Some(e) = &open {
            let y = if draw.is_some() { on.height * 0.36 } else { on.height / 2.0 };
            on.across(quiet, HAIR, ends(e.range95()), y);
            on.across(ink, THICK, ends(e.range80()), y);
            on.square(ink, (x(e.value), y), side);
        }
        if let Some(e) = &draw {
            let y = if open.is_some() { on.height * 0.74 } else { on.height / 2.0 };
            on.across(quiet, HAIR, ends(e.range95()), y);
            on.square(paper, (x(e.value), y), side);
            on.hollow(ink, (x(e.value), y), side);
        }
    })
}

/// A rate on 0–100 % with its situation's `base` as a tick (`RangeBar`).
pub(super) fn range_bar(kit: &Kit, e: Estimate, base: f64) -> Modifier {
    drawn(kit, move |on, [ink, quiet, _]| {
        let x = |v: f64| (v / 100.0).clamp(0.0, 1.0) as f32 * on.width;
        let ends = |(from, to): (f64, f64)| (x(from), x(to));
        let middle = on.height / 2.0;
        on.rule(quiet, x(base));
        on.across(quiet, HAIR, ends(e.range95()), middle);
        on.across(ink, THICK, ends(e.range80()), middle);
        on.square(ink, (x(e.value), middle), BAR_SQUARE * on.density);
    })
}

/// Agreement, 50 % to 100 % across (`AgreementBar`): the range thin, the range on the hands Ai was sure of thick, and the
/// person's bar a tick the thick range's left end must clear.
pub(super) fn agreement_bar(kit: &Kit, all: Range, sure: Range, bar: f64) -> Modifier {
    drawn(kit, move |on, [ink, quiet, _]| {
        let x = |v: f64| (((v - 0.5) / 0.5).clamp(0.0, 1.0) * f64::from(on.width)) as f32;
        let middle = on.height / 2.0;
        on.across(quiet, HAIR, (x(all.lower), x(all.upper)), middle);
        if sure.upper > sure.lower {
            on.across(ink, THICK, (x(sure.lower), x(sure.upper)), middle);
        }
        on.filled(ink, (x(bar) - 0.5 * on.density, 0.0), (HAIR * on.density, on.height));
    })
}
