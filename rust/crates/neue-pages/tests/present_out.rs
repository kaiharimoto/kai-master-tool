//! A talk written out and read back, and checked before it is shown: the files, what is refused, the check's four parts, and a
//! card's reason answered.

use neue_pages_common as common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::kotlinx::{Config, Map, Typed};
use neue_core::present::present_model::{Element, Presentation, Slide};
use neue_core::present::profile_plan::{ProfileSource, picture_cards, picture_names};
use neue_pages::art_library::{self, FOLDER, Manners, Ways};
use neue_pages::brought;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::faces::Faces;
use neue_pages::menus::Ask;
use neue_pages::present::holder::{self, Presentations};
use neue_pages::present::service::Made;
use neue_pages::shell::PageId;

const CHECK: &str = "present:tool:9";

/// Where `NEUE_SHOTS` names a folder, the window as it stands is written there.
fn seen(window: &Window, name: &str) {
    let Ok(dir) = std::env::var("NEUE_SHOTS") else { return };
    let (size, pixels) = (window.hands.size, window.picture());
    let info = skia_safe::ImageInfo::new(size, skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
    let data = skia_safe::Data::new_copy(&pixels);
    let image = skia_safe::images::raster_from_data(&info, data, size.0 as usize * 4).expect("a picture");
    let png = image.encode(None, skia_safe::EncodedImageFormat::PNG, None).expect("a png");
    std::fs::write(format!("{dir}/{name}.png"), png.as_bytes()).expect("written");
}

fn present(window: &Window) -> &Presentations {
    window.hands.app.held::<Presentations>().expect("Present")
}

fn opened(window: &Window) -> Arc<Presentation> {
    Arc::clone(present(window).open().expect("one open"))
}

/// Ticked until `done`, as a window is woken by its threads.
fn until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let end = Instant::now() + Duration::from_mins(1);
    while !done(window) {
        assert!(Instant::now() < end, "never {what}: {:?}", window.said());
        window.hands.app.follow_rules();
        window.settled();
        std::thread::sleep(Duration::from_millis(3));
    }
    window.settled();
}

fn waited(window: &mut Window) {
    until(window, "ended", |window| {
        let present = present(window);
        present.loaded && present.job.is_none() && present.made.is_none()
    });
}

/// The press that says `label` among those whose names start with `prefix`.
fn reads(window: &Window, prefix: &str, label: &str) -> String {
    let page = &window.hands.page;
    let read = page.readings().into_iter().filter(|r| r.value == label).map(|r| r.exact);
    let mut on = read.flat_map(|r| {
        page.presses()
            .into_iter()
            .filter(move |(_, b)| b[0] <= r[0] + 1.0 && b[1] <= r[1] + 1.0 && b[2] >= r[2] - 1.0 && b[3] >= r[3] - 1.0)
    });
    let found = on.find(|(press, _)| press.name.starts_with(prefix));
    found.unwrap_or_else(|| panic!("no {label:?} in {:?}", window.said())).0.name.clone()
}

fn press(window: &mut Window, label: &str) {
    let name = reads(window, "present:asked:", label);
    window.click(&name);
}

fn foot(window: &mut Window, label: &str) {
    let name = reads(window, "present:foot:", label);
    window.click(&name);
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:#?}", window.said());
}

fn picture(red: u8) -> Vec<u8> {
    let mut surface = skia_safe::surfaces::raster_n32_premul((59, 86)).expect("a surface");
    surface.canvas().clear(skia_safe::Color::from_rgb(red, 90, 30));
    let image = surface.image_snapshot();
    image.encode(None, skia_safe::EncodedImageFormat::JPEG, 90).expect("a jpeg").as_bytes().to_vec()
}

const DECK: &str = "made-up-deck";

