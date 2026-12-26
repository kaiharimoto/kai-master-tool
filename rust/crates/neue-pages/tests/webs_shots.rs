//! The Format, Siding and Prep pages and the rules a deck is judged by, against the studio's (`fixtures/ui/format/`,
//! `siding/`, `prep/`, `rules/` and `shootout/`): each shot's whole window and every word of it, within the bounds the frame's are held
//! to. What of a window is judged, where that is not the whole of it, is said by [`common::decks::Shot::parts`]. A shot the
//! studio has yet to draw is named in [`NOT_DRAWN`]. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;

use common::compare;
use common::decks::{Shot, shots_of};

/// The pages.
const PAGES: [&str; 5] = ["format", "siding", "prep", "rules", "shootout"];

/// The shots the studio has yet to draw, by their page; one drawn since fails until its name is taken off.
const NOT_DRAWN: [(&str, &[&str]); 0] = [];

#[test]
fn the_studio_has_drawn_every_shot() {
    for page in PAGES {
        let undrawn: Vec<String> =
            shots_of(page).into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name).collect();
        let waited = NOT_DRAWN.iter().find(|(of, _)| *of == page).map_or(&[][..], |(_, names)| names);
        assert_eq!(undrawn, waited, "{page}");
    }
}

/// What was found of a shot: what is wrong of it against the studio's, and the sum of its picture.
struct Found {
    page: String,
    name: String,
    wrong: Vec<String>,
    sum: String,
}

/// Every shot, drawn once for both tests and a few at a time: Shootout's each judge sixty hands first, which is half a minute
/// unoptimised.
fn found() -> &'static [Found] {
    static FOUND: OnceLock<Vec<Found>> = OnceLock::new();
    FOUND.get_or_init(|| {
        let shots: Vec<Shot> = PAGES.into_iter().flat_map(shots_of).collect();
        // The last page's take the longest, and go first.
        let (left, found) = (AtomicUsize::new(shots.len()), Mutex::new(Vec::new()));
        let next = || left.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).ok().map(|n| n - 1);
        let work = || {
            while let Some(at) = next() {
                let one = one(&shots[at]);
                found.lock().expect("no other failed").push((at, one));
            }
        };
        thread::scope(|scope| {
            for _ in 0..thread::available_parallelism().map_or(2, usize::from).min(8) {
                scope.spawn(work);
            }
        });
        let mut found = found.into_inner().expect("none failed");
        assert_eq!(found.len(), shots.len());
        found.sort_by_key(|(at, _)| *at);
        found.into_iter().map(|(_, found)| found).collect()
    })
}

fn one(shot: &Shot) -> Found {
    let scene = shot.scene();
    let drawn = scene.framed.drawn();
    // With `NEUE_SHOTS_OUT` naming a folder, each is kept there to be looked at.
    if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
        let png = drawn.encode().expect("a picture");
        std::fs::write(format!("{out}/{}-{}.png", shot.page, shot.name), png).expect("kept");
    }
    let wrong = compare::scene(shot, &scene);
    Found { page: shot.page.clone(), name: shot.name.clone(), wrong, sum: drawn.sha256() }
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let wrong: Vec<&str> = found().iter().flat_map(|found| &found.wrong).map(String::as_str).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shot_of_the_list_is_a_state_of_its_own() {
    let mut seen = BTreeSet::new();
    for shot in found() {
        assert!(seen.insert((&shot.page, &shot.sum)), "{}: {} is drawn as another is", shot.page, shot.name);
    }
}
