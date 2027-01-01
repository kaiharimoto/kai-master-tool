//! `core/pdf/PdfDocument.kt`: a PDF written from nothing: pages of lines, fills, shapes, words in the app's own fonts and
//! pictures, with links between its pages and bookmarks. Positions are from the page's top; a PDF's are from its foot.
//!
//! Kotlin's pages, fonts and pictures are objects the document knows by identity; here each is its place in the document
//! ([`PageId`], [`FontId`]) or a shared picture, and a page is drawn on through [`PdfDocument::draw_on`].
//!
//! Parity lane: `pdf`.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::true_type::{TrueType, code_points};
use crate::ai::{double_to_long, long_to_double};
use crate::kotlin;
use crate::kotlinx::Failure;
use crate::layout::{float, float_to_int, narrow};
use crate::ydk::deck_qr::Zlib;

/// `PdfDocument.A4_WIDTH`.
pub const A4_WIDTH: f32 = 595.28;
/// `PdfDocument.A4_HEIGHT`.
pub const A4_HEIGHT: f32 = 841.89;

/// A font in a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontId(usize);

/// A page of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageId(usize);

/// `PdfFont`: a font and the glyphs a document drew in it.
#[derive(Debug, Clone)]
struct PdfFont {
    metrics: Rc<TrueType>,
    /// Each glyph used, with the first character it stood for.
    used: BTreeMap<i32, i32>,
    /// The letters the font lacks. Each is drawn as the one box it has for them all, but by a number of its own past its glyphs, or
    /// every one of them would be copied and found as the first.
    lacks: Vec<i32>,
}

impl PdfFont {
    /// The number `cp` is drawn by, which the font lacks: 0 where there is none left.
    fn boxed(&mut self, cp: i32) -> i32 {
        let at = self.lacks.iter().position(|lacked| *lacked == cp).unwrap_or_else(|| {
            self.lacks.push(cp);
            self.lacks.len() - 1
        });
        let number = self.metrics.glyph_count.saturating_add(whole(at));
        if number > 0xffff { 0 } else { number }
    }

    /// Which glyph each number is, two bytes each, where some are not a glyph's own.
    fn map(&self) -> Vec<u8> {
        let glyphs = u16::try_from(self.metrics.glyph_count).unwrap_or(u16::MAX);
        let own = (0..glyphs).flat_map(u16::to_be_bytes);
        own.chain(self.lacks.iter().flat_map(|_| [0, 0])).collect()
    }
}

/// `font.width(text, size, tracking)`: with room after each character.
#[must_use]
pub fn tracked_width(metrics: &TrueType, text: &str, size: f32, tracking: f32) -> f32 {
    let room = if tracking == 0.0 { 0.0 } else { tracking * float(whole(code_points(text).count())) };
    metrics.width(text, size) + room
}

/// `font.ascent(size)`.
#[must_use]
pub fn ascent(metrics: &TrueType, size: f32) -> f32 {
    float(metrics.ascent) * size / float(metrics.units_per_em)
}

/// `font.capHeight(size)`.
#[must_use]
pub fn cap_height(metrics: &TrueType, size: f32) -> f32 {
    float(metrics.cap_height) * size / float(metrics.units_per_em)
}

/// `PdfImage`: a picture, as its colours or as a JPEG file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfImage {
    width: i32,
    height: i32,
    data: Data,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Data {
    Rgb(Vec<u8>),
    Jpeg(Vec<u8>),
}

impl PdfImage {
    /// `PdfImage(width, height, rgb)`.
    ///
    /// # Errors
    ///
    /// Not three bytes a pixel.
    pub fn rgb(width: i32, height: i32, rgb: Vec<u8>) -> Result<Self, Failure> {
        let wanted = width.wrapping_mul(height).wrapping_mul(3);
        if whole(rgb.len()) != wanted {
            let got = rgb.len();
            return Err(Failure::new(format!("Expected {wanted} bytes for {width} \u{d7} {height}, got {got}")));
        }
        Ok(Self { width, height, data: Data::Rgb(rgb) })
    }

    /// `PdfImage.jpeg(width, height, bytes)`: kept as it is.
    #[must_use]
    pub fn jpeg(width: i32, height: i32, bytes: Vec<u8>) -> Self {
        Self { width, height, data: Data::Jpeg(bytes) }
    }
}

