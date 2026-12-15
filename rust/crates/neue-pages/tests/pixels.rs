//! The builder page against the studio's pictures of it (`docs/rust/R3.md`): each shot's whole page within R3's raster
//! bound, every element the studio's semantics tree names within its own, and round every card the strips where a
//! group's outline and its name tab are drawn, which no element covers; and the controls that prove the comparison
//! notices a card in the wrong cell, a copy count drawn wrong, an outline round the wrong piece and a card in another
//! group's piece. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use neue_core::model::card::CardId;
use neue_kit::layout::{Constraints, measure};
use neue_kit::tokens::Look;
use neue_pages::builder::{self, BuilderState};
use neue_pages::cursor;
use neue_pages::faces::Faces;
use neue_pages::scene::Shot;
use neue_specimen::page;
use neue_specimen::picture::Picture;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

fn drawn(state: &BuilderState, faces: &Faces) -> Picture {
    drawn_in(Look::Light, state, faces)
}

fn drawn_in(look: Look, state: &BuilderState, faces: &Faces) -> Picture {
    let kit = common::kit_in(look);
    let (width, height) = (common::WIDTH, common::HEIGHT);
    let mut placed = measure(&builder::page(&kit, state, faces, width, height), Constraints::fixed(width, height));
    let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    neue_kit::grounds::page(surface.canvas(), kit.colors.paper);
    placed.paint(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels");
    Picture::new(width as u32, height as u32, pixels.bytes().expect("bytes").to_vec()).expect("a picture")
}

/// The page as the studio draws it with the pointer over it: the caption, and the triangle, which the studio cannot show
/// as its own pointer.
fn drawn_with_cursor(state: &BuilderState, faces: &Faces, desk: &neue_pages::desk::Desk) -> Picture {
    let kit = common::kit_in(Look::Light);
    let (width, height) = (common::WIDTH, common::HEIGHT);
    let mut placed = measure(&builder::page(&kit, state, faces, width, height), Constraints::fixed(width, height));
    let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    neue_kit::grounds::page(surface.canvas(), kit.colors.paper);
    placed.paint(surface.canvas());
    if let Some(caption) = &desk.caption {
        cursor::draw_caption(surface.canvas(), &kit, caption, (width, height));
    }
    if let Some(at) = desk.pointer() {
        cursor::draw_triangle(surface.canvas(), &kit, at, desk.holding());
    }
    let pixels = surface.peek_pixels().expect("its pixels");
    Picture::new(width as u32, height as u32, pixels.bytes().expect("bytes").to_vec()).expect("a picture")
}

fn studio(shot: Shot) -> Picture {
    Picture::decode(&common::picture(shot.name())).expect("the studio's PNG")
}

/// `[left, top, right, bottom]` held to the page.
fn within(r: [i32; 4]) -> [u32; 4] {
    let (w, h) = (common::WIDTH, common::HEIGHT);
    [r[0].clamp(0, w), r[1].clamp(0, h), r[2].clamp(0, w), r[3].clamp(0, h)].map(|v| v as u32)
}

/// What is not yet within its own bound, by shot and the element's bounds, and why: still compared, and left out of its
/// shot's page and of the elements held to their own bound. An entry within its bound now fails until it is taken off.
/// `cargo xtask builder-page` keeps the same lists, held to these by
/// `the_builder_page_command_leaves_out_what_this_test_does`.
///
/// "New question": Skia here measures its words exactly 88 pixels wide and Compose's a hair over, so the studio centres
/// them in a box of 89, half a pixel to the right (`tests/bounds.rs`).
pub const NOT_YET: &[(&str, [i32; 4])] = &[
    ("groups-as-is", [1560, 134, 1649, 154]),
    ("groups-fitted", [1560, 134, 1649, 154]),
    ("groups-separate", [1560, 134, 1649, 154]),
];

/// What is within its own bound, and held to it, but left out of its shot's page, by shot and bounds. An entry the page
/// is within its bound with, counted, fails until it is taken off.
///
/// The pool's dimmed faces, every copy in the deck: drawn at `alpha(0.35f)`, they come out about 1.3 levels lighter than
/// the studio's on nearly every pixel (at most 6), as if its layer were laid down at 0.354 (fitted over the four faces
/// drawn undimmed here); why is not known. Separate shows four of them among the page's least ink, which takes its share
/// of differing pixels to 12.19 % against the bound's 12 %.
pub const NOT_IN_PAGE: &[(&str, [i32; 4])] = &[
    ("groups-separate", [142, 396, 212, 498]),
    ("groups-separate", [282, 600, 352, 702]),
    ("groups-separate", [212, 804, 282, 906]),
    ("groups-separate", [72, 906, 142, 1008]),
];

/// The most entries [`NOT_YET`] and [`NOT_IN_PAGE`] may hold together: lowered as they shrink, never raised.
const NOT_YET_MOST: usize = 7;

fn listed(list: &[(&str, [i32; 4])], shot: Shot) -> Vec<[i32; 4]> {
    list.iter().filter(|(s, _)| *s == shot.name()).map(|(_, b)| *b).collect()
}

/// `shot`'s whole page less `left_out`.
fn page_less(studio: &Picture, ours: &Picture, left_out: &[[i32; 4]]) -> page::PageRaster {
    let mut whole = page::compare(studio, ours).expect("compared");
    for b in left_out {
        let left = page::compare_within(studio, ours, within(*b)).expect("compared");
        whole.ink -= left.ink;
        whole.differ -= left.differ;
        whole.over64 -= left.over64;
        whole.sum -= left.sum;
    }
    whole
}

/// `shot`'s whole page less what is listed for it.
fn page_of(shot: Shot, studio: &Picture, ours: &Picture) -> page::PageRaster {
    let mut left_out = listed(NOT_YET, shot);
    left_out.extend(listed(NOT_IN_PAGE, shot));
    page_less(studio, ours, &left_out)
}

/// A group's outline round a piece (`FRAME`) and the name tab over it (`nameTab`), in pixels.
const FRAME: i32 = 5;
const TAB: i32 = 20;

/// The square of a group's colour beside its name in the Groups panel, which no node of the tree names.
const SQUARE: i32 = 16;
const SQUARE_GAP: i32 = 8;

/// Every region a shot is judged in, named: each element of the studio's semantics tree; round each card the four strips
/// its piece's outline and its group's tab are drawn in (the tab's above the card, its frame's below and beside); and
/// before each group's name in the side column, its colour's square.
fn regions(shot: Shot) -> Vec<(String, [i32; 4])> {
    regions_of(common::reference(shot.name()))
}

/// Every region of a page the studio's semantics tree `reference` says, as [`regions`] names them.
fn regions_of(reference: std::collections::BTreeSet<common::Read>) -> Vec<(String, [i32; 4])> {
    let mut out = Vec::new();
    for (property, value, exact) in reference {
        let b = common::covering(exact);
        if b[2] <= b[0] || b[3] <= b[1] {
            continue;
        }
        let card = property == "ContentDescription" && value.starts_with("Made-up") && b[2] - b[0] >= 40;
        let group = property == "EditableText" && value.starts_with("Made-up") && b[0] >= 1500;
        out.push((format!("{property} {value:?} {b:?}"), b));
        if group {
            let (right, middle) = (b[0] - SQUARE_GAP, i32::midpoint(b[1], b[3]));
            let square = [right - SQUARE, middle - SQUARE / 2, right, middle + SQUARE / 2];
            out.push((format!("the square of {value:?} {square:?}"), square));
        }
        if card {
            let [l, t, r, bottom] = b;
            out.push((format!("left of {value:?} {b:?}"), [l - FRAME, t - FRAME, l, bottom + FRAME]));
            out.push((format!("right of {value:?} {b:?}"), [r, t - FRAME, r + FRAME, bottom + FRAME]));
            out.push((format!("over {value:?} {b:?}"), [l - FRAME, t - TAB, r + FRAME, t]));
            out.push((format!("under {value:?} {b:?}"), [l - FRAME, bottom, r + FRAME, bottom + FRAME]));
        }
    }
    out
}

/// The regions of `shot` that `ours` draws outside their bound, and the worst of all of them, less what is not yet.
fn outside(shot: Shot, studio: &Picture, ours: &Picture) -> (Vec<String>, Option<(String, page::PageRaster)>) {
    outside_of(regions(shot), &listed(NOT_YET, shot), studio, ours)
}

/// The `regions` that `ours` draws outside their bound, and the worst of them, less what is `waiting`.
fn outside_of(
    regions: Vec<(String, [i32; 4])>,
    waiting: &[[i32; 4]],
    studio: &Picture,
    ours: &Picture,
) -> (Vec<String>, Option<(String, page::PageRaster)>) {
    let mut out = Vec::new();
    let mut worst: Option<(String, page::PageRaster)> = None;
    for (name, bounds) in regions {
        if waiting.contains(&bounds) {
            continue;
        }
        let clamped = within(bounds);
        if clamped[2] <= clamped[0] || clamped[3] <= clamped[1] {
            continue;
        }
        let raster = page::compare_within(studio, ours, clamped).expect("compared");
        if !raster.element_within_bound() {
            out.push(format!("{name}: {raster:?}"));
        }
        if worst.as_ref().is_none_or(|(_, w)| raster.share_over64() > w.share_over64()) {
            worst = Some((name, raster));
        }
    }
    (out, worst)
}

#[test]
fn every_page_element_and_outline_is_within_the_bound() {
    let listed_now = NOT_YET.len() + NOT_IN_PAGE.len();
    assert!(listed_now <= NOT_YET_MOST, "the list of what is not yet within its bound grew: {listed_now}");
    let mut failed = Vec::new();
    for shot in Shot::ALL {
        let (state, faces) = common::shot(shot);
        let (studio, ours) = (studio(shot), drawn_in(shot.look(), &state, &faces));
        for b in listed(NOT_YET, shot) {
            let raster = page::compare_within(&studio, &ours, within(b)).expect("compared");
            if raster.element_within_bound() {
                failed.push(format!("{}: {b:?} is listed as not yet within its bound and is now", shot.name()));
            }
        }
        if !listed(NOT_IN_PAGE, shot).is_empty() && page_less(&studio, &ours, &listed(NOT_YET, shot)).within_bound() {
            failed.push(format!(
                "{}: the page is within its bound with what is left out of it: take it off",
                shot.name()
            ));
        }
        let whole = page_of(shot, &studio, &ours);
        println!(
            "{}: of {} ink pixels {:.2}% differ, {:.2}% by more than 64 levels, mean {:.2}, largest {}",
            shot.name(),
            whole.ink,
            whole.share_differ() * 100.0,
            whole.share_over64() * 100.0,
            whole.mean(),
            whole.max
        );
        let (out, worst) = outside(shot, &studio, &ours);
        if let Some((name, raster)) = &worst {
            println!(
                "{}: the worst region is {name}: {:.2}% of its ink more than 64 levels off, mean {:.2}",
                shot.name(),
                raster.share_over64() * 100.0,
                raster.mean()
            );
        }
        if !whole.within_bound() {
            failed.push(format!("{}: the page is outside the bound: {whole:?}", shot.name()));
        }
        failed.extend(out.into_iter().map(|o| format!("{}: {o}", shot.name())));
    }
    assert!(failed.is_empty(), "outside their bound:\n  {}", failed.join("\n  "));
}

#[test]
fn a_card_in_the_wrong_cell_and_a_wrong_count_are_noticed() {
    let (state, faces) = common::scene();
    let studio = studio(Shot::Plain);
    // The Main Deck's first two cards, two different pictures, swapped.
    let first = [400, 80, 512, 243];
    let mut swapped = common::scene().0;
    swapped.deck.main.swap(0, 1);
    assert_ne!(swapped.deck.main[0], state.deck.main[0]);
    let raster = page::compare_within(&studio, &drawn(&swapped, &faces), within(first)).expect("compared");
    assert!(!raster.element_within_bound(), "a card in the wrong cell went unnoticed: {raster:?}");
    // The first pool card's count, ×1, drawn ×2: a copy of it put in the Side Deck in place of a card the pool does not
    // show on screen.
    let chip = [192, 377, 206, 393];
    let right = page::compare_within(&studio, &drawn(&state, &faces), within(chip)).expect("compared");
    assert!(right.element_within_bound(), "the count as the studio draws it: {right:?}");
    let mut counted = common::scene().0;
    let first_pool = state.results().0[0].id;
    let away = counted.deck.side[0];
    assert!(state.results().0.iter().take(10).all(|card| card.id != away), "{away:?} is on screen");
    counted.deck.side[0] = CardId(first_pool.0);
    assert_eq!(counted.copies_in_deck(counted.cards.by_id(first_pool).expect("a card")), 2);
    let raster = page::compare_within(&studio, &drawn(&counted, &faces), within(chip)).expect("compared");
    assert!(!raster.element_within_bound(), "a count drawn ×2 for ×1 went unnoticed: {raster:?}");
}

/// The group named `name`'s index among the scene's groups.
fn group(state: &BuilderState, name: &str) -> usize {
    state.groups.groups.groups.iter().position(|g| g.name == name).expect("the group")
}

#[test]
fn an_outline_round_the_wrong_piece_is_noticed_in_every_arrangement() {
    // The openers' and the extenders' colours swapped: every outline round the right piece, each in the other's colour.
    for shot in [Shot::GroupsAsIs, Shot::GroupsFitted, Shot::GroupsSeparate] {
        let (mut state, faces) = common::shot(shot);
        let (a, b) = (group(&state, "Made-up openers"), group(&state, "Made-up extenders"));
        let colours = &mut state.groups.groups.groups;
        let swap = colours[a].color;
        colours[a].color = colours[b].color;
        colours[b].color = swap;
        let (out, _) = outside(shot, &studio(shot), &drawn(&state, &faces));
        let strips = out.iter().filter(|o| !o.starts_with("ContentDescription") && !o.starts_with("Text")).count();
        assert!(strips > 0, "{}: the openers drawn in the extenders' colour went unnoticed", shot.name());
        println!("{}: the colours swapped, {strips} strips outside", shot.name());
    }
}

#[test]
fn a_card_in_another_group_s_piece_is_noticed_in_every_arrangement() {
    // A toolbox card in the answers: in its own piece As is, in the answers' block in a band Fitted, and on the
    // answers' rows Separate.
    for shot in [Shot::GroupsAsIs, Shot::GroupsFitted, Shot::GroupsSeparate] {
        let (mut state, faces) = common::shot(shot);
        let answers = state.groups.groups.groups[group(&state, "Made-up answers")].id.clone();
        let toolbox = state.groups.groups.groups[group(&state, "Made-up toolbox")].id.clone();
        let moved = state.groups.groups.assignments.iter_mut().find(|(_, g)| *g == toolbox).expect("a toolbox card");
        assert!(state.deck.main.contains(&moved.0), "{:?} is in the Main Deck", moved.0);
        moved.1 = answers;
        let (out, _) = outside(shot, &studio(shot), &drawn(&state, &faces));
        assert!(!out.is_empty(), "{}: a toolbox card in the answers went unnoticed", shot.name());
        println!("{}: a card in another group, {} regions outside", shot.name(), out.len());
    }
}

#[test]
fn the_builder_page_command_leaves_out_what_this_test_does() {
    // `cargo xtask builder-page` keeps its own copy of the lists, since the gate builds without Skia: each entry here is
    // there word for word under the same name, it holds no other, and it compares every shot.
    let file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../xtask/src/builder_page.rs");
    let source = std::fs::read_to_string(file).expect("the command's source");
    for (name, list) in [("NOT_YET", NOT_YET), ("NOT_IN_PAGE", NOT_IN_PAGE)] {
        let start = source.find(&format!("const {name}: ")).unwrap_or_else(|| panic!("the command has no {name}"));
        let block = &source[start..start + source[start..].find("];").expect("the list's end")];
        let theirs = block.lines().filter(|l| l.starts_with("    (\"") && l.ends_with("]),")).count();
        for (shot, b) in list {
            let entry = format!("    (\"{shot}\", [{}, {}, {}, {}]),", b[0], b[1], b[2], b[3]);
            assert!(block.contains(&entry), "the command's {name} does not hold {entry}");
        }
        assert_eq!(theirs, list.len(), "the command's {name} holds {theirs}, this test's {}", list.len());
    }
    for shot in Shot::ALL {
        assert!(source.contains(&format!("\"{}\"", shot.name())), "the command does not compare {}", shot.name());
    }
}

#[test]
fn in_dark_a_switch_drawn_in_its_other_state_is_noticed() {
    // Foil drawn on, its word in medium ink where the studio's is quiet: the page's share hides one word, its own bound
    // does not.
    let (mut state, faces) = common::shot(Shot::Dark);
    let studio = studio(Shot::Dark);
    let foil = common::reference(Shot::Dark.name())
        .into_iter()
        .find(|(p, v, _)| p == "Text" && v == "Foil")
        .map(|(_, _, b)| common::covering(b))
        .expect("the Foil switch");
    let right = page::compare_within(&studio, &drawn_in(Look::Dark, &state, &faces), within(foil)).expect("compared");
    assert!(right.element_within_bound(), "Foil as the studio draws it: {right:?}");
    state.prefs.foil = true;
    let ours = drawn_in(Look::Dark, &state, &faces);
    let raster = page::compare_within(&studio, &ours, within(foil)).expect("compared");
    assert!(!raster.element_within_bound(), "Foil drawn on went unnoticed: {raster:?}");
    assert!(
        page_of(Shot::Dark, &studio, &ours).within_bound(),
        "the whole page notices it too, which it should not need to"
    );
}

#[test]
fn the_wrong_card_selected_is_noticed_in_the_deck_and_in_the_side_column() {
    // The fifth card selected for the fourth: another card raised and framed, and the side column reading it.
    let (mut state, faces) = common::shot(Shot::Selected);
    let studio = studio(Shot::Selected);
    let theirs = common::reference(Shot::Selected.name());
    let raised = theirs
        .iter()
        .find(|(p, v, b)| p == "ContentDescription" && v == "Made-up Compass" && b[0] % 1000 != 0)
        .map(|(_, _, b)| common::covering(*b))
        .expect("the raised card");
    let named = theirs
        .iter()
        .find(|(p, v, b)| p == "Text" && v == "Made-up Compass" && b[0] >= 1_552_000)
        .map(|(_, _, b)| common::covering(*b))
        .expect("the side column's name");
    let right = drawn(&state, &faces);
    for b in [raised, named] {
        let raster = page::compare_within(&studio, &right, within(b)).expect("compared");
        assert!(raster.element_within_bound(), "{b:?} as the studio draws it: {raster:?}");
    }
    let Some(builder::Selection::InDeck(_, section, at)) = state.selection else { panic!("a card selected") };
    assert_ne!(state.deck.main[at + 1], state.deck.main[at]);
    state.selection = Some(builder::Selection::InDeck(state.deck.main[at + 1], section, at + 1));
    let wrong = drawn(&state, &faces);
    for b in [raised, named] {
        let raster = page::compare_within(&studio, &wrong, within(b)).expect("compared");
        assert!(!raster.element_within_bound(), "{b:?} with the wrong card selected went unnoticed: {raster:?}");
    }
}

/// What a gesture script's last page does not yet draw within its bound, by script and bounds, left out of its page
/// and of the regions held to their own bound: "New question", as in the groups shots ([`NOT_YET`]).
const GESTURES_NOT_YET: &[(&str, [i32; 4])] = &[("groups-keys", [1560, 134, 1649, 154])];

/// The strips round a card a gesture script's last page draws outside their bound, by script and the strip's bounds:
/// still in their page, which is within its bound, and left out of the regions held to their own. In each, a card that
/// an edit moved to another cell (or the raised card beside one) has its picture fitted a pixel wider or narrower in
/// its box than the Rust page fits it, so one column of the card's edge is picture where ours is its ground. The box,
/// the element's own bound and every other card agree; a fresh decode history draws the same, so it is not the box's
/// reach. Not yet known: most likely Coil's memory cache, which hands an `INEXACT` request a decode made for another
/// box (`NeueCard.decodeRequest`). May only shrink.
const GESTURES_STRIPS: &[(&str, [i32; 4])] = &[
    ("deck-remove", [1296, 238, 1301, 412]),
    ("pool-drag", [760, 222, 765, 378]),
    ("undo-redo", [1363, 515, 1368, 671]),
    ("deck-reorder", [395, 737, 480, 757]),
    ("deck-reorder", [395, 866, 480, 871]),
    ("deck-reorder", [470, 866, 554, 871]),
    // The raised card over its group's outline, As is: the outline's band under the lifted card and its frame.
    ("groups-keys", [728, 420, 840, 425]),
];

/// The most entries [`GESTURES_NOT_YET`] and [`GESTURES_STRIPS`] may hold together: lowered as they shrink.
const GESTURES_MOST: usize = 8;

#[test]
fn every_gesture_script_ends_within_the_bound() {
    assert!(GESTURES_NOT_YET.len() + GESTURES_STRIPS.len() <= GESTURES_MOST, "the lists grew");
    let mut failed = Vec::new();
    for script in common::gestures::scripts() {
        let (driver, _) = common::gestures::played(&script);
        let studio = Picture::decode(&common::gesture_picture(&script.name)).expect("the studio's PNG");
        let ours = drawn_with_cursor(&driver.state, &driver.faces, &driver.desk);
        // `NEUE_GESTURES_OUT=<folder>`: each last page written there too, to be laid beside the studio's.
        if let Ok(out) = std::env::var("NEUE_GESTURES_OUT") {
            let png = ours.encode().expect("a PNG");
            std::fs::write(std::path::Path::new(&out).join(format!("{}.png", script.name)), png).expect("written");
        }
        let waiting: Vec<[i32; 4]> =
            GESTURES_NOT_YET.iter().filter(|(s, _)| *s == script.name).map(|(_, b)| *b).collect();
        for b in &waiting {
            let raster = page::compare_within(&studio, &ours, within(*b)).expect("compared");
            assert!(!raster.element_within_bound(), "{}: {b:?} is within its bound now: take it off", script.name);
        }
        let whole = page_less(&studio, &ours, &waiting);
        println!(
            "{}: of {} ink pixels {:.2}% differ, {:.2}% by more than 64 levels, mean {:.2}, largest {}",
            script.name,
            whole.ink,
            whole.share_differ() * 100.0,
            whole.share_over64() * 100.0,
            whole.mean(),
            whole.max
        );
        if !whole.within_bound() {
            failed.push(format!("{}: the page is outside the bound: {whole:?}", script.name));
        }
        let strips: Vec<[i32; 4]> =
            GESTURES_STRIPS.iter().filter(|(s, _)| *s == script.name).map(|(_, b)| *b).collect();
        for b in &strips {
            let raster = page::compare_within(&studio, &ours, within(*b)).expect("compared");
            if raster.element_within_bound() {
                failed.push(format!("{}: the strip {b:?} is within its bound now: take it off", script.name));
            }
        }
        let regions = regions_of(common::gesture_reference(&script.name));
        let skipped: Vec<[i32; 4]> = waiting.iter().chain(&strips).copied().collect();
        let (out, worst) = outside_of(regions, &skipped, &studio, &ours);
        if let Some((name, raster)) = &worst {
            println!("{}: the worst region is {name}: mean {:.2}", script.name, raster.mean());
        }
        failed.extend(out.into_iter().map(|o| format!("{}: {o}", script.name)));
    }
    assert!(failed.is_empty(), "outside their bound:\n  {}", failed.join("\n  "));
}

#[test]
fn the_cursor_drawn_wrong_is_noticed() {
    // The cursor script's last page: the pointer resting on the first pool card, its triangle and its caption.
    let script = common::gestures::scripts().into_iter().find(|s| s.name == "cursor").expect("the cursor script");
    let (mut driver, _) = common::gestures::played(&script);
    let studio = Picture::decode(&common::gesture_picture("cursor")).expect("the studio's PNG");
    let at = driver.desk.pointer().expect("the pointer in the window");
    let (x, y) = (at.0 as i32, at.1 as i32);
    let triangle = [x - 2, y - 2, x + 12, y + 18];
    let caption = [x + 12, y + 16, x + 60, y + 36];
    let right = drawn_with_cursor(&driver.state, &driver.faces, &driver.desk);
    for b in [triangle, caption] {
        let raster = page::compare_within(&studio, &right, within(b)).expect("compared");
        assert!(raster.element_within_bound(), "{b:?} as the studio draws it: {raster:?}");
    }
    // Another caption: a press that adds, not one that selects.
    driver.desk.caption.as_mut().expect("a caption").words = "Add".to_string();
    let words = drawn_with_cursor(&driver.state, &driver.faces, &driver.desk);
    let raster = page::compare_within(&studio, &words, within(caption)).expect("compared");
    assert!(!raster.element_within_bound(), "the wrong caption went unnoticed: {raster:?}");
    // No triangle, as a window that shows the system's own would draw the page.
    driver.desk.caption.as_mut().expect("a caption").words = "Select".to_string();
    let none = drawn(&driver.state, &driver.faces);
    let raster = page::compare_within(&studio, &none, within(triangle)).expect("compared");
    assert!(!raster.element_within_bound(), "a missing triangle went unnoticed: {raster:?}");
}
