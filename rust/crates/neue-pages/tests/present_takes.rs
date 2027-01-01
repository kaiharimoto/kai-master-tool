//! A take recorded over a show, by a made-up camera and a made-up microphone on a clock of the test's: what is written down, what
//! is kept, and that nothing is held a moment longer than it is wanted.
#![cfg(unix)]

use neue_pages_common as common;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::takes::{MadeUp, Table, present, table};
use common::window::Window;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::present::record::take::{Take, TakeEvent};
use neue_pages::backups;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::present::actions;
use neue_pages::present::files::Files;
use neue_pages::present::holder::Presentations;
use neue_pages::present::takes::{self, Phase, Takes};
use neue_pages::shell::PageId;
use neue_pages::sound::Sound;
use neue_sound::mic::{Owner, Turn};
use neue_sound::{Ask as Listen, Heard, Voice};
use neue_takes::capture::Capture;
use neue_takes::frames::Reader;
use neue_takes::{sound, store::Store};

fn kinds(take: &Take) -> Vec<(&str, i64)> {
    take.events.iter().map(|event| (event.kind.as_str(), event.at)).collect()
}

#[test]
fn a_take_is_the_show_as_it_was_given() {
    let mut t = table(true);
    t.window.key("f5");
    t.until("the camera in its zone", |t| t.takes().newest().is_some());
    t.record();
    assert!(t.says("Recording") && t.says("Pause") && t.says("Mark"), "{:?}", t.window.said());
    t.pass(2_000);
    t.window.key("right");
    t.pass(1_000);
    t.window.key("m");
    assert!(t.says("Chapter marked at 0:03"), "{:?}", t.window.said());
    // Paused, its clock stands still, though the presenter goes on.
    t.window.key("r");
    assert!(t.says("Paused") && t.says("Carry on") && t.says("0:03"));
    t.pass(5_000);
    t.window.key("right");
    t.pass(5_000);
    assert!(t.says("0:03"));
    t.window.key("r");
    t.pass(1_500);
    t.window.hands.dispatch(Input::Key("r", false, true, false));
    let takes = t.kept();
    assert_eq!(takes.len(), 1);
    let take = &takes[0];
    assert_eq!((take.name.as_str(), take.duration_ms, take.finished), ("Take 1", 4_500, true));
    let (go, mark) = (TakeEvent::GO, TakeEvent::MARK);
    assert_eq!(kinds(take), [(go, 0), (go, 2_000), (mark, 3_000), (go, 3_000)]);
    assert_eq!(take.events.iter().map(|event| event.slide).collect::<Vec<_>>(), [0, 1, 0, 2]);
    assert_eq!(take.events[2].text, "Slide two (0:03)");
    assert!(t.says("Take 1 kept: 0:04. Render it from Takes"), "{:?}", t.window.said());
    // Its camera has pictures at the take's own moments and none past its end, and its sound is a WAV.
    let mut frames = Reader::open(&t.place(take, take.camera.as_deref().expect("a camera"))).expect("whole");
    let moments: Vec<i64> = frames.entries().iter().map(|entry| entry.at).collect();
    assert!(
        moments.len() > 10 && moments.is_sorted() && moments.iter().all(|at| (0..=4_500).contains(at)),
        "{moments:?}"
    );
    assert!(frames.read(0).expect("one").starts_with(&[0xFF, 0xD8]));
    let sound = sound::Reader::open(&t.place(take, take.audio.as_deref().expect("sound"))).expect("read");
    assert_eq!(sound.expect("a WAV").rate(), 8_000);
    // The show goes on, with the camera in it; and when it ends, the camera is let go of.
    assert!(present(&t.window).playing.is_some());
    assert_eq!(t.devices.cameras.load(Ordering::SeqCst), 1);
    t.window.key("escape");
    t.until("the camera let go of", |t| t.devices.cameras.load(Ordering::SeqCst) == 0);
    t.until("the takes made are shown", |t| t.says("Takes of ") && t.says("Take 1"));
}

/// Paused is paused: nothing heard then is written down, though the microphone stays open. Counted by what it hears, and not by a clock.
#[test]
fn nothing_is_written_down_while_a_take_is_paused() {
    fn long(at: &std::path::Path) -> u64 {
        let inside = std::fs::read_dir(at).expect("a folder").flatten();
        let each = inside.map(|entry| match entry.path() {
            path if path.is_dir() => long(&path),
            path if path.ends_with(Take::AUDIO) => std::fs::metadata(path).expect("there").len(),
            _ => 0,
        });
        each.sum()
    }
    /// Until it has heard `more`, however long that takes a slow machine: given up on only where it stands still.
    fn hears(t: &Table, more: usize) {
        let heard = || t.devices.listened.load(Ordering::SeqCst);
        let (end, mut was, mut since) = (heard() + more, heard(), Instant::now());
        while heard() < end {
            if heard() != was {
                (was, since) = (heard(), Instant::now());
            }
            assert!(since.elapsed() < Duration::from_mins(1), "it stands still at {was}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    let mut t = table(false);
    let there = t.window.hands.app.folder.as_ref().expect("a folder").file_path("present").expect("its place");
    t.window.key("f5");
    t.record();
    t.pass(1_000);
    t.until("what it hears written", |_| long(&there) > 0);
    t.window.key("r");
    assert!(t.says("Paused"));
    // What was under way as it was pressed.
    hears(&t, 5);
    let then = long(&there);
    hears(&t, 600);
    assert_eq!(long(&there), then);
}

#[test]
fn a_take_put_off_leaves_nothing() {
    let mut t = table(true);
    t.window.key("f5");
    t.window.key("r");
    t.until("counting in", |t| t.says("Recording in 3") && t.says("Recording Take 1 begins"));
    t.pass(1_000);
    assert!(t.says("Recording in 2"), "{:?}", t.window.said());
    let not_now = t.window.at("present:take:off");
    t.window.click_at(not_now, Button::Primary);
    assert!(t.kept().is_empty() && !t.says("Too short"));
    let of = present(&t.window).open().expect("open").id.clone();
    let folder = t.window.hands.app.folder.clone().expect("a folder");
    t.until("its folder gone", |_| folder.list(&format!("present/{of}/takes")).unwrap_or_default().is_empty());
    assert_eq!(present(&t.window).playing.as_ref().expect("the show").cursor.slide, 0, "no click on the slide");
}

#[test]
fn one_of_less_than_a_second_is_a_slip() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(900);
    t.window.hands.dispatch(Input::Key("r", false, true, false));
    assert!(t.kept().is_empty());
    t.until("said", |t| t.says("Too short to keep: a take is at least a second"));
    // No camera was asked for by a talk that has none on.
    assert!(t.devices.asked.lock().expect("free").is_empty());
}

#[test]
fn the_shows_end_keeps_the_take_and_shows_it() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(2_500);
    t.window.key("escape");
    let takes = t.kept();
    assert_eq!((takes.len(), takes[0].duration_ms, takes[0].camera.as_deref()), (1, 2_500, None));
    t.until("shown", |t| t.says("Takes of ") && t.says("Take 1"));
}

/// B1305: the lid shut for an hour in a take: on Windows its clock ran on, and what was shown after it stood an hour past its sound.
#[test]
fn the_hour_a_computer_slept_is_no_part_of_a_take() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(2_000);
    t.now.fetch_add(3_600_000, Ordering::SeqCst);
    t.pass(1_000);
    t.window.key("escape");
    let long = t.kept()[0].duration_ms;
    assert!((2_000..=3_000).contains(&long), "{long}");
}