/// A guide profile of a deck that is saved, open in the editor; its prints are here when `prints`.
fn profiled(prints: bool) -> Window {
    let mut window = Window::over(Form::Desk, (1920, 1200), 1.0, PageId::Present);
    window.keep(DECK, "Made-up tide", &[0, 0, 0, 1, 1, 2], None);
    let ids: Vec<i32> = [0, 1, 2].map(|i: usize| window.hands.app.builder.cards.cards()[i].id.0).to_vec();
    let root = window.hands.app.folder.clone().expect("a folder");
    if prints {
        root.create_dir("pictures/cards").expect("made");
        for (id, red) in ids.iter().zip([10, 90, 200]) {
            root.write(&format!("pictures/cards/{id}.jpg"), &picture(red)).expect("a print");
        }
    }
    let book = GuideBook {
        chapters: vec![Chapter { summary: "Slow water.".into(), ..Chapter::new("c1", "Ebb") }],
        ..GuideBook::new("The tide")
    };
    root.create_dir("ai/guides").expect("made");
    let text = neue_core::json::write(&book.write(&Config::DEFAULT).expect("a tree")).expect("its text");
    root.write(&format!("ai/{}", guide_book::path(DECK)), text.as_bytes()).expect("a guide");
    waited(&mut window);
    window.hands.app.go(PageId::Present, Some(DECK.into()));
    window.settled();
    window.click("presentnew:make");
    waited(&mut window);
    assert_eq!(opened(&window).deck.as_ref().and_then(|deck| deck.deck_id.as_deref()), Some(DECK));
    window
}

/// What comes after a file's last dot.
fn kind(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, kind)| kind)
}

fn export(window: &mut Window, row: &str) -> (String, Vec<u8>) {
    window.asked();
    window.click("present:bar:export");
    window.click(&format!("menu:export:{row}"));
    until(window, "written", |window| !window.hands.app.asked.is_empty());
    match window.asked().pop() {
        Some(Ask::KeepDocument { name, bytes, .. }) => (name, bytes),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_pdf_and_a_slideshow_are_written_a_slide_at_a_time() {
    let mut window = profiled(true);
    change(&mut window, |p| p.slides[1].hidden = true);
    let shown = opened(&window).slides.iter().filter(|slide| !slide.hidden).count();
    assert_eq!(shown + 1, opened(&window).slides.len());
    window.click("present:bar:export");
    window.click("menu:export:pdf");
    says(&window, "Writing the PDF");
    seen(&window, "writing");
    says(&window, &format!("1 of {shown}"));
    says(&window, "The audience copy leaves out notes and the camera feed.");
    until(&mut window, "written", |window| !window.hands.app.asked.is_empty());
    let Some(Ask::KeepDocument { name, bytes, .. }) = window.asked().pop() else { panic!("a document") };
    assert!(kind(&name) == "pdf" && !window.hands.app.dialog_open(), "{name}");
    assert_eq!(String::from_utf8_lossy(&bytes).matches("/Type /Page ").count(), shown);
    let (name, bytes) = export(&mut window, "offline");
    assert!(kind(&name) == "html" && String::from_utf8(bytes).expect("text").contains("\"frames\":[["));
    let (name, bytes) = export(&mut window, "thumbnail");
    assert!(name.ends_with(" thumbnail.png") && bytes.starts_with(b"\x89PNG"));
}

/// A picture on the first slide, whose reader waits until it is written into the pipe that stands where its file would, and
/// the talk's pictures being written out.
#[cfg(unix)]
fn waiting() -> (Window, std::path::PathBuf) {
    let mut window = profiled(true);
    let name = neue_pages::present::files::media_name(&picture(140), "jpg").expect("a name");
    let root = window.hands.app.folder.clone().expect("a folder");
    root.create_dir("present/media").expect("made");
    let pipe = root.file_path(&format!("present/media/{name}")).expect("a place");
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().expect("mkfifo").success());
    window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |mut p, _| {
            let mut own = Element::new("late", Element::IMAGE);
            (own.media, own.w, own.h) = (Some(name.clone()), 100.0, 100.0);
            p.slides[0].elements.push(own);
            p
        });
        let first = present.open().map(|p| p.slides[0].id.clone());
        present.turn_to(first.as_deref());
    });
    window.click("present:bar:export");
    window.click("menu:export:pictures");
    window.settled();
    assert!(!present(&window).settled([name.as_str()]), "it is on its way");
    (window, pipe)
}

/// The late picture comes. From a thread of its own: a pipe is written into once somebody reads it, and whoever does may have to
/// wait for the window to take other pictures in first.
#[cfg(unix)]
fn comes(pipe: std::path::PathBuf) {
    std::thread::spawn(move || std::fs::write(pipe, picture(140)).expect("it comes"));
}

