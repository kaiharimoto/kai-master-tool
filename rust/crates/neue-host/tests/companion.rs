//! The Duel Companion hosted as a window hosts it: opened from a phone's More and by a shortcut, worked by a finger, its
//! match kept in the preview's folder and found again by another host, its clock's frames, its search, and Back.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::companion::session::RoundInstant;
use neue_core::layout::form_factor::ScreenOrientation;
use neue_core::stored::generated::PrepEvent;
use neue_host::companion::Matches;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::companion::{Ask, Decks, Page};
use neue_pages::desk::Input;
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;
use neue_profile::DataRoot;

/// A phone upright at 2 pixels a dp.
const SIZE: (u32, u32) = (824, 1680);

struct Window {
    host: Host,
    now: Rc<Cell<i64>>,
    time: i64,
}

impl Window {
    /// The preview as a phone opens it on `root`, `now` its clock.
    fn open(root: &Arc<DataRoot>) -> Self {
        Self::fetching(root, None)
    }

    /// The same, its pictures fetched by `pictures`.
    fn fetching(root: &Arc<DataRoot>, pictures: Option<Box<dyn neue_host::Pictures>>) -> Self {
        let now = Rc::new(Cell::new(1_000));
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), pictures, Box::new(|_| {}));
        let clock = Rc::clone(&now);
        host.keep_matches(
            Matches::open(root, || {}),
            Box::new(move || RoundInstant { elapsed: clock.get(), wall: clock.get() }),
            true,
            |_| 0,
        );
        host.app.builder.form = Form::Phone { tall: true };
        // It was told its gestures before: that note is another test's.
        host.app.update_settings(|settings| settings.touch_intro_seen = true);
        host.app.take_unsaved();
        host.set_window(SIZE.0, SIZE.1, 2.0);
        Window { host, now, time: 0 }
    }

    /// A finger's tap in the middle of the box named `name`.
    fn tap(&mut self, name: &str) {
        let laid = self.host.lay_out().expect("a page");
        let targets = laid.placed.targets(name);
        let box_ = targets.iter().find(|(n, _)| n == name).map(|(_, r)| *r);
        let r = box_.or_else(|| laid.placed.press_at(name)).unwrap_or_else(|| panic!("no {name} on the page"));
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.time += 1_000;
        for (phase, after) in [(FingerPhase::Down, 0), (FingerPhase::Up, 40)] {
            self.host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time: self.time + after }));
        }
    }

    /// The menu open drawn up by a finger, as one taller than the window is, to its foot.
    fn draw_up(&mut self) {
        let (x, foot) = (SIZE.0 as f32 / 2.0, SIZE.1 as f32);
        for _ in 0..4 {
            self.time += 1_000;
            for step in 0..=10_i64 {
                let phase = match step {
                    0 => FingerPhase::Down,
                    10 => FingerPhase::Up,
                    _ => FingerPhase::Moved,
                };
                let y = foot * (0.8 - 0.06 * step as f32);
                self.host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time: self.time + step * 16 }));
            }
        }
    }

    fn page(&self) -> Option<Page> {
        self.host.companion.as_ref().map(|c| c.page)
    }

    fn totals(&self) -> (i32, i32) {
        let session = self.host.companion.as_ref().and_then(|c| c.session.as_ref()).expect("a match");
        (session.totals().you, session.totals().opponent)
    }
}

impl Window {
    /// Whether some words on the page say exactly `words`.
    fn says(&mut self, words: &str) -> bool {
        self.host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value == words)
    }

    /// Whether a finger can press the box named `name`.
    fn offers(&mut self, name: &str) -> bool {
        self.host.lay_out().expect("a page").placed.targets(name).iter().any(|(n, _)| n == name)
    }
}

fn root() -> (tempfile::TempDir, Arc<DataRoot>) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    (dir, Arc::new(root))
}

