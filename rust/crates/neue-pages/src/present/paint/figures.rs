//! A slide's tables, charts and numbers (`TableBlock`, `ChartBlock`, `StatBlock`), in the slide's own units.

use neue_core::present::chart_inks::{self, ChartInk};
use neue_core::present::present_model::{Chart, ChartSeries, Element};
use neue_core::present::record::take_rate::said;
use neue_core::present::themes::slide_color;
use neue_kit::layout::kotlin_round;
use skia_safe::{Canvas, Color, PaintCap, PaintJoin, Path, PathBuilder, PathEffect, Rect};

use super::cards::reads_on;
use super::words::{Label, Room, role_look};
use super::{View, shapes};

/// `TableBlock`: each column as wide as its longest word asks, the room left shared out, then the largest face at which every
/// word fits its column, so words wrap whole and are never split.
pub fn table(canvas: &Canvas, view: &View<'_>, rows: &[Vec<String>], (w, h): (f32, f32)) {
    if rows.is_empty() {
        return;
    }
    let (theme, set) = (view.theme, view.set());
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let row = h / rows.len() as f32;
    let (pad, probe) = (24.0, 100.0);
    let widest = |c: usize| {
        let words = rows.iter().filter_map(|row| row.get(c)).flat_map(|cell| cell.split(' '));
        let said = words.filter(|word| !neue_core::kotlin::is_blank(word)).map(|word| {
            let label = Label { bold: true, lines: Some(1), ..Label::new(word, &theme.body_font, probe, Color::BLACK) };
            set.label(&label, Room::Free).w
        });
        said.fold(0.0, f32::max)
    };
    let widest: Vec<f32> = (0..cols).map(widest).collect();
    let need: f32 = widest.iter().sum();
    let wanted = (row * 0.42).min(34.0);
    let size = if need <= 0.0 { wanted } else { wanted.min((w - pad * cols as f32) / need * probe * 0.98).max(10.0) };
    let natural: Vec<f32> = widest.iter().map(|wide| wide * size / probe + pad).collect();
    let spare = ((w - natural.iter().sum::<f32>()) / cols as f32).max(0.0);
    let accent = shapes::or(Some("@accent"), "#000000", theme);
    let text = shapes::or(Some("@text"), "#000000", theme);
    for (r, cells) in rows.iter().enumerate() {
        let top = r as f32 * row;
        let stripe = Rect::from_xywh(0.0, top, w, row);
        let header = r == 0;
        if header {
            canvas.draw_rect(stripe, &shapes::ink(accent));
        } else if r % 2 == 0 {
            let under = shapes::faded(shapes::or(Some("@surface"), "#FFFFFF", theme), 0.55);
            canvas.draw_rect(stripe, &shapes::ink(under));
        }
        let mut left = 0.0;
        for (c, (cell, natural)) in cells.iter().zip(&natural).enumerate() {
            let wide = natural + spare;
            let label = Label {
                bold: header,
                middle: c > 0,
                lines: Some(2),
                cut: true,
                ..Label::new(cell, &theme.body_font, size, if header { reads_on(accent) } else { text })
            };
            let said = set.label(&label, Room::UpTo(kotlin_round(wide - pad) as f32));
            let x = left + if c == 0 { pad / 2.0 } else { (wide - said.w) / 2.0 };
            said.paint(canvas, x, top + (row - said.h) / 2.0);
            left += wide;
        }
    }
    let edge = shapes::faded(shapes::or(Some("@line"), "#000000", theme), 0.4);
    canvas.draw_rect(Rect::from_wh(w, h), &shapes::line(edge, 2.0));
}

/// `trimNumber`: a whole number as one, any other to one place.
fn number(x: f32) -> String {
    let whole = kotlin_round(x);
    if x.fract().abs() < f32::MIN_POSITIVE {
        return whole.to_string();
    }
    format!("{}{}", if x < 0.0 { "-" } else { "" }, said(f64::from(x.abs()), 1))
}