/// Whether the late picture is seen, at `at` in `pixels` of a picture so many wide.
#[cfg(unix)]
fn late((r, g, b): (u8, u8, u8)) -> bool {
    r.abs_diff(140) < 12 && g.abs_diff(90) < 12 && b.abs_diff(30) < 12
}

#[cfg(unix)]
#[test]
fn a_slide_drawn_before_its_picture_came_is_drawn_again_and_written_whole() {
    let (mut window, pipe) = waiting();
    window.hands.wait(2_000);
    window.settled();
    says(&window, "1 of");
    comes(pipe);
    until(&mut window, "written", |window| !window.hands.app.asked.is_empty());
    let Some(Ask::KeepDocument { bytes, .. }) = window.asked().pop() else { panic!("a document") };
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
    let mut first = Vec::new();
    std::io::Read::read_to_end(&mut zip.by_index(0).expect("the first"), &mut first).expect("read");
    let image = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(&first)).expect("a picture");
    let image = image.make_raster_image(None, None).expect("its pixels");
    let c = image.peek_pixels().expect("its pixels").get_color((50, 50));
    assert!(late((c.r(), c.g(), c.b())), "{c:?}");
    // And in the editor, whose slide was drawn without it as well.
    window.settled();
    seen(&window, "late");
    let on = window.hands.page.whole("present:canvas").expect("the canvas");
    let of = present(&window);
    let (wide, high) = of.view;
    let scale = of.zoom.scale(wide, high);
    let at = (on[0] + of.zoom.origin_x(wide, high) + 20.0 * scale, on[1] + of.zoom.origin_y(wide, high) + 20.0 * scale);
    let i = (at.1 as usize * window.hands.size.0 as usize + at.0 as usize) * 4;
    let pixels = window.picture();
    assert!(late((pixels[i], pixels[i + 1], pixels[i + 2])), "{:?}", &pixels[i..i + 3]);
}

#[cfg(unix)]
#[test]
fn an_export_gives_up_on_a_picture_that_does_not_come() {
    let (mut window, _pipe) = waiting();
    window.hands.wait(8_000);
    says(&window, "Saving pictures");
    window.hands.wait(3_000);
    says(&window, "Slide 1. Some slide artwork did not load. Check sync or repair the pictures before exporting.");
}

/// `ms` with the window out of sight: woken as it asks, and never drawn.
fn unseen(window: &mut Window, ms: i64) {
    let end = window.hands.clock + ms;
    let mut woken = 0;
    while let Some(at) = window.hands.shell.wakes(&window.hands.app, window.hands.clock).filter(|at| *at <= end) {
        let hands = &mut window.hands;
        hands.clock = if at == i64::MIN { hands.clock + 16 } else { hands.clock.max(at) };
        let drawn = neue_pages::shell::Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
        hands.shell.input(&mut hands.app, &drawn, Input::Tick, hands.clock);
        woken += 1;
        assert!(woken < 100, "it is not asked again and again");
    }
    window.hands.clock = end;
}

#[cfg(unix)]
#[test]
fn an_export_waits_while_its_window_is_not_seen() {
    let (mut window, pipe) = waiting();
    unseen(&mut window, 120_000);
    // Seen again, it has its time again.
    window.settled();
    window.hands.wait(8_000);
    says(&window, "Saving pictures");
    comes(pipe);
    until(&mut window, "written", |window| !window.hands.app.asked.is_empty());
    assert!(matches!(window.asked().pop(), Some(Ask::KeepDocument { .. })) && !window.hands.app.dialog_open());
}

/// Nobody to ask: what is in the folder is all there is.
struct Nobody;

impl Ways for Nobody {
    fn may_ask(&self, _: &str) -> bool {
        false
    }

