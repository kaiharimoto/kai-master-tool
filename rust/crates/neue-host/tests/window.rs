//! The window's frame hosted as a window hosts it: the settings it changes kept a moment later and found again, the look and
//! the size of the interface laid out with, a passing note that goes by itself, and Back.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::log::{DuelCodec, DuelHeader, SeatSetup};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::start::start_steps::StartStep;
use neue_core::stored::generated::NeueTheme;
use neue_core::update::release_track::{Release, Update};
use neue_host::{Host, builder, crash_report, seed};
use neue_kit::fonts::Fonts;
use neue_kit::tokens::{Look, tokens};
use neue_pages::ai::face::hold_still;
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::menus::Ask;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::voice::{Heard, Speech};
use neue_pages::shell::{Note, PageId};
use neue_profile::DataRoot;
use quick::quick;

fn root() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    (dir, root)
}

/// A desk's window on `root`.
fn open(root: &DataRoot) -> Host {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.set_window(1600, 900, 1.0);
    host
}

fn says(host: &mut Host, words: &str) -> bool {
    host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value == words)
}

fn key(host: &mut Host, key: &'static str, ctrl: bool) {
    assert!(host.dispatch(Input::Key(key, ctrl, false, false)).handled, "{key}");
}

fn click(host: &mut Host, name: &str) {
    host.lay_out().expect("a page");
    let at = host.laid().expect("a page").placed.press_at(name).expect(name);
    let (x, y) = (at[0].midpoint(at[2]), at[1].midpoint(at[3]));
    host.dispatch(Input::Pressed(x, y, neue_pages::desk::Button::Primary, false));
    host.dispatch(Input::Released(x, y, neue_pages::desk::Button::Primary));
}

/// The chord that does `action`, pressed; a moment after the last, since one press arriving twice is one (`ActionEcho`).
fn press(host: &mut Host, action: DeskAction) {
    std::thread::sleep(Duration::from_millis(30));
    let chord = neue_core::input::desk_shortcuts::chord_for(action).expect("it has keys");
    assert!(host.dispatch(Input::Key(chord.key, chord.ctrl, chord.shift, chord.alt)).handled, "{chord:?}");
}

/// The day a card's date is read against is the person's, and turns under an app left open (B142).
#[test]
fn the_day_is_the_person_s_and_turns_while_the_app_is_open() {
    let (_dir, root) = root();
    let mut host = open(&root);
    for zone in [(|_| 36 * 3_600_000) as fn(i64) -> i64, |_| -36 * 3_600_000] {
        host.app.zone = zone;
        host.tick();
        let now = neue_pages::library::now();
        assert_eq!(host.app.builder.today, neue_pages::library::day(now + zone(now)));
    }
    assert!(host.take_redraw(), "what is drawn may be of the day before");
}

/// The frame meter from the palette: it asks for every frame while it stands, writes what they took in the corner, and the
/// window sleeps again once it is put away.
#[test]
fn the_frame_meter_asks_for_every_frame_while_it_stands_and_none_after() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let mut canvas = skia_safe::surfaces::raster_n32_premul((1600, 900)).expect("a canvas");
    host.lay_out().expect("a page");
    host.paint(canvas.canvas());
    host.take_redraw();
    assert!(host.tick().is_none_or(|at| at > Instant::now() + Duration::from_millis(200)), "nothing moves");
    assert!(!host.take_redraw());
    let chosen = |host: &mut Host, words: &str| {
        press(host, DeskAction::Palette);
        host.dispatch(Input::Typed("frame times"));
        assert!(says(host, words), "{words}");
        key(host, "enter", false);
    };
    chosen(&mut host, "Show frame times");
    assert!(says(&mut host, "\u{2014}"), "nothing to say yet");
    host.set_frames(200.0);
    let (began, mut frames) = (Instant::now(), 0);
    while began.elapsed() < Duration::from_millis(1_200) {
        let next = host.tick().expect("another frame");
        if host.take_redraw() {
            host.lay_out().expect("a page");
            host.paint(canvas.canvas());
            frames += 1;
        }
        assert!(
            next <= Instant::now() + Duration::from_millis(6),
            "it never waits longer than the screen shows a frame"
        );
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    assert!((5..=242).contains(&frames), "{frames}: no more than the screen shows");
    let line = host.app.meter.as_ref().expect("the meter").line().to_string();
    assert!(line.contains(" fps \u{b7} ") && line.contains(" worst "), "{line}");
    assert!(says(&mut host, &line));
    let drawn = host.laid().expect("a page").placed.whole("frame times").expect("in its corner");
    let [left, top, right, bottom] = drawn;
    assert!((left, bottom) == (12.0, 888.0) && right > left && top < bottom, "the bottom left: {drawn:?}");
    chosen(&mut host, "Hide frame times");
    host.lay_out().expect("a page");
    host.paint(canvas.canvas());
    host.take_redraw();
    assert!(host.tick().is_none_or(|at| at > Instant::now() + Duration::from_millis(200)), "asleep again");
    assert!(!host.take_redraw() && !says(&mut host, &line));
}

/// The window's look, what it asked of the library's thread written, and heard of.
fn turn(host: &mut Host) -> Option<Instant> {
    host.tick();
    if let Some(library) = &host.app.library {
        library.settle();
    }
    host.tick()
}