/// B1337: a backup put back while the talk is open, shown and recorded: the show and its take are as they were begun, and the
/// talk behind them is the one that came back, its picture with it.
#[test]
fn a_restore_in_the_middle_of_a_take_leaves_the_take_and_puts_the_talk_back() {
    let mut t = table(true);
    let root = t.window.hands.app.folder.clone().expect("a folder");
    backups::at_once(&mut t.window.hands.app, || 1_760_000_000_000);
    let mut square = skia_safe::surfaces::raster_n32_premul((16, 16)).expect("a surface");
    square.canvas().clear(skia_safe::Color::from_rgb(20, 90, 160));
    let png = square.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, 100).expect("a png");
    t.window.hands.app.with(|present: &mut Presentations, _| {
        assert!(actions::insert_picture(present, png.as_bytes().to_vec(), "png").is_none());
        present.flush_now();
    });
    t.until("the picture kept", |_| !root.list("present/media").unwrap_or_default().is_empty());
    let picture = format!("present/media/{}", root.list("present/media").expect("listed")[0]);
    let (was, id) = {
        let open = present(&t.window).open().expect("open");
        (open.clone(), open.id.clone())
    };
    backups::back_up(&mut t.window.hands.app);
    t.window.settled();
    let made = root.list("backups").expect("listed").into_iter().find(|f| f.ends_with(".nmtbackup")).expect("a backup");
    let backup = root.read(&format!("backups/{made}")).expect("read");
    // Then it is changed, a slide fewer, and its picture is gone from the disk.
    t.window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Fewer", None, |mut p, _| {
            p.name = "Changed since".into();
            p.slides.truncate(2);
            p
        });
        present.flush_now();
    });
    root.remove_file(&picture).expect("gone");
    t.window.settled();
    t.window.key("f5");
    t.record();
    t.pass(1_000);
    t.window.key("right");
    t.pass(1_000);
    backups::restore(&mut t.window.hands.app, made, backup);
    t.window.settled();
    assert!(t.says("Restored "), "{:?}", t.window.said());
    let on_disk = || Files::new(Some(root.clone())).read_all().library.into_iter().find(|p| p.id == id).expect("there");
    assert_eq!(on_disk(), was);
    assert!(Files::new(Some(root.clone())).intact(picture.rsplit('/').next().expect("a name")), "its picture is back");
    assert_eq!(present(&t.window).open(), Some(&was));
    // The take goes on over the show it was begun on.
    assert_eq!(t.takes().recording.as_ref().expect("a take").phase, Phase::Recording);
    assert_eq!(present(&t.window).playing.as_ref().expect("the show").cursor.slide, 1);
    t.pass(1_000);
    t.window.hands.dispatch(Input::Key("r", false, true, false));
    let takes = t.kept();
    assert_eq!((takes.len(), takes[0].duration_ms, takes[0].finished), (1, 3_000, true));
    assert_eq!(kinds(&takes[0]), [(TakeEvent::GO, 0), (TakeEvent::GO, 1_000)]);
    let store = Store::new(root.clone());
    let frozen = store.frozen(&takes[0]).expect("frozen");
    assert_eq!((frozen.name.as_str(), frozen.slides.len()), ("Changed since", 2), "what was shown");
    t.window.key("escape");
    t.window.settled();
    t.window.hands.app.with(|present: &mut Presentations, _| present.flush_now());
    assert_eq!(on_disk(), was, "the show's end writes nothing over it");
    // What it was before the restore is a step of Undo.
    t.window.hands.app.with(|present: &mut Presentations, _| {
        assert!(present.undo());
        assert_eq!(present.open().expect("open").name, "Changed since");
        present.flush_now();
    });
    assert_eq!(on_disk().name, "Changed since");
    assert_eq!(store.of(&id).len(), 1, "and the take is still its own");
}

#[test]
fn a_camera_that_does_not_open_is_said_and_the_take_goes_on() {
    let mut t = table(true);
    *t.devices.refuses.lock().expect("free") = Some("Made-up eye would not open: busy".into());
    t.window.key("f5");
    t.record();
    assert!(t.says("Recording without the camera: Made-up eye would not open: busy"), "{:?}", t.window.said());
    t.pass(1_500);
    t.window.key("escape");
    let takes = t.kept();
    assert_eq!((takes[0].camera.as_deref(), takes[0].audio.as_deref()), (None, Some(Take::AUDIO)));
}

