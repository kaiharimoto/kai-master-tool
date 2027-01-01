//! On a phone lying down, 640 by 360 dp with the letters at their own size, every part of a page or a dialog that scrolls has a
//! finger's height, once what stands over it is drawn up: its own lines never take all of it (B1059, B1261, B1262). And a field
//! typed in is seen over the soft keyboard, whether or not its page scrolls (B1263).
#![cfg(target_os = "linux")]

use neue_core::settings::settings_catalog::SettingsTopic;
use neue_pages_common as common;

use common::decks::{Scene, settle, shots_of};
use common::window::Window;
use neue_kit::layout::Placed;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::library;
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
        .chain(&["scroll:siding:why", "scroll:dialog:across:"])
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

/// The deck on the builder saved, and eight copies of it.
fn saved(window: &mut Window) {
    let app = &mut window.hands.app;
    library::save_builder(app).expect("saved");
    let id = app.builder.deck_id.clone().expect("its id");
    for _ in 0..8 {
        library::duplicate(app, &id).expect("a copy");
    }
    window.settled();
}

/// The page's own lines left Decks 80 of 360 dp for its decks (LATER 48): they scroll away with them, and come back as they are wanted.
#[test]
fn decks_has_its_whole_page_for_its_decks_on_a_phone_lying_down() {
    for (form, size, lines) in [(LYING, SIZE, true), (Form::Phone { tall: true }, (360, 640), false)] {
        let mut window = Window::over(form, size, 1.0, PageId::Decks);
        saved(&mut window);
        let field = window.hands.page.whole("decks:find").expect("the field, as it opens");
        let list = |w: &Window| w.hands.page.targets("scroll:decks").remove(0).1;
        assert!(field[3] < size.1 as f32, "{form:?}: {field:?}");
        window.hands.app.scrolls.insert("scroll:decks".into(), 2_000.0);
        window.settled();
        let (field, list) = (window.hands.page.whole("decks:find").expect("the field"), list(&window));
        // Under the list's head they are drawn away with it; upright they stand over it.
        assert_eq!(field[1] < 0.0, lines, "{form:?}: {field:?} and a list drawn up, {list:?}");
        assert!(list[3] - list[1] > 200.0, "{form:?}: the decks have {list:?}");
    }
    // Typed in from below, the field comes back into sight.
    let mut window = Window::over(LYING, SIZE, 1.0, PageId::Decks);
    saved(&mut window);
    window.tap("decks:find");
    window.hands.app.scrolls.insert("scroll:decks".into(), 90.0);
    window.settled();
    window.typed("a");
    window.settled();
    window.settled();
    let bar = window.hands.page.targets("scroll:decks").first().map_or(0.0, |(_, at)| at[1]);
    let field = window.hands.page.whole("decks:find").expect("the field");
    assert!(field[1] >= bar - 1.0 && field[3] <= SIZE.1 as f32, "{field:?} under {bar}");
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

/// What `field` is scrolled in, drawn up until its foot is seen.
fn draw_up_to(w: &mut Window, field: &str) {
    for _ in 0..3 {
        let round = w.hands.page.standing("scroll:", field).unwrap_or_default();
        let cut = round.iter().rev().filter(|(list, ..)| !list.contains(":across:"));
        let cut = cut.map(|(list, seen, at)| (list.clone(), (at[3] - seen[3]).max(0.0)));
        let Some((list, by)) = cut.into_iter().find(|(_, by)| *by > 0.0) else { break };
        *w.hands.app.scrolls.entry(list).or_default() += by;
        w.settled();
    }
}

/// The box a field is typed in, and what stands round it on the builder, whose deck keeps its room (B1298): the filters' numbers
/// and a group's name were typed blind under the keyboard of every phone, and of a tablet lying down.
#[test]
fn what_is_typed_on_the_builder_is_seen_over_the_keyboard() {
    const LOW: &str = "pool:filter:atk:low";
    let shapes = [
        (Form::Phone { tall: false }, (2100, 945), 200, 1.0),
        (Form::Phone { tall: false }, (1680, 945), 200, 1.0),
        (Form::Phone { tall: true }, (1080, 2400), 300, 1.0),
        (Form::Tablet, (3360, 2100), 350, 1.0),
        // Where the keyboard leaves too little (B1342).
        (Form::Tablet, (3360, 2100), 350, 2.0),
        (Form::Phone { tall: true }, (945, 1680), 260, 1.0),
        (Form::Phone { tall: true }, (945, 1680), 260, 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 300, 2.0),
        (Form::Phone { tall: false }, (2100, 945), 230, 1.0),
        (Form::Phone { tall: false }, (2100, 945), 230, 2.0),
    ];
    let mut wrong = Vec::new();
    for (form, size, keyboard, letters) in shapes {
        for field in [LOW, "draft:name"] {
            let mut w = Window::over(form, size, 2.625, PageId::Builder);
            w.hands.app.update_settings(|s| s.text_scale = Some(letters));
            if field == LOW {
                w.hands.app.builder.prefs.filters_open = true;
                w.settled();
                w.settled();
                draw_up_to(&mut w, LOW);
            } else {
                w.hands.app.builder.set_groups(true);
                w.hands.app.builder.start_draft(None);
                w.settled();
                // The gaps between the groups have opened.
                w.hands.wait(1_000);
            }
            w.settled();
            w.settled();
            w.tap(field);
            if w.hands.shell.field(&w.hands.app).is_none() {
                let at = (w.hands.page.whole(field), w.hands.page.press_at(field));
                wrong.push(format!(
                    "{form:?} {size:?} {letters}: {field} takes no keys {at:?} {:?}",
                    w.hands.page.standing("scroll:", field)
                ));
                continue;
            }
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
            let words = f32::midpoint(whole[1], whole[3]) + 8.0 * 2.625 * letters;
            if !(seen[3] <= clear && seen[3] >= words && seen[1] <= whole[1] + 1.0) {
                wrong.push(format!(
                    "{form:?} {size:?} {letters}: {field} {whole:?}, seen {seen:?}, clear above {clear}"
                ));
            }
            assert_eq!(deck(&w), stood, "{form:?}: no card of the deck jumps");
            w.typed("7");
            w.settled();
            assert!(w.hands.shell.field(&w.hands.app).is_some_and(|said| said.ends_with('7')));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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
        draw_up_to(w, &field);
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

/// The fields a page shows as it opens and those one tap away, in a window like this: each is seen as it is typed in, whatever
/// makes the room for it (B1298).
fn every_field((form, size, keyboard, letters): (Form, (i32, i32), i32, f32)) {
    let ime = (keyboard as f32 * 2.625) as i32;
    let (mut done, mut hidden) = (Vec::new(), Vec::new());
    for page in PageId::ALL {
        let make = || {
            let mut w = Window::over(form, size, 2.625, PageId::Builder);
            w.hands.app.update_settings(|s| s.text_scale = Some(letters));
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
        let own = |name: &String| page == PageId::Builder || !["shell:", "ai:"].iter().any(|of| name.starts_with(of));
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
    assert!(hidden.is_empty(), "{form:?} {size:?} {letters}: {}", hidden.join("\n"));
    assert!(done.len() > 25, "{form:?}: {done:?}");
}

#[test]
fn every_field_is_seen_over_the_keyboard_of_a_phone_upright() {
    every_field((Form::Phone { tall: true }, (1080, 2400), 300, 1.0));
}

#[test]
fn every_field_is_seen_over_the_keyboard_of_a_phone_lying_down() {
    every_field((LYING, (2100, 945), 200, 1.0));
}

#[test]
fn every_field_is_seen_over_the_keyboard_of_a_small_phone() {
    every_field((Form::Phone { tall: true }, (945, 1680), 260, 1.0));
}

#[test]
fn every_field_is_seen_over_the_keyboard_with_the_largest_letters() {
    every_field((Form::Phone { tall: true }, (1080, 2400), 300, 2.0));
}

/// And every field of each topic of Settings, whoever holds it: the lab's budget, the Lounge's and the runs' were typed behind the keyboard.
#[test]
fn every_field_of_settings_is_seen_over_the_keyboard() {
    let mut hidden = Vec::new();
    for (form, size, ime) in [(Form::Phone { tall: true }, (945, 1680), 682), (LYING, (2100, 945), 525)] {
        let mut done = Vec::new();
        for topic in SettingsTopic::ENTRIES {
            let mut w = Window::over(form, size, 2.625, PageId::Builder);
            w.hands.app.go_to_settings(topic);
            (0..3).for_each(|_| w.settled());
            hidden.extend(blind(&mut w, ime, &format!("{form:?} {}", topic.name()), &mut done));
        }
        for held in ["settings:lab:", "settings:lounge:"] {
            assert!(done.iter().any(|field| field.contains(held)), "{form:?} {held}: {done:?}");
        }
    }
    assert!(hidden.is_empty(), "{}", hidden.join("\n"));
}

/// The log's box, low in its column beside a table to test a deck on: two taps from the page, so no other of these comes to it
/// (B1342).
#[test]
fn the_log_is_written_in_over_the_keyboard_of_a_phone_lying_down() {
    let mut w = Window::over(LYING, (2100, 945), 2.625, PageId::Duel);
    for name in ["duel:test", "duel:bar:log"] {
        w.tap(name);
        w.settled();
    }
    let mut done = Vec::new();
    let hidden = blind(&mut w, 525, "the log", &mut done);
    assert!(hidden.is_empty() && done.iter().any(|field| field.ends_with("duel:say")), "{hidden:?} of {done:?}");
}

/// And every field of the search pop-out, to the last number of its filters, with letters of either size.
#[test]
fn the_search_pop_out_is_typed_in_over_the_keyboard_of_a_phone_lying_down() {
    for letters in [1.0, 2.0] {
        let open = || {
            let mut w = Window::over(LYING, (2100, 945), 2.625, PageId::Builder);
            w.hands.app.update_settings(|s| s.text_scale = Some(letters));
            w.hands.dispatch(Input::Key("f", true, true, false));
            w.settled();
            if !w.has("studio:filter:atk:low") {
                draw_up_to(&mut w, "studio:filters");
                w.tap("studio:filters");
            }
            (0..2).for_each(|_| w.settled());
            w
        };
        let fields = open().hands.page.presses().into_iter().map(|(press, _)| press.clone()).collect::<Vec<_>>();
        let fields: Vec<_> = fields.into_iter().filter(|p| p.text && p.name.starts_with("studio:")).collect();
        assert!(fields.len() >= 5, "{letters}: {fields:?}");
        for field in fields.iter().map(|press| press.name.as_str()) {
            let mut w = open();
            draw_up_to(&mut w, field);
            w.tap(field);
            w.hands.app.ime = 525;
            (0..4).for_each(|_| w.settled());
            w.typed("7");
            (0..2).for_each(|_| w.settled());
            assert!(w.hands.shell.field(&w.hands.app).is_some_and(|said| said.ends_with('7')), "{letters}: {field}");
            let [_, top, _, foot] = w.hands.page.press_at(field).expect("the field");
            assert!(foot - top > 60.0 && foot <= 420.0, "{letters}: {field} from {top} to {foot}");
        }
    }
}

/// What is watched on a phone never takes the table's place: across a phone lying down a replay's bar with its review left the table
/// sixty dp, with both players' life points over each other, and upright large letters did the same (LATER 48, 52).
#[test]
fn a_replay_and_a_match_watched_leave_the_table_its_room() {
    let shots = shots_of("duel");
    for name in ["replay-phone", "replay-review-phone", "match-live-phone", "match-over-phone"] {
        for size in [(360, 740), (412, 892), (640, 360), (740, 360), (892, 412)] {
            for letters in [1.0, 2.0] {
                let mut scene = shots.iter().find(|shot| shot.name == name).expect("the shot").scene();
                let w = &mut scene.framed;
                (w.size, w.density, w.app.font_scale) = (size, 1.0, letters);
                w.app.builder.form = Form::Phone { tall: size.1 > size.0 };
                settle(w);
                settle(w);
                let at = format!("{name} {size:?} x{letters}");
                let placed = w.lay_out();
                let table = placed.whole("duel:table").expect("the table");
                // The smallest phone lying down has no column beside its table: its rows have their share alone.
                let least = if size.1 > size.0 {
                    300.0
                } else if size.0 < 700 {
                    150.0
                } else {
                    size.1 as f32 * 0.8
                };
                assert!(table[3] - table[1] >= least, "{at}: the table has {} dp", table[3] - table[1]);
                if let (Some(near), Some(far)) = (placed.whole("duel:score:0"), placed.whole("duel:score:1")) {
                    assert!(near[1] >= far[3] || far[1] >= near[3], "{at}: life points at {near:?} and {far:?}");
                }
                if name.starts_with("match") && least > 160.0 && size.0 > size.1 {
                    let logs = [placed.whole("duel:bar:log"), placed.whole("duel:tab:1")];
                    assert_eq!(logs.iter().flatten().count(), 1, "{at}: one Log, {logs:?}");
                }
                for ends in ["duel:replay:close", "duel:replay:better", "duel:match:stop"] {
                    let Some(r) = placed.whole(ends) else { continue };
                    assert!(r[0] >= 0.0 && r[2] <= size.0 as f32 + 1.0, "{at}: {ends} is at {r:?}");
                }
            }
        }
    }
}

/// What is done with the replay is in sight there with letters of their own size, and what is said of the moment goes on under a
/// finger; with large letters a finger draws them all up.
#[test]
fn a_replay_s_rows_are_a_finger_s_beside_the_table() {
    let shots = shots_of("duel");
    for (size, letters) in [((740, 360), 1.0), ((892, 412), 1.0), ((740, 360), 2.0)] {
        let mut scene = shots.iter().find(|shot| shot.name == "replay-review-phone").expect("the shot").scene();
        let w = &mut scene.framed;
        (w.size, w.density, w.app.font_scale) = (size, 1.0, letters);
        w.app.builder.form = LYING;
        settle(w);
        settle(w);
        let rows = w.lay_out().whole("scroll:duel:rows").expect("they scroll");
        let sight = |w: &common::frame::Framed, what: &str| {
            w.lay_out().press_at(what).is_some_and(|r| r[3] - r[1] > 30.0 && r[2] <= rows[2] + 1.0)
        };
        let ways = ["note", "cut", "branch", "review", "solve"].map(|way| format!("duel:replay:{way}"));
        if letters <= 1.0 {
            for way in &ways {
                assert!(sight(w, way), "{size:?}: {way} is in sight");
            }
            assert!(sight(w, "duel:replay:better"), "{size:?}: the better line is in sight");
        }
        let (x, low) = (f32::midpoint(rows[0], rows[2]), rows[3] - 10.0);
        for step in 0..=10_i16 {
            let phase = match step {
                0 => FingerPhase::Down,
                10 => FingerPhase::Up,
                _ => FingerPhase::Moved,
            };
            let y = low - f32::from(step) * 12.0;
            let time = 5_000 + i64::from(step) * 16;
            w.dispatch_at(Input::Finger(Finger { id: 0, phase, x, y, time }), time);
        }
        settle(w);
        assert!(w.app.scrolled("scroll:duel:rows") > 40, "{size:?}: {}", w.app.scrolled("scroll:duel:rows"));
        w.app.scrolls.insert("scroll:duel:rows".into(), 4_000.0);
        settle(w);
        settle(w);
        assert!(letters <= 1.0 || ways.iter().any(|way| sight(w, way)), "{size:?}, letters x{letters}");
    }
}

/// Ai's conversation had ninety of a phone's 360 dp lying down, and forty with letters twice their size: the box stands beside it (LATER
/// 48, 52), with all that goes with it in sight or a finger's draw away. While it is written in it is over the keyboard, as it was.
#[test]
fn ai_s_conversation_has_the_height_of_a_phone_lying_down() {
    let shots = shots_of("ai");
    for name in ["words-phone", "tables-phone", "listening-phone"] {
        for size in [(640, 360), (740, 360), (892, 412)] {
            for letters in [1.0, 2.0] {
                let mut scene = shots.iter().find(|shot| shot.name == name).expect("the shot").scene();
                let w = &mut scene.framed;
                (w.size, w.density, w.app.font_scale) = (size, 1.0, letters);
                w.app.builder.form = LYING;
                settle(w);
                settle(w);
                let at = format!("{name} {size:?} x{letters}");
                let placed = w.lay_out();
                let talk = placed.whole("scroll:ai").expect("the conversation");
                assert!(talk[3] - talk[1] >= size.1 as f32 * 0.8, "{at}: {talk:?}");
                for one in ["ai:box", "ai:picture", "ai:speak", "ai:talk", "ai:send"] {
                    let r = placed.whole(one).unwrap_or_else(|| panic!("{at}: no {one}"));
                    assert!(r[0] >= 0.0 && r[2] <= talk[0] + 1.0 && r[2] - r[0] >= 24.0, "{at}: {one} at {r:?}");
                }
                let send = placed.press_at("ai:send").expect("Send");
                assert!(send[3] - send[1] >= 24.0, "{at}: Send is in sight, {send:?}");
                drop(placed);
                if name == "words-phone" {
                    w.press("ai:box");
                    w.app.ime = size.1 * 9 / 20;
                    settle(w);
                    let written = w.lay_out().whole("ai:box").expect("the box");
                    assert!(written[3] <= (size.1 - w.app.ime) as f32 && written[1] > 0.0, "{at}: {written:?}");
                }
            }
        }
    }
}
