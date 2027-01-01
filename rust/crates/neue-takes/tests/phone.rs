//! A phone's camera, microphone and encoder, over a Java that is made up: what it is asked, what is made of its answers, and that
//! nothing is held, waited for or lost when it is slow, refuses, or goes.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use neue_core::present::present_model::Presentation;
use neue_core::present::record::take::Take;
use neue_core::present::record::yuv420;
use neue_profile::DataRoot;
use neue_takes::camera::Woken;
use neue_takes::capture::Capture;
use neue_takes::phone::{Asked, Handheld, Phone, Piece, Told, told};
use neue_takes::sound::Writer;
use neue_takes::store::Store;
use neue_takes::video::{Shape, Studio};
use quick::quick;

type Answers = Box<dyn FnMut(&Phone, &str, u64, &[&str], &str) + Send>;

/// Java, on a thread of its own: everything asked is kept, and answered by `answers` with what it is, its number, its figures and
/// its words.
struct Java {
    phone: Arc<Phone>,
    asked: Arc<Mutex<Vec<Asked>>>,
    over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Java {
    fn new(mut answers: Answers) -> Self {
        let (phone, asked, over) = (Arc::<Phone>::default(), Arc::<Mutex<Vec<Asked>>>::default(), Arc::default());
        let (own, kept, ends) = (Arc::clone(&phone), Arc::clone(&asked), Arc::<AtomicBool>::clone(&over));
        let thread = std::thread::spawn(move || {
            while !ends.load(Ordering::SeqCst) {
                for (first, second) in own.take() {
                    let words: Vec<&str> = first.split(' ').collect();
                    kept.lock().expect("kept").push((first.clone(), second.clone()));
                    answers(&own, words[0], words[1].parse().expect("a number"), &words[2..], &second);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        Self { phone, asked, over, thread: Some(thread) }
    }

    fn device(&self) -> Handheld {
        Handheld(Arc::clone(&self.phone))
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("kept").iter().map(|(first, _)| first.clone()).collect()
    }
}

impl Drop for Java {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

fn nobody() -> Woken {
    Arc::new(|| {})
}

fn until(what: &str, mut is: impl FnMut() -> bool) {
    let since = Instant::now();
    while !is() {
        assert!(since.elapsed() < Duration::from_mins(2), "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn what_java_tells_is_read_by_its_kind() {
    let words = || "a b".to_string();
    assert_eq!(told(0, 0, "Front camera\nBack camera\n".into()), {
        Some(Told::Names(vec!["Front camera".into(), "Back camera".into()]))
    });
    assert_eq!(told(1, 48_000, words()), Some(Told::Open(48_000, words())));
    assert_eq!(told(2, 0, words()), Some(Told::Failed(words())));
    assert_eq!(told(3, 0, words()), Some(Told::Stalls(words())));
    assert_eq!(told(4, 0, words()), Some(Told::Gone(words())));
    assert_eq!(told(5, 0, "1280 720".into()), Some(Told::Size(1280, 720)));
    assert_eq!((told(5, 0, "1280".into()), told(5, 0, "a b".into())), (None, None));
    assert_eq!((told(6, 0, words()), told(7, 0, words())), (Some(Told::Done), Some(Told::Released)));
    assert_eq!((told(8, 1, words()), told(8, 0, words())), (Some(Told::Silenced(true)), Some(Told::Silenced(false))));
    assert_eq!((told(9, 0, words()), told(-1, 0, words())), (None, None));
    let pieces = [Piece::Nothing, Piece::Picture, Piece::End, Piece::LetGo, Piece::Sound(3_200)];
    assert_eq!(pieces.map(|piece| piece.number()), [0, -1, -2, -3, 3_200]);
}

#[test]
fn the_devices_are_named_and_a_java_that_says_nothing_is_not_waited_for_once_nobody_wants_it() {
    quick(Duration::from_secs(5), || {
        let java = Java::new(Box::new(|phone, what, number, _, _| match what {
            "microphones" => phone.told(number, Told::Names(vec!["This device's microphone".into()])),
            "cameras" => {}
            _ => panic!("{what}"),
        }));
        let device = java.device();
        assert_eq!(device.microphones(), ["This device's microphone"]);
        let since = Instant::now();
        let looks = AtomicUsize::new(0);
        assert!(device.cameras(&|| looks.fetch_add(1, Ordering::SeqCst) < 2).is_err());
        let took = since.elapsed();
        // Nothing is held for a list, so nothing is let go of.
        assert_eq!(java.asked(), ["microphones 1", "cameras 2"]);
        took
    });
}

#[test]
fn a_camera_gives_its_newest_pictures_says_what_stops_it_and_is_let_go_of() {
    let java = Java::new(Box::new(|phone, what, number, _, words| {
        if what == "camera" {
            assert_eq!(words, "Back camera");
            phone.told(number, Told::Open(0, "Back camera".into()));
            phone.told(number, Told::Picture(vec![1], 0));
        }
    }));
    let camera = java.device().camera(Some("Back camera"), nobody(), &|| true).expect("open");
    assert_eq!(camera.name(), "Back camera");
    until("a picture", || camera.picture().is_some_and(|picture| *picture.jpeg == [1]));
    java.phone.told(1, Told::Stalls("Another app is using the camera".into()));
    until("said", || camera.error().as_deref() == Some("Another app is using the camera"));
    java.phone.told(1, Told::Picture(vec![2], 0));
    until("back by itself", || camera.error().is_none() && camera.picture().is_some_and(|one| *one.jpeg == [2]));
    java.phone.told(1, Told::Gone("it was closed".into()));
    until("gone", || camera.error().as_deref() == Some("The camera stopped: it was closed"));
    drop(camera);
    until("let go of", || java.asked() == ["camera 1", "close 1"]);
    // What comes late is nobody's.
    java.phone.told(1, Told::Picture(vec![3], 0));
}

#[test]
fn a_camera_refused_says_why_and_one_no_longer_wanted_is_let_go_of() {
    let java = Java::new(Box::new(|phone, what, number, _, words| {
        if what == "camera" && words.is_empty() {
            phone.told(number, Told::Failed("The camera was not allowed.".into()));
        }
    }));
    let refused = java.device().camera(None, nobody(), &|| true);
    assert_eq!(refused.err().as_deref(), Some("The camera was not allowed."));
    let looks = AtomicUsize::new(0);
    assert!(java.device().camera(Some("Slow"), nobody(), &|| looks.fetch_add(1, Ordering::SeqCst) < 2).is_err());
    until("both let go of", || java.asked() == ["camera 1", "close 1", "camera 2", "close 2"]);
}

#[test]
fn whoever_is_slow_has_the_newest_pictures_and_everything_that_was_said() {
    let phone = Arc::<Phone>::default();
    let device = Handheld(Arc::clone(&phone));
    let ((holds, is_held), (goes, go)) = (channel(), channel::<()>());
    let opens = std::thread::spawn(move || {
        // Held up at its first picture, while the others come.
        let (first, held) = (AtomicBool::new(true), Arc::new(Mutex::new(())));
        let guard = Arc::clone(&held);
        let waits: Woken = Arc::new(move || {
            if first.swap(false, Ordering::SeqCst) {
                let _ = holds.send(());
                drop(guard.lock());
            }
        });
        let stopped = held.lock().expect("held");
        let camera = device.camera(None, waits, &|| true).expect("open");
        go.recv().expect("the others have come");
        drop(stopped);
        until("the newest", || camera.picture().is_some_and(|picture| *picture.jpeg == [9]));
        camera.picture().map(|picture| picture.number)
    });
    until("asked", || !phone.take().is_empty());
    phone.told(1, Told::Open(0, "One".into()));
    phone.told(1, Told::Picture(vec![0], 0));
    is_held.recv_timeout(Duration::from_secs(20)).expect("held up");
    for n in 1..=9 {
        phone.told(1, Told::Picture(vec![n], 0));
    }
    goes.send(()).expect("it waits");
    assert_eq!(opens.join().expect("seen"), Some(4), "the first, and the last three");
}

#[test]
fn a_microphone_is_waited_for_while_the_person_is_asked_and_its_sound_is_kept() {
    let java = Java::new(Box::new(|phone, what, number, _, _| {
        if what == "microphone" {
            // Longer than anything but a person takes.
            std::thread::sleep(Duration::from_millis(400));
            phone.told(number, Told::Open(44_100, "This device's microphone".into()));
        }
    }));
    let microphone = java.device().microphone(None, nobody(), &|| true).expect("open");
    until("open", || microphone.open());
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("audio.wav");
    microphone.record(&path, Box::new(|| Some(10))).expect("begun");
    java.phone.told(1, Told::Samples(vec![8_192; 441]));
    until("loud", || (microphone.level() - 1.0).abs() < 1e-6);
    java.phone.told(1, Told::Gone("-3".into()));
    until("said", || microphone.error().as_deref() == Some("The microphone stopped: -3"));
    drop(microphone);
    let mut sound = neue_takes::sound::Reader::open(&path).expect("reads").expect("a sound");
    assert_eq!((sound.rate(), sound.samples().1), (44_100, 441));
    assert_eq!(sound.take(441).expect("read"), vec![8_192; 441]);
    until("let go of", || java.asked() == ["microphone 1", "close 1"]);
}

#[test]
fn a_microphone_refused_or_with_no_sound_is_none() {
    let java = Java::new(Box::new(|phone, what, number, _, words| match (what, words) {
        ("microphone", "No") => phone.told(number, Told::Failed("not allowed".into())),
        ("microphone", _) => phone.told(number, Told::Open(0, String::new())),
        _ => {}
    }));
    assert_eq!(java.device().microphone(Some("No"), nobody(), &|| true).err().as_deref(), Some("not allowed"));
    assert!(java.device().microphone(None, nobody(), &|| true).is_err());
    // Nor is the person's word waited for once nobody wants it.
    let looks = AtomicUsize::new(0);
    let java = Java::new(Box::new(|_, _, _, _, _| {}));
    assert!(java.device().microphone(None, nobody(), &|| looks.fetch_add(1, Ordering::SeqCst) < 2).is_err());
    until("let go of", || java.asked() == ["microphone 1", "close 1"]);
}

const SHAPE: Shape = Shape { size: (4, 2), fps: 30, frames: 5 };

/// Blue, green, red and alpha.
fn picture(shade: u8) -> Arc<Vec<u8>> {
    Arc::new([shade, 40, 200, 255].repeat(8))
}

/// What an encoder made of all it came for.
#[derive(Default, Debug)]
struct Made {
    pictures: Vec<Vec<u8>>,
    sound: Vec<u8>,
    ended: Option<Piece>,
}

/// An encoder that comes for everything, on a thread of its own as Java's does, and then says `last`.
fn encodes(phone: &Arc<Phone>, number: u64, made: &Arc<Mutex<Made>>, last: Told) {
    let (phone, made) = (Arc::clone(phone), Arc::clone(made));
    std::thread::spawn(move || {
        phone.told(number, Told::Open(0, "c2.made.up.encoder".into()));
        let mut into = vec![0; 1 << 14];
        loop {
            let piece = phone.next(number, &mut into);
            let mut made = made.lock().expect("made");
            match piece {
                Piece::Nothing => {}
                Piece::Picture => made.pictures.push(into[..12].to_vec()),
                Piece::Sound(bytes) => made.sound.extend(&into[..bytes]),
                Piece::End => {
                    made.ended = Some(piece);
                    drop(made);
                    phone.told(number, last);
                    return;
                }
                Piece::LetGo => {
                    made.ended = Some(piece);
                    drop(made);
                    phone.told(number, Told::Released);
                    return;
                }
            }
        }
    });
}

fn makes(last: &Told) -> (Java, Arc<Mutex<Made>>) {
    let made = Arc::<Mutex<Made>>::default();
    let (own, last) = (Arc::clone(&made), last.clone());
    let phone = Arc::<Mutex<Option<Arc<Phone>>>>::default();
    let known = Arc::clone(&phone);
    let java = Java::new(Box::new(move |_, what, number, _, _| {
        if what == "video" {
            encodes(known.lock().expect("known").as_ref().expect("known"), number, &own, last.clone());
        }
    }));
    *phone.lock().expect("known") = Some(Arc::clone(&java.phone));
    (java, made)
}

#[test]
fn a_video_is_come_for_picture_by_picture_with_its_sound() {
    let (java, made) = makes(&Told::Done);
    let dir = tempfile::tempdir().expect("a folder");
    let sound = dir.path().join("audio.wav");
    let mut writer = Writer::new(&sound, 48_000, 1).expect("begun");
    let samples: Vec<i16> = (0..4_000).collect();
    writer.write(&samples).expect("written");
    writer.close().expect("whole");
    let to = dir.path().join("a video.mp4");
    let (mut video, codec) = java.device().video(&to, &SHAPE, Some(&sound), &|| true).expect("begun");
    assert_eq!(codec, "h264_mediacodec");
    for shade in 0..5 {
        video.picture(&picture(shade * 50), &|| true).expect("taken");
    }
    video.finish(&|| true).expect("whole");
    let made = std::mem::take(&mut *made.lock().expect("made"));
    assert_eq!(made.ended, Some(Piece::End));
    assert_eq!(made.pictures.len(), 5);
    for (shade, planes) in (0..5u8).zip(&made.pictures) {
        let argb = u32::from_be_bytes([255, 200, 40, shade * 50]);
        let (mut y, mut u, mut v) = ([0; 8], [0; 2], [0; 2]);
        yuv420::convert(&[argb; 8], (4, 2), &mut y, &mut u, &mut v).expect("room");
        assert_eq!(*planes, [&y[..], &u, &v].concat());
    }
    // A thirtieth of a second each, and silence past the sound's end.
    let mut wanted: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    wanted.resize(5 * 1_600 * 2, 0);
    assert_eq!(made.sound, wanted);
    let asked = java.asked.lock().expect("kept").clone();
    assert_eq!(asked, [("video 1 4 2 30 2000000 48000 1 160000".into(), to.display().to_string())]);
}

#[test]
fn a_video_that_fails_says_why_and_one_not_wanted_is_let_go_of_before_its_file_is_deleted() {
    let to = std::path::Path::new("/nowhere/rendering.mp4");
    let (java, _) = makes(&Told::Failed("the encoder did not finish".into()));
    let (video, _) = java.device().video(to, &SHAPE, None, &|| true).expect("begun");
    assert_eq!(video.finish(&|| true).err().as_deref(), Some("the encoder did not finish"));

    let (java, made) = makes(&Told::Done);
    let (mut video, _) = java.device().video(to, &SHAPE, None, &|| true).expect("begun");
    video.picture(&picture(1), &|| true).expect("taken");
    drop(video);
    let made = made.lock().expect("made");
    assert_eq!(made.ended, Some(Piece::LetGo), "it has let go when the drop is done");
    assert!(made.sound.is_empty(), "a take with no sound has none");
}

#[test]
fn an_encoder_that_stops_coming_or_breaks_is_not_waited_for() {
    quick(Duration::from_secs(2), one_that_failed_let_go);
}

/// How long letting go of one that said it failed took.
fn one_that_failed_let_go() -> Duration {
    let to = std::path::Path::new("/nowhere/rendering.mp4");
    let java = Java::new(Box::new(|phone, what, number, _, _| {
        if what == "video" {
            phone.told(number, Told::Open(0, String::new()));
        }
    }));
    let (mut video, _) = java.device().video(to, &SHAPE, None, &|| true).expect("begun");
    let mut taken = 0;
    let looks = AtomicUsize::new(0);
    while video.picture(&picture(1), &|| looks.fetch_add(1, Ordering::SeqCst) < 3).is_ok() {
        taken += 1;
        assert!(taken < 20, "what waits is not without end");
    }
    java.phone.told(1, Told::Failed("the encoder stopped taking pictures".into()));
    let why = video.picture(&picture(1), &|| true);
    assert_eq!(why.err().as_deref(), Some("the encoder stopped taking pictures"));
    let since = Instant::now();
    drop(video);
    since.elapsed()
}

#[test]
fn a_video_that_will_not_open_says_why_at_once() {
    quick(Duration::from_secs(2), refused);
}

fn refused() -> Duration {
    let java = Java::new(Box::new(|phone, _, number, _, _| {
        phone.told(number, Told::Failed("This device has no H.264 encoder".into()));
    }));
    let since = Instant::now();
    let refused = java.device().video(std::path::Path::new("/nowhere/a.mp4"), &SHAPE, None, &|| true);
    assert_eq!(refused.err().as_deref(), Some("This device has no H.264 encoder"));
    since.elapsed()
}

#[test]
fn a_video_is_made_as_large_as_the_phone_makes_one() {
    for (answer, made) in [
        (Told::Size(1_280, 720), (1_280, 720)),
        (Told::Size(1_920, 1_080), (1_920, 1_080)),
        (Told::Size(1_279, 720), (1_920, 1_080)),
        (Told::Size(0, 0), (1_920, 1_080)),
        (Told::Size(3_840, 2_160), (1_920, 1_080)),
        (Told::Failed(String::new()), (1_920, 1_080)),
    ] {
        let java = Java::new(Box::new(move |phone, what, number, figures, _| {
            assert_eq!((what, figures), ("size", &["1920", "1080"][..]));
            phone.told(number, answer.clone());
        }));
        assert_eq!(java.device().size((1_920, 1_080), &|| true), made);
    }
}

#[test]
fn a_phone_reads_its_own_camera_s_file_and_no_other() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    let p = Presentation::new("talk", "A made-up talk");
    store.begin(&p, "take-1").expect("begun");
    let mut take = Take::new("take-1", "talk");
    let device = Handheld(Arc::default());
    let film = |take: &Take| device.film(&store, take, &|| true).expect("read").is_some();
    assert!(!film(&take));
    take.camera = Some("camera.frames".into());
    assert!(!film(&take), "a camera that wrote nothing");
    let path = store.place("talk", "take-1", "camera.frames").expect("a place");
    let mut writer = neue_takes::frames::Writer::new(&path).expect("begun");
    writer.write(&[1, 2, 3], 0).expect("written");
    writer.close().expect("whole");
    assert!(film(&take));
    take.camera = Some("camera.mkv".into());
    std::fs::write(store.place("talk", "take-1", "camera.mkv").expect("a place"), [1; 64]).expect("written");
    assert!(!film(&take));
}

/// Twenty seconds of sound wait for whoever is slow, and past them it is the oldest that is lost.
#[test]
fn sound_that_waits_gives_way_from_its_oldest() {
    let java = Java::new(Box::new(|phone, what, number, _, _| {
        if what == "microphone" {
            phone.told(number, Told::Open(1_000, String::new()));
        }
    }));
    let held_up = Arc::new(Mutex::new(()));
    let (own, waiting) = (Arc::clone(&held_up), Arc::new(AtomicUsize::new(0)));
    let begins = Arc::clone(&waiting);
    let slow: Woken = Arc::new(move || {
        begins.fetch_add(1, Ordering::SeqCst);
        drop(own.lock());
    });
    let microphone = java.device().microphone(None, slow, &|| true).expect("open");
    until("open", || microphone.open() && waiting.load(Ordering::SeqCst) == 1);
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("audio.wav");
    microphone.record(&path, Box::new(|| Some(0))).expect("begun");
    let stopped = held_up.lock().expect("held");
    java.phone.told(1, Told::Silenced(true));
    until("held up", || waiting.load(Ordering::SeqCst) == 2);
    for n in 0..600 {
        java.phone.told(1, Told::Samples(vec![n]));
    }
    drop(stopped);
    java.phone.told(1, Told::Gone("over".into()));
    until("over", || microphone.error().is_some());
    drop(microphone);
    let mut sound = neue_takes::sound::Reader::open(&path).expect("reads").expect("a sound");
    assert_eq!(sound.samples().1, 500);
    assert_eq!(sound.take(500).expect("read"), (100..600).collect::<Vec<i16>>());
}

/// The camera says when it took each in thousand-millionths of a second, by a clock of its own.
#[test]
fn a_phones_pictures_stand_where_they_were_taken() {
    let java = Java::new(Box::new(|phone, what, number, _, _| {
        if what == "camera" {
            phone.told(number, Told::Open(0, "Back camera".into()));
        }
    }));
    let camera = java.device().camera(None, nobody(), &|| true).expect("open");
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let shown = |n: u64| until("a picture", || camera.picture().is_some_and(|it| it.number == n));
    let taken = |ms: i64| 5_000_000_000_000 + ms * 1_000_000;
    java.phone.told(1, Told::Picture(vec![0], taken(0)));
    shown(1);
    let began = Instant::now();
    camera.record(&path, Box::new(move || i64::try_from(began.elapsed().as_millis()).ok())).expect("begun");
    std::thread::sleep(Duration::from_millis(500));
    // Both come now, and by the camera's clock the first was taken a tenth of a second before the other.
    java.phone.told(1, Told::Picture(vec![1], taken(400)));
    java.phone.told(1, Told::Picture(vec![2], taken(500)));
    shown(3);
    camera.stop_recording();
    let at: Vec<i64> =
        neue_takes::frames::Reader::open(&path).expect("whole").entries().iter().map(|it| it.at).collect();
    assert_eq!(at.len(), 2, "{at:?}");
    assert!((90..=110).contains(&(at[1] - at[0])), "{at:?}");
}

#[test]
fn a_phone_that_gives_silence_for_another_app_says_so() {
    let java = Java::new(Box::new(|phone, what, number, _, _| {
        if what == "microphone" {
            phone.told(number, Told::Open(1_000, String::new()));
        }
    }));
    let microphone = java.device().microphone(None, nobody(), &|| true).expect("open");
    for now in [true, false] {
        java.phone.told(1, Told::Silenced(now));
        until("said", || microphone.silenced() == now);
    }
}

#[test]
fn a_size_no_video_has_is_not_taken_and_nothing_is_held_for_the_question() {
    for (w, h) in [(0, 720), (1_280, 0), (1_280, 719), (1_280, 1_082), (1_922, 720), (-2, 720), (1_280, -2)] {
        let java = Java::new(Box::new(move |phone, _, number, _, _| phone.told(number, Told::Size(w, h))));
        assert_eq!(java.device().size((1_920, 1_080), &|| true), (1_920, 1_080), "{w} by {h}");
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(java.asked(), ["size 1 1920 1080"]);
    }
}

#[test]
fn an_encoder_that_lets_go_unasked_made_no_video() {
    let (java, _) = makes(&Told::Released);
    let to = std::path::Path::new("/nowhere/rendering.mp4");
    let (video, _) = java.device().video(to, &SHAPE, None, &|| true).expect("begun");
    assert_eq!(video.finish(&|| true).err().as_deref(), Some("the encoder stopped"));
}

/// An encoder's room is its own to give: a picture that does not fit is not written past it.
#[test]
fn a_picture_that_does_not_fit_is_not_given() {
    let phone = Arc::<Phone>::default();
    let (own, device) = (Arc::clone(&phone), Handheld(Arc::clone(&phone)));
    let opens = std::thread::spawn(move || {
        until("asked", || !own.take().is_empty());
        own.told(1, Told::Open(0, String::new()));
    });
    let to = std::path::Path::new("/nowhere/rendering.mp4");
    let (mut video, _) = device.video(to, &SHAPE, None, &|| true).expect("begun");
    opens.join().expect("opened");
    for (room, piece) in [(7, Piece::LetGo), (9, Piece::LetGo), (11, Piece::LetGo), (12, Piece::Picture)] {
        video.picture(&picture(1), &|| true).expect("taken");
        assert_eq!(phone.next(1, &mut vec![0; room]), piece, "in {room}");
    }
    phone.told(1, Told::Released);
}

#[test]
fn the_app_is_woken_for_every_question() {
    static WOKEN: AtomicUsize = AtomicUsize::new(0);
    let phone = Arc::<Phone>::default();
    phone.woken_by(|| {
        WOKEN.fetch_add(1, Ordering::SeqCst);
    });
    let device = Handheld(Arc::clone(&phone));
    assert_eq!((device.cameras(&|| false).is_err(), WOKEN.load(Ordering::SeqCst)), (true, 1));
}
