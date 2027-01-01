//! Setup on opening, pressed as a window presses it: which steps are heard by whom, each choice made there and then, the ways
//! on, back and out, and it in a short window and at 360 dp.

use neue_pages_common as common;

use std::sync::Arc;

use common::lounge::Door;
use common::mouth::{Mouth, until};
use common::takes::MadeUp;
use common::window::Window;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::start::start_steps::StartStep;
use neue_core::stored::generated::NeueTheme;
use neue_pages::ai::{hands, hearing};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::lounge::center::{self, Center, PASSCODE};
use neue_pages::menus::Ask;
use neue_pages::present::takes::recorded_with;
use neue_pages::shell::PageId;
use neue_pages::start;
use neue_store::secrets::Secrets;
use neue_takes::capture::Capture;

const PHONE: Form = Form::Phone { tall: true };
const BODY: &str = "scroll:dialog:start";
const PASS: &str = "start:lounge:passcode";
const KEEPS: &str = "start:lounge:keep";
const WELCOME: &str = "Welcome to Neue Master Tool";

/// A window of version 0.4.0 with nothing seen and no decks, as someone new opens it.
fn sized(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::bare(form, size, density);
    window.hands.app.version = "0.4.0".into();
    recorded_with(&mut window.hands.app, Arc::new(MadeUp::default()));
    window.hands.app.take_unsaved();
    window
}

/// The same at a desk, which has a way to a door.
fn desk() -> Window {
    let mut window = sized(Form::Desk, (1920, 1080), 1.0);
    with_a_door(&mut window);
    window
}

fn with_a_door(window: &mut Window) {
    let secrets = Secrets::new(window.hands.app.folder.clone().expect("a folder"), None);
    center::opened_by(&mut window.hands.app, Box::new(Door::default()), secrets);
}

fn offered(window: &mut Window, again: bool) {
    start::offer(&mut window.hands.app, again);
    window.settled();
}

fn done(window: &Window) -> Vec<String> {
    window.hands.app.settings().start.done.clone()
}

fn seen(window: &Window) -> String {
    window.hands.app.settings().start.seen.clone()
}

/// The steps listed beside the one in hand, by their numbers.
fn listed(window: &Window) -> Vec<String> {
    let said = window.said();
    let from = said.iter().position(|said| said == "Setting up" || said == "To set up").expect("the list");
    let number = |at: usize| format!("{at:02}");
    (1..)
        .zip(said[from + 1..].chunks(2))
        .take_while(|(at, pair)| pair[0] == number(*at))
        .map(|(_, pair)| pair[1].clone())
        .collect()
}

const ALL: [&str; 11] = [
    "Light or dark",
    "What you play",
    "Your decks",
    "Every device",
    "Ai",
    "Offline art",
    "Keys and voice",
    "Ai World",
    "Camera",
    "The Lounge",
    "Seminars",
];

#[test]
fn someone_new_hears_of_everything_in_order_and_marks_each() {
    let mut window = desk();
    offered(&mut window, false);
    assert!(start::open(&window.hands.app));
    assert_eq!(listed(&window), ALL);
    window.is_set(&[("l", WELCOME), ("lq", "Setting up"), ("lq", "1 of 11"), ("T", "Welcome."), ("t", "Later")]);
    window.is_set(&[("l", "01"), ("tm", "Light or dark"), ("lq", "02"), ("tq", "What you play")]);
    assert!(!window.has("start:back") && !window.has("start:skip") && window.has("start:next"));
    assert_eq!(seen(&window), "", "it is seen once it is over, and no sooner");
    // What the app asks the network for by itself is said before anything else is.
    assert!(window.mentions("YGOPRODeck can tell which cards you looked at"));
    window.click("start:privacy");
    assert!(matches!(&window.asked()[..], [Ask::Browse(url)] if url.ends_with("/privacy.html")));
    assert!(start::open(&window.hands.app), "and the setup stays as it was");
    // Each in turn, and what it is called over it.
    let titles = [
        "What do you play?",
        "Bring your decks",
        "Your decks on every device",
        "Meet Ai",
        "Every card's picture, offline",
        "Duel by keys and voice",
        "Ai's own computer",
        "Record deck profiles with your camera",
        "Duel friends from their browsers",
        "Teach Ai in a seminar",
    ];
    for (at, title) in (2..).zip(titles) {
        window.click("start:next");
        window.is_set(&[("lq", &format!("{at} of 11")), ("T", title)]);
        assert!(!window.says("Welcome.") && window.has("start:back") && window.has("start:skip"));
        window.is_set(&[
            ("l", &format!("{:02}", at - 1)),
            ("t", ALL[at - 2]),
            ("l", &format!("{at:02}")),
            ("tm", ALL[at - 1]),
        ]);
    }
    assert!(window.says("Done") && !window.says("Next"));
    assert_eq!(done(&window), ["look", "play", "decks", "sync", "ai", "art", "voice", "world", "record", "lounge"]);
    let wakes = window.hands.shell.wakes(&window.hands.app, window.hands.clock + 60_000);
    assert_eq!(wakes, None, "nothing of it asks for a frame");
    window.click("start:next");
    assert!(!start::open(&window.hands.app) && window.hands.shell.page() == PageId::Builder);
    assert_eq!(seen(&window), "0.4.0");
    assert!(window.hands.app.take_unsaved(), "and that is kept");
    // Opened again there is nothing to say.
    offered(&mut window, false);
    assert!(!start::open(&window.hands.app) && !window.hands.app.unsaved());
}