#[test]
fn what_is_recorded_is_written_down_every_five_seconds_and_kept_when_the_app_ends() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(5_600);
    let of = present(&t.window).open().expect("open").id.clone();
    let store = Store::new(t.window.hands.app.folder.clone().expect("a folder"));
    t.until("written down", |_| store.of(&of).first().is_some_and(|take| take.duration_ms >= 5_000));
    assert!(!store.of(&of)[0].finished);
    t.pass(1_000);
    neue_pages::present::holder::closing(&mut t.window.hands.app);
    let take = &store.of(&of)[0];
    assert_eq!((take.finished, take.duration_ms), (true, 6_600));
    assert_eq!(t.devices.microphones.load(Ordering::SeqCst), 0);
}

#[test]
fn a_right_click_on_the_light_marks_a_chapter_and_a_click_pauses() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(1_000);
    t.window.right_click("present:take:light");
    assert!(t.says("Chapter marked at 0:01"), "{:?}", t.window.said());
    t.window.click("present:take:light");
    assert!(t.says("Paused"));
    assert_eq!(present(&t.window).playing.as_ref().expect("the show").cursor.slide, 0, "no click on the slide");
}

#[test]
fn record_in_the_editor_presents_from_this_slide() {
    let mut t = table(false);
    t.window.hands.app.with(|present: &mut Presentations, _| present.turn_to(Some("two")));
    t.window.settled();
    t.window.click("present:bar:ways");
    t.window.click("menu:ways:record");
    assert_eq!(present(&t.window).playing.as_ref().expect("a show").cursor.slide, 1);
    assert!(t.takes().recording.is_some());
}

#[test]
fn a_presentation_deleted_takes_its_takes_with_it() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(1_500);
    t.window.key("escape");
    let of = t.kept()[0].presentation_id.clone();
    t.until("shown", |t| t.says("Takes of "));
    t.window.key("escape");
    t.window.click("present:bar:back");
    t.window.click(&format!("present:more:{of}"));
    t.window.click("menu:presentation:delete");
    t.window.click("present:ask:does");
    let folder = t.window.hands.app.folder.clone().expect("a folder");
    t.until("gone", |_| folder.list(&format!("present/{of}/takes")).is_err());
}

#[test]
fn the_live_camera_stands_in_its_zone_and_not_when_it_is_not_wanted() {
    let red = |t: &Table| {
        let of = present(&t.window).open().expect("open").clone();
        let zone = neue_core::present::stage::slide_camera::zone(&of, &of.slides[0]).expect("a zone");
        let (x, y) = ((zone.x + zone.w / 2.0) as usize, (zone.y + zone.h / 2.0) as usize);
        let i = (y * 1_920 + x) * 4;
        let pixels = t.window.picture();
        pixels[i].abs_diff(200) < 12 && pixels[i + 1].abs_diff(40) < 12
    };
    let mut t = table(true);
    t.window.key("f5");
    t.until("a picture", |t| t.takes().newest().is_some());
    t.window.settled();
    assert!(red(&t));
    let mut t = table(true);
    t.window.hands.app.update_settings(|settings| settings.record.live_camera = false);
    t.window.key("f5");
    t.pass(300);
    assert!(!red(&t) && t.devices.asked.lock().expect("free").is_empty());
}

#[test]
fn a_take_is_named_copied_from_shown_in_its_folder_and_deleted_from_its_dialog() {
    let mut t = table(true);
    let take = t.taken(35_000, &[12_000, 23_000]);
    assert!(t.says("0:35") && t.says("camera \u{b7} sound \u{b7} 3 clicks \u{b7} "), "{:?}", t.window.said());
    assert!(t.says("not rendered yet") && !t.says("The app closed while") && !t.window.says("Play"));
    // Its name: Enter and Done both take it, and one of spaces changes nothing.
    for (keys, name) in [(true, "The opening"), (false, "The opening, again")] {
        t.press("Rename");
        t.press("Take 1");
        t.window.hands.dispatch(Input::Query(name));
        if keys {
            t.window.key("enter");
        } else {
            t.press("Done");
        }
        t.until("written", |t| !t.takes().busy());
        assert_eq!(t.store().of(&take.presentation_id)[0].name, name);
        assert!(t.window.says(name) && !t.window.says("Done"));
        t.window.hands.app.with(|takes: &mut Takes, app| takes.rename(app, &take.id, "Take 1"));
        t.until("as it was", |t| !t.takes().busy() && t.window.says("Take 1"));
    }
    t.press("Rename");
    t.press("Take 1");
    t.window.hands.dispatch(Input::Query("  "));
    t.window.key("enter");
    t.until("written", |t| !t.takes().busy());
    assert_eq!(t.store().of(&take.presentation_id)[0].name, "Take 1");
    t.window.asked();
    t.press("Copy chapters");
    t.until("copied", |t| !t.window.hands.app.asked.is_empty());
    let [Ask::Copy { text, said }] = &t.window.asked()[..] else { panic!("no words") };
    assert_eq!(text, "0:00 Opening\n0:12 Slide two\n0:23 Slide three");
    assert_eq!(said, "Chapters copied: paste them into the video's description");
    t.press("Show in folder");
    let folder = t.place(&take, Take::FILE).parent().expect("a folder").to_path_buf();
    assert_eq!(t.window.asked(), [Ask::Show(folder.clone())]);
    // Its delete asks first, over the takes, which stay.
    t.press("Delete");
    assert!(t.says("Delete Take 1?") && t.says("go from this computer. The presentation stays."));
    t.press("Keep it");
    assert!(folder.exists() && t.window.says("Take 1"));
    t.press("Delete");
    t.press("Delete the take");
    t.until("gone", |_| !folder.exists());
    assert!(t.says("No takes yet.") && t.says("Takes of "));
}

#[test]
fn a_take_with_few_chapters_says_why_there_are_none() {
    let mut t = table(false);
    t.taken(3_000, &[]);
    t.press("Copy chapters");
    t.until("said", |t| t.says("No chapters: YouTube needs at least three"));
    assert!(t.window.asked().is_empty());
}

