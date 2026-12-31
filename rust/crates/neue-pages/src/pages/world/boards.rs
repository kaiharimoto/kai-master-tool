//! What Ai pins to a world's boards, drawn (`WorldPaint.kt`, `WorldPaintWords.kt`). **The World's one file allowed colour**, on
//! kai's word: a chart's series, a web's groups and a heatmap's shades are what a board shows, and not chrome. All else here is
//! ink and paper, square and flat. A payload is read back through the types it was checked with, and one that no longer reads
//! says why in words; nothing in one is ever more than words, numbers and marks.
//!
//! The boards that are words, cards, a field or a line of play are drawn as an answer of Ai's is ([`super::words`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::report::book::engine_layout::EngineLayout;
use neue_core::ai::report::reader_guide;
use neue_core::ai::text::chat_chart::{self, Chart, Type, Unread};
use neue_core::ai::text::micro_caps;
use neue_core::everywhere;
use neue_core::kotlin;
use neue_core::model::card::Card;
use neue_core::world::graph_layout;
use neue_core::world::world::{Board, BoardKind};
use neue_core::world::world_graph::{Node as Knot, WorldGraph};
use neue_core::world::world_show::{Heatmap, Scatter, WorldChart, WorldStat, WorldTable};
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, Painter, Rect, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::text::{Words, asked};
use neue_kit::tokens::{Look, TypeRole, tokens};
use skia_safe::textlayout::{Paragraph, TextAlign};
use skia_safe::{Canvas, Color, Image, Paint, PaintStyle, PathBuilder, Point as At};

use super::words;
use crate::ai::cards::Names;
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::parts::shares;
use crate::reader::drawing::{between, linear};
use crate::shell::App;
use crate::world::Worlds;

/// The series and the groups, in order: middle tones that read on paper and on ink alike.
const PALETTE: [Color; 8] = [
    Color::new(0xFF2F_6FDB),
    Color::new(0xFFE0_7A2F),
    Color::new(0xFF1C_9C86),
    Color::new(0xFFC8_457E),
    Color::new(0xFF8E_9A1C),
    Color::new(0xFF7B_57D4),
    Color::new(0xFF3E_9BC7),
    Color::new(0xFFB8_562E),
];

/// A small card's width beside its name, dp.
const CHIP: f32 = 22.0;
/// `GraphLayout.force`'s own seed and how many times it goes round.
const SEED: i64 = 7;
const PASSES: i32 = 300;
/// The most labels a chart of one series says each bar's value over.
const VALUES_SAID: usize = 16;

fn series(i: usize) -> Color {
    PALETTE[i % PALETTE.len()]
}

/// `shade(t, ink)`: one hue, the further from the page the larger the number.
fn shade(t: f32, ink: bool) -> Color {
    let (from, to) = if ink {
        (Color::new(0xFF13_233D), Color::new(0xFF9C_C2FF))
    } else {
        (Color::new(0xFFEA_F1FC), Color::new(0xFF1A_4CA3))
    };
    between(from, to, t.clamp(0.0, 1.0))
}

/// `inkOn(fill)`: words that read on it.
fn ink_on(fill: Color) -> Color {
    let light = 0.2126 * linear(fill.r()) + 0.7152 * linear(fill.g()) + 0.0722 * linear(fill.b());
    if light > 0.42 { Color::BLACK } else { Color::WHITE }
}

/// `axis(lo, hi)`: round steps from one to the other: 1, 2 or 5 times a power of ten, about five of them.
pub fn axis(lo: f64, hi: f64) -> Vec<f64> {
    let same = lo.total_cmp(&hi).is_eq();
    let (a, b) = if same { (lo - 1.0, hi + 1.0) } else { (lo, hi) };
    let raw = (b - a) / 5.0;
    let power = everywhere::pow(10.0, everywhere::log10(raw).floor());
    let step = [1.0, 2.0, 5.0, 10.0].into_iter().map(|by| by * power).find(|step| *step >= raw).unwrap_or(raw);
    let (first, last) = ((a / step).floor() * step, (b / step).ceil() * step);
    let n = (((last - first) / step) as i32).clamp(1, 20);
    (0..=n).map(|i| first + f64::from(i) * step).collect()
}

/// `NUMERIC`: whether a cell is a number: a sign, figures with points and commas, a per cent sign.
pub fn numeric(cell: &str) -> bool {
    let rest = cell.strip_prefix(['\u{2212}', '+', '-']).unwrap_or(cell);
    let figures = rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
    if figures.len() == rest.len() {
        return false;
    }
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}');
    let after = figures.trim_start_matches(space);
    after.is_empty() || after == "%"
}

/// The pictures of a world's boards, read once each and again when the file is another, and the cards its words have named.
#[derive(Default)]
pub struct Pictures {
    read: RefCell<HashMap<String, (u64, Option<Image>)>>,
    pub(super) names: Names,
}

impl Pictures {
    fn of(&self, worlds: &Worlds, path: &str) -> Option<Image> {
        let size = worlds.size_of(path).unwrap_or(0);
        let mut kept = self.read.borrow_mut();
        if let Some((read, image)) = kept.get(path)
            && *read == size
        {
            return image.clone();
        }
        let bytes = worlds.bytes(path);
        let image = bytes.and_then(|bytes| faces::pixels(&bytes));
        kept.insert(path.to_string(), (size, image.clone()));
        image
    }
}

/// The pool's card called `name`, by its name or its passcode (`cardNamed`).
pub(super) fn named<'a>(app: &'a App, name: &str) -> Option<&'a Card> {
    let cards = &app.builder.cards;
    let code = kotlin::trim(name).parse::<i32>().ok();
    if let Some(card) = code.and_then(|code| cards.by_id(neue_core::model::card::CardId(code))) {
        return Some(card);
    }
    cards.by_name(name).or_else(|| match card_words::resolve(name, cards) {
        Resolved::Found { card, .. } => Some(card),
        Resolved::Unknown { .. } => None,
    })
}

/// What a board is drawn with.
pub struct Paints<'a> {
    /// The kit.
    pub kit: &'a Kit,
    /// The app, for its cards and their pictures.
    pub app: &'a App,
    /// The worlds, for the open one's files.
    pub worlds: &'a Worlds,
    /// The pictures read so far.
    pub pictures: &'a Pictures,
}

