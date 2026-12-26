//! `ReaderLayout.kt`: the reading layout, worked out from the room the reader has. Every size is in dp, apart from the
//! cover's and the printed page's.

use neue_core::ai::report::book::book_flow::{Reading, Scroll};
use neue_core::ai::report::book::book_grid::{self, BookGrid, Scale, Type};
use neue_core::ai::report::book::ink::Weight;

const TYPE: f32 = 17.0;
const SPACE: f32 = 54.0;

/// What the reader's bar has room for (`GuideBar`): the words it can do without go first, and what goes is in Guide tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Each of the bar's words, there or not.
pub struct GuideBar {
    /// No title, and neither Suggest nor Publish.
    pub compact: bool,
    /// No Update either.
    pub short: bool,
    /// Edit, or Done while it is written in.
    pub edit: bool,
    /// Which chapter of how many.
    pub count: bool,
    /// The way back from a reference.
    pub back: bool,
    /// Update.
    pub update: bool,
    /// Contents.
    pub contents: bool,
}

/// What the guide is, for the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told {
    /// Whether Update has something to say.
    pub stale: bool,
    /// Whether a reference was followed.
    pub followed: bool,
    /// Whether it is written in by hand.
    pub authoring: bool,
}

/// `guideBar(width, letters, …)`: for a window `width` dp wide, whose words are set `letters` times their size. Each sum is the
/// paper round the words, which stays as it is, and the words' own width, which grows.
pub fn guide_bar(width: f32, letters: f32, told: Told) -> GuideBar {
    let holds = |paper: f32, words: f32| width >= paper + words * letters.max(1.0);
    let mark = if told.stale { 16.0 } else { 0.0 };
    let compact = !(width >= 620.0 && holds(292.0, 312.0 + mark));
    let short = !(width >= 410.0 && holds(125.0, 245.0));
    let (round, back) = if told.followed { (17.0, 35.0) } else { (0.0, 0.0) };
    GuideBar {
        compact,
        short,
        count: !told.followed && width >= 350.0 && holds(106.0, 194.0 + mark),
        back: !short || holds(110.0, if told.authoring { 108.0 } else { 135.0 } + mark),
        // On the narrowest there is room for one of the two: changing a line comes before having it all brought up to date.
        edit: !short || told.authoring || holds(106.0 + round, 150.0 + mark + back),
        update: !short,
        contents: !short || !told.authoring || holds(110.0 + round, 133.0 + mark + back),
    }
}

/// `ReaderLayout(viewport)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReaderLayout {
    /// How wide the room is.
    pub viewport: f32,
    /// Contents beside the page.
    pub desktop: bool,
    /// From the edge to the first thing.
    pub edge: f32,
    /// The contents' width beside the page.
    pub rail: f32,
    /// Between the columns.
    pub gutter: f32,
    /// The margin's width.
    pub side: f32,
    /// How far the column stands right of the middle, for the contents beside it.
    pub shift: f32,
    /// The words' width.
    pub words: f32,
    /// The words, the gutter and the margin.
    pub column: f32,
    /// The preview sheet's width.
    pub preview_width: f32,
    /// How far the column stands from the middle beside a sheet.
    pub preview_shift: f32,
    /// How many dp a point is.
    pub scale: f32,
    /// What the words are laid on.
    pub grid: BookGrid,
    /// How the scroll lays the book out.
    pub scroll: Scroll,
}

fn grid(desktop: bool, width: f32, columns: i32, note: bool) -> BookGrid {
    let base = if desktop { book_grid::DESK } else { book_grid::PHONE };
    let gap = if width >= 560.0 { 16.0 } else { 8.0 };
    let size = if note { TYPE * 0.85 } else { TYPE };
    let lead = size * if note { 1.45 } else { 1.55 };
    BookGrid {
        width,
        margin: 0.0,
        columns,
        column: (width - (columns - 1) as f32 * gap) / columns as f32,
        gutter: gap,
        scale: Scale {
            body: Type { size, lead, weight: Weight::Regular, wrap_lead: lead },
            label: Type { size: 14.0, lead, weight: Weight::Medium, wrap_lead: 19.0 },
            ..base.scale
        },
        ..base
    }
}