#[test]
fn it_opens_from_more_keeps_its_match_and_back_closes_one_thing_at_a_time() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    assert_eq!(w.host.companion_back(), None, "nothing of its own to close");
    w.tap("action:more");
    w.tap("menu:more:companion");
    assert_eq!((w.page(), w.host.app.menu.is_none()), (Some(Page::Match), true));
    w.tap("c:me:-1000");
    w.tap("c:other:half");
    w.tap("c:undo");
    assert_eq!(w.totals(), (7000, 8000));
    w.tap("c:cards");
    assert!(matches!(&w.host.companion.as_ref().expect("open").decks, Decks::Open(all) if all.len() == 1));
    w.tap("c:card:900000002");
    w.tap("c:words");
    for closed in ["closed the card shown alone", "back to the match", "closed the companion"] {
        assert_eq!(w.host.companion_back(), Some(closed));
    }
    assert_eq!(w.page(), None);
    let deck = w.host.app.builder.deck.total_cards();
    drop(w);

    // Another window, as after the process ended: the same match, opened by the shortcut this time.
    let mut w = Window::open(&root);
    w.host.open_companion();
    assert_eq!((w.totals(), w.host.app.builder.deck.total_cards()), ((7000, 8000), deck));
    w.tap("c:more");
    w.tap("c:pin");
    assert_eq!(w.host.take_asked(), [Ask::Pin]);
    w.host.pinned(true);
    assert!(w.says("Confirm the shortcut when your launcher asks."));
    w.tap("c:look:dark");
    let laid = w.host.lay_out().expect("a page");
    assert_eq!(laid.kit.colors.paper, tokens().colors(Look::Dark, false).paper);
    assert_eq!(w.host.companion_back(), Some("closed the companion's dialog"));
}

/// B1318: a deck another app opened with this one came in under the companion, and nobody saw it.
#[test]
fn what_another_app_opened_is_not_covered_and_the_match_goes_on() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.open_companion();
    w.tap("c:start");
    w.host.uncovers();
    assert_eq!(w.page(), None);
    neue_pages::imports::document(&mut w.host.app, "Marsh.ydk", "#main\n900000001\n");
    w.host.lay_out().expect("the builder");
    w.host.open_companion();
    assert!(w.host.companion.as_ref().and_then(|c| c.session.as_ref()).is_some_and(|s| s.timer.running()));
    w.host.uncovers();
    w.host.uncovers();
}

#[test]
fn the_round_clock_asks_for_a_frame_a_second_and_nothing_else_does() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.open_companion();
    w.host.lay_out();
    assert!(w.host.take_redraw());
    // Paused: nothing to wait for, whatever time passes.
    w.now.set(90_000);
    assert_eq!((w.host.tick(), w.host.take_redraw()), (None, false));
    w.tap("c:start");
    w.host.tick();
    assert!(w.host.take_redraw());
    let next = w.host.tick().expect("the next second").saturating_duration_since(Instant::now());
    assert!(next <= Duration::from_secs(1) && !w.host.take_redraw(), "the same second is drawn once: {next:?}");
    w.now.set(90_400);
    let next = w.host.tick().expect("the rest of it").saturating_duration_since(Instant::now());
    assert!(next <= Duration::from_millis(600) && !w.host.take_redraw());
    w.now.set(91_000);
    w.host.tick();
    assert!(w.host.take_redraw(), "another second");
    // Not looked at, it asks for nothing; looked at again, it shows the time that ran.
    w.host.set_focused(false);
    w.now.set(150_000);
    assert_eq!((w.host.tick(), w.host.take_redraw()), (None, false));
    w.host.set_focused(true);
    w.host.tick();
    assert!(w.host.take_redraw());
    let shown = w.host.lay_out().expect("a page").placed.readings();
    assert!(shown.iter().any(|r| r.value == "49:00"), "a minute of the fifty ran");
    // Standby: the clock runs on, and nothing is drawn.
    w.tap("c:standby");
    w.host.lay_out();
    w.host.take_redraw();
    w.now.set(400_000);
    assert_eq!((w.host.tick(), w.host.take_redraw()), (None, false));
    w.tap("c:wake");
    let shown = w.host.lay_out().expect("a page").placed.readings();
    assert!(shown.iter().any(|r| r.value == "44:50"), "a tap works the time out again");
}

