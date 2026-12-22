//! `core/ai/report/book/Ink.kt`'s `PdfInk`: a drawing painted on a PDF's page, and what two books printed share, the
//! family embedded once and the pictures by name.
//!
//! Parity lane: `guide-export`.

use std::rc::Rc;

use super::book_visuals;
use super::ink::{Area, Drawing, Op, Painter, Seg, Shape, Weight, Words, characters};
use super::pen::{self, BookType, Faces, INK, count};
use crate::pdf::pdf_document::{FontId, LineCap, PageId, PdfDocument, PdfImage, PdfPath, Stroke};
use crate::ydk::deck_qr::Zlib;

/// A card's picture by its name.
pub type Picture<'a> = &'a dyn Fn(&str) -> Option<Rc<PdfImage>>;

/// The pictures a book is printed with.
#[derive(Clone)]
pub struct Pictures<'a> {
    /// A card's print.
    pub art: Picture<'a>,
    /// The larger one its square art is cut from.
    pub hero: Picture<'a>,
    /// The card back, one picture however often it is drawn.
    pub back: Option<Rc<PdfImage>>,
}

/// No pictures: every card its name in a pale box.
pub const NO_PICTURES: Pictures<'static> = Pictures { art: &|_| None, hero: &|_| None, back: None };

/// The document being printed, its fonts and its pictures.
pub(super) struct Press<'a> {
    /// The document.
    pub pdf: PdfDocument,
    regular: FontId,
    medium: FontId,
    faces: &'a Faces,
    pictures: &'a Pictures<'a>,
    fallbacks: Vec<(Weight, FontId)>,
    /// Whether one file standing for both fallbacks is embedded once (`BookPdf`) or once a weight (`BookSlides`).
    once: bool,
}

/// What a pale box stands in for a picture with.
const NO_ART: f32 = 0.95;
/// What stands in for the card back.
const NO_BACK: f32 = 0.2;

/// The weight a face is embedded as: two files hold the family.
fn file_of(weight: Weight) -> Weight {
    if matches!(weight, Weight::Regular | Weight::Mono) { Weight::Regular } else { Weight::Medium }
}

impl<'a> Press<'a> {
    pub fn new(
        family: &BookType,
        faces: &'a Faces,
        pictures: &'a Pictures<'a>,
        zlib: Option<Rc<dyn Zlib>>,
        title: &str,
        once: bool,
    ) -> Self {
        let mut pdf = PdfDocument::new(zlib, title, "Neue Master Tool");
        let regular = pdf.font(Rc::clone(&family.regular));
        let medium = pdf.font(Rc::clone(&family.medium));
        Self { pdf, regular, medium, faces, pictures, fallbacks: Vec::new(), once }
    }

    /// `drawing.paint(ink, faces, dx, dy)` on a page.
    pub fn paint(&mut self, page: PageId, d: &Drawing, dx: f32, dy: f32) {
        d.paint(&mut PdfInk { press: self, page, kept: Vec::new() }, dx, dy);
    }

    fn primary(&self, weight: Weight) -> FontId {
        if file_of(weight) == Weight::Regular { self.regular } else { self.medium }
    }

    /// The fallback's font for a weight, embedded the first time a document needs it.
    fn fallback(&mut self, weight: Weight) -> Option<FontId> {
        let file = file_of(weight);
        let metrics = self.faces.by_weight(file).fallback.as_ref()?;
        let other = if file == Weight::Regular { Weight::Medium } else { Weight::Regular };
        let same = self.faces.by_weight(other).fallback.as_ref().is_some_and(|m| Rc::ptr_eq(m, metrics));
        let held = |of: Weight| self.fallbacks.iter().find(|(w, _)| *w == of).map(|(_, font)| *font);
        if let Some(font) = held(file).or_else(|| held(other).filter(|_| self.once && same)) {
            return Some(font);
        }
        let font = self.pdf.font(Rc::clone(metrics));
        self.fallbacks.push((file, font));
        Some(font)
    }
}

/// `PdfInk`.
struct PdfInk<'p, 'a> {
    press: &'p mut Press<'a>,
    page: PageId,
    /// The spacing to go back to as each clip or fade ends, none for a group.
    kept: Vec<Option<f32>>,
}

fn path_of(mut path: PdfPath, shape: &Shape) -> PdfPath {
    for g in &shape.segs {
        match *g {
            Seg::Move(x, y) => path.move_to(x, y),
            Seg::To(x, y) => path.line_to(x, y),
            Seg::Curve(at) => path.curve_to((at[0], at[1]), (at[2], at[3]), (at[4], at[5])),
            Seg::Close => path.close(),
        };
    }
    path
}