/// Words laid out to be drawn on a canvas, and how large they are (`TextMeasurer.measure`).
struct Laid {
    paragraph: Paragraph,
    width: f32,
    height: f32,
    nudge: f32,
}

impl Laid {
    fn draw(&self, canvas: &Canvas, x: f32, y: f32) {
        if self.height < self.paragraph.height() {
            // Its first line alone, cut where that breaks.
            canvas.save();
            canvas.clip_rect(skia_safe::Rect::from_xywh(x, y, self.width, self.height), None, true);
            self.paragraph.paint(canvas, (x + self.nudge, y));
            canvas.restore();
        } else {
            self.paragraph.paint(canvas, (x + self.nudge, y));
        }
    }
}

/// What a canvas is drawn with once it is handed to the page: colours and words, and nothing of the app.
#[derive(Clone)]
struct Pen {
    words: Words,
    density: f32,
    paper: Color,
    quiet: Color,
    ink12: Color,
    ink06: Color,
}

impl Pen {
    /// A length, pixels.
    fn dp(&self, dp: f32) -> f32 {
        dp * self.density
    }

    /// `words` in the tier for a chart's marks, on `lines` lines at the most and no wider than `most` pixels. One line of them
    /// is the words that fit on it; the last of more ends in an ellipsis.
    fn lay(&self, words: &str, lines: usize, most: f32) -> Laid {
        self.lay_in(words, lines, most, self.words.colour)
    }

    fn lay_in(&self, words: &str, lines: usize, most: f32, colour: Color) -> Laid {
        let words =
            Words { text: words.to_string(), max_lines: (lines > 1).then_some(lines), colour, ..self.words.clone() };
        let mut paragraph = words.paragraph();
        paragraph.layout(f32::INFINITY);
        let width = asked(&paragraph).min(most.floor().max(1.0));
        paragraph.layout(width);
        let mut height = paragraph.height().ceil();
        if lines == 1 && paragraph.line_number() > 1 {
            height = (height / paragraph.line_number() as f32).round();
        }
        Laid { height, width, nudge: words.nudge(), paragraph }
    }

    fn say(&self, words: &str) -> Laid {
        self.lay(words, usize::MAX, f32::INFINITY)
    }
}

fn filled(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    paint
}

fn stroked(colour: Color, width: f32) -> Paint {
    let mut paint = filled(colour);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint
}

fn block(canvas: &Canvas, (x, y): (f32, f32), (w, h): (f32, f32), colour: Color) {
    canvas.draw_rect(skia_safe::Rect::from_xywh(x, y, w, h), &filled(colour));
}

fn rule(canvas: &Canvas, from: (f32, f32), to: (f32, f32), colour: Color, width: f32) {
    canvas.draw_line(from, to, &stroked(colour, width));
}

/// A canvas `size` pixels, drawn from its own corner by `draw`, which is told how large it is.
fn canvas(size: (i32, i32), draw: impl Fn(&Canvas, (f32, f32)) + 'static) -> Node {
    Node::space().outside(vec![
        Modifier::Width(size.0),
        Modifier::Height(size.1),
        Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
            canvas.save();
            canvas.translate((at.x as f32, at.y as f32));
            draw(canvas, (at.width as f32, at.height as f32));
            canvas.restore();
        }))),
    ])
}

/// The World's own type (`WorldType.kt`), each tier of it for a desk or a phone.
#[derive(Clone, Copy)]
enum Tier {
    Body,
    Label,
    /// The label voice, its two uses drawn alike: a kind or a column's head, and a chart's marks.
    Micro,
    Mono,
}

impl Tier {
    fn role(self, phone: bool) -> TypeRole {
        let types = &tokens().types;
        let sized = |role: &TypeRole, desk: f32, leading: f32| {
            let size = if phone { desk + 1.0 } else { desk };
            TypeRole { size, line_height: size * leading, ..role.clone() }
        };
        match self {
            Tier::Body => sized(&types.text, 13.0, 1.45),
            Tier::Label => sized(&types.text, 12.0, 1.35),
            Tier::Micro => types.label.clone(),
            Tier::Mono => sized(&types.label, 12.0, 1.35),
        }
    }
}

/// The words of what did not read, as Kotlin's exception has them where they are its own.
fn why(unread: &Unread) -> &str {
    match unread {
        Unread::Said(words) => words,
        Unread::Json => "It is no JSON of a board's.",
    }
}

/// A board of words as the chat writes one: cards, a field and a line of play in their own fences.
pub(super) fn written(kind: BoardKind, payload: &str) -> String {
    match kind {
        BoardKind::Cards => format!("```cards\n{payload}\n```"),
        BoardKind::Board => format!("```board\n{payload}\n```"),
        BoardKind::Line => format!("```line\n{payload}\n```"),
        _ => payload.to_string(),
    }
}

