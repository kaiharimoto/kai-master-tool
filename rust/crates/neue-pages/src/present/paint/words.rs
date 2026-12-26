//! A slide's words (`styledText`, `fitOf`, `TextBlock`): each run's face, size, weight and colour, the theme's where it has none
//! of its own, broken and shrunk to their box in the slide's own units.

use neue_core::kotlin;
use neue_core::present::present_model::{Element, Para, RunStyle};
use neue_core::present::themes::{Theme, slide_fonts};
use neue_kit::text::{Raster, asked, byte_of_unit, from_the_right, letter_after, letter_before, read_from_its_side};
use skia_safe::font_style::{FontStyle, Slant, Weight, Width};
use skia_safe::textlayout::{
    LineMetrics, Paragraph, ParagraphBuilder, ParagraphStyle, RectHeightStyle, RectWidthStyle, StrutStyle, TextAlign,
    TextDecoration, TextHeightBehavior, TextStyle,
};
use skia_safe::{Canvas, Color, Rect};

use super::MAX_MEASURE;
use super::faces::SlideFaces;
use super::shapes;

/// `RoleLook`: a role's look from the theme.
#[derive(Debug, Clone, PartialEq)]
pub struct RoleLook {
    /// The face.
    pub font: String,
    /// The size, in the slide's units.
    pub size: f32,
    /// The weight.
    pub weight: i32,
    /// The colour, by its token.
    pub color: &'static str,
    /// Set in capitals.
    pub caps: bool,
    /// Room between letters, in ems.
    pub tracking: f32,
}

/// `roleLook(role, theme)`.
pub fn role_look(role: &str, theme: &Theme) -> RoleLook {
    let look = |font: &str, size: f32, weight: i32, color: &'static str, tracking: f32| RoleLook {
        font: font.to_string(),
        size,
        weight,
        color,
        caps: false,
        tracking,
    };
    let (heading, body) = (theme.heading_font.as_str(), theme.body_font.as_str());
    if heading == slide_fonts::INSTRUMENT && role == Element::ROLE_TITLE {
        return look(heading, 80.0, 500, "@text", -0.042);
    }
    if body == slide_fonts::INSTRUMENT && role != Element::ROLE_TITLE {
        return match role {
            Element::ROLE_SUBTITLE => look(body, 46.0, 400, "@muted", -0.023),
            Element::ROLE_CAPTION => look(body, 30.0, 400, "@muted", -0.012),
            _ => look(body, 40.0, 400, "@text", -0.018),
        };
    }
    match role {
        Element::ROLE_TITLE => {
            let weight = if heading == slide_fonts::BEBAS { 400 } else { 700 };
            let tracking = if theme.caps_titles { 0.02 } else { -0.01 };
            RoleLook { caps: theme.caps_titles, ..look(heading, 84.0, weight, "@text", tracking) }
        }
        Element::ROLE_SUBTITLE => look(body, 44.0, 500, "@muted", 0.0),
        Element::ROLE_CAPTION => look(body, 28.0, 400, "@muted", 0.0),
        _ => look(body, 36.0, 400, "@text", 0.0),
    }
}

/// What words are made with.
#[derive(Clone, Copy)]
pub struct Setting<'a> {
    /// The faces.
    pub faces: &'a SlideFaces,
    /// The theme.
    pub theme: &'a Theme,
    /// How glyphs are rasterised.
    pub raster: Raster,
}

/// A weight a face has a cut of (`spanOf`).
fn weight(of: i32) -> Weight {
    match of {
        ..=449 => Weight::NORMAL,
        450..=599 => Weight::MEDIUM,
        _ => Weight::BOLD,
    }
}

/// `value`, `least` where it is less or no number at all, and never past what words are measured in. Skia keeps what it has laid
/// out under the numbers it was asked with, and one that is no number is never found again there: it then looks for ever.
fn held(value: f32, least: f32) -> f32 {
    value.max(least).min(MAX_MEASURE as f32)
}

/// The room between a run's letters, in ems.
fn tracking(run: &RunStyle, look: &RoleLook) -> f32 {
    let own = run.tracking.unwrap_or(look.tracking);
    if own.is_finite() { own.clamp(-8.0, 8.0) } else { 0.0 }
}

/// The least a line is, as Compose has it. A paragraph of styled runs lies over a line of the style under them, 14 units of the
/// system's own face (the studio's is `DejaVu Sans`), as tall as the paragraph's lines, in the middle of which (`centred`) or by
/// whose own rise and fall its words stand. Large words stand higher over their line than it does, so a line of them is taller
/// than it was asked to be, in every slide ever made. Inter stands in for that face, at the size and the height that have its
/// lines rise and fall as far as the other's: it is not on every computer, and a slide is to break where another's does.
fn strut(line: f32, centred: bool) -> StrutStyle {
    let (size, line) = if centred { (13.32, line + 0.3) } else { (14.0, line * 1.0185) };
    let line = held(line, 0.0);
    let mut strut = StrutStyle::new();
    strut.set_strut_enabled(true);
    strut.set_font_families(&[slide_fonts::INTER]);
    strut.set_font_size(size);
    strut.set_height(line / size);
    strut.set_height_override(true);
    strut.set_half_leading(centred);
    strut
}