#[test]
fn a_video_is_played_and_kept_by_its_takes_name_and_no_other_file_is() {
    let mut t = table(false);
    let take = t.taken(2_000, &[]);
    let of = take.presentation_id.clone();
    let with = |t: &mut Table, file: &str| {
        let path = t.place(&take, "video.mp4").with_file_name(file);
        std::fs::write(&path, vec![0; 2_000_000]).expect("written");
        let codec = Some("h264_mf".to_string());
        let next = Take { name: "A/B".into(), rendered: Some(file.into()), rendered_codec: codec, ..take.clone() };
        t.store().write(&next).expect("written");
        t.window.hands.app.with(|takes: &mut Takes, app| takes.load(app, &of));
        t.until("read", |t| !t.takes().busy());
        path
    };
    let path = with(&mut t, "A B.mp4");
    assert!(t.says("2 MB \u{b7} video: H.264 MP4") && t.window.says("Render again"), "{:?}", t.window.said());
    t.press("Play");
    t.press("Save a copy\u{2026}");
    assert_eq!(t.window.asked(), [Ask::Show(path.clone()), Ask::KeepFile { name: "A B.mp4".into(), from: path }]);
    with(&mut t, "A B.exe");
    assert!(t.says("not rendered yet") && !t.window.says("Play") && t.window.says("Render"));
}

#[test]
fn a_take_the_app_ended_on_is_offered_once() {
    let mut t = table(false);
    let take = t.taken(8_000, &[4_000]);
    t.window.key("escape");
    let cut = Take { finished: false, ..take.clone() };
    // The store that wrote it finished passes an earlier word over: this is another start of the app.
    t.store().write(&cut).expect("written");
    t.window.click("present:bar:back");
    t.window.go(PageId::Decks);
    let capture = || Arc::new(MadeUp::default()) as Arc<dyn Capture>;
    takes::recorded_with(&mut t.window.hands.app, capture());
    let words = "The app closed while Take 1 of ";
    t.until("offered", |t| t.says(words) && t.says("What it wrote down is kept"));
    t.press("Takes");
    t.until("shown", |t| t.says("Takes of ") && t.says("The app closed while this take was recording"));
    assert_eq!(t.window.hands.shell.page(), PageId::Present);
    assert_eq!(present(&t.window).open().expect("open").id, take.presentation_id);
    t.window.key("escape");
    t.pass(20_000);
    takes::recorded_with(&mut t.window.hands.app, capture());
    t.until("looked", |t| !t.takes().busy());
    assert!(!t.says(words));
}

/// An update put over the app on a phone: its yes ends the process with no word, as the prompt opens, a moment later, or with the take still
/// going where the app was not told. The take is there when the app opens again, kept as it stood or offered as one that was cut off; of its
/// slides at most the last five seconds are gone, which is how often it is written down.
#[test]
fn a_take_is_there_when_the_app_was_ended_over_it() {
    let (mut whole, mut cut) = (0, 0);
    for after in [None, Some(0), Some(1), Some(3), Some(10), Some(2_000)] {
        let mut t = table(true);
        let of = present(&t.window).open().expect("open").id.clone();
        t.window.key("f5");
        t.record();
        t.pass(3_000);
        t.window.key("right");
        t.pass(5_500);
        if let Some(ms) = after {
            // What handing it to Android's installer does first; its prompt stands until the person's yes.
            neue_pages::present::holder::out_of_sight(&mut t.window.hands.app);
            std::thread::sleep(Duration::from_millis(ms % 1_000));
            t.pass(i64::try_from(ms / 1_000 * 1_000).expect("short"));
        }
        let mut next = t.window.cut_off_now();
        takes::recorded_with(&mut next.hands.app, Arc::new(MadeUp::default()) as Arc<dyn Capture>);
        let end = Instant::now() + Duration::from_mins(1);
        while next.hands.app.held::<Takes>().is_none_or(Takes::busy) {
            assert!(Instant::now() < end, "{after:?}: never read");
            next.settled();
            std::thread::sleep(Duration::from_millis(3));
        }
        next.settled();
        let kept = Store::new(next.hands.app.folder.clone().expect("a folder")).of(&of);
        assert_eq!(kept.len(), 1, "{after:?}: the take");
        let take = &kept[0];
        let goes: Vec<i64> = take.events.iter().filter(|e| e.kind == TakeEvent::GO).map(|e| e.at).collect();
        assert_eq!(goes, [0, 3_000], "{after:?}: where its slides changed");
        assert!((3_500..=9_200).contains(&take.duration_ms), "{after:?}: {} ms of it", take.duration_ms);
        let offered = next.mentions("The app closed while Take 1 of ");
        assert_eq!(offered, !take.finished, "{after:?}: what was cut off is offered: {:?}", next.said());
        whole += usize::from(take.finished);
        cut += usize::from(!take.finished);
        let root = next.hands.app.folder.clone().expect("a folder");
        let place = |file: &str| root.file_path(&format!("present/{of}/takes/{}/{file}", take.id)).expect("a place");
        let mut frames = Reader::open(&place(take.camera.as_deref().expect("a camera"))).expect("its pictures");
        let (many, first) = (frames.entries().len(), frames.read(0).map(|f| f.len()));
        // Written 64 KB at a time: less than one picture of a real camera's, and more than all of these.
        assert!(!take.finished || many > 10 && first.is_ok(), "{after:?}: {many} pictures, {first:?}");
        let heard = sound::Reader::open(&place(take.audio.as_deref().expect("sound"))).expect("read");
        assert_eq!(heard.expect("a WAV").rate(), 8_000, "{after:?}");
    }
    assert!(whole > 0 && cut > 0, "{whole} were whole and {cut} cut off");
}

