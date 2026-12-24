//! `core/siding/SidingGuide.kt`: the siding guide, an A4 page with the deck's name over a rule, the matchups at a glance, and a
//! block for each: the opponent's faces and name, the note, and a box for each turn with what goes out and comes in, why, and
//! under a dashed line their plan. A block never breaks across pages, and every page counts itself.
//!
//! Parity lane: `siding-guide`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::deck_siding::Turn;
use crate::ai::report::book::pen::{count, wrap_with};
use crate::kotlin;
use crate::layout::{at_least, float_to_int};
use crate::model::card::CardId;
use crate::pdf::pdf_document::{A4_HEIGHT, A4_WIDTH, Page, PdfDocument, PdfImage};
use crate::pdf::typeset::{Face, SheetFonts, Typeset};
use crate::ydk::deck_qr::Zlib;

/// `GuideCard`: a card as the guide prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideCard {
    /// Which.
    pub id: CardId,
    /// Its name.
    pub name: String,
    /// How many copies.
    pub count: i32,
}

/// `GuidePlan`: one side of a turn's plan, as printed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuidePlan {
    /// What goes out.
    pub out: Vec<GuideCard>,
    /// What comes in.
    pub into: Vec<GuideCard>,
    /// Why.
    pub note: String,
}

impl GuidePlan {
    /// `written`: whether it swaps a card or says a word.
    #[must_use]
    pub fn written(&self) -> bool {
        !self.out.is_empty() || !self.into.is_empty() || !kotlin::is_blank(&self.note)
    }
}

/// `GuideTurn`: your plan, and theirs for the turn that answers it, when they have one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideTurn {
    /// Which turn.
    pub turn: Turn,
    /// Yours.
    pub plan: Option<GuidePlan>,
    /// Theirs.
    pub theirs: Option<GuidePlan>,
}

/// `GuideMatchup`: a matchup as printed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuideMatchup {
    /// Who.
    pub name: String,
    /// Their share of the field, in percent.
    pub share: Option<i32>,
    /// The note.
    pub note: String,
    /// Their faces.
    pub covers: Vec<CardId>,
    /// Both turns.
    pub turns: Vec<GuideTurn>,
}

/// `GuideContent`: everything the guide prints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuideContent {
    /// The deck.
    pub deck_name: String,
    /// The web it is sided in.
    pub web_name: String,
    /// `40 · 15 · 15`.
    pub counts: String,
    /// The matchups.
    pub matchups: Vec<GuideMatchup>,
    /// What is written of the web.
    pub web_notes: String,
    /// The Side Deck across the field in a few lines, on the first page.
    pub coverage: Vec<String>,
}

/// `GuideStyle`: how a plan's cards are shown, as the Siding page shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideStyle {
    /// A picture a copy, and nothing else.
    Art,
    /// Names with their counts.
    List,
}

/// A card's picture, when there is one.
pub type Pictures<'a> = &'a dyn Fn(CardId) -> Option<Rc<PdfImage>>;

const ML: f32 = 33.0;
const MT: f32 = 30.0;
const MB: f32 = 22.0;
const CW: f32 = A4_WIDTH - 2.0 * ML;
const CONTENT_TOP: f32 = MT + 56.0;
const CONTENT_BOTTOM: f32 = A4_HEIGHT - MB - 18.0;
const RATIO: f32 = 86.0 / 59.0;
const GAP: f32 = 14.0;

const INK: f32 = 0.0;
const INK70: f32 = 0.3;
const INK45: f32 = 0.55;
const INK25: f32 = 0.75;
const INK12: f32 = 0.88;
const INK06: f32 = 0.95;

/// A row of the table at a glance.
const ROW: f32 = 15.0;
/// How wide an opponent's face is.
const COVER: f32 = 24.0;
/// Between two pictures of a run.
const BESIDE: f32 = 3.0;
/// A run's label.
const LABEL: f32 = 11.0;
/// Inside a turn's box.
const PAD: f32 = 7.0;