impl Paints<'_> {
    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    fn phone(&self) -> bool {
        self.app.builder.form.phone()
    }

    fn words(&self, words: &str, tier: Tier, lines: Option<usize>, align: TextAlign) -> Node {
        self.words_as(words, tier.role(self.phone()), lines, align)
    }

    fn words_as(&self, words: &str, role: TypeRole, lines: Option<usize>, align: TextAlign) -> Node {
        Node::text(Words { role, ..self.set(words, lines, align) })
    }

    fn set(&self, words: &str, lines: Option<usize>, align: TextAlign) -> Words {
        Words {
            fonts: self.kit.fonts.clone(),
            role: tokens().types.label.clone(),
            colour: self.kit.colors.ink,
            spans: Vec::new(),
            density: self.kit.sp(Role::Label),
            raster: self.kit.raster,
            text: words.to_string(),
            align,
            max_lines: lines,
            composing: None,
            caret: None,
            chosen: None,
            struck: false,
            first: 0,
            field: false,
            least: None,
        }
    }

    fn small(&self, words: &str) -> Node {
        self.words(words, Tier::Label, None, TextAlign::Left)
    }

    fn pen(&self) -> Pen {
        let c = &self.kit.colors;
        Pen {
            words: self.set("", None, TextAlign::Left),
            density: self.kit.density,
            paper: c.paper,
            quiet: c.quiet,
            ink12: c.ink12,
            ink06: c.ink06,
        }
    }

    fn padded(&self, size: (i32, i32), node: Node) -> Node {
        let pad = self.px(12.0);
        node.outside(vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Padding(pad, pad, pad, pad)])
    }

    /// `BoardBody`: a board's own part, `size` pixels.
    pub fn body(&self, board: &Board, size: (i32, i32)) -> Node {
        let text = &board.payload;
        let drawn = match board.draws() {
            None => {
                let words = "Made by a newer version of the app: update to see this board.";
                Ok(self.padded(size, Node::stack((Bias::START, Bias::START), vec![self.small(words)])))
            }
            Some(BoardKind::Chart) => WorldChart::parse(text).map(|chart| match chart {
                WorldChart::Bars(chart) => self.bars(&chart, size),
                WorldChart::Scatter(chart) => self.scatter(chart, size),
                WorldChart::Heatmap(map) => self.heat(map, size),
            }),
            Some(BoardKind::Graph) => WorldGraph::parse(text).map(|graph| self.graph(&graph, size)),
            Some(BoardKind::Flow) => WorldGraph::parse(text).map(|graph| self.flow(&graph, size)),
            Some(BoardKind::Table) => WorldTable::parse(text).map(|table| self.table(&board.id, &table, size)),
            Some(BoardKind::Stat) => WorldStat::parse(text).map(|stat| self.stat(&stat, size)),
            Some(BoardKind::Image) => Ok(self.image(text, size)),
            Some(kind @ (BoardKind::Markdown | BoardKind::Cards | BoardKind::Board | BoardKind::Line)) => {
                let width = size.0 - 2 * self.px(12.0);
                let said = words::markdown((self.kit, self.app, &self.pictures.names), &written(kind, text), width);
                Ok(self.padded(size, said).with(Modifier::Clip))
            }
        };
        drawn.unwrap_or_else(|unread| {
            let said = vec![
                self.words(&self.caps("Could not draw this board"), Tier::Micro, Some(1), TextAlign::Left),
                self.small(why(&unread)),
            ];
            self.padded(size, Node::column(self.px(4.0), Bias::START, said))
        })
    }

    /// `MicroCaps` with the names that keep their own spelling (`LocalKeepCase`).
    fn caps(&self, words: &str) -> String {
        let ai = &self.app.settings().ai;
        let own = if kotlin::is_blank(&ai.name) { "Ai" } else { &ai.name };
        let keep = if ai.enabled { vec![own.to_string(), "Ai".into(), "Chessy".into()] } else { Vec::new() };
        micro_caps::of(words, &keep)
    }

    fn stat(&self, stat: &WorldStat, size: (i32, i32)) -> Node {
        let title =
            |words: &str, lines| self.words_as(words, tokens().types.title.clone(), Some(lines), TextAlign::Left);
        let mut said = vec![title(&stat.value, 1)];
        if !kotlin::is_blank(&stat.label) {
            said.push(title(&stat.label, 2));
        }
        if !kotlin::is_blank(&stat.detail) {
            said.push(self.words(&stat.detail, Tier::Label, Some(4), TextAlign::Left));
        }
        let (across, down) = (self.px(20.0), self.px(16.0));
        Node::column_along(self.px(8.0), Along::At(Bias::CENTER), Bias::START, said).outside(vec![
            Modifier::Width(size.0),
            Modifier::Height(size.1),
            Modifier::Padding(across, down, across, down),
        ])
    }

    fn image(&self, path: &str, size: (i32, i32)) -> Node {
        let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
        let Some(picture) = self.pictures.of(self.worlds, path) else {
            let words = format!("No picture at {name}: the run that saved it may have failed.");
            return self.padded(size, Node::stack((Bias::START, Bias::START), vec![self.small(&words)]));
        };
        let pad = self.kit.px(8.0);
        let room = ((size.0 - 2 * pad).max(1), (size.1 - 2 * pad).max(1));
        canvas(room, move |canvas, (wide, tall)| {
            let (iw, ih) = (picture.width() as f32, picture.height() as f32);
            let k = (wide / iw).min(tall / ih);
            let (dw, dh) = ((iw * k).round(), (ih * k).round());
            let (x, y) = (((wide - dw) / 2.0).round(), ((tall - dh) / 2.0).round());
            let onto = skia_safe::Rect::from_xywh(x, y, dw, dh);
            let linear = skia_safe::SamplingOptions::from(skia_safe::FilterMode::Linear);
            canvas.draw_image_rect_with_sampling_options(&picture, None, onto, linear, &Paint::default());
        })
        .outside(vec![Modifier::Padding(pad, pad, pad, pad), Modifier::Describes(name.to_string())])
    }

    /// `Legend`: a square of each series' colour and its name.
    fn legend(&self, names: &[String]) -> Node {
        let square = self.px(10.0);
        let one = |(i, name): (usize, &String)| {
            let colour = series(i);
            let name = if kotlin::is_blank(name) { format!("Series {}", i + 1) } else { name.clone() };
            let mark = canvas((square, square), move |canvas, size| block(canvas, (0.0, 0.0), size, colour));
            let words = self.words(&name, Tier::Body, Some(1), TextAlign::Left);
            Node::row(self.px(6.0), Bias::CENTER, vec![mark, words])
        };
        Node::flow(self.px(16.0), Along::Start, self.px(4.0), names.iter().enumerate().map(one).collect())
    }

    /// A chart in a board's padding, with its key before it or after it and `gap` between them: `chart` is told what is left.
    fn with_legend(
        &self,
        size: (i32, i32),
        (pad, gap): (f32, f32),
        (key, first): (Option<Node>, bool),
        chart: impl FnOnce((i32, i32)) -> Node,
    ) -> Node {
        let pad = self.px(pad);
        let (width, mut height) = ((size.0 - 2 * pad).max(1), (size.1 - 2 * pad).max(1));
        if let Some(key) = &key {
            height -= measure(key, Constraints::up_to(width, INFINITY)).bounds.height + self.px(gap);
        }
        let mut parts = vec![chart((width, height.max(1)))];
        if let Some(key) = key {
            parts.insert(if first { 0 } else { parts.len() }, key);
        }
        Node::column(self.px(gap), Bias::START, parts).outside(vec![
            Modifier::Width(size.0),
            Modifier::Height(size.1),
            Modifier::Padding(pad, pad, pad, pad),
        ])
    }

    fn key_of(&self, names: &[String]) -> Option<Node> {
        let said = names.len() > 1 || names.first().is_some_and(|name| !kotlin::is_blank(name));
        said.then(|| self.legend(names))
    }

    // ---- Bars, lines and stacks ----

    fn bars(&self, chart: &Chart, size: (i32, i32)) -> Node {
        let key = self.key_of(&chart.series.iter().map(|s| s.name.clone()).collect::<Vec<_>>());
        self.with_legend(size, (12.0, 10.0), (key, true), |room| {
            if chart.labels.is_empty() || chart.series.is_empty() {
                return Node::space();
            }
            let drawn = if chart.kind == Type::Hbar { self.across(chart, room) } else { self.upright(chart, room) };
            drawn.is(Is::a(What::Picture).called(crate::ai::chart::said(chart)))
        })
    }

    fn upright(&self, chart: &Chart, (width, height): (i32, i32)) -> Node {
        let pen = self.pen();
        let axis = axis_width(&pen, chart);
        let mut parts = Vec::new();
        let mut tall = height;
        if chart.cards {
            let (chip, top) = (self.chip_size().1, self.px(4.0));
            tall = (height - chip - top).max(1);
            let start = self.px(axis / self.kit.density);
            let wide = shares(width - start, i32::try_from(chart.labels.len()).unwrap_or(1));
            let slots = chart.labels.iter().zip(wide).enumerate().map(|(i, (name, wide))| {
                Node::stack((Bias::CENTER, Bias::START), vec![self.chip(name, i)]).with(Modifier::Width(wide))
            });
            let row = Node::row(0, Bias::START, slots.collect());
            parts.push(row.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(start, top, 0, 0)]));
        }
        let chart = chart.clone();
        parts.insert(0, canvas((width, tall), move |canvas, size| upright(canvas, size, &pen, &chart)));
        Node::column(0, Bias::START, parts)
    }

    /// `HorizontalBars`: each row's name in a column of its own, its bars and their values beside it.
    fn across(&self, chart: &Chart, (width, height): (i32, i32)) -> Node {
        let role = Tier::Body.role(self.phone());
        let wide = |words: &String| {
            let words = Words { role: role.clone(), ..self.set(words, Some(1), TextAlign::Left) };
            let mut paragraph = words.paragraph();
            paragraph.layout(f32::INFINITY);
            asked(&paragraph)
        };
        let longest = chart.labels.iter().map(wide).fold(0.0, f32::max);
        let density = self.kit.density;
        let art = if chart.cards { CHIP + 8.0 } else { 0.0 };
        let share = width as f32 / density * 0.4;
        let column = self.px((longest / density + art + 12.0).min(share).max(share.min(120.0)));
        let tall = shares(height, i32::try_from(chart.labels.len()).unwrap_or(1));
        let names = chart.labels.iter().zip(tall).enumerate().map(|(i, (name, tall))| {
            let mut row = Vec::new();
            if chart.cards {
                row.extend([self.chip(name, i), Node::space().with(Modifier::Width(self.px(8.0)))]);
            }
            row.push(self.words_as(name, role.clone(), Some(2), TextAlign::Left));
            Node::row(0, Bias::CENTER, row).outside(vec![
                Modifier::Width(column),
                Modifier::Height(tall),
                Modifier::Padding(0, 0, self.px(12.0), 0),
            ])
        });
        let names = Node::column(0, Bias::START, names.collect());
        let (pen, chart) = (self.pen(), chart.clone());
        let bars = canvas((width - column, height), move |canvas, size| across(canvas, size, &pen, &chart));
        Node::row(0, Bias::START, vec![names, bars])
    }

    fn chip_size(&self) -> (i32, i32) {
        (self.px(CHIP), self.px(CHIP / CARD_RATIO))
    }

    fn card(&self, name: &str) -> Option<&Card> {
        named(self.app, name)
    }

    /// `CardChip`: a card's art, small; the room it would take for a name the pool does not know.
    fn chip(&self, name: &str, at: usize) -> Node {
        self.chip_of(name, at, CHIP)
    }

    /// The same, `width` dp wide.
    pub(super) fn chip_of(&self, name: &str, at: usize, width: f32) -> Node {
        let (width, height) = (self.px(width), self.px(width / CARD_RATIO));
        match self.card(name) {
            Some(card) => self.face(card, at, (width, height)),
            None => Node::space().with(Modifier::Width(width)),
        }
    }

    fn face(&self, card: &Card, at: usize, (width, height): (i32, i32)) -> Node {
        let slot = Slot::Pinned(at, card.id.0);
        let shown = Shown { corner: self.app.builder.listed(card), ..Shown::default() };
        let face = faces::face(self.kit, &self.app.faces, slot, card, width, height, shown);
        face.pressing(Press::new(format!("{}{}", super::CARD, card.id.0)).caption("Open"))
    }

    // ---- Points and shades ----

    fn scatter(&self, chart: Scatter, size: (i32, i32)) -> Node {
        let key = self.key_of(&chart.series.iter().map(|s| s.name.clone()).collect::<Vec<_>>());
        let pen = self.pen();
        self.with_legend(size, (12.0, 8.0), (key, false), |room| {
            canvas(room, move |canvas, size| scatter(canvas, size, &pen, &chart))
        })
    }

    fn heat(&self, map: Heatmap, size: (i32, i32)) -> Node {
        let ink = self.app.look().0 != Look::Light;
        let mono = |value: f64| self.words(&chat_chart::label(value, &map.unit), Tier::Mono, Some(1), TextAlign::Left);
        let step = (self.px(18.0), self.px(10.0));
        let steps = (0..5).map(|k| {
            let colour = shade(k as f32 / 4.0, ink);
            canvas(step, move |canvas, size| block(canvas, (0.0, 0.0), size, colour))
        });
        let scale = vec![mono(map.min()), Node::row(0, Bias::START, steps.collect()), mono(map.max())];
        let scale = Node::row(self.px(6.0), Bias::CENTER, scale);
        let pen = self.pen();
        self.with_legend(size, (12.0, 8.0), (Some(scale), false), |room| {
            canvas(room, move |canvas, size| heat(canvas, size, &pen, &map, ink))
        })
    }

    // ---- Webs ----

    fn graph(&self, graph: &WorldGraph, size: (i32, i32)) -> Node {
        let ids: Vec<String> = graph.nodes.iter().map(|n| n.id.clone()).collect();
        let edges: Vec<(String, String)> = graph.edges.iter().map(|e| (e.from.clone(), e.to.clone())).collect();
        let placed: HashMap<String, (f64, f64)> = graph_layout::force(&ids, &edges, SEED, PASSES).into_iter().collect();
        self.webbed(graph, size, |(w, h)| {
            let tile = (w.min(h) / (2.4 + (graph.nodes.len() as f32).sqrt() * 1.1)).clamp(22.0, 56.0);
            let pad = tile * 0.75;
            let at = |id: &str| {
                let (x, y) = placed.get(id).copied().unwrap_or((0.5, 0.5));
                (pad + (w - pad * 2.0) * x as f32, pad + (h - pad * 2.0) * y as f32)
            };
            (tile, ids.iter().map(|id| (id.clone(), at(id))).collect(), Vec::new())
        })
    }

    /// `FlowPaint`: each card on the row after the cards that lead to it, from the top.
    fn flow(&self, graph: &WorldGraph, size: (i32, i32)) -> Node {
        let edge = |e: &neue_core::world::world_graph::Edge| reader_guide::Edge {
            from: e.from.clone(),
            to: e.to.clone(),
            verb: e.label.clone(),
        };
        let edges: Vec<reader_guide::Edge> = graph.edges.iter().map(edge).collect();
        let EngineLayout { mut rows, hubs, .. } = EngineLayout::of(&edges);
        // What no edge reaches stands on a row of its own at the foot.
        let ids = graph.nodes.iter().map(|n| n.id.clone());
        let loose: Vec<String> = ids.filter(|id| !rows.iter().flatten().any(|there| there == id)).collect();
        if !loose.is_empty() {
            rows.push(loose);
        }
        self.webbed(graph, size, |(w, h)| {
            let widest = rows.iter().map(Vec::len).max().unwrap_or(1) as f32;
            let many = rows.len() as f32;
            let tile = (w / (widest * 1.6 + 0.4)).min(h / (many * 2.1 + 0.2) * CARD_RATIO).clamp(20.0, 56.0);
            let tall = h / many.max(1.0);
            let mut places = HashMap::new();
            for (r, row) in rows.iter().enumerate() {
                for (k, id) in row.iter().enumerate() {
                    places.insert(id.clone(), (w * ((k as f32 + 0.5) / row.len() as f32), tall * (r as f32 + 0.5)));
                }
            }
            (tile, places, hubs)
        })
    }

    /// `Web` and the key under it: `places` says how wide a card is and where each node's middle stands in the room there is,
    /// both in dp, and which are hubs.
    fn webbed(
        &self,
        graph: &WorldGraph,
        size: (i32, i32),
        places: impl FnOnce((f32, f32)) -> (f32, HashMap<String, (f32, f32)>, Vec<String>),
    ) -> Node {
        let mut groups: Vec<String> = Vec::new();
        for n in graph.nodes.iter().filter(|n| !kotlin::is_blank(&n.group)) {
            if !groups.contains(&n.group) {
                groups.push(n.group.clone());
            }
        }
        let key = (groups.len() > 1).then(|| self.legend(&groups));
        self.with_legend(size, (8.0, 6.0), (key, false), |room| {
            let density = self.kit.density;
            let within = (room.0 as f32 / density, room.1 as f32 / density);
            let (tile, places, hubs) = places(within);
            let place = |id: &str| places.get(id).copied().unwrap_or((within.0 / 2.0, 0.0));
            let cards: Vec<Option<&Card>> =
                graph.nodes.iter().map(|n| if n.card { self.card(&n.label) } else { None }).collect();
            let reach = |known: bool| if known { tile / CARD_RATIO / 2.0 + 3.0 } else { 13.0 };
            let ends: HashMap<String, End> = graph
                .nodes
                .iter()
                .zip(&cards)
                .map(|(n, card)| (n.id.clone(), (place(&n.id), reach(card.is_some()))))
                .collect();
            let (pen, edges) = (self.pen(), graph.edges.clone());
            let lines = canvas(room, move |canvas, _| {
                for e in &edges {
                    if let (Some(a), Some(b)) = (ends.get(&e.from), ends.get(&e.to)) {
                        edge(canvas, &pen, (*a, *b), (&e.label, e.weight));
                    }
                }
            });
            let (mut at, mut on) = (vec![(0, 0)], vec![lines]);
            for ((i, n), card) in graph.nodes.iter().enumerate().zip(&cards) {
                let colour = groups.iter().position(|g| *g == n.group).map(series);
                let hub = hubs.contains(&n.id);
                let node = match card {
                    Some(card) => self.tile(card, i, tile, (colour, hub)),
                    None => self.knot(n, (colour, hub), (tile * 2.6).max(84.0)),
                };
                let bounds = measure(&node, Constraints::up_to(INFINITY, INFINITY)).bounds;
                let (x, y) = place(&n.id);
                let corner = |middle: f32, side: i32| (middle * density - side as f32 / 2.0) as i32;
                at.push((corner(x, bounds.width), corner(y, bounds.height)));
                on.push(node);
            }
            Node::place(at, on).outside(vec![Modifier::Width(room.0), Modifier::Height(room.1)])
        })
    }

    /// A node with its card's art in its group's colour.
    fn tile(&self, card: &Card, at: usize, tile: f32, (colour, hub): (Option<Color>, bool)) -> Node {
        let pad = self.px(2.0);
        let size = (self.px(tile), self.px(tile / CARD_RATIO));
        let face = self.face(card, at, size).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
        let line = self.px(if hub { 3.0 } else { 2.0 }) as f32;
        let colour = colour.unwrap_or(self.kit.colors.ink);
        let edge = canvas((size.0 + 2 * pad, size.1 + 2 * pad), move |canvas, size| {
            bordered(canvas, size, colour, line);
        });
        Node::stack((Bias::START, Bias::START), vec![face, edge])
    }

    /// `NodeLabel`: a node with no art, its words in a box with its group's colour down the left of it.
    fn knot(&self, n: &Knot, (colour, hub): (Option<Color>, bool), widest: f32) -> Node {
        let (across, down, band) = (self.px(6.0), self.px(3.0), self.px(4.0));
        let label = Tier::Label.role(self.phone());
        let bold = tokens().types.label.clone();
        // A hub's is Kotlin's Bold, which no face of the family is: Skia thickens the Medium one, there as here.
        let role = TypeRole { font: bold.font, weight: if hub { 700 } else { bold.weight }, ..label };
        let words = self.words_as(&n.label, role, Some(2), TextAlign::Left);
        let start = across + if colour.is_some() { band } else { 0 };
        let (paper, ink) = (self.kit.colors.paper, self.kit.colors.ink);
        let line = self.px(if hub { 2.0 } else { 1.0 }) as f32;
        let ground = Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
            let (corner, size) = ((r.x as f32, r.y as f32), (r.width as f32, r.height as f32));
            block(canvas, corner, size, paper);
            canvas.save();
            canvas.translate(corner);
            if let Some(colour) = colour {
                block(canvas, (0.0, 0.0), (band as f32, size.1), colour);
            }
            bordered(canvas, size, ink, line);
            canvas.restore();
        })));
        words.outside(vec![Modifier::WidthIn(0, self.px(widest)), ground, Modifier::Padding(start, down, across, down)])
    }

    // ---- Tables ----

    fn table(&self, id: &str, table: &WorldTable, (width, height): (i32, i32)) -> Node {
        let c = &self.kit.colors;
        let n = table.columns.len();
        let of_cards = |col: usize| i32::try_from(col).is_ok_and(|col| table.cards.contains(&col));
        let figures: Vec<bool> = (0..n)
            .map(|col| {
                let one = |row: &Vec<String>| kotlin::is_blank(&row[col]) || numeric(kotlin::trim(&row[col]));
                !of_cards(col) && !table.rows.is_empty() && table.rows.iter().all(one)
            })
            .collect();
        // Each column as wide as its longest cell in characters, within bounds; a card's a chip wider.
        let natural: Vec<f32> = (0..n)
            .map(|col| {
                let cells = table.rows.iter().map(|row| &row[col]);
                let chars = cells.chain([&table.columns[col]]).map(|cell| cell.encode_utf16().count()).max();
                let chars = chars.unwrap_or(0).clamp(4, 36) as f32;
                chars * 7.6 + 16.0 + if of_cards(col) { CHIP + 8.0 } else { 0.0 }
            })
            .collect();
        let (total, room): (f32, f32) = (natural.iter().sum(), width as f32 / self.kit.density);
        let by = if total < room { room / total } else { 1.0 };
        let widths: Vec<i32> = natural.iter().map(|wide| self.px(wide * by)).collect();
        let pad = self.px(8.0);
        let align = |col: usize| if figures[col] { TextAlign::Right } else { TextAlign::Left };
        let cell = |node: Node, col: usize| {
            node.outside(vec![Modifier::Width(widths[col]), Modifier::Padding(pad, 0, pad, 0)])
        };
        let heads = table.columns.iter().enumerate();
        let heads = heads.map(|(col, name)| cell(self.words(&self.caps(name), Tier::Micro, Some(1), align(col)), col));
        let (shade, line, down) = (c.ink06, c.ink12, self.px(7.0));
        let ground = Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
            block(canvas, (r.x as f32, r.y as f32), (r.width as f32, r.height as f32), shade);
        })));
        let head = Node::row(0, Bias::START, heads.collect());
        let head = head.outside(vec![ground, Modifier::Padding(0, down, 0, down)]);
        let used = measure(&head, Constraints::up_to(INFINITY, INFINITY)).bounds.height;
        let density = self.kit.density;
        let over = Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
            let (x, y) = (r.x as f32, r.y as f32);
            rule(canvas, (x, y), (x + r.width as f32, y), line, density);
        })));
        let edge = self.px(6.0);
        let row = |(at, row): (usize, &Vec<String>)| {
            let cells = row.iter().enumerate().map(|(col, words)| {
                if of_cards(col) && !kotlin::is_blank(words) {
                    let name = self.words(words, Tier::Body, Some(2), TextAlign::Left);
                    let gap = Node::space().with(Modifier::Width(pad));
                    return cell(Node::row(0, Bias::CENTER, vec![self.chip(words, at * n + col), gap, name]), col);
                }
                let tier = if figures[col] { Tier::Mono } else { Tier::Body };
                cell(self.words(words, tier, Some(2), align(col)), col)
            });
            Node::row(0, Bias::CENTER, cells.collect()).outside(vec![over.clone(), Modifier::Padding(0, edge, 0, edge)])
        };
        let mut rows: Vec<Node> = table.rows.iter().enumerate().map(row).collect();
        if rows.is_empty() {
            rows.push(self.small("No rows.").with(Modifier::Padding(pad, pad, pad, pad)));
        }
        let (across, down) = (format!("scroll:across:world:table:{id}"), format!("scroll:world:table:{id}"));
        let list = Node::column(0, Bias::START, rows)
            .outside(vec![
                // The columns' widths together, rounded once: the last gives up what rounding each had added.
                Modifier::Width(self.px(natural.iter().map(|wide| wide * by).sum())),
                Modifier::HeightIn(0, (height - used).max(0)),
                Modifier::VerticalScrolled(0, self.app.scrolled(&down)),
            ])
            .named(down);
        Node::column(0, Bias::START, vec![head, list])
            .outside(vec![
                Modifier::Width(width),
                Modifier::Height(height),
                Modifier::HorizontalScrolled(self.app.scrolled(&across)),
            ])
            .named(across)
    }
}

