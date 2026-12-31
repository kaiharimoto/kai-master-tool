//! The marks of a chart Ai writes in a reply (`ChartMarks.kt`), content: the bars, the lines and their points, the fourth
//! series' hatching, the rules across and the bars' baseline, the numbers and labels, the legend's swatches, and an empty
//! zone of a board (`EmptyZone`). The series run solid ink, quiet outlined, faint outlined, then hatched. The chart's title
//! and its legend's names are the reply's words, in [`super::answer`].

use std::rc::Rc;

use neue_core::ai::text::chat_chart::{self, Chart, Type};
use neue_core::kotlin;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Modifier, Node, Painter, Rect, kotlin_round};
use neue_kit::reader::{Is, What};
use neue_kit::text::asked;
use skia_safe::textlayout::Paragraph;
use skia_safe::{Canvas, Color, Paint, PaintStyle, PathBuilder, PathEffect};

/// How many ticks a scale asks for (`ChatChart.ticks`'s own).
const TICKS: i32 = 4;

/// What the marks are drawn with.
pub(super) struct Pen<'a> {
    pub(super) kit: &'a Kit,
    canvas: &'a Canvas,
}

/// A series' fill: solid ink, quiet, faint, then none.
fn fill(kit: &Kit, series: usize) -> Option<Color> {
    [Some(kit.colors.ink), Some(kit.colors.quiet), Some(kit.colors.ink12), None][series % 4]
}

/// A rectangle's left, top, width and height.
type Box4 = (f32, f32, f32, f32);

fn paint(colour: Color, stroke: Option<f32>) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(colour);
    if let Some(width) = stroke {
        paint.set_style(PaintStyle::Stroke).set_stroke_width(width);
    }
    paint
}