#[test]
fn typing_finds_a_card_and_a_field_of_digits_keeps_what_it_held() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.open_companion();
    w.tap("c:cards");
    w.tap("c:field:search");
    assert!(w.host.companion_typed("lantern", 7, Some((0, 7))));
    let open = w.host.companion.as_ref().expect("open");
    assert_eq!((open.caret, open.composing, open.found.is_none()), (7, Some((0, 7)), true));
    let due = w.host.tick().expect("the search waits");
    std::thread::sleep(due.saturating_duration_since(Instant::now()) + Duration::from_millis(5));
    w.host.tick();
    let found = w.host.companion.as_ref().and_then(|c| c.found.clone()).expect("found");
    assert_eq!((found.0.as_str(), found.1.iter().map(|id| id.0).collect::<Vec<_>>()), ("lantern", vec![900_000_001]));
    w.host.companion_back();
    w.tap("c:life:other");
    w.tap("c:field:amount");
    assert!(w.host.companion_typed("25", 2, None));
    assert!(!w.host.companion_typed("25x", 3, None), "refused, and the input method is told what it holds");
    assert_eq!(w.host.companion.as_ref().expect("open").text(), "25");
    w.tap("c:key:00");
    w.tap("c:apply");
    assert_eq!(w.totals(), (8000, 5500));
}

#[test]
fn the_screens_way_is_the_forms_own_until_it_is_turned_and_then_kept() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    assert_eq!(w.host.orientation(), ScreenOrientation::Portrait);
    w.tap("action:more");
    w.draw_up();
    w.tap("menu:more:rotate");
    assert_eq!((w.host.orientation(), w.host.app.menu.is_none()), (ScreenOrientation::Landscape, true));
    w.host.keep_settings();
    drop(w);
    let mut w = Window::open(&root);
    assert_eq!(w.host.orientation(), ScreenOrientation::Landscape, "kept in the settings");
    w.host.app.builder.prefs.orientation = None;
    w.host.app.builder.form = Form::Tablet;
    assert_eq!(w.host.orientation(), ScreenOrientation::Landscape, "a tablet lies down");
}

/// `MainActivity`'s `presenting`: slides are 16:9, whatever the settings say, but not under the companion.
#[test]
fn a_phone_lies_down_on_present_and_stands_up_after_it() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    let go = |w: &mut Window, page: PageId| {
        w.host.app.go(page, None);
        w.host.dispatch(Input::Tick);
        w.host.orientation()
    };
    assert_eq!(go(&mut w, PageId::Present), ScreenOrientation::Landscape);
    assert_eq!(w.host.app.builder.prefs.orientation, None, "nothing is chosen for the person");
    w.host.open_companion();
    assert_eq!(w.host.orientation(), ScreenOrientation::Portrait);
    w.host.companion_back();
    assert_eq!(w.host.orientation(), ScreenOrientation::Landscape);
    assert_eq!(go(&mut w, PageId::Builder), ScreenOrientation::Portrait);
}

/// `MatchBoardTest.keypadPreviewsBeforeApplyingToTheChosenPlayerAndUndoRestoresBothTotals`.
#[test]
fn the_keypad_previews_before_it_applies_to_the_chosen_player_and_undo_restores_both_totals() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.open_companion();
    w.tap("c:life:other");
    let disabled = |w: &mut Window| {
        w.tap("c:apply");
        w.host.companion.as_ref().expect("open").panel.is_some()
    };
    assert!(disabled(&mut w), "nothing to apply yet");
    for key in ["2", "5", "00"] {
        w.tap(&format!("c:key:{key}"));
    }
    assert!(w.says("8000 \u{2192} 5500 LP"));
    w.tap("c:op:add");
    assert!(w.says("8000 \u{2192} 10500 LP"));
    w.tap("c:op:subtract");
    assert_eq!(w.totals(), (8000, 8000), "nothing changed yet");
    w.tap("c:apply");
    assert_eq!(w.totals(), (8000, 5500));
    w.tap("c:undo");
    assert_eq!(w.totals(), (8000, 8000));
}

/// `MatchBoardTest.phoneFitsItsPrimaryActionsAndCustomTimeRequiresAValidConfirmation`; that its words fit is held by the
/// studio's shots (`neue-pages/tests/companion.rs`).
#[test]
fn a_custom_time_requires_a_valid_confirmation() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.open_companion();
    let timer = |w: &Window| w.host.companion.as_ref().and_then(|c| c.session.as_ref()).expect("a match").timer;
    let fresh = timer(&w);
    w.tap("c:time");
    w.tap("c:field:minutes");
    assert!(w.host.companion_typed("0", 1, None));
    if w.offers("c:save-time") {
        w.tap("c:save-time");
    }
    assert!(w.host.companion.as_ref().expect("open").panel.is_some(), "no minutes is no time");
    assert!(w.host.companion_typed("32", 2, None));
    assert_eq!(timer(&w), fresh, "nothing changed yet");
    w.tap("c:save-time");
    assert!(w.says("32:00"));
    w.tap("c:longer");
    assert!(w.says("33:00"));
    w.tap("c:standby");
    assert_eq!(w.page(), Some(Page::Standby));
    assert_eq!((timer(&w).minutes, timer(&w).extension), (32, 1));
}

