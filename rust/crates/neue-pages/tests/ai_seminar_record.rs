//! A seminar recorded and written out (`Seminars.kt`), as a window does it: what is stamped and what is not, the bar, the
//! microphone it keeps to itself, what is there after a stop, an end of the app or a deck deleted, and its sound turned into words.

use neue_pages_common as common;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use common::mouth::{Mouth, until};
use common::takes::MadeUp;
use common::window::Window;
use neue_core::ai::seminar::seminar::{
    CARD_OPENED, CARD_SELECTED, DECK_EDIT, DUEL_MOVE, DUEL_NEW, GROUPS, MARK, OPENING_HAND, PAGE, PAUSE, RESUME,
    Seminar,
};
use neue_core::ai::seminar::{seminar_codec, seminar_recovery};
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::duel::log::DuelHeader;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::deck::DeckSection;
use neue_pages::ai::hearing;
use neue_pages::ai::seminar::{bar, list};
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::Input;
use neue_pages::library;
use neue_pages::seminars;
use neue_pages::seminars::here::Here;
use neue_pages::shell::{App, PageId};
use neue_sound::Heard;

const START: &str = "ai:seminar:start";
const PAUSES: &str = "seminar:pause";
const STOP: &str = "seminar:stop";
const MARKS: &str = "seminar:mark";

struct Room {
    w: Window,
    mouth: Mouth,
    devices: Arc<MadeUp>,
    now: Arc<AtomicI64>,
    deck: String,
}

/// The seminars begun, as the app does when it starts, by a clock of the test's own.
fn opens(app: &mut App, now: &Arc<AtomicI64>) {
    let clock = Arc::clone(now);
    let here = Here::new(app, |_| {}).timed_by(move || clock.load(Ordering::SeqCst));
    seminars::opened_by(app, Arc::new(here));
}

impl Room {
    /// The builder on a saved deck, with a voice, a microphone and a clock of the test's own.
    fn new() -> Self {
        Self::sized((2560, 2400))
    }

    fn sized(size: (i32, i32)) -> Self {
        let mut w = Window::bare(Form::Desk, size, 1.0);
        let app = &mut w.hands.app;
        library::save_builder(app).expect("saved");
        let mouth = Mouth::given(app);
        // The speech model is still to be fetched, so nothing is written out by itself.
        mouth.kept().lacks = true;
        let devices = Arc::new(MadeUp::default());
        neue_pages::present::takes::recorded_with(app, devices.clone());
        let now = Arc::new(AtomicI64::new(1_797_975_000_000));
        opens(app, &now);
        let deck = app.builder.deck_id.clone().expect("saved");
        w.settled();
        Room { w, mouth, devices, now, deck }
    }

    fn does(&mut self, action: DeskAction) {
        self.w.hands.clock += 1_000;
        self.w.hands.dispatch(Input::Chosen(action));
        self.w.hands.lay_out();
    }

    /// Time goes by for the window and for the seminar alike: a second at a time, as thirty without a look are sleep.
    fn pass(&mut self, ms: i64) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(1_000);
            left -= step;
            self.now.fetch_add(step, Ordering::SeqCst);
            self.w.hands.clock += step;
            self.w.settled();
        }
    }

    /// The clock moves, and nobody looked meanwhile: the lid was shut, or it was set.
    fn sleeps(&mut self, ms: i64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
        self.w.hands.clock += ms.max(0);
        self.w.settled();
    }

    fn begins(&mut self) {
        self.does(DeskAction::SeminarRecord);
        self.w.click(START);
        self.w.settled();
        assert!(bar::recording(&self.w.hands.app), "{:?}", self.w.said());
    }

    fn heard(&self) -> usize {
        self.devices.microphones.load(Ordering::SeqCst)
    }

    fn there(&self, path: &str) -> bool {
        self.w.hands.app.folder.as_ref().expect("a folder").size(path).is_ok()
    }

    fn names(&self, folder: &str) -> Vec<String> {
        let mut names = self.w.hands.app.folder.as_ref().expect("a folder").list(folder).unwrap_or_default();
        names.sort();
        names
    }

    fn sounds(&self) -> Vec<String> {
        self.names(&format!("seminar-audio/{}", self.deck))
    }

    /// The seminars whose text is kept, the oldest first.
    fn kept(&self) -> Vec<Seminar> {
        let folder = format!("ai/seminars/{}", self.deck);
        let root = self.w.hands.app.folder.as_ref().expect("a folder");
        let read = |name: &String| {
            let text = String::from_utf8(root.read(&format!("{folder}/{name}")).expect("a file")).expect("words");
            seminar_codec::read(Some(&text)).expect("a seminar")
        };
        self.names(&folder).iter().map(read).collect()
    }

    fn stops(&mut self) -> Seminar {
        self.w.click(STOP);
        until(&mut self.w, "kept", |w| w.mentions("Seminar kept: "));
        self.kept().pop().expect("one")
    }
}