impl Setting<'_> {
    /// `spanOf`: a run's style at `fit` times its size, its line `line` tall.
    fn span(&self, run: &RunStyle, look: &RoleLook, fit: f32, line: f32) -> TextStyle {
        let size = held(run.size.unwrap_or(look.size) * fit, 0.01);
        let line = held(line, 0.0);
        let mut style = TextStyle::new();
        style.set_color(shapes::or(run.color.as_deref(), look.color, self.theme));
        style.set_font_families(&[SlideFaces::of(run.font.as_deref().unwrap_or(&look.font))]);
        let slant = if run.italic { Slant::Italic } else { Slant::Upright };
        style.set_font_style(FontStyle::new(weight(run.weight.unwrap_or(look.weight)), Width::NORMAL, slant));
        style.set_font_size(size);
        style.set_letter_spacing(tracking(run, look) * size);
        style.set_height(line / size);
        style.set_height_override(true);
        style.set_half_leading(true);
        if let Some(behind) = run.highlight.as_deref().and_then(|colour| shapes::read(colour, self.theme)) {
            style.set_background_paint(&shapes::ink(behind));
        }
        let mut lines = TextDecoration::NO_DECORATION;
        lines.set(TextDecoration::UNDERLINE, run.underline);
        lines.set(TextDecoration::LINE_THROUGH, run.strike);
        style.set_decoration_type(lines);
        style.set_decoration_color(style.color());
        style.set_font_edging(self.raster.edging);
        style.set_font_hinting(self.raster.hinting);
        style.set_subpixel(self.raster.subpixel);
        style
    }

    /// `styledText`, laid out `width` wide: a paragraph each, at `fit` times its size, and as much of the words as `reveal`
    /// shows, for one being typed out.
    pub fn text(&self, paras: &[Para], role: &str, fit: f32, reveal: f32, width: f32) -> Laid {
        let look = role_look(role, self.theme);
        let total: usize = paras.iter().map(|p| kotlin::length(&p.text()) + 1).sum();
        let mut budget = if reveal >= 1.0 { i64::MAX } else { (total as f32 * reveal) as i64 };
        let mut number = 0;
        let own = RunStyle::new();
        let laid = paras.iter().map(|p| {
            let first = p.runs.first().map_or(&own, |run| &run.style);
            let sizes = p.runs.iter().map(|run| run.style.size.unwrap_or(look.size));
            let biggest = sizes.reduce(f32::max).unwrap_or(look.size) * fit;
            let line = biggest * p.line_height.clamp(0.8, 3.0);
            let mut style = ParagraphStyle::new();
            let align = match p.align.as_str() {
                Para::ALIGN_CENTER => TextAlign::Center,
                Para::ALIGN_RIGHT => TextAlign::Right,
                _ => TextAlign::Left,
            };
            read_from_its_side(&mut style, &p.text(), align);
            style.set_text_style(&self.span(first, &look, fit, line));
            style.set_strut_style(strut(line, true));
            let mut made = ParagraphBuilder::new(&style, self.faces.collection());
            let (mut said, mut empty, mut before) = (String::new(), true, 0);
            let mut add = |style: &RunStyle, words: &str| {
                said.push_str(words);
                made.push_style(&self.span(style, &look, fit, line));
                made.add_text(words);
                made.pop();
            };
            let text = p.text();
            if p.list == Para::LIST_NONE {
                number = 0;
            } else if !text.is_empty() {
                number += 1;
                add(first, &"    ".repeat(usize::try_from(p.indent.clamp(0, 4)).unwrap_or(0)));
                let mark = if p.list == Para::LIST_NUMBER { format!("{number}.  ") } else { "\u{2022}  ".into() };
                add(first, &mark);
                before = 4 * usize::try_from(p.indent.clamp(0, 4)).unwrap_or(0) + kotlin::length(&mark);
                empty = false;
            }
            for run in &p.runs {
                if budget <= 0 {
                    break;
                }
                let words = if run.style.caps || look.caps { kotlin::uppercase(&run.text) } else { run.text.clone() };
                let words = first_units(&words, budget);
                budget -= i64::try_from(kotlin::length(&words)).unwrap_or(i64::MAX);
                empty &= words.is_empty();
                add(&run.style, &words);
            }
            // A line with no words is still a line.
            if empty {
                add(first, "\u{200b}");
            }
            budget = budget.saturating_sub(1);
            let mut paragraph = made.build();
            paragraph.layout(width);
            // This Skia puts half of a letter's tracking before it, and Compose's all of it after (`Words::nudge`), which a line
            // set against its box's right or in its middle does not show.
            let size = held(first.size.unwrap_or(look.size) * fit, 0.01);
            let right = if p.align == Para::ALIGN_LEFT { tracking(first, &look) * size / -2.0 } else { 0.0 };
            Set { before, own: kotlin::length(&text), ..Set::new(paragraph, said, right) }
        });
        Laid(laid.collect())
    }
}