#[test]
fn a_setting_changed_is_drawn_at_once_kept_a_moment_later_and_there_next_time() {
    let (_dir, root) = root();
    let mut host = open(&root);
    assert_eq!(host.tick(), None, "nothing is owed as it opens");
    press(&mut host, DeskAction::ToggleTheme);
    press(&mut host, DeskAction::ZoomIn);
    let laid = host.lay_out().expect("a page");
    assert_eq!(laid.kit.colors.paper, tokens().colors(Look::Dark, false).paper);
    assert_eq!(laid.kit.density.to_bits(), 1.125f32.to_bits(), "a step larger");
    // Not yet: a wheel turning writes once.
    let stored = || neue_store::prefs::neue_ui(&neue_store::open(&root).expect("the database")).expect("read").value;
    assert_eq!(stored().theme, NeueTheme::Paper);
    let wake = host.tick().expect("the settings are owed");
    assert!(wake <= Instant::now() + neue_host::KEEP_SETTINGS);
    std::thread::sleep(neue_host::KEEP_SETTINGS + Duration::from_millis(20));
    assert_eq!(turn(&mut host), None);
    assert_eq!((stored().theme, stored().scale.to_bits()), (NeueTheme::Ink, 1.125f32.to_bits()));
    drop(host);
    assert_eq!(open(&root).app.look(), (Look::Dark, false));
}

#[test]
fn a_save_asked_for_is_written_whatever_the_deck_holds_and_says_so() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let decks = || neue_store::decks::all(&neue_store::open(&root).expect("the database")).expect("the decks").len();
    let before = decks();
    // Auto save leaves an empty deck nobody saved alone.
    host.app.builder.new_deck();
    host.app.builder.dirty = true;
    host.save();
    assert_eq!(decks(), before);
    press(&mut host, DeskAction::Save);
    turn(&mut host);
    assert_eq!(decks(), before + 1, "asked for, it is kept");
    assert!(says(&mut host, "Saved \"Untitled deck\"."));
    // Asked for again with nothing changed since, it still says so.
    host.app.builder.toast = None;
    press(&mut host, DeskAction::Save);
    turn(&mut host);
    assert_eq!((decks(), host.app.builder.said()), (before + 1, Some("Saved \"Untitled deck\".")));
}

#[test]
fn a_scene_keeps_nothing() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let source = builder::Source::Scene(folder.display().to_string());
    let loaded = builder::load(&source).unwrap_or_else(|why| panic!("{why}"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.set_window(1600, 900, 1.0);
    press(&mut host, DeskAction::ToggleTheme);
    assert_eq!((host.app.look(), host.tick()), ((Look::Dark, false), None));
}

#[test]
fn a_note_is_given_its_time_and_then_goes() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.note("A made-up note.");
    host.invalidate();
    assert!(says(&mut host, "A made-up note."));
    let first = host.tick().expect("it is given its time");
    assert!(first > Instant::now() + Duration::from_secs(1), "it stands a while");
    assert!(says(&mut host, "A made-up note."));
    // Said again, it stands as long again.
    host.app.note("Another.");
    host.invalidate();
    let again = host.tick().expect("its own time");
    assert!(again + Duration::from_millis(5) > first, "the two clocks are a fraction of a millisecond apart");
    assert!(says(&mut host, "Another.") && !says(&mut host, "A made-up note."));
}

/// B1500: on a phone a take ends as the app goes out of sight, and the note that says so had used up its seconds before anybody was back.
#[test]
fn a_note_said_out_of_sight_has_its_time_once_somebody_is_back() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let words = |host: &Host| host.app.notes.said().map(|note| note.words().to_string());
    // One that stood already goes on counting, as Kotlin's does.
    host.app.notes.say(Note::new("Read before.").lasting(40));
    host.tick();
    host.app.notes.seen(false);
    std::thread::sleep(Duration::from_millis(45));
    host.tick();
    assert_eq!(words(&host), None);
    host.app.notes.say(Note::new("Said to nobody.").lasting(0));
    host.app.builder.say("And the builder's.");
    for _ in 0..3 {
        // As a thread that ends does: then the clock is looked at, whether or not a note asks for it.
        host.app.waker.wake();
        let next = host.tick();
        assert!(next.is_none_or(|at| at > Instant::now()), "nothing is woken for what nobody sees");
        assert!(host.app.builder.toast.is_some());
        assert_eq!(words(&host).as_deref(), Some("Said to nobody."));
    }
    host.app.notes.seen(true);
    host.tick();
    assert_eq!(words(&host), None, "its time begins as it is seen: here none");
    let goes = host.tick().expect("the builder's has its own time");
    assert!(goes > Instant::now() + Duration::from_secs(1) && host.app.builder.toast.is_some());
}

#[test]
fn a_fingers_screen_is_told_its_gestures_once() {
    let (_dir, root) = root();
    let told = |host: &mut Host| says(host, neue_core::input::desk_words::TOUCH_INTRO);
    let mut host = open(&root);
    host.tick();
    assert!(!told(&mut host), "a desk is never told");
    host.app.builder.form = Form::Tablet;
    host.set_window(1280, 800, 1.0);
    let wake = host.tick().expect("the settings are owed");
    assert!(told(&mut host) && says(&mut host, "All gestures"));
    assert!(wake <= Instant::now() + neue_host::KEEP_SETTINGS);
    host.keep_settings();
    let mut again = open(&root);
    again.app.builder.form = Form::Tablet;
    again.tick();
    assert!(!told(&mut again), "once");
}

