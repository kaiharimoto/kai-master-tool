//! The decklist pictures of Test scores (`EvalPictures.kt`), drawn: each list laid out in its look and painted off any window.
//! Ink on paper, or paper on ink for the dark look, whatever the app's own look is, so a set reads the same everywhere. A
//! picture is drawn for the question it is asked with and never kept: the set is its rows, not files.

use neue_core::ai::eval::decklist_pictures::{DecklistPicture, Look};
use neue_core::kotlin::random::Random;
use neue_kit::text::Raster;
use skia_safe::font_style::{FontStyle, Slant, Weight, Width};
use skia_safe::textlayout::{
    FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, TextHeightBehavior, TextStyle,
};
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, EncodedImageFormat, FontMgr, Image, ImageInfo, Paint, Point, Rect, surfaces,
};

const INK: Color = Color::BLACK;
const PAPER: Color = Color::WHITE;

/// The families Compose asks this system for by a kind's name (`GenericFontFamiliesMapping`).
#[derive(Debug, Clone, Copy)]
enum Family {
    Sans,
    Serif,
    Mono,
}

impl Family {
    fn names(self) -> &'static [&'static str] {
        if cfg!(target_os = "windows") {
            match self {
                Family::Sans => &["Segoe UI", "Arial"],
                Family::Serif => &["Times New Roman"],
                Family::Mono => &["Consolas"],
            }
        } else if cfg!(any(target_os = "macos", target_os = "ios")) {
            match self {
                Family::Sans => &["Helvetica Neue", "Helvetica"],
                Family::Serif => &["Times"],
                Family::Mono => &["Courier"],
            }
        } else if cfg!(target_os = "android") {
            match self {
                Family::Sans => &["sans-serif"],
                Family::Serif => &["serif"],
                Family::Mono => &["monospace"],
            }
        } else {
            match self {
                Family::Sans => &["Noto Sans", "DejaVu Sans", "Arial"],
                Family::Serif => &["Noto Serif", "DejaVu Serif", "Times New Roman"],
                Family::Mono => &["Noto Sans Mono", "DejaVu Sans Mono", "Consolas"],
            }
        }
    }
}

/// How a line is set.
#[derive(Clone, Copy)]
struct Set {
    family: Family,
    size: f32,
    bold: bool,
    colour: Color,
}

impl Set {
    const fn new(family: Family, size: f32) -> Self {
        Set { family, size, bold: false, colour: INK }
    }

    const fn bold(self) -> Self {
        Set { bold: true, ..self }
    }

    const fn in_colour(self, colour: Color) -> Self {
        Set { colour, ..self }
    }
}

/// A line laid out, and its box in whole pixels.
struct Line {
    said: Paragraph,
    width: f32,
    height: f32,
}

struct Measurer(FontCollection);

impl Measurer {
    fn new() -> Self {
        let mut fonts = FontCollection::new();
        fonts.set_default_font_manager(FontMgr::new(), None);
        Measurer(fonts)
    }

    /// `text` as wide as it asks, or no wider than `wrap`.
    fn line(&self, text: &str, set: Set, wrap: Option<f32>) -> Line {
        let raster = Raster::compose();
        let mut style = TextStyle::new();
        style.set_font_families(set.family.names());
        style.set_font_size(set.size);
        style.set_color(set.colour);
        let weight = if set.bold { Weight::BOLD } else { Weight::NORMAL };
        style.set_font_style(FontStyle::new(weight, Width::NORMAL, Slant::Upright));
        style.set_font_edging(raster.edging);
        style.set_font_hinting(raster.hinting);
        style.set_subpixel(raster.subpixel);
        let mut whole = ParagraphStyle::new();
        whole.set_text_style(&style);
        whole.set_text_height_behavior(TextHeightBehavior::All);
        let mut builder = ParagraphBuilder::new(&whole, self.0.clone());
        builder.add_text(text);
        let mut said = builder.build();
        said.layout(f32::INFINITY);
        let asked = neue_kit::text::asked(&said);
        let width = wrap.map_or(asked, |most| asked.min(most));
        said.layout(width);
        let height = said.height().ceil();
        Line { said, width, height }
    }
}