#[test]
fn the_camera_and_the_microphone_are_seen_heard_and_let_go_of() {
    let mut t = table(true);
    assert_eq!(t.held(), (0, 0));
    t.window.click("present:bar:ways");
    t.window.click("menu:ways:devices");
    t.until("both open", |t| t.held() == (1, 1) && t.takes().newest().is_some() && t.says("Speak: the figure follows"));
    let devices = Arc::clone(&t.devices);
    let asked = move || (devices.asked.lock().expect("free").clone(), devices.heard.lock().expect("free").clone());
    assert_eq!(asked(), (vec![None], vec![None]), "the system's own, asked for once");
    // The picture, mirrored or not, in its room, and a level that is one.
    assert!(t.window.says("Made-up eye\u{2026}") && t.window.says("Made-up ear\u{2026}"), "{:?}", t.window.said());
    t.until("a level", |t| t.window.said().iter().any(|said| said.ends_with(" %") && said != "0 %"));
    let red = t.window.picture().as_chunks::<4>().0.iter().filter(|p| p[0].abs_diff(200) < 12 && p[1] < 60).count();
    assert!(red.abs_diff(560 * 315) < 3_000, "{red}");
    // Another of each: the last is let go of first.
    t.press("Made-up eye\u{2026}");
    t.window.click("menu:prop:1");
    t.press("Made-up ear\u{2026}");
    t.window.click("menu:prop:1");
    t.until("the others", |t| t.held() == (1, 1) && asked().0.len() == 2 && t.says("Speak:") && !t.takes().opens());
    assert_eq!(asked(), (vec![None, Some("Second eye".into())], vec![None, Some("Second ear".into())]));
    // The figures below, and what is kept of all of it.
    for words in ["5 seconds", "60"] {
        t.press(words);
    }
    let toggles: Vec<String> = t
        .window
        .hands
        .page
        .presses()
        .iter()
        .map(|(press, _)| press.name.clone())
        .filter(|n| n.starts_with("present:asked:1:"))
        .collect();
    t.window.click(toggles.last().expect("the last one"));
    t.window.click("present:foot:1:0");
    let record = t.window.hands.app.settings().record.clone();
    assert_eq!((record.camera.as_deref(), record.microphone.as_deref()), (Some("Second eye"), Some("Second ear")));
    assert_eq!((record.countdown, record.fps, record.live_camera, record.chosen), (5, 60, false, true));
    t.until("let go of", |t| t.held() == (0, 0));
}

#[test]
fn the_devices_are_let_go_of_however_their_dialog_goes() {
    let mut t = table(true);
    let opened = |t: &mut Table| {
        t.window.click("present:bar:ways");
        t.window.click("menu:ways:devices");
        t.until("both open", |t| t.held() == (1, 1) && t.says("Speak:"));
    };
    opened(&mut t);
    t.window.key("escape");
    t.until("closed", |t| t.held() == (0, 0));
    opened(&mut t);
    t.window.go(PageId::Decks);
    t.until("closed", |t| t.held() == (0, 0));
    t.window.go(PageId::Present);
    opened(&mut t);
    // Muted, the microphone is let go of while the camera stays.
    t.window.hands.app.update_settings(|settings| settings.record.muted = true);
    t.until("muted", |t| t.held() == (1, 0) && t.says("No sound: a take records the slides and your camera."));
    neue_pages::present::holder::closing(&mut t.window.hands.app);
    t.until("the app ends", |t| t.held() == (0, 0));
}

#[test]
fn a_camera_that_is_refused_is_said_and_not_asked_for_again_and_again() {
    let mut t = table(true);
    *t.devices.refuses.lock().expect("free") = Some("Made-up eye would not open: busy".into());
    t.window.click("present:bar:ways");
    t.window.click("menu:ways:devices");
    t.until("said", |t| t.says("Made-up eye would not open: busy") && t.says("Speak:"));
    t.pass(1_000);
    assert_eq!(t.devices.asked.lock().expect("free").len(), 1);
}

#[test]
fn a_phone_put_away_keeps_its_take_and_says_so_when_it_is_seen_again() {
    let mut t = table(true);
    t.window.key("f5");
    t.record();
    t.until("both open", |t| t.held() == (1, 1));
    t.pass(2_500);
    let app = &mut t.window.hands.app;
    neue_pages::present::holder::out_of_sight(app);
    t.pass(400);
    assert_eq!(t.held(), (1, 1), "a moment is waited, for an app that is back at once");
    t.pass(200);
    assert_eq!(t.held(), (0, 0), "nothing is held where it may not be used");
    t.pass(1_000);
    assert_eq!(t.held(), (0, 0));
    assert!(t.says("The app went out of sight, so Take 1 was stopped and kept: 0:03"), "{:?}", t.window.said());
    neue_pages::present::takes::in_sight(&mut t.window.hands.app);
    // The show is where it was, with the camera in it.
    t.until("the camera again", |t| t.held() == (1, 0));
    let takes = t.kept();
    assert_eq!((takes.len(), takes[0].duration_ms, takes[0].finished), (1, 3_000, true));
    t.window.key("escape");
    t.until("shown, and why it ended", |t| t.says("It ended as the app went out of sight."));
    t.until("the camera let go of", |t| t.held() == (0, 0));
    // Nobody shows it now, so a phone seen again opens nothing.
    neue_pages::present::holder::out_of_sight(&mut t.window.hands.app);
    neue_pages::present::takes::in_sight(&mut t.window.hands.app);
    t.pass(500);
    assert_eq!(t.held(), (0, 0));
}