/// B1280: on Duel a card pressed and held says what it can do, and does not open large as the builder's first words have it.
#[test]
fn a_fingers_gestures_are_told_on_the_builder_alone() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.builder.form = Form::Phone { tall: true };
    host.set_window(1080, 2400, 3.0);
    host.tick();
    let words = |host: &Host| host.app.notes.said().map(|note| note.words().to_string());
    assert_eq!(words(&host).as_deref(), Some(neue_core::input::desk_words::TOUCH_INTRO));
    press(&mut host, DeskAction::GoDuel);
    assert_eq!((host.shell.page(), words(&host)), (PageId::Duel, None));
    // Any other note goes along.
    host.app.note("Saved");
    press(&mut host, DeskAction::GoDecks);
    assert_eq!(words(&host).as_deref(), Some("Saved"));
}

#[test]
fn back_puts_away_one_thing_at_a_time_and_then_goes_to_the_builder() {
    let (_dir, root) = root();
    let mut host = open(&root);
    assert!(!host.may_go_back() && host.back().is_none(), "nothing to put away: the system's own");
    press(&mut host, DeskAction::GoDecks);
    assert_eq!(host.shell.page(), PageId::Decks);
    press(&mut host, DeskAction::Palette);
    assert!(says(&mut host, "Type a command or a card name"));
    assert!(host.may_go_back() && host.back().is_some());
    assert!(!says(&mut host, "Type a command or a card name"));
    assert_eq!(host.shell.page(), PageId::Decks);
    assert!(host.may_go_back() && host.back().is_some());
    assert_eq!(host.shell.page(), PageId::Builder);
    // Escape is the same for what is on top, at a keyboard.
    press(&mut host, DeskAction::Help);
    assert!(says(&mut host, "Keyboard and mouse"));
    key(&mut host, "escape", false);
    assert!(!says(&mut host, "Keyboard and mouse") && !host.may_go_back());
}

#[test]
fn what_is_typed_on_prep_is_written_a_moment_after_the_last_key() {
    use neue_pages::prep::Prep;
    let (_dir, root) = root();
    let mut host = open(&root);
    let stored = || neue_store::prefs::prep(&neue_store::open(&root).expect("the database")).expect("read").value;
    host.app.with(|prep: &mut Prep, app| prep.new_event(app));
    host.app.go(PageId::Prep, None);
    host.dispatch(Input::Tick);
    // By the library's own thread.
    host.app.library.as_ref().expect("one").settle();
    assert_eq!(stored().events.len(), 1, "a click is written at once");
    host.tick();
    host.keep_settings();
    assert_eq!(host.tick(), None, "nothing is owed");
    let at = host.lay_out().expect("a page").placed.press_at("prep:in:name").expect("the name");
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    host.dispatch(Input::Pressed(x, y, neue_pages::desk::Button::Primary, false));
    host.dispatch(Input::Released(x, y, neue_pages::desk::Button::Primary));
    // An event not named yet is named from nothing (the redesign).
    host.dispatch(Input::Typed("!"));
    let wake = host.tick().expect("it is owed");
    assert!(wake <= Instant::now() + neue_host::KEEP_SETTINGS);
    assert_eq!(stored().events[0].name, "New event", "not yet");
    // A key more puts it off, and a pointer that only moves does not.
    std::thread::sleep(Duration::from_millis(20));
    host.dispatch(Input::Typed("!"));
    let later = host.tick().expect("still owed");
    assert!(later > wake);
    std::thread::sleep(Duration::from_millis(20));
    host.dispatch(Input::Moved(1_500.0, 800.0));
    assert_eq!(host.tick(), Some(later));
    std::thread::sleep(neue_host::KEEP_SETTINGS);
    turn(&mut host);
    host.app.library.as_ref().expect("one").settle();
    assert_eq!(stored().events[0].name, "!!");
    // And as the window closes.
    host.dispatch(Input::Typed("?"));
    host.keep_settings();
    assert_eq!(stored().events[0].name, "!!?");
}

#[test]
fn a_new_name_alone_is_saved_a_moment_later_and_there_next_time() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let deck = host.app.builder.deck.clone();
    let r = host.lay_out().expect("a page").placed.press_at("action:deck-name").expect("the deck's name");
    let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    for input in [
        Input::Moved(x, y),
        Input::Pressed(x, y, neue_pages::desk::Button::Primary, false),
        Input::Released(x, y, neue_pages::desk::Button::Primary),
        Input::Query("Spring list"),
    ] {
        host.dispatch(input);
    }
    assert!(host.app.builder.dirty);
    let owed = host.tick().expect("a save is owed");
    std::thread::sleep(owed.saturating_duration_since(Instant::now()) + Duration::from_millis(600));
    for _ in 0..600 {
        host.tick();
        std::thread::sleep(Duration::from_millis(100));
        if !host.app.builder.dirty {
            break;
        }
    }
    assert!(!host.app.builder.dirty, "Auto save wrote it");
    let again = open(&root);
    assert_eq!((again.app.builder.name.as_str(), &again.app.builder.deck), ("Spring list", &deck));
}

/// What holds the microphone in a window's test: it hears nothing.
struct Deaf;

impl Speech for Deaf {
    fn hears(&self) -> bool {
        true
    }

    fn listen(&mut self, _turn: u64, _hints: &str, _model: VoiceModel) {}

    fn stop(&mut self) {}

    fn forget(&mut self) {}

    fn told(&mut self) -> Vec<(u64, Heard)> {
        Vec::new()
    }

    fn say(&mut self, _words: &str, _rate: f32) {}

    fn hush(&mut self) {}
}