/// `drawInked`: `path` filled with `ink`, or hatched with it inside an outline of it.
fn inked(canvas: &Canvas, path: &Path, ink: ChartInk) {
    let colour = shapes::colour(ink.argb);
    if !ink.hatched {
        canvas.draw_path(path, &shapes::ink(colour));
        return;
    }
    let b = path.bounds();
    canvas.save();
    canvas.clip_path(path, None, true);
    let rule = shapes::line(colour, 3.5);
    let mut x = b.left - b.height();
    let step = 12.0_f32.max((b.width() + b.height()) / 4_000.0);
    while x < b.right {
        canvas.draw_line((x, b.bottom), (x + b.height(), b.top), &rule);
        x += step;
    }
    canvas.restore();
    canvas.draw_path(path, &shapes::line(colour, 3.0));
}

fn block(canvas: &Canvas, r: Rect, ink: ChartInk) {
    inked(canvas, &Path::rect(r, None), ink);
}

/// What a chart is drawn with.
struct Marks<'a> {
    canvas: &'a Canvas,
    view: &'a View<'a>,
    chart: &'a Chart,
    inks: Vec<ChartInk>,
    labels: Vec<ChartInk>,
    ground: Color,
    size: (f32, f32),
}

impl Marks<'_> {
    fn ink(&self, i: usize) -> ChartInk {
        let none = ChartInk { argb: 0xFF00_0000, hatched: false };
        chart_inks::at(&self.inks, i32::try_from(i).unwrap_or(0)).unwrap_or(none)
    }

    /// A label's: its group's colour where it is about one.
    fn of_label(&self, i: usize) -> ChartInk {
        self.labels.get(i).copied().unwrap_or_else(|| self.ink(i))
    }

    /// A series' own colour, or the chart's next.
    fn of_series(&self, i: usize, series: &ChartSeries) -> ChartInk {
        let own = series.color.as_deref().and_then(|c| slide_color::argb(Some(c), self.view.theme));
        own.map_or_else(|| self.ink(i), |argb| ChartInk { argb, hatched: false })
    }

    fn quiet(&self) -> Color {
        shapes::or(Some("@muted"), "#888888", self.view.theme)
    }

    fn strong(&self) -> Color {
        shapes::or(Some("@text"), "#000000", self.view.theme)
    }

    fn label<'b>(&'b self, words: &'b str, colour: Color) -> Label<'b> {
        Label::new(words, &self.view.theme.body_font, 24.0, colour)
    }

    fn rule(&self, from: (f32, f32), to: (f32, f32)) {
        let line = shapes::faded(shapes::or(Some("@line"), "#000000", self.view.theme), 0.4);
        self.canvas.draw_line(from, to, &shapes::line(line, 2.0));
    }

    /// A pie or a ring, with its names beside it.
    fn pie(&self, values: &[f32]) {
        let (w, h) = self.size;
        let total = values.iter().sum::<f32>().max(0.0001);
        let side = (w * 0.6).min(h);
        let whole = Rect::from_xywh((w * 0.6 - side) / 2.0, (h - side) / 2.0, side, side);
        let mut start = -90.0;
        for (i, value) in values.iter().enumerate() {
            let sweep = 360.0 * value / total;
            let ink = self.of_label(i);
            if self.chart.kind == Chart::DONUT {
                let (ring, within) = (side * 0.2, whole.with_inset((side * 0.12, side * 0.12)));
                let arc = |colour: Color, width: f32| {
                    self.canvas.draw_arc(within, start, sweep - 1.0, false, &shapes::line(colour, width));
                };
                arc(shapes::colour(ink.argb), ring);
                if ink.hatched {
                    arc(self.ground, ring * 0.4);
                }
            } else {
                let mut wedge = PathBuilder::new();
                wedge.move_to(whole.center());
                wedge.arc_to(whole, start, sweep, false);
                wedge.close();
                inked(self.canvas, &wedge.detach(), ink);
            }
            start += sweep;
        }
        for (i, name) in self.chart.labels.iter().enumerate() {
            let (x, y) = (w * 0.66, h * 0.15 + i as f32 * 46.0);
            block(self.canvas, Rect::from_xywh(x, y, 26.0, 26.0), self.of_label(i));
            let share = values.get(i).map(|v| if self.chart.percent { *v } else { 100.0 * v / total });
            let words = share.map_or_else(|| name.clone(), |share| format!("{name} {}%", kotlin_round(share)));
            let said = self.view.set().label(&self.label(&words, self.strong()), Room::Free);
            said.paint(self.canvas, x + 38.0, y - 4.0);
        }
    }

    /// Each series a line through its points: a hatched one dashed, its points open, told apart without colour.
    fn lines(&self, n: usize, top: f32) {
        let (w, h) = self.size;
        let bottom = h - 40.0;
        for (si, series) in self.chart.series.iter().enumerate() {
            let ink = self.of_series(si, series);
            let colour = shapes::colour(ink.argb);
            let mut path = PathBuilder::new();
            for (i, value) in series.values.iter().enumerate() {
                let x = if n > 1 { i as f32 * w / (n as f32 - 1.0) } else { w / 2.0 };
                let point = (x, bottom - bottom * value / top);
                if i == 0 {
                    path.move_to(point);
                } else {
                    path.line_to(point);
                }
                if ink.hatched {
                    self.canvas.draw_circle(point, 8.0, &shapes::line(colour, 3.0));
                } else {
                    self.canvas.draw_circle(point, 7.0, &shapes::ink(colour));
                }
            }
            let mut line = shapes::line(colour, 5.0);
            line.set_stroke_cap(PaintCap::Round);
            line.set_stroke_join(PaintJoin::Round);
            if ink.hatched {
                line.set_path_effect(PathEffect::dash(&[18.0, 12.0], 0.0));
            }
            self.canvas.draw_path(&path.detach(), &line);
        }
        self.rule((0.0, bottom), (w, bottom));
    }

    /// Bars lying or standing, each with its value, its name, and a legend where there are several series.
    fn bars(&self, n: usize, top: f32) {
        let (w, h) = self.size;
        let (canvas, set, series) = (self.canvas, self.view.set(), &self.chart.series);
        let lying = self.chart.kind == Chart::BAR;
        let named = series.len() > 1 && series.iter().any(|s| !neue_core::kotlin::is_blank(&s.name));
        let legend = if named { 40.0 } else { 0.0 };
        let span = (if lying { h - legend } else { w }) / n as f32;
        let bar = span * 0.72 / series.len() as f32;
        let gutter = if lying {
            let one =
                |name: &String| set.label(&Label { lines: Some(1), ..self.label(name, self.quiet()) }, Room::Free).w;
            let longest = self.chart.labels.iter().map(one).fold(0.0, f32::max);
            (longest + 16.0).clamp(w * 0.12, w * 0.4)
        } else {
            0.0
        };
        let extent = if lying { w - gutter - 90.0 } else { h - 44.0 - legend };
        for i in 0..n {
            for (si, one) in series.iter().enumerate() {
                let Some(value) = one.values.get(i) else { continue };
                let long = extent * (value / top).clamp(0.0, 1.0);
                let start = i as f32 * span + span * 0.14 + si as f32 * bar + if lying { legend } else { 0.0 };
                let thick = bar * 0.92;
                let r = if lying {
                    Rect::from_xywh(gutter, start, long, thick)
                } else {
                    Rect::from_xywh(start, legend + extent - long, thick, long)
                };
                let of_group = series.len() == 1 && self.chart.groups.is_some() && one.color.is_none();
                block(canvas, r, if of_group { self.of_label(i) } else { self.of_series(si, one) });
                let words = if self.chart.percent { format!("{}%", kotlin_round(*value)) } else { number(*value) };
                let said = set.label(&self.label(&words, self.strong()), Room::Free);
                let at = if lying {
                    (gutter + long + 8.0, start + (bar - said.h) / 2.0)
                } else {
                    (start + (bar - said.w) / 2.0, (legend + extent - long - said.h - 4.0).max(legend))
                };
                said.paint(canvas, at.0, at.1);
            }
            let Some(name) = self.chart.labels.get(i) else { continue };
            let label = Label { lines: Some(1), cut: true, ..self.label(name, self.quiet()) };
            let said = set.label(&label, Room::UpTo(kotlin_round(if lying { gutter - 12.0 } else { span }) as f32));
            let from = i as f32 * span;
            let at = if lying {
                (0.0, legend + from + (span - said.h) / 2.0)
            } else {
                (from + (span - said.w) / 2.0, h - said.h)
            };
            said.paint(canvas, at.0, at.1);
        }
        if !named {
            return;
        }
        let mut x = gutter;
        for (si, one) in series.iter().enumerate().filter(|(_, one)| !neue_core::kotlin::is_blank(&one.name)) {
            let said = set.label(&Label { lines: Some(1), ..self.label(&one.name, self.strong()) }, Room::Free);
            block(canvas, Rect::from_xywh(x, 4.0, 22.0, 22.0), self.of_series(si, one));
            said.paint(canvas, x + 30.0, 4.0 + (22.0 - said.h) / 2.0);
            x += 30.0 + said.w + 28.0;
        }
    }
}