    fn picture(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
}

/// A picture of one colour, `size` pixels large.
fn plain(color: skia_safe::Color, size: (i32, i32)) -> skia_safe::Image {
    let mut surface = skia_safe::surfaces::raster_n32_premul(size).expect("a surface");
    surface.canvas().clear(color);
    surface.image_snapshot()
}

/// A presentation of a deck whose cards' originals, all blue, are in the library's folder; of the small pictures, all red, there
/// is each when `small`, and none is ever to come else. Its pictures are written out: how many pixels of them are blue, how many
/// red. The window goes out of sight for `away` milliseconds as they are asked for.
fn written_from_originals(small: bool, away: i64) -> (usize, usize) {
    let mut window = Window::over(Form::Desk, (1920, 1200), 1.0, PageId::Present);
    window.keep(DECK, "Made-up tide", &[0, 0, 0, 1, 1, 2], None);
    let ids = [0, 1, 2].map(|i: usize| window.hands.app.builder.cards.cards()[i].id.0);
    let root = window.hands.app.folder.clone().expect("a folder");
    root.create_dir(FOLDER).expect("made");
    let original = plain(skia_safe::Color::BLUE, (813, 1185));
    let original = original.encode(None, skia_safe::EncodedImageFormat::JPEG, 90).expect("a jpeg");
    window.hands.app.faces = Faces::default();
    window.hands.app.faces.fetch(true);
    for id in ids {
        root.write(&format!("{FOLDER}/{id}.jpg"), original.as_bytes()).expect("an original");
        if small {
            window.hands.app.faces.put(id, plain(skia_safe::Color::RED, (168, 246)));
        }
    }
    let manners = Manners { pace: Duration::ZERO, again: Duration::from_mins(1) };
    assert!(art_library::opened_by(&mut window.hands.app, Arc::new(Nobody), manners).is_some());
    waited(&mut window);
    window.hands.app.go(PageId::Present, Some(DECK.into()));
    window.settled();
    window.click("presentnew:make");
    waited(&mut window);
    window.asked();
    window.click("present:bar:export");
    window.click("menu:export:pictures");
    unseen(&mut window, away);
    let end = Instant::now() + Duration::from_mins(1);
    while window.hands.app.asked.is_empty() {
        assert!(Instant::now() < end && !window.mentions("did not load"), "never written: {:?}", window.said());
        // A frame as the window has it: what it drew is what is wanted next.
        window.hands.clock += 16;
        window.hands.app.faces.frame();
        window.settled();
        window.hands.app.faces.settle();
        std::thread::sleep(Duration::from_millis(3));
    }
    let Some(Ask::KeepDocument { bytes, .. }) = window.asked().pop() else { panic!("a document") };
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
    let (mut blue, mut red) = (0, 0);
    for at in 0..zip.len() {
        let mut png = Vec::new();
        std::io::Read::read_to_end(&mut zip.by_index(at).expect("one"), &mut png).expect("read");
        let image = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(&png)).expect("a picture");
        let image = image.make_raster_image(None, None).expect("its pixels");
        let pixels = image.peek_pixels().expect("its pixels");
        for y in (0..image.height()).step_by(4) {
            for x in (0..image.width()).step_by(4) {
                let c = pixels.get_color((x, y));
                blue += usize::from(c.b() > 200 && c.r() < 60 && c.g() < 60);
                red += usize::from(c.r() > 200 && c.b() < 60 && c.g() < 60);
            }
        }
    }
    (blue, red)
}

/// B1472: a card whose original is here has its picture, though its small one never came: nobody asks for that one any more.
#[test]
fn an_export_waits_for_no_small_picture_where_the_originals_are_here() {
    let (blue, _) = written_from_originals(false, 0);
    assert!(blue > 1_000, "{blue}");
}

/// And what is written out is drawn from the originals, though the small ones are here first.
#[test]
fn an_export_is_drawn_from_the_originals() {
    for away in [0, 30_000] {
        let (blue, red) = written_from_originals(true, away);
        assert!(blue > 1_000 && red == 0, "away for {away}: {blue} blue, {red} red");
    }
}

#[test]
fn an_export_is_stopped() {
    let mut window = profiled(true);
    window.click("present:bar:export");
    window.click("menu:export:pictures");
    window.click("present:export:stop");
    assert!(!window.hands.app.dialog_open());
    window.hands.wait(20_000);
    assert!(window.asked().is_empty(), "nothing comes of it");
}

