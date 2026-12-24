//! The phone's preview beside the desk's window: one deck and one set of settings in both, a page and hands of each one's own,
//! and nothing left of it once it is closed.

use std::path::PathBuf;

use neue_core::model::deck::DeckSection;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::{Button, Input};
use neue_pages::phone_preview::Viewport;
use neue_pages::shell::PageId;
use neue_profile::DataRoot;

struct Desk {
    host: Host,
    _dir: tempfile::TempDir,
}

fn desk() -> Desk {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    let mut host =
        Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|why| panic!("{why}")));
    host.set_window(1_920, 1_080, 1.0);
    host.lay_out();
    Desk { host, _dir: dir }
}

/// The preview opened, and a frame of it drawn.
fn opened() -> Desk {
    let mut desk = desk();
    desk.host.app.preview = Some(Viewport::default());
    assert_eq!(desk.host.follow_preview(), Some(Viewport::default()));
    sized(&mut desk.host, Viewport::default());
    desk
}

fn sized(host: &mut Host, view: Viewport) {
    let (width, height) = view.size();
    host.in_preview(|phone| {
        phone.set_window(u32::from(width), u32::from(height), 1.0);
        assert!(phone.lay_out().is_some());
    });
}

fn press(host: &mut Host, name: &str) {
    let placed = &host.lay_out().expect("a page").placed;
    let r = placed.press_at(name).unwrap_or_else(|| panic!("nothing called {name}"));
    let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    host.dispatch(Input::Moved(x, y));
    host.dispatch(Input::Pressed(x, y, Button::Primary, false));
    host.dispatch(Input::Released(x, y, Button::Primary));
}

fn says(host: &mut Host, words: &str) -> bool {
    host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value == words)
}

fn taken(host: &mut Host) -> (bool, Option<bool>) {
    let own = host.take_redraw();
    (own, host.in_preview(Host::take_redraw))
}

#[test]
fn it_is_opened_turned_and_closed_from_settings() {
    let mut desk = desk();
    let host = &mut desk.host;
    host.app.go(PageId::Settings, None);
    host.dispatch(Input::Tick);
    let find = |host: &mut Host, name: &str| host.lay_out().expect("a page").placed.press_at(name).is_some();
    let topic = SettingsTopic::Diagnostics;
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    press(host, &format!("settings:family:{}", topic.family().ordinal()));
    press(host, &format!("settings:topic:{place}"));
    assert!(find(host, "settings:phone") && !find(host, "settings:phone-turned"));
    press(host, "settings:phone");
    assert_eq!(host.follow_preview(), Some(Viewport::default()));
    sized(host, Viewport::default());
    press(host, "settings:phone-turned");
    let lying = Viewport::default().rotated();
    assert_eq!(host.follow_preview(), Some(lying));
    sized(host, lying);
    assert_eq!(host.in_preview(|phone| phone.app.builder.form), Some(Form::Phone { tall: false }));
    assert_eq!(host.app.builder.form, Form::Desk);
    press(host, "settings:phone");
    assert_eq!(host.follow_preview(), None);
    assert_eq!(host.in_preview(|_| ()), None);
}

#[test]
fn the_preview_has_no_preview_of_its_own() {
    let mut desk = opened();
    let there = desk.host.in_preview(|phone| {
        phone.app.go(PageId::Settings, None);
        phone.dispatch(Input::Tick);
        assert!(phone.app.previewing());
        let placed = &phone.lay_out().expect("a page").placed;
        placed.press_at("settings:phone").is_some()
    });
    assert_eq!(there, Some(false));
}

/// A main window that is minimised or covered leaves the preview drawn, and the other way round.
#[test]
fn a_window_nobody_can_see_is_the_only_one_that_is_not_drawn() {
    let mut desk = opened();
    let host = &mut desk.host;
    host.set_hidden(true);
    host.invalidate();
    assert_eq!(taken(host), (false, Some(true)));
    host.set_hidden(false);
    host.in_preview(|phone| phone.set_hidden(true));
    host.invalidate();
    assert_eq!(taken(host), (true, Some(false)));
    host.in_preview(|phone| phone.set_hidden(false));
    assert_eq!(taken(host), (false, Some(true)), "what changed meanwhile is owed");
}

#[test]
fn what_moves_by_itself_goes_on_until_neither_window_can_be_seen() {
    let mut desk = opened();
    let host = &mut desk.host;
    let awake = |host: &Host| host.app.ambient.awake(host.now());
    host.dispatch(Input::Moved(5.0, 5.0));
    host.in_preview(|phone| phone.set_hidden(true));
    assert!(awake(host), "the main window is there");
    host.set_hidden(true);
    assert!(!awake(host));
    host.in_preview(|phone| phone.set_hidden(false));
    assert!(awake(host), "the preview is back");
    host.app.preview = None;
    host.follow_preview();
    assert!(!awake(host), "closed, it leaves nobody who sees the other");
}