impl ReaderLayout {
    /// The layout in a room `viewport` dp wide.
    pub fn new(viewport: f32) -> Self {
        let desktop = viewport > 840.0;
        let edge = viewport * if desktop { 0.03 } else { 0.05 };
        let (rail, gutter) = if desktop { (viewport * 0.20, viewport * 0.02) } else { (0.0, 0.0) };
        let side = match () {
            () if !desktop => 0.0,
            () if viewport <= 1050.0 => viewport * 0.19,
            () => (viewport * 0.18).clamp(155.0, 350.0),
        };
        let words = (viewport - 2.0 * edge - rail - 2.0 * gutter - side).clamp(280.0, 36.0 * TYPE);
        let column = words + gutter + side;
        // The preview borrows the rail's and the margin's room, never the paragraph's.
        let preview_width =
            if desktop { 680.0_f32.min(viewport * 0.46).min(viewport - words - 2.0 * edge) } else { viewport };
        let preview_shift = (viewport - preview_width - column.min(viewport - preview_width - 2.0 * edge)) / 2.0
            - (viewport - column) / 2.0;
        Self {
            viewport,
            desktop,
            edge,
            rail,
            gutter,
            side,
            shift: f32::midpoint(rail, gutter),
            words,
            column,
            preview_width,
            preview_shift,
            scale: ((viewport - 2.0 * edge) / column).clamp(0.5, 1.0),
            grid: grid(desktop, words, 6, false),
            scroll: Scroll {
                body: 1,
                hang: false,
                wide: desktop.then(|| grid(desktop, column, 10, false)),
                margin: None,
                reading: Some(Reading {
                    spacing: SPACE,
                    heading: TYPE * if desktop { 2.4 } else { 1.9 },
                    annotation: desktop.then(|| grid(desktop, side, 4, true)),
                    card_width: (viewport * 0.12).clamp(130.0, 220.0),
                }),
            },
        }
    }

    /// `gap(lines)`: the flow says gaps by role; a new section has more air than the paragraphs in it.
    pub fn gap(&self, lines: i32) -> f32 {
        match lines {
            0 => 0.0,
            1 => SPACE * 0.64,
            2 => SPACE,
            3 => SPACE * 1.58,
            _ => SPACE * 2.3,
        }
    }
}

/// The cover's grid in `room` dp, and how the scroll lays it out: the wide one is a custom home's.
pub fn cover_grid(room: f32, home: bool) -> (BookGrid, Scroll) {
    if home && room >= book_grid::WIDE.width {
        (book_grid::WIDE, Scroll::DESK)
    } else if room >= book_grid::DESK.width {
        (book_grid::DESK, Scroll::DESK)
    } else {
        (book_grid::PHONE, Scroll::PHONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_room_has_contents_and_a_margin_and_a_narrow_one_has_neither() {
        let wide = ReaderLayout::new(1920.0);
        assert_eq!((wide.desktop, wide.words, wide.side), (true, 612.0, 345.6));
        assert!((wide.column - 996.0).abs() < 0.01);
        assert!((wide.preview_width - 680.0).abs() < 0.01 && (wide.scale - 1.0).abs() < 0.001);
        let edge = ReaderLayout::new(840.0);
        assert_eq!((edge.desktop, edge.rail, edge.gutter, edge.side, edge.shift), (false, 0.0, 0.0, 0.0, 0.0));
        assert_eq!((edge.words, edge.preview_width), (612.0, 840.0));
        assert!(ReaderLayout::new(840.5).desktop);
        // The words never go under 280, and the whole is drawn smaller then.
        let small = ReaderLayout::new(280.0);
        assert_eq!((small.words, small.scale), (280.0, 0.9));
        assert!(small.scroll.wide.is_none() && small.scroll.reading.is_some_and(|r| r.annotation.is_none()));
        assert_eq!((ReaderLayout::new(1050.0).side, wide.scroll.reading.map(|r| r.card_width)), (199.5, Some(220.0)));
    }

    #[test]
    fn a_gap_grows_with_what_it_parts() {
        let lay = ReaderLayout::new(400.0);
        for (lines, gap) in [0.0, 34.56, 54.0, 85.32, 124.2, 124.2].into_iter().enumerate() {
            let said = lay.gap(i32::try_from(lines).expect("few"));
            assert!((said - gap).abs() < 0.01, "{lines}: {said}");
        }
    }

    #[test]
    fn a_cover_is_wide_only_for_a_home_of_its_own() {
        assert_eq!(
            [(1280.0, true), (1280.0, false), (800.0, true), (799.0, true)].map(|(r, h)| cover_grid(r, h).0.name),
            ["wide", "desk", "desk", "phone"]
        );
    }
}
