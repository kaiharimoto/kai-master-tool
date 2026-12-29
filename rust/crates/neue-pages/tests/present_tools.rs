//! What Present's tools do that Kotlin's own answers (`fixtures/tools/present.json`) do not hold: a slide shown as a picture to a
//! model that sees, nothing touched while a talk is shown, and an edit held to the talk the person was asked of.

use neue_pages_common as common;

use std::time::Duration;

use common::window::Window;
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::chat::{AiSession, ToolResult, ToolUse};
use neue_core::json::{Element, Object, parse};
use neue_core::kotlin::random::Random;
use neue_core::kotlinx::{self, Config};
use neue_core::model::card::{Card, CardId};
use neue_core::present::present_model::{Element as On, Presentation};
use neue_core::present::slide_layouts;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_core::ydk::deck_exports::unbase64;
use neue_pages::builder::Form;
use neue_pages::present::holder::Presentations;
use neue_pages::tools::{Caller, Host};
use skia_safe::{Data, Image};

const HERALD: i32 = 900_000_301;

/// A talk of two slides, the second with a card on it.
fn talk(id: &str) -> Presentation {
    let mut random = Random::new(3);
    let mut slides = vec![
        slide_layouts::slide(slide_layouts::TITLE, &mut random),
        slide_layouts::slide(slide_layouts::CARD_FOCUS, &mut random),
    ];
    for on in slides[1].elements.iter_mut().filter(|on| on.kind == On::CARD) {
        on.cards = vec![HERALD];
    }
    Presentation { slides, ..Presentation::new(id, id) }
}

fn window() -> Window {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    let card = Card { id: CardId(HERALD), name: "Example Herald".into(), ..Card::default() };
    let app = &mut w.hands.app;
    app.builder.renew_pool(CardIndex::build(vec![card]));
    app.with(|present: &mut Presentations, _| {
        present.ensure_loaded();
        present.create(talk("talk-b"));
        present.create(talk("talk-a"));
    });
    app.with(|host: &mut Host, _| host.talk.session = Some(AiSession::new("conv")));
    w
}