#[test]
fn someone_updating_hears_only_of_what_came_since() {
    let mut window = desk();
    window.hands.app.update_settings(|s| s.start.seen = "0.3.9".into());
    offered(&mut window, false);
    let since = ["Every device", "Ai", "Keys and voice", "Ai World", "Camera", "The Lounge", "Seminars"];
    assert_eq!(listed(&window), since, "all came with 0.4.0");
    for _ in since {
        window.click("start:skip");
    }
    let seven = ["sync", "ai", "voice", "world", "record", "lounge", "seminar"].map(str::to_string);
    assert_eq!((done(&window), seen(&window).as_str()), (seven.to_vec(), "0.4.0"));
    // With nothing new since, the version is simply seen.
    let mut window = desk();
    window.hands.app.update_settings(|s| {
        s.start.seen = "0.3.9".into();
        s.start.done = ["sync", "ai", "voice", "world", "record", "lounge", "seminar"].map(String::from).to_vec();
    });
    window.hands.app.take_unsaved();
    offered(&mut window, false);
    assert!(!start::open(&window.hands.app));
    assert_eq!((seen(&window).as_str(), window.hands.app.take_unsaved()), ("0.4.0", true));
    // The same version opened again changes nothing, and an older one offers nothing and leaves what the newer one had seen: it
    // wrote its own number, and the newer one then offered its setup again (B110).
    offered(&mut window, false);
    assert_eq!((seen(&window).as_str(), window.hands.app.unsaved()), ("0.4.0", false));
    window.hands.app.version = "0.3.0".into();
    offered(&mut window, false);
    assert!(!start::open(&window.hands.app));
    assert_eq!((seen(&window).as_str(), window.hands.app.unsaved()), ("0.4.0", false));
    window.hands.app.version = "0.4.0".into();
    offered(&mut window, false);
    assert!(!start::open(&window.hands.app), "and the newer one, opened again, has nothing new to offer");
    // Settings that were never opened by a version, over decks: not someone new, so only the steps that are here.
    let mut window = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Format);
    window.hands.app.version = "0.4.0".into();
    window.hands.app.update_settings(|s| s.ai.enabled = false);
    offered(&mut window, false);
    assert_eq!(
        listed(&window),
        ["What you play", "Every device", "Keys and voice", "Seminars"],
        "the look is for someone new, and there are decks"
    );
    assert!(window.says("New since you last opened it \u{b7} 0.4.0") && window.says("To set up"));
    window.is_set(&[("lq", "1 of 4")]);
    assert!(!window.says("Welcome.") && !window.has("start:back"));
    for _ in 0..3 {
        window.click("start:skip");
    }
    window.is_set(&[("lq", "4 of 4"), ("tm", "Done")]);
    window.click("start:skip");
    assert_eq!((done(&window).join(" ").as_str(), seen(&window).as_str()), ("play sync voice seminar", "0.4.0"));
    assert_eq!(window.hands.shell.page(), PageId::Format, "and the page is where it was");
}

#[test]
fn someone_new_on_a_phone_hears_nothing_of_what_a_phone_never_has() {
    let mut window = sized(PHONE, (1080, 2400), 2.625);
    window.hands.app.android = true;
    offered(&mut window, false);
    assert!(window.says("1 of 7") && !window.says("Setting up"));
    let mut said = Vec::new();
    for _ in 0..7 {
        said.extend(window.said().into_iter().filter(|said| {
            ["Duel by keys and voice", "Record deck profiles with your camera"].contains(&said.as_str())
        }));
        if !said.is_empty() {
            // What is there to record with is found on a thread, and makes the step taller than the window.
            until(&mut window, "the camera", |window| window.mentions("Made-up eye"));
            let (_, most) = window.hands.page.scroll(BODY).expect("the step");
            window.hands.app.scrolls.insert(BODY.into(), most as f32);
            window.settled();
        }
        window.tap("start:next");
    }
    assert_eq!(said, ["Record deck profiles with your camera"]);
    assert!(!start::open(&window.hands.app), "{:?}", window.said());
}