/// `LineCap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineCap {
    /// Cut at the end.
    Butt,
    /// Round past it.
    Round,
    /// Square past it.
    Square,
}

impl LineCap {
    fn code(self) -> i32 {
        match self {
            Self::Butt => 0,
            Self::Round => 1,
            Self::Square => 2,
        }
    }
}

/// How a path or a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    /// 0 is black, 1 is white.
    pub gray: f32,
    /// The line's.
    pub width: f32,
    /// A dash as long as its gap, if dashed.
    pub dash: Option<f32>,
    /// Its ends.
    pub cap: LineCap,
    /// Whether its corners are round.
    pub round: bool,
}

impl Default for Stroke {
    fn default() -> Self {
        Self { gray: 0.0, width: 1.0, dash: None, cap: LineCap::Butt, round: false }
    }
}

/// `PdfPage.num(v)`: a number to two places, a whole one without its point.
#[must_use]
pub fn num(v: f32) -> String {
    let r = (v * 100.0).round_ties_even() / 100.0;
    let whole = double_to_long(f64::from(r));
    // Past a `Long` it is no whole number to Kotlin, and is written with its exponent.
    #[allow(clippy::float_cmp)] // Kotlin's own comparison.
    let same = r == narrow(long_to_double(whole));
    if same { whole.to_string() } else { kotlin::float_to_string(r) }
}

fn whole(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// `PdfPath`: a shape, built for a page of one height.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfPath {
    height: f32,
    ops: String,
}

impl PdfPath {
    /// A shape with nothing in it, for a page `height` tall.
    #[must_use]
    pub fn new(height: f32) -> Self {
        Self { height, ops: String::new() }
    }

    fn at(&self, x: f32, top: f32) -> String {
        format!("{} {}", num(x), num(self.height - top))
    }

    /// `moveTo(x, top)`.
    pub fn move_to(&mut self, x: f32, top: f32) -> &mut Self {
        let to = self.at(x, top);
        self.ops.push_str(&format!("{to} m "));
        self
    }

    /// `lineTo(x, top)`.
    pub fn line_to(&mut self, x: f32, top: f32) -> &mut Self {
        let to = self.at(x, top);
        self.ops.push_str(&format!("{to} l "));
        self
    }

    /// `curveTo(x1, top1, x2, top2, x, top)`: two handles, then the end.
    pub fn curve_to(&mut self, one: (f32, f32), two: (f32, f32), to: (f32, f32)) -> &mut Self {
        let points = [one, two, to].map(|(x, top)| self.at(x, top)).join(" ");
        self.ops.push_str(&format!("{points} c "));
        self
    }

    /// `close()`.
    pub fn close(&mut self) -> &mut Self {
        self.ops.push_str("h ");
        self
    }

    /// `circle(cx, cy, r)`.
    pub fn circle(&mut self, x: f32, y: f32, r: f32) -> &mut Self {
        let k = 0.5523 * r;
        self.move_to(x + r, y);
        self.curve_to((x + r, y + k), (x + k, y + r), (x, y + r));
        self.curve_to((x - k, y + r), (x - r, y + k), (x - r, y));
        self.curve_to((x - r, y - k), (x - k, y - r), (x, y - r));
        self.curve_to((x + k, y - r), (x + r, y - k), (x + r, y));
        self.close()
    }

    /// `polygon(points)`.
    pub fn polygon(&mut self, points: &[(f32, f32)]) -> &mut Self {
        for (i, (x, top)) in points.iter().enumerate() {
            if i == 0 {
                self.move_to(*x, *top);
            } else {
                self.line_to(*x, *top);
            }
        }
        self.close()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Link {
    x: f32,
    top: f32,
    w: f32,
    h: f32,
    to: To,
}

/// Where a link goes: to a page of the print, so far down it, or out of it.
#[derive(Debug, Clone, PartialEq)]
enum To {
    Page(PageId, f32),
    Web(String),
}

#[derive(Debug, Clone)]
struct PdfPage {
    width: f32,
    height: f32,
    ops: String,
    fonts: Vec<FontId>,
    images: Vec<usize>,
    alphas: Vec<i32>,
    links: Vec<Link>,
    /// The character spacing in force, which outlives a text object.
    spacing: f32,
}

/// `PdfDocument.Bookmark`.
#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    /// Its words.
    pub title: String,
    /// The page it opens.
    pub page: PageId,
    /// Where on it.
    pub top: f32,
    /// Those under it.
    pub children: Vec<Bookmark>,
}

/// `PdfDocument`.
#[derive(Clone, Default)]
pub struct PdfDocument {
    zlib: Option<Rc<dyn Zlib>>,
    title: String,
    author: String,
    pages: Vec<PdfPage>,
    fonts: Vec<PdfFont>,
    images: Vec<Rc<PdfImage>>,
    /// The bookmarks, in their order.
    pub bookmarks: Vec<Bookmark>,
}

/// A page being drawn on.
pub struct Page<'a> {
    doc: &'a mut PdfDocument,
    at: usize,
}