#[test]
fn a_travel_copy_opens_as_a_talk_of_its_own() {
    let mut window = profiled(true);
    let before = opened(&window);
    let (name, bytes) = export(&mut window, "travel");
    assert!(kind(&name) == "neuepresent", "{name}");
    window.click("present:bar:back");
    window.click("present:import");
    assert_eq!(window.asked(), [Ask::ChooseTalk]);
    brought::talk(&mut window.hands.app, "copy.zip", &bytes);
    window.settled();
    waited(&mut window);
    let after = opened(&window);
    assert_ne!(after.id, before.id);
    let same = Presentation {
        id: before.id.clone(),
        created_at: before.created_at,
        updated_at: before.updated_at,
        ..(*after).clone()
    };
    let pinned = Presentation { card_media: after.card_media.clone(), ..(*before).clone() };
    assert_eq!(same, pinned);
    assert!(picture_names(&after).iter().all(|name| present(&window).files().intact(name)));
    // A file nobody asked for is a deck or nothing.
    window.hands.app.given("other.zip", &bytes);
    window.settled();
    assert_eq!(opened(&window).id, after.id);
}

#[test]
fn a_travel_copy_without_every_print_is_refused_in_words() {
    let mut window = profiled(false);
    window.click("present:bar:export");
    window.click("menu:export:travel");
    waited(&mut window);
    says(&window, "Some prints are missing. Attach all card pictures and export again.");
    assert!(window.asked().is_empty());
}

#[test]
fn an_outline_and_a_brief_are_of_the_saved_deck_and_an_outline_comes_back_as_slides() {
    let mut window = profiled(true);
    let (name, outline) = export(&mut window, "outline");
    assert!(name.ends_with(".profile.json"), "{name}");
    let (name, brief) = export(&mut window, "brief");
    assert!(name.ends_with(".brief.json") && String::from_utf8(brief.clone()).expect("text").contains("Slow water."));
    let (name, notes) = export(&mut window, "notes");
    assert!(name.ends_with(".speaker.txt") && String::from_utf8(notes).expect("text").contains("Speaker notes"));
    let count = present(&window).library.len();
    let given = |window: &mut Window, bytes: &[u8]| {
        window.click("present:bar:back");
        window.click("present:import");
        window.asked();
        brought::talk(&mut window.hands.app, "talk.json", bytes);
        window.settled();
        waited(window);
    };
    given(&mut window, &outline);
    assert_eq!(present(&window).library.len(), count + 1);
    assert!(opened(&window).slides.len() > 2);
    given(&mut window, &brief);
    says(&window, "This is an assistant brief.");
    assert_eq!(present(&window).library.len(), count + 1);
}

// ---- the check -----------------------------------------------------------------------------------------------------------

fn change(window: &mut Window, change: impl Fn(&mut Presentation)) {
    window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |mut p, _| {
            change(&mut p);
            p
        });
        present.seal();
    });
    window.settled();
}

/// The check opened and over: what it finds makes the dialog taller, and its tabs stand elsewhere.
fn checked(window: &mut Window) {
    window.click(CHECK);
    until(window, "checked", |window| !window.says("Checking slides"));
}

#[test]
fn the_check_says_what_is_wrong_and_goes_to_it() {
    let mut window = profiled(false);
    change(&mut window, |p| {
        p.slides[1].elements.push(Element {
            paras: vec![neue_core::present::present_model::Para::of(
                &"Far too many words for so small a box. ".repeat(30),
                neue_core::present::present_model::RunStyle::new(),
                "LEFT",
            )],
            name: "Small box".into(),
            ..Element::placed("small", Element::TEXT, 100.0, 100.0, 200.0, 60.0)
        });
    });
    checked(&mut window);
    says(&window, "0 of 3 card pictures attached");
    says(&window, "Small box");
    seen(&window, "check");
    press(&mut window, "Slide 2");
    assert!(!window.hands.app.dialog_open());
    assert_eq!(present(&window).slide_index(), 1);
}