#[test]
fn a_press_in_either_window_is_seen_in_both() {
    let mut desk = opened();
    let host = &mut desk.host;
    taken(host);
    let before = host.app.builder.deck.main.len();
    let id = host.app.builder.deck.main[0];
    host.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, 0));
    host.dispatch(Input::Key("delete", false, false, false));
    assert_eq!(taken(host), (true, Some(true)), "both are drawn again");
    host.in_preview(|phone| {
        assert_eq!(phone.app.builder.deck.main.len(), before - 1);
        phone.dispatch(Input::Key("z", true, false, false));
        assert_eq!(phone.app.builder.deck.main.len(), before);
    });
    assert_eq!(host.app.builder.deck.main.len(), before);
    assert_eq!(taken(host), (true, Some(true)));
    // The look, as every setting, is one.
    let look = host.app.look();
    std::thread::sleep(std::time::Duration::from_millis(30));
    host.in_preview(|phone| phone.app.toggle_theme());
    assert_ne!(host.app.look(), look);
}

#[test]
fn each_window_has_a_page_a_choice_and_things_open_of_its_own() {
    let mut desk = opened();
    let host = &mut desk.host;
    let id = host.app.builder.deck.main[0];
    host.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, 0));
    host.app.go(PageId::Decks, None);
    host.dispatch(Input::Tick);
    host.dispatch(Input::Key("k", true, false, false));
    assert!(host.app.palette.is_some());
    host.in_preview(|phone| {
        assert_eq!((phone.shell.page(), phone.app.builder.selection), (PageId::Builder, None));
        assert!(phone.app.palette.is_none() && phone.app.menu.is_none());
        phone.app.note("Said on the phone");
        assert!(says(phone, "Said on the phone"));
    });
    assert!(!says(host, "Said on the phone"));
    assert_eq!(host.shell.page(), PageId::Decks);
}

#[test]
fn an_edit_on_the_phone_is_saved_by_the_app_and_the_settings_kept_once() {
    let mut desk = opened();
    let host = &mut desk.host;
    host.tick();
    host.in_preview(|phone| {
        let card = phone.app.builder.cards.cards()[5].clone();
        phone.app.builder.deck.side.pop();
        phone.app.builder.selection = Some(Selection::InDeck(card.id, DeckSection::Main, 0));
        phone.dispatch(Input::Key("delete", false, false, false));
    });
    assert!(host.app.builder.dirty);
    assert!(host.tick().is_some(), "a save is owed, by the one app there is");
    host.save();
    assert!(!host.app.builder.dirty);
}

#[test]
fn closing_it_leaves_nothing_held() {
    let mut desk = opened();
    let host = &mut desk.host;
    let before = host.app.builder.deck.clone();
    let lines = |host: &Host| host.app.dialog_open();
    host.in_preview(|phone| {
        let placed = &phone.lay_out().expect("a page").placed;
        let (_, r) = placed.targets("card:main:0").into_iter().next().expect("a card");
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        phone.dispatch(Input::Moved(x, y));
        phone.dispatch(Input::Pressed(x, y, Button::Primary, false));
        phone.dispatch(Input::Moved(x + 60.0, y));
        assert!(phone.app.builder.carry.is_some(), "a card is in its air");
        phone.dispatch(Input::Key("f", true, true, false));
        phone.dispatch(Input::Tick);
    });
    host.app.preview = None;
    assert_eq!(host.follow_preview(), None);
    assert_eq!(host.follow_preview(), None);
    assert!(host.app.builder.carry.is_none() && !lines(host) && !host.app.previewing());
    assert_eq!((&host.app.builder.deck, host.app.builder.form), (&before, Form::Desk));
    assert!(host.lay_out().is_some());
    host.tick();
    host.app.preview = Some(Viewport::default());
    host.follow_preview();
    sized(host, Viewport::default());
    host.in_preview(|phone| {
        assert!(!phone.app.dialog_open() && phone.app.builder.carry.is_none(), "the next one opens as the first did");
    });
}

#[test]
fn at_rest_neither_window_asks_for_a_frame() {
    let mut desk = opened();
    let host = &mut desk.host;
    host.tick();
    taken(host);
    let wake = host.tick();
    assert_eq!(taken(host), (false, Some(false)), "{wake:?}");
}

#[test]
fn a_range_cleared_on_the_phone_leaves_nothing_in_the_desk_s_fields() {
    use neue_core::search::card_filter::CardFilter;
    let mut desk = opened();
    let host = &mut desk.host;
    host.app.builder.prefs.filters_open = true;
    host.app.scrolls.insert("scroll:pool-filters".into(), 1_000.0);
    host.invalidate();
    press(host, "pool:filter:atk:low");
    host.dispatch(Input::Typed("1500"));
    host.dispatch(Input::Key("enter", false, false, false));
    assert_eq!(host.app.builder.filter.atk_range, Some(1500..=99_999));
    host.in_preview(|phone| phone.app.builder.set_filter(CardFilter::NONE));
    host.invalidate();
    press(host, "pool:filter:atk:high");
    host.dispatch(Input::Typed("9"));
    assert_eq!(host.app.builder.filter.atk_range, Some(0..=9));
}