/// `SidingGuide.write(content, fonts, image, zlib, style)`.
#[must_use]
pub fn write(
    content: &GuideContent,
    fonts: &SheetFonts,
    image: Pictures<'_>,
    zlib: Option<Rc<dyn Zlib>>,
    style: GuideStyle,
) -> Vec<u8> {
    let title = format!("Siding guide \u{b7} {}", content.deck_name);
    let mut doc = PdfDocument::new(zlib, &title, "Neue Master Tool");
    let set = Typeset::new(&mut doc, fonts);
    // One picture a card, however often it is printed: the file carries it once.
    let kept: RefCell<HashMap<CardId, Option<Rc<PdfImage>>>> = RefCell::default();
    let once = |id: CardId| kept.borrow_mut().entry(id).or_insert_with(|| image(id)).clone();
    let with = With { set: &set, image: &once, style };
    let mut blocks = vec![Block::Glance(Glance::new(content, with))];
    blocks.extend(content.matchups.iter().map(|m| Block::Section(Section::new(m, with))));
    // A new page when the next block does not fit.
    let mut pages: Vec<Vec<&Block<'_>>> = vec![Vec::new()];
    let mut y = CONTENT_TOP;
    for block in &blocks {
        if y + block.height() > CONTENT_BOTTOM && pages.last().is_some_and(|page| !page.is_empty()) {
            pages.push(Vec::new());
            y = CONTENT_TOP;
        }
        if let Some(page) = pages.last_mut() {
            page.push(block);
        }
        y += block.height() + GAP;
    }
    for (i, blocks) in pages.iter().enumerate() {
        let id = doc.page(A4_WIDTH, A4_HEIGHT);
        let mut page = doc.draw_on(id);
        chrome(&mut page, &set, content, (i + 1, pages.len()));
        let mut top = CONTENT_TOP;
        for block in blocks {
            block.draw(&mut page, top);
            top += block.height() + GAP;
        }
    }
    doc.write()
}

/// `wrap(text, font, size, width)`: at spaces, and inside a word only when it must; an empty line is kept but at the end.
fn wrap(set: &Typeset, text: &str, size: f32, width: f32) -> Vec<String> {
    let measure = |words: &str| set.width(Face::Regular, words, size);
    let mut out = Vec::new();
    for para in text.split('\n') {
        if para.is_empty() {
            out.push(String::new());
        } else {
            out.extend(wrap_with(para, &measure, width));
        }
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// What everything is printed with.
#[derive(Clone, Copy)]
struct With<'a> {
    set: &'a Typeset,
    image: Pictures<'a>,
    style: GuideStyle,
}

enum Block<'a> {
    Glance(Glance<'a>),
    Section(Section<'a>),
}

impl Block<'_> {
    fn height(&self) -> f32 {
        match self {
            Block::Glance(glance) => glance.height(),
            Block::Section(section) => section.height(),
        }
    }

    fn draw(&self, page: &mut Page<'_>, top: f32) {
        match self {
            Block::Glance(glance) => glance.draw(page, top),
            Block::Section(section) => section.draw(page, top),
        }
    }
}

/// The heading every page repeats, and the footer.
fn chrome(page: &mut Page<'_>, set: &Typeset, content: &GuideContent, (number, of): (usize, usize)) {
    let right = A4_WIDTH - ML;
    let mut label = "SIDING GUIDE".to_string();
    if !kotlin::is_blank(&content.web_name) {
        label += &format!(" \u{b7} {}", kotlin::uppercase(&content.web_name));
    }
    set.text(page, Face::Regular, 7.5, (ML, MT + 8.0), &label, INK70);
    let title = set.fit(&content.deck_name, Face::Bold, 22.0, CW - 150.0);
    set.text(page, Face::Bold, 22.0, (ML, MT + 34.0), &title, INK);
    set.right(page, Face::Mono, 7.5, (right, MT + 22.0), &content.counts, INK70);
    let count = content.matchups.len();
    let matchups = if count == 1 { "matchup" } else { "matchups" };
    let counted = format!("{count} {matchups} \u{b7} page {number} of {of}");
    set.right(page, Face::Mono, 7.5, (right, MT + 33.0), &counted, INK70);
    page.fill_rect(ML, MT + 42.0, CW, 1.5, INK);
    set.text(page, Face::Regular, 7.0, (ML, A4_HEIGHT - MB), "Made with Neue Master Tool", INK45);
    set.right(page, Face::Mono, 7.0, (right, A4_HEIGHT - MB), &format!("{number:0>2}"), INK45);
}

/// The first page's table: each matchup, its share, and each turn's plan in a line.
struct Glance<'a> {
    content: &'a GuideContent,
    with: With<'a>,
    notes: Vec<String>,
    coverage: Vec<String>,
}