#[test]
fn asked_for_again_it_offers_what_was_skipped_but_not_what_is_settled() {
    let mut window = desk();
    offered(&mut window, false);
    for _ in 0..11 {
        window.click("start:next");
    }
    assert!(!start::open(&window.hands.app));
    offered(&mut window, true);
    // All of them but the pictures: left without a yes they are off, and Settings has their switch.
    let again: Vec<&str> = ALL.into_iter().filter(|step| *step != "Offline art").collect();
    assert_eq!(listed(&window), again);
    window.click("start:later");
    // What a person has settled is not asked.
    window.hands.app.update_settings(|s| {
        s.ai.enabled = false;
        s.hd_art = false;
        s.sync.service = "folder".into();
        s.genesys = true;
        s.record.chosen = true;
    });
    offered(&mut window, true);
    assert_eq!(listed(&window), ["Light or dark", "Your decks", "Keys and voice", "The Lounge", "Seminars"]);
    window.click("start:next");
    window.click("start:back");
    window.is_set(&[("lq", "1 of 5"), ("tm", "Light or dark")]);
    window.click("start:later");
    window.hands.app.update_settings(|s| {
        s.genesys = false;
        s.legal_as_of = "2005-04-01".into();
        s.ai.enabled = true;
        s.ai.name = "Bram".into();
        s.world.python = true;
    });
    offered(&mut window, true);
    let said = ["Light or dark", "Your decks", "Bram", "Keys and voice", "The Lounge", "Seminars"];
    assert_eq!(listed(&window), said, "a day chosen is a list chosen");
}

#[test]
fn later_esc_back_and_a_page_turned_to_put_it_away_with_nothing_marked() {
    type Way = fn(&mut Window);
    let ways: [(&str, Way); 4] = [
        ("Later", |window| window.click("start:later")),
        ("Esc", |window| window.key("escape")),
        ("Back", |window| assert!(window.hands.shell.back(&mut window.hands.app))),
        ("a page", |window| window.hands.app.go(PageId::Decks, None)),
    ];
    for (name, way) in ways {
        let mut window = desk();
        offered(&mut window, false);
        window.click("start:next");
        way(&mut window);
        window.settled();
        assert!(!start::open(&window.hands.app), "{name}");
        assert_eq!((done(&window), seen(&window).as_str()), (vec!["look".to_string()], "0.4.0"), "{name}");
        let page = if name == "a page" { PageId::Decks } else { PageId::Builder };
        assert_eq!(window.hands.shell.page(), page);
        offered(&mut window, false);
        assert!(!start::open(&window.hands.app), "{name}: it does not come by itself again");
    }
}

#[test]
fn the_page_under_it_hears_nothing() {
    let mut window = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Format);
    window.hands.app.version = "0.4.0".into();
    let cards = window.hands.main();
    window.hands.app.go(PageId::Builder, None);
    window.settled();
    offered(&mut window, false);
    for at in [(300.0, 300.0), (1000.0, 1000.0), (1800.0, 200.0)] {
        window.click_at(at, Button::Primary);
        window.click_at(at, Button::Secondary);
    }
    for key in ["1", "2", "g", "slash", "tab"] {
        window.key(key);
    }
    assert!(start::open(&window.hands.app) && window.hands.main() == cards);
    assert_eq!(window.hands.shell.page(), PageId::Builder);
    assert!(window.hands.app.menu.is_none() && window.hands.shell.field(&window.hands.app).is_none());
}

#[test]
fn a_look_and_a_foil_are_chosen_there_and_then() {
    let mut window = desk();
    window.hands.app.update_settings(|s| s.foil = "holo".into());
    window.hands.app.take_unsaved();
    offered(&mut window, false);
    window.is_set(&[("tm", "Light"), ("tq", "Dark"), ("tm", "Holographic"), ("tq", "Classic"), ("tq", "Off")]);
    window.click("start:theme:0");
    window.click("start:foil:0");
    assert!(!window.hands.app.unsaved(), "the ones in force change nothing");
    window.click("start:theme:1");
    assert_eq!(window.hands.app.settings().theme, NeueTheme::Ink);
    window.is_set(&[("tm", "Dark"), ("tq", "Light")]);
    window.click("start:foil:2");
    assert_eq!(window.hands.app.settings().foil, "off");
    window.click("start:foil:1");
    assert_eq!(window.hands.app.settings().foil, "classic");
    window.click("start:theme:0");
    assert_eq!(window.hands.app.settings().theme, NeueTheme::Paper);
    assert!(window.says("1 of 11"), "a choice stays on its step");
}

#[test]
fn what_is_played_is_chosen_there_and_a_cap_typed() {
    let mut window = desk();
    offered(&mut window, false);
    window.click("start:next");
    window.is_set(&[("tm", "TCG"), ("tq", "OCG"), ("tq", "Genesys")]);
    assert!(window.says("The TCG's Forbidden & Limited List, and the cards released in the TCG."));
    window.click("start:play:1");
    window.is_set(&[("tm", "OCG"), ("tq", "TCG")]);
    assert!(window.says("The OCG's Forbidden & Limited List, and the cards released in the OCG."));
    assert!(!window.has("rules:cap") && !window.hands.app.settings().genesys);
    window.click("start:play:2");
    assert!(window.hands.app.settings().genesys && window.mentions("Konami's points format"));
    window.click("rules:cap");
    let cap = |window: &Window| window.hands.app.settings().genesys_cap;
    let was = cap(&window).to_string();
    assert_eq!(window.hands.shell.field(&window.hands.app), Some(was.as_str()));
    window.hands.dispatch(Input::Query("2x50"));
    assert_eq!((window.hands.shell.field(&window.hands.app), cap(&window)), (Some("250"), 250));
    window.hands.dispatch(Input::Query("5"));
    assert_eq!(cap(&window), 250, "too low a cap waits for the rest of it");
    window.typed("0");
    assert_eq!(cap(&window), 50);
    // Another choice lets go of the field, and of a cap that is out of range.
    window.click("start:play:0");
    assert!(window.hands.shell.field(&window.hands.app).is_none() && !window.has("rules:cap"));
    assert!(!window.hands.app.settings().genesys);
    // The field again, left for the next step.
    window.click("start:play:2");
    window.click("rules:cap");
    window.click("start:next");
    assert!(window.says("Bring your decks") && window.hands.shell.field(&window.hands.app).is_none());
}