#[test]
fn a_chapter_goes_in_only_beside_the_list_it_was_written_for() {
    let insert = |window: &mut Window| {
        checked(window);
        press(window, "Guide");
        let name = reads(window, "present:asked:", "Insert after slide 1");
        let presses = window.hands.page.presses();
        let press = presses.into_iter().find(|(press, _)| press.name == name).expect("it").0;
        let off = press.off.then(|| press.reason.clone().unwrap_or_default());
        window.key("escape");
        off
    };
    let stamped = |window: &mut Window, stamp: Option<&str>| {
        window.hands.app.with(|present: &mut Presentations, _| {
            present.edit("Test", None, |mut p, _| {
                match stamp {
                    Some(stamp) => p.profile.as_mut().expect("a profile").list_stamp = stamp.into(),
                    None => p.profile = None,
                }
                p
            });
        });
    };
    let mut window = profiled(true);
    let own = opened(&window).profile.as_ref().expect("a profile").list_stamp.clone();
    // The same cards, whatever is said of where they came from.
    for stamp in [Some(own.as_str()), Some("another"), None] {
        stamped(&mut window, stamp);
        assert_eq!(insert(&mut window), None, "{stamp:?}");
        while present(&window).open().expect("one").profile.as_ref().is_none_or(|of| of.list_stamp != own) {
            assert!(window.hands.app.with(|present: &mut Presentations, _| present.undo()));
        }
    }
    window.keep(DECK, "Made-up tide", &[0, 0, 0, 1, 1, 3], None);
    assert_eq!(insert(&mut window).as_deref(), Some("The builder and presentation have different lists."));
}

#[test]
fn prints_that_are_here_are_attached_from_the_check() {
    let mut window = profiled(true);
    change(&mut window, |p| p.card_media = Map(Vec::new()));
    checked(&mut window);
    says(&window, "0 of 3 card pictures attached");
    press(&mut window, "Attach pictures");
    waited(&mut window);
    until(&mut window, "checked again", |window| !window.says("Checking slides"));
    says(&window, "3 of 3 card pictures attached");
    assert_eq!(opened(&window).card_media.0.len(), 3);
}

#[test]
fn the_default_print_takes_the_place_of_the_persons_own_in_this_talk_alone() {
    let mut window = profiled(true);
    let id = picture_cards(&opened(&window))[0];
    let before = opened(&window).card_media.clone();
    change(&mut window, |p| {
        if let Some(deck) = &mut p.deck {
            deck.arts = Map(vec![(id, -1)]);
        }
        p.card_media.0.retain(|(of, _)| *of != id);
    });
    checked(&mut window);
    press(&mut window, "Review custom pictures");
    says(&window, "The Builder keeps your artwork.");
    seen(&window, "custom");
    press(&mut window, "Use default");
    waited(&mut window);
    let after = opened(&window);
    assert!(after.deck.as_ref().is_some_and(|deck| deck.arts.0.is_empty()));
    let of = |media: &Map<i32, String>| media.0.iter().find(|(of, _)| *of == id).cloned();
    assert_eq!(of(&after.card_media), of(&before));
    // With no print here the person's own stays.
    let mut window = profiled(false);
    change(&mut window, |p| {
        if let Some(deck) = &mut p.deck {
            deck.arts = Map(vec![(id, -1)]);
        }
    });
    checked(&mut window);
    press(&mut window, "Review custom pictures");
    press(&mut window, "Use default");
    waited(&mut window);
    says(&window, "Your custom picture is still in place.");
    assert_eq!(opened(&window).deck.as_ref().map(|deck| deck.arts.0.clone()), Some(vec![(id, -1)]));
}

#[test]
fn the_outline_finds_a_slide_by_what_it_says() {
    let mut window = profiled(false);
    change(&mut window, |p| p.slides[2].notes = "Mention the lighthouse".into());
    checked(&mut window);
    press(&mut window, "Outline");
    let find = reads(&window, "present:asked:", "Find a slide, chapter or speaker cue");
    window.click(&find);
    window.hands.dispatch(Input::Query("LIGHTHOUSE"));
    window.settled();
    let numbers = |window: &Window| {
        let presses = window.hands.page.presses();
        presses
            .iter()
            .filter(|(press, _)| press.caption.as_deref().is_some_and(|c| c.starts_with("Edit slide")))
            .count()
    };
    assert_eq!(numbers(&window), 1, "{:?}", window.said());
    press(&mut window, "Present");
    let playing = present(&window).playing.as_ref().expect("a show");
    assert_eq!(playing.cursor.slide, 2);
    window.key("escape");
    checked(&mut window);
    press(&mut window, "Outline");
    let find = reads(&window, "present:asked:", "Find a slide, chapter or speaker cue");
    window.click(&find);
    window.hands.dispatch(Input::Query("nowhere at all"));
    window.settled();
    says(&window, "No slides match.");
}