impl<'a> Glance<'a> {
    fn new(content: &'a GuideContent, with: With<'a>) -> Self {
        let notes = &content.web_notes;
        let notes = if kotlin::is_blank(notes) { Vec::new() } else { wrap(with.set, notes, 8.5, CW) };
        let coverage = content.coverage.iter().flat_map(|line| wrap(with.set, line, 8.0, CW)).collect();
        Self { content, with, notes, coverage }
    }

    fn height(&self) -> f32 {
        let notes = if self.notes.is_empty() { 0.0 } else { 6.0 };
        let coverage = if self.coverage.is_empty() { 0.0 } else { 10.0 + 12.0 + count(self.coverage.len()) * 11.0 };
        let table = count(self.content.matchups.len()) * ROW;
        14.0 + count(self.notes.len()) * 12.0 + notes + 14.0 + table + coverage
    }

    fn draw(&self, page: &mut Page<'_>, top: f32) {
        let set = self.with.set;
        let mut y = top;
        set.text(page, Face::Bold, 7.5, (ML, y + 8.0), "AT A GLANCE", INK);
        y += 14.0;
        for line in &self.notes {
            set.text(page, Face::Regular, 8.5, (ML, y + 8.0), line, INK70);
            y += 12.0;
        }
        if !self.notes.is_empty() {
            y += 6.0;
        }
        let (first, second) = (ML + CW * 0.38, ML + CW * 0.69);
        for (x, head) in [(ML, "AGAINST"), (first, "GOING FIRST"), (second, "GOING SECOND")] {
            set.text(page, Face::Regular, 6.5, (x, y + 7.0), head, INK45);
        }
        y += 10.0;
        page.fill_rect(ML, y, CW, 0.75, INK);
        y += 4.0;
        for m in &self.content.matchups {
            let name = set.fit(&m.name, Face::Bold, 8.5, CW * 0.26);
            set.text(page, Face::Bold, 8.5, (ML, y + 8.0), &name, INK);
            if let Some(share) = m.share {
                set.text(page, Face::Mono, 7.0, (ML + CW * 0.28, y + 8.0), &format!("{share}%"), INK45);
            }
            for t in &m.turns {
                let x = if t.turn == Turn::First { first } else { second };
                let copies = |cards: &[GuideCard]| cards.iter().map(|c| c.count).sum::<i32>();
                let (words, ink) = match t.plan.as_ref().filter(|plan| plan.written()) {
                    None => ("Not sided yet".to_string(), INK45),
                    Some(p) => (format!("{} out \u{b7} {} in", copies(&p.out), copies(&p.into)), INK),
                };
                set.text(page, Face::Regular, 8.0, (x, y + 8.0), &words, ink);
            }
            page.fill_rect(ML, y + ROW - 2.0, CW, 0.5, INK12);
            y += ROW;
        }
        if !self.coverage.is_empty() {
            y += 10.0;
            set.text(page, Face::Bold, 7.5, (ML, y + 8.0), "THE SIDE DECK ACROSS THE FIELD", INK);
            y += 12.0;
            for line in &self.coverage {
                set.text(page, Face::Regular, 8.0, (ML, y + 8.0), line, INK70);
                y += 11.0;
            }
        }
    }
}

