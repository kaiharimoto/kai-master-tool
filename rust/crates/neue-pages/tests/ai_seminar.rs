//! The seminars kept, on screen: the list, one read, what the person deletes, and the card before one is recorded.
//! Recording one is `ai_seminar_record.rs`.

use neue_pages_common as common;

use common::ai::{Made, open};
use common::window::Window;
use neue_core::ai::chat::MODE_SEMINAR;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_pages::ai::seminar::{list, start};
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::library;
use neue_pages::shell::PageId;
use serde_json::Value;

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2400), 1.0);

fn root(w: &Window) -> &neue_profile::DataRoot {
    w.hands.app.folder.as_ref().expect("a folder")
}

fn write(w: &Window, path: &str, text: &str) {
    root(w).create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root(w).write(path, text.as_bytes()).expect("kept");
}

fn there(w: &Window, path: &str) -> bool {
    root(w).size(path).is_ok()
}

/// What an action of the seminar `n` is called.
fn of(deck: &str, action: &str, n: usize) -> String {
    format!("ai:seminars:{action}:{deck}/s-{n}")
}

/// Ticks until `done`, since the seminars are read on a thread of their own.
fn until(w: &mut Window, done: impl Fn(&Window) -> bool) {
    for _ in 0..12_000 {
        w.settled();
        if done(w) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it never came: {:?}", w.said());
}

/// A window with the made-up seminars the studio's pictures are of, and the deck they are kept under.
fn kept() -> (Window, Made, String) {
    let (mut w, made) = open(TALL);
    library::save_builder(&mut w.hands.app).expect("saved");
    common::mouth::Mouth::with_seminars(&mut w.hands.app);
    w.settled();
    let deck = w.hands.app.builder.deck_id.clone().expect("saved");
    let text = std::fs::read_to_string(common::folder().join("../ai/seminars.talk.json")).expect("the talk");
    let talk: Value = serde_json::from_str(&text).expect("json");
    for (path, text) in talk["files"].as_object().expect("files") {
        let text = text.as_str().expect("a text").replace("<deck>", &deck);
        write(&w, &path.replace("<deck>", &deck), &text);
    }
    (w, made, deck)
}

fn listed() -> (Window, Made, String) {
    let (mut w, made, deck) = kept();
    list::open(&mut w.hands.app);
    until(&mut w, |w| w.has(&of(&deck, "read", 2)));
    (w, made, deck)
}

#[test]
fn the_newest_stands_first_with_where_each_stands() {
    let (w, _, deck) = listed();
    let said = w.said();
    let place = |words: &str| said.iter().position(|s| s == words).unwrap_or_else(|| panic!("no {words}: {said:?}"));
    assert!(place("Lanterns, card by card") < place("12:34"), "the older has no name of its own but its deck's");
    assert!(w.says("1:02:05"));
    assert!(w.says("36 things done \u{b7} written out, 2 lines \u{b7} its sound on this computer"));
    assert!(w.says("2 things done \u{b7} written out to 5:00 \u{b7} no sound here \u{b7} the app closed during it"));
    assert!(w.says("Write out again"));
    assert!(w.has(&of(&deck, "sound", 1)) && !w.has(&of(&deck, "sound", 2)));
}

#[test]
fn a_sound_is_deleted_by_itself_and_its_text_is_kept() {
    let (mut w, _, deck) = listed();
    let raw = format!("seminar-audio/{deck}/s-1.raw.wav");
    write(&w, &raw, "as recorded");
    w.click(&of(&deck, "sound", 1));
    assert!(w.mentions("The seminar's sound is deleted; its text is kept"));
    until(&mut w, |w| !w.has(&of(&deck, "sound", 1)));
    assert!(!there(&w, &raw) && !there(&w, &format!("seminar-audio/{deck}/s-1.wav")));
    assert!(there(&w, &format!("ai/seminars/{deck}/s-1.json")));
    assert!(there(&w, &format!("seminar-audio/{deck}/s-1.duels/d-1.json")), "and its duels");
}

#[test]
fn a_seminar_goes_only_when_it_is_said_twice() {
    let (mut w, _, deck) = listed();
    let text = format!("ai/seminars/{deck}/s-1.json");
    w.click(&of(&deck, "delete", 1));
    assert!(there(&w, &text) && w.says("Delete it for good") && w.has(&of(&deck, "delete", 2)));
    w.click(&of(&deck, "keep", 1));
    assert!(!w.says("Delete it for good"));
    w.click(&of(&deck, "delete", 1));
    w.click(&of(&deck, "really", 1));
    until(&mut w, |w| !w.says("Lanterns, card by card"));
    assert!(w.mentions("Seminar deleted"));
    let left = [&text, &format!("seminar-audio/{deck}/s-1.wav"), &format!("seminar-audio/{deck}/s-1.duels/d-1.json")];
    assert!(left.iter().all(|path| !there(&w, path)));
    assert!(there(&w, &format!("ai/seminars/{deck}/s-2.json")), "the other stays");
}

#[test]
fn one_is_read_line_by_line_and_left_for_the_list() {
    let (mut w, made, deck) = listed();
    write(&w, &format!("seminar-audio/{deck}/s-1.duels/d-1.json"), "torn");
    w.click(&of(&deck, "read", 1));
    assert!(w.mentions("36 things done \u{b7} written out, 2 lines \u{b7} its sound on this computer"));
    let said = w.said();
    let place =
        |words: &str| said.iter().position(|s| s.contains(words)).unwrap_or_else(|| panic!("no {words}: {said:?}"));
    assert!(place("Opened the deck deck") < place("Three lanterns, because"), "in the order of its clock");
    assert!(place("Three lanterns, because") < place("Opened Made-up Lantern"));
    assert!(!w.mentions("move 30"), "only what is on show is laid out");
    let r = w.hands.page.targets("scroll:dialog:ai:seminar").first().expect("its lines").1;
    w.point((f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
    let down = Wheel { notches: 200.0, shift: false, system: WheelSystem::Linux, lines: 3.0 };
    w.hands.dispatch(Input::Wheel(down));
    w.hands.lay_out();
    assert!(w.mentions("move 30"), "{:?}", w.said());
    assert!(w.has("ai:seminars:duel:d-1"));
    w.click("ai:seminars:duel:d-1");
    assert!(w.mentions("That duel is not kept on this computer"), "one that does not read is said");
    assert!(made.0.borrow().begun.is_empty());
    w.key("escape");
    assert!(w.has(&of(&deck, "read", 1)), "Esc is back at the list");
    w.key("escape");
    assert!(!w.has(&of(&deck, "read", 1)));
}

#[test]
fn ai_is_taught_from_a_seminar_of_the_deck_that_is_open() {
    let (mut w, _, deck) = listed();
    w.click(&of(&deck, "read", 2));
    assert_eq!(w.why_not("ai:seminars:teach").as_deref(), Some("Write it out first: there is nothing said in it yet"));
    w.click("ai:seminars:back");
    w.hands.app.builder.deck_id = Some("another".into());
    w.settled();
    w.click(&of(&deck, "read", 1));
    assert_eq!(w.why_not("ai:seminars:teach").as_deref(), Some("Open \u{201c}deck\u{201d} in the builder first"));
}

/// What Ai is told first, word for word as `seminarBrief` says it.
#[test]
fn ai_learns_from_the_seminar_that_is_open() {
    let (mut w, made, deck) = listed();
    w.click(&of(&deck, "read", 1));
    w.hands.app.update_settings(|s| s.ai.panel_open = false);
    w.settled();
    w.click("ai:seminars:teach");
    w.settled();
    assert!(!w.has("ai:seminars:teach") && w.hands.app.settings().ai.panel_open);
    let session = made.0.borrow().begun[0].session.clone();
    assert_eq!((session.mode.as_str(), session.deck_id.as_deref()), (MODE_SEMINAR, Some(deck.as_str())));
    let said = session.turns[0].text();
    let (lead, rest) = said.split_once(" (").expect("the seminar");
    assert_eq!(lead, "Learn \u{201c}deck\u{201d} from my seminar s-1");
    let (_, rest) = rest.split_once(", ").expect("its day");
    assert_eq!(
        rest,
        "1:02:05, 2 lines said, 36 things done): what I said while I explained my card choices and what I did in the builder and at \
         the table. Read it a part at a time with seminar_read and write what you learn as you go, every entry citing its moment as \
         seminar:<id>@mm:ss. Intensity: Standard \u{2014} about 120 rounds. You may add up to 20,000 characters to the guide in \
         this run."
    );
}

#[test]
fn the_launcher_teaches_from_the_seminar_chosen_there() {
    let (mut w, made, _) = kept();
    neue_pages::ai::hands::teach(&mut w.hands.app, Some(MODE_SEMINAR));
    w.settled();
    w.click("ai:tune:intensity:0");
    w.click("ai:tune:start");
    w.settled();
    assert!(!w.has("ai:tune:start"));
    let session = made.0.borrow().begun[0].session.clone();
    let said = session.turns[0].text();
    assert!(session.mode == MODE_SEMINAR && said.contains("from my seminar s-1 ("), "the newest: {said}");
    assert!(said.contains("Intensity: Quick"));
    assert_eq!(w.hands.app.settings().ai.tune_intensity, "quick", "and it is asked of it next time");
}

#[test]
fn a_duel_of_it_opens_on_the_duel_page_and_is_not_kept() {
    let (mut w, _, deck) = kept();
    let log = r#"{"header":{"id":"made-up"},"entries":[],"cursor":0}"#;
    write(&w, &format!("seminar-audio/{deck}/s-1.duels/d-1.json"), log);
    list::read(&mut w.hands.app, "s-1");
    until(&mut w, |w| w.has("ai:seminars:duel:d-1"));
    w.click("ai:seminars:duel:d-1");
    w.settled();
    assert_eq!(w.hands.shell.on(), PageId::Duel);
    assert!(w.mentions("Seminar \u{b7} deck"), "{:?}", w.said());
}

#[test]
fn recording_is_asked_for_everywhere_and_stands_once() {
    let (mut w, _, deck) = kept();
    w.hands.dispatch(Input::Chosen(DeskAction::SeminarRecord));
    w.hands.dispatch(Input::Chosen(DeskAction::SeminarRecord));
    w.hands.lay_out();
    assert!(w.says("Record a seminar") && w.mentions("The text travels with your decks"));
    w.click("ai:seminar:later");
    assert!(!w.has("ai:seminar:start"), "asked twice, it stood once");
    // From the list, which gives way to it.
    list::open(&mut w.hands.app);
    until(&mut w, |w| w.has(&of(&deck, "read", 2)));
    w.click("ai:seminars:record");
    assert!(w.has("ai:seminar:start") && !w.has("ai:seminars:close"));
    w.click("ai:seminar:later");
    w.hands.app.builder.deck_id = None;
    start::open(&mut w.hands.app);
    w.hands.lay_out();
    assert_eq!(
        w.why_not("ai:seminar:start").as_deref(),
        Some("Save the deck first: a seminar belongs to a saved deck")
    );
}

#[test]
fn settings_open_the_list_and_keep_the_sound_or_not() {
    let (mut w, _, deck) = kept();
    w.go(PageId::Settings);
    let topic = SettingsTopic::Teaching;
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
    w.click("settings:seminars:sound:off");
    assert!(!w.hands.app.settings().ai.seminar.keep_audio);
    w.click("settings:seminars:sound:on");
    assert!(w.hands.app.settings().ai.seminar.keep_audio);
    w.click("settings:seminars");
    until(&mut w, |w| w.has(&of(&deck, "read", 2)));
}
