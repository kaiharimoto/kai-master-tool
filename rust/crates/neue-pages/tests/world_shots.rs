//! The World's page against the studio's (`fixtures/ui/world/`): each shot's whole window and every word of it, within the
//! bounds the frame's are held to. What of a window is judged, where that is not the whole of it, is said by
//! [`common::decks::Shot::parts`]. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::decks::{Shot, folder_of, shots_of};
use common::{Read, compare, worlds};
use neue_core::model::card::{BanStatus, Card};
use neue_core::search::card_index::CardIndex;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::pages::world::boards::{Paints, Pictures};
use neue_pages::world::Worlds;
use neue_specimen::picture::{Picture, distance};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, surfaces};

/// The boards of cards, a field, a line and words, which the chat draws (R7.8), by their numbers; and one that does not read,
/// where Kotlin shows its reader's own exception and this says it in words (`boards::why`).
const OTHERS: [usize; 5] = [10, 11, 12, 14, 16];

/// Whether a shot is of what is here: of the desktop's programs the ones brought over; and what Ai thinks and asks is Ai's to
/// have said (R7.8).
fn here(shot: &Shot) -> bool {
    let ai = matches!(shot.arg("world-status"), Some("thinking" | "waiting"));
    !ai
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let shots: Vec<Shot> = shots_of("world").into_iter().filter(here).collect();
    let shots = shots.iter();
    let mut wrong: Vec<String> = shots.clone().flat_map(compare::window).collect();
    for shot in shots {
        let Some(theirs) = shot.studio(&shot.name) else { continue };
        wrong.extend(astray(&shot.name, &theirs, &shot.scene().drawn(), &shot.aside(), (8, 3_000)));
    }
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
fn board_placed(i: usize, (look, form): (Look, Form), size: (i32, i32), density: f32) -> Placed {
    let mut app = common::scene();
    app.builder.form = form;
    if look != Look::Light {
        app.update_settings(|s| s.theme = neue_core::stored::generated::NeueTheme::Ink);
    }
    let dir = tempfile::tempdir().expect("a folder");
    let root = neue_profile::DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    app.folder = Some(root);
    worlds::seed(&mut app, false);
    let id = app.with(|w: &mut Worlds, _| w.open.as_ref().expect("a world").id.clone());
    let out = dir.path().join(format!("data/world/{id}/files/out"));
    std::fs::create_dir_all(&out).expect("the folder a script saves in");
    std::fs::write(out.join("hands.png"), worlds::picture().encode().expect("a picture")).expect("saved");
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(look, false), density);
    let pictures = Pictures::default();
    let more = worlds::more_boards(&app, worlds::BOARDS.len());
    app.with(|w: &mut Worlds, app| {
        let boards = &w.open.as_ref().expect("a world").boards;
        let board = boards.iter().chain(&more).nth(i).expect("a board").clone();
        let node = Paints { kit: &kit, app, worlds: w, pictures: &pictures }.body(&board, size);
        measure(&node, Constraints::fixed(size.0, size.1))
    })
}

/// What a board of `kind` whose text is `payload` says, `change` made to the app first.
fn says(kind: &str, payload: &str, change: impl FnOnce(&mut neue_pages::shell::App)) -> Vec<String> {
    let placed = of_text(kind, payload, change);
    placed.readings().into_iter().filter(|r| !r.value.is_empty()).map(|r| r.value).collect()
}

/// That board as it is laid out.
fn of_text(kind: &str, payload: &str, change: impl FnOnce(&mut neue_pages::shell::App)) -> Placed {
    let mut app = common::scene();
    worlds::seed(&mut app, false);
    change(&mut app);
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
    let pictures = Pictures::default();
    let mut board = neue_core::world::world::Board::new("odd");
    (board.kind, board.payload) = (kind.into(), payload.into());
    app.with(|w: &mut Worlds, app| {
        let node = Paints { kit: &kit, app, worlds: w, pictures: &pictures }.body(&board, (600, 400));
        measure(&node, Constraints::fixed(600, 400))
    })
}

