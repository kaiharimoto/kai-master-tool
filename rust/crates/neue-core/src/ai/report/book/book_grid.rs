//! `core/ai/report/book/BookGrid.kt`: the guide's grid (`docs/guide/FORMAT.md` §2): columns and lines, three sizes of one
//! family. Lines and columns are counted from 1.
//!
//! Parity lane: `guide-ink`.

use super::ink::Weight;
use crate::layout::{float, float_to_int};

/// `BookGrid.Type`: one size and the leading it is set with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Type {
    /// Its size.
    pub size: f32,
    /// From one line to the next.
    pub lead: f32,
    /// The weight it is always set in.
    pub weight: Weight,
    /// What a wrapped line takes.
    pub wrap_lead: f32,
}

/// `BookGrid.Scale`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    /// A label.
    pub label: Type,
    /// The words read.
    pub body: Type,
    /// A page's subject, figure or number.
    pub big: Type,
}

/// `BookGrid`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BookGrid {
    /// Its name.
    pub name: &'static str,
    /// The page's width.
    pub width: f32,
    /// Its height.
    pub height: f32,
    /// How many columns.
    pub columns: i32,
    /// One column's width.
    pub column: f32,
    /// Between two.
    pub gutter: f32,
    /// Left and right.
    pub margin: f32,
    /// Line 1's top.
    pub top: f32,
    /// How many lines a page holds.
    pub lines: i32,
    /// Where the running head stands.
    pub head_line: f32,
    /// Where the folio stands, when it is not in the head.
    pub folio_line: Option<f32>,
    /// A field's lines.
    pub field_lines: i32,
    /// Its sizes.
    pub scale: Scale,
}

/// `BookGrid.LINE`.
pub const LINE: f32 = 24.0;
/// `BookGrid.MARGIN_FROM`: the wide desk's first margin column.
pub const MARGIN_FROM: i32 = 7;
/// `BookGrid.BIG_TRACKING`.
pub const BIG_TRACKING: f32 = -0.01;

const THREE: Scale = Scale {
    label: Type { size: 12.0, lead: 24.0, weight: Weight::Medium, wrap_lead: 16.0 },
    body: Type { size: 16.0, lead: 24.0, weight: Weight::Regular, wrap_lead: 24.0 },
    big: Type { size: 24.0, lead: 32.0, weight: Weight::Regular, wrap_lead: 32.0 },
};

/// `BookGrid.PHONE`: the PDF's page and the phone's scroll.
pub const PHONE: BookGrid = BookGrid {
    name: "phone",
    width: 400.0,
    height: 866.0,
    columns: 6,
    column: 52.0,
    gutter: 8.0,
    margin: 24.0,
    top: 72.0,
    lines: 29,
    head_line: 24.0,
    folio_line: None,
    field_lines: 4,
    scale: THREE,
};

/// `BookGrid.SLIDES`.
pub const SLIDES: BookGrid = BookGrid {
    name: "slides",
    width: 1280.0,
    height: 720.0,
    columns: 10,
    column: 104.0,
    gutter: 16.0,
    margin: 48.0,
    top: 96.0,
    lines: 23,
    head_line: 48.0,
    folio_line: Some(672.0),
    field_lines: 7,
    scale: THREE,
};

/// `BookGrid.DESK`: the scroll at a desk.
pub const DESK: BookGrid =
    BookGrid { name: "desk", width: 800.0, column: 104.0, gutter: 16.0, margin: 48.0, field_lines: 9, ..PHONE };

/// `BookGrid.WIDE`: the wide desk's.
pub const WIDE: BookGrid = BookGrid { name: "wide", width: 1280.0, columns: 10, ..DESK };

/// `BookGrid.MARGIN`: the wide desk's margin, on four columns of its own.
pub const MARGIN: BookGrid = BookGrid { name: "margin", width: 560.0, columns: 4, ..DESK };

impl BookGrid {
    /// `line`.
    #[must_use]
    pub fn line(&self) -> f32 {
        self.scale.body.lead
    }

    /// `content`: between the margins.
    #[must_use]
    pub fn between_margins(&self) -> f32 {
        self.width - 2.0 * self.margin
    }

    /// `span(n)`: `n` columns and the gutters between them.
    #[must_use]
    pub fn span(&self, n: i32) -> f32 {
        float(n) * self.column + float(n - 1) * self.gutter
    }

    /// `x(n)`: a column's left on the page.
    #[must_use]
    pub fn x(&self, n: i32) -> f32 {
        self.margin + self.col(n)
    }

    /// `col(n)`: a column's left in a block's own drawing.
    #[must_use]
    pub fn col(&self, n: i32) -> f32 {
        float(n - 1) * (self.column + self.gutter)
    }

    /// `lineY(n)`.
    #[must_use]
    pub fn line_y(&self, n: i32) -> f32 {
        self.top + float(n - 1) * self.line()
    }

    /// `nextField(n)`: the line the next field starts on, `n` itself when it starts one.
    #[must_use]
    pub fn next_field(&self, n: i32) -> i32 {
        let step = self.field_lines + 1;
        if (n - 1) % step == 0 { n } else { ((n - 1) / step + 1) * step + 1 }
    }

    /// `linesOf(h)`: the lines a height takes.
    #[must_use]
    pub fn lines_of(&self, h: f32) -> i32 {
        float_to_int((h / self.line() - 1e-3).ceil()).max(0)
    }
}

/// `BookGrid.cardHeight(w)`.
#[must_use]
pub fn card_height(w: f32) -> f32 {
    w * super::pen::CARD
}