fn add<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}

impl Page<'_> {
    fn page(&mut self) -> &mut PdfPage {
        &mut self.doc.pages[self.at]
    }

    fn say(&mut self, ops: &str) {
        self.page().ops.push_str(ops);
    }

    fn up(&self, top: f32) -> f32 {
        self.height() - top
    }

    /// How tall it is.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.doc.pages[self.at].height
    }

    /// A rectangle's place and size, as an operator's operands.
    fn rect(&self, x: f32, top: f32, w: f32, h: f32) -> String {
        format!("{} {} {} {}", num(x), num(self.up(top + h)), num(w), num(h))
    }

    /// `link(x, top, w, h, target, targetTop)`.
    pub fn link(&mut self, (x, top, w, h): (f32, f32, f32, f32), target: PageId, target_top: f32) {
        self.page().links.push(Link { x, top, w, h, to: To::Page(target, target_top) });
    }

    /// A link out of the print, to an `https` address. Kotlin's prints have none (B1618).
    pub fn web(&mut self, (x, top, w, h): (f32, f32, f32, f32), url: &str) {
        self.page().links.push(Link { x, top, w, h, to: To::Web(url.to_string()) });
    }

    /// `fillRect(x, top, w, h, gray)`.
    pub fn fill_rect(&mut self, x: f32, top: f32, w: f32, h: f32, gray: f32) {
        let rect = self.rect(x, top, w, h);
        self.say(&format!("{} g {rect} re f\n", num(gray)));
    }

    /// `fillRgb(x, top, w, h, rgb)`.
    pub fn fill_rgb(&mut self, x: f32, top: f32, w: f32, h: f32, rgb: i32) {
        let part = |shift: i32| num(float(rgb >> shift & 0xff) / 255.0);
        let rect = self.rect(x, top, w, h);
        self.say(&format!("{} {} {} rg {rect} re f\n", part(16), part(8), part(0)));
    }

    /// `strokeRect(x, top, w, h, gray, line, dash)`: the line inside the rectangle.
    pub fn stroke_rect(&mut self, (x, top, w, h): (f32, f32, f32, f32), gray: f32, line: f32, dash: Option<f32>) {
        self.dashed(dash);
        let (left, foot) = (num(x + line / 2.0), num(self.up(top + h - line / 2.0)));
        let size = format!("{} {}", num(w - line), num(h - line));
        self.say(&format!("{} G {} w {left} {foot} {size} re S\n", num(gray), num(line)));
        self.undashed(dash);
    }

    /// `line(x1, top1, x2, top2, gray, width, dash)`.
    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), gray: f32, width: f32, dash: Option<f32>) {
        self.dashed(dash);
        let ends = [from, to].map(|(x, top)| format!("{} {}", num(x), num(self.up(top))));
        self.say(&format!("{} G {} w {} m {} l S\n", num(gray), num(width), ends[0], ends[1]));
        self.undashed(dash);
    }

    fn dashed(&mut self, dash: Option<f32>) {
        if let Some(d) = dash.map(num) {
            self.say(&format!("[{d} {d}] 0 d\n"));
        }
    }

    fn undashed(&mut self, dash: Option<f32>) {
        if dash.is_some() {
            self.say("[] 0 d\n");
        }
    }

    /// `path { … }`: a shape for this page, to build.
    #[must_use]
    pub fn path(&self) -> PdfPath {
        PdfPath::new(self.height())
    }

    /// `fill(path, gray)`.
    pub fn fill(&mut self, path: &PdfPath, gray: f32) {
        self.say(&format!("{} g {}f\n", num(gray), path.ops));
    }

    /// `stroke(path, gray, width, dash, cap, round)`.
    pub fn stroke(&mut self, path: &PdfPath, with: Stroke) {
        let Stroke { gray, width, dash, cap, round } = with;
        self.dashed(dash);
        let (cap_code, join) = (cap.code(), i32::from(round));
        self.say(&format!("{} G {} w {cap_code} J {join} j {}S\n", num(gray), num(width), path.ops));
        self.undashed(dash);
        if cap != LineCap::Butt || round {
            self.say("0 J 0 j\n");
        }
    }

    /// `fillStroke(path, fill, stroke, width)`.
    pub fn fill_stroke(&mut self, path: &PdfPath, fill: f32, stroke: f32, width: f32) {
        self.say(&format!("{} g {} G {} w {}B\n", num(fill), num(stroke), num(width), path.ops));
    }

    /// `clip(x, top, w, h) { … }`: only what falls in the box is drawn.
    pub fn clip(&mut self, x: f32, top: f32, w: f32, h: f32, draw: impl FnOnce(&mut Self)) {
        let spacing = self.open_clip(x, top, w, h);
        draw(self);
        self.close_kept(spacing);
    }

    /// `faded(alpha) { … }`: what is drawn is seen through.
    pub fn faded(&mut self, alpha: f32, draw: impl FnOnce(&mut Self)) {
        let spacing = self.open_faded(alpha);
        draw(self);
        self.close_kept(spacing);
    }

    /// A clip begins; the spacing [`Page::close_kept`] is to go back to.
    pub(crate) fn open_clip(&mut self, x: f32, top: f32, w: f32, h: f32) -> f32 {
        let rect = self.rect(x, top, w, h);
        self.say(&format!("q {rect} re W n\n"));
        self.page().spacing
    }

    /// A fade begins.
    pub(crate) fn open_faded(&mut self, alpha: f32) -> f32 {
        let percent = float_to_int(alpha * 100.0).clamp(0, 100);
        add(&mut self.page().alphas, percent);
        self.say(&format!("q /GA{percent} gs\n"));
        self.page().spacing
    }

    /// What was opened ends, the spacing with it.
    pub(crate) fn close_kept(&mut self, spacing: f32) {
        self.say("Q\n");
        self.page().spacing = spacing;
    }

    /// `text(font, size, x, baseline, text, gray, tracking)`.
    pub fn text(&mut self, font: FontId, size: f32, at: (f32, f32), text: &str, gray: f32, tracking: f32) {
        if text.is_empty() {
            return;
        }
        add(&mut self.page().fonts, font);
        let held = &mut self.doc.fonts[font.0];
        let mut hex = String::new();
        for cp in code_points(text) {
            let glyph = match held.metrics.glyph(cp) {
                0 => held.boxed(cp),
                glyph => glyph,
            };
            held.used.entry(glyph).or_insert(cp);
            hex.push_str(&hex4(glyph));
        }
        // Set whenever it changes: it is the page's state, not the text object's.
        #[allow(clippy::float_cmp)] // Kotlin's own comparison.
        let changed = tracking != self.page().spacing;
        let spacing = if changed { format!("{} Tc ", num(tracking)) } else { String::new() };
        self.page().spacing = tracking;
        let place = format!("{} {}", num(at.0), num(self.up(at.1)));
        let key = font.0 + 1;
        self.say(&format!("BT /F{key} {} Tf {spacing}{} g {place} Td <{hex}> Tj ET\n", num(size), num(gray)));
    }

    /// `image(image, x, top, w, h)`.
    pub fn image(&mut self, image: &Rc<PdfImage>, x: f32, top: f32, w: f32, h: f32) {
        let held = self.doc.images.iter().position(|i| Rc::ptr_eq(i, image));
        let at = held.unwrap_or_else(|| {
            self.doc.images.push(Rc::clone(image));
            self.doc.images.len() - 1
        });
        add(&mut self.page().images, at);
        let place = format!("{} 0 0 {} {} {}", num(w), num(h), num(x), num(self.up(top + h)));
        self.say(&format!("q {place} cm /Im{} Do Q\n", at + 1));
    }
}