/// `ChartBlock`.
pub fn chart(canvas: &Canvas, view: &View<'_>, chart: &Chart, size: (f32, f32)) {
    let Some(first) = chart.series.first() else { return };
    let inks = chart_inks::of(view.theme);
    let ground = slide_color::argb(Some("@bg"), view.theme).unwrap_or(0xFF00_0000);
    let named = i32::try_from(chart.labels.len().max(first.values.len())).unwrap_or(i32::MAX);
    let group = |index: i32| i64::from(shapes::argb(view.group_colour(index)));
    let labels = chart_inks::for_groups(named, chart.groups.as_deref(), group, &inks, ground).unwrap_or_default();
    let marks = Marks { canvas, view, chart, inks, labels, ground: shapes::colour(ground), size };
    let most = chart.series.iter().flat_map(|s| &s.values).copied().reduce(f32::max).unwrap_or(1.0);
    let top = chart.max.unwrap_or(most.max(0.0001));
    let n = chart.series.iter().map(|s| s.values.len()).fold(chart.labels.len(), usize::max);
    match chart.kind.as_str() {
        Chart::PIE | Chart::DONUT => marks.pie(&first.values),
        Chart::LINE => marks.lines(n, top),
        _ => marks.bars(n.max(1), top),
    }
}

/// `StatBlock`: a number as large as its box lets it be, and what it is under it, which takes two fifths of the box at most.
pub fn number_block(canvas: &Canvas, view: &View<'_>, e: &Element, (w, h): (f32, f32)) {
    let Some(stat) = &e.stat else { return };
    let (theme, set) = (view.theme, view.set());
    let heading = role_look(Element::ROLE_TITLE, theme);
    let said: Vec<&str> =
        [stat.label.as_str(), &stat.sub].into_iter().filter(|s| !neue_core::kotlin::is_blank(s)).collect();
    let words = said.join("\n");
    let text = shapes::or(Some("@text"), "#000000", theme);
    let under = |size: f32| {
        let label = Label { line: Some(size * 1.2), middle: true, ..Label::new(&words, &theme.body_font, size, text) };
        set.label(&label, Room::Fixed(kotlin_round(w) as f32))
    };
    let mut size = 38.0;
    let mut label = (!words.is_empty()).then(|| under(size));
    while size > 18.0 && label.as_ref().is_some_and(|label| label.h > h * 0.4) {
        size *= 0.88;
        label = Some(under(size));
    }
    let below = label.as_ref().map_or(0.0, |label| label.h);
    let accent = shapes::or(Some("@accent"), "#000000", theme);
    let large = |size: f32| {
        let bold = heading.weight >= 700;
        let label =
            Label { bold, middle: true, lines: Some(1), ..Label::new(&stat.value, &heading.font, size, accent) };
        set.label(&label, Room::Free)
    };
    let room = h - below;
    let mut size = room / 1.2;
    let mut value = large(size);
    if value.w > w {
        size *= w / value.w * 0.95;
        value = large(size);
    }
    if value.h > room {
        size *= room / value.h;
        value = large(size);
    }
    let top = ((h - value.h - below) / 2.0).max(0.0);
    value.paint(canvas, (w - value.w) / 2.0, top);
    if let Some(label) = label {
        label.paint(canvas, (w - label.w) / 2.0, top + value.h);
    }
}