/// B993: a call answered while a take records. Android gives the app silence for as long, and the take went on without a word.
#[test]
fn a_take_says_where_another_app_had_the_microphone() {
    const TAKEN: &str = "The microphone is off, or another app has it: this part of the take has no sound.";
    const LIGHT: &str = "Recording without sound \u{b7} the microphone is off or taken";
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(1_000);
    let taken = |t: &mut Table, now: bool| {
        t.devices.taken.store(now, Ordering::SeqCst);
        t.until("heard of", |t| t.takes().recording.as_ref().is_some_and(|own| own.silenced() == now));
    };
    taken(&mut t, true);
    assert!(t.says(TAKEN) && t.says(LIGHT), "{:?}", t.window.said());
    // It stands for as long as it lasts, past the time of any other note, and the take goes on.
    t.pass(20_000);
    assert!(t.says(TAKEN) && t.says("0:21"), "{:?}", t.window.said());
    taken(&mut t, false);
    assert!(!t.says(TAKEN) && !t.says(LIGHT) && t.says("Recording"), "{:?}", t.window.said());
    t.pass(2_000);
    taken(&mut t, true);
    t.pass(1_000);
    t.window.key("escape");
    let take = t.kept().remove(0);
    let events = take.events.iter().filter(|e| e.kind != TakeEvent::GO).map(|e| (e.kind.as_str(), e.at / 1_000));
    let (off, on) = (TakeEvent::MIC_OFF, TakeEvent::MIC_ON);
    assert_eq!(events.collect::<Vec<_>>(), [(off, 1), (on, 21), (off, 23)]);
    assert_eq!((take.finished, take.audio.as_deref()), (true, Some(Take::AUDIO)));
    // The list says so, and the note went with the take.
    let said =
        "The microphone was off, or another app had it, so there is no sound from 0:01 to 0:21 and from 0:23 to 0:24.";
    t.until("shown", |t| t.says(said));
    assert!(!t.says(TAKEN), "{:?}", t.window.said());
}

#[test]
fn a_take_is_muted_and_heard_again_by_the_bar_and_by_its_key() {
    let mut t = table(false);
    t.window.key("f5");
    t.window.hands.dispatch(Input::Key("m", false, true, false));
    assert!(t.takes().recording.is_none(), "there is no take to mute");
    t.record();
    t.pass(1_000);
    let muted = |t: &Table| t.takes().recording.as_ref().expect("a take").muted();
    assert_eq!(muted(&t), Some(false));
    t.press("Mute");
    assert!(muted(&t) == Some(true) && t.says("Recording, muted"), "{:?}", t.window.said());
    t.pass(2_000);
    t.window.hands.dispatch(Input::Key("m", false, true, false));
    assert!(muted(&t) == Some(false) && !t.says("Recording, muted") && t.says("Mute"), "{:?}", t.window.said());
    t.pass(1_000);
    // Muted while it is paused, it is so as it carries on, and another app that takes the microphone changes nothing.
    t.press("Pause");
    t.press("Mute");
    t.pass(5_000);
    t.press("Carry on");
    t.pass(1_000);
    t.devices.taken.store(true, Ordering::SeqCst);
    t.pass(1_000);
    t.press("Unmute");
    t.pass(1_000);
    t.devices.taken.store(false, Ordering::SeqCst);
    t.until("heard", |t| t.takes().recording.as_ref().is_some_and(|own| !own.silenced()));
    t.pass(1_000);
    t.window.key("escape");
    let take = t.kept().remove(0);
    let events = take.events.iter().filter(|e| e.kind != TakeEvent::GO).map(|e| (e.kind.as_str(), e.at / 1_000));
    let (off, on) = (TakeEvent::MIC_OFF, TakeEvent::MIC_ON);
    assert_eq!(events.collect::<Vec<_>>(), [(off, 1), (on, 3), (off, 4), (on, 7)]);
    let said = "so there is no sound from 0:01 to 0:03 and from 0:04 to 0:07.";
    t.until("shown", |t| t.says(said));
}

/// The bar is wider than an upright phone: Mark and Stop stood past its edge.
#[test]
fn every_word_of_the_bar_is_on_an_upright_phones_screen() {
    for letters in [1.0, 2.0] {
        let mut t = table(false);
        t.window.key("f5");
        t.record();
        t.pass(1_000);
        t.press("Mute");
        let app = &mut t.window.hands.app;
        (app.builder.form, app.font_scale) = (Form::Phone { tall: true }, letters);
        t.window.hands.size = (360, 740);
        t.window.settled();
        for name in ["light", "record", "mute", "mark", "stop"] {
            let at = t.window.hands.page.press_at(&format!("present:take:{name}")).expect(name);
            assert!(at[0] >= 0.0 && at[2] <= 360.0, "{name} at {at:?}, letters at {letters}");
        }
    }
}

#[test]
fn a_take_with_no_sound_has_nothing_to_mute_and_says_so() {
    let mut t = table(false);
    *t.devices.deaf.lock().expect("free") = Some("it is taken".into());
    t.window.key("f5");
    t.record();
    t.pass(1_000);
    assert!(!t.says("Mute"), "{:?}", t.window.said());
    t.window.hands.dispatch(Input::Key("m", false, true, false));
    assert!(t.says("This take has no sound to mute"), "{:?}", t.window.said());
}

/// Android stops the app and starts it again as its camera opens on a tablet held upright.
#[test]
fn a_take_goes_on_through_a_stop_the_system_makes_and_takes_back() {
    let mut t = table(true);
    let blink = |t: &mut Table| {
        neue_pages::present::holder::out_of_sight(&mut t.window.hands.app);
        neue_pages::present::takes::in_sight(&mut t.window.hands.app);
    };
    let phase = |t: &Table| t.takes().recording.as_ref().map(|own| own.phase);
    t.window.key("f5");
    t.window.key("r");
    t.until("counting", |t| t.held() == (1, 1) && matches!(phase(t), Some(Phase::Counting(Some(_)))));
    blink(&mut t);
    t.pass(3_000);
    assert_eq!((phase(&t), t.held()), (Some(Phase::Recording), (1, 1)), "counted in all the same");
    blink(&mut t);
    t.pass(2_000);
    assert_eq!((phase(&t), t.held()), (Some(Phase::Recording), (1, 1)));
    // Stopped and held still by the system, it is over when the app is seen again.
    neue_pages::present::holder::out_of_sight(&mut t.window.hands.app);
    t.now.fetch_add(60_000, Ordering::SeqCst);
    neue_pages::present::takes::in_sight(&mut t.window.hands.app);
    assert!(phase(&t).is_none());
    assert_eq!(t.kept().len(), 1);
}

