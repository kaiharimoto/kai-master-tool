//! One made-up book with every kind of block (`fixtures/guide-forms/book.json`), as its print and its page have it: nothing
//! of it is drawn where nobody sees it. Every card is made up.

use std::path::Path;
use std::rc::Rc;

use neue_core::ai::report::book::book_charts;
use neue_core::ai::report::book::book_grid;
use neue_core::ai::report::book::guide_book::{self, Chart};
use neue_core::ai::report::book::ink::Op;
use neue_core::ai::report::book::pen::{BookType, Faces, Pen};
use neue_core::kotlinx;
use neue_core::pdf::true_type::TrueType;

fn font(name: &str) -> Rc<TrueType> {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/table/src/commonMain/composeResources/font");
    let bytes = std::fs::read(at.join(format!("{name}.ttf"))).expect("a font");
    Rc::new(TrueType::new(bytes).expect("a font that reads"))
}

fn family() -> BookType {
    let medium = font("guide_instrumentsans_medium");
    BookType {
        regular: font("guide_instrumentsans_regular"),
        bold: Rc::clone(&medium),
        medium,
        fallback_regular: Some(font("inter_regular")),
        fallback_medium: Some(font("inter_medium")),
    }
}

/// A browser refuses a box less than nothing high, and says so.
#[test]
fn a_bar_too_low_to_have_a_hollow_is_drawn_all_the_same() {
    let faces = Faces::of(&family());
    let chart: Chart = kotlinx::decode(r#"{"kind":"distribution"}"#, &guide_book::JSON).expect("a chart");
    let mut low = 0;
    for held in 1..=40 {
        let model = book_charts::model(&chart, 40, held, "", 3).expect("a chart");
        let pen = Pen::new(&faces, "", book_grid::PHONE);
        let drawn = pen.record(352.0, |p| book_charts::draw(p, &model, 0.0, 352.0));
        for op in drawn.flat() {
            if let Op::FillRect { area, .. } | Op::StrokeRect { area, .. } = op {
                assert!(area.w > 0.0 && area.h > 0.0, "{held} held: {area:?}");
                low += i32::from(area.h <= 1.5);
            }
        }
    }
    assert!(low > 20, "{low}");
}
