//! `core/ai/report/book/BookHtml.kt`'s `SvgInk`: a drawing written out as SVG, the same marks the app and the PDF paint,
//! for a browser; and the pictures it uses, each once.
//!
//! Parity lane: `guide-export`.

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;

use super::book_visuals;
use super::guide_card_links::GuideCardLinks;
use super::ink::{Area, Drawing, Op, Seg, Shape, Weight, Words};
use super::pen::{self, Faces, INK, count};
use crate::kotlin;
use crate::layout::coerce;

/// `SvgInk.FAMILY`: the book's one family.
pub const FAMILY: &str = "BookSans";
/// `SvgInk.FALLBACK`: what the browser takes a character from when the family lacks it.
pub const FALLBACK: &str = "BookFallback";

/// `SvgInk.weight(w)`: the bold slot is Medium, and nothing in the guide is set at 700.
#[must_use]
pub fn weight(w: Weight) -> i32 {
    match w {
        Weight::Regular | Weight::Mono => 400,
        Weight::Medium | Weight::Bold => 500,
    }
}

/// `Float.roundToInt()`.
fn round(x: f32) -> i32 {
    i32::try_from(kotlin::round_to_long(f64::from(x)).clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or(0)
}

/// `SvgInk.gray(g)`: a grey level, 0 ink to 1 paper, as a colour.
#[must_use]
pub fn gray(g: f32) -> String {
    let h = format!("{:02x}", round(coerce(g, 0.0, 1.0) * 255.0));
    format!("#{h}{h}{h}")
}

/// `SvgInk.n(x)`: a number short: two places at most, no trailing zeros, never an exponent.
#[must_use]
pub fn n(x: f32) -> String {
    let r = round(x * 100.0);
    // Kotlin's `-r`, which leaves the least `Int` as it is.
    let a = if r < 0 { r.wrapping_neg() } else { r };
    let (whole, frac) = (a / 100, a % 100);
    let tail = match frac {
        0 => String::new(),
        f if f % 10 == 0 => format!(".{}", f / 10),
        f => format!(".{:0>2}", f.to_string()),
    };
    format!("{}{whole}{tail}", if r < 0 { "-" } else { "" })
}

/// `BookHtml.esc(s)`.
#[must_use]
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `BookHtml.attr(s)`.
#[must_use]
pub fn attr(s: &str) -> String {
    esc(s).replace('"', "&quot;")
}

/// `SvgInk.Pictures`: one offline picture per address, whether a fixed drawing or a reflowing paragraph uses it.
#[derive(Debug, Default)]
pub struct Library(RefCell<Vec<String>>);

impl Library {
    /// `id(href)`.
    pub fn id(&self, href: &str) -> String {
        let mut held = self.0.borrow_mut();
        let at = held.iter().position(|h| h == href).unwrap_or_else(|| {
            held.push(href.to_string());
            held.len() - 1
        });
        format!("p{}", at + 1)
    }

    /// `library()`: the pictures used, each once, as one hidden SVG of unit squares.
    #[must_use]
    pub fn html(&self) -> String {
        let held = self.0.borrow();
        if held.is_empty() {
            return String::new();
        }
        let mut out = concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0" "#,
            r#"style="position:absolute" aria-hidden="true"><defs>"#
        )
        .to_string();
        for (i, href) in held.iter().enumerate() {
            let _ = write!(
                out,
                r#"<image id="p{}" href="{}" width="1" height="1" preserveAspectRatio="none"/>"#,
                i + 1,
                attr(href)
            );
        }
        out + "</defs></svg>"
    }
}

/// A card's picture by its name, a `data:` address or a link.
pub type Href<'a> = &'a dyn Fn(&str) -> Option<String>;

/// `SvgInk.Writer`: writes drawings for one document, its clip paths numbered across the whole of it.
pub struct Writer<'a> {
    faces: &'a Faces,
    art: Href<'a>,
    hero: Href<'a>,
    back: Option<&'a str>,
    links: Option<&'a GuideCardLinks<'a>>,
    clips: Cell<i32>,
    fell_back: Cell<bool>,
    pictures: Library,
}