/// `Modifier.border`: a line `width` pixels thick inside a box's own edge.
fn bordered(canvas: &Canvas, size: (f32, f32), colour: Color, width: f32) {
    let r = skia_safe::Rect::from_wh(size.0, size.1).with_inset((width / 2.0, width / 2.0));
    canvas.draw_rect(r, &stroked(colour, width));
}

/// `verticalAxisWidth`: how wide the numbers up the side stand, in pixels.
fn axis_width(pen: &Pen, chart: &Chart) -> f32 {
    let ticks = chat_chart::ticks(chart.max(), 4);
    let wide = |tick: f64| pen.say(&chat_chart::label(tick, &chart.unit)).width;
    ticks.into_iter().map(wide).fold(0.0, f32::max) + 12.0
}

/// `verticalBars`: bars, a line or stacks over their labels.
fn upright(canvas: &Canvas, (width, height): (f32, f32), pen: &Pen, chart: &Chart) {
    let ticks = chat_chart::ticks(chart.max(), 4);
    let top = ticks.last().copied().filter(|top| *top > 0.0).unwrap_or(1.0);
    let axis = axis_width(pen, chart);
    let n = chart.labels.len();
    let slot = (width - axis) / n as f32;
    let names: Vec<Laid> = chart.labels.iter().map(|name| pen.lay(name, 2, slot - pen.dp(4.0))).collect();
    let foot = names.iter().map(|name| name.height).fold(0.0, f32::max) + pen.dp(6.0);
    let head = pen.dp(16.0);
    let tall = (height - foot - head).max(1.0);
    let y = |v: f64| head + (f64::from(tall) * (1.0 - v / top)) as f32;
    for (tick, words) in ticks.iter().zip(chat_chart::labels(&ticks, &chart.unit)) {
        let at = y(*tick);
        rule(canvas, (axis, at), (width, at), pen.ink12, pen.dp(1.0));
        let words = pen.say(&words);
        words.draw(canvas, axis - words.width - pen.dp(6.0), at - words.height / 2.0);
    }
    for (i, name) in names.iter().enumerate() {
        name.draw(canvas, axis + slot * i as f32 + (slot - name.width) / 2.0, height - name.height);
    }
    match chart.kind {
        Type::Line => {
            for (s, line) in chart.series.iter().enumerate() {
                let point = |i: usize, v: f64| (axis + slot * i as f32 + slot / 2.0, y(v));
                let mut path = PathBuilder::new();
                for (i, v) in line.values.iter().enumerate() {
                    if i == 0 {
                        path.move_to(point(i, *v));
                    } else {
                        path.line_to(point(i, *v));
                    }
                }
                canvas.draw_path(&path.detach(), &stroked(series(s), pen.dp(2.0)));
                let d = pen.dp(6.0);
                for (i, v) in line.values.iter().enumerate() {
                    let (x, y) = point(i, *v);
                    let mark = skia_safe::Rect::from_xywh(x - d / 2.0, y - d / 2.0, d, d);
                    canvas.draw_rect(mark, &filled(pen.paper));
                    canvas.draw_rect(mark, &stroked(series(s), pen.dp(2.0)));
                }
            }
        }
        Type::Stacked => {
            let wide = slot * 0.6;
            for i in 0..n {
                let mut base = 0.0;
                for (s, line) in chart.series.iter().enumerate() {
                    let v = line.values.get(i).copied().unwrap_or(0.0).max(0.0);
                    let from = y(base + v);
                    let x = axis + slot * i as f32 + (slot - wide) / 2.0;
                    block(canvas, (x, from), (wide, y(base) - from), series(s));
                    base += v;
                }
            }
        }
        Type::Bar | Type::Hbar => {
            let group = slot * 0.72;
            let wide = group / chart.series.len() as f32;
            for (s, line) in chart.series.iter().enumerate() {
                let words = chat_chart::labels(&line.values, &chart.unit);
                for (i, v) in line.values.iter().enumerate() {
                    let x = axis + slot * i as f32 + (slot - group) / 2.0 + wide * s as f32;
                    // The foot of a bar is nought, whatever its value: Kotlin's `minOf(v, 0).coerceAtLeast(0)`.
                    let (from, to) = (y(v.max(0.0)), y(0.0));
                    if to - from > 0.0 {
                        block(canvas, (x + 1.0, from), ((wide - 2.0).max(1.0), to - from), series(s));
                    }
                    if chart.series.len() == 1 && n <= VALUES_SAID {
                        let said = pen.say(&words[i]);
                        said.draw(canvas, x + (wide - said.width) / 2.0, from - said.height - pen.dp(2.0));
                    }
                }
            }
        }
    }
}