#[test]
fn a_past_list_is_opened_on_the_builder_once_the_setup_is_over() {
    let legality = |window: &Window| window.set().contains(&"T Legality".to_string());
    // By the last step's Done, and by Later.
    for later in [false, true] {
        let mut window = desk();
        window.go(PageId::Decks);
        offered(&mut window, false);
        window.click("start:next");
        window.click("start:past");
        assert!(window.says("3 of 11") && !legality(&window), "it goes on to the next step");
        assert_eq!(done(&window), ["look", "play"]);
        if later {
            window.click("start:later");
        } else {
            for _ in 0..9 {
                window.click("start:next");
            }
        }
        window.settled();
        assert!(!start::open(&window.hands.app) && window.hands.shell.page() == PageId::Builder);
        assert!(legality(&window), "{:?}", window.said());
    }
    // Asked for on the only step, it opens at once; and not asked for, it does not.
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Play], 0);
    window.settled();
    window.click("start:past");
    window.settled();
    assert!(legality(&window));
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Play], 0);
    window.settled();
    window.click("start:next");
    window.settled();
    assert!(!legality(&window) && !start::open(&window.hands.app));
}

#[test]
fn a_deck_is_brought_from_a_file_without_leaving_the_step() {
    let mut window = desk();
    offered(&mut window, false);
    window.click("start:next");
    window.click("start:next");
    assert!(!window.mentions("QR"), "there is no camera on a desk");
    window.click("start:import");
    assert_eq!(window.asked(), [Ask::ImportFile]);
    assert!(start::open(&window.hands.app) && window.says("3 of 11"));
    window.hands.app.android = true;
    window.settled();
    assert!(window.mentions(", or scan a deck's QR code from Import."));
}

#[test]
fn a_short_window_scrolls_a_step_and_keeps_its_way_out_in_sight() {
    let mut window = sized(Form::Desk, (900, 300), 1.0);
    offered(&mut window, false);
    let page = &window.hands.page;
    let (seen, next) = (page.whole(BODY).expect("the step"), page.whole("start:next").expect("the way on"));
    assert!(
        next[3] > seen[3] && [seen[1], seen[3]].map(f32::to_bits) == [48.0_f32, 300.0].map(f32::to_bits),
        "{next:?} {seen:?}"
    );
    window.point((600.0, 200.0));
    let wheel = neue_pages::desk::Wheel {
        notches: 100.0,
        shift: false,
        system: neue_pages::desk::WheelSystem::Windows,
        lines: 3.0,
    };
    window.hands.dispatch(Input::Wheel(wheel));
    let (_, most) = window.hands.page.scroll(BODY).expect("the step");
    assert!(most > 0 && window.hands.app.scrolled(BODY) == most, "{most} {}", window.hands.app.scrolled(BODY));
    // Put away and offered again it begins at its top.
    window.click("start:later");
    offered(&mut window, true);
    assert_eq!(window.hands.app.scrolled(BODY), 0);
    window.point((600.0, 200.0));
    window.hands.dispatch(Input::Wheel(wheel));
    assert_eq!(window.hands.app.scrolled(BODY), window.hands.page.scroll(BODY).expect("the step").1);
    // Later stays where it is, at the top.
    let later = window.hands.page.press_at("start:later").expect("Later");
    assert!(later[1] >= 0.0 && later[3] <= 48.0);
    window.click("start:next");
    assert_eq!(done(&window), ["look"]);
    // A turn over a row that goes across goes to the step it is in.
    window.hands.app.scrolls.remove(BODY);
    window.settled();
    let row = window.hands.page.targets("scroll:dialog:across:start:play:").remove(0).1;
    window.point((row[0] + 20.0, f32::midpoint(row[1], row[3]).min(290.0)));
    window.hands.dispatch(Input::Wheel(neue_pages::desk::Wheel { notches: 1.0, ..wheel }));
    assert!(window.hands.app.scrolled(BODY) > 0);
}

#[test]
fn the_steps_are_listed_beside_it_from_840_dp() {
    for (width, wide) in [(839, false), (840, true)] {
        let mut window = sized(Form::Desk, (width, 900), 1.0);
        offered(&mut window, false);
        assert_eq!(window.says("Setting up"), wide, "{width}");
        if wide {
            let read = window.hands.page.readings();
            // The last of the numeral's, since the page under it has one too.
            let left = |words: &str| read.iter().rfind(|read| read.value == words).expect("listed").exact[0].to_bits();
            assert_eq!(left("Setting up"), left("01"), "its heading over its numerals");
        }
        // The step is no wider than 600 dp, in the middle of what is left.
        let step = window.hands.page.whole("start:next").expect("the way on");
        assert!(step[2] <= width as f32 - 16.0);
    }
}