#[test]
fn a_board_that_is_not_drawn_says_why() {
    let as_it_is = |_: &mut neue_pages::shell::App| {};
    let not = "COULD NOT DRAW THIS BOARD";
    assert_eq!(says("chart", "{", as_it_is), [not, "It is no JSON of a board's."]);
    assert_eq!(says("chart", "{}", as_it_is), [not, "a chart needs labels"]);
    let newer = ["Made by a newer version of the app: update to see this board."];
    assert_eq!(says("hologram", "{}", as_it_is), newer);
    assert_eq!(says("markdown", "# Words\n\nOf **mine**.", as_it_is), ["Words", "Of mine."]);
    assert_eq!(says("line", "Normal Summon a lamp", as_it_is), ["01", "Normal Summon a lamp"]);
    // A stat of blanks is its number alone.
    assert_eq!(says("stat", r#"{"value":"12","label":" ","detail":" "}"#, as_it_is), ["12"]);
    // A table's heads are capitals, but for Ai's name while there is an Ai.
    let table = r#"{"columns":["Ai wins","Lamp"],"rows":[]}"#;
    assert_eq!(says("table", table, as_it_is)[..2], ["AI WINS", "LAMP"]);
    let named = |name: &'static str| {
        move |app: &mut neue_pages::shell::App| {
            app.update_settings(|s| (s.ai.enabled, s.ai.name) = (true, name.into()));
        }
    };
    assert_eq!(says("table", table, named(" "))[..2], ["Ai WINS", "LAMP"]);
    assert_eq!(says("table", table, named("Lamp"))[..2], ["Ai WINS", "Lamp"]);
}

#[test]
fn a_chart_on_a_board_is_heard_by_its_values() {
    for kind in ["bar", "hbar"] {
        let chart =
            serde_json::json!({"type": kind, "labels": ["Lamp", "Kettle"], "series": [{"values": [3, 5]}]}).to_string();
        let said = of_text("chart", &chart, |_| {}).said();
        let heard: Vec<String> = said.all().into_iter().map(|s| s.name.clone()).collect();
        assert!(heard.iter().any(|name| name == "Chart. Lamp: 3; Kettle: 5"), "{kind}: {heard:?}");
    }
}

/// A forbidden card of a board has its mark, by the list of the format played (B773).
#[test]
fn a_forbidden_card_of_a_board_says_so_in_its_corner() {
    let name = common::scene().builder.cards.cards()[0].name.clone();
    let chart =
        serde_json::json!({"labels": [name], "series": [{"name": "", "values": [3]}], "cards": true}).to_string();
    let noughts = |status: BanStatus| {
        let said = says("chart", &chart, |app| {
            let cards = app.builder.cards.cards().iter().map(|card| Card { tcg_ban_status: status, ..card.clone() });
            let cards = CardIndex::build(cards.collect());
            app.builder.renew_pool(cards);
        });
        said.iter().filter(|words| *words == "0").count()
    };
    assert_eq!(noughts(BanStatus::Forbidden), noughts(BanStatus::Unlimited) + 1);
}

/// Where the studio's Browser has the board of its page `name` of `size`, `density` pixels a dp: as wide as the page, under
/// the line that says when it was pinned, to the window's foot.
fn board_box(name: &str, size: (i32, i32), (phone, density): (bool, f32)) -> [i32; 4] {
    let px = |dp: f32| (dp * density).round() as i32;
    let read = common::semantics_at(&folder_of("world").join(format!("{name}.semantics.jsonl")));
    let pinned = read.iter().find(|r| r.0 == "Text" && r.1.contains("pinned ")).expect("when it was pinned");
    let [_, words, _, foot] = common::covering(pinned.2);
    // A file it came from is a press there, which stands past the words above and below: 24 high, and 48 for a finger.
    let press = px(if phone { 48.0 } else { 24.0 });
    let past = if read.iter().any(|r| r.0 == "Text" && r.1 == "from") { (press - (foot - words)) / 2 } else { 0 };
    let top = foot + past + px(8.0) + px(8.0);
    // The taskbar, or a phone's dock and tabs.
    let under = if phone { px(48.0) + px(56.0) } else { px(44.0) };
    [px(24.0), top, size.0 - px(24.0), size.1 - under - px(16.0)]
}

#[test]
fn every_board_is_as_the_studio_s_browser_shows_it() {
    let read = |name: &str| common::semantics_at(&folder_of("world").join(format!("{name}.semantics.jsonl")));
    // What two boards of different kinds both say is the desktop's, which the window covers.
    let (first, second) = (read("board-1"), read("board-2"));
    let beneath: BTreeSet<&Read> = first.intersection(&second).collect();
    let mut wrong = Vec::new();
    for shot in shots_of("world") {
        let Some(page) = shot.arg("world-page").filter(|_| shot.name.starts_with("board-")) else { continue };
        let Some(theirs) = shot.studio(&shot.name) else { continue };
        let i: usize = page.trim_start_matches('b').parse().expect("a board's number");
        if OTHERS.contains(&i) {
            continue;
        }
        let look = if shot.arg("theme") == Some("ink") { Look::Dark } else { Look::Light };
        let form = if shot.arg("form") == Some("phone") { Form::Phone { tall: true } } else { Form::Desk };
        let density = shot.arg("density").map_or(1.0, |d| d.parse().expect("a density"));
        let area = board_box(&shot.name, (theirs.width() as i32, theirs.height() as i32), (form.phone(), density));
        let size = (area[2] - area[0], area[3] - area[1]);
        let mut placed = board_placed(i - 1, (look, form), size, density);
        let within = |b: [i64; 4]| {
            let at = common::milli(area);
            at[0] <= b[0] && at[1] <= b[1] && b[2] <= at[2] && b[3] <= at[3]
        };
        let corner = common::milli([area[0], area[1], area[0], area[1]]);
        let ours: BTreeSet<Read> = common::ours(&placed)
            .into_iter()
            .map(|(p, words, b)| (p, words, [0, 1, 2, 3].map(|i| b[i] + corner[i])))
            .filter(|r| r.2[0] < r.2[2] && r.2[1] < r.2[3] && within(r.2))
            .collect();
        let read: BTreeSet<Read> =
            read(&shot.name).into_iter().filter(|r| within(r.2) && !beneath.contains(r)).collect();
        let said = |who, r: &Read| format!("{}: {who} {} {:?} at {}", shot.name, r.0, r.1, common::pixels(r.2));
        wrong.extend(read.difference(&ours).map(|r| said("the studio has", r)));
        wrong.extend(ours.difference(&read).map(|r| said("we have", r)));
        let paper = tokens().colors(look, false).paper;
        let drawn = painted(size, paper, &mut placed);
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            std::fs::write(format!("{out}/{}.png", shot.name), drawn.encode().expect("a picture")).expect("kept");
        }
        let theirs = cut(&theirs, area);
        // A card's face is drawn from a picture made smaller, which differs a little at its edges.
        let faces = i == 5 || form.phone();
        // A column of figures among as many as this falls on the other side of a quarter of a pixel here.
        let most = if i == 29 { (16, 2_500) } else { (8, 1_500) };
        if i != 13 {
            wrong.extend(astray(&shot.name, &theirs, &drawn, &[], if faces { (45, 8_000) } else { most }));
        }
        let mut judged = if i == 13 { bars(size) } else { vec![([0, 0, size.0, size.1], true)] };
        let words = read.iter().filter(|r| r.0 == "Text").map(|r| common::covering(r.2));
        judged.extend(words.map(|b| ([b[0] - area[0], b[1] - area[1], b[2] - area[0], b[3] - area[1]], false)));
        let past = judged.into_iter().filter_map(|(at, whole)| compare::past(&theirs, &drawn, at, whole));
        wrong.extend(past.map(|why| format!("{}: {why}", shot.name)));
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// The bars of the picture a script saved ([`worlds::picture`]), and a little round their sides and feet, on a board of `size`:
/// the words on it are Java's own font's.
fn bars(size: (i32, i32)) -> Vec<([i32; 4], bool)> {
    let by = f64::from(size.1 - 16) / 400.0;
    let left = f64::from(size.0) / 2.0 - 320.0 * by;
    let at = |(i, value): (usize, f64)| {
        let x = 90.0 + i as f64 * 100.0;
        let part = [left + (x - 10.0) * by, 9.0 + (340.0 - value * 7.0) * by, left + (x + 70.0) * by, 8.0 + 345.0 * by];
        (part.map(|v| v as i32), false)
    };
    [36.0, 41.0, 17.0, 5.0, 1.0].into_iter().enumerate().map(at).collect()
}

/// The tiles, 32 pixels each way, where `ours` is further from `theirs` than text drawn by the same hand is: more than `most`
/// of its points plainly another colour, or their distances together past the second of it. What is `aside` is not judged.
fn astray(name: &str, theirs: &Picture, ours: &Picture, aside: &[[i32; 4]], most: (usize, u32)) -> Vec<String> {
    const TILE: u32 = 32;
    let mut wrong = Vec::new();
    let judged = |x: u32, y: u32| {
        !aside.iter().any(|a| (a[0]..a[2]).contains(&(x as i32)) && (a[1]..a[3]).contains(&(y as i32)))
    };
    for top in (0..theirs.height()).step_by(TILE as usize) {
        for left in (0..theirs.width()).step_by(TILE as usize) {
            let (mut plain, mut sum) = (0, 0);
            for y in top..(top + TILE).min(theirs.height()) {
                for x in left..(left + TILE).min(theirs.width()) {
                    let far = u32::from(distance(theirs.rgb(x, y), ours.rgb(x, y)));
                    if far > 8 && judged(x, y) {
                        sum += far;
                        plain += usize::from(far > 64);
                    }
                }
            }
            if plain > most.0 || sum > most.1 {
                wrong.push(format!("{name}: at {left},{top} {plain} points are another colour, {sum} in all"));
            }
        }
    }
    wrong
}

/// The part of `of` within `area`.
fn cut(of: &Picture, area: [i32; 4]) -> Picture {
    let [left, top, right, foot] = area.map(|v| v as u32);
    let row = |y: u32| (left..right).flat_map(move |x| of.rgb(x, y).into_iter().chain([255]));
    Picture::new(right - left, foot - top, (top..foot).flat_map(row).collect()).expect("a picture")
}

/// What is laid out, on paper.
fn painted(size: (i32, i32), paper: Color, drawn: &mut Placed) -> Picture {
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
    let more = worlds::more_boards(&common::scene(), 0).len();
    for i in 0..worlds::BOARDS.len() + more {
        let mut placed = board_placed(i, (Look::Light, Form::Desk), (1200, 760), 1.0);
        let drawn = painted((1200, 760), tokens().colors(Look::Light, false).paper, &mut placed);
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            std::fs::write(format!("{out}/board-{}.png", i + 1), drawn.encode().expect("a picture")).expect("kept");
        }
    }
}