/// The bars of `HorizontalBars`, a row a label.
fn across(canvas: &Canvas, (width, height): (f32, f32), pen: &Pen, chart: &Chart) {
    let top = Some(chart.max()).filter(|top| *top > 0.0).unwrap_or(1.0);
    let of = |s: &chat_chart::Series| -> Vec<Laid> {
        chat_chart::labels(&s.values, &chart.unit).iter().map(|words| pen.say(words)).collect()
    };
    let words: Vec<Vec<Laid>> = chart.series.iter().map(of).collect();
    let values = words.iter().flatten().map(|w| w.width).fold(0.0, f32::max) + pen.dp(10.0);
    let plot = (width - values).max(1.0);
    let (rows, many) = (chart.labels.len(), chart.series.len() as f32);
    let row = height / rows as f32;
    for i in 0..rows {
        let bar = ((row - pen.dp(10.0)) / many).clamp(1.0, pen.dp(24.0));
        for (s, line) in chart.series.iter().enumerate() {
            let v = line.values.get(i).copied().unwrap_or(0.0);
            let long = (f64::from(plot) * (v.max(0.0) / top)) as f32;
            let y = row * i as f32 + (row - bar * many) / 2.0 + bar * s as f32;
            block(canvas, (0.0, y), (long, (bar - 1.0).max(1.0)), series(s));
            if let Some(said) = words[s].get(i) {
                said.draw(canvas, long + pen.dp(4.0), y + (bar - said.height) / 2.0);
            }
        }
    }
    rule(canvas, (0.0, 0.0), (0.0, height), pen.ink12, pen.dp(1.0));
}