/// `x="…" y="…" width="…" height="…"`.
fn boxed(a: Area) -> String {
    format!(r#"x="{}" y="{}" width="{}" height="{}""#, n(a.x), n(a.top), n(a.w), n(a.h))
}

/// A clip and the group it holds, the group left open.
fn clip_open(id: i32, a: Area) -> String {
    format!(r#"<clipPath id="c{id}"><rect {}/></clipPath><g clip-path="url(#c{id})">"#, boxed(a))
}

fn filled(a: Area, colour: &str) -> String {
    format!(r#"<rect {} fill="{colour}"/>"#, boxed(a))
}

fn stroke(g: f32, width: f32, dash: Option<f32>, round: bool) -> String {
    let mut out = format!(r#" stroke="{}" stroke-width="{}""#, gray(g), n(width));
    if let Some(dash) = dash {
        let _ = write!(out, r#" stroke-dasharray="{} {}""#, n(dash), n(dash));
    }
    if round {
        out.push_str(r#" stroke-linecap="round" stroke-linejoin="round""#);
    }
    out
}

fn path(s: &Shape) -> String {
    let seg = |g: &Seg| match g {
        Seg::Move(x, y) => format!("M{} {}", n(*x), n(*y)),
        Seg::To(x, y) => format!("L{} {}", n(*x), n(*y)),
        Seg::Curve(all) => format!("C{}", all.map(n).join(" ")),
        Seg::Close => "Z".to_string(),
    };
    s.segs.iter().map(seg).collect::<Vec<_>>().join(" ")
}

impl<'a> Writer<'a> {
    /// `Writer(faces, art, hero, back, links)`.
    #[must_use]
    pub fn new(
        faces: &'a Faces,
        art: Href<'a>,
        hero: Href<'a>,
        back: Option<&'a str>,
        links: Option<&'a GuideCardLinks<'a>>,
    ) -> Self {
        let (clips, fell_back) = (Cell::new(0), Cell::new(false));
        Self { faces, art, hero, back, links, clips, fell_back, pictures: Library::default() }
    }

    /// `fellBack`: whether any words written needed the fallback family.
    #[must_use]
    pub fn fell_back(&self) -> bool {
        self.fell_back.get()
    }

    /// `indexed`: whether the names are links to their cards.
    #[must_use]
    pub fn indexed(&self) -> bool {
        self.links.is_some()
    }

    /// `library()`: the cards' details, then the pictures.
    #[must_use]
    pub fn library(&self) -> String {
        let picture = |name: &str| (self.art)(name).map(|href| self.pictures.id(&href)).unwrap_or_default();
        self.links.map(|l| l.catalog(&picture)).unwrap_or_default() + &self.pictures.html()
    }

    /// `svg(d, cls, interactive)`: names are links only in a drawing that is `interactive`.
    #[must_use]
    pub fn svg(&self, d: &Drawing, class: Option<&str>, interactive: bool) -> String {
        let class = class.map(|c| format!(r#" class="{c}""#)).unwrap_or_default();
        let (w, h) = (n(d.width), n(d.height));
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg"{class} viewBox="0 0 {w} {h}" width="{w}" height="{h}">"#
        );
        self.ops(&d.ops, self.links.filter(|_| interactive), &mut out);
        out + "</svg>"
    }

    fn ops(&self, list: &[Op], links: Option<&GuideCardLinks>, out: &mut String) {
        for op in list {
            let said = match op {
                Op::FillRect { area, gray: g } => filled(*area, &gray(*g)),
                Op::StrokeRect { area, gray: g, line, dash } => {
                    format!(r#"<rect {} fill="none"{}/>"#, boxed(*area), stroke(*g, *line, *dash, false))
                }
                Op::Line { from, to, gray: g, width, dash } => format!(
                    r#"<line x1="{}" y1="{}" x2="{}" y2="{}"{}/>"#,
                    n(from.0),
                    n(from.1),
                    n(to.0),
                    n(to.1),
                    stroke(*g, *width, *dash, false)
                ),
                Op::Fill { shape, gray: g } => format!(r#"<path d="{}" fill="{}"/>"#, path(shape), gray(*g)),
                Op::Stroke { shape, gray: g, width, dash, round } => {
                    format!(r#"<path d="{}" fill="none"{}/>"#, path(shape), stroke(*g, *width, *dash, *round))
                }
                Op::Text(t) => self.text(t, links),
                Op::Card { name, area } => wrapped(links, name, &self.card(name, *area, links)),
                Op::Artwork { name, area } => wrapped(links, name, &self.artwork(name, *area)),
                Op::Back(area) => match self.back {
                    Some(back) => self.image(back, *area),
                    None => filled(*area, &gray(0.2)),
                },
                Op::FillRgb { area, rgb } => filled(*area, &book_visuals::hex(*rgb)),
                // A visual's role as a custom property of the page, its light step the fallback.
                Op::Paint { area, role } => {
                    let light = book_visuals::hex(book_visuals::light(role));
                    filled(*area, &format!("var(--v-{role},{light})"))
                }
                Op::Clip { area, ops } => {
                    self.clips.set(self.clips.get() + 1);
                    out.push_str(&clip_open(self.clips.get(), *area));
                    self.ops(ops, links, out);
                    "</g>".to_string()
                }
                Op::Faded { alpha, ops } => {
                    let _ = write!(out, r#"<g opacity="{}">"#, n(*alpha));
                    self.ops(ops, links, out);
                    "</g>".to_string()
                }
                Op::Group { kind, ops } => {
                    let _ = write!(out, r#"<g class="{kind}">"#);
                    self.ops(ops, links, out);
                    "</g>".to_string()
                }
                Op::Tag { .. } => String::new(),
            };
            out.push_str(&said);
        }
    }

    fn text(&self, t: &Words, links: Option<&GuideCardLinks>) -> String {
        if self.faces.by_weight(t.weight).runs(&t.text).iter().any(|r| r.fallback) {
            self.fell_back.set(true);
        }
        let tracking =
            if t.tracking == 0.0 { String::new() } else { format!(r#" letter-spacing="{}""#, n(t.tracking)) };
        format!(
            r#"<text x="{}" y="{}" font-family="{FAMILY}, {FALLBACK}" font-weight="{}" font-size="{}"{tracking} fill="{}" xml:space="preserve">{}</text>"#,
            n(t.x),
            n(t.baseline),
            weight(t.weight),
            n(t.size),
            gray(t.gray),
            links.map_or_else(|| esc(&t.text), |l| l.words(&t.text, true))
        )
    }

    /// A card's picture filling its box; with none, a pale box with its name, as the PDF draws it.
    fn card(&self, name: &str, a: Area, links: Option<&GuideCardLinks>) -> String {
        if let Some(picture) = (self.art)(name) {
            return self.image(&picture, a);
        }
        let mut out = filled(a, &gray(0.95));
        let medium = &self.faces.medium;
        let said = pen::placeholder(name, &|t| medium.width(t, pen::PLACEHOLDER, 0.0), a.w, a.h);
        for (i, line) in said.iter().enumerate() {
            let words = Words {
                weight: Weight::Medium,
                size: pen::PLACEHOLDER,
                x: a.x + 3.0,
                baseline: a.top + 13.0 + count(i) * 16.0,
                text: line.clone(),
                gray: INK,
                tracking: 0.0,
            };
            out.push_str(&self.text(&words, links));
        }
        out
    }

    /// A card's art alone, cropped to cover its box, as the PDF crops it.
    fn artwork(&self, name: &str, a: Area) -> String {
        let Some(picture) = (self.hero)(name).or_else(|| (self.art)(name)) else { return filled(a, &gray(0.95)) };
        self.clips.set(self.clips.get() + 1);
        format!("{}{}</g>", clip_open(self.clips.get(), a), self.image(&picture, pen::cover_art(a)))
    }

    /// A picture in its box: a use of its one copy in the library, moved and scaled there.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names.
    fn image(&self, href: &str, a: Area) -> String {
        let id = self.pictures.id(href);
        let (x, y, w, h) = (n(a.x), n(a.top), n(a.w), n(a.h));
        format!(r##"<use href="#{id}" transform="translate({x} {y}) scale({w} {h})"/>"##)
    }
}

/// A drawing's card, a link to it where names are links.
fn wrapped(links: Option<&GuideCardLinks>, name: &str, html: &str) -> String {
    links.map_or_else(|| html.to_string(), |l| l.wrap(name, html, "g"))
}

/// `pct(v, of)`: a share of a drawing's side.
pub(super) fn share(v: f32, of: f32) -> String {
    if of <= 0.0 { "0".to_string() } else { format!("{}%", n(v / of * 100.0)) }
}