#[test]
fn a_finger_runs_a_step_up_and_a_row_across_whichever_way_it_goes() {
    let mut window = sized(PHONE, (360, 400), 1.0);
    window.hands.app.font_scale = 2.0;
    window.hands.app.update_settings(|s| s.foil = "holo".into());
    offered(&mut window, false);
    let across = "scroll:dialog:across:start:foil:";
    let down = window.hands.page.whole(across).expect("the row")[1];
    window.hands.app.scrolls.insert(BODY.into(), down - 200.0);
    window.settled();
    let row = window.hands.page.targets(across).remove(0).1;
    let at = (row[0] + 60.0, f32::midpoint(row[1], row[3]));
    assert!(window.hands.page.scroll(across).expect("the row").1 > 0, "too long for the window");
    let was = window.hands.app.scrolled(BODY);
    window.hands.drag(at, (at.0 - 40.0, at.1 - 4.0), 8);
    let along = window.hands.app.scrolled(across);
    assert!(along > 0 && window.hands.app.scrolled(BODY) == was, "{along} {was} {row:?}");
    window.hands.drag(at, (at.0 - 4.0, at.1 + 60.0), 8);
    assert!(window.hands.app.scrolled(BODY) < was && window.hands.app.scrolled(across) == along);
    assert_eq!(window.hands.app.settings().foil, "holo", "and chooses nothing");
}

#[test]
fn a_phone_of_360_dp_holds_every_step_and_scrolls_a_row_too_long_for_it() {
    let mut window = sized(PHONE, (360, 640), 1.0);
    with_a_door(&mut window);
    offered(&mut window, false);
    for at in 1..=11 {
        assert!(window.says(&format!("{at} of 11")), "{at}: {:?}", window.said());
        for read in window.hands.page.readings() {
            assert!(read.exact[2] <= 360.0, "{:?} at {:?}", read.value, read.exact);
        }
        let later = window.hands.page.press_at("start:later").expect("Later has its width");
        assert!(later[2] <= 360.0 && later[2] - later[0] > 20.0);
        // The way on, wherever it is scrolled to.
        let (_, most) = window.hands.page.scroll(BODY).expect("the step");
        window.hands.app.scrolls.insert(BODY.into(), most as f32);
        window.settled();
        if at == 2 {
            assert!(window.mentions("the line under the deck's name, or More \u{203a} Legality."));
        }
        if at < 11 {
            window.tap("start:next");
        }
    }
    window.tap("start:next");
    assert!(!start::open(&window.hands.app) && seen(&window) == "0.4.0");
}

#[test]
fn ai_is_set_up_from_its_step_and_the_next_waits_under_it() {
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Ai, StartStep::Play], 0);
    window.settled();
    assert!(
        window.says("Off hides every trace of it. Settings \u{203a} Assistant \u{203a} Connections turns it back on.")
    );
    window.click("start:ai:on");
    window.settled();
    assert_eq!(done(&window), ["ai"]);
    assert!(hands::setting_up(&window.hands.app) && start::open(&window.hands.app));
    assert!(window.says("Meet Ai.") && !window.has("start:next"), "{:?}", window.said());
    // Its keys are Ai's own until it is over, and then the setup goes on.
    window.key("escape");
    window.settled();
    assert!(!hands::setting_up(&window.hands.app));
    window.is_set(&[("lq", "2 of 2"), ("T", "What do you play?")]);
    window.click("start:next");
    assert!(!start::open(&window.hands.app) && seen(&window) == "0.4.0");
    // The last step has nothing to wait for.
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Ai], 0);
    window.settled();
    window.click("start:ai:on");
    window.settled();
    assert!(hands::setting_up(&window.hands.app) && !start::open(&window.hands.app) && seen(&window) == "0.4.0");
    // Turned off there, nothing of it is left, and the World's step has no more to ask.
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Ai, StartStep::Play], 0);
    window.settled();
    window.click("start:ai:off");
    window.settled();
    assert!(!window.hands.app.settings().ai.enabled && window.says("What do you play?") && !window.has("ai:badge"));
}