/// `CompanionCardsTest.phoneHidesOtherCardsInTheOfflineTextViewAndFindsAnOpponentsCard`: no picture is fetched here, so a
/// card opens on its words.
#[test]
fn a_card_shown_alone_hides_the_others_and_an_opponents_card_is_found() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.open_companion();
    w.tap("c:cards");
    w.tap("c:card:900000002");
    w.host.app.faces.fail(900_000_002);
    w.host.invalidate();
    assert!(w.says("Card image unavailable"));
    assert!(w.says("Made-up Heron") && !w.says("Made-up Kettle"));
    w.tap("c:gallery");
    w.tap("c:field:search");
    assert!(w.host.companion_typed("compass", 7, None));
    let due = w.host.tick().expect("the search waits");
    std::thread::sleep(due.saturating_duration_since(Instant::now()) + Duration::from_millis(5));
    w.host.tick();
    let builder = w.host.app.builder.deck.clone();
    w.tap("c:card:900000004");
    assert!(w.says("Made-up Compass"));
    w.tap("c:done");
    assert_eq!(w.page(), Some(Page::Match));
    assert_eq!(w.host.app.builder.deck, builder, "the builder's deck is its own");
}

/// A fetcher that writes down what is wanted of it.
struct Wants(Rc<std::cell::RefCell<Vec<i32>>>);

impl neue_host::Pictures for Wants {
    fn may_ask(&self, _url: &str) -> bool {
        true
    }
    fn want(&mut self, cards: Vec<(i32, String)>) {
        *self.0.borrow_mut() = cards.into_iter().map(|(passcode, _)| passcode).collect();
    }
}

/// The whole original of the card shown alone waits for a network that costs nothing (`Platform.onUnmeteredNetwork`); its
/// small render does not.
#[test]
fn a_whole_original_waits_for_a_network_that_costs_nothing() {
    let (_dir, root) = root();
    let wanted = Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut w = Window::fetching(&root, Some(Box::new(Wants(Rc::clone(&wanted)))));
    let mut cards = w.host.app.builder.cards.cards().to_vec();
    for card in &mut cards {
        card.image_url_small = Some("https://pictures.invalid/small.jpg".into());
        card.image_url = Some("https://pictures.invalid/whole.jpg".into());
    }
    w.host.app.builder.cards = Arc::new(neue_core::search::card_index::CardIndex::build(cards));
    w.host.app.unmetered = || false;
    w.host.open_companion();
    w.tap("c:cards");
    w.tap("c:card:900000002");
    let whole = neue_pages::faces::whole(900_000_002);
    w.host.lay_out();
    assert!(wanted.borrow().contains(&900_000_002) && !wanted.borrow().contains(&whole), "{:?}", wanted.borrow());
    w.host.app.unmetered = || true;
    w.host.invalidate();
    w.host.lay_out();
    assert!(!wanted.borrow().contains(&whole), "the system is asked each half minute, not each frame");
    w.host.app.time += 30_000;
    w.host.invalidate();
    w.host.lay_out();
    assert!(wanted.borrow().contains(&whole), "{:?}", wanted.borrow());
}

