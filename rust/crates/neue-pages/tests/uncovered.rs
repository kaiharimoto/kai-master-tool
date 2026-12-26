//! What has the whole window goes before a deck another app opened is put on the builder (B1318), and nothing written goes with it.
#![cfg(target_os = "linux")]
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::window::Window;
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::imports;
use neue_pages::reader::page as reader;
use neue_pages::shell::{App, Dialog, PageId};

const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

/// A deck opened from another app, and whether the deck's first card is under a finger then.
fn opens(w: &mut Window) -> bool {
    w.hands.app.uncover();
    // The question of a deck nobody saved turns no page.
    assert!(!w.hands.app.covered());
    imports::document(&mut w.hands.app, "Marsh.ydk", "#main\n900000001\n");
    w.settled();
    w.settled();
    w.hands.shell.page() == PageId::Builder
        && !w.hands.app.covered()
        && w.hands.page.whole("card:main:0").is_some()
        && w.says("Marsh")
}

/// The page turned to puts away the newest of what covers it alone, as Back does.
#[test]
fn a_deck_another_app_opened_is_seen_whatever_covered_the_window() {
    let (mut w, _) = common::ai::open(PHONE);
    assert!(w.hands.app.covered(), "Ai has the whole screen of a phone");
    reader::open(&mut w.hands.app, Some("a"));
    w.settled();
    assert!(opens(&mut w), "under the guide, and that over Ai: {:?}", w.said());
    assert!(!hands::open(&w.hands.app));

    w.tap("pool:advanced");
    reader::open(&mut w.hands.app, Some("a"));
    w.settled();
    assert!(w.hands.app.covered(), "the guide, over the search studio");
    assert!(opens(&mut w), "under them: {:?}", w.said());
}

#[test]
fn a_dialog_over_the_guide_stays_with_what_is_written_in_it() {
    let mut w = Window::over(PHONE.0, PHONE.1, PHONE.2, PageId::Decks);
    reader::open(&mut w.hands.app, Some("a"));
    w.hands.app.open_dialog(Written);
    w.hands.app.uncover();
    assert!(w.hands.app.dialog_open());
    assert!(w.hands.app.close_dialog(), "what is written");
    assert!(w.hands.app.close_dialog(), "and the guide under it");
    assert!(!w.hands.app.close_dialog());
}

struct Written;

impl Dialog for Written {
    fn title(&self, _: &App) -> String {
        "Something being written".into()
    }
}