/// `n.toString(16).padStart(4, '0')`.
fn hex4(n: i32) -> String {
    let digits = format!("{:x}", n.unsigned_abs());
    if n < 0 { format!("{:0>4}", format!("-{digits}")) } else { format!("{digits:0>4}") }
}

/// `pdfString(s)`: UTF-16 in hexadecimal, so any words are safe in the file.
fn pdf_string(s: &str) -> String {
    let units: Vec<String> = s.encode_utf16().map(|u| format!("{u:04x}")).collect();
    format!("<FEFF{}>", units.concat())
}

/// An address as a print has it: the letters an address may hold as they are, and every other byte by its number. So none closes the
/// string it stands in.
fn address(url: &str) -> String {
    let mut out = String::new();
    for b in url.bytes() {
        if b.is_ascii_graphic() && !matches!(b, b'(' | b')' | b'\\') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn utf16_hex(cp: i32) -> String {
    if cp < 0x1_0000 {
        return hex4(cp);
    }
    let v = cp - 0x1_0000;
    format!("{:x}{:x}", 0xd800 + (v >> 10), 0xdc00 + (v & 0x3ff))
}

/// A character for each glyph drawn, so the words can be copied and found.
fn to_unicode(font: &PdfFont) -> String {
    let mut out = concat!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n",
        "/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n",
        "/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n",
        "1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n"
    )
    .to_string();
    let used: Vec<(&i32, &i32)> = font.used.iter().collect();
    for chunk in used.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (glyph, cp) in chunk {
            out.push_str(&format!("<{}> <{}>\n", hex4(**glyph), utf16_hex(**cp)));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

/// The file being written, with where each object of it begins.
struct Out {
    bytes: Vec<u8>,
    offsets: BTreeMap<i32, usize>,
}

impl Out {
    fn raw(&mut self, b: &[u8]) {
        self.bytes.extend_from_slice(b);
    }

    fn obj(&mut self, id: i32, body: &str) {
        self.offsets.insert(id, self.bytes.len());
        self.raw(format!("{id} 0 obj\n{body}\nendobj\n").as_bytes());
    }

    fn stream(&mut self, id: i32, dict: &str, data: &[u8], zlib: Option<&dyn Zlib>) {
        self.offsets.insert(id, self.bytes.len());
        let packed = zlib.map(|z| z.deflate(data));
        let filter = if packed.is_some() { " /Filter /FlateDecode" } else { "" };
        let body = packed.as_deref().unwrap_or(data);
        self.raw(format!("{id} 0 obj\n<< {dict} /Length {}{filter} >>\nstream\n", body.len()).as_bytes());
        self.raw(body);
        self.raw(b"\nendstream\nendobj\n");
    }
}

/// A bookmark with its number and its children's.
struct Marked<'a> {
    mark: &'a Bookmark,
    id: i32,
    children: Vec<Marked<'a>>,
}

fn marked<'a>(list: &'a [Bookmark], next: &mut impl FnMut() -> i32) -> Vec<Marked<'a>> {
    let mut out = Vec::new();
    for mark in list {
        let id = next();
        out.push(Marked { mark, id, children: marked(&mark.children, next) });
    }
    out
}

