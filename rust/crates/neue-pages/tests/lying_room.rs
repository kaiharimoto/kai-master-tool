//! On a phone lying down, 640 by 360 dp with the letters at their own size, every part of a page or a dialog that scrolls has a
//! finger's height, once what stands over it is drawn up: its own lines never take all of it (B1059, B1261, B1262). And a field
//! typed in is seen over the soft keyboard, whether or not its page scrolls (B1263).
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::decks::{Scene, settle, shots_of};
use common::window::Window;
use neue_kit::layout::Placed;
use neue_pages::builder::Form;
use neue_pages::shell::PageId;

const LYING: Form = Form::Phone { tall: false };
const SIZE: (i32, i32) = (640, 360);
/// The least of a list a finger can use.
const FINGER: f32 = 40.0;

const SCENES: &[(&str, &[&str])] = &[
    ("decks", &["decks-phone", "history", "versions-phone", "crop-phone"]),
    ("format", &["format-phone", "event-phone", "matchups-phone"]),
    ("siding", &["siding-phone", "siding-list", "coverage-phone", "choose-phone", "opponent-phone"]),
    ("prep", &["plan-phone", "practice-phone", "drills-phone", "decklist-phone", "day-phone", "ledger-phone"]),
    ("shootout", &["setup", "results-phone", "trust-phone", "versus-choose", "trial-phone", "hands-phone"]),
    ("mapper", &["library-phone", "cards-phone", "starters-phone", "stress-phone", "puzzles-phone", "first-run-phone"]),
    ("settings", &["display-phone", "sync-webdav-phone", "start-phone"]),
    ("ai", &["words-phone", "course-watch-phone", "brain-phone", "notes-phone", "replays-phone"]),
];

/// The scene in that window, laid out with every box that scrolls down but `held` drawn up `by`.
fn laid(scene: &mut Scene, held: Option<&str>, by: f32) -> Placed {
    let window = &mut scene.framed;
    if let Some(held) = held {
        let names: Vec<String> = window.lay_out().targets("scroll:").into_iter().map(|(name, _)| name).collect();
        for name in names.into_iter().filter(|name| name != held) {
            window.app.scrolls.insert(name, by);
        }
    }
    drop(window.lay_out());
    settle(window);
    settle(window);
    window.lay_out()
}

/// The boxes that scroll down, and how much of each is seen: not the strip beside the page, a field's own or a note's.
fn seen(placed: &Placed) -> Vec<(String, f32)> {
    let counts = |name: &str| {
        ![
            "scroll:strip",
            "scroll:across:",
            "scroll:wall:",
            "scroll:prep:in:",
            "scroll:format:notes",
            "scroll:siding:note",
        ]
        .iter()
        .chain(&["scroll:siding:why", "scroll:dialog:across:", "scroll:mapper:asks", "scroll:settings:sync:"])
        .any(|not| name.starts_with(not))
    };
    let boxes = placed.targets("scroll:").into_iter().filter(|(name, _)| counts(name));
    boxes.map(|(name, r)| (name, r[3] - r[1])).collect()
}

#[test]
fn every_list_has_a_finger_s_height_on_a_phone_lying_down() {
    let mut short = Vec::new();
    for (page, names) in SCENES {
        let shots = shots_of(page);
        for name in *names {
            let one = shots.iter().find(|shot| shot.name == *name).unwrap_or_else(|| panic!("no {page}/{name}"));
            let mut scene = one.scene();
            neue_pages::places::as_the_studio(false);
            (scene.framed.size, scene.framed.density) = (SIZE, 1.0);
            scene.framed.app.builder.form = LYING;
            // What a dialog stands over is not looked at.
            let over = scene.framed.app.top_dialog().is_some();
            let boxes = seen(&laid(&mut scene, None, 0.0));
            for (list, tall) in boxes.into_iter().filter(|(list, _)| !over || list.starts_with("scroll:dialog:")) {
                let mut most = tall;
                for step in 1..10 {
                    if most >= FINGER {
                        break;
                    }
                    let placed = laid(&mut scene, Some(&list), step as f32 * 80.0);
                    most = seen(&placed)
                        .into_iter()
                        .filter(|(own, _)| *own == list)
                        .fold(most, |most, (_, t)| most.max(t));
                }
                if most < FINGER {
                    short.push(format!("{page}/{name}: {list} has {most} dp"));
                }
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn a_field_typed_in_is_seen_over_the_keyboard_of_a_phone_lying_down() {
    const KEYBOARD: i32 = 200;
    let clear = (SIZE.1 - KEYBOARD) as f32;
    for (page, field) in [(PageId::Decks, "decks:find"), (PageId::Settings, "settings:find")] {
        let mut window = Window::over(LYING, SIZE, 1.0, page);
        let stood = window.hands.page.whole(field).expect("the field");
        window.tap(field);
        window.hands.app.ime = KEYBOARD;
        window.settled();
        window.settled();
        let [_, top, _, foot] = window.hands.page.whole(field).expect("the field");
        assert!(foot <= clear && foot - top >= FINGER, "{field} from {top} to {foot} over {clear}");
        let was = stood[3] - stood[1];
        assert!((foot - top - was).abs() < 1.0, "{field} is {} dp tall, and was {was}", foot - top);
        window.typed("a");
        window.settled();
        let now = window.hands.page.whole(field).expect("the field");
        assert!((now[1] - top).abs() < 1.0, "{field} stays there as it is typed in: {now:?}");
        // And the page is back where it stood once the keyboard goes.
        window.hands.app.ime = 0;
        window.settled();
        window.settled();
        let now = window.hands.page.whole(field).expect("the field");
        assert!((now[1] - stood[1]).abs() < 1.0, "{field}, the keyboard gone: {now:?}");
    }
}

/// However wide it is held upright: there is height enough for the two there, and no width (critic A on B1262).
#[test]
fn two_parts_stand_side_by_side_only_on_a_phone_lying_down() {
    let shots = shots_of("ai");
    for name in ["course-watch-phone", "brain-phone"] {
        for (size, tall) in [((540, 960), true), (SIZE, false), ((568, 320), false)] {
            let one = shots.iter().find(|shot| shot.name == name).expect("the shot");
            let mut scene = one.scene();
            (scene.framed.size, scene.framed.density) = (size, 1.0);
            scene.framed.app.builder.form = Form::Phone { tall };
            let placed = laid(&mut scene, None, 0.0);
            let parts: Vec<_> = placed.targets("scroll:dialog:").into_iter().map(|(_, r)| r).collect();
            let apart = parts.iter().flat_map(|a| parts.iter().map(move |b| (a[0] - b[0]).abs()));
            let apart = apart.fold(0.0, f32::max);
            assert_eq!(apart > 100.0, !tall, "{name} at {size:?}: {parts:?}");
        }
    }
}