fn on(w: &mut Window, provider: &str, model: &str) {
    let one = kotlinx::decode::<AiConnection>(
        &format!(r#"{{"id":"one","provider":"{provider}","label":"One","model":"{model}"}}"#),
        &Config::DEFAULT,
    )
    .expect("one");
    w.hands.app.update_settings(|s| s.ai.connections = vec![one]);
}

fn input(text: &str) -> Object {
    let Ok(Element::Object(input)) = parse(text) else { panic!("{text}") };
    input
}

/// The answer, `meanwhile` done to the window each time it is not there yet: what the person is asked, or none.
fn asked(
    w: &mut Window,
    tool: &str,
    text: &str,
    mut meanwhile: impl FnMut(&mut Window, Option<(u64, Asked)>),
) -> ToolResult {
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let input = input(text);
    let call = ToolUse { id: "call".into(), name: tool.into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    for _ in 0..60_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        let question = w.hands.app.with(|host: &mut Host, _| host.asking().map(|(id, asked)| (id, asked.clone())));
        meanwhile(w, question);
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{tool} never came back")
}

fn tool(w: &mut Window, name: &str, text: &str) -> ToolResult {
    asked(w, name, text, |_, question| assert!(question.is_none()))
}

fn face() -> Image {
    let mut surface = skia_safe::surfaces::raster_n32_premul((421, 614)).expect("room");
    surface.canvas().clear(skia_safe::Color::from_rgb(200, 30, 30));
    surface.image_snapshot()
}

#[test]
fn a_model_that_sees_is_shown_the_slide_itself_and_it_is_kept_with_the_conversation() {
    let mut w = window();
    on(&mut w, "anthropic", "a-model");
    let seen = tool(&mut w, "present_view", r#"{"slide":1}"#);
    assert!(!seen.is_error, "{}", seen.content);
    assert!(
        seen.content.starts_with("The slide as the audience sees it, every build done, is attached"),
        "{}",
        seen.content
    );
    let [picture] = &seen.pictures[..] else { panic!("{} pictures", seen.pictures.len()) };
    assert_eq!((picture.width, picture.height, &*picture.mime), (960, 540, "image/png"));
    assert!(picture.file.starts_with("images/conv/"), "{}", picture.file);
    let sent = unbase64(picture.data.as_ref().expect("its bytes")).expect("base64");
    let root = w.hands.app.folder.clone().expect("a folder");
    assert_eq!(root.read(&format!("ai/{}", picture.file)).expect("kept"), sent);
    let drawn = Image::from_encoded(Data::new_copy(&sent)).expect("a picture");
    assert_eq!((drawn.width(), drawn.height()), (960, 540));
    let turned = w.hands.app.with(|present: &mut Presentations, _| present.slide().map(|slide| slide.layout.clone()));
    assert_eq!(turned.as_deref(), Some(slide_layouts::TITLE));
}

#[test]
fn no_picture_goes_to_a_model_that_may_not_see_nor_to_a_command_line_app() {
    let mut w = window();
    for (provider, model) in
        [("claude-code", "a-model"), ("codex", "a-model"), ("custom", "nobody-knows"), ("openai", "gpt-3.5")]
    {
        on(&mut w, provider, model);
        let seen = tool(&mut w, "present_view", r#"{"slide":1}"#);
        assert!(!seen.is_error && seen.pictures.is_empty(), "{provider}: {}", seen.content);
        assert!(seen.content.starts_with("Slide 1 of 2"), "{provider}: {}", seen.content);
    }
    on(&mut w, "anthropic", "a-model");
    w.hands.app.with(|host: &mut Host, _| host.talk.session = None);
    assert!(
        tool(&mut w, "present_view", r#"{"slide":1}"#).pictures.is_empty(),
        "there is no conversation to keep it with"
    );
}

#[test]
fn a_slide_is_shown_once_its_cards_are_here() {
    let mut w = window();
    on(&mut w, "anthropic", "a-model");
    let mut looks = 0;
    let seen = asked(&mut w, "present_view", r#"{"slide":2}"#, |w, _| {
        looks += 1;
        if looks == 40 {
            w.hands.app.faces.put(HERALD, face());
        }
    });
    assert!(looks >= 40, "it did not wait for the card: {looks}");
    let sent = unbase64(seen.pictures[0].data.as_ref().expect("its bytes")).expect("base64");
    let drawn = Image::from_encoded(Data::new_copy(&sent)).expect("a picture");
    let mut pixels = vec![0_u8; 960 * 540 * 4];
    let info =
        skia_safe::ImageInfo::new((960, 540), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
    assert!(drawn.read_pixels(&info, &mut pixels, 960 * 4, (0, 0), skia_safe::image::CachingHint::Allow));
    let red = pixels.chunks(4).filter(|p| p[0] > 150 && p[1] < 90 && p[2] < 90).count();
    assert!(red > 5_000, "the card is not on it: {red}");
}

#[test]
fn nothing_is_edited_while_a_talk_is_shown_or_something_is_being_made() {
    let mut w = window();
    let edit = r#"{"ops":[{"action":"set_props","name":"Changed"}]}"#;
    let refused = |w: &mut Window| {
        let said = tool(w, "present_edit", edit);
        assert!(said.is_error && said.content.starts_with("Wait until the running presentation"), "{}", said.content);
    };
    let (go, told) = std::sync::mpsc::channel::<()>();
    w.hands.app.with(|present: &mut Presentations, _| {
        present.job("Reading profile", move || {
            told.recv().ok();
            Err("It was no profile.".into())
        });
    });
    refused(&mut w);
    go.send(()).expect("the job waits");
    for _ in 0..60_000 {
        w.settled();
        if w.hands.app.with(|present: &mut Presentations, _| present.job.is_none()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(w.hands.app.with(|present: &mut Presentations, _| present.play(0, 0)));
    refused(&mut w);
    let name = w.hands.app.with(|present: &mut Presentations, _| present.open().map(|open| open.name.clone()));
    assert_eq!(name.as_deref(), Some("talk-a"));
}

#[test]
fn an_edit_is_not_made_to_a_talk_opened_while_the_person_was_asked() {
    let mut w = window();
    w.hands.app.update_settings(|s| s.ai.tiers.write = "ask".into());
    let edit = r#"{"ops":[{"action":"set_props","name":"Changed"}]}"#;
    let mut turned = false;
    let said = asked(&mut w, "present_edit", edit, |w, question| {
        let Some((id, _)) = question else { return };
        w.hands.app.with(|present: &mut Presentations, _| {
            let other = present.library.iter().find(|p| p.id == "talk-b").cloned().expect("the other");
            present.open_it(&other);
        });
        turned = true;
        w.hands.app.with(|host: &mut Host, app| host.say(app, id, Said::Confirmed(true)));
    });
    assert!(turned && said.is_error && said.content.contains("presentation"), "{}", said.content);
    let names = w
        .hands
        .app
        .with(|present: &mut Presentations, _| present.library.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
    assert!(!names.contains(&"Changed".to_string()), "{names:?}");
}

#[test]
fn an_outline_that_does_not_read_is_said_and_nothing_is_made() {
    let mut w = window();
    for plan in ["{}", r#""words""#, "null"] {
        let said = tool(&mut w, "present_edit", &format!(r#"{{"ops":[{{"action":"create","profile_plan":{plan}}}]}}"#));
        assert!(said.is_error && said.content.starts_with("1. Profile unchanged. "), "{plan}: {}", said.content);
        assert!(said.content.contains("Stopped there"), "{plan}: {}", said.content);
    }
    let all = w.hands.app.with(|present: &mut Presentations, _| present.library.len());
    assert_eq!(all, 2);
}

#[test]
fn the_slide_last_worked_on_is_turned_to_with_nothing_selected_on_it() {
    let mut w = window();
    w.hands.app.with(|present: &mut Presentations, _| {
        let on = present.slide().expect("the first").elements[0].id.clone();
        present.selection = vec![on];
    });
    let ops = r#"{"ops":[{"action":"add_module","type":"DECKLIST"},{"action":"set_props","name":"Named"}]}"#;
    let said = tool(&mut w, "present_edit", ops);
    assert!(said.content.contains("Check it with present_view {slide: 3}."), "{}", said.content);
    w.hands.app.with(|present: &mut Presentations, _| {
        assert_eq!(present.slide_index(), 2);
        assert!(present.selection.is_empty());
        assert_eq!(present.steps().0, Some("Ai: add module, set props"));
        assert!(present.undo());
        assert_eq!(present.open().map(|open| (open.name.as_str(), open.slides.len())), Some(("talk-a", 2)));
    });
}

/// Critic A's: what the person does to the open talk, and to their settings, while a profile is made is not taken back by the
/// batch, whether or not the profile comes to anything; and none is opened over a show begun meanwhile. A busy computer can have the
/// profile made before the window's thread is back from asking for it: that is tried again, and one made so every time falls.
#[test]
fn what_the_person_does_while_a_profile_is_made_stands() {
    for (chapters, shows) in [(r#","guide_chapters":["none-such"]"#, false), ("", false), ("", true)] {
        let stood = (0..5).any(|_| stands_while_a_profile_is_made(chapters, shows));
        assert!(stood, "it was made before anything could be done, every time: {chapters:?}, {shows}");
    }
}

/// Whether there was time to do anything meanwhile; and what was done, held to.
fn stands_while_a_profile_is_made(chapters: &str, shows: bool) -> bool {
    let mut w = window();
    w.keep("deck-a", "A deck", &[0, 0, 0], None);
    let make = format!(r#"{{"action":"create","guide_profile":true,"deck_id":"deck-a"{chapters}}}"#);
    let ops = format!(r#"{{"ops":[{{"action":"set_props","name":"Ai's"}},{make}]}}"#);
    let mut done = false;
    let said = asked(&mut w, "present_edit", &ops, |w, _| {
        let named = |present: &mut Presentations, _: &mut _| present.open().is_some_and(|open| open.name == "Ai's");
        if done || !w.hands.app.with(named) {
            return;
        }
        done = true;
        w.hands.app.with(|present: &mut Presentations, _| {
            present.edit("Mine", None, |open, _| Presentation { creator: "The person".into(), ..open });
            assert!(!shows || present.play(0, 0));
        });
        w.hands.app.update_settings(|s| s.present.theme_chosen = !s.present.theme_chosen);
    });
    if !done {
        return false;
    }
    assert!(w.hands.app.settings().present.theme_chosen);
    let all = w.hands.app.with(|present: &mut Presentations, _| present.library.clone());
    let mine = all.iter().find(|p| p.id == "talk-a").expect("the first");
    assert_eq!((mine.name.as_str(), mine.creator.as_str()), ("Ai's", "The person"));
    let refused = !chapters.is_empty() || shows;
    assert_eq!((said.content.contains("Profile unchanged."), all.len()), (refused, if refused { 2 } else { 3 }));
    if shows {
        assert!(said.content.contains("Wait until the running presentation"), "{}", said.content);
        let still = w.hands.app.with(|present: &mut Presentations, _| present.playing.is_some());
        assert!(still && w.hands.app.with(|p: &mut Presentations, _| p.open().is_some_and(|o| o.id == "talk-a")));
    }
    true
}