fn words(s: &Seminar, kind: &str) -> Vec<String> {
    s.events.iter().filter(|e| e.kind == kind).map(|e| e.words.clone()).collect()
}

#[test]
fn what_is_done_is_stamped_on_its_clock_and_kept_as_it_stops() {
    let mut r = Room::new();
    r.begins();
    assert!(r.w.says("Recording") && r.w.says("0:00") && r.w.says("Seminar") && !r.w.has(START));
    until(&mut r.w, "heard", |_| r.devices.microphones.load(Ordering::SeqCst) == 1);
    assert!(r.kept().is_empty(), "its text is not written while it goes on");
    assert!(
        r.sounds().iter().any(|name| name.ends_with(".timeline.json")),
        "a working copy is, at once: {:?}",
        r.sounds()
    );
    r.pass(61_000);
    assert!(r.w.says("1:01"));
    let card = r.w.hands.app.builder.deck.main[0];
    let name = r.w.hands.app.builder.cards.by_id(card).expect("a card").name.clone();
    r.w.hands.app.builder.selection = Some(Selection::InDeck(card, DeckSection::Main, 0));
    r.w.settled();
    r.w.hands.app.desk.viewing = Some(card);
    r.w.settled();
    r.w.hands.app.desk.viewing = None;
    r.w.settled();
    r.w.hands.app.builder.deck.main.remove(0);
    r.w.settled();
    r.w.go(PageId::Decks);
    r.pass(1_000);
    r.does(DeskAction::SeminarMark);
    assert!(r.w.mentions("Marked at 1:02"));
    r.w.go(PageId::Builder);
    let s = r.stops();
    assert_eq!((s.deck.as_str(), s.duration_ms, s.version), (r.deck.as_str(), 62_000, 1));
    assert!(!s.deck_print.is_empty() && s.speech.is_empty());
    assert_eq!(words(&s, CARD_SELECTED), [format!("Selected {name}")]);
    assert_eq!(words(&s, CARD_OPENED), [format!("Opened {name}")]);
    assert_eq!(words(&s, DECK_EDIT).len(), 1, "{:?}", s.events);
    assert_eq!(words(&s, PAGE), ["Decks", "Builder"]);
    assert_eq!(s.events.iter().find(|e| e.kind == MARK).map(|e| e.at), Some(62_000));
    assert!(!seminar_recovery::interrupted(&s));
    // The microphone is let go of, the sound is small, and nothing is left to recover.
    assert_eq!((r.heard(), r.sounds()), (0, vec![format!("{}.wav", s.id)]));
    assert!(!r.w.has(STOP) && !bar::recording(&r.w.hands.app));
}