#[test]
fn the_devices_being_chosen_are_opened_again_when_a_phone_is_seen_again() {
    let mut t = table(true);
    t.window.click("present:bar:ways");
    t.window.click("menu:ways:devices");
    t.until("both open", |t| t.held() == (1, 1) && t.says("Speak:"));
    let asked = |t: &Table| t.devices.asked.lock().expect("free").len();
    let was = asked(&t);
    neue_pages::present::holder::out_of_sight(&mut t.window.hands.app);
    assert_eq!(takes::leaves_in(&t.window.hands.app), Some(500), "the window looks again by itself");
    neue_pages::present::takes::in_sight(&mut t.window.hands.app);
    t.pass(1_000);
    assert_eq!((t.held(), asked(&t)), ((1, 1), was), "a stop the system takes back opens nothing anew");
    assert_eq!(takes::leaves_in(&t.window.hands.app), None);
    neue_pages::present::holder::out_of_sight(&mut t.window.hands.app);
    t.pass(500);
    assert_eq!(t.held(), (0, 0));
    neue_pages::present::takes::in_sight(&mut t.window.hands.app);
    t.until("both again", |t| t.held() == (1, 1));
}

#[test]
fn a_take_draws_the_window_for_its_seconds_and_not_for_its_sound() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(1_000);
    // A second goes by in many looks, as the sound would have the window look.
    let mut drawn = 0;
    for _ in 0..100 {
        t.now.fetch_add(10, Ordering::SeqCst);
        t.window.hands.clock += 10;
        std::thread::sleep(std::time::Duration::from_millis(6));
        drawn += usize::from(t.window.hands.dispatch(Input::Tick).redraw);
    }
    assert!((1..=2).contains(&drawn), "drawn {drawn} times in a second");
    assert!(t.says("0:02"), "{:?}", t.window.said());
}

#[test]
fn a_microphone_that_does_not_open_is_said_and_the_take_goes_on() {
    let mut t = table(false);
    *t.devices.deaf.lock().expect("free") = Some("Made-up ear would not open: busy".into());
    t.window.key("f5");
    t.record();
    assert!(t.says("Recording without sound: Made-up ear would not open: busy"), "{:?}", t.window.said());
    t.pass(1_500);
    t.window.key("escape");
    assert_eq!(t.kept()[0].audio, None);
}

#[test]
fn a_disk_with_too_little_room_begins_no_take_and_one_that_fills_ends_it() {
    let mut t = table(false);
    let room = Arc::new(AtomicU64::new(499_999_999));
    let left = Arc::clone(&room);
    takes::roomed_by(&mut t.window.hands.app, Arc::new(move || Some(left.load(Ordering::SeqCst))));
    t.window.key("f5");
    t.window.key("r");
    assert!(t.takes().recording.is_none() && t.says("Only 499 MB are free on this disk."), "{:?}", t.window.said());
    room.store(500_000_000, Ordering::SeqCst);
    t.record();
    t.pass(5_600);
    t.until("written down", |t| !t.takes().busy());
    assert!(t.takes().recording.is_some());
    room.store(149_999_999, Ordering::SeqCst);
    t.pass(5_000);
    t.until("stopped", |t| t.takes().recording.is_none());
    // Said once it is written, which is done away from the window.
    t.until("why it stopped", |t| t.says("The disk is nearly full, so Take 1 was stopped and kept: 0:"));
    let takes = t.kept();
    assert!(takes[0].finished && takes[0].duration_ms > 9_000);
}

#[test]
fn a_take_that_cannot_be_kept_is_said() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(2_000);
    t.until("written down", |t| !t.takes().busy());
    let takes = t.store().of(&common::takes::present(&t.window).open().expect("open").id);
    let folder = t.place(&takes[0], Take::FILE).parent().expect("its folder").to_path_buf();
    std::fs::remove_dir_all(&folder).expect("gone");
    std::fs::write(&folder, "in its place").expect("a file");
    t.window.key("escape");
    t.until("said", |t| t.says("The take could not be kept: "));
    assert!(t.takes().recording.is_none() && t.takes().takes.is_empty());
}

/// Listens until it is stopped, and hears nothing.
struct Listener;

impl Voice for Listener {
    fn can_listen(&self) -> bool {
        true
    }
    fn uses_models(&self) -> bool {
        false
    }
    fn needs_model(&self, _: VoiceModel) -> bool {
        false
    }
    fn download(&self, _: VoiceModel, _: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        Ok(())
    }
    fn listen(&self, _: &Listen, turn: Turn, hears: &mut dyn FnMut(Heard)) {
        while !turn.asked().stopped() {
            std::thread::sleep(Duration::from_millis(1));
        }
        hears(Heard::Final(String::new()));
    }
    fn prewarm(&self, _: VoiceModel) {}
    fn can_speak(&self) -> bool {
        false
    }
    fn speak(&self, _: &str, _: f32, _: &dyn Fn() -> bool) {}
    fn stop_speaking(&self) {}
    fn close(&self) {}
}

#[test]
fn whoever_listens_lets_the_microphone_go_as_a_take_begins() {
    let mut t = table(false);
    let app = &mut t.window.hands.app;
    neue_pages::sound::sound_over(app, Arc::new(Listener), Arc::new(neue_sound::speaker::NoSpeaker));
    let ask = Listen { model: VoiceModel::Base, hints: String::new(), command: false };
    let waker = app.waker.clone();
    let listening = app.with(|sound: &mut Sound, _| sound.listen(Owner::Ai, ask, waker)).expect("somebody listens");
    t.window.key("f5");
    assert!(listening.next().is_none(), "until then it goes on");
    t.window.key("r");
    t.until("over", |_| listening.next().is_some());
}