/// How a card's picture stands: framed as it is, strongly, or as what they drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Weight {
    Plain,
    Strong,
    Faded,
}

/// A card's picture, a grey box where there is none.
fn card(page: &mut Page<'_>, with: With<'_>, id: CardId, (x, top, w): (f32, f32, f32), weight: Weight) {
    let h = w * RATIO;
    let area = (x, top, w, h);
    let print = |page: &mut Page<'_>| match (with.image)(id) {
        Some(picture) => page.image(&picture, x, top, w, h),
        None => page.fill_rect(x, top, w, h, INK06),
    };
    match weight {
        Weight::Plain => {
            print(page);
            page.stroke_rect(area, INK25, 0.6, None);
        }
        Weight::Strong => {
            print(page);
            page.stroke_rect(area, INK, 1.2, None);
        }
        Weight::Faded => page.faded(0.55, |page| {
            print(page);
            page.stroke_rect(area, INK45, 0.6, Some(1.5));
        }),
    }
}

/// A labelled run of cards, measured once and drawn where it is put, so that two stand side by side in a turn's box.
struct CardRow<'a> {
    with: With<'a>,
    label: &'static str,
    card_width: f32,
    weight: Weight,
    /// Every copy a picture of its own.
    cards: Vec<CardId>,
    /// Or a line a card, its count first.
    names: Vec<String>,
    list_size: f32,
    per_line: usize,
}

impl<'a> CardRow<'a> {
    fn new(
        with: With<'a>,
        label: &'static str,
        counted: &[GuideCard],
        (room, card_width): (f32, f32),
        weight: Weight,
    ) -> Self {
        let list_size = if weight == Weight::Faded { 7.0 } else { 7.5 };
        let copies = |c: &GuideCard| usize::try_from(c.count).unwrap_or(0).max(1);
        let (cards, names) = match with.style {
            GuideStyle::Art => {
                (counted.iter().flat_map(|c| std::iter::repeat_n(c.id, copies(c))).collect(), Vec::new())
            }
            GuideStyle::List => {
                let line = |c: &GuideCard| wrap(with.set, &format!("{}\u{d7} {}", c.count, c.name), list_size, room);
                (counted.iter().map(|c| c.id).collect(), counted.iter().flat_map(line).collect())
            }
        };
        let per_line = float_to_int((room + BESIDE) / (card_width + BESIDE));
        let per_line = usize::try_from(per_line).unwrap_or(0).max(1);
        Self { with, label, card_width, weight, cards, names, list_size, per_line }
    }

    fn height(&self) -> f32 {
        let lines = count(self.cards.len().div_ceil(self.per_line));
        LABEL
            + if self.cards.is_empty() {
                10.0
            } else if self.with.style == GuideStyle::List {
                count(self.names.len()) * (self.list_size + 3.0)
            } else {
                lines * (self.card_width * RATIO) + (lines - 1.0) * BESIDE + 2.0
            }
    }

    fn draw(&self, page: &mut Page<'_>, x: f32, top: f32) {
        let set = self.with.set;
        let faded = self.weight == Weight::Faded;
        let ink = if faded { INK45 } else { INK };
        set.text(page, Face::Bold, 6.0, (x, top + 7.0), self.label, ink);
        let under = top + LABEL;
        if self.cards.is_empty() {
            set.text(page, Face::Regular, 7.0, (x, under + 7.0), "Nothing", INK45);
            return;
        }
        if self.with.style == GuideStyle::List {
            let face = if self.weight == Weight::Strong { Face::Bold } else { Face::Regular };
            let mut y = under;
            for name in &self.names {
                y += self.list_size + 3.0;
                set.text(page, face, self.list_size, (x, y - 2.0), name, ink);
                if faded {
                    let through = y - 2.0 - self.list_size * 0.3;
                    let end = x + set.width(face, name, self.list_size);
                    page.line((x, through), (end, through), INK45, 0.4, None);
                }
            }
            return;
        }
        for (i, id) in self.cards.iter().enumerate() {
            let (column, line) = (count(i % self.per_line), count(i / self.per_line));
            let x = x + column * (self.card_width + BESIDE);
            let y = under + line * (self.card_width * RATIO + BESIDE);
            card(page, self.with, *id, (x, y, self.card_width), self.weight);
        }
    }
}