#[test]
fn a_key_held_is_let_go_of_as_the_window_loses_the_keyboard() {
    let (_dir, root) = root();
    let mut host = open(&root);
    press(&mut host, DeskAction::GoDuel);
    host.app.with(|duels: &mut Duels, _| duels.voice.given(Box::new(Deaf)));
    let held = |host: &Host| host.app.held::<Duels>().expect("a table").voice.held;
    // On screen, and with the window put away before its page hears of it.
    for (width, height) in [(1600, 900), (0, 0)] {
        key(&mut host, "m", false);
        assert!(held(&host));
        host.set_window(width, height, 1.0);
        host.set_focused(false);
        assert!(!held(&host), "{width} by {height}");
        host.set_window(1600, 900, 1.0);
        host.set_focused(true);
    }
    // The key itself, come up.
    key(&mut host, "m", false);
    assert!(host.dispatch(Input::LetGo(Some("m"))).handled && !held(&host));
    assert!(!host.dispatch(Input::LetGo(Some("m"))).handled, "it is up already");
}

/// `B186`: the page may change by itself, as when the window is made smaller or the other player moves.
#[test]
fn the_pointers_caption_goes_with_a_page_that_changes_under_it() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let mut stood = 0;
    for page in ["1", "2", "4", "5"] {
        host.set_window(1600, 900, 1.0);
        key(&mut host, page, true);
        let places: Vec<(f32, f32)> = {
            let page = &host.lay_out().expect("a page").placed;
            page.presses().iter().map(|(_, r)| (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))).collect()
        };
        for (x, y) in places {
            host.set_window(1600, 900, 1.0);
            host.dispatch(Input::Moved(x, y));
            let before = host.shell.caption(&host.app).cloned();
            host.set_window(1180, 760, 1.0);
            let under = host.lay_out().expect("a page").placed.pressed(x, y).map(|(_, bounds)| bounds);
            let after = host.shell.caption(&host.app).cloned();
            if let Some(foot) = after.as_ref().and_then(|caption| caption.foot) {
                assert_eq!(Some(foot), under, "at {x}, {y}: {after:?}");
            }
            stood += usize::from(before != after);
        }
    }
    assert!(stood > 3, "some of them moved, went or came: {stood}");
}

/// The keyboard comes up a moment after the field takes the keys, with no input of its own.
#[test]
fn a_field_low_on_a_phone_is_brought_over_the_keyboard_as_it_comes_up() {
    use neue_pages::prep::Prep;
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.builder.form = Form::Phone { tall: true };
    host.set_window(1080, 2400, 2.625);
    host.app.with(|prep: &mut Prep, app| prep.new_event(app));
    host.app.go(PageId::Prep, None);
    host.dispatch(Input::Tick);
    let field = "prep:in:check-in";
    let whole = |host: &mut Host| host.lay_out().expect("a page").placed.whole(field).expect("the field");
    let top = whole(&mut host)[1];
    host.app.scrolls.insert("scroll:prep".into(), (top - 1_900.0).max(0.0));
    host.invalidate();
    let [left, top, right, foot] = whole(&mut host);
    assert!(foot > 1_500.0 && foot < 2_250.0, "low on the page: {top} to {foot}");
    let (x, y) = (f32::midpoint(left, right), f32::midpoint(top, foot));
    for phase in [FingerPhase::Down, FingerPhase::Up] {
        let time = i64::from(phase == FingerPhase::Up) * 40;
        host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time }));
    }
    assert!(host.shell.field(&host.app).is_some());
    host.set_ime(900);
    let [_, top, _, foot] = whole(&mut host);
    assert!(top > 0.0 && foot <= 1_500.0, "over it: {top} to {foot}");
    // Put away by its own key, the field lets go and the page has its height again.
    assert!(host.shell.let_go_of_field(&mut host.app) && host.shell.field(&host.app).is_none());
}

/// A finger on the field called `name`, on a phone, and whether its keyboard is then asked for where none is up (`Shell::pressed`).
fn asks_for_its_keyboard(host: &mut Host, name: &str) -> bool {
    let [left, top, right, foot] = host.lay_out().expect("a page").placed.press_at(name).expect(name);
    let (x, y) = (f32::midpoint(left, right), f32::midpoint(top, foot));
    for phase in [FingerPhase::Down, FingerPhase::Up] {
        let time = i64::from(phase == FingerPhase::Up) * 40;
        host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time }));
    }
    let chosen = host.shell.take_chosen();
    assert_eq!(chosen.as_deref(), Some(name));
    host.pressed_its_field(name)
}

/// `B1447`: Ai's own fields on a phone keep the keys as their soft keyboard is put away, so it is a finger on them that asks for it again:
/// on the same field, and on another beside it.
#[test]
fn a_finger_on_ais_field_asks_for_the_keyboard_that_was_put_away() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.builder.form = Form::Phone { tall: true };
    host.set_window(1080, 2400, 2.625);
    let written_in = |host: &mut Host, names: &[&str]| {
        for name in names.iter().chain(names) {
            assert!(asks_for_its_keyboard(host, name), "{name}");
            // The keyboard put away: the field keeps the keys, and only a finger on it tells that it is wanted.
            assert!(!host.shell.let_go_of_field(&mut host.app) && host.shell.field(&host.app).is_some(), "{name}");
        }
    };
    // Without a connection what opens is the setup of one: who answers, then a key of a provider's own address.
    hands::set_open(&mut host.app, true);
    host.dispatch(Input::Tick);
    asks_for_its_keyboard(&mut host, "ai:setup:kind:2");
    // The last of them is any other provider's, which asks for its address too.
    let page = &host.lay_out().expect("a page").placed;
    let own = page
        .presses()
        .iter()
        .rfind(|(press, _)| press.name.starts_with("ai:setup:provider:"))
        .map(|(press, _)| press.name.clone());
    asks_for_its_keyboard(&mut host, &own.expect("a provider"));
    written_in(&mut host, &["ai:setup:field:3", "ai:setup:field:4", "ai:setup:field:2"]);
    // A button lets go of the field, and its keyboard goes with it.
    assert!(!asks_for_its_keyboard(&mut host, "ai:setup:show") && host.field_name().is_none());
    asks_for_its_keyboard(&mut host, "ai:setup:not-now");
    // With one, it is the box a message is written in.
    let lamp = r#"{"id":"one","provider":"compatible","label":"Paper Lamp","model":"paper-lamp-2"}"#;
    host.app.update_settings(|s| {
        s.ai.connections = vec![neue_core::kotlinx::constant(lamp)];
        s.ai.active = Some("one".into());
    });
    hands::set_open(&mut host.app, true);
    host.invalidate();
    assert!(hands::open(&host.app));
    written_in(&mut host, &["ai:box"]);
}

