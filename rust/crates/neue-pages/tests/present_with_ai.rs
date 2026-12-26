//! Ai on Present, pressed as a window presses it: a talk made and filled in by Ai, its look changed and put back, and what the
//! conversation is told of each.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::ai::{Made, ai, connection, draft, tell};
use common::window::Window;
use neue_core::ai::chat::{AiSession, MODE_PRESENT, MODE_RESTYLE};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::present::present_model::{Element, Presentation};
use neue_pages::ai::run::Told;
use neue_pages::ai::{AiState, hands};
use neue_pages::brought;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::present::holder::Presentations;
use neue_pages::present::service::Made as Came;
use neue_pages::shell::PageId;
use skia_safe::{Color, EncodedImageFormat, surfaces};

const GO: &str = "presentai:go";

fn present(w: &Window) -> &Presentations {
    w.hands.app.held::<Presentations>().expect("Present")
}

fn opened(w: &Window) -> Arc<Presentation> {
    Arc::clone(present(w).open().expect("one open"))
}

/// Threads heard out, and the window laid out over what came of them.
fn waited(w: &mut Window) {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        w.hands.app.follow_rules();
        w.settled();
        let present = present(w);
        if present.loaded && present.job.is_none() && present.made.is_none() {
            return w.settled();
        }
        assert!(Instant::now() < until, "Present never ended what it was at");
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// Present with a deck of the library's, and Ai with a connection.
fn on(connected: bool) -> (Window, Made) {
    let mut w = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Present);
    library::save_builder(&mut w.hands.app).expect("the deck is saved");
    let made = Made::default();
    if connected {
        w.hands.app.update_settings(|s| {
            s.ai.connections = vec![connection("one")];
            s.ai.active = Some("one".into());
        });
    }
    let run = made.clone();
    w.hands.app.with(|ai: &mut AiState, _| ai.runs_on(Box::new(run)));
    waited(&mut w);
    (w, made)
}

/// The same with a talk open.
fn talking() -> (Window, Made) {
    let (mut w, made) = on(true);
    w.click("present:new");
    w.click("presentnew:make");
    waited(&mut w);
    (w, made)
}

/// The conversation last begun: its kind and what it was told.
fn begun(made: &Made) -> (String, String) {
    let begun = &made.0.borrow().begun;
    let session = &begun.last().expect("begun").session;
    assert_eq!(session.turns.len(), 1);
    (session.mode.clone(), session.turns[0].text())
}

fn answered(w: &mut Window, made: &Made) {
    let session: AiSession = ai(w).session().expect("a conversation").clone();
    tell(w, made, [Told::Session(Box::new(session)), Told::Over { problem: None, out_of_steps: false }]);
    w.hands.dispatch(Input::Tick);
    w.settled();
}

/// A press by the words on it.
fn word(w: &mut Window, words: &str) {
    let said = w.hands.page.readings();
    let at = said.iter().find(|r| r.value == words).expect(words).exact;
    let presses = w.hands.page.presses();
    let holds = |r: &[f32; 4]| r[0] <= at[0] && r[1] <= at[1] && r[2] >= at[2] && r[3] >= at[3];
    let name = presses.iter().rev().find(|(_, r)| holds(r)).expect("a press").0.name.clone();
    w.click(&name);
    w.settled();
}

fn picture() -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((12, 8)).expect("a surface");
    surface.canvas().clear(Color::from_rgb(20, 160, 60));
    surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a png").as_bytes().to_vec()
}

/// The palette's row that says `words`, chosen.
fn palette(w: &mut Window, words: &str) {
    w.hands.app.run(DeskAction::Palette);
    w.hands.dispatch(Input::Tick);
    w.settled();
    w.typed(words);
    w.settled();
    w.key("enter");
    w.settled();
}