/// One label as a drawing measures it (`TextMeasurer.measure`): one style, in the room it is given.
#[derive(Debug, Clone, Copy)]
pub struct Label<'a> {
    /// What it says.
    pub words: &'a str,
    /// The face, by its id.
    pub face: &'a str,
    /// The size.
    pub size: f32,
    /// Set bold.
    pub bold: bool,
    /// The colour.
    pub colour: Color,
    /// A line's height, the face's own where there is none.
    pub line: Option<f32>,
    /// Set in the middle.
    pub middle: bool,
    /// The most lines there may be.
    pub lines: Option<usize>,
    /// Cut short with an ellipsis.
    pub cut: bool,
}

impl<'a> Label<'a> {
    /// `words` in `face` at `size`, on as many lines as they take.
    pub fn new(words: &'a str, face: &'a str, size: f32, colour: Color) -> Self {
        Label { words, face, size, bold: false, colour, line: None, middle: false, lines: None, cut: false }
    }
}

/// How wide a label is laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Room {
    /// As wide as it asks.
    Free,
    /// As wide as it asks, up to so much.
    UpTo(f32),
    /// Exactly so much.
    Fixed(f32),
}

/// A label measured.
pub struct Measured {
    laid: Paragraph,
    /// Its width, a whole number.
    pub w: f32,
    /// Its height, a whole number.
    pub h: f32,
}

impl Measured {
    /// Drawn with its corner at `x`, `y`.
    pub fn paint(&self, canvas: &Canvas, x: f32, y: f32) {
        self.laid.paint(canvas, (x, y));
    }
}

impl Setting<'_> {
    /// `label` measured in `room`.
    pub fn label(&self, label: &Label<'_>, room: Room) -> Measured {
        self.over(label, room, None)
    }

    /// `label` measured in `room`, over the line of the style `under` it, where it is one of several paragraphs.
    fn over(&self, label: &Label<'_>, room: Room, under: Option<&StrutStyle>) -> Measured {
        let mut run = RunStyle { size: Some(label.size), ..RunStyle::new() };
        run.weight = Some(if label.bold { 700 } else { 400 });
        let look = RoleLook {
            font: label.face.to_string(),
            size: label.size,
            weight: 400,
            color: "@text",
            caps: false,
            tracking: 0.0,
        };
        let mut style = self.span(&run, &look, 1.0, label.line.unwrap_or(label.size));
        style.set_color(label.colour);
        if let Some(line) = label.line {
            // Compose's Skia stretches a font whose height it rounds, where that makes it less.
            let (rise, fall) = self.faces.reach(&style);
            let tall = rise + fall;
            let tall = (tall / tall.round().max(1.0)).max(1.0);
            style.set_height(held(line, 0.0) * tall / style.font_size());
        }
        style.set_height_override(label.line.is_some());
        style.set_half_leading(false);
        let mut all = ParagraphStyle::new();
        all.set_text_height_behavior(TextHeightBehavior::DisableAll);
        read_from_its_side(&mut all, label.words, if label.middle { TextAlign::Center } else { TextAlign::Left });
        all.set_text_style(&style);
        if let Some(under) = under {
            all.set_strut_style(under.clone());
        }
        if label.lines.is_some() {
            all.set_max_lines(label.lines);
        }
        if label.cut {
            all.set_ellipsis("\u{2026}");
        }
        let mut made = ParagraphBuilder::new(&all, self.faces.collection());
        made.push_style(&style);
        made.add_text(label.words);
        let mut laid = made.build();
        let w = match room {
            Room::Fixed(w) => held(w, 1.0),
            Room::Free | Room::UpTo(_) => {
                laid.layout(f32::INFINITY);
                let within = if let Room::UpTo(w) = room { held(w, 1.0) } else { f32::INFINITY };
                asked(&laid).min(within)
            }
        };
        laid.layout(w);
        let h = laid.height().ceil();
        Measured { laid, w, h }
    }
}

impl Setting<'_> {
    /// `drawNote`'s words, laid out `width` wide at `fit` times their size: a title and what is said of it.
    pub fn note(&self, title: &str, text: &str, fit: f32, width: f32) -> Laid {
        let heading = role_look(Element::ROLE_TITLE, self.theme);
        let ink = shapes::or(Some("@text"), "#000000", self.theme);
        let mut laid = Vec::new();
        let mut add = |words: &str, face: &str, bold: bool, size: f32, line: f32, colour: Color| {
            let label = Label { bold, line: Some(line), ..Label::new(words, face, size, colour) };
            let mut style = TextStyle::new();
            style.set_font_families(&[SlideFaces::of(face)]).set_font_size(size);
            style.set_font_style(FontStyle::new(weight(if bold { 700 } else { 400 }), Width::NORMAL, Slant::Upright));
            let laid_out = self.over(&label, Room::Fixed(width), Some(&strut(line, false))).laid;
            laid.push(Set::trimmed(laid_out, self.faces.reach(&style), line));
        };
        let titled = !kotlin::is_blank(title);
        if titled {
            let words = if heading.caps { kotlin::uppercase(title) } else { title.to_string() };
            let size = 54.0 * fit;
            add(&words, &heading.font, heading.weight >= 700, size, size * 1.1, ink);
        }
        if !kotlin::is_blank(text) {
            let words = format!("{}{text}", if titled { "\n" } else { "" });
            let size = 32.0 * fit;
            add(&words, &self.theme.body_font, false, size, size * 1.35, shapes::faded(ink, 0.86));
        }
        Laid(laid)
    }
}