/// A picture laid out: what is under the words, then the words.
struct Plan {
    size: (f32, f32),
    paper: Color,
    bands: Vec<Rect>,
    /// Each rule's ends, its colour and its width.
    rules: Vec<(Point, Point, Color, f32)>,
    words: Vec<(Line, Point)>,
}

impl Plan {
    fn new(paper: Color) -> Self {
        Plan { size: (0.0, 0.0), paper, bands: Vec::new(), rules: Vec::new(), words: Vec::new() }
    }

    /// `line` put at `x`, `y`; how tall it is.
    fn put(&mut self, line: Line, x: f32, y: f32) -> f32 {
        let height = line.height;
        self.words.push((line, Point::new(x, y)));
        height
    }

    /// How far right the words go.
    fn right(&self) -> f32 {
        self.words.iter().map(|(line, at)| at.x + line.width).fold(0.0, f32::max)
    }

    fn sized(mut self, width: f32, height: f32) -> Self {
        self.size = (width.ceil(), height.ceil());
        self
    }

    /// The bands, the rules and the words, in that order.
    fn lay(&self, canvas: &Canvas) {
        for band in &self.bands {
            canvas.draw_rect(band, &paint(INK));
        }
        for (from, to, colour, width) in &self.rules {
            let mut paint = paint(*colour);
            paint.set_stroke_width(*width);
            canvas.draw_line(*from, *to, &paint);
        }
        for (line, at) in &self.words {
            line.said.paint(canvas, *at);
        }
    }

    fn image(&self) -> Result<Image, String> {
        painted(self.size, |canvas| {
            canvas.clear(self.paper);
            self.lay(canvas);
        })
    }
}

fn paint(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(colour).set_anti_alias(true);
    paint
}

/// `colour` with `alpha` of it, as Compose rounds a colour's part.
fn faint(colour: Color, alpha: f32) -> Color {
    colour.with_a((alpha * 255.0 + 0.5) as u8)
}

fn painted((width, height): (f32, f32), draw: impl FnOnce(&Canvas)) -> Result<Image, String> {
    let info = ImageInfo::new((width as i32, height as i32), ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).ok_or("there is no room to draw the picture")?;
    draw(surface.canvas());
    Ok(surface.image_snapshot())
}