/// `ScatterPaint`'s canvas.
fn scatter(canvas: &Canvas, (width, height): (f32, f32), pen: &Pen, chart: &Scatter) {
    let points = || chart.series.iter().flat_map(|cloud| &cloud.points);
    let many = points().count();
    let ends = |of: fn(&neue_core::world::world_show::Point) -> f64| {
        let all = points().map(of);
        axis(all.clone().fold(f64::INFINITY, f64::min), all.fold(f64::NEG_INFINITY, f64::max))
    };
    if many == 0 {
        return;
    }
    let (xs, ys) = (ends(|p| p.x), ends(|p| p.y));
    let said = |v: f64| pen.say(&chat_chart::label(v, ""));
    let start = ys.iter().map(|t| said(*t).width).fold(0.0, f32::max) + pen.dp(8.0);
    let head = pen.dp(6.0);
    let (wide, tall) = (width - start - pen.dp(8.0), height - pen.dp(30.0) - head);
    let share = |v: f64, axis: &[f64]| (v - axis[0]) / (axis[axis.len() - 1] - axis[0]);
    let x = |v: f64| start + (share(v, &xs) * f64::from(wide)) as f32;
    let y = |v: f64| head + ((1.0 - share(v, &ys)) * f64::from(tall)) as f32;
    let line = pen.dp(1.0);
    for t in &ys {
        rule(canvas, (start, y(*t)), (start + wide, y(*t)), pen.ink12, line);
        let words = said(*t);
        words.draw(canvas, start - words.width - pen.dp(6.0), y(*t) - words.height / 2.0);
    }
    for t in &xs {
        rule(canvas, (x(*t), head), (x(*t), head + tall), pen.ink12, line);
        let words = said(*t);
        words.draw(canvas, x(*t) - words.width / 2.0, pen.dp(8.0) + tall);
    }
    if !kotlin::is_blank(&chart.x) {
        let words = pen.lay(&chart.x, 1, f32::INFINITY);
        words.draw(canvas, start + wide - words.width, height - words.height);
    }
    if !kotlin::is_blank(&chart.y) {
        let words = pen.lay(&chart.y, 1, f32::INFINITY);
        block(canvas, (start + pen.dp(4.0), head), (words.width + pen.dp(4.0), words.height), pen.paper);
        words.draw(canvas, start + pen.dp(6.0), head);
    }
    let crowded = many > 400;
    let d = pen.dp(if crowded { 3.0 } else { 6.0 });
    let alpha = if crowded { 0.6_f32 } else { 0.9 };
    for (s, cloud) in chart.series.iter().enumerate() {
        let colour = series(s).with_a((alpha * 255.0).round() as u8);
        for p in &cloud.points {
            block(canvas, (x(p.x) - d / 2.0, y(p.y) - d / 2.0), (d, d), colour);
        }
    }
    // A few named points say who they are, where they are few enough to read.
    if many <= 60 {
        for p in points().filter(|p| !kotlin::is_blank(&p.label)) {
            let words = pen.lay(&p.label, 1, pen.dp(160.0).round());
            words.draw(canvas, x(p.x) + d, y(p.y) - words.height - 1.0);
        }
    }
}