/// `SeminarBar` as the studio lays it out (`--page=builder --save=true --seminar=recording`, 1920 × 1080). Its clock runs as the
/// studio draws, so the picture is not kept: the boxes are, read as it said 0:04.
#[test]
fn the_bar_stands_where_the_studio_lays_it_out() {
    let mut r = Room::sized((1920, 1080));
    r.begins();
    r.pass(4_000);
    r.w.hands.lay_out();
    let (kit, (width, height)) = (&r.w.hands.kit, r.w.hands.size);
    let placed = r.w.hands.shell.lay_out(kit, &r.w.hands.app, width, height);
    for (words, at) in [
        ("Recording", [788, 1030, 855, 1050]),
        ("0:04", [865, 1030, 894, 1050]),
        ("Seminar", [904, 1032, 951, 1048]),
        ("Pause", [969, 1030, 1009, 1050]),
        ("Mark", [1035, 1030, 1068, 1050]),
        ("Stop", [1094, 1030, 1125, 1050]),
    ] {
        let read = common::ours(&placed).into_iter().filter(|(p, w, _)| p == "Text" && w == words);
        let boxes: Vec<_> = read.map(|(_, _, b)| b).collect();
        assert!(boxes.contains(&common::milli(at)), "{words} at {boxes:?}");
    }
}

/// B1305: what was done after a shut lid, or a clock set back, stood hours past its sound, or not at all.
#[test]
fn a_shut_lid_and_a_clock_set_are_no_time_of_its_own() {
    let mut r = Room::new();
    r.begins();
    r.pass(10_000);
    r.sleeps(8 * 3_600_000);
    r.pass(5_000);
    r.does(DeskAction::SeminarMark);
    r.sleeps(-3_600_000);
    r.pass(5_000);
    r.does(DeskAction::SeminarMark);
    let s = r.stops();
    let marks: Vec<i64> = s.events.iter().filter(|e| e.kind == MARK).map(|e| e.at).collect();
    assert_eq!((marks, s.duration_ms), (vec![15_000, 20_000], 20_000));
}

#[test]
fn a_pause_stops_the_clock_and_stamps_nothing() {
    let mut r = Room::new();
    r.begins();
    r.pass(10_000);
    r.w.click(PAUSES);
    assert!(r.w.says("Paused") && r.w.says("Carry on") && !r.w.says("Recording"));
    assert_eq!(r.w.why_not(MARKS).as_deref(), Some("Paused: nothing is recorded until you carry on"));
    assert_eq!(r.kept().len(), 1, "a pause writes its text");
    r.pass(30_000);
    r.does(DeskAction::SeminarMark);
    r.w.go(PageId::Decks);
    assert!(r.w.says("0:10") && !r.w.mentions("Marked at"));
    r.w.click(PAUSES);
    r.pass(5_000);
    let s = r.stops();
    assert_eq!((s.duration_ms, s.pauses.len(), s.pauses[0].for_ms), (15_000, 1, 30_000));
    assert_eq!((words(&s, PAUSE), words(&s, RESUME)), (vec!["Paused".to_string()], vec!["Went on".to_string()]));
    assert!(words(&s, PAGE).is_empty() && words(&s, MARK).is_empty(), "{:?}", s.events);
}

#[test]
fn another_deck_s_edits_are_not_its_own() {
    let mut r = Room::new();
    r.begins();
    r.w.hands.app.builder.deck_id = Some("another".into());
    r.w.hands.app.builder.name = "Another".into();
    r.w.settled();
    r.w.hands.app.builder.deck.main.pop();
    r.w.hands.app.builder.groups.groups.groups.clear();
    r.w.settled();
    let deck = r.deck.clone();
    r.w.hands.app.builder.deck_id = Some(deck);
    r.w.settled();
    r.w.hands.app.builder.deck.main.pop();
    r.w.settled();
    let s = r.stops();
    let opened: Vec<String> = words(&s, "deck-opened");
    assert_eq!((opened.len(), opened[0].as_str()), (2, "Opened the deck Another"));
    assert_eq!((words(&s, DECK_EDIT).len(), words(&s, GROUPS).len()), (1, 0), "{:?}", s.events);
}