fn count(list: &[Bookmark]) -> i32 {
    list.iter().map(|b| 1 + count(&b.children)).sum()
}

fn refs(ids: impl Iterator<Item = i32>) -> String {
    ids.map(|id| format!("{id} 0 R")).collect::<Vec<_>>().join(" ")
}

impl PdfDocument {
    /// `PdfDocument(zlib, title, author)`; with no `zlib` its streams are plain.
    #[must_use]
    pub fn new(zlib: Option<Rc<dyn Zlib>>, title: &str, author: &str) -> Self {
        Self { zlib, title: title.to_string(), author: author.to_string(), ..Self::default() }
    }

    /// `font(metrics)`.
    pub fn font(&mut self, metrics: Rc<TrueType>) -> FontId {
        self.fonts.push(PdfFont { metrics, used: BTreeMap::new(), lacks: Vec::new() });
        FontId(self.fonts.len() - 1)
    }

    /// `page(width, height)`.
    pub fn page(&mut self, width: f32, height: f32) -> PageId {
        self.pages.push(PdfPage {
            width,
            height,
            ops: String::new(),
            fonts: Vec::new(),
            images: Vec::new(),
            alphas: Vec::new(),
            links: Vec::new(),
            spacing: 0.0,
        });
        PageId(self.pages.len() - 1)
    }