/// The first `n` UTF-16 units of `text`; a character of two is never halved.
fn first_units(text: &str, n: i64) -> String {
    let mut left = n;
    text.chars()
        .take_while(|c| {
            left -= i64::try_from(c.len_utf16()).unwrap_or(2);
            left >= 0
        })
        .collect()
}

/// A paragraph of styled runs laid out, and where in its box it is painted.
struct Set {
    paragraph: Paragraph,
    /// What it says.
    words: String,
    /// How far right and down of its box's corner.
    at: (f32, f32),
    h: f32,
    /// How many units of a list's mark stand before its own words, and how many are its own.
    before: usize,
    own: usize,
}

/// The style under a paragraph's words at rest: how far its letters rise over their line and fall under it.
const REST: (f32, f32) = (13.0, 3.3);

impl Set {
    /// The boxes of some of its units, as tall as their lines.
    fn boxes(&self, units: std::ops::Range<usize>) -> Vec<Rect> {
        let boxes = self.paragraph.get_rects_for_range(units, RectHeightStyle::Max, RectWidthStyle::Tight);
        boxes.into_iter().map(|one| one.rect).collect()
    }

    /// `right` is how far right of its box it is painted. A paragraph's first line is never less than the line under it is at
    /// rest, which is seen of words smaller than any slide should have.
    fn new(paragraph: Paragraph, words: String, right: f32) -> Self {
        let line = paragraph.get_line_metrics().first().map_or(0.0, |line| line.height as f32);
        let more = ((REST.0 + REST.1).round() - line).max(0.0);
        let down = if more > 0.0 { (REST.0 - paragraph.alphabetic_baseline().round()).max(0.0) } else { 0.0 };
        let h = paragraph.height() + more;
        Set { paragraph, words, at: (right, down), h, before: 0, own: 0 }
    }

    /// One whose first line begins where its letters do and whose last ends there (`LineHeightStyle.Trim.Both`), in a font that
    /// `reach`es so far over and under its line, each line stretched to be `line` tall. This Skia leaves the first and the last
    /// the room the line under them asks for, and Compose's takes that away too.
    fn trimmed(paragraph: Paragraph, reach: (f32, f32), line: f32) -> Self {
        let (rise, fall) = (reach.0.max(REST.0), reach.1.max(REST.1));
        // A line stretched, of its own font or of the one under it, whichever goes further each way.
        let stretch = |(rise, fall): (f32, f32)| {
            let tall = rise + fall;
            let by = line / tall.min(tall.round()).max(1.0);
            (rise * by, fall * by)
        };
        let (own, under) = (stretch(reach), stretch(REST));
        let (over, below) = (own.0.max(under.0), own.1.max(under.1));
        let lines = paragraph.line_number();
        let h = match lines {
            0 => 0.0,
            1 => (rise + fall).round(),
            _ => (rise + below).round() + (lines - 2) as f32 * (over + below).round() + (over + fall).round(),
        };
        let down = rise.round() - paragraph.alphabetic_baseline().round();
        Set { paragraph, words: String::new(), at: (0.0, down), h, before: 0, own: 0 }
    }
}

/// Paragraphs laid out, one under the other.
pub struct Laid(Vec<Set>);

impl Laid {
    /// How tall they stand together, in whole units as Compose has it.
    pub fn height(&self) -> f32 {
        self.0.iter().map(|set| set.h).sum::<f32>().ceil()
    }