#[test]
fn on_a_phone_the_count_waits_for_the_camera_to_be_allowed() {
    let mut t = table(true);
    t.window.hands.app.android = true;
    t.devices.asks.store(true, Ordering::SeqCst);
    t.window.key("f5");
    t.window.key("r");
    t.until("the microphone", |t| t.held().1 == 1);
    t.pass(6_000);
    let phase = |t: &Table| t.takes().recording.as_ref().map(|own| own.phase);
    assert_eq!(phase(&t), Some(Phase::Counting(None)), "the person is still being asked");
    t.devices.asks.store(false, Ordering::SeqCst);
    t.until("counting", |t| matches!(phase(t), Some(Phase::Counting(Some(_)))));
    t.until("its first picture", |t| t.takes().newest().is_some());
    t.pass(3_000);
    assert_eq!(phase(&t), Some(Phase::Recording));
    t.pass(2_000);
    t.window.key("escape");
    assert!(t.kept()[0].camera.is_some(), "the first take has its camera");
}

/// The way `neue-android/walk.sh` takes a take on the emulators, by the names it presses there: a name that moves fails here
/// before it fails there. Its dialogs' things it finds by their words (`neue-android/src/spoken.rs`).
#[test]
fn the_walk_on_android_finds_its_way_to_a_take() {
    for (form, size, density) in [
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
    ] {
        let mut window = Window::over(form, size, density, PageId::Builder);
        window.hands.app.android = true;
        let devices = Arc::new(MadeUp::default());
        takes::recorded_with(&mut window.hands.app, Arc::clone(&devices) as Arc<dyn Capture>);
        let now = Arc::new(AtomicI64::new(1_000));
        let clock = Arc::clone(&now);
        takes::timed_by(&mut window.hands.app, Arc::new(move || clock.load(Ordering::SeqCst)));
        let mut t = Table { window, devices, now };
        t.window.hands.dispatch(Input::Key("6", true, false, false));
        t.until("read", |t| t.window.hands.app.held::<Presentations>().is_some_and(|p| p.loaded));
        t.window.tap("present:new");
        // `draw_to`: a dialog longer than the screen is drawn up by a finger, as far as the walk's goes.
        let tall = |t: &Table| t.window.hands.page.press_at("presentnew:camera").map_or(0.0, |r| r[3] - r[1]);
        let (x, high) = (size.0 as f32 / 2.0, size.1 as f32);
        for _ in 0..8 {
            if tall(&t) < 40.0 {
                t.window.hands.drag((x, high * 2.0 / 3.0), (x, high * 2.0 / 5.0), 30);
                t.window.settled();
            }
        }
        assert!(tall(&t) >= 40.0, "{form:?}: the camera is not reached");
        t.window.tap("presentnew:camera");
        t.window.tap("presentnew:blank");
        t.window.hands.dispatch(Input::Key("r", true, true, false));
        t.until("counting", |t| {
            let phase = t.takes().recording.as_ref().map(|own| own.phase);
            matches!(phase, Some(Phase::Counting(Some(_)))) && !t.takes().opens() && t.takes().newest().is_some()
        });
        t.pass(3_000 + 4_000);
        assert!(t.says("Recording") && !t.says("without"), "{form:?}: {:?}", t.window.said());
        t.window.tap("present:take:mark");
        t.pass(1_000);
        t.window.tap("present:take:stop");
        let take = t.kept().remove(0);
        assert!(take.camera.is_some() && take.audio.is_some() && take.duration_ms >= 5_000, "{form:?}: {take:?}");
        t.window.hands.shell.back(&mut t.window.hands.app);
        // The takes are read once their dialog stands.
        t.until("shown", |t| t.says("Takes of ") && t.window.says("Render"));
        assert!(!t.window.says("Share"), "{form:?}: {:?}", t.window.said());
        let path = t.place(&take, "Take 1.mp4");
        std::fs::write(&path, vec![0; 2_000]).expect("written");
        let next = Take { rendered: Some("Take 1.mp4".into()), rendered_codec: Some("h264".into()), ..take.clone() };
        t.store().write(&next).expect("written");
        t.window.hands.app.with(|takes: &mut Takes, app| takes.load(app, &take.presentation_id));
        t.until("read", |t| !t.takes().busy());
        t.press("Share");
        assert_eq!(t.window.asked(), [Ask::KeepFile { name: "Take 1.mp4".into(), from: path }], "{form:?}");
    }
}

/// B1720: the note's press opens the takes in front of the show, which goes on, and so does the take after it: only *Stop* and the show's
/// end end one. Seen then, they are not shown again as the show ends.
#[test]
fn the_notes_takes_stand_in_front_of_the_show() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(2_500);
    t.window.hands.dispatch(Input::Key("r", false, true, false));
    t.kept();
    t.record();
    t.pass(1_500);
    t.press("Takes");
    t.until("read", |t| t.says("Takes of ") && t.says("Take 1"));
    assert!(t.says(" \u{b7} 1 click \u{b7} "), "{:?}", t.window.said());
    assert!(!t.says("The app closed while this take was recording"), "the one under way is no take yet");
    assert!(present(&t.window).playing.is_some() && takes::recording(&t.window.hands.app));
    let why_not = |n: usize| t.window.why_not(&format!("present:foot:0:{n}"));
    assert_eq!(why_not(0).as_deref(), Some("Chosen once the show is over"), "the camera and the microphone");
    assert_eq!(why_not(1).as_deref(), Some("A take is under way"), "another take");
    t.window.key("escape");
    assert!(!t.says("Takes of ") && present(&t.window).playing.is_some(), "the show is still there");
    t.pass(1_000);
    t.window.hands.dispatch(Input::Key("r", false, true, false));
    let takes = t.kept();
    assert_eq!(takes.len(), 2);
    assert_eq!(takes.iter().map(|take| take.duration_ms).min(), Some(2_500), "{takes:?}");
    // With none under way one may be begun from there.
    t.press("Takes");
    t.until("read", |t| t.says("Takes of ") && t.says("Take 2"));
    assert_eq!(t.window.why_not("present:foot:0:1"), None);
    t.window.key("escape");
    t.window.key("escape");
    t.pass(1_000);
    assert!(present(&t.window).playing.is_none() && !t.says("Takes of "), "{:?}", t.window.said());
}