/// `HeatmapPaint`'s canvas.
fn heat(canvas: &Canvas, (width, height): (f32, f32), pen: &Pen, map: &Heatmap, ink: bool) {
    let (low, high) = (map.min(), map.max());
    let named = map.rows.iter().map(|name| pen.lay(name, 1, f32::INFINITY).width).fold(0.0, f32::max);
    let start = (named + pen.dp(8.0)).min(width * 0.32);
    let head = pen.dp(18.0);
    let wide = (width - start) / map.cols.len() as f32;
    let tall = ((height - head) / map.rows.len() as f32).min(wide * 1.2).max(1.0);
    for (j, name) in map.cols.iter().enumerate() {
        let words = pen.lay(name, 1, wide - pen.dp(2.0));
        let x = start + wide * j as f32 + (wide - words.width) / 2.0;
        words.draw(canvas, x, head - words.height - pen.dp(2.0));
    }
    for (i, name) in map.rows.iter().enumerate() {
        let y = head + tall * i as f32;
        let words = pen.lay(name, 1, start - pen.dp(8.0));
        words.draw(canvas, 0.0, y + (tall - words.height) / 2.0);
        for (j, v) in map.values[i].iter().enumerate() {
            let x = start + wide * j as f32;
            let size = (wide - 1.0, tall - 1.0);
            if v.is_nan() {
                block(canvas, (x, y), size, pen.ink06);
                continue;
            }
            let t = if high > low { ((v - low) / (high - low)) as f32 } else { 0.5 };
            let fill = shade(t, ink);
            block(canvas, (x, y), size, fill);
            if wide > pen.dp(22.0) && tall > pen.dp(12.0) {
                let words = pen.lay_in(&chat_chart::label(*v, &map.unit), 1, f32::INFINITY, ink_on(fill));
                if words.width < wide - 2.0 {
                    words.draw(canvas, x + (wide - words.width) / 2.0, y + (tall - words.height) / 2.0);
                }
            }
        }
    }
}