#[test]
fn a_profile_made_with_ai_is_asked_about_once_it_is_open() {
    let (mut w, made) = on(true);
    w.click("present:new");
    w.click("presentnew:ai");
    waited(&mut w);
    let talk = opened(&w);
    assert!(w.says("Build with Ai") && !w.has("presentnew:make"), "{:?}", w.said());
    assert!(made.0.borrow().begun.is_empty(), "nothing is asked of Ai yet");
    w.click("presentai:length:DEEP");
    w.click("presentai:tone:CALM");
    word(&mut w, "Shoutouts");
    word(&mut w, "Opening odds");
    word(&mut w, "Shoutouts");
    w.click("presentai:script");
    assert!(w.says("Short private cues for speaking freely."));
    w.click("presentai:field");
    w.typed("Show the lamp first");
    w.click(GO);
    w.settled();
    assert!(!w.hands.app.dialog_open());
    let (kind, words) = begun(&made);
    assert_eq!(kind, MODE_PRESENT);
    for holds in [talk.id.as_str(), "Show the lamp first", "Opening odds"] {
        assert!(words.contains(holds), "{holds}: {words}");
    }
    assert!(!words.contains("Shoutouts"), "{words}");
    assert!(w.hands.app.settings().ai.panel_open);
}

/// A profile to be built with Ai, given up while it is made; the form it was asked in stays. It may be made before the press comes,
/// and is then let go of and asked for again.
fn given_up(w: &mut Window) {
    for _ in 0..50 {
        w.click("present:new");
        w.click("presentnew:ai");
        let pressed = w.has("present:working:cancel");
        if pressed {
            w.click("present:working:cancel");
        }
        if pressed && present(w).open().is_none() {
            return;
        }
        w.settled();
        if w.has("presentai:cancel") {
            w.click("presentai:cancel");
        }
        w.hands.app.with(|present: &mut Presentations, _| present.close());
        w.settled();
    }
    panic!("made before it could be given up, fifty times");
}

#[test]
fn a_profile_made_without_ai_or_given_up_asks_nothing() {
    let (mut w, _) = on(true);
    given_up(&mut w);
    waited(&mut w);
    assert!(present(&w).open().is_none() && !w.has(GO));
    w.click("presentnew:make");
    waited(&mut w);
    assert!(present(&w).open().is_some() && !w.has(GO), "{:?}", w.said());
    // Given up again, what is made by something else after it is not asked about either.
    let other = Presentation { id: "other".into(), ..(*opened(&w)).clone() };
    w.hands.app.with(|present: &mut Presentations, _| present.close());
    w.settled();
    given_up(&mut w);
    w.hands.app.with(|present: &mut Presentations, _| present.made = Some(Ok(Came::New(Box::new(other)))));
    waited(&mut w);
    assert_eq!(opened(&w).id, "other");
    assert!(!w.has(GO), "{:?}", w.said());
}

#[test]
fn an_animated_deck_made_at_once_is_asked_about_too() {
    let (mut w, _) = on(true);
    w.click("present:new");
    w.click("presentnew:structure");
    word(&mut w, "Animated deck");
    w.click("presentnew:ai");
    waited(&mut w);
    assert!(opened(&w).profile.is_none() && w.has(GO), "{:?}", w.said());
}

#[test]
fn a_look_put_back_before_the_answer_ends_is_not_offered_again() {
    let (mut w, made) = talking();
    palette(&mut w, "Restyle these slides");
    word(&mut w, "Dark and punchy");
    w.click(GO);
    w.settled();
    w.hands.app.with(|present: &mut Presentations, _| present.undo_restyle());
    answered(&mut w, &made);
    assert!(!w.says("Restyled"), "{:?}", w.said());
}