#[test]
fn saving_here_goes_from_the_check_as_the_save_lands_and_no_save_else_is_drawn() {
    // Whether a frame is asked for as the last edit's save lands. The save is begun here and heard here alone, with the clock
    // standing: a tick hears it too, and as the seconds go by the window asks for frames of its own.
    let lands = |checks: bool| {
        let mut window = profiled(false);
        change(&mut window, |p| p.slides[2].notes = "Mention the lighthouse".into());
        if checks {
            window.click(CHECK);
            says(&window, "Saving here\u{2026}");
        }
        window.hands.app.with(|present: &mut Presentations, _| present.flush());
        let end = Instant::now() + Duration::from_mins(1);
        let mut drawn = false;
        while present(&window).saving() {
            assert!(Instant::now() < end, "never saved");
            drawn = holder::follow(&mut window.hands.app);
            std::thread::sleep(Duration::from_millis(3));
        }
        window.settled();
        assert!(!window.says("Saving here\u{2026}"));
        drawn
    };
    assert_eq!((lands(true), lands(false)), (true, false));
}

#[test]
fn a_slide_gone_to_from_the_outline_has_nothing_of_the_last_one_chosen() {
    let mut window = profiled(false);
    window.hands.app.with(|present: &mut Presentations, _| {
        let of = present.slide().expect("a slide").elements.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        assert!(!of.is_empty());
        present.writing = of.first().cloned();
        present.selection = of;
        present.picked = present.open().expect("open").slides.iter().map(|s| s.id.clone()).collect();
        present.camera_picked = true;
    });
    window.settled();
    checked(&mut window);
    press(&mut window, "Outline");
    press(&mut window, "02");
    let present = present(&window);
    assert_eq!(present.slide_index(), 1);
    assert!(present.selection.is_empty() && present.picked.is_empty());
    assert!(present.writing.is_none() && !present.camera_picked);
}

#[test]
fn a_chapter_of_the_guide_is_put_in_and_marked_read() {
    let mut window = profiled(true);
    change(&mut window, |p| {
        let stamps = Map(vec![("c1".to_string(), "an older one".to_string())]);
        let source = ProfileSource { chapters: vec!["c1".into()], chapter_stamps: stamps, ..ProfileSource::new() };
        p.slides[0].source = Some(source);
    });
    window.hands.app.with(|present: &mut Presentations, _| {
        let first = present.open().map(|p| p.slides[0].id.clone());
        present.turn_to(first.as_deref());
    });
    checked(&mut window);
    says(&window, "guide chapters cited");
    press(&mut window, "Guide");
    says(&window, "The source has changed since this slide was written.");
    says(&window, "Slow water.");
    seen(&window, "guide");
    press(&mut window, "Mark this slide reviewed");
    until(&mut window, "read again", |window| window.says("Player\u{2019}s guide"));
    assert!(!window.mentions("The source has changed"), "{:?}", window.said());
    let before = opened(&window);
    press(&mut window, "Insert after slide 1");
    let after = opened(&window);
    assert_eq!(after.slides.len(), before.slides.len() + 1);
    assert_eq!(present(&window).slide_index(), 1);
    let source = after.slides[1].source.as_ref().expect("its source");
    assert_eq!(source.chapters, ["c1"]);
    assert!(!window.hands.app.dialog_open());
}

fn written(window: &mut Window, placeholder: &str, words: &str) {
    let name = reads(window, "present:asked:", placeholder);
    window.click(&name);
    window.hands.dispatch(Input::Query(words));
    window.settled();
}

