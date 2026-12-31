//! Pictures shown to Ai, as a window hands them to it (`Attachments.kt`, `PictureViews.kt`, `PictureFilesTest`): chosen, pasted
//! and dropped, waiting beside the box, sent as files of their conversation, drawn with the message and opened large.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::ai::{DESK, Made, ai, open, send, window};
use common::window::Window;
use neue_core::ai::chat::Role;
use neue_core::ai::vision::picture_fit;
use neue_pages::ai::{hands, pictures};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::menus::Ask;
use skia_safe::{AlphaType, Color, ColorType, EncodedImageFormat, ImageInfo, Rect, surfaces};

/// A picture `wide` by `high`, one half of it one colour and the other another, as a file.
fn picture((wide, high): (i32, i32), kind: EncodedImageFormat) -> Vec<u8> {
    let info = ImageInfo::new((wide, high), ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(Color::from_rgb(200, 40, 40));
    let mut paint = skia_safe::Paint::default();
    paint.set_color(Color::from_rgb(40, 40, 200));
    surface.canvas().draw_rect(Rect::from_wh(wide as f32 / 2.0, high as f32), &paint);
    surface.image_snapshot().encode(None, kind, 90).expect("a file").as_bytes().to_vec()
}

fn small() -> Vec<u8> {
    picture((40, 20), EncodedImageFormat::PNG)
}

/// What is made ready on a thread, heard.
fn heard(w: &mut Window) {
    for _ in 0..12_000 {
        w.settled();
        if !w.says("Reading") {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    w.settled();
}

/// A press on the message's picture until it opens large: its file is read on a thread, and before that there is nothing to open.
fn opens_large(w: &mut Window) -> bool {
    for _ in 0..12_000 {
        w.settled();
        w.click("ai:shown:0:0");
        if w.has("ai:shown-close") {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

fn give(w: &mut Window, bytes: &[u8]) {
    w.hands.app.given("lantern.png", bytes);
    heard(w);
}

/// How many wait beside the box.
fn waiting(w: &Window) -> usize {
    w.said().iter().filter(|said| *said == "Remove the picture").count()
}

fn begun(made: &Made) -> usize {
    made.0.borrow().begun.len()
}

#[test]
fn a_picture_is_sent_no_larger_than_a_model_reads() {
    let ready = pictures::prepare(1, "a.png", &small()).expect("a picture");
    assert_eq!((ready.size, ready.mime.as_str()), ((40, 20), "image/png"));
    let ready = pictures::prepare(2, "a.jpg", &picture((40, 20), EncodedImageFormat::JPEG)).expect("a picture");
    assert_eq!(ready.mime, "image/jpeg");
    // One of a phone's, on its side.
    let large = picture((4000, 3000), EncodedImageFormat::JPEG);
    let ready = pictures::prepare(3, "photo.jpg", &large).expect("a picture");
    assert_eq!(ready.size, picture_fit::size(4000, 3000));
    let shown = ready.shown.expect("it as pixels");
    assert_eq!((shown.width(), shown.height()), ready.size);
    assert!(ready.size.0 <= picture_fit::LONG_SIDE && ready.bytes.len() < large.len());
    assert!(pictures::prepare(4, "a.png", b"not a picture").is_none());
    assert!(pictures::prepare(5, "a.png", &small()[..20]).is_none(), "nor half of one");
}

#[test]
fn a_picture_waits_beside_the_box_and_goes_with_the_message() {
    let (mut w, made) = open(DESK);
    w.click("ai:picture");
    assert!(matches!(&w.asked()[..], [Ask::ChoosePicture]));
    give(&mut w, &small());
    assert_eq!(waiting(&w), 1);
    // With no word it can be sent.
    assert_eq!(w.why_not("ai:send"), None);
    give(&mut w, &picture((30, 60), EncodedImageFormat::JPEG));
    assert_eq!(waiting(&w), 2);
    w.click("ai:out:1");
    assert_eq!(waiting(&w), 1);
    give(&mut w, &small());
    send(&mut w, "What is this?");
    assert_eq!((waiting(&w), begun(&made)), (0, 1));
    let session = made.0.borrow().begun[0].session.clone();
    let turn = session.turns.last().expect("a turn");
    assert_eq!((turn.role, turn.text().as_str(), turn.images().len()), (Role::User, "What is this?", 2));
    let root = w.hands.app.folder.clone().expect("a folder");
    for (image, (size, kind)) in turn.images().into_iter().zip([((30, 60), "jpg"), ((40, 20), "png")]) {
        assert_eq!((image.width, image.height), size, "in the order they were given");
        assert!(image.file.starts_with(&format!("images/{}/", session.id)) && image.file.ends_with(kind), "{image:?}");
        assert!(image.data.is_none(), "no picture is ever inside a conversation");
        assert!(!root.read(&format!("ai/{}", image.file)).expect("its file").is_empty());
    }
    let kept = serde_json::to_string(&format!("{session:?}")).expect("words");
    assert!(kept.len() < 4_000, "nor in what is said of it: {}", kept.len());
}

#[test]
fn the_same_picture_twice_is_one_file() {
    let (mut w, made) = open(DESK);
    give(&mut w, &small());
    give(&mut w, &small());
    send(&mut w, "Twice");
    let session = made.0.borrow().begun[0].session.clone();
    let files: Vec<String> = session.turns[0].images().iter().map(|image| image.file.clone()).collect();
    assert_eq!(files[0], files[1]);
    let root = w.hands.app.folder.clone().expect("a folder");
    assert_eq!(root.files(&format!("ai/images/{}", session.id)).expect("the folder").len(), 1);
}

#[test]
fn a_sent_picture_is_drawn_from_its_file_and_opened_large() {
    let (mut w, _made) = open(DESK);
    give(&mut w, &small());
    send(&mut w, "Look");
    heard(&mut w);
    let at = w.hands.page.press_at("ai:shown:0:0").expect("it");
    // Alone in its message it is 160 high, and no wider than its shape or two and a half times that.
    assert_eq!((at[2] - at[0], at[3] - at[1]), (320.0, 160.0));
    assert!(opens_large(&mut w) && w.says("Picture") && w.has("ai:shown-close"), "{:?}", w.said());
    w.click("ai:shown-close");
    assert!(!w.has("ai:shown-close"));
}

/// A conversation that came from elsewhere may name any file: only one of the pictures' own is looked for.
#[test]
fn a_picture_that_is_none_of_the_conversations_is_not_read() {
    let (mut w, _) = open(DESK);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("elsewhere").expect("a folder");
    root.write("elsewhere/a.png", &small()).expect("written");
    let text = r#"{"id":"far","createdAt":0,"updatedAt":0,"connection":"one","turns":[{"role":"USER","at":0,"parts":[
        {"type":"image","file":"images/../../elsewhere/a.png","mime":"image/png","width":40,"height":20}]}]}"#;
    let session = neue_core::kotlinx::decode(text, &neue_core::ai::chat::SESSION_JSON);
    let Ok(session) = session else { panic!("{session:?}") };
    common::ai::show(&mut w, session);
    std::thread::sleep(Duration::from_millis(50));
    w.settled();
    w.click("ai:shown:0:0");
    assert!(!w.has("ai:shown-close"), "there is nothing to open");
}

#[test]
fn what_is_no_picture_is_said_and_one_too_many_is_not_taken() {
    let (mut w, _) = open(DESK);
    let mut broken = small();
    broken.truncate(24);
    give(&mut w, &broken);
    assert!(w.mentions("That is not a picture Ai can read"), "{:?}", w.said());
    for _ in 0..picture_fit::MOST {
        give(&mut w, &small());
    }
    assert_eq!(waiting(&w), picture_fit::MOST);
    give(&mut w, &small());
    assert!(w.mentions("5 pictures at most in one message"), "{:?}", w.said());
    assert_eq!(waiting(&w), picture_fit::MOST);
}

#[test]
fn a_picture_given_to_the_window_is_ais_only_while_its_conversation_is_on_show() {
    let (mut w, _) = window(DESK);
    w.hands.app.dropping = true;
    w.settled();
    let head = "Drop it: the picture goes with your next message";
    assert!(!w.says(head));
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    assert!(w.says(head));
    w.click("ai:more");
    assert!(!w.says(head));
    w.hands.app.given("a.png", &small());
    heard(&mut w);
    assert!(ai(&w).session().is_none() && waiting(&w) == 0);
}

#[test]
fn ctrl_v_in_ais_box_asks_for_a_picture_first_and_elsewhere_for_words() {
    let (mut w, _) = open(DESK);
    w.click("ai:box");
    w.asked();
    w.hands.dispatch(Input::Key("v", true, false, false));
    assert!(matches!(&w.asked()[..], [Ask::PasteForAi]));
    w.click("ai:name");
    w.asked();
    w.hands.dispatch(Input::Key("v", true, false, false));
    assert!(matches!(&w.asked()[..], [Ask::PasteWords]));
}

#[test]
fn a_model_that_sees_nothing_is_said_beside_the_picture() {
    let (mut w, _) = open(DESK);
    w.hands.app.update_settings(|s| s.ai.connections[0].model = "deepseek-chat".into());
    let said = "This model may not see pictures. Pick one that can in quick settings.";
    w.settled();
    assert!(!w.says(said));
    give(&mut w, &small());
    assert!(w.says(said), "{:?}", w.said());
    w.hands.app.update_settings(|s| s.ai.connections[0].model = "claude-opus-5-5".into());
    w.settled();
    assert!(!w.says(said));
}

#[test]
fn a_message_with_a_picture_waits_whole_while_ai_works_and_comes_back_whole() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Begin");
    give(&mut w, &small());
    send(&mut w, "And this");
    assert!(w.mentions("And this") && w.mentions("a picture"), "{:?}", w.said());
    assert_eq!((waiting(&w), begun(&made)), (0, 1));
    w.click("ai:stop");
    assert_eq!(waiting(&w), 1);
    assert!(common::ai::draft(&w).contains("And this"));
}

#[test]
fn a_phones_camera_is_asked_for_and_a_desk_has_none() {
    let (mut w, _) = open(DESK);
    assert!(!w.has("ai:photo"));
    w.hands.app.android = true;
    w.settled();
    w.click("ai:photo");
    assert!(matches!(&w.asked()[..], [Ask::TakePhoto]));
    let _ = Form::Desk;
}

#[test]
fn a_message_waits_for_the_picture_it_is_about() {
    let (mut w, made) = open(DESK);
    w.click("ai:box");
    w.typed("What is this?");
    w.hands.app.given("large.png", &picture((3000, 2000), EncodedImageFormat::PNG));
    w.hands.lay_out();
    assert_eq!(w.why_not("ai:send").as_deref(), Some("A picture is still being read"));
    w.key("enter");
    assert!(begun(&made) == 0 && w.says("A picture is still being read"));
    heard(&mut w);
    assert_eq!(w.why_not("ai:send"), None);
    w.key("enter");
    let session = made.0.borrow().begun[0].session.clone();
    assert_eq!((session.turns[0].text().as_str(), session.turns[0].images().len()), ("What is this?", 1));
}

#[test]
fn a_picture_dropped_on_a_card_opened_large_is_not_ais() {
    let (mut w, _made) = open(DESK);
    assert!(pictures::takes(&w.hands.app));
    let card = w.hands.app.builder.deck.main[0];
    w.hands.app.desk.viewing = Some(card);
    assert!(!pictures::takes(&w.hands.app));
}

#[test]
fn a_picture_a_sync_brings_later_is_drawn_when_it_is_there() {
    let (mut w, _made) = open(DESK);
    give(&mut w, &small());
    send(&mut w, "Look");
    let session = ai(&w).session().expect("one").clone();
    let file = format!("ai/{}", session.turns[0].images()[0].file);
    let root = w.hands.app.folder.clone().expect("a folder");
    let kept = root.read(&file).expect("its file");
    root.remove_file(&file).expect("taken away");
    // Another window's first sight of it: nothing is known of it yet.
    let (mut w, _made) = open(DESK);
    w.hands.app.folder = Some(root.clone());
    w.hands.app.with(|ai: &mut neue_pages::ai::AiState, _| ai.show(Some(session)));
    let opens = |w: &mut Window| {
        for _ in 0..60 {
            w.settled();
            std::thread::sleep(Duration::from_millis(5));
        }
        w.click("ai:shown:0:0");
        let opened = w.says("Close");
        w.key("escape");
        opened
    };
    assert!(!opens(&mut w), "it is not there");
    root.write(&file, &kept).expect("brought");
    let given_up = Instant::now() + Duration::from_mins(3);
    while !opens(&mut w) {
        assert!(Instant::now() < given_up, "it is never drawn");
    }
}

/// A picture that no file makes small: every point of it another colour.
fn noise((wide, high): (i32, i32)) -> Vec<u8> {
    let info = ImageInfo::new((wide, high), ColorType::N32, AlphaType::Opaque, None);
    let mut last = 7_u32;
    let mut next = || {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        last.to_be_bytes()[0]
    };
    let points: Vec<u8> = (0..wide * high).flat_map(|_| [next(), next(), next(), 255]).collect();
    let data = skia_safe::Data::new_copy(&points);
    let image = skia_safe::images::raster_from_data(&info, data, info.min_row_bytes()).expect("an image");
    image.encode(None, EncodedImageFormat::PNG, None).expect("a file").as_bytes().to_vec()
}

#[test]
fn a_png_too_large_to_send_becomes_a_jpeg() {
    let large = noise((1_000, 1_000));
    assert!(i32::try_from(large.len()).expect("a length") > picture_fit::PNG_BYTES);
    let ready = pictures::prepare(1, "a.png", &large).expect("a picture");
    assert_eq!((ready.mime.as_str(), ready.size), ("image/jpeg", (1_000, 1_000)));
}

#[test]
fn pictures_given_in_one_breath_are_counted_and_kept_in_their_order() {
    let (mut w, made) = open(DESK);
    // The first is long in the making, and the others are ready before it.
    w.hands.app.given("first.png", &picture((3_000, 2_000), EncodedImageFormat::PNG));
    for _ in 0..picture_fit::MOST {
        w.hands.app.given("small.png", &small());
    }
    w.hands.lay_out();
    assert!(w.mentions("5 pictures at most in one message"), "{:?}", w.said());
    heard(&mut w);
    assert_eq!(waiting(&w), picture_fit::MOST);
    send(&mut w, "In order");
    let session = made.0.borrow().begun[0].session.clone();
    let wide: Vec<i32> = session.turns[0].images().iter().map(|image| image.width).collect();
    assert_eq!(wide, [picture_fit::size(3_000, 2_000).0, 40, 40, 40, 40]);
}

#[test]
fn a_message_whose_picture_cannot_be_kept_is_not_sent() {
    let (mut w, made) = open(DESK);
    give(&mut w, &small());
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai").expect("a folder");
    root.write("ai/images", b"a file where the folder would be").expect("written");
    send(&mut w, "Look");
    assert_eq!((begun(&made), waiting(&w)), (0, 1));
    assert!(w.mentions("The picture could not be kept") && common::ai::draft(&w).contains("Look"), "{:?}", w.said());
}

#[test]
fn a_picture_a_dialog_asked_for_is_not_ais() {
    let (mut w, _made) = open(DESK);
    hands::open_settings(&mut w.hands.app);
    assert!(!pictures::takes(&w.hands.app));
    w.hands.app.close_dialog();
    assert!(pictures::takes(&w.hands.app));
}

/// A link in the pictures' own folder that leads out of it is not followed.
#[cfg(unix)]
#[test]
fn a_link_out_of_the_pictures_folder_is_not_followed() {
    let (mut w, _made) = open(DESK);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("elsewhere").expect("a folder");
    root.create_dir("ai/images/far").expect("a folder");
    root.write("elsewhere/a.png", &small()).expect("written");
    root.write("ai/images/far/own.png", &small()).expect("written");
    let at = |name: &str| root.file_path(name).expect("a path");
    std::os::unix::fs::symlink(at("elsewhere/a.png"), at("ai/images/far/a.png")).expect("a link");
    for (name, opens) in [("own.png", true), ("a.png", false)] {
        let text = format!(
            r#"{{"id":"{name}","createdAt":0,"updatedAt":0,"connection":"one","turns":[{{"role":"USER","at":0,"parts":[
            {{"type":"image","file":"images/far/{name}","mime":"image/png","width":40,"height":20}}]}}]}}"#
        );
        let session = neue_core::kotlinx::decode(&text, &neue_core::ai::chat::SESSION_JSON).expect("a conversation");
        common::ai::show(&mut w, session);
        if opens {
            assert!(opens_large(&mut w), "{name}");
        } else {
            std::thread::sleep(Duration::from_millis(100));
            w.settled();
            w.click("ai:shown:0:0");
            assert!(!w.has("ai:shown-close"), "{name}");
        }
        w.key("escape");
    }
}