#[test]
fn the_lounges_passcode_is_kept_from_its_step_and_no_other_way() {
    let mut window = desk();
    window.hands.app.update_settings(|s| s.lounge.nick = String::new());
    start::show(&mut window.hands.app, vec![StartStep::Lounge, StartStep::Seminar], 0);
    window.settled();
    window.is_set(&[("T", "Duel friends from their browsers"), ("l", "Your name"), ("l", "Passcode")]);
    // The name is kept as it is left, with no passcode yet; nobody has one they did not say.
    window.click("start:lounge:nick");
    window.typed(" Row'an! ");
    window.click(PASS);
    assert_eq!(window.hands.app.settings().lounge.nick, "Rowan");
    assert!(window.mentions("sit down at your tables") && window.mentions("At least eight characters"));
    let kept = |window: &Window| window.hands.app.held::<Center>().is_some_and(|center| center.has_passcode);
    window.click(KEEPS);
    assert!(window.says("1 of 2") && !kept(&window), "with nothing typed it does nothing");
    window.click(PASS);
    window.typed("lantern");
    assert!(!window.mentions("lantern"), "it is never drawn: {:?}", window.said());
    window.click(KEEPS);
    let short = "At least 8 characters: it stands between the internet and this computer";
    assert!(window.says(short) && window.says("1 of 2") && !kept(&window), "{:?}", window.said());
    window.click(PASS);
    window.typed("s");
    assert!(!window.says(short), "what was wrong with it is not said of another");
    window.click(KEEPS);
    assert!(window.says("2 of 2") && window.says("Teach Ai in a seminar"));
    until(&mut window, "the passcode", |window| kept(window));
    let secrets = Secrets::new(window.hands.app.folder.clone().expect("a folder"), None);
    assert!(secrets.get(PASSCODE).is_some_and(|hash| !hash.contains("lantern")), "its hash alone");
    assert_eq!(done(&window), ["lounge"]);
    // Back at it nothing of what was typed is there; and once a passcode is kept the step is not offered.
    window.click("start:back");
    assert!(window.mentions("At least eight characters"));
    window.click("start:later");
    offered(&mut window, true);
    assert!(!listed(&window).contains(&"The Lounge".to_string()));
}

#[test]
fn next_keeps_the_passcode_typed_and_stays_with_the_reason_where_it_cannot() {
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Lounge, StartStep::Look], 0);
    window.settled();
    window.click(PASS);
    window.typed("lantern");
    window.click("start:next");
    let short = "At least 8 characters: it stands between the internet and this computer";
    assert!(window.says(short) && window.says("1 of 2") && done(&window).is_empty(), "{:?}", window.said());
    window.click(PASS);
    window.typed("fish");
    assert!(!window.says(short));
    window.click("start:next");
    assert!(window.says("2 of 2") && done(&window) == ["lounge"]);
    until(&mut window, "the passcode", |window| center::has_passcode(&window.hands.app));
    // The last step's Done is the same, and with nothing typed there is nothing to stay for.
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Lounge], 0);
    window.settled();
    window.click(PASS);
    window.typed("short");
    window.click("start:next");
    assert!(window.says(short) && start::open(&window.hands.app));
    window.click("start:skip");
    assert!(!start::open(&window.hands.app) && !center::has_passcode(&window.hands.app));
}

#[test]
fn the_lounge_is_put_off_with_nothing_kept() {
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Lounge, StartStep::Seminar], 0);
    window.settled();
    window.click(PASS);
    window.typed("a passcode never kept");
    window.click("start:enough");
    assert!(window.says("2 of 2"));
    assert!(!center::has_passcode(&window.hands.app));
    // Without a way to a door it is not offered at all.
    let mut window = sized(Form::Desk, (1920, 1080), 1.0);
    offered(&mut window, false);
    assert!(!listed(&window).contains(&"The Lounge".to_string()));
}

#[test]
fn python_is_allowed_by_its_own_press_and_no_other() {
    for (press, allowed) in
        [("start:python", true), ("start:enough", false), ("start:next", false), ("start:skip", false)]
    {
        let mut window = desk();
        start::show(&mut window.hands.app, vec![StartStep::World, StartStep::Play], 0);
        window.settled();
        assert!(window.mentions("Python runs as you, with your permissions"));
        window.click(press);
        assert_eq!(window.hands.app.settings().world.python, allowed, "{press}");
        assert!(done(&window) == ["world"] && window.says("What do you play?"));
    }
}

