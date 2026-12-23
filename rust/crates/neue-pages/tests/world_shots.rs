//! The World's page against the studio's (`fixtures/ui/world/`): each shot's whole window and every word of it, within the
//! bounds the frame's are held to. What of a window is judged, where that is not the whole of it, is said by
//! [`common::decks::Shot::parts`]. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use common::decks::{Shot, shots_of};
use common::{compare, worlds};
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::pages::world::boards::{Paints, Pictures};
use neue_pages::world::Worlds;
use neue_specimen::picture::Picture;
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, surfaces};

/// Whether a shot is of what is here: the boards stand in the Browser, which is R7.6c's.
fn here(shot: &Shot) -> bool {
    shot.arg("world-app").is_none()
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let shots = shots_of("world").into_iter().filter(here);
    let wrong: Vec<String> = shots.flat_map(|shot| compare::window(&shot)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_scene_is_drawn() {
    // With `NEUE_SHOTS_OUT` naming a folder, each is kept there to be looked at.
    for shot in shots_of("world").into_iter().filter(here) {
        let drawn = shot.scene().framed.drawn();
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            std::fs::write(format!("{out}/{}.png", shot.name), drawn.encode().expect("a picture")).expect("kept");
        }
    }
}

/// A board of the studio's drawn alone, `size` pixels.
fn board_drawn(i: usize, (look, form): (Look, Form), size: (i32, i32), density: f32) -> Picture {
    let mut app = common::scene();
    app.builder.form = form;
    if look != Look::Light {
        app.update_settings(|s| s.theme = neue_core::stored::generated::NeueTheme::Ink);
    }
    let dir = tempfile::tempdir().expect("a folder");
    let root = neue_profile::DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    app.folder = Some(root);
    worlds::seed(&mut app, false);
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(look, false), density);
    let pictures = Pictures::default();
    let drawn = app.with(|w: &mut Worlds, app| {
        let board = w.open.as_ref().expect("a world").boards[i].clone();
        let node = Paints { kit: &kit, app, worlds: w, pictures: &pictures }.body(&board, size);
        measure(&node, Constraints::fixed(size.0, size.1))
    });
    painted(size, kit.colors.paper, drawn)
}

/// What is laid out, on paper.
fn painted(size: (i32, i32), paper: Color, mut drawn: Placed) -> Picture {
    let info = ImageInfo::new(size, ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(paper);
    drawn.paint(surface.canvas());
    let info = info.with_color_type(ColorType::RGBA8888);
    let mut pixels = vec![0; info.compute_min_byte_size()];
    assert!(surface.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0)), "its pixels");
    Picture::new(size.0 as u32, size.1 as u32, pixels).expect("a picture")
}

#[test]
fn every_board_is_drawn() {
    for i in 0..worlds::BOARDS.len() {
        let drawn = board_drawn(i, (Look::Light, Form::Desk), (1200, 760), 1.0);
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            std::fs::write(format!("{out}/board-{}.png", i + 1), drawn.encode().expect("a picture")).expect("kept");
        }
    }
}