/// A plan's two runs side by side, as tall as the taller.
struct Swap<'a> {
    left: CardRow<'a>,
    right: CardRow<'a>,
}

impl Swap<'_> {
    fn height(&self) -> f32 {
        at_least(self.left.height(), self.right.height())
    }
}

/// One turn's box: its title, out and in, why, and their plan under a dashed line.
struct TurnBox<'a> {
    with: With<'a>,
    turn: Turn,
    inner: f32,
    half: f32,
    plan: Option<Swap<'a>>,
    note: Vec<String>,
    theirs: Option<Swap<'a>>,
    quote: Vec<String>,
}

impl<'a> TurnBox<'a> {
    fn new(t: &GuideTurn, room: f32, with: With<'a>) -> Self {
        let inner = room - 2.0 * PAD;
        let half = (inner - 10.0) / 2.0;
        let row = |label, cards: &[GuideCard], size, weight| CardRow::new(with, label, cards, (half, size), weight);
        let plan = t.plan.as_ref().filter(|p| p.written());
        let theirs = t.theirs.as_ref().filter(|p| p.written());
        let said = |p: Option<&'_ GuidePlan>| {
            p.map(|p| p.note.clone()).filter(|note| !kotlin::is_blank(note)).unwrap_or_default()
        };
        let (note, quote) = (said(plan), said(theirs));
        let quote = if quote.is_empty() { quote } else { format!("\u{201c}{quote}\u{201d}") };
        Self {
            with,
            turn: t.turn,
            inner,
            half,
            plan: plan.map(|p| Swap {
                left: row("OUT", &p.out, 22.0, Weight::Plain),
                right: row("IN", &p.into, 22.0, Weight::Strong),
            }),
            note: wrap(with.set, &note, 8.0, inner),
            theirs: theirs.map(|p| Swap {
                left: row("THEY BRING", &p.into, 20.0, Weight::Strong),
                right: row("THEY DROP", &p.out, 15.0, Weight::Faded),
            }),
            quote: wrap(with.set, &quote, 7.5, inner - 10.0),
        }
    }

    fn height(&self) -> f32 {
        let note = if self.note.is_empty() { 0.0 } else { 6.0 + count(self.note.len()) * 11.0 };
        let plan = self.plan.as_ref().map_or(12.0, |swap| swap.height() + note);
        let quote = if self.quote.is_empty() { 0.0 } else { 6.0 + count(self.quote.len()) * 10.5 + 6.0 };
        let theirs = self.theirs.as_ref().map_or(0.0, |swap| 8.0 + 16.0 + swap.height() + quote);
        PAD + 12.0 + 6.0 + plan + theirs + PAD
    }

    fn draw(&self, page: &mut Page<'_>, (x, top, width, height): (f32, f32, f32, f32)) {
        let set = self.with.set;
        page.stroke_rect((x, top, width, height), INK25, 0.75, None);
        let ix = x + PAD;
        let mut y = top + PAD;
        set.text(page, Face::Bold, 7.5, (ix, y + 8.0), &kotlin::uppercase(self.turn.title()), INK);
        y += 18.0;
        if let Some(swap) = &self.plan {
            y = self.swap(page, swap, ix, y);
            if !self.note.is_empty() {
                y += 6.0;
                for line in &self.note {
                    set.text(page, Face::Regular, 8.0, (ix, y + 8.0), line, INK70);
                    y += 11.0;
                }
            }
        } else {
            set.text(page, Face::Regular, 8.0, (ix, y + 8.0), "Not sided yet.", INK45);
            y += 12.0;
        }
        let Some(swap) = &self.theirs else { return };
        y += 8.0;
        page.line((x, y), (x + width, y), INK45, 0.6, Some(2.0));
        y += 5.0;
        set.text(page, Face::Bold, 6.5, (ix, y + 8.0), "THEIR PLAN", INK);
        let chip = if self.turn.theirs() == Turn::First { "They go first" } else { "They go second" };
        let at = ix + set.width(Face::Bold, "THEIR PLAN", 6.5) + 6.0;
        page.stroke_rect((at, y + 1.0, set.width(Face::Bold, chip, 6.5) + 6.0, 10.0), INK, 0.6, None);
        set.text(page, Face::Bold, 6.5, (at + 3.0, y + 8.2), chip, INK);
        y += 16.0;
        y = self.swap(page, swap, ix, y);
        if !self.quote.is_empty() {
            y += 6.0;
            let high = count(self.quote.len()) * 10.5 + 6.0;
            page.fill_rect(ix, y, self.inner, high, INK06);
            page.fill_rect(ix, y, 1.5, high, INK);
            let mut line_top = y + 3.0;
            for line in &self.quote {
                set.text(page, Face::Regular, 7.5, (ix + 7.0, line_top + 7.5), line, INK);
                line_top += 10.5;
            }
        }
    }

    /// Two runs drawn, and where what follows them stands.
    fn swap(&self, page: &mut Page<'_>, swap: &Swap<'_>, x: f32, y: f32) -> f32 {
        swap.left.draw(page, x, y);
        swap.right.draw(page, x + self.half + 10.0, y);
        y + swap.height()
    }
}