type Section = (&'static str, &'static [(i32, &'static str)]);

fn total((_, rows): &Section) -> i32 {
    rows.iter().map(|(n, _)| n).sum()
}

/// Typed into a notes app: a title, a heading a section with its count, then "3 Name". `k` scales it all.
fn notes(p: &DecklistPicture, m: &Measurer, k: f32) -> Plan {
    let pad = 48.0 * k;
    let row = Set::new(Family::Sans, 28.0 * k);
    let mut plan = Plan::new(PAPER);
    let mut y = pad;
    y += plan.put(m.line(p.title, Set::new(Family::Sans, 36.0 * k).bold(), None), pad, y) + 22.0 * k;
    for section in p.sections {
        let head = format!("{} ({})", section.0, total(section));
        y += plan.put(m.line(&head, row.bold(), None), pad, y) + 8.0 * k;
        for (n, name) in section.1 {
            y += plan.put(m.line(&format!("{n} {name}"), row, None), pad, y) + 6.0 * k;
        }
        y += 22.0 * k;
    }
    let width = (600.0 * k).max(plan.right() + pad);
    plan.sized(width, y + pad)
}

/// A forum post: the name, then "x3", in a serif, its sections ended by a colon.
fn name_first(p: &DecklistPicture, m: &Measurer) -> Plan {
    let pad = 56.0;
    let row = Set::new(Family::Serif, 28.0);
    let mut plan = Plan::new(PAPER);
    let mut y = pad;
    let title = format!("My {} list", p.title);
    y += plan.put(m.line(&title, Set::new(Family::Serif, 34.0).bold(), None), pad, y) + 26.0;
    for section in p.sections {
        y += plan.put(m.line(&format!("{}:", section.0), row.bold(), None), pad, y) + 6.0;
        for (n, name) in section.1 {
            y += plan.put(m.line(&format!("{name} x{n}"), row, None), pad + 24.0, y) + 4.0;
        }
        y += 26.0;
    }
    let width = 640_f32.max(plan.right() + pad);
    plan.sized(width, y + pad)
}

/// The Main Deck on the left and the rest on the right, "3x Name", every letter as wide as another.
fn columns(p: &DecklistPicture, m: &Measurer) -> Plan {
    let (pad, gap) = (44.0, 64.0);
    let row = Set::new(Family::Mono, 22.0);
    let mut plan = Plan::new(PAPER);
    let title = neue_core::kotlin::uppercase(p.title);
    let top = pad + plan.put(m.line(&title, Set::new(Family::Mono, 26.0).bold(), None), pad, pad) + 28.0;
    let mut column = |sections: &[Section], x: f32| {
        let (mut y, mut right) = (top, x);
        for section in sections {
            let head = format!("{} \u{2014} {}", neue_core::kotlin::uppercase(section.0), total(section));
            let head = m.line(&head, row.bold(), None);
            right = right.max(x + head.width);
            y += plan.put(head, x, y) + 10.0;
            for (n, name) in section.1 {
                let row = m.line(&format!("{n}x {name}"), row, None);
                right = right.max(x + row.width);
                y += plan.put(row, x, y) + 4.0;
            }
            y += 24.0;
        }
        (right, y)
    };
    let (main, rest) = p.sections.split_at(p.sections.len().min(1));
    let (left_end, left_bottom) = column(main, pad);
    let (right_end, right_bottom) = column(rest, left_end + gap);
    let (between, bottom) = (left_end + gap / 2.0, left_bottom.max(right_bottom));
    plan.rules.push((Point::new(between, top), Point::new(between, bottom - 24.0), faint(INK, 0.3), 1.5));
    plan.sized(right_end.max(left_end) + pad, bottom + pad)
}

/// A phone in dark mode: narrow, light words on black, a long name on a second line.
fn dark(p: &DecklistPicture, m: &Measurer) -> Plan {
    let (width, pad) = (720.0, 40.0);
    let wrap = Some(width - 2.0 * pad);
    let sans = |size| Set::new(Family::Sans, size);
    let mut plan = Plan::new(INK);
    let mut y = 56.0;
    y += plan.put(m.line(p.title, sans(44.0).bold().in_colour(PAPER), wrap), pad, y) + 30.0;
    for section in p.sections {
        let head = format!("{}  {}", neue_core::kotlin::uppercase(section.0), total(section));
        y += plan.put(m.line(&head, sans(24.0).bold().in_colour(faint(PAPER, 0.6)), wrap), pad, y) + 12.0;
        for (n, name) in section.1 {
            let row = m.line(&format!("{n}  {name}"), sans(34.0).in_colour(faint(PAPER, 0.92)), wrap);
            y += plan.put(row, pad, y) + 10.0;
        }
        y += 30.0;
    }
    plan.sized(width, y + pad)
}

/// A form: a column of counts and one of names, ruled, each section a black band with its name.
fn sheet(p: &DecklistPicture, m: &Measurer) -> Plan {
    let (pad, qty, row_height) = (40.0, 84.0, 46.0);
    let set = Set::new(Family::Sans, 24.0);
    let small = Set::new(Family::Sans, 18.0).bold();
    let names = p.sections.iter().flat_map(|(_, rows)| *rows).map(|(_, name)| m.line(name, set, None).width + 40.0);
    let (left, right) = (pad, pad + qty + names.fold(560.0, f32::max));
    let mut plan = Plan::new(PAPER);
    let title = format!("Decklist \u{b7} {}", p.title);
    let mut y = pad + plan.put(m.line(&title, Set::new(Family::Sans, 32.0).bold(), None), pad, pad) + 24.0;
    let count = |line: &Line| left + (qty - line.width) / 2.0;
    let middle = |line: &Line| (row_height - line.height) / 2.0;
    let head = m.line("Qty", small, None);
    let at = count(&head);
    let tall = plan.put(head, at, y);
    plan.put(m.line("Card name", small, None), left + qty + 16.0, y);
    y += tall + 8.0;
    let top = y;
    let faint = faint(INK, 0.35);
    for section in p.sections {
        plan.bands.push(Rect::from_xywh(left, y, right - left, row_height));
        let head = m.line(&format!("{} ({})", section.0, total(section)), set.bold().in_colour(PAPER), None);
        let down = middle(&head);
        plan.put(head, left + 16.0, y + down);
        y += row_height;
        for (n, name) in section.1 {
            let (n, name) = (m.line(&n.to_string(), set, None), m.line(name, set, None));
            let (at, down) = (count(&n), middle(&n));
            plan.put(n, at, y + down);
            let down = middle(&name);
            plan.put(name, left + qty + 16.0, y + down);
            y += row_height;
            plan.rules.push((Point::new(left, y), Point::new(right, y), faint, 1.5));
        }
    }
    let mut rule = |from: (f32, f32), to: (f32, f32), colour, width| {
        plan.rules.push((Point::from(from), Point::from(to), colour, width));
    };
    rule((left, top), (right, top), INK, 2.0);
    rule((left, y), (right, y), INK, 2.0);
    rule((left, top), (left, y), INK, 2.0);
    rule((right, top), (right, y), INK, 2.0);
    rule((left + qty, top), (left + qty, y), faint, 1.5);
    plan.sized(right + pad, y + pad)
}

/// `String.hashCode`.
fn hash(text: &str) -> i32 {
    text.encode_utf16().fold(0_i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

/// The notes photographed: on a grey desk, turned a little, a band of glare across them and specks over everything, the same
/// ones every time for a list of the same name.
fn photo(p: &DecklistPicture, plan: &Plan) -> Result<Image, String> {
    let margin = 96.0;
    let (w, h) = (plan.size.0 + 2.0 * margin, plan.size.1 + 2.0 * margin);
    painted((w, h), |canvas| {
        canvas.clear(PAPER);
        canvas.draw_rect(Rect::from_wh(w, h), &paint(faint(INK, 0.45)));
        canvas.save();
        canvas.rotate(-3.5, Some(Point::new(w / 2.0, h / 2.0)));
        canvas.translate((margin, margin));
        let sheet = Rect::from_wh(plan.size.0, plan.size.1);
        canvas.draw_rect(sheet, &paint(PAPER));
        canvas.draw_rect(sheet, &paint(faint(INK, 0.05)));
        plan.lay(canvas);
        canvas.restore();
        canvas.draw_rect(Rect::from_xywh(0.0, h * 0.38, w, h * 0.09), &paint(faint(PAPER, 0.22)));
        let mut random = Random::new(i64::from(hash(p.title)));
        // `nextFloat`: 24 bits of a draw.
        let mut part = || random.next_int_until(1 << 24) as f32 / 16_777_216.0;
        for _ in 0..(w * h / 900.0) as i32 {
            let colour = faint(INK, 0.06 + part() * 0.18);
            let radius = 0.6 + part() * 1.4;
            let at = Point::new(part() * w, part() * h);
            canvas.draw_circle(at, radius, &paint(colour));
        }
    })
}

/// The list drawn in its look.
pub fn draw(p: &DecklistPicture) -> Result<Image, String> {
    let m = &Measurer::new();
    match p.look {
        Look::Photo => photo(p, &notes(p, m, 1.0)),
        Look::Notes => notes(p, m, 1.0).image(),
        Look::Small => notes(p, m, 0.6).image(),
        Look::NameFirst => name_first(p, m).image(),
        Look::Columns => columns(p, m).image(),
        Look::Dark => dark(p, m).image(),
        Look::Sheet => sheet(p, m).image(),
    }
}

/// The list as it is sent with its question: a PNG's bytes, and how wide and tall it is.
pub fn png(p: &DecklistPicture) -> Result<(Vec<u8>, (i32, i32)), String> {
    let image = draw(p)?;
    let png = image.encode(None, EncodedImageFormat::PNG, None);
    let png = png.ok_or_else(|| format!("the picture of {} could not be written", p.title))?;
    Ok((png.as_bytes().to_vec(), (image.width(), image.height())))
}