    /// Its lines as they break, without the room at their ends.
    pub fn lines(&self) -> Vec<String> {
        let of = |set: &Set| {
            let words: Vec<u16> = set.words.encode_utf16().collect();
            let lines = set.paragraph.get_line_metrics();
            let cut = |line: &LineMetrics<'_>| {
                let end = line.end_excluding_whitespaces.min(words.len());
                String::from_utf16_lossy(&words[line.start_index.min(end)..end])
            };
            lines.iter().map(cut).collect::<Vec<_>>()
        };
        self.0.iter().flat_map(of).collect()
    }

    /// Each paragraph with how far down it stands, and the place its words have among all of them, a unit between two.
    fn each(&self) -> impl Iterator<Item = (&Set, f32, usize)> {
        let (mut top, mut from) = (0.0, 0);
        self.0.iter().map(move |set| {
            let one = (set, top, from);
            (top, from) = (top + set.h, from + set.own + 1);
            one
        })
    }

    /// Where the caret stands before the unit `at` of the words, their paragraphs joined by line ends.
    pub fn caret(&self, at: usize) -> Rect {
        let Some((set, top, from)) = self.each().filter(|(.., from)| *from <= at).last() else {
            return Rect::default();
        };
        let unit = (at - from).min(set.own);
        let at = set.before + unit;
        let (before, after) = set.words.split_at(byte_of_unit(&set.words, at));
        let at = before.encode_utf16().count();
        let next = letter_after(&set.paragraph, after, at).filter(|_| unit < set.own || set.own == 0);
        let last = (unit > 0 || next.is_none()).then(|| letter_before(&set.paragraph, before, at).0).flatten();
        // At the far side of the letter before it, as a field has it, or the near side of the one after it where a line begins.
        let (x, r) = match (last, next) {
            (Some((r, right)), Some((n, to))) if right != to || r.top.to_bits() == n.top.to_bits() => {
                (if right { r.left } else { r.right }, r)
            }
            (_, Some((r, right))) => (if right { r.right } else { r.left }, r),
            (Some((r, right)), None) => (if right { r.left } else { r.right }, r),
            (None, None) => (0.0, Rect::default()),
        };
        Rect::new(x, r.top, x, r.bottom).with_offset((set.at.0, top + set.at.1))
    }

    /// Whether the paragraph the unit `at` is in is read from the right.
    pub fn is_from_the_right(&self, at: usize) -> bool {
        self.each().filter(|(.., from)| *from <= at).last().is_some_and(|(set, ..)| from_the_right(&set.words))
    }

    /// The boxes behind the units `from` to `to` of the words, a line each.
    pub fn picked(&self, from: usize, to: usize) -> Vec<Rect> {
        let of = |(set, top, first): (&Set, f32, usize)| {
            let within = |unit: usize| set.before + unit.saturating_sub(first).min(set.own);
            let boxes = if to > first && from < first + set.own { set.boxes(within(from)..within(to)) } else { vec![] };
            boxes.into_iter().map(|r| r.with_offset((set.at.0, top + set.at.1))).collect::<Vec<_>>()
        };
        self.each().flat_map(of).collect()
    }

    /// The unit of the words nearest `x`, `y`.
    pub fn unit_at(&self, x: f32, y: f32) -> usize {
        let Some((set, top, from)) = self.each().filter(|(_, top, _)| *top <= y.max(0.0)).last() else { return 0 };
        let at = set.paragraph.get_glyph_position_at_coordinate((x - set.at.0, y - top - set.at.1)).position;
        from + usize::try_from(at).unwrap_or(0).saturating_sub(set.before).min(set.own)
    }

    /// Drawn from `x`, `y` down.
    pub fn paint(&self, canvas: &Canvas, x: f32, y: f32) {
        let mut top = y;
        for set in &self.0 {
            set.paragraph.paint(canvas, (x + set.at.0, top + set.at.1));
            top += set.h;
        }
    }
}

/// `fitOf`: the largest of a few steps down to a third at which `build` stands no taller than `h`, and what it made.
pub fn fitted(build: impl Fn(f32) -> Laid, h: f32, shrink: bool) -> (f32, Laid) {
    let full = build(1.0);
    if !shrink || full.height() <= h {
        return (1.0, full);
    }
    let (mut low, mut high) = (0.3_f32, 1.0_f32);
    let mut best = None;
    for _ in 0..7 {
        let middle = f32::midpoint(low, high);
        let laid = build(middle);
        if laid.height() <= h {
            best = Some((middle, laid));
            low = middle;
        } else {
            high = middle;
        }
    }
    best.unwrap_or_else(|| (0.3, build(0.3)))
}

/// The room inside a box for words, `padding` in from each side: a whole number of units, never past what is measured.
fn inside(side: f32, padding: f32, least: i32) -> f32 {
    // `as` holds a number past an `i32`, and none at all, to what one can be.
    ((side - padding * 2.0).round() as i32).clamp(least, MAX_MEASURE) as f32
}

/// `TextBlock`: an element's words in its box of `w` by `h`, with the fill behind them and the line round them.
pub fn block(canvas: &Canvas, set: Setting<'_>, e: &Element, (w, h): (f32, f32), reveal: f32) {
    let theme = set.theme;
    let whole = Rect::from_wh(w, h);
    if let Some(fill) = &e.fill {
        canvas.draw_rect(whole, &shapes::brush(fill, theme, w, h));
    }
    words(canvas, set, e, (w, h), e.padding, reveal);
    if let Some(edge) = &e.stroke {
        canvas.draw_rect(whole, &shapes::stroke(edge, shapes::or(Some(&edge.color), "@line", theme)));
    }
}

/// An element's words as they stand whole in their box, and how far down it they begin.
pub fn standing(set: Setting<'_>, e: &Element, (w, h): (f32, f32), padding: f32) -> (Laid, f32) {
    let (width, height) = (inside(w, padding, 1), inside(h, padding, 0));
    let build = |fit: f32| set.text(&e.paras, &e.role, fit, 1.0, width);
    let laid = fitted(build, height, e.fit == Element::FIT_SHRINK).1;
    let top = down(e, h, padding, laid.height());
    (laid, top)
}

/// How far down a box `h` tall words `tall` begin.
fn down(e: &Element, h: f32, padding: f32, tall: f32) -> f32 {
    let top = match e.v_align.as_str() {
        Element::V_MIDDLE => (h - tall) / 2.0,
        Element::V_BOTTOM => h - padding - tall,
        _ => padding,
    };
    top.max(0.0)
}