#[test]
fn a_duel_is_told_through_the_person_s_seat_and_kept_beside_the_sound() {
    let mut r = Room::new();
    r.begins();
    r.w.go(PageId::Duel);
    let mut t = common::table::Table::over(std::mem::replace(&mut r.w, Window::bare(Form::Desk, (320, 240), 1.0)));
    // Long, so that no id or time holds it by chance.
    let seed = 7_316_402_958_114_637_i64;
    let header = DuelHeader { seed, ..common::table::header(&t.window) };
    t.duels(|d, app| d.start(app, &header));
    t.window.settled();
    t.window.key("n");
    r.w = t.window;
    r.w.settled();
    let s = r.stops();
    assert_eq!(words(&s, DUEL_NEW).len(), 1, "{:?}", s.events);
    assert_eq!(words(&s, OPENING_HAND).len(), 1);
    assert!(!words(&s, DUEL_MOVE).is_empty(), "{:?}", s.events);
    let text = seminar_codec::write(&s).expect("words");
    assert!(!text.contains(&seed.to_string()), "never the duel's secret");
    let duels = r.names(&format!("seminar-audio/{}/{}.duels", r.deck, s.id));
    assert_eq!(duels.len(), 1, "its log is this computer's alone");
}

#[test]
fn it_goes_on_without_a_voice_where_no_microphone_opens() {
    let mut r = Room::new();
    *r.devices.deaf.lock().expect("free") = Some("Made-up ear would not open: busy".into());
    r.begins();
    until(&mut r.w, "said", |w| {
        w.mentions("No microphone could be opened: the seminar is recording without your voice")
    });
    assert!(r.w.says("Without your voice"));
    assert_eq!(r.devices.heard.lock().expect("free").len(), 2, "it was tried once more");
    r.pass(4_000);
    let s = r.stops();
    assert_eq!((s.duration_ms, r.sounds()), (4_000, Vec::<String>::new()));
}

#[test]
fn the_microphone_is_its_own_while_it_records() {
    let mut r = Room::new();
    common::ai::connected(&mut r.w.hands.app);
    r.mouth.kept().lacks = false;
    r.does(DeskAction::AiTalk);
    until(&mut r.w, "listened to", |_| r.mouth.kept().open == 1);
    r.begins();
    until(&mut r.w, "taken", |w| !hearing::talking(&w.hands.app) && !hearing::microphone(&w.hands.app));
    until(&mut r.w, "heard", |_| r.devices.microphones.load(Ordering::SeqCst) == 1);
    r.does(DeskAction::AiVoice);
    assert!(r.w.mentions("A seminar is recording: the microphone is its until it stops"));
    assert_eq!(r.mouth.kept().asks.len(), 1, "nobody listens beside it");
    // A take's beginning asks whoever listens to stop, and a seminar goes on.
    r.mouth.hears(Heard::Level(0.1));
    r.pass(1_000);
    assert_eq!(r.heard(), 1);
    r.w.click(STOP);
    until(&mut r.w, "let go of", |_| r.devices.microphones.load(Ordering::SeqCst) == 0);
}

#[test]
fn one_the_app_ends_on_is_recovered_at_the_next_start() {
    let mut r = Room::new();
    r.begins();
    // The microphone opens before anything it hears is written.
    let beside = format!("seminar-audio/{}", r.deck);
    until(&mut r.w, "its sound begun", |w| {
        let names = w.hands.app.folder.as_ref().expect("a folder").list(&beside).unwrap_or_default();
        names.iter().any(|name| name.ends_with(".raw.wav"))
    });
    r.pass(8_000);
    seminars::shut(&mut r.w.hands.app);
    assert_eq!(r.kept()[0].duration_ms, 8_000, "its text is written as it stands");
    assert!(r.sounds().iter().any(|name| name.ends_with(".timeline.json")), "and it is known that the app ended on it");
    assert!(r.sounds().iter().any(|name| name.ends_with(".raw.wav")));
    opens(&mut r.w.hands.app, &r.now);
    until(&mut r.w, "recovered", |_| true);
    let folder = format!("seminar-audio/{}", r.deck);
    until(&mut r.w, "recovered", |w| {
        let root = w.hands.app.folder.as_ref().expect("a folder");
        root.list(&folder)
            .is_ok_and(|names| names.len() == 1 && !names[0].contains(".raw") && !names[0].contains("timeline"))
    });
    assert!(seminar_recovery::interrupted(&r.kept()[0]) && r.kept()[0].duration_ms == 8_000);
}

