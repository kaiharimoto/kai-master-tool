//! What the app's plain sheets share: three faces in one document, words set by them, and words cut to fit.

use std::rc::Rc;

use super::pdf_document::{FontId, Page, PdfDocument};
use super::true_type::TrueType;
use crate::ai::report::book::ink::{drop_last, room_for};
use crate::ai::units;

/// `GuideFonts`: a sheet's three faces.
#[derive(Debug, Clone)]
pub struct SheetFonts {
    /// The words'.
    pub regular: Rc<TrueType>,
    /// The bold one.
    pub bold: Rc<TrueType>,
    /// The figures'.
    pub mono: Rc<TrueType>,
}

/// Which of the three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Face {
    Regular,
    Bold,
    Mono,
}

/// The three embedded in one document, in this order.
pub(crate) struct Typeset {
    faces: [(FontId, Rc<TrueType>); 3],
}

impl Typeset {
    pub(crate) fn new(doc: &mut PdfDocument, fonts: &SheetFonts) -> Self {
        let mut held = |metrics: &Rc<TrueType>| (doc.font(Rc::clone(metrics)), Rc::clone(metrics));
        Self { faces: [held(&fonts.regular), held(&fonts.bold), held(&fonts.mono)] }
    }

    fn face(&self, face: Face) -> &(FontId, Rc<TrueType>) {
        &self.faces[match face {
            Face::Regular => 0,
            Face::Bold => 1,
            Face::Mono => 2,
        }]
    }

    pub(crate) fn width(&self, face: Face, text: &str, size: f32) -> f32 {
        self.face(face).1.width(text, size)
    }

    pub(crate) fn text(&self, page: &mut Page, face: Face, size: f32, at: (f32, f32), text: &str, gray: f32) {
        page.text(self.face(face).0, size, at, text, gray, 0.0);
    }

    /// Words ending at a place.
    pub(crate) fn right(&self, page: &mut Page, face: Face, size: f32, at: (f32, f32), text: &str, gray: f32) {
        self.text(page, face, size, (at.0 - self.width(face, text, size), at.1), text, gray);
    }

    /// `fit(text, font, size, width)`: cut with an ellipsis.
    pub(crate) fn fit(&self, text: &str, face: Face, size: f32, width: f32) -> String {
        let mut held = units(text);
        let Some(room) = room_for(&held, &|t| self.width(face, t, size), width) else { return text.to_string() };
        held.truncate(room);
        let mut cut = crate::ai::text_of(&held);
        while !held.is_empty() && self.width(face, &format!("{cut}\u{2026}"), size) > width {
            cut = drop_last(&mut held);
        }
        format!("{cut}\u{2026}")
    }
}