#[test]
fn what_is_typed_in_a_world_s_file_is_written_as_the_app_closes() {
    use neue_pages::world::Worlds;
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.with(|w: &mut Worlds, app| {
        w.create(app, "Lamps", None, "user");
        w.write(app, "lamps.js", "print(1);", "user").expect("a file");
        w.open_in_editor(app, "lamps.js");
        w.person_edited("print(2);".to_string());
    });
    let on_disk = |host: &mut Host| host.app.with(|w: &mut Worlds, _| w.peek("lamps.js").expect("the file"));
    assert_eq!(on_disk(&mut host), "print(1);");
    // What is typed is not a setting: keeping those leaves it to its own editor.
    host.keep_settings();
    assert_eq!(on_disk(&mut host), "print(1);");
    host.closing();
    assert_eq!(on_disk(&mut host), "print(2);");
}

/// Auto save turned on over a deck with changes saves it a moment later, and not only once it is changed again.
#[test]
fn auto_save_turned_on_saves_what_was_not_saved() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.update_settings(|s| s.auto_save_on = false);
    host.app.builder.deck.main.pop().expect("a card");
    host.app.builder.dirty = true;
    let changed = host.app.builder.deck.clone();
    host.dispatch(Input::Tick);
    std::thread::sleep(neue_host::AUTO_SAVE + Duration::from_millis(50));
    host.tick();
    assert!(host.app.builder.dirty, "not asked for yet");
    host.app.update_settings(|s| s.auto_save_on = true);
    host.dispatch(Input::Tick);
    let wake = host.tick().expect("a save is owed");
    assert!(host.app.builder.dirty && wake > Instant::now(), "a moment later, not at once");
    std::thread::sleep(neue_host::AUTO_SAVE + Duration::from_millis(50));
    turn(&mut host);
    assert!(!host.app.builder.dirty, "Auto save wrote it");
    assert_eq!(open(&root).app.builder.deck, changed);
}

/// A save asked for while a backup is put back would lie over the deck just restored: it waits, which is said, and is made after
/// (B1370).
#[test]
fn a_save_waits_for_a_backup_that_is_put_back() {
    use neue_pages::backups;
    use neue_pages::desk::Outcome;
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.update_settings(|s| s.auto_save_on = true);
    let was = host.app.builder.deck.clone();
    let turn = backups::turn(&mut host.app);
    let held = turn.lock().expect("held");
    // No backup, and it says so once it is its turn.
    backups::restore(&mut host.app, "one.nmtbackup".into(), b"none".to_vec());
    host.app.builder.deck.main.pop().expect("a card");
    host.app.builder.dirty = true;
    host.edited(Outcome { edited: true, save: true, ..Outcome::default() });
    let _ = host.tick();
    assert!(host.app.builder.dirty && host.app.notes.said().is_some_and(|n| n.words().contains("once that is done")));
    assert_eq!(open(&root).app.builder.deck, was);
    drop(held);
    let since = Instant::now();
    while host.app.builder.dirty {
        assert!(since.elapsed() < Duration::from_mins(1), "it was never saved");
        std::thread::sleep(Duration::from_millis(20));
        host.dispatch(Input::Tick);
        host.tick();
    }
    assert_ne!(open(&root).app.builder.deck, was);
}

/// Closed at once, a changed deck is there next time while Auto save is on, and as it was while it is off.
#[test]
fn a_deck_changed_as_the_app_closes_is_kept_where_auto_save_owes_it() {
    for auto in [true, false] {
        let (_dir, root) = root();
        let mut host = open(&root);
        host.app.builder.prefs.auto_save = auto;
        let was = host.app.builder.deck.clone();
        let mut changed = was.clone();
        changed.main.pop().expect("a card");
        (host.app.builder.deck, host.app.builder.dirty) = (changed.clone(), true);
        host.closing();
        // A second word of the same close, or a close after a restart's copy, makes no second one.
        host.closing();
        let copies = root.files("recovered").expect("listed");
        let mut next = open(&root);
        next.restarted(&root);
        assert_eq!(next.app.builder.deck, if auto { changed.clone() } else { was }, "Auto save {auto}");
        if auto {
            assert!(copies.is_empty() && next.app.notes.said().is_none(), "{copies:?}");
            continue;
        }
        // B996: with Auto save off the change is not lost. It is beside the decks, and the next start names it and opens it.
        let [copy] = &copies[..] else { panic!("{copies:?}") };
        let note = next.app.notes.said().expect("told");
        assert_eq!(
            note.words(),
            format!("Your unsaved deck was kept as {} in the recovered folder.", &copy["recovered/".len()..])
        );
        let decks = next.app.builder.deck_id.clone();
        click(&mut next, "shell:note");
        next.tick();
        assert!(root.read("operator/guard-restart.txt").is_err(), "answered, and let go of");
        assert_eq!(next.app.builder.deck, changed);
        assert!(copy.starts_with(&format!("recovered/{} 20", next.app.builder.name)), "{copy}");
        assert!(
            decks.is_some() && next.app.builder.deck_id.is_none(),
            "beside the deck it was made from, never over it"
        );
    }
}