#[test]
fn the_camera_is_chosen_by_name_and_never_opened() {
    let mut window = Window::bare(Form::Desk, (1920, 1400), 1.0);
    let devices = Arc::new(MadeUp::default());
    recorded_with(&mut window.hands.app, Arc::clone(&devices) as Arc<dyn Capture>);
    start::show(&mut window.hands.app, vec![StartStep::Record, StartStep::Play], 0);
    for _ in 0..60_000 {
        window.settled();
        if window.mentions("Made-up eye") && window.mentions("Made-up ear") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let chosen = |window: &Window| window.hands.app.settings().record.clone();
    assert!(window.mentions("Made-up eye") && window.mentions("Made-up ear"), "{:?}", window.said());
    window.click("present:asked:0");
    let row = window.hands.app.menu.as_ref().expect("the cameras").rows[1].clone();
    (row.does.expect("a row that does"))(&mut window.hands.app);
    window.hands.app.menu = None;
    window.settled();
    assert!(chosen(&window).camera.as_deref() == Some("Second eye") && !chosen(&window).chosen);
    assert!(devices.asked.lock().expect("free").is_empty(), "no camera is opened to choose one");
    assert!(devices.heard.lock().expect("free").is_empty(), "nor a microphone");
    window.click("start:record");
    assert!(chosen(&window).chosen && done(&window) == ["record"]);
}

#[test]
fn a_place_to_sync_with_is_chosen_in_its_step() {
    let mut window = desk();
    start::show(&mut window.hands.app, vec![StartStep::Sync, StartStep::Play], 0);
    window.settled();
    window.click("settings:sync:place:1");
    window.click("settings:sync:folder");
    assert_eq!(std::mem::take(&mut window.hands.app.asked), [Ask::ChooseFolder]);
    window.click("settings:sync:place:2");
    window.click("settings:sync:user");
    window.typed("rowan");
    window.key("tab");
    window.typed("word");
    assert!(window.says("rowan") && window.says(&"\u{2022}".repeat(4)) && !window.says("word"));
    window.click("settings:sync:name");
    window.typed("Reed");
    window.key("enter");
    assert_eq!(window.hands.app.settings().sync.device_name, "Reed");
    window.click("settings:sync:auto:off");
    assert!(!window.hands.app.settings().sync.auto);
    // What was typed and not kept goes with the step.
    window.click("start:next");
    window.click("start:back");
    window.click("settings:sync:place:2");
    assert!(!window.says("rowan") && window.says("User name"));
}

/// Each field of the setup is written in where it can be seen, whatever a soft keyboard leaves of the window.
#[test]
fn what_is_typed_in_the_setup_is_seen_over_the_keyboard() {
    let looks = [
        (Form::Tablet, (1280, 800), 416),
        (Form::Tablet, (800, 1280), 486),
        (Form::Phone { tall: true }, (360, 740), 281),
        (Form::Phone { tall: false }, (800, 360), 187),
    ];
    for ((form, size, keyboard), letters) in looks.into_iter().flat_map(|look| [(look, 1.0), (look, 1.3)]) {
        for name in ["settings:sync:url", "settings:sync:user", "settings:sync:word", "settings:sync:name"] {
            let mut window = sized(form, size, 1.0);
            // Sync is never the first thing somebody new is asked, where the welcome stands over the step.
            start::show(&mut window.hands.app, vec![StartStep::Look, StartStep::Sync, StartStep::Play], 1);
            window.settled();
            window.hands.brings(form, size, letters, "settings:sync:place:2");
            window.tap("settings:sync:place:2");
            window.hands.brings(form, size, letters, name);
            window.tap(name);
            window.hands.app.ime = keyboard;
            window.settled();
            for said in ["as the keyboard comes", "as it is written"] {
                let caret = window.hands.page.caret_place().expect("a caret");
                let clear = (size.1 - keyboard) as f32;
                let seen = window.hands.page.press_at(name).expect("the field");
                let inside = caret[1] >= seen[1] - 1.0 && caret[1] + caret[3] <= seen[3].min(clear) + 1.0;
                assert!(inside, "{name} on {size:?} at {letters}, {said}: {caret:?} in {seen:?} over {clear}");
                window.typed("a");
                window.settled();
            }
        }
    }
}

/// A finger that comes down on Sync's row of servers, which a phone has no room for, draws the row along or the page up, by the way it goes.
#[test]
fn a_finger_on_the_row_of_servers_moves_the_row_across_and_the_page_down() {
    let mut window = sized(PHONE, (360, 640), 1.0);
    start::show(&mut window.hands.app, vec![StartStep::Look, StartStep::Sync, StartStep::Play], 1);
    window.settled();
    window.tap("settings:sync:place:2");
    window.settled();
    let row = "scroll:dialog:across:sync:servers";
    let stands = window.hands.page.press_at("settings:sync:preset:1").expect("a server");
    let (x, y) = (f32::midpoint(stands[0], stands[2]), f32::midpoint(stands[1], stands[3]));
    window.hands.drag((x, y), (x - 80.0, y), 20);
    let moved = |window: &Window, name: &str| window.hands.app.scrolls.get(name).copied().unwrap_or_default();
    assert!(moved(&window, row) > 0.0 && moved(&window, BODY) == 0.0, "{:?}", window.hands.app.scrolls);
    window.hands.drag((x, y), (x, y - 120.0), 20);
    assert!(moved(&window, BODY) > 40.0, "{:?}", window.hands.app.scrolls);
}

#[test]
fn the_speech_model_is_fetched_from_its_step_or_typing_is_enough() {
    for typing in [false, true] {
        let mut window = desk();
        let mouth = Mouth::given(&mut window.hands.app);
        mouth.kept().lacks = true;
        start::show(&mut window.hands.app, vec![StartStep::Voice, StartStep::Look], 0);
        window.settled();
        assert!(window.says("Duel by keys and voice") && window.says("Download 147 MB"));
        window.click("voice:model:0");
        assert!(
            window.says("Download 77 MB") && window.says("Quickest, English only; fine for short commands. 77 MB.")
        );
        window.click(if typing { "start:types" } else { "start:fetch" });
        assert_eq!(done(&window), ["voice"], "and the next is taken up");
        assert_eq!(hearing::fetching(&window.hands.app), !typing);
        if !typing {
            mouth.kept().pieces.push_back(Ok(VoiceModel::TinyEn.bytes()));
            until(&mut window, "made ready", |_| mouth.kept().warmed == [VoiceModel::TinyEn]);
            assert!(mouth.kept().asks.is_empty(), "nothing listens for it");
        }
    }
    // With the model here there is nothing to ask.
    let mut window = desk();
    Mouth::given(&mut window.hands.app);
    window.hands.app.update_settings(|s| s.start.seen = "0.3.9".into());
    offered(&mut window, false);
    assert_eq!(
        listed(&window),
        ["Every device", "Ai", "Ai World", "Camera", "The Lounge"],
        "what else came with 0.4.0"
    );
    // A seminar's step is the same choice in its own words.
    let mut window = desk();
    let mouth = Mouth::given(&mut window.hands.app);
    mouth.kept().lacks = true;
    start::show(&mut window.hands.app, vec![StartStep::Seminar], 0);
    window.settled();
    assert!(window.says("Teach Ai in a seminar") && window.mentions("Your voice is written out on this computer"));
    window.click("start:types");
    assert!(!hearing::fetching(&window.hands.app) && done(&window) == ["seminar"]);
}

#[test]
fn the_pictures_are_downloaded_or_not_as_the_person_says() {
    for (chosen, on) in [("start:art:all", true), ("start:art:none", false)] {
        let mut window = desk();
        window.hands.app.version = "0.5.0".into();
        window.hands.app.update_settings(|s| {
            s.start.seen = "0.4.0".into();
        });
        offered(&mut window, on);
        while listed(&window).len() > 1 && !window.has(chosen) {
            window.click("start:next");
        }
        window.click(chosen);
        assert_eq!(window.hands.app.settings().hd_art, on);
        assert!(!window.has(chosen), "it goes on to the next");
    }
}

#[test]
fn someone_updating_to_the_pictures_hears_of_them_once_and_not_when_they_are_turned_off() {
    let mut window = desk();
    window.hands.app.version = "0.5.0".into();
    window.hands.app.update_settings(|s| s.start.seen = "0.4.0".into());
    offered(&mut window, false);
    assert_eq!(listed(&window), ["Offline art"]);
    window.click("start:skip");
    assert_eq!((done(&window), seen(&window).as_str()), (vec!["art".to_string()], "0.5.0"));
    let mut window = desk();
    window.hands.app.version = "0.5.0".into();
    window.hands.app.update_settings(|s| (s.start.seen, s.hd_art) = ("0.4.0".into(), false));
    offered(&mut window, false);
    assert!(!start::open(&window.hands.app));
}

/// What a finger does to a card is said over the Builder, and not over the setup before it, where it hid the choices.
#[test]
fn the_gestures_wait_until_the_setup_is_over() {
    let mut window = sized(PHONE, (1080, 2400), 2.625);
    window.hands.app.update_settings(|s| s.touch_intro_seen = false);
    window.hands.app.notes = neue_pages::shell::Notes::default();
    offered(&mut window, true);
    assert!(!window.hands.app.introduce() && window.hands.app.notes.said().is_none(), "said over the setup");
    window.click("start:later");
    assert!(!start::open(&window.hands.app));
    window.hands.app.notes = neue_pages::shell::Notes::default();
    assert!(window.hands.app.introduce(), "said over the cards");
    let said = window.hands.app.notes.said().map(|note| note.words().to_string());
    assert_eq!(said.as_deref(), Some(neue_core::input::desk_words::TOUCH_INTRO));
}

/// Somebody with a new device opens their backup in the setup: their deck is open, and what the backup answered is not asked again (B1893).
#[test]
fn a_backup_brought_in_the_setup_answers_what_it_can() {
    use neue_pages::backups::{self, Backups};
    let mut old = desk();
    old.keep("d1", "Lantern Parade", &[0, 1], None);
    old.hands.app.update_settings(|s| (s.theme, s.genesys) = (NeueTheme::Ink, true));
    backups::at_once(&mut old.hands.app, neue_pages::library::now);
    backups::export(&mut old.hands.app);
    while backups::follow(&mut old.hands.app) {}
    let handed = std::mem::take(&mut old.hands.app.asked);
    let bytes = handed.into_iter().find_map(|ask| match ask {
        Ask::KeepDocument { bytes, .. } => Some(bytes),
        _ => None,
    });

    let mut window = desk();
    window.hands.app.builder.new_deck();
    offered(&mut window, false);
    backups::at_once(&mut window.hands.app, neue_pages::library::now);
    window.click("start:next");
    window.click("start:next");
    assert!(window.says("Bring your decks"));
    window.click("start:backup");
    assert!(matches!(window.hands.app.asked.pop(), Some(Ask::ChooseBackup)));
    backups::restore(&mut window.hands.app, "mine.nmtbackup".into(), bytes.expect("handed on"));
    while backups::follow(&mut window.hands.app) {}
    window.settled();
    assert!(
        window.hands.app.held::<Backups>().is_some() && window.says("Your decks on every device"),
        "{:?}",
        window.said()
    );
    let builder = &window.hands.app.builder;
    assert_eq!(builder.deck_id.as_deref(), Some("d1"), "{} {} {:?}", builder.dirty, builder.name, builder.deck);
    assert_eq!(window.hands.app.settings().theme, NeueTheme::Ink);
    for step in ["look", "play", "decks"] {
        assert!(done(&window).contains(&step.to_string()), "{step}");
    }
}