/// An element's words alone, `padding` in from its box's sides.
pub fn words(canvas: &Canvas, set: Setting<'_>, e: &Element, (w, h): (f32, f32), padding: f32, reveal: f32) {
    let (width, height) = (inside(w, padding, 1), inside(h, padding, 0));
    let build = |fit: f32| set.text(&e.paras, &e.role, fit, 1.0, width);
    let (fit, whole) = fitted(build, height, e.fit == Element::FIT_SHRINK);
    // Fitted whole, so that words being typed out never change their size.
    let laid = if reveal >= 1.0 { whole } else { set.text(&e.paras, &e.role, fit, reveal, width) };
    laid.paint(canvas, padding, down(e, h, padding, laid.height()));
}

#[cfg(test)]
mod tests {
    use neue_core::present::present_model::Run;
    use neue_core::present::themes;
    use skia_safe::surfaces;
    use skia_safe::textlayout::TextDirection;

    use super::*;

    fn with<R>(theme: &str, ask: impl FnOnce(Setting<'_>) -> R) -> R {
        let (faces, theme) = (SlideFaces::new().expect("the faces"), themes::of(theme));
        ask(Setting { faces: &faces, theme: &theme, raster: Raster::compose() })
    }

    fn para(text: &str, size: f32) -> Para {
        Para::of(text, RunStyle { size: Some(size), ..RunStyle::new() }, Para::ALIGN_LEFT)
    }

    #[test]
    fn each_role_has_its_theme_s_look() {
        let look = |id: &str, role: &str| role_look(role, &themes::of(id));
        let title = look(themes::NEUE, Element::ROLE_TITLE);
        assert_eq!((title.font.as_str(), title.size.to_bits(), title.weight), ("instrument", 80_f32.to_bits(), 500));
        let sizes = |id: &str| {
            [Element::ROLE_TITLE, Element::ROLE_SUBTITLE, Element::ROLE_BODY, Element::ROLE_CAPTION, Element::ROLE_NONE]
                .map(|role| look(id, role).size as i32)
        };
        assert_eq!(sizes(themes::NEUE), [80, 46, 40, 30, 40]);
        assert_eq!(sizes(themes::PAPER), [84, 44, 36, 28, 36]);
        assert_eq!(look(themes::PAPER, Element::ROLE_CAPTION).color, "@muted");
        for theme in themes::all() {
            let title = role_look(Element::ROLE_TITLE, theme);
            assert_eq!(title.caps, theme.caps_titles, "{}", theme.id);
        }
    }

    #[test]
    fn lines_are_as_tall_as_kotlin_s() {
        // Kotlin's own, asked of its `styledText`: two words on two lines, the size, the line height and how tall they stand.
        let kotlin = [
            (10.0, 1.0, 27),
            (10.0, 2.0, 42),
            (14.0, 1.4, 40),
            (20.0, 1.0, 46),
            (25.0, 1.2, 68),
            (28.0, 1.4, 90),
            (30.0, 1.0, 72),
            (33.3, 1.2, 94),
            (36.0, 1.2, 104),
            (40.0, 1.2, 116),
            (44.0, 1.2, 128),
            (50.0, 1.4, 166),
            (60.0, 2.0, 274),
            (80.0, 1.0, 208),
            (90.0, 1.2, 272),
            (120.0, 2.0, 558),
        ];
        with(themes::PAPER, |set| {
            let tall = |p: Para, width: f32| set.text(&[p], "", 1.0, 1.0, width).height() as i32;
            let of = |size: f32, line_height: f32| Para { line_height, ..para("one two", size) };
            for (size, line, theirs) in kotlin {
                assert_eq!(tall(of(size, line), (size * 3.0).floor()), theirs, "{size} at {line}");
            }
            assert_eq!(tall(of(50.0, 0.1), 900.0), tall(of(50.0, 0.8), 900.0), "between 0.8 and 3");
            assert_eq!(tall(of(50.0, 9.0), 900.0), tall(of(50.0, 3.0), 900.0));
            let mut mixed = para("small ", 20.0);
            mixed.runs.extend(para("LARGE", 100.0).runs);
            assert!(tall(mixed, 900.0) >= tall(of(100.0, 1.2), 900.0));
            let none = Para { runs: vec![], ..of(1.0, 1.2) };
            assert_eq!(tall(none, 900.0), tall(of(36.0, 1.2), 900.0), "a line with no words is one of the role's");
        });
    }

    #[test]
    fn a_note_is_as_tall_as_kotlin_s() {
        // Kotlin's `drawNote`, asked of its words at four fits: a title over what is said, and what is said alone.
        // Windows measures a font that does not ask for its typographic heights by those it keeps for Windows, and so does Kotlin's
        // Skia there: Bebas is 1,300 thousandths tall by them, and 1,200 elsewhere.
        let arena = if cfg!(target_os = "windows") {
            [(261, 83), (236, 75), (164, 52), (83, 30)]
        } else {
            [(254, 83), (230, 75), (161, 52), (81, 30)]
        };
        let kotlin = [
            (themes::PAPER, [(314, 83), (282, 75), (198, 52), (98, 30)]),
            (themes::NEUE, [(315, 83), (283, 75), (198, 52), (99, 30)]),
            (themes::ARENA, arena),
        ];
        for (theme, heights) in kotlin {
            with(theme, |set| {
                for (fit, (both, alone)) in [1.0_f32, 0.9, 0.63, 0.3].into_iter().zip(heights) {
                    let tall =
                        |title: &str| set.note(title, "one two three four", fit, (200.0 * fit).floor()).height() as i32;
                    let ours = (tall("Title title title"), tall(" "));
                    let near = |a: i32, b: i32| (a - b).abs() <= 1;
                    assert!(
                        near(ours.0, both) && near(ours.1, alone),
                        "{theme} at {fit}: {ours:?}, not {both}, {alone}"
                    );
                }
            });
        }
    }

    #[test]
    fn words_shrink_to_their_box_by_the_same_steps() {
        with(themes::PAPER, |set| {
            let paras = [para(&"word ".repeat(40), 60.0)];
            let build = |fit: f32| set.text(&paras, "", fit, 1.0, 600.0);
            assert_eq!(fitted(build, 9_999.0, true).0.to_bits(), 1_f32.to_bits());
            assert_eq!(fitted(build, 10.0, false).0.to_bits(), 1_f32.to_bits());
            let (fit, laid) = fitted(build, 300.0, true);
            assert!((0.3..1.0).contains(&fit) && laid.height() <= 300.0);
            let step = 0.7 / 128.0;
            assert!(build(fit + step * 1.5).height() > 300.0, "the next step does not fit: {fit}");
            let (least, laid) = fitted(build, 10.0, true);
            assert_eq!(least.to_bits(), 0.3_f32.to_bits());
            assert!(laid.height() > 10.0, "a third and no smaller");
        });
    }

    #[test]
    fn a_box_of_any_size_is_measured_and_drawn() {
        with(themes::PAPER, |set| {
            let mut surface = surfaces::raster_n32_premul((64, 64)).expect("a surface");
            let mut e = Element { paras: vec![para("Words", 40.0)], ..Element::new("e", Element::TEXT) };
            for side in [f32::MAX, 539_075.0, 1.0, 0.0, -50.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                for padding in [0.0, 24.0, f32::MAX] {
                    e.padding = padding;
                    block(surface.canvas(), set, &e, (side, side), 1.0);
                    assert!((1.0..=32_000.0).contains(&inside(side, padding, 1)));
                }
            }
        });
    }

    #[test]
    fn words_typed_out_come_a_letter_at_a_time_and_keep_their_size() {
        with(themes::PAPER, |set| {
            let paras = [para("ab\u{1f0cf}", 40.0), Para { list: Para::LIST_NUMBER.into(), ..para("cd", 40.0) }];
            // Five units and two line ends: eight in all.
            let shown = |reveal: f32| {
                let laid = set.text(&paras, "", 1.0, reveal, 900.0);
                laid.0.iter().map(|set| set.paragraph.get_actual_text_range(0, true).end).collect::<Vec<_>>()
            };
            let zero = '\u{200b}'.len_utf8();
            assert_eq!(shown(0.0)[0], zero);
            assert_eq!((shown(0.13)[0], shown(0.26)[0], shown(0.38)[0], shown(0.5)[0]), (1, 2, 2, 6));
            assert_eq!((shown(0.5)[1], shown(0.76)[1], shown(1.0)[1]), (4, 5, 6), "its number stands from the first");
        });
    }

    /// The far side of the letter at `units`, however many signs it is of.
    fn far_side(one: &Set, units: std::ops::Range<usize>) -> f32 {
        let boxes = one.paragraph.get_rects_for_range(units, RectHeightStyle::Max, RectWidthStyle::Tight);
        let right = boxes[0].direct == TextDirection::RTL;
        let sides = boxes.iter().map(|b| if right { b.rect.left } else { b.rect.right });
        sides.reduce(if right { f32::min } else { f32::max }).expect("a side") + one.at.0
    }

    /// B578: a letter drawn as one of several signs has a box as a whole and none for a part.
    #[test]
    fn the_caret_stands_after_an_emoji_of_several_signs() {
        const LINES: [&[&str]; 6] = [
            &["a", "b", " ", "\u{1f469}\u{200d}\u{1f680}", "c"],
            &["\u{1f44d}\u{1f3fd}", "o", "k"],
            &["\u{1f1eb}\u{1f1f7}", "\u{1f1ef}\u{1f1f5}", "!"],
            &["a", "\u{2764}\u{fe0f}"],
            &["a", " ", "e\u{301}", "x", "e\u{301}"],
            &["\u{5e9}\u{5c1}\u{5b8}", "\u{5dc}", " ", "\u{1f469}\u{200d}\u{1f680}", " ", "o", "e\u{301}"],
        ];
        with(themes::PAPER, |set| {
            for (line, list) in LINES.into_iter().flat_map(|line| [(line, Para::LIST_NONE), (line, Para::LIST_BULLET)])
            {
                let laid = set.text(&[Para { list: list.into(), ..para(&line.concat(), 40.0) }], "", 1.0, 1.0, 900.0);
                let one = &laid.0[0];
                let (mut unit, mut was) = (0, laid.caret(0).left);
                for letter in line {
                    let from = unit;
                    unit += kotlin::length(letter) as usize;
                    let stands = laid.caret(unit).left;
                    let far = far_side(one, one.before + from..one.before + unit);
                    assert!((stands - far).abs() < 0.6, "{line:?} after {unit}: {stands}, and the letter's end {far}");
                    for within in from + 1..unit {
                        let at = laid.caret(within).left;
                        let between = at >= was.min(stands) - 0.6 && at <= was.max(stands) + 0.6;
                        assert!(between, "{line:?} at {within}: {at}, not between {was} and {stands}");
                    }
                    was = stands;
                }
            }
        });
    }

    /// B578: the caret in words read from the right, alone and among others.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_caret_stands_by_its_letter_whichever_side_that_is_read_from() {
        const HEBREW: &str = "\u{5e9}\u{5ea}\u{5d9} \u{5e7}\u{5dc}\u{5e4}";
        with(themes::PAPER, |set| {
            let laid = |text: &str| set.text(&[para("First", 40.0), para(text, 40.0)], "", 1.0, 1.0, 900.0);
            for text in [HEBREW.to_string(), format!("Two {HEBREW} b"), format!("{HEBREW} Two 40.")] {
                let (laid, long) = (laid(&text), kotlin::length(&text) as usize);
                let right = from_the_right(&text);
                assert_eq!((laid.is_from_the_right(3), laid.is_from_the_right(6)), (false, right));
                let start = laid.caret(6).left;
                assert!(if right { start > 899.0 } else { start < 1.0 }, "{text}: {start}");
                let one = &laid.0[1];
                for unit in 1..=long {
                    let far = far_side(one, unit - 1..unit);
                    let stands = laid.caret(6 + unit).left;
                    assert!((stands - far).abs() < 0.6, "{text} after {unit}: {stands}, and the letter's end {far}");
                }
            }
        });
    }