/// A deck that was only opened, or changed and changed back, is in the library as it stands: no copy, and nothing to say (B996).
#[test]
fn a_deck_that_is_as_the_library_has_it_leaves_no_copy_as_the_app_closes() {
    for changed in [false, true] {
        let (_dir, root) = root();
        let mut host = open(&root);
        host.app.builder.prefs.auto_save = false;
        if changed {
            let card = host.app.builder.deck.main.pop().expect("a card");
            host.app.builder.deck.main.push(card);
            host.app.builder.dirty = true;
        }
        host.closing();
        assert_eq!(root.files("recovered").expect("listed"), [""; 0], "changed {changed}");
        let mut next = open(&root);
        next.restarted(&root);
        assert!(next.app.notes.said().is_none());
        // Its name is a change too.
        host.app.builder.name.push_str(" Two");
        host.app.builder.dirty = true;
        host.closing();
        assert_eq!(root.files("recovered").expect("listed").len(), 1);
    }
}

/// What a crash's hook copies, with Auto save on or off: the deck as it stood between two inputs, and none where nothing is unsaved.
/// The library is not asked, so it may be held; and what the input that broke had half changed is not in the copy.
#[test]
fn a_crash_copies_the_deck_as_it_last_stood_whole() {
    for auto in [true, false] {
        // A computer that stands still for a second makes the best of apps late: tried again, five times at most.
        assert!((0..5).any(|_| copied_at_once(auto)), "the library was waited for");
    }
}

/// Whether the copy was made without a wait for the library, which is held; and what is in it.
fn copied_at_once(auto: bool) -> bool {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.builder.prefs.auto_save = auto;
    let standing = host.standing();
    host.dispatch(Input::Moved(1.0, 1.0));
    standing.copy();
    assert_eq!(root.files("recovered").expect("listed"), [""; 0], "nothing is unsaved");
    host.app.builder.name = "Zo\u{eb}".into();
    host.app.builder.dirty = true;
    let whole = host.app.builder.deck.clone();
    host.dispatch(Input::Moved(2.0, 2.0));
    let held = neue_store::open(&root).expect("opened");
    held.execute_batch("BEGIN EXCLUSIVE").expect("held");
    host.app.builder.deck.main.clear();
    let began = Instant::now();
    standing.copy();
    let at_once = began.elapsed() < Duration::from_secs(1);
    drop(held);
    let copies = root.files("recovered").expect("listed");
    assert!(copies.len() == 1 && copies[0].starts_with("recovered/Zo\u{eb} 20"), "{copies:?}");
    let text = String::from_utf8(root.read(&copies[0]).expect("read")).expect("words");
    assert_eq!(neue_core::ydk::ydk_codec::parse(&text).document.deck, whole);
    let mut next = open(&root);
    next.restarted(&root);
    assert!(next.app.notes.said().expect("told").words().contains("Zo\u{eb} 20"));
    // Saved, there is nothing to copy any more.
    host.app.builder.deck = whole;
    host.save();
    root.remove_file(&copies[0]).expect("gone");
    standing.copy();
    assert_eq!(root.files("recovered").expect("listed"), [""; 0]);
    at_once
}

/// A copy that cannot be read is said to be so, once: the press was the answer, and it is not offered again.
#[test]
fn a_copy_that_does_not_open_is_offered_once() {
    let (_dir, root) = root();
    root.create_dir("operator").expect("a folder");
    let words = "Your unsaved deck was kept as Lantern 20261225-101010.ydkx in the recovered folder.";
    root.write("operator/guard-restart.txt", words.as_bytes()).expect("written");
    let mut host = open(&root);
    host.restarted(&root);
    click(&mut host, "shell:note");
    host.tick();
    let said = host.app.notes.said().expect("why").words().to_string();
    assert!(said.contains("could not be read"), "{said}");
    assert!(root.read("operator/guard-restart.txt").is_err());
    host.app.notes.over(&said);
    host.tick();
    assert!(host.app.notes.said().is_none());
}