/// The round's time stands beside the round on Prep's day by the companion's own clock; a second there is a frame there and
/// nowhere else; and its end is said once, to somebody who was away from it as well.
#[test]
fn the_round_s_time_is_on_prep_s_day_and_its_end_is_said_once() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    // Ai's own face asks for steps of its own.
    neue_pages::ai::face::hold_still(&mut window.host.app, true);
    window.host.app.with(|prep: &mut Prep, app| {
        prep.new_event(app);
        let event = prep.active().expect("an event").clone();
        prep.put_event(app, PrepEvent { date: prep.today(), ..event }, true, false);
        prep.tab = Tab::Day;
    });
    window.tap("shell:go:prep");
    let _ = window.host.tick();
    assert!(window.says("Round 1"));
    window.host.open_companion();
    window.tap("c:start");
    window.tap("c:close");
    let wakes = |window: &mut Window| {
        let next = window.host.tick();
        next.map(|at| at.saturating_duration_since(Instant::now()))
    };
    window.now.set(window.now.get() + 61_000);
    assert!(wakes(&mut window).is_some_and(|wait| wait <= Duration::from_secs(1)), "the next second is looked for");
    assert!(window.says("Round 1 \u{b7} 48:59"));
    // Elsewhere no second is waited for.
    window.tap("shell:go:builder");
    for _ in 0..3 {
        let _ = window.host.tick();
        let _ = window.host.lay_out();
    }
    window.host.take_redraw();
    window.now.set(window.now.get() + 2_000);
    let _ = window.host.tick();
    assert!(wakes(&mut window).is_none_or(|wait| wait > Duration::from_secs(5)), "nor a second it wakes for");
    assert!(!window.host.take_redraw(), "another second is no frame of the builder's");
    // Put away in a pocket, the end is said as it is taken out.
    window.host.set_focused(false);
    window.now.set(window.now.get() + 50 * 60_000);
    let _ = window.host.tick();
    let over = "The round's time is over";
    assert!(!window.says(over));
    window.host.set_focused(true);
    let _ = window.host.tick();
    assert!(window.says(over));
    window.host.app.notes = neue_pages::shell::Notes::default();
    window.host.invalidate();
    window.now.set(window.now.get() + 5_000);
    let _ = window.host.tick();
    assert!(!window.says(over), "once");
    window.tap("shell:go:prep");
    let _ = window.host.tick();
    assert!(window.says("Round 1 \u{b7} \u{2212}01:08"));
}

/// A judge reads the decklist shown alone, and the screen does not go to sleep under it.
#[test]
fn the_screen_stays_on_while_the_decklist_is_shown_alone() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    neue_pages::library::save_builder(&mut window.host.app).expect("the deck is saved");
    window.host.app.with(|prep: &mut Prep, app| {
        prep.new_event(app);
        prep.tab = Tab::Decklist;
    });
    window.tap("shell:go:prep");
    let _ = window.host.tick();
    assert!(!window.host.keeps_screen_on());
    window.tap("prep:list-alone");
    assert!(window.host.keeps_screen_on());
    window.tap("prep:list-close");
    assert!(!window.host.keeps_screen_on());
}

/// A desk's window beside another shows the time, and says the round's end when it is looked at: its note is gone in a moment.
#[test]
fn a_desk_says_the_round_s_end_to_somebody() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    window.host.open_companion();
    window.tap("c:start");
    window.tap("c:close");
    window.host.app.builder.form = Form::Desk;
    let _ = window.host.tick();
    window.host.set_focused(false);
    window.now.set(window.now.get() + 51 * 60_000);
    let _ = window.host.tick();
    assert!(!window.says("The round's time is over"));
    window.host.set_focused(true);
    let _ = window.host.tick();
    assert!(window.says("The round's time is over"));
}

const PUT_AWAY: &str = "The last match is put away. Undo brings it back.";

/// Once a match may be over (its time is up, or a player is at nothing) the next is one press away, and Undo brings the last one back, clock and
/// all, until something is done in the new one.
#[test]
fn the_next_match_is_one_press_once_the_last_is_over_and_undo_brings_that_back() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.open_companion();
    assert!(!w.says("Next match"), "nothing is over");
    w.tap("c:start");
    w.tap("c:me:-1000");
    for _ in 0..8 {
        w.tap("c:other:-1000");
    }
    assert_eq!(w.totals(), (7000, 0));
    assert!(w.says("Next match"), "a player at nothing");
    w.tap("c:undo");
    assert!(!w.says("Next match"));
    w.now.set(w.now.get() + 51 * 60_000);
    let _ = w.host.tick();
    assert!(w.says("Over time") && w.says("Next match"));
    w.tap("c:next-match");
    let fresh = |w: &Window| w.host.companion.as_ref().expect("open").session.as_ref().expect("a match").timer.fresh();
    assert_eq!((w.totals(), fresh(&w)), ((8000, 8000), true));
    assert!(w.says(PUT_AWAY) && !w.says("Next match"));
    // Also after it was closed and opened again.
    w.tap("c:close");
    w.host.open_companion();
    w.tap("c:undo");
    assert_eq!((w.totals(), w.says("Over time")), ((7000, 1000), true));
    w.tap("c:next-match");
    w.tap("c:me:-500");
    w.tap("c:undo");
    w.tap("c:start");
    assert_eq!((w.totals(), w.says(PUT_AWAY)), ((8000, 8000), false));
    w.now.set(w.now.get() + 3_000);
    w.tap("c:start");
    assert!(!w.host.companion.as_ref().expect("open").goes_back(), "the clock has run: this match goes on");
}