impl Pen<'_> {
    pub(super) fn dp(&self, dp: f32) -> f32 {
        dp * self.kit.density
    }

    pub(super) fn line(&self, colour: Color, from: (f32, f32), to: (f32, f32)) {
        self.canvas.draw_line(from, to, &paint(colour, Some(self.dp(1.0))));
    }

    /// Words in the kit's label, on one line and no wider than `most` pixels.
    fn label(&self, words: &str, most: Option<f32>) -> Paragraph {
        let mut paragraph = self.kit.paragraph(words, Role::Label);
        paragraph.layout(f32::INFINITY);
        let wide = asked(&paragraph);
        paragraph.layout(most.map_or(wide, |most| wide.min(most)));
        paragraph
    }

    /// Slanting lines 5 dp apart, each held within the box.
    fn hatch(&self, (left, top, width, height): Box4) {
        let step = self.dp(5.0);
        let mut x = -height;
        while x < width {
            let (x0, x1) = ((left + x).max(left), (left + x + height).min(left + width));
            let y = |at: f32| top + height - (at - (left + x));
            self.line(self.kit.colors.ink, (x0, y(x0)), (x1, y(x1)));
            x += step;
        }
    }

    /// A mark's number over it, in the kit's label, kept within `width`.
    pub(super) fn number(&self, words: &str, at: f32, width: f32) {
        let number = self.label(words, None);
        let half = asked(&number) / 2.0;
        number.paint(self.canvas, ((at - half).clamp(0.0, (width - 2.0 * half).max(0.0)), 0.0));
    }

    pub(super) fn rect(&self, (left, top, width, height): Box4, colour: Color, stroke: Option<f32>) {
        let rect = skia_safe::Rect::from_xywh(left, top, width, height);
        self.canvas.draw_rect(rect, &paint(colour, stroke));
    }

    fn bar(&self, at: Box4, series: usize, fills: usize) {
        if at.2 <= 0.0 || at.3 <= 0.0 {
            return;
        }
        if let Some(colour) = fill(self.kit, fills) {
            self.rect(at, colour, None);
        }
        if series % 4 == 3 {
            self.hatch(at);
        }
        if series > 0 {
            self.rect(at, self.kit.colors.ink, Some(self.dp(1.0)));
        }
    }

    fn vertical(&self, chart: &Chart, (width, height): (f32, f32)) {
        let ticks = chat_chart::ticks(chart.max(), TICKS);
        let top = ticks.last().copied().filter(|top| *top > 0.0).unwrap_or(1.0);
        let numbers: Vec<Paragraph> =
            ticks.iter().map(|t| self.label(&chat_chart::label(*t, &chart.unit), None)).collect();
        let axis = numbers.iter().map(asked).fold(0.0, f32::max) + self.dp(6.0);
        let plot = height - self.dp(16.0) - self.dp(6.0);
        let y = |v: f64| self.dp(6.0) + (f64::from(plot) * (1.0 - v / top)) as f32;
        for (tick, number) in ticks.iter().zip(&numbers) {
            let at = y(*tick);
            self.line(self.kit.colors.ink12, (axis, at), (width, at));
            number.paint(self.canvas, (axis - asked(number) - self.dp(6.0), at - number.height() / 2.0));
        }
        let many = chart.labels.len();
        let slot = (width - axis) / many as f32;
        for (i, name) in chart.labels.iter().enumerate() {
            let name = self.label(name, Some((slot as i32).max(1) as f32));
            let left = axis + slot * i as f32 + (slot - name.max_width()) / 2.0;
            name.paint(self.canvas, (left, height - name.height()));
        }
        match chart.kind {
            Type::Line => self.lines(chart, (axis, slot), y),
            Type::Stacked => {
                let wide = slot * 0.6;
                for i in 0..many {
                    let mut base = 0.0;
                    for (s, series) in chart.series.iter().enumerate() {
                        let v = series.values[i].max(0.0);
                        let from = y(base + v);
                        let left = axis + slot * i as f32 + (slot - wide) / 2.0;
                        self.bar((left, from, wide, y(base) - from), s, s);
                        base += v;
                    }
                }
            }
            Type::Bar | Type::Hbar => {
                let group = slot * 0.72;
                let wide = group / chart.series.len() as f32;
                for (s, series) in chart.series.iter().enumerate() {
                    for (i, v) in series.values.iter().enumerate() {
                        let x = axis + slot * i as f32 + (slot - group) / 2.0 + wide * s as f32;
                        let (from, to) = (y(v.max(0.0)), y(0.0));
                        self.bar((x + 1.0, from, wide - 2.0, to - from), s, s);
                        if chart.series.len() == 1 && many <= 12 {
                            let number = self.label(&chat_chart::label(*v, &chart.unit), None);
                            let left = x + (wide - asked(&number)) / 2.0;
                            number.paint(self.canvas, (left, from - number.height() - self.dp(2.0)));
                        }
                    }
                }
            }
        }
    }

    /// A line for each series, the first whole and the others broken each their own way, a square at every value.
    fn lines(&self, chart: &Chart, (axis, slot): (f32, f32), y: impl Fn(f64) -> f32) {
        for (s, series) in chart.series.iter().enumerate() {
            let at = |i: usize, v: f64| (axis + slot * i as f32 + slot / 2.0, y(v));
            let mut path = PathBuilder::new();
            for (i, v) in series.values.iter().enumerate() {
                if i == 0 {
                    path.move_to(at(i, *v));
                } else {
                    path.line_to(at(i, *v));
                }
            }
            let dash: &[f32] = match s {
                0 => &[],
                1 => &[8.0, 4.0],
                2 => &[2.0, 3.0],
                _ => &[10.0, 3.0, 2.0, 3.0],
            };
            let mut paint = paint(self.kit.colors.ink, Some(self.dp(2.0)));
            let dash: Vec<f32> = dash.iter().map(|dp| self.dp(*dp)).collect();
            if !dash.is_empty() {
                paint.set_path_effect(PathEffect::dash(&dash, 0.0));
            }
            self.canvas.draw_path(&path.detach(), &paint);
            let side = self.dp(5.0);
            let colour = if s == 0 { self.kit.colors.ink } else { self.kit.colors.quiet };
            for (i, v) in series.values.iter().enumerate() {
                let (x, y) = at(i, *v);
                self.rect((x - side / 2.0, y - side / 2.0, side, side), colour, None);
            }
        }
    }

    fn horizontal(&self, chart: &Chart, (width, height): (f32, f32)) {
        let top = Some(chart.max()).filter(|top| *top > 0.0).unwrap_or(1.0);
        let widest = chart.labels.iter().map(|name| asked(&self.label(name, None))).fold(0.0, f32::max);
        let beside = (widest + self.dp(8.0)).min(width * 0.4);
        let plot = width - beside - self.dp(44.0);
        let row = height / chart.labels.len() as f32;
        for (i, name) in chart.labels.iter().enumerate() {
            let y = row * i as f32;
            let name = self.label(name, Some(((beside - self.dp(8.0)) as i32).max(1) as f32));
            name.paint(self.canvas, (0.0, y + (row - name.height()) / 2.0));
            let tall = (row - self.dp(6.0)) / chart.series.len() as f32;
            for (s, series) in chart.series.iter().enumerate() {
                let v = series.values[i];
                let wide = (f64::from(plot) * (v.max(0.0) / top)) as f32;
                let from = y + self.dp(3.0) + tall * s as f32;
                self.bar((beside, from, wide, tall - 1.0), s, s);
                let number = self.label(&chat_chart::label(v, &chart.unit), None);
                number.paint(self.canvas, (beside + wide + self.dp(4.0), from + (tall - number.height()) / 2.0));
            }
        }
        self.line(self.kit.colors.ink12, (beside, 0.0), (beside, height));
    }
}