/// B1851: for twenty seconds a crash's trace was all there was to read, with another deck on the builder, and the person's own seemed lost.
#[test]
fn after_a_crash_the_deck_comes_first_and_one_note_says_both() {
    const TRACE: &str = "Neue 0.0.1 \u{b7} linux\n\npanic: a made-up crash\n";
    let (_dir, root) = root();
    let made = |file: &str| {
        left(&root, file);
        let mut host = open(&root);
        host.crashed(TRACE);
        host.restarted(&root);
        host
    };
    let mut host = made("Lantern 20261225-101010.ydkx");
    let words = "Neue closed by itself last time. Your deck \u{201c}Lantern\u{201d} is as you left it.";
    assert_eq!(offered(&host).as_deref(), Some(words));
    // The report leaves the deck to be opened.
    click(&mut host, "shell:note-away");
    let copied = host.take_window_asks();
    assert!(matches!(&copied[..], [Ask::Copy { text, .. }] if *text == crash_report::named(TRACE)), "{copied:?}");
    assert_eq!(offered(&host).as_deref(), Some(words));
    click(&mut host, "shell:note");
    host.tick();
    assert!(offered(&host).expect("said").contains("could not be read"), "the made-up copy is not there");
    assert!(root.read(MARKER).is_err(), "answered");
    // One that had no name is not called by the word its file has for it.
    let host = made("unknown 20261225-101010.ydkx");
    assert_eq!(offered(&host).as_deref(), Some("Neue closed by itself last time. Your deck is as you left it."));
    // And where no deck was kept, the one sentence.
    root.remove_file(MARKER).expect("gone");
    let mut host = open(&root);
    host.crashed(TRACE);
    host.restarted(&root);
    assert_eq!(offered(&host).as_deref(), Some("Neue closed by itself last time."));
}

/// What passes stands beside an offer for its own time ("Synced."), and the offer is answered all the same (reviewer A): it came back, and opened
/// the deck a second time.
#[test]
fn an_offer_answered_while_something_passes_beside_it_does_not_come_back() {
    let (_dir, root) = root();
    left(&root, "Lantern 20261225-101010.ydkx");
    let mut host = open(&root);
    host.crashed("Neue 0.0.1 \u{b7} linux\n\npanic: a made-up crash\n");
    host.restarted(&root);
    host.app.notes.beside(Note::new("Synced."));
    host.tick();
    assert!(offered(&host).is_some_and(|words| words.ends_with("is as you left it. Synced.")), "{:?}", offered(&host));
    click(&mut host, "shell:note");
    host.tick();
    assert!(!offered(&host).unwrap_or_default().contains("as you left it"), "{:?}", offered(&host));
    assert!(root.read(MARKER).is_err(), "answered");
}

const MARKER: &str = "operator/guard-restart.txt";

/// `words` of a copy called `file`, left for the next start.
fn left(root: &DataRoot, file: &str) {
    root.create_dir("operator").expect("a folder");
    let words = format!("Your unsaved deck was kept as {file} in the recovered folder.");
    root.write(MARKER, words.as_bytes()).expect("written");
}

/// A start of the app on Android, or on the desk, with what the last run left said.
fn started(root: &DataRoot, android: bool) -> Host {
    let mut host = open(root);
    host.app.android = android;
    host.restarted(root);
    host
}

fn offered(host: &Host) -> Option<String> {
    host.app.notes.said().map(|note| note.words().to_string())
}

/// The note gone by itself, as after its minute.
fn runs_out(host: &mut Host) {
    let words = offered(host).expect("a note");
    host.app.notes.over(&words);
    host.tick();
}

/// B1287: nobody can look in the recovered folder on Android, so an offer that ran out unread is made at the next start again, until
/// it is opened or put away. On the desk it is said once.
#[test]
fn on_android_an_offer_nobody_answered_is_made_again_at_every_start() {
    let (_dir, root) = root();
    let word = |root: &DataRoot| root.read(MARKER).is_ok();
    for answer in ["shell:note-away", "shell:note"] {
        left(&root, "Lantern 20261225-101010.ydkx");
        for _ in 0..3 {
            let mut host = started(&root, true);
            assert!(offered(&host).expect("offered").contains("Lantern 20261225-101010.ydkx"));
            runs_out(&mut host);
            assert!(offered(&host).is_none() && word(&root), "it ran out, and nobody answered");
        }
        let mut host = started(&root, true);
        click(&mut host, answer);
        host.tick();
        assert!(!word(&root), "{answer}");
        assert!(offered(&started(&root, true)).is_none(), "{answer}");
    }
    left(&root, "Lantern 20261225-101010.ydkx");
    let mut host = started(&root, false);
    let page = host.lay_out().expect("laid out");
    assert!(page.placed.press_at("shell:note").is_some() && page.placed.press_at("shell:note-away").is_none());
    runs_out(&mut host);
    assert!(!word(&root), "said once");
}

/// An old copy is no news where the library holds the same, and opened it lies beside what was saved since.
#[test]
fn on_android_a_copy_the_library_holds_is_not_offered() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.builder.prefs.auto_save = false;
    let id = host.app.builder.deck_id.clone().expect("a deck");
    host.app.builder.deck.main.pop().expect("a card");
    host.app.builder.dirty = true;
    let copied = host.app.builder.deck.clone();
    host.closing();
    let mut next = started(&root, true);
    assert!(offered(&next).is_some(), "the library has it as it was before");
    // Changed otherwise and saved since.
    next.app.builder.deck.main.truncate(3);
    next.app.builder.dirty = true;
    next.save();
    let saved = next.app.builder.deck.clone();
    let mut next = started(&root, true);
    click(&mut next, "shell:note");
    next.tick();
    assert_eq!((&next.app.builder.deck, &next.app.builder.deck_id), (&copied, &None));
    let kept = |id: &str| neue_store::decks::by_id(&neue_store::open(&root).expect("opened"), id).expect("read");
    assert_eq!(kept(&id).expect("there").entry.deck, saved, "written over by an old copy");
    // The library has what the copy has.
    let copy = root.files("recovered").expect("listed").remove(0);
    left(&root, &copy["recovered/".len()..]);
    let mut same = open(&root);
    same.app.builder.deck = copied;
    same.app.builder.dirty = true;
    let beside = same.app.builder.extended.clone();
    let mut other = beside.clone().unwrap_or_default();
    other.put("notes", neue_core::json::Element::string("Side the lake"));
    same.app.builder.extended = Some(other);
    same.save();
    assert!(offered(&started(&root, true)).is_some(), "its cards alone are the same");
    same.app.builder.extended = beside;
    same.app.builder.dirty = true;
    same.save();
    assert!(offered(&started(&root, true)).is_none());
    assert!(root.read(MARKER).is_err(), "nothing to say any more");
}