/// Sound is written a second at a time: the last of it goes down as the app closes, before it is let go.
#[test]
fn the_last_words_before_the_app_closes_are_in_the_recording() {
    let mut r = Room::new();
    r.begins();
    let beside = format!("seminar-audio/{}", r.deck);
    let raw = |w: &Window| {
        let root = w.hands.app.folder.as_ref().expect("a folder");
        let names = root.list(&beside).unwrap_or_default();
        let name = names.iter().find(|name| name.ends_with(".raw.wav"))?;
        root.size(&format!("{beside}/{name}")).ok()
    };
    until(&mut r.w, "its sound begun", |w| raw(w).is_some());
    // Something is heard by then, of which only whole seconds are written yet.
    let listened = Arc::clone(&r.devices.listened);
    until(&mut r.w, "something heard", |_| listened.load(Ordering::SeqCst) > 10);
    let before = raw(&r.w).expect("its sound");
    seminars::shut(&mut r.w.hands.app);
    assert!(raw(&r.w).expect("its sound") > before);
}

#[test]
fn the_working_copy_is_written_every_twenty_seconds() {
    let mut r = Room::new();
    r.begins();
    let path = {
        let name = r.sounds().into_iter().find(|name| name.ends_with(".timeline.json")).expect("a copy");
        format!("seminar-audio/{}/{name}", r.deck)
    };
    let length = |w: &Window| {
        let text = String::from_utf8(w.hands.app.folder.as_ref().expect("a folder").read(&path).expect("a file"))
            .expect("words");
        seminar_codec::read(Some(&text)).expect("a seminar").duration_ms
    };
    r.pass(18_000);
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert_eq!(length(&r.w), 0);
    r.pass(3_000);
    until(&mut r.w, "written", |w| length(w) == 20_000);
    let due = neue_pages::ai::hands::wakes(&r.w.hands.app).expect("its clock");
    assert_eq!(due - r.w.hands.app.time, 1_000, "it is drawn every second");
    r.pass(300);
    let due = |w: &Window| neue_pages::ai::hands::wakes(&w.hands.app).map(|due| due - w.hands.app.time);
    assert_eq!(due(&r.w), Some(700), "as its clock's next second comes");
    r.w.click(PAUSES);
    assert_eq!(due(&r.w), None, "and never while it stands still");
}

#[test]
fn a_deck_deleted_takes_the_one_being_recorded_with_it() {
    let mut r = Room::new();
    r.begins();
    until(&mut r.w, "heard", |_| r.devices.microphones.load(Ordering::SeqCst) == 1);
    let deck = r.deck.clone();
    library::delete(&mut r.w.hands.app, &deck).expect("deleted");
    r.w.settled();
    assert!(!bar::recording(&r.w.hands.app) && !r.w.has(STOP));
    until(&mut r.w, "let go of", |_| r.devices.microphones.load(Ordering::SeqCst) == 0);
    let folder = format!("seminar-audio/{deck}");
    until(&mut r.w, "gone", |w| {
        w.hands.app.folder.as_ref().expect("a folder").list(&folder).is_ok_and(|n| n.is_empty())
    });
    assert!(r.kept().is_empty());
}

#[test]
fn a_phone_records_none() {
    let mut r = Room::new();
    r.w.hands.app.android = true;
    r.does(DeskAction::SeminarRecord);
    assert!(!r.w.has(START) && !bar::recording(&r.w.hands.app));
}

