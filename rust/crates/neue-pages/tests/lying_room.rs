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
use neue_pages::world::Worlds;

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

/// The box a field is typed in, and what stands round it on the builder, whose deck keeps its room (B1298): the filters' numbers
/// and a group's name were typed blind under the keyboard of every phone, and of a tablet lying down.
#[test]
fn what_is_typed_on_the_builder_is_seen_over_the_keyboard() {
    const LOW: &str = "pool:filter:atk:low";
    let shapes = [
        (Form::Phone { tall: false }, (2100, 945), 200),
        (Form::Phone { tall: false }, (1680, 945), 200),
        (Form::Phone { tall: true }, (1080, 2400), 300),
        (Form::Tablet, (3360, 2100), 350),
    ];
    for (form, size, keyboard) in shapes {
        for field in [LOW, "draft:name"] {
            let mut w = Window::over(form, size, 2.625, PageId::Builder);
            if field == LOW {
                w.hands.app.builder.prefs.filters_open = true;
                w.settled();
                w.settled();
                let lists = ["scroll:pool-filters", "scroll:pool-head"];
                let list = lists.into_iter().find(|list| w.hands.page.whole(list).is_some()).expect("the filters' box");
                let (at, r) = (w.hands.page.whole(LOW).expect("the field"), w.hands.page.whole(list).expect("its box"));
                let was = w.hands.app.scrolls.get(list).copied().unwrap_or_default();
                w.hands.app.scrolls.insert(list.into(), was + at[3] - r[3]);
            } else {
                w.hands.app.builder.set_groups(true);
                w.hands.app.builder.start_draft(None);
            }
            w.settled();
            w.settled();
            w.tap(field);
            assert!(w.hands.shell.field(&w.hands.app).is_some(), "{form:?}: {field} has the keys");
            let deck = |w: &Window| w.hands.page.whole("card:main:0");
            let stood = deck(&w);
            w.hands.app.ime = (keyboard as f32 * 2.625) as i32;
            for _ in 0..3 {
                w.settled();
            }
            let clear = (size.1 - w.hands.app.ime) as f32;
            let seen = w.hands.page.press_at(field).expect("the field");
            let whole = w.hands.page.whole(field).expect("the field");
            // Its words, which stand in its middle.
            let words = f32::midpoint(whole[1], whole[3]) + 8.0 * 2.625;
            assert!(
                seen[3] <= clear && seen[3] >= words && seen[1] <= whole[1] + 1.0,
                "{form:?} {size:?}: {field} {whole:?}, seen {seen:?}, clear above {clear}"
            );
            assert_eq!(deck(&w), stood, "{form:?}: no card of the deck jumps");
            w.typed("7");
            w.settled();
            assert!(w.hands.shell.field(&w.hands.app).is_some_and(|said| said.ends_with('7')));
        }
    }
}

/// Every field on show in `w`, but for those `done` already, tapped with a keyboard `ime` pixels high: those that are not seen.
fn blind(w: &mut Window, ime: i32, how: &str, done: &mut Vec<String>) -> Vec<String> {
    let page = w.hands.shell.page();
    let fields = w.hands.page.presses().into_iter().filter(|(press, _)| press.text && !press.off);
    let fields: Vec<String> = fields.map(|(press, _)| press.name.clone()).collect();
    let mut hidden = Vec::new();
    for field in fields {
        let known = format!("{page:?} {field}");
        if done.contains(&known) {
            continue;
        }
        // Drawn up to, where it is further down.
        for _ in 0..3 {
            let round = w.hands.page.standing("scroll:", &field).unwrap_or_default();
            let cut = round.iter().rev().filter(|(list, ..)| !list.contains(":across:"));
            let cut = cut.map(|(list, seen, at)| (list.clone(), (at[3] - seen[3]).max(0.0)));
            let Some((list, by)) = cut.into_iter().find(|(_, by)| *by > 0.0) else { break };
            *w.hands.app.scrolls.entry(list).or_default() += by;
            w.settled();
        }
        if !w.hands.page.press_at(&field).is_some_and(|r| r[3] - r[1] > 20.0) {
            continue;
        }
        w.tap(&field);
        w.settled();
        if w.hands.shell.field(&w.hands.app).is_none() {
            continue;
        }
        w.hands.app.ime = ime;
        (0..4).for_each(|_| w.settled());
        let clear = (w.hands.size.1 - ime) as f32;
        // Its first line, which is where it is written in: 60 pixels down, or its middle.
        let seen = w.hands.page.press_at(&field).is_some_and(|[_, top, _, foot]| {
            foot - top >= 40.0 && f32::midpoint(top, foot).min(top + 60.0) + 21.0 <= clear
        });
        if !seen {
            hidden.push(format!("{known}, after {how}: {:?} over {clear}", w.hands.page.press_at(&field)));
        }
        done.push(known);
        w.hands.app.ime = 0;
        w.key("escape");
        w.settled();
    }
    hidden
}

/// The fields a page shows as it opens and those one tap away, on a phone held either way: each is seen as it is typed in,
/// whatever makes the room for it (B1298).
#[test]
fn every_field_is_seen_over_the_keyboard() {
    for (form, size, ime) in
        [(Form::Phone { tall: true }, (1080, 2400), 790), (Form::Phone { tall: false }, (2100, 945), 525)]
    {
        let (mut done, mut hidden) = (Vec::new(), Vec::new());
        for page in PageId::ALL {
            let make = || {
                let mut w = Window::over(form, size, 2.625, PageId::Builder);
                if page == PageId::World {
                    w.hands.app.with(|x: &mut Worlds, app| x.create(app, "Ponds", None, "user"));
                }
                w.go(page);
                w
            };
            let mut w = make();
            let opens = w.hands.page.presses().into_iter();
            let opens = opens.filter(|(p, r)| !p.off && !p.text && !p.holds() && r[2] > r[0]);
            // What stands round every page is asked once.
            let own =
                |name: &String| page == PageId::Builder || !["shell:", "ai:"].iter().any(|of| name.starts_with(of));
            let opens: Vec<String> = opens.map(|(press, _)| press.name.clone()).filter(own).collect();
            hidden.extend(blind(&mut w, ime, "opening", &mut done));
            for name in opens {
                let mut w = make();
                if w.has(&name) {
                    w.tap(&name);
                    w.settled();
                    hidden.extend(blind(&mut w, ime, &name, &mut done));
                }
            }
        }
        assert!(hidden.is_empty(), "{form:?}: {}", hidden.join("\n"));
        assert!(done.len() > 25, "{form:?}: {done:?}");
    }
}