    /// A page to draw on.
    pub fn draw_on(&mut self, page: PageId) -> Page<'_> {
        Page { doc: self, at: page.0 }
    }

    /// `pageCount`.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// `write()`: the file.
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let zlib = self.zlib.as_deref();
        let mut out = Out { bytes: Vec::new(), offsets: BTreeMap::new() };
        out.raw("%PDF-1.7\n%\u{e2}\u{e3}\u{cf}\u{d3}\n".as_bytes());
        // Every object is numbered before any is written, so they can name each other.
        let mut last = 0;
        let mut next = || {
            last += 1;
            last
        };
        let (catalog, tree, info) = (next(), next(), next());
        let page_ids: Vec<(i32, i32)> = self.pages.iter().map(|_| (next(), next())).collect();
        let font_ids: Vec<[i32; 5]> = self.fonts.iter().map(|_| [next(), next(), next(), next(), next()]).collect();
        let image_ids: Vec<i32> = self.images.iter().map(|_| next()).collect();
        let link_ids: Vec<Vec<i32>> = self.pages.iter().map(|p| p.links.iter().map(|_| next()).collect()).collect();
        let marks = marked(&self.bookmarks, &mut next);
        let outlines = if marks.is_empty() { 0 } else { next() };
        let map_ids: Vec<Option<i32>> = self.fonts.iter().map(|f| (!f.lacks.is_empty()).then(&mut next)).collect();
        let total = last + 1;

        let outline = if outlines > 0 { format!(" /Outlines {outlines} 0 R") } else { String::new() };
        out.obj(catalog, &format!("<< /Type /Catalog /Pages {tree} 0 R{outline} >>"));
        let kids = refs(page_ids.iter().map(|(page, _)| *page));
        out.obj(tree, &format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", self.pages.len()));
        let named = [&self.title, &self.author, "Neue Master Tool"].map(pdf_string);
        out.obj(info, &format!("<< /Title {} /Author {} /Producer {} >>", named[0], named[1], named[2]));
        for (i, page) in self.pages.iter().enumerate() {
            let (page_id, content) = page_ids[i];
            let spaced = |all: Vec<String>| all.join(" ");
            let fonts = spaced(page.fonts.iter().map(|f| format!("/F{} {} 0 R", f.0 + 1, font_ids[f.0][0])).collect());
            let images = spaced(page.images.iter().map(|at| format!("/Im{} {} 0 R", at + 1, image_ids[*at])).collect());
            let alpha = |a: &i32| {
                let share = kotlin::float_to_string(float(*a) / 100.0);
                format!("/GA{a} << /ca {share} /CA {share} >>")
            };
            let alphas = spaced(page.alphas.iter().map(alpha).collect());
            let links = &link_ids[i];
            let annots =
                if links.is_empty() { String::new() } else { format!(" /Annots [{}]", refs(links.iter().copied())) };
            let (w, h) = (kotlin::float_to_string(page.width), kotlin::float_to_string(page.height));
            out.obj(
                page_id,
                &format!(
                    "<< /Type /Page /Parent {tree} 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << {fonts} >> /XObject << {images} >> /ExtGState << {alphas} >> >> /Contents {content} 0 R{annots} >>"
                ),
            );
            out.stream(content, "", page.ops.as_bytes(), zlib);
        }
        for (i, font) in self.fonts.iter().enumerate() {
            write_font(&mut out, i + 1, font, (font_ids[i], map_ids[i]), zlib);
        }
        for (image, id) in self.images.iter().zip(&image_ids) {
            let dict = format!(
                "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8",
                image.width, image.height
            );
            match &image.data {
                Data::Jpeg(bytes) => out.stream(*id, &format!("{dict} /Filter /DCTDecode"), bytes, None),
                Data::Rgb(bytes) => out.stream(*id, &dict, bytes, zlib),
            }
        }
        let dest = |page: PageId, top: f32| {
            let id = page_ids[page.0].0;
            format!("[{id} 0 R /XYZ 0 {} null]", num(self.pages[page.0].height - top))
        };
        for (page, ids) in self.pages.iter().zip(&link_ids) {
            for (l, id) in page.links.iter().zip(ids) {
                let foot = page.height - l.top - l.h;
                let rect = [l.x, foot, l.x + l.w, foot + l.h].map(num).join(" ");
                let to = match &l.to {
                    To::Page(page, top) => format!("/Dest {}", dest(*page, *top)),
                    To::Web(url) => format!("/A << /S /URI /URI ({}) >>", address(url)),
                };
                out.obj(*id, &format!("<< /Type /Annot /Subtype /Link /Rect [{rect}] /Border [0 0 0] {to} >>"));
            }
        }
        if let (Some(first), Some(end)) = (marks.first(), marks.last()) {
            let (first, end, all) = (first.id, end.id, count(&self.bookmarks));
            out.obj(outlines, &format!("<< /Type /Outlines /First {first} 0 R /Last {end} 0 R /Count {all} >>"));
            write_marks(&mut out, &marks, outlines, &dest);
        }
        let xref = out.bytes.len();
        let mut tail = format!("xref\n0 {total}\n0000000000 65535 f \n");
        for id in 1..total {
            tail.push_str(&format!("{:010} 00000 n \n", out.offsets.get(&id).copied().unwrap_or(0)));
        }
        tail.push_str(&format!(
            "trailer\n<< /Size {total} /Root {catalog} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        ));
        out.raw(tail.as_bytes());
        out.bytes
    }
}

fn write_font(out: &mut Out, key: usize, font: &PdfFont, ids: ([i32; 5], Option<i32>), zlib: Option<&dyn Zlib>) {
    let ([type0, cid, descriptor, file, unicode], map) = ids;
    let m = &font.metrics;
    let name = format!("NMTF{key}+F{key}");
    out.obj(
        type0,
        &format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{cid} 0 R] /ToUnicode {unicode} 0 R >>"
        ),
    );
    let widths: Vec<String> =
        font.used.keys().map(|g| format!("{g} [{}]", m.advance1000(if *g < m.glyph_count { *g } else { 0 }))).collect();
    let glyphs = map.map_or_else(|| "/Identity".to_string(), |id| format!("{id} 0 R"));
    out.obj(
        cid,
        &format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /CIDToGIDMap {glyphs} /DW 500 /W [{}] >>",
            widths.join(" ")
        ),
    );
    let scale = 1000.0 / float(m.units_per_em);
    let scaled = |n: i32| float_to_int(float(n) * scale).to_string();
    out.obj(
        descriptor,
        &format!(
            "<< /Type /FontDescriptor /FontName /{name} /Flags {} /FontBBox [{}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {file} 0 R >>",
            i32::from(m.fixed_pitch) | 32,
            m.bbox.map(scaled).join(" "),
            kotlin::float_to_string(m.italic_angle),
            scaled(m.ascent),
            scaled(m.descent),
            scaled(m.cap_height)
        ),
    );
    out.stream(file, &format!("/Length1 {}", m.bytes.len()), &m.bytes, zlib);
    out.stream(unicode, "", to_unicode(font).as_bytes(), zlib);
    if let Some(id) = map {
        out.stream(id, "", &font.map(), zlib);
    }
}

fn write_marks(out: &mut Out, list: &[Marked], parent: i32, dest: &dyn Fn(PageId, f32) -> String) {
    for (i, m) in list.iter().enumerate() {
        let mut links = format!("/Parent {parent} 0 R");
        if let Some(before) = i.checked_sub(1).and_then(|k| list.get(k)) {
            links.push_str(&format!(" /Prev {} 0 R", before.id));
        }
        if let Some(after) = list.get(i + 1) {
            links.push_str(&format!(" /Next {} 0 R", after.id));
        }
        if let (Some(first), Some(last)) = (m.children.first(), m.children.last()) {
            let under = count(&m.mark.children);
            links.push_str(&format!(" /First {} 0 R /Last {} 0 R /Count -{under}", first.id, last.id));
        }
        let to = dest(m.mark.page, m.mark.top);
        out.obj(m.id, &format!("<< /Title {} {links} /Dest {to} >>", pdf_string(&m.mark.title)));
        write_marks(out, &m.children, m.id, dest);
    }
}