#[test]
fn a_restyle_says_what_was_asked_and_the_look_can_be_put_back() {
    let (mut w, made) = talking();
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    w.click("ai:box");
    w.typed("half a thought");
    palette(&mut w, "Restyle these slides");
    assert!(w.says("Restyle") && w.has(GO), "{:?}", w.said());
    assert_eq!(w.why_not(GO).as_deref(), Some("Describe the look, or add a picture"));
    // Enter begins nothing while nothing is asked.
    w.click("presentai:field");
    w.key("enter");
    w.settled();
    assert!(w.has(GO) && made.0.borrow().begun.is_empty());
    word(&mut w, "Dark and punchy");
    w.click("presentai:this");
    w.click("presentai:readable");
    let before = opened(&w);
    w.click(GO);
    w.settled();
    let (kind, words) = begun(&made);
    assert_eq!(kind, MODE_RESTYLE);
    let slide = format!("Restyle slide 1 (id {}) in Present (presentation id {})", before.slides[0].id, before.id);
    assert!(words.starts_with(&slide), "{words}");
    assert!(words.contains("The look I want: Dark and punchy") && words.contains("Readability is my call"), "{words}");
    assert_eq!(draft(&w), "half a thought", "what was being written stays");
    // Ai changes the look, and something is written meanwhile.
    w.hands.app.with(|present: &mut Presentations, _| {
        present.apply_theme("arena");
        present.edit("Name", None, |p, _| Presentation { name: "Renamed".into(), ..p });
        present.seal();
    });
    w.settled();
    assert!(!w.says("Restyled"), "it goes on");
    answered(&mut w, &made);
    assert!(w.says("Restyled"), "{:?}", w.said());
    word(&mut w, "Undo restyle");
    let after = opened(&w);
    assert_eq!((after.theme.as_str(), after.name.as_str()), (before.theme.as_str(), "Renamed"));
    assert!(present(&w).restyle_before.is_none());
    // With no look to go back to, an answer's end says nothing.
    common::ai::send(&mut w, "Thank you");
    answered(&mut w, &made);
    assert!(!w.says("Restyled"));
}

#[test]
fn a_picture_is_enough_to_restyle_by_and_goes_with_the_words() {
    let (mut w, made) = talking();
    palette(&mut w, "Restyle these slides");
    w.hands.app.asked.clear();
    w.click("presentai:picture");
    assert!(matches!(w.hands.app.asked.last(), Some(Ask::ChoosePicture)));
    let slides = opened(&w);
    w.hands.app.given("logo.png", &picture());
    // Read on a thread: until it is, nothing goes.
    w.hands.lay_out();
    assert_eq!(w.why_not(GO).as_deref(), Some("The picture is still being read"));
    common::ai::found(&mut w, "1 attached: Ai takes its colors from it");
    assert!(Arc::ptr_eq(&slides, &opened(&w)), "it is no picture of the slide's");
    assert_eq!(w.why_not(GO), None);
    w.click(GO);
    w.settled();
    let (_, words) = begun(&made);
    assert!(words.contains("your best idea for this deck") && words.contains("the picture I attached"), "{words}");
    assert_eq!(made.0.borrow().begun[0].session.turns[0].images().len(), 1);
    assert_eq!(neue_pages::ai::slides::pictures(&w.hands.app), (0, false));
}

#[test]
fn with_no_connection_the_panel_says_how_one_is_made() {
    let (mut w, made) = on(false);
    w.click("present:new");
    w.click("presentnew:ai");
    waited(&mut w);
    w.click(GO);
    w.settled();
    assert!(made.0.borrow().begun.is_empty() && w.hands.app.settings().ai.panel_open);
}

#[test]
fn the_palette_offers_presents_own_and_ais_only_with_a_talk_and_ai() {
    let rows = |w: &mut Window| {
        w.hands.app.run(DeskAction::Palette);
        w.hands.dispatch(Input::Tick);
        w.settled();
        w.typed("these slides with");
        w.settled();
        let said = (w.says("Build these slides with Ai"), w.says("Restyle these slides with Ai"));
        w.key("escape");
        w.settled();
        said
    };
    let (mut w, _) = on(true);
    assert_eq!(rows(&mut w), (false, false));
    palette(&mut w, "New deck profile");
    assert!(w.has("presentnew:make"), "{:?}", w.said());
    w.click("presentnew:make");
    waited(&mut w);
    assert_eq!(rows(&mut w), (true, true));
    // From another page it is turned to first.
    w.go(PageId::Decks);
    palette(&mut w, "Build these slides");
    assert_eq!(w.hands.shell.page(), PageId::Present);
    assert!(w.has(GO), "{:?}", w.said());
    w.click("presentai:cancel");
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.settled();
    assert_eq!(rows(&mut w), (false, false));
}

/// What the system is asked for last, asked of it, and a picture come of it.
fn chosen(w: &mut Window) {
    brought::opened(&mut w.hands.app, false);
    brings(w);
}

fn brings(w: &mut Window) {
    brought::picture(&mut w.hands.app, false, "logo.png", &picture());
    w.settled();
}

fn pictures_on(w: &Window) -> usize {
    present(w).slide().map_or(0, |slide| slide.elements.iter().filter(|e| e.kind == Element::IMAGE).count())
}