    #[test]
    fn a_list_counts_and_begins_again_after_other_words() {
        with(themes::PAPER, |set| {
            let of = |list: &str, text: &str| Para { list: list.into(), ..para(text, 40.0) };
            let (n, none) = (Para::LIST_NUMBER, Para::LIST_NONE);
            let paras = [of(n, "a"), of(n, ""), of(Para::LIST_BULLET, "b"), of(n, "c"), of(none, "d"), of(n, "e")];
            let laid = set.text(&paras, "", 1.0, 1.0, 900.0);
            let widths: Vec<i32> = laid.0.iter().map(|set| set.paragraph.longest_line() as i32).collect();
            let alone =
                |text: &str| set.text(&[of(none, text)], "", 1.0, 1.0, 900.0).0[0].paragraph.longest_line() as i32;
            let marked = ["1.  a", "", "\u{2022}  b", "3.  c", "d", "1.  e"];
            for (width, said) in widths.iter().zip(marked) {
                assert!((width - alone(said)).abs() <= 1, "{said}");
            }
        });
    }

    #[test]
    fn a_run_s_own_colour_highlight_and_slant_are_drawn() {
        with(themes::PAPER, |set| {
            let pixels = |style: RunStyle| {
                let mut surface = surfaces::raster_n32_premul((400, 100)).expect("a surface");
                surface.canvas().clear(Color::WHITE);
                let run = Run { text: "IIII".into(), style: RunStyle { size: Some(60.0), ..style } };
                let e = Element {
                    paras: vec![Para { runs: vec![run], ..Para::new() }],
                    ..Element::new("e", Element::TEXT)
                };
                block(surface.canvas(), set, &e, (400.0, 100.0), 1.0);
                let image = surface.image_snapshot();
                let all = image.peek_pixels().expect("pixels");
                (0..100).flat_map(|y| (0..400).map(move |x| (x, y))).map(|at| all.get_color(at)).collect::<Vec<_>>()
            };
            let has = |pixels: &[Color], colour: Color| pixels.iter().filter(|c| **c == colour).count();
            let red = pixels(RunStyle { color: Some("#FF0000".into()), ..RunStyle::new() });
            assert!(has(&red, Color::RED) > 100 && has(&red, Color::BLUE) == 0);
            let blue = || Some("#0000FF".to_string());
            let marked = pixels(RunStyle { highlight: blue(), ..RunStyle::new() });
            assert!(has(&marked, Color::BLUE) > 1_000);
            let plain = pixels(RunStyle::new());
            for style in [
                RunStyle { italic: true, ..RunStyle::new() },
                RunStyle { underline: true, ..RunStyle::new() },
                RunStyle { strike: true, ..RunStyle::new() },
                RunStyle { weight: Some(700), ..RunStyle::new() },
                RunStyle { tracking: Some(0.2), ..RunStyle::new() },
                RunStyle { font: Some("oswald".into()), ..RunStyle::new() },
            ] {
                assert_ne!(pixels(style.clone()), plain, "{style:?}");
            }
        });
    }
}
