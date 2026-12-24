//! `OperatorSightTest`, by name, and the pictures and the tree of Rust's own window.

mod desk;

use std::sync::Arc;

use desk::{FakeDesk, SECRET, ask, tools};
use neue_core::operator::desk_sight::{ShotBox, SightNode};
use neue_core::operator::operator_tools as names;
use neue_operator::sight::{self, Shot};
use skia_safe::{Color, Data, Image, Paint, Rect};

const WHITE: u32 = 0xffff_ffff;

/// A window of 400 by 200, white, whatever `paint` draws on it.
fn seeing(desk: &Arc<FakeDesk>, paint: fn(i32, i32) -> u32) {
    *desk.draws.lock().expect("the window") = Box::new(move |crop| {
        let part = crop.unwrap_or(ShotBox { x: 0, y: 0, w: 400, h: 200 });
        let at = |i: i32| paint(part.x + i % part.w, part.y + i / part.w);
        let pixels = (0..part.w * part.h).map(at).collect();
        let size = (part.w as usize, part.h as usize);
        Ok(Shot { jpeg: vec![255, 216, 255], window: (400, 200), part: crop, pixels, size })
    });
}

#[test]
fn a_part_of_the_window_and_what_moved_since_in_the_windows_pixels() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    seeing(&desk, |_, _| WHITE);
    let part = r#""crop":{"x":100,"y":50,"w":200,"h":100}"#;
    let first = ask(&tools, names::SCREENSHOT, &format!("{{{part}}}"));
    assert!(!first.is_error, "{}", first.content);
    for said in ["shot-1", "400\u{d7}200", "(100,50 200\u{d7}100)"] {
        assert!(first.content.contains(said), "{}", first.content);
    }
    assert_eq!(first.pictures.len(), 1);
    // A button at (140..159, 60..79) of the window turns black.
    seeing(&desk, |x, y| if (140..160).contains(&x) && (60..80).contains(&y) { 0xff00_0000 } else { WHITE });
    let second = ask(&tools, names::SCREENSHOT, &format!(r#"{{{part},"compare_to":"shot-1"}}"#));
    assert!(second.content.contains("Since shot-1: Changed"), "{}", second.content);
    // Said in the window's pixels: the part's corner added back.
    let region = second.content.split_once("Since shot-1").expect("said").1.split_once('(').expect("where").1;
    let n: Vec<i32> = region
        .split(|c: char| !c.is_ascii_digit())
        .filter(|w| !w.is_empty())
        .take(4)
        .map(|w| w.parse().expect("a number"))
        .collect();
    assert!(n[0] <= 140 && n[1] <= 60 && n[0] + n[2] >= 160 && n[1] + n[3] >= 80, "{n:?}");
    // Another part, or a picture never kept: said, never compared.
    let whole = |before: &str| ask(&tools, names::SCREENSHOT, &format!(r#"{{"compare_to":"{before}"}}"#)).content;
    assert!(whole("shot-2").contains("same part"));
    assert!(whole("shot-99").contains("No picture shot-99"));
    assert!(ask(&tools, names::SCREENSHOT, r#"{"crop":{"x":1}}"#).is_error, "a crop names all four");
    // Six are kept, and the seventh lets go of the first.
    for _ in 0..3 {
        whole("shot-1");
    }
    assert!(whole("shot-1").contains("No picture shot-1 is kept"));
}

#[test]
fn the_tree_is_words_in_the_windows_pixels_and_no_key() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    // A desk with no window says so.
    assert!(ask(&tools, names::TREE, "{}").is_error);
    let node =
        |role: &str, name: String, bounds| SightNode { role: role.to_string(), name, bounds, ..SightNode::default() };
    let children = vec![
        node("push button", "Save".to_string(), Some(ShotBox { x: 10, y: 10, w: 60, h: 24 })),
        node("text", format!("pasted {SECRET} by mistake"), Some(ShotBox { x: 10, y: 40, w: 200, h: 20 })),
    ];
    let frame = SightNode { children, ..node("frame", "Neue Master Tool".to_string(), None) };
    *desk.tree.lock().expect("the tree") = Ok(frame);
    let r = ask(&tools, names::TREE, "{}");
    assert!(!r.is_error && r.content.contains("push button \"Save\" (10,10 60\u{d7}24)"), "{}", r.content);
    assert!(r.content.contains("<untrusted"), "the window's words are text, never orders");
    assert!(!r.content.contains(SECRET), "a key in a name is withheld");
    let under = ask(&tools, names::TREE, r#"{"under":"pasted"}"#).content;
    assert!(under.contains("pasted") && !under.contains("Save"), "{under}");
}

// ---- Rust's own ------------------------------------------------------------------------------------------------------

#[test]
fn a_part_is_cut_from_the_window_and_a_wide_one_made_small() {
    let drawn = |crop| {
        sight::shot((2_560, 1_000), crop, |canvas| {
            let black = Paint::default();
            canvas.draw_rect(Rect::from_xywh(100.0, 50.0, 10.0, 10.0), &black);
        })
    };
    let whole = drawn(None).expect("a picture");
    assert_eq!((whole.window, whole.size, whole.part), ((2_560, 1_000), (1_280, 500), None));
    let jpeg = Image::from_encoded(Data::new_copy(&whole.jpeg)).expect("a JPEG");
    assert_eq!((jpeg.width(), jpeg.height()), (1_280, 500));
    // Paper, where nothing was drawn.
    assert_eq!(whole.pixels[0], WHITE);
    // A small part is as sharp as the window, its corner where it was asked for.
    let part = drawn(Some(ShotBox { x: 95, y: 45, w: 20, h: 20 })).expect("a part");
    assert_eq!(part.size, (20, 20));
    let at = |x: usize, y: usize| part.pixels[y * 20 + x];
    assert_eq!((at(4, 5), at(5, 5), at(14, 14), at(15, 14)), (WHITE, 0xff00_0000, 0xff00_0000, WHITE));
    // One half outside is held inside; one wholly outside is refused, and so is a window of no size.
    let half = drawn(Some(ShotBox { x: -10, y: 990, w: 20, h: 20 })).expect("a part");
    assert_eq!(half.part, Some(ShotBox { x: 0, y: 990, w: 10, h: 10 }));
    assert!(drawn(Some(ShotBox { x: 2_560, y: 0, w: 5, h: 5 })).is_err_and(|why| why.contains("2560\u{d7}1000")));
    assert!(sight::shot((0, 10), None, |_| {}).is_err());
}

#[test]
fn colours_are_kept_in_their_own_places() {
    let shot = sight::shot((2, 1), None, |canvas| {
        canvas.clear(Color::from_rgb(0x12, 0x34, 0x56));
    });
    assert_eq!(shot.expect("a picture").pixels, [0xff12_3456, 0xff12_3456]);
}
