//! The Present page, its editor, its show and the presenter's view against the studio's (`fixtures/ui/present/`): each shot's
//! whole window and every word of it, within the bounds the frame's are held to. The slides themselves are held closer by
//! `tests/present_slides.rs`. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use common::compare;
use common::decks::shots_of;
use neue_pages::desk::Input;
use neue_pages::menus::Ask;

/// The shots the studio has yet to draw; one drawn since fails until its name is taken off.
const NOT_DRAWN: &[&str] = &[];

#[test]
fn the_studio_has_drawn_every_shot() {
    let undrawn = shots_of("present").into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name);
    assert_eq!(undrawn.collect::<Vec<_>>(), NOT_DRAWN);
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let wrong: Vec<String> = shots_of("present").iter().flat_map(compare::window).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shot_of_the_list_is_a_state_of_its_own() {
    let mut seen = BTreeSet::new();
    for shot in shots_of("present") {
        assert!(seen.insert(shot.scene().framed.drawn().sha256()), "{} is drawn as another is", shot.name);
    }
}

/// Kotlin's own PDF of this talk has eleven pages of 960 points by 540. Laid beside it (`NEUE_SHOTS_OUT=<folder>` writes ours
/// there), the pages without cards are the same to the point, and so are the others but for the few cards whose pictures came
/// out of Coil's cache decoded at another size.
#[test]
fn the_studios_talk_is_written_out_a_page_a_slide() {
    let shot = shots_of("present").into_iter().find(|shot| shot.name == "builds").expect("the first slide's");
    let mut framed = shot.scene().framed;
    framed.press("present:bar:export");
    framed.press("menu:export:pdf");
    let until = Instant::now() + Duration::from_mins(1);
    let mut clock = 10_000;
    while framed.app.asked.is_empty() {
        assert!(Instant::now() < until, "never written");
        clock += 16;
        framed.dispatch_at(Input::Tick, clock);
        std::thread::sleep(Duration::from_millis(2));
    }
    let Some(Ask::KeepDocument { name, bytes, .. }) = framed.app.asked.pop() else { panic!("a document") };
    if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
        std::fs::write(std::path::Path::new(&out).join(&name), &bytes).expect("written");
    }
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!((name.as_str(), text.matches("/Type /Page ").count()), ("deck deck profile.pdf", 11));
    assert_eq!(text.matches("/MediaBox [0 0 960.0 540.0]").count(), 11);
}