#[test]
fn a_cards_count_is_explained_and_the_next_one_asked_of() {
    let mut window = profiled(false);
    change(&mut window, |p| {
        for slide in &mut p.slides {
            slide.notes.clear();
        }
    });
    checked(&mut window);
    press(&mut window, "Card choices");
    says(&window, "Explain the count in each pile.");
    seen(&window, "choices");
    press(&mut window, "Add reason");
    says(&window, "Why do I want it in my opener? What happens if I draw two?");
    let empty = |window: &Window| {
        let p = opened(window);
        neue_core::present::profile_reasons::choices(&p).iter().filter(|choice| choice.unanswered()).count()
    };
    let before = empty(&window);
    seen(&window, "reason");
    written(&mut window, "The trade, a specific hand or a question to revisit", "Because it is made up");
    foot(&mut window, "Save and next");
    assert_eq!(empty(&window), before - 1);
    says(&window, "When do I want the second copy? What would I cut for a third?");
    let notes =
        |slide: &Slide| (slide.notes.clone(), slide.elements.iter().map(Element::plain_text).collect::<Vec<_>>());
    let said: Vec<_> = opened(&window).slides.iter().map(notes).collect();
    assert!(said.iter().any(|(notes, _)| notes == "Because it is made up"), "{said:#?}");
    // One changed meanwhile is not written over.
    written(&mut window, "The trade, a specific hand or a question to revisit", "Too late");
    change(&mut window, |p| {
        for slide in &mut p.slides {
            slide.notes.push('!');
        }
    });
    says(&window, "This slide changed during the edit.");
    let save = reads(&window, "present:foot:", "Save and next");
    assert_eq!(window.why_not(&save).as_deref(), Some("Review the newer slide first"));
    foot(&mut window, "Cancel");
    assert!(opened(&window).slides.iter().all(|slide| !slide.notes.contains("Too late")));
    // The slides that changed are checked again, on a thread that lays out words: a program that ends over it crashes (B1411).
    press(&mut window, "Review");
    until(&mut window, "checked", |window| !window.says("Checking slides"));
    foot(&mut window, "Done");
    assert!(!window.hands.app.dialog_open());
}

/// What a job made of a talk is not laid over what was done to it meanwhile.
#[test]
fn a_talk_edited_while_a_job_works_keeps_its_edit() {
    let called = |window: &Window| opened(window).name.clone();
    for edits in [false, true] {
        let mut window = profiled(true);
        let from = opened(&window);
        let next = Presentation { name: "The job's".into(), ..(*from).clone() };
        let (go, wait) = std::sync::mpsc::channel::<()>();
        window.hands.app.with(|present: &mut Presentations, _| {
            present.job("A made-up job", move || {
                let _ = wait.recv();
                Ok(Made::Changed(from, Box::new(next), "Job", None))
            });
            if edits {
                let mine = Presentation { name: "Mine".into(), ..(**present.open().expect("open")).clone() };
                present.commit(mine, "Title", None);
            }
        });
        go.send(()).expect("it waits");
        waited(&mut window);
        assert_eq!(called(&window), if edits { "Mine" } else { "The job's" });
        assert_eq!(window.mentions("The presentation changed meanwhile, so nothing was done to it. Try again."), edits);
    }
}

#[test]
fn a_chapter_is_opened_in_the_guide_itself_where_it_stands() {
    let mut window = profiled(true);
    // Long enough that the second chapter is not in sight of the first.
    let blocks: Vec<String> =
        (0..60).map(|i| format!(r#"{{"type":"text","id":"b{i}","text":"Slow water {i}."}}"#)).collect();
    let chapter = |id: &str, title: &str, blocks: &str| {
        format!(
            r#"{{"id":"{id}","title":"{title}","sections":[{{"id":"s-{id}","title":"On {title}","blocks":[{blocks}]}}]}}"#
        )
    };
    let far = r#"{"type":"text","id":"far","text":"A far shore."}"#;
    let text = [chapter("c1", "Ebb", &blocks.join(",")), chapter("c2", "Flood", far)].join(",");
    let root = window.hands.app.folder.clone().expect("a folder");
    let book = format!(r#"{{"title":"The tide","chapters":[{text}]}}"#);
    root.write(&format!("ai/{}", guide_book::path(DECK)), book.as_bytes()).expect("a guide");
    change(&mut window, |p| {
        p.slides[0].source = Some(ProfileSource { chapters: vec!["c2".into()], ..ProfileSource::new() });
    });
    window.hands.app.with(|present: &mut Presentations, _| {
        let first = present.open().map(|p| p.slides[0].id.clone());
        present.turn_to(first.as_deref());
    });
    checked(&mut window);
    press(&mut window, "Guide");
    press(&mut window, "Open chapter");
    window.settled();
    says(&window, "The tide");
    says(&window, "02/02");
    window.key("escape");
    window.settled();
    assert!(!window.hands.app.dialog_open(), "nothing is left over the slides");
}