pub(super) fn drawn(kit: &Kit, draw: impl Fn(&Pen<'_>, (f32, f32)) + 'static) -> Modifier {
    let kit = kit.clone();
    Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        let saved = canvas.save();
        canvas.translate((at.x as f32, at.y as f32));
        draw(&Pen { kit: &kit, canvas }, (at.width as f32, at.height as f32));
        canvas.restore_to_count(saved);
    })))
}

/// `ChartBlock`'s height in dp: a chart lying down has a row for each of its labels.
fn tall(chart: &Chart) -> i32 {
    match chart.kind {
        Type::Hbar => (chart.labels.len() as i32 * (14 + 8 * chart.series.len() as i32) + 8).max(60),
        Type::Bar | Type::Line | Type::Stacked => 176,
    }
}

/// `ChartMarks`, as wide as it may be.
pub(super) fn marks(kit: &Kit, chart: &Chart) -> Node {
    let height = kit.px(tall(chart) as f32);
    let heard = Is::a(What::Picture).called(said(chart));
    let chart = chart.clone();
    let draw = drawn(kit, move |pen, size| match chart.kind {
        Type::Hbar => pen.horizontal(&chart, size),
        Type::Bar | Type::Line | Type::Stacked => pen.vertical(&chart, size),
    });
    Node::space().is(heard).outside(vec![Modifier::FillMaxWidth, Modifier::Height(height), draw])
}

/// A chart by its values, for whoever hears it: each label, and what every series has there.
pub(crate) fn said(chart: &Chart) -> String {
    let named = |i: usize, name: &str| match chart.series.len() {
        0 | 1 => String::new(),
        _ if kotlin::is_blank(name) => format!("series {} ", i + 1),
        _ => format!("{name} "),
    };
    let point = |(at, label): (usize, &String)| {
        let own = chart.series.iter().enumerate().filter_map(|(i, series)| {
            let value = series.values.get(at)?;
            Some(format!("{}{}", named(i, &series.name), chat_chart::label(*value, &chart.unit)))
        });
        format!("{label}: {}", own.collect::<Vec<_>>().join(", "))
    };
    format!("Chart. {}", chart.labels.iter().enumerate().map(point).collect::<Vec<_>>().join("; "))
}

/// `ChartSwatch`: the legend's square for the series at `index`, filled as its bars are and edged in ink.
pub(super) fn swatch(kit: &Kit, index: usize) -> Node {
    let side = kit.px(10.0);
    let draw = drawn(kit, move |pen, (width, height)| {
        let whole = (0.0, 0.0, width, height);
        if let Some(colour) = fill(pen.kit, index) {
            pen.rect(whole, colour, None);
        }
        pen.edge((width, height), pen.kit.colors.ink);
        if index % 4 == 3 {
            pen.hatch(whole);
        }
    });
    Node::space().outside(vec![Modifier::Width(side), Modifier::Height(side), draw])
}

impl Pen<'_> {
    /// `border(1.dp, …)`: drawn inside the box's edge.
    fn edge(&self, (width, height): (f32, f32), colour: Color) {
        let thin = self.dp(1.0);
        self.rect((thin / 2.0, thin / 2.0, width - thin, height - thin), colour, Some(thin));
    }
}

/// `EmptyZone`: a card's place left empty on a board, the Field Zone's fainter.
pub(super) fn empty_zone(kit: &Kit, (width, height): (i32, i32), field: bool) -> Node {
    let draw = drawn(kit, move |pen, size| {
        let colour = if field { pen.kit.colors.ink06 } else { pen.kit.colors.ink12 };
        pen.edge(size, colour);
    });
    Node::space().outside(vec![Modifier::Width(width), Modifier::Height(height), draw])
}

/// A length of `Dp` arithmetic as whole pixels.
pub(super) fn whole(px: f32) -> i32 {
    kotlin_round(px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chart_of_several_says_whose_each_value_is_and_one_alone_does_not() {
        let two = r#"{"type":"bar","labels":["9","12"],"series":[{"name":"First","values":[78,88]},{"values":[83,91]}],"unit":"%"}"#;
        let two = chat_chart::parse(two).expect("a chart");
        assert_eq!(said(&two), "Chart. 9: First 78%, series 2 83%; 12: First 88%, series 2 91%");
        let one = chat_chart::parse(r#"{"labels":["9"],"series":[{"name":"Alone","values":[3]}]}"#).expect("a chart");
        assert_eq!(said(&one), "Chart. 9: 3");
    }
}