/// A matchup: faces, name, share and note over its two turns, a rule under it.
struct Section<'a> {
    m: &'a GuideMatchup,
    with: With<'a>,
    note: Vec<String>,
    boxes: Vec<TurnBox<'a>>,
}

/// Where a matchup's words begin, past three faces.
const TEXT: f32 = ML + 3.0 * (COVER + 2.5) + 6.0;
/// How wide a turn's box is.
const BOX: f32 = (CW - 12.0) / 2.0;

impl<'a> Section<'a> {
    fn new(m: &'a GuideMatchup, with: With<'a>) -> Self {
        let note = wrap(with.set, &m.note, 8.5, A4_WIDTH - ML - TEXT - 60.0);
        Self { m, with, note, boxes: m.turns.iter().map(|t| TurnBox::new(t, BOX, with)).collect() }
    }

    fn head(&self) -> f32 {
        at_least(COVER * RATIO, 16.0 + count(self.note.len()) * 12.5) + 8.0
    }

    fn boxes_height(&self) -> f32 {
        self.boxes.iter().map(TurnBox::height).fold(0.0, at_least)
    }

    fn height(&self) -> f32 {
        self.head() + self.boxes_height() + 12.0
    }

    fn draw(&self, page: &mut Page<'_>, top: f32) {
        let set = self.with.set;
        for (i, id) in self.m.covers.iter().take(3).enumerate() {
            card(page, self.with, *id, (ML + count(i) * (COVER + 2.5), top, COVER), Weight::Plain);
        }
        let title = set.fit(&format!("vs {}", self.m.name), Face::Bold, 14.0, A4_WIDTH - ML - TEXT - 70.0);
        set.text(page, Face::Bold, 14.0, (TEXT, top + 13.0), &title, INK);
        if let Some(share) = self.m.share {
            let share = format!("{share}% of the field");
            set.right(page, Face::Mono, 7.5, (A4_WIDTH - ML, top + 10.0), &share, INK45);
        }
        let mut y = top + 16.0;
        for line in &self.note {
            y += 12.5;
            set.text(page, Face::Regular, 8.5, (TEXT, y - 2.0), line, INK70);
        }
        let (head, height) = (self.head(), self.boxes_height());
        for (i, turn) in self.boxes.iter().enumerate() {
            turn.draw(page, (ML + count(i) * (BOX + 12.0), top + head, BOX, height));
        }
        page.fill_rect(ML, top + head + height + 11.0, CW, 0.5, INK12);
    }
}
