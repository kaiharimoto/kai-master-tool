//! The window's frame against the studio's pictures of it (`fixtures/ui/frame/`): every word of the bar, the index, the
//! menus, the dialogs, the palette and the help where the studio has it, and drawn as the studio draws it, in every look,
//! on a desk, a tablet and a phone; and the controls that prove the comparison notices a word in the wrong place, a look
//! drawn as another and a page that is not the one marked. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::frame::{Framed, SHOTS, Shot};
use common::{answers, covering, pixels};
use neue_pages::shell::PageId;
use neue_specimen::{page, picture::Picture};

/// What is not yet within its own bound, by shot and the word's bounds, and why: an entry within its bound now fails until
/// it is taken off.
///
/// The help's list cuts this word to its first four rows, where all there is of it is the faint top row of an "i"'s dot,
/// which the studio's hinting draws and this Skia's does not (two pixels here; every "i" of the frame has them, and no
/// other word is so little of them).
const NOT_YET: &[(&str, [i32; 4])] = &[("help", [974, 836, 1107, 840])];

fn shot(name: &str) -> &'static Shot {
    SHOTS.iter().find(|shot| shot.name == name).unwrap_or_else(|| panic!("no shot called {name}"))
}

/// How the words of `framed` stand against the studio's, a line for each that is not where it is there.
fn misplaced(shot: &Shot, framed: &Framed) -> Vec<String> {
    let (theirs, ours) = (shot.theirs(), shot.ours(framed));
    let said = |who: &str, r: &common::Read| format!("{}: {who} {} {:?} at {}", shot.name, r.0, r.1, pixels(r.2));
    let missing = theirs.difference(&ours).map(|r| said("the studio has", r));
    missing.chain(ours.difference(&theirs).map(|r| said("we have", r))).collect()
}

#[test]
fn every_word_of_the_frame_stands_where_the_studio_has_it() {
    let wrong: Vec<String> = SHOTS.iter().flat_map(|shot| misplaced(shot, &shot.framed())).collect();
    // Written with its picture, below.
    let wrong = if answers::writing() { Vec::new() } else { wrong };
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// How `ours` is drawn against the studio's picture, in the shot's own part of the window: the part as a whole, and each
/// word in it, by its bounds.
fn rasters(shot: &Shot, ours: &Picture) -> (page::PageRaster, Vec<([i32; 4], page::PageRaster)>) {
    let studio = shot.studio();
    let within = |area: [i32; 4]| page::compare_within(&studio, ours, area.map(|v| v as u32)).expect("compared");
    let mut whole = page::PageRaster::default();
    for area in shot.judged {
        let part = within(*area);
        whole.ink += part.ink;
        whole.differ += part.differ;
        whole.over64 += part.over64;
        whole.sum += part.sum;
        whole.max = whole.max.max(part.max);
    }
    let words = shot.theirs().into_iter().map(|(_, _, bounds)| covering(bounds));
    (whole, words.map(|area| (area, within(area))).collect())
}

/// What of `ours` is not within its bound: the part as a whole, or a word of it.
fn outside(shot: &Shot, ours: &Picture) -> Vec<String> {
    let (whole, words) = rasters(shot, ours);
    let mut out: Vec<String> = Vec::new();
    if !whole.within_bound() {
        out.push(format!("{}: {whole:?}", shot.name));
    }
    let past = words.into_iter().filter(|(_, raster)| !raster.element_within_bound());
    out.extend(past.map(|(area, raster)| format!("{}: {area:?}: {raster:?}", shot.name)));
    out
}

#[test]
fn the_frame_is_drawn_as_the_studio_draws_it() {
    let mut wrong = Vec::new();
    for shot in SHOTS {
        let (framed, before) = (shot.framed(), wrong.len());
        // What is listed is of Kotlin's pictures, and one of our own needs none of it.
        let stem = common::frame::folder().join(shot.name);
        let (whole, words) = rasters(shot, &framed.drawn());
        println!(
            "{}: of {} ink pixels {:.2}% differ, {:.2}% by more than 64 levels, mean {:.2}, largest {}",
            shot.name,
            whole.ink,
            whole.share_differ() * 100.0,
            whole.share_over64() * 100.0,
            whole.mean(),
            whole.max
        );
        if !whole.within_bound() {
            wrong.push(format!("{}: {whole:?}", shot.name));
        }
        for (area, raster) in words {
            if raster.element_within_bound() == (NOT_YET.contains(&(shot.name, area)) && !answers::own(&stem)) {
                wrong.push(format!("{}: {area:?}: {raster:?}", shot.name));
            }
        }
        if answers::own(&stem) {
            let past = answers::redrawn_whole(&shot.studio(), &framed.drawn());
            wrong.extend(past.map(|why| format!("{}: {why}", shot.name)));
        }
        let differs = wrong.len() > before || !misplaced(shot, &framed).is_empty();
        if answers::picture(&stem, differs, || framed.drawn(), &common::ours(&framed.lay_out())) {
            wrong.truncate(before);
        }
    }
    assert!(wrong.is_empty(), "{} not as listed:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_word_a_pixel_away_or_a_letter_off_is_noticed() {
    let menu = shot("menu");
    let mut framed = menu.framed();
    framed.app.menu.as_mut().expect("the menu").at.1 += 1.0;
    assert!(!misplaced(menu, &framed).is_empty(), "a menu a pixel lower");

    let dialog = shot("dialog");
    let mut framed = dialog.framed();
    framed.app.builder.name = "derk".to_string();
    assert!(!misplaced(dialog, &framed).is_empty(), "another name in the bar");

    let phone = shot("phone");
    let mut framed = phone.framed();
    framed.density = 2.75;
    assert!(!misplaced(phone, &framed).is_empty(), "a phone of another density");
}

#[test]
fn a_look_drawn_as_another_and_another_page_marked_are_noticed() {
    // One contrast for the other: the quiet words alone are different.
    for name in ["light-high", "dark-high"] {
        let shot = shot(name);
        let mut framed = shot.framed();
        framed.app.update_settings(|s| s.contrast = "standard".to_string());
        assert!(!outside(shot, &framed.drawn()).is_empty(), "{name} at the standard contrast");
    }
    // Material's ground as another settings' is, and the paper of a dialog over it.
    for name in ["material", "material-dialog"] {
        let shot = shot(name);
        let mut framed = shot.framed();
        framed.app.update_settings(|s| s.material.intensity = 0.8);
        assert!(!outside(shot, &framed.drawn()).is_empty(), "{name} at another intensity");
    }
    // The page the index marks: its name in ink among the quiet ones.
    let rail = shot("rail");
    let mut framed = rail.framed();
    framed.shell.go(&mut framed.app, PageId::Decks, None);
    assert!(!outside(rail, &framed.drawn()).is_empty(), "the index over another page");
}