/// A round logged on Prep is over: a match whose time was up is not what the companion opens on next. Any other may be the next round's by
/// then, so it stays, with the next match a press away.
#[test]
fn a_round_that_was_logged_is_not_the_match_that_opens_next() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.open_companion();
    w.tap("c:start");
    w.tap("c:me:-1000");
    w.tap("c:close");
    let logs = |w: &mut Window| {
        w.host.app.with(|prep: &mut Prep, app| {
            if prep.active().is_none() {
                prep.new_event(app);
                let event = prep.active().expect("an event").clone();
                prep.put_event(app, PrepEvent { date: prep.today(), ..event }, true, false);
            }
            prep.tab = Tab::Day;
        });
        w.tap("shell:go:prep");
        let _ = w.host.tick();
        w.tap("prep:round:0");
        let _ = w.host.tick();
    };
    logs(&mut w);
    w.host.open_companion();
    assert_eq!((w.totals(), w.says("Next match")), ((7000, 8000), true), "its clock runs: it is asked of the person");
    w.tap("c:close");
    w.now.set(w.now.get() + 51 * 60_000);
    logs(&mut w);
    w.host.open_companion();
    assert_eq!((w.totals(), w.says(PUT_AWAY)), ((8000, 8000), true));
    drop(w);
    // The app ended meanwhile: the match put away is not the one that opens.
    let mut w = Window::open(&root);
    w.host.open_companion();
    assert_eq!((w.totals(), w.says(PUT_AWAY)), ((8000, 8000), false));
}

/// Three matches of one evening: the second's clock runs as the first is written down on Prep, and the third is kept without a clock.
#[test]
fn three_matches_of_one_evening() {
    let (_dir, root) = root();
    let mut w = Window::open(&root);
    w.host.app.with(|prep: &mut Prep, app| {
        prep.new_event(app);
        let event = prep.active().expect("an event").clone();
        prep.put_event(app, PrepEvent { date: prep.today(), ..event }, true, false);
    });
    let logs = |w: &mut Window| {
        w.tap("c:close");
        w.host.app.with(|prep: &mut Prep, _| prep.tab = Tab::Day);
        w.tap("shell:go:prep");
        let _ = w.host.tick();
        w.tap("prep:round:0");
        let _ = w.host.tick();
        w.host.open_companion();
    };
    let goes = |w: &mut Window, minutes: i64| {
        w.now.set(w.now.get() + minutes * 60_000);
        let _ = w.host.tick();
    };
    w.host.open_companion();
    // The first: a duel each way, then the last one won, with time left.
    w.tap("c:start");
    for _ in 0..8 {
        w.tap("c:other:-1000");
    }
    w.tap("c:next-game");
    w.tap("c:begin-game");
    goes(&mut w, 30);
    for _ in 0..8 {
        w.tap("c:other:-1000");
    }
    assert!(w.says("Next match"));
    w.tap("c:next-match");
    // The second has begun, and only now the first is written down.
    w.tap("c:start");
    w.tap("c:me:-1000");
    goes(&mut w, 2);
    logs(&mut w);
    assert_eq!(w.totals(), (7000, 8000), "the match in play stays");
    w.tap("c:me:-1000");
    // Pressed by mistake, and back.
    w.tap("c:next-match");
    assert_eq!(w.totals(), (8000, 8000));
    w.tap("c:undo");
    assert_eq!(w.totals(), (6000, 8000));
    goes(&mut w, 50);
    assert!(w.says("Next match"), "its time is up");
    w.tap("c:next-match");
    // The third is played without its clock: life points alone.
    w.tap("c:me:-1000");
    w.tap("c:other:-1000");
    logs(&mut w);
    assert_eq!(
        (w.totals(), w.says("Next match")),
        ((7000, 7000), true),
        "a match in play is not put away, and the next is offered"
    );
    // The same with a clock that a judge has stopped.
    w.tap("c:start");
    goes(&mut w, 5);
    w.tap("c:start");
    logs(&mut w);
    drop(w);
    let mut w = Window::open(&root);
    w.host.open_companion();
    assert_eq!(w.totals(), (7000, 7000), "and the app's end takes nothing of it");
}