impl PdfInk<'_, '_> {
    fn image(&mut self, picture: &Rc<PdfImage>, a: Area) {
        self.press.pdf.draw_on(self.page).image(picture, a.x, a.top, a.w, a.h);
    }

    fn pale(&mut self, a: Area, gray: f32) {
        self.press.pdf.draw_on(self.page).fill_rect(a.x, a.top, a.w, a.h, gray);
    }

    /// Words in the face's family, a run in the fallback for each character the family lacks.
    fn text(&mut self, t: &Words) {
        let face = self.press.faces.by_weight(t.weight);
        let primary = self.press.primary(t.weight);
        let mut at = t.x;
        for run in face.runs(&t.text) {
            let font = if run.fallback { self.press.fallback(t.weight).unwrap_or(primary) } else { primary };
            let mut page = self.press.pdf.draw_on(self.page);
            page.text(font, t.size, (at, t.baseline), &run.text, t.gray, t.tracking);
            at += face.font(&run).width(&run.text, t.size) + t.tracking * characters(&run.text);
        }
    }

    fn card(&mut self, name: &str, a: Area) {
        if let Some(picture) = (self.press.pictures.art)(name) {
            return self.image(&picture, a);
        }
        self.pale(a, NO_ART);
        let metrics = &self.press.faces.medium.metrics;
        let lines = pen::placeholder(name, &|t| metrics.width(t, pen::PLACEHOLDER), a.w, a.h);
        let medium = self.press.medium;
        for (i, line) in lines.iter().enumerate() {
            let at = (a.x + 3.0, a.top + 13.0 + count(i) * 16.0);
            self.press.pdf.draw_on(self.page).text(medium, pen::PLACEHOLDER, at, line, INK, 0.0);
        }
    }

    fn artwork(&mut self, name: &str, a: Area) {
        let pictures = self.press.pictures;
        let Some(picture) = (pictures.hero)(name).or_else(|| (pictures.art)(name)) else {
            return self.pale(a, NO_ART);
        };
        let whole = pen::cover_art(a);
        self.press.pdf.draw_on(self.page).clip(a.x, a.top, a.w, a.h, |page| {
            page.image(&picture, whole.x, whole.top, whole.w, whole.h);
        });
    }
}

impl Painter for PdfInk<'_, '_> {
    fn paint(&mut self, op: Op) {
        let mut page = self.press.pdf.draw_on(self.page);
        match op {
            Op::FillRect { area: a, gray } => page.fill_rect(a.x, a.top, a.w, a.h, gray),
            Op::StrokeRect { area: a, gray, line, dash } => page.stroke_rect((a.x, a.top, a.w, a.h), gray, line, dash),
            Op::Line { from, to, gray, width, dash } => page.line(from, to, gray, width, dash),
            Op::Fill { shape, gray } => {
                let path = path_of(page.path(), &shape);
                page.fill(&path, gray);
            }
            Op::Stroke { shape, gray, width, dash, round } => {
                let path = path_of(page.path(), &shape);
                let cap = if round { LineCap::Round } else { LineCap::Butt };
                page.stroke(&path, Stroke { gray, width, dash, cap, round });
            }
            Op::FillRgb { area: a, rgb } => page.fill_rgb(a.x, a.top, a.w, a.h, rgb),
            // A visual's role in its light step: the PDF is printed, or read on white.
            Op::Paint { area: a, role } => page.fill_rgb(a.x, a.top, a.w, a.h, book_visuals::light(&role)),
            Op::Text(t) => self.text(&t),
            Op::Card { name, area } => self.card(&name, area),
            Op::Artwork { name, area } => self.artwork(&name, area),
            Op::Back(area) => match self.press.pictures.back.clone() {
                Some(back) => self.image(&back, area),
                None => self.pale(area, NO_BACK),
            },
            Op::Tag { .. } | Op::Group { .. } | Op::Clip { .. } | Op::Faded { .. } => {}
        }
    }

    fn open(&mut self, op: &Op, area: Option<Area>) {
        let mut page = self.press.pdf.draw_on(self.page);
        self.kept.push(match (op, area) {
            (Op::Clip { .. }, Some(a)) => Some(page.open_clip(a.x, a.top, a.w, a.h)),
            (Op::Faded { alpha, .. }, _) => Some(page.open_faded(*alpha)),
            _ => None,
        });
    }

    fn close(&mut self, _: &Op) {
        if let Some(Some(spacing)) = self.kept.pop() {
            self.press.pdf.draw_on(self.page).close_kept(spacing);
        }
    }
}