/// Where a node's middle is and how far its edge is from there, dp.
type End = ((f32, f32), f32);

/// An edge of a web from one node's reach to the other's, its verb at the middle; each end its place and its reach, in dp.
fn edge(canvas: &Canvas, pen: &Pen, ends: (End, End), (label, weight): (&str, f64)) {
    let place = |(x, y): (f32, f32)| At::new(pen.dp(x), pen.dp(y));
    let (from, to) = (place(ends.0.0), place(ends.1.0));
    let way = to - from;
    let long = way.length();
    if long < 1.0 {
        return;
    }
    let u = At::new(way.x / long, way.y / long);
    let (start, end) = (from + u * pen.dp(ends.0.1), to - u * pen.dp(ends.1.1));
    if (end - start).length() < 2.0 {
        return;
    }
    let thick = pen.dp(1.0 + (weight as f32 - 1.0).clamp(0.0, 3.0));
    canvas.draw_line(start, end, &stroked(pen.quiet, thick));
    let (back, side) = (end - u * pen.dp(8.0), At::new(-u.y, u.x) * pen.dp(4.0));
    let mut head = PathBuilder::new();
    head.move_to(end);
    head.line_to(back + side);
    head.line_to(back - side);
    head.close();
    canvas.draw_path(&head.detach(), &filled(pen.quiet));
    if !kotlin::is_blank(label) {
        let words = pen.lay(label, 1, pen.dp(120.0).round());
        let middle = At::new(f32::midpoint(start.x, end.x), f32::midpoint(start.y, end.y));
        let (x, y) = (middle.x - words.width / 2.0, middle.y - words.height / 2.0);
        block(canvas, (x - pen.dp(2.0), y), (words.width + pen.dp(4.0), words.height), pen.paper);
        words.draw(canvas, x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::Tier;

    /// `WorldReadabilityTest.theScaleKeepsItsFloors`: 13 on a desk and 14 on a phone to read, and nothing under 11.
    #[test]
    fn the_scale_keeps_its_floors() {
        for tier in [Tier::Body, Tier::Label, Tier::Micro, Tier::Mono] {
            let (desk, phone) = (tier.role(false).size, tier.role(true).size);
            assert!(desk >= 11.0 && phone >= desk, "{desk} on a desk and {phone} on a phone");
        }
        assert!(Tier::Body.role(false).size >= 13.0 && Tier::Body.role(true).size >= 14.0);
    }
}