/// A room with a seminar of `seconds` kept, its sound small.
fn with_a_sound(seconds: usize) -> (Room, String) {
    let r = Room::new();
    let root = r.w.hands.app.folder.as_ref().expect("a folder");
    let s = format!(r#"{{"id":"s1","deck":"{}","deckName":"deck","durationMs":1}}"#, r.deck);
    let s = seminar_codec::read(Some(&s)).expect("a seminar");
    for folder in [format!("ai/seminars/{}", r.deck), format!("seminar-audio/{}", r.deck)] {
        root.create_dir(&folder).expect("a folder");
    }
    let text = seminar_codec::write(&s).expect("words");
    root.write(&format!("ai/seminars/{}/s1.json", r.deck), text.as_bytes()).expect("written");
    let path = root.file_path(&format!("seminar-audio/{}/s1.wav", r.deck)).expect("a place");
    let mut sound = neue_takes::sound::Writer::new(&path, 16_000, 1).expect("a file");
    let loud: Vec<i16> = (0..16_000).map(|i| if i % 80 < 40 { 6_000 } else { -6_000 }).collect();
    for _ in 0..seconds {
        sound.write(&loud).expect("written");
    }
    sound.close().expect("closed");
    let key = format!("{}/s1", r.deck);
    (r, key)
}

fn lists(r: &mut Room, key: &str) {
    list::open(&mut r.w.hands.app);
    let read = format!("ai:seminars:read:{key}");
    until(&mut r.w, "listed", |w| w.has(&read));
}

#[test]
fn its_sound_is_written_out_a_window_at_a_time_and_goes_on_from_where_it_was_stopped() {
    let (mut r, key) = with_a_sound(60);
    r.mouth.kept().lacks = false;
    r.mouth.kept().windows =
        [Ok("Three lanterns, because"), Ok("they are the engine."), Ok("That is the plan.")].into();
    r.mouth.kept().lets = Some(1);
    lists(&mut r, &key);
    assert!(
        r.w.says("Write out") && r.w.says("0 things done \u{b7} not written out \u{b7} its sound on this computer")
    );
    r.w.click(&format!("ai:seminars:write:{key}"));
    until(&mut r.w, "one window", |w| w.mentions("Writing out \u{b7} 0:28 of 1:00"));
    assert!(!r.w.has(&format!("ai:seminars:write:{key}")));
    assert!(r.w.has("seminar:stop-writing") && r.w.says("Writing the seminar out"), "its bar is on every page");
    r.w.click(&format!("ai:seminars:stop:{key}"));
    r.mouth.kept().lets = None;
    until(&mut r.w, "stopped", |w| w.says("Go on writing out"));
    let part = r.kept().remove(0);
    let up_to = part.transcription.up_to_ms;
    assert_eq!(
        (part.transcription.state.as_str(), part.speech[0].text.as_str()),
        ("partial", "Three lanterns, because")
    );
    assert!((28_000..60_000).contains(&up_to), "{up_to}");
    let before = r.mouth.kept().read_out;
    r.w.click(&format!("ai:seminars:write:{key}"));
    until(&mut r.w, "whole", |w| w.mentions("Seminar written out: 3 lines"));
    let whole = r.kept().remove(0);
    assert_eq!((whole.transcription.state.as_str(), whole.transcription.up_to_ms), ("done", 60_000));
    assert_eq!(whole.transcription.model, "base.en");
    assert!(r.mouth.kept().read_out > before && whole.speech.windows(2).all(|two| two[0].from <= two[1].from));
    let (hints, language) = r.mouth.kept().told.clone();
    assert!(hints.starts_with("A Yu-Gi-Oh! deck seminar about deck. Made-up ") && language.is_empty(), "{hints}");
    until(&mut r.w, "listed again", |w| w.says("Write out again"));
    assert!(r.there(&format!("seminar-audio/{key}.wav")), "the sound is kept, as the settings have it");
}

#[test]
fn the_sound_goes_once_it_is_written_out_where_it_is_not_to_be_kept() {
    let (mut r, key) = with_a_sound(3);
    r.mouth.kept().lacks = false;
    r.w.hands.app.update_settings(|s| {
        s.ai.seminar.keep_audio = false;
        s.ai.voice_model = "small.en".into();
    });
    // The model writes these over quiet: they are no words of the person's, and a sound nothing was heard in is kept.
    r.mouth.kept().windows = [Ok("Thanks for watching!")].into();
    lists(&mut r, &key);
    r.w.click(&format!("ai:seminars:write:{key}"));
    until(&mut r.w, "nothing", |w| w.mentions("no words were heard in it: its sound is kept"));
    assert!(r.kept()[0].speech.is_empty() && r.there(&format!("seminar-audio/{key}.wav")));
    r.mouth.kept().windows = [Ok("Three lanterns.")].into();
    until(&mut r.w, "listed again", |w| w.says("Write out again"));
    r.w.click(&format!("ai:seminars:write:{key}"));
    until(&mut r.w, "whole", |w| w.mentions("Seminar written out: 1 lines"));
    assert!(!r.there(&format!("seminar-audio/{key}.wav")));
    let kept = r.mouth.kept();
    assert_eq!([kept.asked_for, kept.read_with], [Some(VoiceModel::SmallEn); 2], "the model the person chose");
}

#[test]
fn a_model_that_fails_is_said_and_one_that_is_not_here_is_asked_for() {
    let (mut r, key) = with_a_sound(3);
    lists(&mut r, &key);
    r.w.click(&format!("ai:seminars:write:{key}"));
    assert!(r.w.mentions("To write a seminar out, download the speech model first"));
    r.mouth.kept().lacks = false;
    r.mouth.kept().windows = [Err("made-up trouble".to_string())].into();
    r.w.click(&format!("ai:seminars:write:{key}"));
    until(&mut r.w, "said", |w| w.mentions("The seminar could not be written out: made-up trouble"));
    assert_eq!(r.kept()[0].transcription.state, "none");
}

#[test]
fn whoever_speaks_has_the_model_first() {
    let (mut r, key) = with_a_sound(3);
    r.mouth.kept().lacks = false;
    common::ai::connected(&mut r.w.hands.app);
    r.does(DeskAction::AiVoice);
    until(&mut r.w, "listened to", |_| r.mouth.kept().open == 1);
    lists(&mut r, &key);
    r.w.click(&format!("ai:seminars:write:{key}"));
    for _ in 0..30 {
        r.w.settled();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(r.mouth.kept().read_out, 0);
    r.mouth.hears(Heard::Final("Done.".into()));
    until(&mut r.w, "whole", |w| w.mentions("no words were heard in it"));
    assert_eq!(r.mouth.kept().read_out, 1);
}

#[test]
fn one_deleted_as_it_is_written_out_is_not_written_back() {
    let (mut r, key) = with_a_sound(60);
    r.mouth.kept().lacks = false;
    r.mouth.kept().lets = Some(1);
    lists(&mut r, &key);
    r.w.click(&format!("ai:seminars:write:{key}"));
    until(&mut r.w, "one window", |w| w.mentions("Writing out \u{b7} 0:28 of 1:00"));
    let deck = r.deck.clone();
    library::delete(&mut r.w.hands.app, &deck).expect("deleted");
    r.mouth.kept().lets = None;
    for _ in 0..60 {
        r.w.settled();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(r.kept().is_empty() && !r.w.has("seminar:stop-writing"));
}

#[test]
fn the_setup_and_the_settings_have_its_model_and_its_language() {
    let r = Room::new();
    let mut w = r.w;
    w.go(PageId::Settings);
    let topic = neue_core::settings::settings_catalog::SettingsTopic::Teaching;
    let all = neue_core::settings::settings_catalog::SettingsTopic::ENTRIES;
    let place = all.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
    w.settled();
    assert!(w.mentions("The English models hear English") && w.says("English\u{2026}"), "{:?}", w.said());
    w.click("voice:model:3");
    assert_eq!(w.hands.app.settings().ai.voice_model, "base");
    assert!(w.mentions("The language you speak in your seminars") && w.says("Auto\u{2026}"));
    w.click("settings:seminars:language");
    let menu = w.hands.app.menu.as_ref().expect("a menu");
    assert_eq!(menu.rows.len(), 12);
}