/// Two crashes, and nobody answered in between: the later copy is the one offered, and the first one's note takes nothing from it.
#[test]
fn on_android_the_later_of_two_crashes_is_offered() {
    let (_dir, root) = root();
    left(&root, "Lantern 20261225-101010.ydkx");
    let mut host = started(&root, true);
    let standing = host.standing();
    host.app.builder.name = "Harbour".into();
    host.app.builder.dirty = true;
    host.dispatch(Input::Moved(1.0, 1.0));
    standing.copy();
    click(&mut host, "shell:note-away");
    host.tick();
    let said = offered(&started(&root, true)).expect("offered");
    assert!(said.contains("Harbour 20"), "{said}");
}

/// What a first start and an update ask stands where the offer does: it goes for them, and comes back after.
#[test]
fn on_android_an_offer_stands_aside_for_the_setup_and_the_update() {
    let (_dir, root) = root();
    left(&root, "Lantern 20261225-101010.ydkx");
    let mut host = started(&root, true);
    assert!(offered(&host).is_some());
    neue_pages::start::show(&mut host.app, vec![StartStep::Art], 0);
    host.tick();
    assert!(offered(&host).is_none(), "over the setup's buttons");
    host.app.close_dialog();
    host.tick();
    assert!(offered(&host).is_some(), "it comes back");
    let update = Update { version_name: "9.9.9".into(), release: Release::default(), installer: None };
    neue_pages::updates::offer(&mut host.app, update);
    host.tick();
    assert!(offered(&host).is_none(), "over the update's");
    host.app.close_dialog();
    host.tick();
    assert!(offered(&host).is_some() && root.read(MARKER).is_ok());
}

/// Another program holds the library as the app closes: the change is kept all the same, and soon.
#[test]
fn a_library_that_is_held_neither_loses_a_change_nor_keeps_the_window_open() {
    quick(Duration::from_secs(5), || {
        let (_dir, root) = root();
        let mut host = open(&root);
        host.app.builder.prefs.auto_save = false;
        host.app.builder.deck.main.pop().expect("a card");
        host.app.builder.dirty = true;
        let at = root.file_path(neue_store::check::DATABASE).expect("the library");
        let held = rusqlite::Connection::open(at).expect("opened");
        held.execute_batch("BEGIN EXCLUSIVE").expect("held");
        let began = Instant::now();
        host.closing();
        let took = began.elapsed();
        assert_eq!(root.files("recovered").expect("listed").len(), 1);
        took
    });
}

/// The last move of a duel is in its file as the app closes, and as a phone puts it out of sight, though it is written away from
/// the window.
#[test]
fn a_duels_last_move_is_kept_as_the_app_closes() {
    for closes in [true, false] {
        let (dir, root) = root();
        let mut host = open(&root);
        host.app.builder.away = Some(host.app.waker.clone());
        let main: Vec<i32> = host.app.builder.cards.cards().iter().map(|c| c.id.0).cycle().take(40).collect();
        let seat = SeatSetup { name: "One".into(), main, ..SeatSetup::default() };
        let header = DuelHeader { id: "made-up".into(), seats: vec![seat.clone(), seat], ..DuelHeader::default() };
        let log = host.app.with(|d: &mut Duels, app| {
            d.start(app, &header);
            for _ in 0..30 {
                let lp = DuelAction::Lp(action::Lp { seat: 0, delta: -10, set: None });
                assert!(d.act(app, &[lp], Some(0)));
            }
            DuelCodec::encode(&d.game.as_ref().expect("a duel").record("", None, None, 0)).expect("a log")
        });
        if closes {
            host.closing();
        } else {
            host.out_of_sight();
        }
        let kept = root.read("duel/current.json").expect("kept");
        assert_eq!(String::from_utf8(kept).expect("words"), log);
        drop(dir);
    }
}

/// A page painted in part is painted whole once it rests, and once a minute where something on it never does.
#[test]
fn a_page_painted_in_part_is_painted_whole_once_it_rests() {
    let (_folder, root) = root();
    let mut host = open(&root);
    host.set_window(1920, 1080, 1.0);
    let mut surface = skia_safe::surfaces::raster_n32_premul((1920, 1080)).expect("a surface");
    let mut frame = |host: &mut Host| {
        host.lay_out().expect("a page");
        let boxes = host.changed();
        host.paint_changed(surface.canvas(), boxes.as_deref());
        boxes
    };
    assert_eq!(frame(&mut host), None, "its first is all of it");
    assert!(frame(&mut host).is_some(), "nothing changed");
    // Painted by somebody who does not say, what stands in the window is not known.
    let mut other = skia_safe::surfaces::raster_n32_premul((1920, 1080)).expect("a surface");
    host.lay_out().expect("a page");
    host.paint(other.canvas());
    assert_eq!(frame(&mut host), None);
    assert!(frame(&mut host).is_some());
    host.take_redraw();
    std::thread::sleep(Duration::from_millis(1_600));
    host.tick();
    assert!(host.take_redraw(), "it is asked for");
    assert_eq!(frame(&mut host), None, "and painted whole");
}