/// B1317: with Ai's panel open beside the page, what was chosen for a slide went to Ai's next message.
#[test]
fn a_picture_chosen_goes_to_whoever_asked_for_it() {
    let (mut w, _) = talking();
    w.hands.app.update_settings(|s| s.ai.panel_open = true);
    w.settled();
    assert!(w.has("ai:box"), "the panel stands beside the slide");
    let had = pictures_on(&w);
    w.click("present:tool:5");
    chosen(&mut w);
    assert_eq!((pictures_on(&w), neue_pages::ai::slides::pictures(&w.hands.app).0), (had + 1, 0));
    // Ai's own is Ai's, on the same page.
    w.click("ai:picture");
    chosen(&mut w);
    common::ai::found(&mut w, "Remove the picture");
    assert_eq!(pictures_on(&w), had + 1);
}

/// B1317: the system's dialog does not hold the window, and what it brings was put on whatever was there by then.
#[test]
fn a_picture_whose_slide_has_gone_is_put_nowhere_and_said() {
    let (mut w, _) = talking();
    let had = opened(&w);
    w.click("present:tool:5");
    brought::opened(&mut w.hands.app, false);
    let other = had.slides[1].id.clone();
    w.hands.app.with(|present: &mut Presentations, _| present.turn_to(Some(&other)));
    brings(&mut w);
    assert!(Arc::ptr_eq(&had, &opened(&w)));
    assert!(
        w.says("The picture was not used: what it was chosen for has changed. Choose it there again."),
        "{:?}",
        w.said()
    );
}

/// B1317: Picture pressed again under the system's dialog, on another slide, asks for nothing: what comes is for the first.
#[test]
fn a_second_ask_under_the_systems_dialog_takes_nothing_of_the_first() {
    let (mut w, _) = talking();
    let had = opened(&w);
    w.click("present:tool:5");
    brought::opened(&mut w.hands.app, false);
    let other = had.slides[1].id.clone();
    w.hands.app.with(|present: &mut Presentations, _| present.turn_to(Some(&other)));
    w.settled();
    w.click("present:tool:5");
    brought::refused(&mut w.hands.app);
    brings(&mut w);
    assert!(Arc::ptr_eq(&had, &opened(&w)), "it was put on the slide turned to");
    assert!(w.says("The picture was not used: what it was chosen for has changed. Choose it there again."));
}

/// B1317: a picture pasted while the system's dialog stands is one, and the file chosen in it another.
#[test]
fn a_paste_under_the_systems_dialog_takes_nothing_of_what_it_brings() {
    let (mut w, _) = talking();
    let had = pictures_on(&w);
    w.click("present:tool:5");
    brought::opened(&mut w.hands.app, false);
    w.hands.dispatch(Input::Key("v", true, false, false));
    brought::opened(&mut w.hands.app, true);
    brought::picture(&mut w.hands.app, true, "pasted.png", &picture());
    w.settled();
    assert_eq!(pictures_on(&w), had + 1, "the one pasted");
    brings(&mut w);
    assert_eq!(pictures_on(&w), had + 2, "{:?}", w.said());
}

/// B1317: a logo is for the one it was chosen for, whoever else was asked for or taken out while the system's dialog stood.
#[test]
fn a_logo_goes_to_the_one_it_was_chosen_for() {
    let (mut w, _) = talking();
    w.click("present:tool:8");
    word(&mut w, "Shoutouts");
    word(&mut w, "Add someone to thank");
    word(&mut w, "Logo");
    brought::opened(&mut w.hands.app, false);
    word(&mut w, "Add someone to thank");
    word(&mut w, "Paste");
    brought::refused(&mut w.hands.app);
    brings(&mut w);
    assert_eq!(w.said().iter().filter(|said| *said == "Logo, chosen").count(), 1, "{:?}", w.said());
    word(&mut w, "Logo");
    brought::opened(&mut w.hands.app, false);
    word(&mut w, "Remove");
    word(&mut w, "Add someone to thank");
    brings(&mut w);
    assert!(!w.says("Logo, chosen"), "it was for one of those before: {:?}", w.said());
    assert!(w.says("The picture was not used: what it was chosen for has changed. Choose it there again."));
}
