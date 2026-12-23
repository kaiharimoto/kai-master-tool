//! The window's frame hosted as a window hosts it: the settings it changes kept a moment later and found again, the look and
//! the size of the interface laid out with, a passing note that goes by itself, and Back.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::stored::generated::NeueTheme;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::voice::{Heard, Speech};
use neue_pages::shell::PageId;
use neue_profile::DataRoot;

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
    host.set_window(1600, 900, 1.0);
    host
}

fn says(host: &mut Host, words: &str) -> bool {
    host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value == words)
}

fn key(host: &mut Host, key: &'static str, ctrl: bool) {
    assert!(host.dispatch(Input::Key(key, ctrl, false, false)).handled, "{key}");
}

/// The chord that does `action`, pressed; a moment after the last, since one press arriving twice is one (`ActionEcho`).
fn press(host: &mut Host, action: DeskAction) {
    std::thread::sleep(Duration::from_millis(30));
    let chord = neue_core::input::desk_shortcuts::chord_for(action).expect("it has keys");
    assert!(host.dispatch(Input::Key(chord.key, chord.ctrl, chord.shift, chord.alt)).handled, "{chord:?}");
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
    assert_eq!(host.tick(), None);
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
    assert_eq!(decks(), before + 1, "asked for, it is kept");
    assert!(says(&mut host, "Saved \"Untitled Deck\"."));
    // Asked for again with nothing changed since, it still says so.
    host.app.builder.toast = None;
    press(&mut host, DeskAction::Save);
    assert_eq!((decks(), host.app.builder.said()), (before + 1, Some("Saved \"Untitled Deck\".")));
}

#[test]
fn a_scene_keeps_nothing() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let source = builder::Source::Scene(folder.display().to_string());
    let loaded = builder::load(&source).unwrap_or_else(|why| panic!("{why}"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|_| {}));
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
    assert_eq!(stored().events.len(), 1, "a click is written at once");
    host.tick();
    host.keep_settings();
    assert_eq!(host.tick(), None, "nothing is owed");
    let at = host.lay_out().expect("a page").placed.press_at("prep:in:name").expect("the name");
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    host.dispatch(Input::Pressed(x, y, neue_pages::desk::Button::Primary, false));
    host.dispatch(Input::Released(x, y, neue_pages::desk::Button::Primary));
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
    host.tick();
    assert_eq!(stored().events[0].name, "New event!!");
    // And as the window closes.
    host.dispatch(Input::Typed("?"));
    host.keep_settings();
    assert_eq!(stored().events[0].name, "New event!!?");
}

/// What holds the microphone in a window's test: it hears nothing.
struct Deaf;

impl Speech for Deaf {
    fn hears(&self) -> bool {
        true
    }

    fn listen(&mut self, _turn: u64, _hints: &str) {}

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
