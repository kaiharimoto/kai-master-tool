//! The Shootout page pressed as a window presses it, over the made-up web and the studio's own answers
//! ([`common::shootout`]): a session by keys, clicks and a finger, what it keeps, what the results say and open, card against
//! card, and what of Ai needs none (`ShootoutPage.kt`, `ShootoutResultsView.kt`, `ShootoutVersusView.kt`,
//! `ShootoutTeachViews.kt`, `ShootoutTrustView.kt`, `ShootoutReadingView.kt`). A rating moves by answers alone: every other
//! press is held to that.

use neue_pages_common as common;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};

use common::shootout::{self as made_up, Ask};
use common::window::Window;
use neue_core::ai::code::{code_package, code_tools};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin::random::Random;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;
use neue_core::shootout::bench::shootout_reasons::TrialMarks;
use neue_core::shootout::bench::shootout_results::Behind;
use neue_core::shootout::model::trial::{Answer, Stratum};
use neue_core::shootout::store::shootout_log::{self, AI, LEFT, PERSON, RIGHT, ShootoutLog, StoredTrial};
use neue_core::shootout::store::{shootout_paths, shootout_priors};
use neue_core::siding::deck_siding::Turn;
use neue_core::stored::generated::{AiConnection, TierCeiling};
use neue_kit::kit::Role;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages;
use neue_pages::shell::PageId;
use neue_pages::shootout::versus::Phase;
use neue_pages::shootout::{Shootouts, View};
use neue_pages::webs::Webs;

/// A clock a test turns by hand; each test has its own thread, and so its own.
fn began() -> i64 {
    1_797_975_000_000
}

fn s(window: &Window) -> &Shootouts {
    window.hands.app.held::<Shootouts>().expect("Shootout")
}

/// What the threads were asked for waited for, and the window laid out again.
fn wait(window: &mut Window) {
    window.hands.app.with(|s: &mut Shootouts, app| s.settle(app));
    window.settled();
}

/// A key as this computer's own keyboard has it: a Mac shows signs where the others say names.
fn keyed(name: &'static str, mac: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { mac } else { name }
}

/// The page on the web's starred deck, against its `against`-th deck or alone.
fn on(mut window: Window, against: Option<usize>) -> Window {
    let ids = window.ids();
    window.hands.app.with(|s: &mut Shootouts, app| {
        s.clock = began;
        s.prepare(app, Some(ids[0].clone()), against.map(|at| ids[at].clone()));
    });
    window.go(PageId::Shootout);
    wait(&mut window);
    window
}

fn desk(against: Option<usize>) -> Window {
    on(Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder), against)
}

fn phone(against: Option<usize>) -> Window {
    on(Window::over(Form::Phone { tall: true }, (1080, 2400), 2.625, PageId::Builder), against)
}

/// The same with the studio's answers given, on the view asked for.
fn judged(mut window: Window, against: Option<usize>, ask: &Ask) -> Window {
    let ids = window.ids();
    made_up::demo(&mut window.hands.app, &ids[0], against.map(|at| ids[at].as_str()), ask);
    window.go(PageId::Shootout);
    window
}

fn results(answers: usize) -> Window {
    let window = Window::over(Form::Desk, (1920, 6000), 1.0, PageId::Builder);
    judged(window, Some(1), &Ask { why: Some("reasons".into()), ..Ask::of(answers, View::Results) })
}

fn log(window: &Window) -> ShootoutLog {
    s(window).log.clone().expect("a log")
}

fn data(window: &Window, path: &str) -> PathBuf {
    window.dir.path().join("data").join(path)
}

/// The file the deck's hands against `against` are kept in.
fn file(window: &Window, against: Option<usize>) -> PathBuf {
    let ids = window.ids();
    data(window, &shootout_paths::file(&ids[0], against.map(|at| ids[at].as_str())))
}

fn kept(window: &Window, against: Option<usize>) -> ShootoutLog {
    let text = fs::read_to_string(file(window, against)).expect("the hands kept");
    shootout_log::decode(Some(&text)).expect("a log")
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:#?}", window.said());
}

fn never(window: &Window, words: &str) {
    assert!(!window.mentions(words), "{words:?} is in {:#?}", window.said());
}

fn note(window: &Window) -> String {
    window.hands.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default()
}

fn key(window: &mut Window, name: &str) {
    window.key(name);
    wait(window);
}

fn press(window: &mut Window, name: &str) {
    window.click(name);
    wait(window);
}

fn run(window: &mut Window, action: DeskAction) {
    window.hands.app.run(action);
    window.settled();
    wait(window);
}

/// What on the page is called `prefix` and something, in the page's order.
fn called(window: &Window, prefix: &str) -> Vec<String> {
    let presses = window.hands.page.presses();
    let mut out: Vec<String> = Vec::new();
    for (press, _) in presses {
        if press.name.starts_with(prefix) && !out.contains(&press.name) {
            out.push(press.name.clone());
        }
    }
    out
}

/// Every number of the results, and what they were read from: what no reason, view or window may change.
fn numbers(window: &Window) -> String {
    let r = s(window).results.as_ref().expect("results");
    format!("{:?} {:?} {:?} {:?} {:?} {:?}", r.cards, r.pairs, r.win_rates, r.settled, r.patterns, r.plans)
}

// ---- before a session ------------------------------------------------------------------------------------------------

#[test]
fn a_builder_s_deck_that_was_never_saved_is_saved_from_the_page() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.go(PageId::Shootout);
    window.is_set(&[("T", "Nothing to deal yet."), ("tm", "Save the deck")]);
    says(&window, "Save this deck to run a Shootout: its trials are kept with it.");
    says(&window, "The deck alone · 0 hands judged");
    press(&mut window, "shootout:save");
    assert!(window.hands.app.builder.deck_id.is_some());
    says(&window, "Which hands");
    says(&window, "A hand looks like this");
    never(&window, "Save the deck");
    // The hand is the first situation's, dealt as a shuffle would, the same each visit.
    let sample = s(&window).stand.as_ref().expect("a deck").sample.clone();
    assert_eq!(sample.len(), 5);
    assert_eq!(called(&window, "shootout:still:").len(), 5);
    window.click("shootout:still:0");
    assert_eq!(s(&window).judged(), 0, "a still answer answers nothing");
    window.go(PageId::Builder);
    window.go(PageId::Shootout);
    wait(&mut window);
    assert_eq!(s(&window).stand.as_ref().expect("a deck").sample, sample);
}

#[test]
fn a_target_is_chosen_from_the_web_and_each_keeps_its_own_hands() {
    let mut window = desk(None);
    says(&window, "Lantern Parade · The deck alone · 0 hands judged");
    window.click("shootout:opponent");
    let names = window.names();
    let mut want = vec!["The deck alone".to_string()];
    want.extend(names[1..].iter().map(|name| format!("Against {name}")));
    assert_eq!((window.menu(), window.chosen()), (want, vec!["The deck alone".to_string()]));
    let row = format!("menu:shootoutopponent:{}", window.ids()[1]);
    press(&mut window, &row);
    says(&window, &format!("Lantern Parade · Against {} · 0 hands judged", names[1]));
    window.is_set(&[("T", &format!("Against {}", names[1]))]);
    says(&window, "You are shown your hand and theirs, which game and who goes first");
    // Another deck starts on its own.
    window.click("shootout:deck");
    let row = format!("menu:shootoutdeck:{}", window.ids()[1]);
    press(&mut window, &row);
    says(&window, &format!("{} · The deck alone · 0 hands judged", names[1]));
    assert_eq!(s(&window).opponent_id, None);
}

#[test]
fn the_builder_s_own_deck_is_followed_and_not_fixed() {
    let mut window = desk(None);
    let ids = window.ids();
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[1]));
    window.settled();
    window.click("shootout:deck");
    let row = format!("menu:shootoutdeck:{}", ids[1]);
    press(&mut window, &row);
    assert_eq!(s(&window).deck_id, None);
    says(&window, &window.names()[1].clone());
    // Another deck opened in the builder is the page's then.
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[2]));
    window.settled();
    wait(&mut window);
    says(&window, &format!("{} · The deck alone", window.names()[2]));
}

/// B127: with no deck chosen by hand what is read is the builder's, and everything that goes by the deck goes by it.
#[test]
fn the_builder_s_deck_is_a_deck_too_though_nobody_chose_it() {
    let mut window = desk(None);
    let ids = window.ids();
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
    window.settled();
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, None, Some(ids[1].clone())));
    wait(&mut window);
    assert_eq!((s(&window).deck_id.as_ref(), s(&window).read_deck()), (None, Some(&*ids[0])));
    window.key("enter");
    wait(&mut window);
    window.key("4");
    wait(&mut window);
    window.hands.app.with(|s: &mut Shootouts, app| {
        s.stop();
        s.settle(app);
    });
    window.settled();
    assert!(s(&window).rates(&ids[0], &ids[1]).is_some(), "the event's rows");
    assert!(s(&window).results_of(&ids[0], &ids[1]).is_some(), "Siding's board");
    assert!(s(&window).can_side(), "Side it out");
    let card = s(&window).canonical(s(&window).input.as_ref().expect("read").deck.main[0].0);
    window.hands.app.with(|s: &mut Shootouts, app| s.try_in_builder(app, card));
    assert!(window.hands.app.builder.selection.is_some(), "Try +1");
    window.go(PageId::Builder);
    says(&window, "Shootout against Marsh Choir");
    window.go(PageId::Shootout);
    window.hands.app.with(|s: &mut Shootouts, app| s.side_out(app, card, true));
    let webs = window.hands.app.held::<Webs>().expect("webs");
    assert_eq!(webs.siding_out.map(|(turn, _)| turn), Some(Turn::First));
}

/// B128: a deck chosen by hand is read again when its cards have changed, and not when nothing has.
#[test]
fn a_chosen_deck_is_read_again_when_it_has_changed() {
    let mut window = results(12);
    let ids = window.ids();
    assert_eq!(s(&window).deck_id.as_ref(), Some(&ids[0]));
    window.go(PageId::Builder);
    window.go(PageId::Shootout);
    wait(&mut window);
    assert!(s(&window).results.is_some(), "nothing changed, and nothing is read or put away");
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
    window.settled();
    window.go(PageId::Builder);
    let deck = &mut window.hands.app.builder.deck;
    let gone = deck.main.remove(0);
    let next = deck.clone();
    neue_pages::library::save_builder(&mut window.hands.app).expect("saved");
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[2]));
    window.settled();
    window.go(PageId::Shootout);
    for _ in 0..3 {
        wait(&mut window);
    }
    assert_eq!(s(&window).input.as_ref().map(|input| &input.deck), Some(&next), "without {gone:?}");
    assert!(s(&window).results.is_some(), "and its results are read again");
    assert_eq!((s(&window).deck_id.as_ref(), s(&window).problem.as_ref()), (Some(&ids[0]), None));
}

/// B1080: a deck opened in the builder while hands are dealt. What was dealt, and its results, keep the deck they are of, on the
/// page's own button too; back on the setup the page is the other deck's, as its button says.
#[test]
fn a_deck_opened_while_hands_are_dealt_is_the_page_s_once_it_is_on_its_setup() {
    for compares in [false, true] {
        let mut window = desk(None);
        let ids = window.ids();
        window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[1]));
        window.settled();
        window.click("shootout:deck");
        press(&mut window, &format!("menu:shootoutdeck:{}", ids[1]));
        if compares {
            press(&mut window, "shootout:compare");
            let card = called(&window, "versus:card:")[3].clone();
            window.click(&card);
            window.click("versus:substitute");
            let side = called(&window, "chooser:take:")[0].clone();
            window.click(&side);
            key(&mut window, "enter");
        } else {
            press(&mut window, "shootout:begin");
        }
        key(&mut window, "4");
        window.go(PageId::Builder);
        window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[2]));
        window.settled();
        window.go(PageId::Shootout);
        wait(&mut window);
        assert!(if compares { s(&window).compares() } else { s(&window).running() }, "nothing under its feet");
        // Stopped: the results, of the deck they were judged with.
        key(&mut window, "escape");
        assert!(!s(&window).running() && !s(&window).compares() && !s(&window).on_setup());
        assert_eq!(s(&window).read_deck(), Some(&*ids[1]));
        assert_eq!(s(&window).deck_named(&window.hands.app), Some(&*ids[1]));
        window.click("shootout:deck");
        let decks = &window.hands.app.menu.as_ref().expect("the decks").rows;
        let marked: Vec<_> = decks.iter().filter(|row| row.entry.chosen).map(|row| &*row.key).collect();
        assert_eq!(marked, [&*ids[1]], "compares {compares}");
        window.key("escape");
        // Back: the builder's.
        key(&mut window, "escape");
        wait(&mut window);
        assert!(s(&window).on_setup(), "compares {compares}");
        assert_eq!(s(&window).read_deck(), Some(&*ids[2]), "compares {compares}");
        assert_eq!(s(&window).deck_named(&window.hands.app), Some(&*ids[2]));
        assert!(s(&window).results.is_none() && s(&window).problem.is_none());
        // The hands judged are in the first deck's file and not in the other's.
        if !compares {
            let path = |id: &str| data(&window, &shootout_paths::file(id, None));
            assert!(path(&ids[1]).exists() && !path(&ids[2]).exists());
        }
    }
}

/// The deck is given another name on the builder while its hands are judged, and the page's heading goes by it.
#[test]
fn a_session_goes_by_the_decks_name_of_today() {
    let mut window = desk(None);
    let ids = window.ids();
    press(&mut window, "shootout:begin");
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
    window.hands.app.builder.name = "Reed Lantern".into();
    window.hands.app.builder.dirty = true;
    neue_pages::library::save_builder(&mut window.hands.app).expect("kept");
    neue_pages::webs::reread(&mut window.hands.app);
    window.go(PageId::Shootout);
    wait(&mut window);
    assert!(s(&window).running(), "nothing under its feet");
    assert!(window.mentions("Reed Lantern \u{b7} The deck alone"), "{:?}", window.said());
}

/// A new deck on the builder that was never saved has no hands, and the page goes by no other deck's name meanwhile.
#[test]
fn a_page_with_no_deck_names_none() {
    let mut window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let ids = window.ids();
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[1]));
    window.go(PageId::Shootout);
    wait(&mut window);
    let name = window.deck(&ids[1]).entry.name;
    assert!(window.mentions(&format!("{name} \u{b7} The deck alone")), "{:?}", window.said());
    window.hands.app.builder.deck_id = None;
    window.go(PageId::Builder);
    window.go(PageId::Shootout);
    wait(&mut window);
    assert!(window.mentions("No deck \u{b7} The deck alone"), "{:?}", window.said());
    assert!(!window.mentions(&name), "{:?}", window.said());
}

/// Opened before the pool was read, as on a first run: an artwork is its own card then, and one with the others after, on the page
/// as it stands and when it is come back to.
#[test]
fn a_deck_is_read_again_once_the_pool_is_there() {
    for stays in [true, false] {
        let mut window = results(12);
        let ours = s(&window).input.as_ref().expect("read").deck.main.clone();
        let other = *ours.iter().find(|id| **id != ours[0]).expect("another card");
        assert_eq!(s(&window).canonical(other.0), other.0);
        if !stays {
            window.go(PageId::Builder);
        }
        let mut cards = window.hands.app.builder.cards.cards().to_vec();
        cards.retain(|card| card.id != other);
        let first = cards.iter_mut().find(|card| card.id == ours[0]).expect("the first");
        first.alternate_ids = vec![ours[0], other];
        window.hands.app.builder.renew_pool(CardIndex::build(cards));
        window.settled();
        window.go(PageId::Shootout);
        for _ in 0..3 {
            wait(&mut window);
        }
        assert_eq!(s(&window).canonical(other.0), ours[0].0, "stays {stays}");
        assert!(s(&window).results.is_some(), "and its results are read again");
    }
}

/// B129: coming back to the results of the builder's own deck, they are there still when nothing has changed.
#[test]
fn the_results_stand_when_the_page_is_come_back_to() {
    let mut window = desk(None);
    let ids = window.ids();
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
    window.settled();
    window.hands.app.with(|s: &mut Shootouts, app| {
        s.prepare(app, None, None);
        s.settle(app);
        s.show_results();
        s.settle(app);
    });
    let reads = s(&window).reads;
    window.go(PageId::Builder);
    window.go(PageId::Shootout);
    assert!(s(&window).results.is_some(), "never put away");
    wait(&mut window);
    assert_eq!((s(&window).reads, s(&window).view), (reads, View::Results), "nor read again");
    never(&window, "No results yet.");
    // Another deck in the builder is the page's: its results are said to be on their way, and come.
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[2]));
    window.settled();
    never(&window, "No results yet.");
    for _ in 0..3 {
        wait(&mut window);
    }
    assert_eq!((s(&window).read_deck(), s(&window).view), (Some(&*ids[2]), View::Results));
    assert!(s(&window).results.is_some());
}

/// B130, B131: under a finger the hands' heads take the room their buttons do, so no card is squeezed; and an upright phone says
/// "Plays through" whole, on two lines.
#[test]
fn a_finger_s_hands_keep_their_shape_and_their_answers_their_words() {
    let tablet = Window::over(Form::Tablet, (2560, 1600), 2.0, PageId::Builder);
    let phone = |size| Window::over(Form::Phone { tall: true }, size, 2.625, PageId::Builder);
    let windows =
        vec![(tablet, 2.0, Some(1)), (phone((1080, 2400)), 2.625, Some(1)), (phone((945, 2100)), 2.625, None)];
    for (window, dense, against) in windows {
        let mut window = on(window, against);
        window.hands.app.with(|s: &mut Shootouts, app| {
            s.start();
            s.settle(app);
        });
        window.settled();
        assert!(s(&window).running());
        let cards = called(&window, "shootout:card:");
        assert!(cards.len() >= 5);
        for name in cards {
            let b = boxes(&window, &name)[0];
            let ratio = (b[2] - b[0]) / (b[3] - b[1]);
            assert!((ratio - neue_pages::builder::CARD_RATIO).abs() < 0.03, "{name} is {ratio} at {dense}: {b:?}");
        }
        // The groups' names under the last of them stand over the question too.
        let names = window
            .hands
            .page
            .readings()
            .into_iter()
            .filter(|r| r.value.starts_with("Made-up ") && r.exact[3] - r.exact[1] < 18.0 * dense);
        let low = names.map(|r| r.exact[3]).fold(0.0, f32::max);
        let asks =
            window.hands.page.readings().into_iter().find(|r| r.value.ends_with('?')).expect("the question").exact[1];
        assert!(low > 0.0 && low <= asks, "the hands end at {low}, the question begins at {asks}");
        if against.is_none() {
            for words in ["Plays through", "Likely does"] {
                let read = window.hands.page.readings().into_iter().find(|r| r.value == words).expect("an answer");
                let tall = (read.exact[3] - read.exact[1]) / dense;
                assert!(tall > 39.5, "{words} has {tall} dp for two lines");
            }
        }
    }
}

/// B1151: a deck with no groups had "Cards" under every card of a hand, the name the bench gives its one role, and room kept for it
/// that the cards lack on a phone.
#[test]
fn a_deck_with_no_groups_has_no_word_under_its_cards() {
    let window = |plain: bool| {
        let mut window = Window::over(Form::Desk, (1920, 720), 1.0, PageId::Builder);
        let (ids, main) = (window.ids(), (0..40).map(|i| i / 3).collect::<Vec<_>>());
        let groups =
            r#"{"groups":{"cards":{"900000001":"g"},"defs":[{"color":0,"id":"g","name":"Starters","order":0}]}}"#;
        window.keep("plain", "Made-up", &main, (!plain).then_some(groups));
        window.hands.app.with(|s: &mut Shootouts, app| {
            s.clock = began;
            s.prepare(app, Some("plain".into()), Some(ids[1].clone()));
        });
        window.go(PageId::Shootout);
        wait(&mut window);
        window.hands.app.with(|s: &mut Shootouts, app| {
            s.start();
            s.settle(app);
        });
        window.settled();
        assert!(s(&window).running() && s(&window).grouped() != plain);
        window
    };
    let (grouped, plain) = (window(false), window(true));
    never(&plain, "Cards");
    let wide = |w: &Window| boxes(w, &called(w, "shootout:card:")[0])[0];
    let width = |b: [f32; 4]| b[2] - b[0];
    let (plain, grouped) = (width(wide(&plain)), width(wide(&grouped)));
    assert!(plain > grouped, "the line's room is the cards': {plain} beside {grouped}");
}

/// `log`'s first hand as another device kept it, a hand for each of `ids`: it never had this one's.
fn from_the_phone(log: &ShootoutLog, ids: &[&str]) -> String {
    let theirs = |id: &&str| StoredTrial { id: (*id).to_string(), at: log.trials[0].at + 1, ..log.trials[0].clone() };
    let log = ShootoutLog { trials: ids.iter().map(theirs).collect(), ..log.clone() };
    shootout_log::encode(&log).expect("written")
}

fn ids_of(log: &ShootoutLog) -> Vec<&str> {
    log.trials.iter().map(|t| t.id.as_str()).collect()
}

/// B681: the hands another device judged, put in the file by a sync while a session goes on here, are kept and counted.
#[test]
fn a_sync_during_a_session_loses_nobody_s_hands() {
    let mut window = desk(Some(1));
    key(&mut window, "enter");
    let answer = |window: &mut Window, i: usize| {
        answered(window, i);
        wait(window);
        window.hands.app.with(|s: &mut Shootouts, _| s.close_why(false));
        window.settled();
    };
    answer(&mut window, 1);
    let first = kept(&window, Some(1));
    let mine = first.trials[0].id.clone();
    let path = file(&window, Some(1));
    fs::write(&path, from_the_phone(&first, &["phone-1", "phone-2"])).expect("a sync");
    answer(&mut window, 2);
    let now = kept(&window, Some(1));
    assert_eq!(now.trials.len(), 4, "{:?}", ids_of(&now));
    assert!(["phone-1", "phone-2", &mine].iter().all(|id| ids_of(&now).contains(id)));
    assert_eq!((log(&window), s(&window).judged()), (now, 4), "the page counts them too");
    // One more while the hand is on screen, and the app says that files came.
    fs::write(&path, from_the_phone(&first, &["phone-1", "phone-2", "phone-3"])).expect("a sync");
    neue_pages::shootout::read_again(&mut window.hands.app);
    wait(&mut window);
    assert!(s(&window).running(), "the session goes on");
    assert_eq!((s(&window).judged(), kept(&window, Some(1)).trials.len()), (5, 5));
    // Erased here, it stays erased.
    let gone = log(&window).trials.iter().find(|t| t.id == "phone-1").cloned().expect("there");
    window.hands.app.with(|s: &mut Shootouts, _| s.erase(&gone));
    wait(&mut window);
    answer(&mut window, 3);
    let now = kept(&window, Some(1));
    assert_eq!((now.trials.len(), ids_of(&now).contains(&"phone-1")), (5, false), "{:?}", ids_of(&now));
}

/// The same of card against card, whose hands are in a file of their own.
#[test]
fn a_sync_during_a_comparison_loses_nobody_s_hands() {
    let mut window = desk(None);
    let ids = window.ids();
    press(&mut window, "shootout:compare");
    let card = called(&window, "versus:card:")[3].clone();
    window.click(&card);
    window.click("versus:substitute");
    let side = called(&window, "chooser:take:")[0].clone();
    window.click(&side);
    key(&mut window, "enter");
    key(&mut window, "4");
    let (card, substitute) = (s(&window).versus.card.expect("a card"), s(&window).versus.substitute.expect("another"));
    let path = data(&window, &shootout_paths::versus(&ids[0], None, card, substitute));
    let read = || shootout_log::decode(fs::read_to_string(&path).ok().as_deref()).expect("a log");
    let first = read();
    fs::write(&path, from_the_phone(&first, &["phone-1"])).expect("a sync");
    key(&mut window, "5");
    key(&mut window, "1");
    assert_eq!(read().trials.len(), 4, "{:?}", ids_of(&read()));
    assert!(ids_of(&read()).contains(&"phone-1") && ids_of(&read()).contains(&&*first.trials[0].id));
}

#[test]
fn the_hands_to_deal_are_held_to_one_situation_and_those_that_wait_say_why() {
    let mut window = desk(Some(1));
    says(&window, "Waiting for Marsh Choir's plan going second.");
    let stand = s(&window).stand.clone().expect("a deck");
    assert_eq!(called(&window, "shootout:hands:").len(), 1 + stand.strata.len());
    press(&mut window, "shootout:hands:2");
    assert_eq!(s(&window).pinned, Some(Stratum::G1Second));
    window.is_set(&[("tm", "G1 second"), ("tq", "Mixed (recommended)")]);
    press(&mut window, "shootout:begin");
    for _ in 0..4 {
        window.is_set(&[("T", "Game 1 · going second")]);
        key(&mut window, "3");
    }
    key(&mut window, "escape");
    key(&mut window, "escape");
    press(&mut window, "shootout:hands:0");
    assert_eq!(s(&window).pinned, None);
    press(&mut window, "shootout:plans");
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    let on = &window.hands.app.held::<Webs>().expect("webs").editor;
    assert_eq!(on.selected.as_ref(), Some(&window.ids()[1]));
}

#[test]
fn a_phone_chooses_the_hands_from_a_menu() {
    let mut window = phone(Some(1));
    window.tap("shootout:hands");
    assert_eq!(window.menu(), ["Mixed (recommended)", "Game 1 · going first", "Game 1 · going second"]);
    window.tap("menu:shootouthands:G1_FIRST");
    assert_eq!(s(&window).pinned, Some(Stratum::G1First));
}

// ---- a session -------------------------------------------------------------------------------------------------------

/// A session of `answers`, pressed by `press`, stopped, and the log it left with its fit.
fn pressed(mut window: Window, presses: impl Fn(&mut Window, usize)) -> (String, String) {
    press(&mut window, "shootout:begin");
    for i in 0..12 {
        presses(&mut window, i);
        wait(&mut window);
        if s(&window).asking.is_some() {
            window.hands.app.with(|s: &mut Shootouts, _| s.close_why(false));
        }
    }
    window.hands.app.with(|s: &mut Shootouts, app| {
        s.stop();
        s.settle(app);
    });
    let text = fs::read_to_string(file(&window, Some(1))).expect("the hands kept");
    assert_eq!(shootout_log::decode(Some(&text)), Some(log(&window)), "what is on the page is what is kept");
    (text, numbers(&window))
}

const ANSWERS: [&str; 5] = ["1", "4", "3", "5", "2"];

fn answered(window: &mut Window, i: usize) {
    if s(window).dealt.as_ref().expect("a hand").rates() {
        window.key(ANSWERS[i % 5]);
    } else {
        window.key(if i.is_multiple_of(2) { "left" } else { "right" });
    }
}

#[test]
fn a_session_pressed_twice_is_the_same_session() {
    let (first, read) = pressed(desk(Some(1)), answered);
    let (again, too) = pressed(desk(Some(1)), answered);
    let ids = |text: &str| {
        let log = shootout_log::decode(Some(text)).expect("a log");
        log.trials
            .iter()
            .map(|t| (t.hand.clone(), t.left.clone(), t.opponent.clone(), t.answer.clone(), t.at))
            .collect::<Vec<_>>()
    };
    assert_eq!((ids(&first), read), (ids(&again), too));
    assert_eq!(ids(&first).len(), 12);
}

#[test]
fn a_rating_moves_by_answers_alone() {
    let plain = pressed(desk(Some(1)), answered);
    // The same answers with everything else pressed too: reasons, the card that decided it, draws, a card read, the results'
    // own view and back, another size of window.
    let dressed = pressed(desk(Some(1)), |window, i| {
        for name in ["b", "i", "c", "d"] {
            window.key(name);
        }
        window.hands.dispatch(Input::Key("d", false, true, false));
        let card = called(window, "shootout:card:0:").first().cloned();
        if let Some(card) = card {
            window.point(window.at(&card));
        }
        window.hands.size = (1200 + i as i32 * 60, 1000);
        window.hands.lay_out();
        answered(window, i);
    });
    assert_eq!(plain.1, dressed.1, "the numbers are the answers'");
    let trials = |text: &str| shootout_log::decode(Some(text)).expect("a log").trials;
    // The turn's draw is the top of what is left, which an effect takes before it.
    let bare = |t: StoredTrial| StoredTrial {
        tags: Vec::new(),
        decisive: None,
        turn_draw: None,
        their_turn_draw: None,
        drew: Vec::new(),
        they_drew: Vec::new(),
        ..t
    };
    let (plain, dressed) = (trials(&plain.0), trials(&dressed.0));
    assert!(dressed.iter().any(|t| !t.tags.is_empty()) && dressed.iter().any(|t| !t.drew.is_empty()));
    let bares = |trials: Vec<StoredTrial>| {
        // Whose cards they are, not the deck's own id, which is new with each library.
        trials.into_iter().map(bare).map(|t| StoredTrial { plans: None, ..t }).collect::<Vec<_>>()
    };
    assert_eq!(bares(plain), bares(dressed));
}

#[test]
fn an_answer_is_a_key_a_click_or_a_place_on_the_scale_and_is_the_person_s() {
    let mut window = desk(Some(1));
    key(&mut window, "enter");
    assert!(s(&window).running());
    says(&window, "How does this game go for you?");
    window.is_set(&[("l", "1"), ("lq", "8+ in 10"), ("t", "Clear win"), ("t", "Clear loss")]);
    let mut want = Vec::new();
    for (i, answer) in [Answer::ClearWin, Answer::LeanWin, Answer::CoinFlip, Answer::LeanLoss, Answer::ClearLoss]
        .into_iter()
        .enumerate()
    {
        while !s(&window).dealt.as_ref().expect("a hand").rates() {
            press(&mut window, "shootout:choose:l");
        }
        if i.is_multiple_of(2) {
            key(&mut window, &(i + 1).to_string());
        } else {
            press(&mut window, &format!("shootout:answer:{i}"));
        }
        if s(&window).asking.is_some() {
            press(&mut window, "shootout:why:skip");
        }
        want.push(answer.name().to_string());
    }
    let log = kept(&window, Some(1));
    let rated: Vec<String> = log.trials.iter().filter_map(|t| t.answer.clone()).collect();
    assert_eq!(rated, want);
    assert!(log.trials.iter().all(|t| t.judge == PERSON && !t.saw_ai && t.mode.is_none()));
    assert_eq!((log.deck.clone(), log.opponent.clone()), (window.ids()[0].clone(), Some(window.ids()[1].clone())));
    says(&window, &format!("{} this session", if log.trials.len() == 5 { "5 hands" } else { "hands" }));
}

#[test]
fn a_click_on_a_card_and_the_keys_say_which_decided_it() {
    let mut window = desk(Some(1));
    key(&mut window, "enter");
    says(&window, "Click the card that decided it");
    let mine = called(&window, "shootout:card:0:");
    let id = |name: &str| name.rsplit(':').next().and_then(|id| id.parse::<i32>().ok()).expect("a card");
    window.click(&mine[1]);
    assert_eq!(s(&window).marks.decisive, Some(id(&mine[1])));
    window.is_set(&[("l", "Decided it")]);
    assert_eq!(window.said().iter().filter(|w| *w == "Decided it").count(), 1, "on that card alone");
    says(&window, "Decided by Made-up");
    // Each card's own group stands under it.
    let said = window.hands.page.readings();
    for name in &mine {
        let card = neue_core::model::card::CardId(id(name));
        let groups = &window.hands.app.builder.groups.groups;
        let of = groups.assignments.iter().find(|(held, _)| *held == card).map(|(_, group)| group);
        let group = of.and_then(|id| groups.groups.iter().find(|g| g.id == *id));
        let group = group.map_or("Ungrouped", |g| g.name.as_str());
        let at = boxes(&window, name)[0];
        let under = |r: &&neue_kit::layout::Reading| {
            (r.exact[1] - at[3] - 2.0).abs() < 2.0 && r.exact[0] >= at[0] - 1.0 && r.exact[2] <= at[2] + 1.0
        };
        assert_eq!(said.iter().find(under).map(|r| r.value.as_str()), Some(group), "{name}");
    }
    window.click(&mine[1]);
    assert_eq!(s(&window).marks.decisive, None, "again to unmark");
    window.key("c");
    assert_eq!(s(&window).marks.decisive, Some(id(&mine[0])));
    // Theirs are only read.
    let theirs = called(&window, "shootout:card:1:");
    assert!(theirs.iter().all(|name| name.contains(":n:")), "{theirs:?}");
    window.click(&theirs[0]);
    assert_eq!(s(&window).marks.decisive, Some(id(&mine[0])));
    window.click("shootout:tag:bricked");
    window.is_set(&[("tm", "Bricked"), ("tq", "Interrupted")]);
    window.hands.dispatch(Input::Key("b", false, true, false));
    assert_eq!(s(&window).marks.tags, ["bricked", "opponent-bricked"]);
    key(&mut window, "2");
    let kept = kept(&window, Some(1)).trials.pop().expect("a hand");
    assert_eq!((kept.tags.len(), kept.decisive), (2, Some(id(&mine[0]))));
    assert_eq!((s(&window).marks.tags.len(), s(&window).marks.decisive), (0, None), "the next has none");
}

#[test]
fn a_card_is_read_while_the_pointer_is_on_it() {
    let mut window = desk(None);
    key(&mut window, "enter");
    says(&window, "Hover a card to read it.");
    let card = called(&window, "shootout:card:0:")[0].clone();
    window.point(window.at(&card));
    let id: i32 = card.rsplit(':').next().and_then(|id| id.parse().ok()).expect("a card");
    assert_eq!(s(&window).reading, Some(id));
    never(&window, "Hover a card to read it.");
    window.key("escape");
    assert_eq!(s(&window).reading, None);
    assert!(s(&window).running(), "Esc let go of the card and not of the session");
    window.point((5.0, 1_000.0));
    window.point(window.at(&card));
    window.point((5.0, 1_000.0));
    assert_eq!(s(&window).reading, None, "it lets go as the pointer leaves");
    key(&mut window, "escape");
    assert_eq!(s(&window).view, View::Results);
}

#[test]
fn a_draw_by_an_effect_is_shown_and_kept_and_never_rated() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:hands:2");
    press(&mut window, "shootout:begin");
    says(&window, "Your hand · 6 cards · the 6th is your draw");
    let before = called(&window, "shootout:card:0:").len();
    window.click("shootout:draw:mine");
    says(&window, "Your hand · 5 cards · you drew 1 by effects before your draw");
    says(&window, "Off the top · drawn by effects, then the turn's draw");
    assert_eq!(called(&window, "shootout:card:0:").len(), before + 1);
    window.click("shootout:draw:theirs");
    says(&window, "Drawn by effects · not rated");
    key(&mut window, "3");
    let t = kept(&window, Some(1)).trials.pop().expect("a hand");
    assert_eq!((t.drew.len(), t.they_drew.len()), (1, 1));
    assert_eq!(s(&window).drawn, (0, 0));
}

#[test]
fn the_key_for_the_card_that_decided_it_goes_through_the_hand_its_draw_with_it_and_then_lets_go() {
    let mut window = desk(None);
    press(&mut window, "shootout:hands:2");
    press(&mut window, "shootout:begin");
    // A hand with two copies of a card in it, and a draw of its own (B1050).
    let each = loop {
        assert!(s(&window).judged() < 60, "no such hand");
        let dealt = s(&window).dealt.as_ref().expect("a hand");
        let hand = dealt.mine(0);
        let held: Vec<i32> = hand.opening.iter().copied().chain(hand.draw).collect();
        let mut each = Vec::new();
        for card in &held {
            if !each.contains(card) {
                each.push(*card);
            }
        }
        if dealt.rates() && each.len() < held.len() && each.last() == hand.draw.as_ref() {
            break each;
        }
        let asked = s(&window).asking.is_some();
        key(&mut window, if asked { "escape" } else { "3" });
        if s(&window).dealt.as_ref().is_some_and(|dealt| !dealt.rates()) {
            key(&mut window, "left");
        }
    };
    for card in each.into_iter().map(Some).chain([None]) {
        window.key("c");
        assert_eq!(s(&window).marks.decisive, card);
    }
    // Nobody sits across: there is no card of theirs to draw.
    window.hands.dispatch(Input::Key("d", false, true, false));
    assert_eq!(s(&window).drawn, (0, 0));
}

#[test]
fn enter_in_a_session_is_not_another_session() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:begin");
    key(&mut window, "3");
    window.key("b");
    let hand = |window: &Window| s(window).dealt.as_ref().expect("a hand").proposal.clone();
    let was = (hand(&window), s(&window).marks.clone());
    key(&mut window, "enter");
    assert_eq!((hand(&window), s(&window).marks.clone()), was);
    key(&mut window, "4");
    let kept = kept(&window, Some(1)).trials;
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].session, kept[1].session);
}

#[test]
fn a_session_stops_when_asked_and_what_it_was_given_is_kept() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:begin");
    // The head gives its room to the cards, and what it carried stands in the bar.
    for name in ["shootout:results", "shootout:stop"] {
        assert!(window.at(name).1 < 48.0, "{name}");
    }
    assert!(!window.has("shootout:deck"));
    key(&mut window, "3");
    key(&mut window, "4");
    press(&mut window, "shootout:stop");
    assert_eq!((s(&window).view, s(&window).running()), (View::Results, false));
    assert_eq!(s(&window).results.as_ref().map(|r| r.kept), Some(2));
    assert_eq!(kept(&window, Some(1)).trials.len(), 2);
    // Opened again, the hands are there and the numbers carry over.
    window.click("shootout:results");
    assert_eq!(s(&window).view, View::Setup);
    never(&window, "A hand looks like this");
    let ids = window.ids();
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some(ids[0].clone()), Some(ids[1].clone())));
    wait(&mut window);
    key(&mut window, "r");
    let r = s(&window).results.as_ref().expect("results");
    assert_eq!((r.kept, r.fitted), (2, 2));
}

#[test]
fn nothing_judged_is_nothing_to_show() {
    let mut window = desk(None);
    assert_eq!(window.why_not("shootout:results").as_deref(), Some("Judge a few hands first"));
    key(&mut window, "r");
    assert_eq!(s(&window).view, View::Setup);
    press(&mut window, "shootout:begin");
    key(&mut window, "r");
    says(&window, "No hands judged yet.");
    key(&mut window, "escape");
    assert_eq!(s(&window).view, View::Setup);
}

#[test]
fn a_phone_answers_with_a_swipe_and_a_finger_that_rested_reads() {
    let mut window = phone(Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    says(&window, "Hold a card to read it. Swipe right for a win, left for a loss, up for a coin flip.");
    never(&window, "Esc");
    let card = called(&window, "shootout:card:0:")[0].clone();
    let from = window.at(&card);
    let width = 1080.0 - 2.0 * 12.0 * 2.625;
    // From a card, which it was put down on: a short way and nothing, then far enough and named while it moves.
    window.hands.drag(from, (from.0 + width * 0.08, from.1), 6);
    wait(&mut window);
    assert_eq!((s(&window).judged(), s(&window).marks.decisive), (0, None));
    window.hands.finger(0, FingerPhase::Down, from);
    window.hands.clock += 16;
    window.hands.finger(0, FingerPhase::Moved, (from.0 + width * 0.2, from.1));
    says(&window, "Lean win");
    let said = window.said().iter().filter(|w| *w == "Lean win").count();
    window.hands.clock += 16;
    window.hands.finger(0, FingerPhase::Up, (from.0 + width * 0.2, from.1));
    wait(&mut window);
    assert_eq!(said, 2, "over the hands and on the scale");
    assert_eq!(kept(&window, Some(1)).trials[0].answer.as_deref(), Some("LEAN_WIN"));
    if s(&window).dealt.as_ref().is_some_and(neue_pages::shootout::Dealt::rates) {
        // One that rested first was reading the card, and its drift answers nothing.
        let card = called(&window, "shootout:card:0:")[0].clone();
        let from = window.at(&card);
        window.hands.finger(0, FingerPhase::Down, from);
        window.hands.wait(700);
        assert!(s(&window).reading.is_some());
        window.hands.finger(0, FingerPhase::Moved, (from.0 + width * 0.5, from.1));
        window.hands.finger(0, FingerPhase::Up, (from.0 + width * 0.5, from.1));
        wait(&mut window);
        assert_eq!((s(&window).judged(), s(&window).marks.decisive), (1, None));
    }
    // Back lets go of the card, then stops the session.
    window.hands.shell.back(&mut window.hands.app);
    if s(&window).running() {
        window.hands.shell.back(&mut window.hands.app);
    }
    wait(&mut window);
    assert_eq!(s(&window).view, View::Results);
}

/// B1054: every card of both hands is on an upright phone, whole, before the first answer and after it.
#[test]
fn a_phone_shows_all_of_both_hands_and_folds_the_reasons_where_it_has_to() {
    for (size, small) in [((360, 800), true), ((412, 915), false)] {
        let mut window = on(Window::over(Form::Phone { tall: true }, size, 1.0, PageId::Builder), Some(1));
        run(&mut window, DeskAction::ShootoutStart);
        for answered in 0..6 {
            if !s(&window).dealt.as_ref().expect("a hand").rates() {
                key(&mut window, "left");
                continue;
            }
            let dealt = s(&window).dealt.as_ref().expect("a hand");
            let held =
                |hand: neue_core::shootout::bench::trial_draws::Shown| hand.opening.len() + hand.draw.iter().len();
            let (mine, theirs) = (held(dealt.mine(0)), held(dealt.theirs(0).expect("theirs")));
            for (which, all) in [("shootout:card:0:", mine), ("shootout:card:1:", theirs)] {
                let cards = called(&window, which);
                assert_eq!(cards.len(), all, "{size:?} after {answered}");
                for card in cards {
                    let whole = window.hands.page.whole(&card).expect("a card");
                    let shown = window.hands.page.press_at(&card).expect("a card");
                    assert_eq!(
                        shown.map(f32::to_bits),
                        whole.map(f32::to_bits),
                        "{size:?} after {answered}: {card} is cut"
                    );
                    assert!(whole[2] - whole[0] >= 24.0 && whole[3] < size.1 as f32 - 56.0, "{card}: {whole:?}");
                }
            }
            let folded = window.has("shootout:reasons");
            assert_ne!(folded, window.has("shootout:tag:bricked"));
            if small {
                assert!(folded);
            }
            if folded {
                window.tap("shootout:reasons");
                let mut want =
                    vec!["Tap the card that decided it", "Bricked", "Interrupted", "Out-resourced", "They bricked"];
                if answered > 0 {
                    want.push("Note on the last hand…");
                }
                assert_eq!(window.menu(), want);
                window.tap("menu:shootoutreasons:bricked");
                assert_eq!(s(&window).marks.tags, ["bricked"]);
                says(&window, "Why · 1");
            }
            let tags = s(&window).marks.tags.clone();
            key(&mut window, "3");
            if s(&window).asking.is_some() {
                window.hands.app.with(|s: &mut Shootouts, _| s.close_why(false));
                window.settled();
            }
            assert_eq!(kept(&window, Some(1)).trials.last().expect("a hand").tags, tags);
        }
    }
}

/// B1054: a note opened from *Why* left a heading of the hand being judged with none of its cards, and its five answers to
/// press.
#[test]
fn a_note_on_a_phone_has_the_page_and_the_next_hand_waits_for_it() {
    for (tall, size) in [(true, (360, 800)), (true, (412, 915)), (false, (800, 360))] {
        let mut window = on(Window::over(Form::Phone { tall }, size, 1.0, PageId::Builder), Some(1));
        run(&mut window, DeskAction::ShootoutStart);
        let answers = |window: &Window| !called(window, "shootout:answer:").is_empty();
        let judged = |window: &Window| kept(window, Some(1)).trials.len();
        assert!(!window.mentions("You answered"));
        key(&mut window, "3");
        if s(&window).asking.is_some() {
            window.hands.app.with(|s: &mut Shootouts, _| s.close_why(false));
            window.settled();
        }
        assert!(window.mentions("You answered: Coin flip."), "{size:?}: {:?}", window.said());
        assert_eq!(window.mentions("Note on the last hand is under Why."), window.has("shootout:reasons"));
        window.hands.app.with(|s: &mut Shootouts, _| s.note_on_last());
        window.settled();
        assert!(!answers(&window), "{size:?}: {:?}", window.said());
        assert!(called(&window, "shootout:card:0:").is_empty() && called(&window, "shootout:choice:").is_empty());
        says(&window, "A note on the hand you just answered");
        let was = judged(&window);
        for of in ["3", "b", "c", "d"] {
            key(&mut window, of);
            assert!(s(&window).teach.note.is_some(), "{size:?} {of}");
        }
        assert_eq!((judged(&window), &s(&window).marks), (was, &TrialMarks::default()), "nothing answers it unseen");
        window.hands.app.with(|s: &mut Shootouts, _| s.teach.note.as_mut().expect("a note").draft = "Too slow".into());
        window.settled();
        window.tap("shootout:note:keep");
        wait(&mut window);
        assert!(answers(&window) && window.mentions("Your note is kept with that hand."), "{:?}", window.said());
        assert_eq!(kept(&window, Some(1)).notes.last().expect("a note").text, "Too slow");
    }
}

/// The menu behind *Why* asks for the card that decided it: pressing one is that, with the menu still open.
#[test]
fn a_card_pressed_with_the_reasons_open_is_the_one_that_decided_it() {
    let mut window = on(Window::over(Form::Phone { tall: true }, (360, 800), 1.0, PageId::Builder), Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    window.tap("shootout:reasons");
    let card = called(&window, "shootout:card:0:")[0].clone();
    let at = window.at(&card);
    window.hands.tap(at);
    window.settled();
    let id: i32 = card.rsplit(':').next().expect("a card").parse().expect("its number");
    assert_eq!(s(&window).marks.decisive, Some(id));
    assert!(window.hands.app.menu.is_none());
}

#[test]
fn a_mouse_on_a_tablet_reads_the_card_it_rests_on() {
    let window = Window::over(Form::Tablet, (2560, 1600), 2.0, PageId::Builder);
    let mut window = on(window, Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    let card = called(&window, "shootout:card:0:")[0].clone();
    let at = window.at(&card);
    window.point(at);
    assert!(s(&window).reading.is_some());
    window.point((at.0, 2.0));
    assert!(s(&window).reading.is_none());
}

#[test]
fn an_answer_nobody_expected_is_asked_about_once_and_what_is_said_goes_on_the_hand() {
    // One who liked the most-played card, and now says every hand bricks.
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, None, &Ask::of(60, View::Trial));
    let mut asked = false;
    for _ in 0..40 {
        if s(&window).dealt.as_ref().expect("a hand").rates() {
            key(&mut window, "5");
        } else {
            key(&mut window, "left");
        }
        if s(&window).asking.is_some() {
            asked = true;
            break;
        }
    }
    assert!(asked, "one of them surprises");
    let asking = s(&window).asking.clone().expect("a question");
    window.is_set(&[("T", &asking.question), ("t", "You answered: Bricks."), ("tm", "Done")]);
    // The field stops at the width words are read in (B132).
    let field = boxes(&window, "shootout:in:why")[0];
    assert!((field[2] - field[0] - 760.0).abs() < 1.0, "{field:?}");
    let judged = s(&window).judged();
    window.key("1");
    assert_eq!(s(&window).judged(), judged, "no hand is answered under it");
    window.key("b");
    window.click("shootout:in:why");
    window.typed("Nothing to do");
    window.key("enter");
    assert!(s(&window).asking.is_some(), "Enter ends the line");
    key(&mut window, "enter");
    assert!(s(&window).asking.is_none());
    let log = kept(&window, None);
    let t = log.trials.last().expect("a hand");
    assert_eq!(t.tags, ["bricked"]);
    let note = &log.notes[0];
    assert_eq!((note.trial.as_str(), note.text.as_str()), (t.id.as_str(), "Nothing to do"));
    assert_eq!(note.question.as_deref(), Some(asking.question.as_str()));
}

#[test]
fn of_answers_nobody_expected_one_in_five_is_asked_about_and_one_passed_over_keeps_what_was_said_first() {
    use neue_core::shootout::bench::shootout_reasons::SURPRISE_EVERY;
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, None, &Ask::of(60, View::Trial));
    let before = log(&window).trials.len();
    // The answers asked about, by their place in the session, and those as unexpected that were let by.
    let (mut asked, mut let_by): (Vec<usize>, usize) = (Vec::new(), 0);
    while asked.len() < 2 {
        assert!(log(&window).trials.len() < before + 80, "asked again in {asked:?}");
        let rates = s(&window).dealt.as_ref().expect("a hand").rates();
        key(&mut window, if rates { "5" } else { "left" });
        let surprised = log(&window).trials.last().expect("a hand").surprised.is_some();
        if s(&window).asking.is_some() {
            asked.push(log(&window).trials.len() - before);
            window.key("b");
            window.click("shootout:in:why");
            window.typed("Never mind");
            press(&mut window, "shootout:why:skip");
            let kept = kept(&window, None);
            assert!(kept.trials.last().expect("a hand").tags.is_empty() && kept.notes.is_empty(), "skipped");
        } else if surprised {
            let_by += 1;
        }
    }
    assert!(let_by > 0, "none was as unexpected between them");
    assert!(asked[1] - asked[0] > SURPRISE_EVERY as usize, "{asked:?}");
}

#[test]
fn ten_minutes_in_and_a_slower_pace_are_said_and_change_nothing() {
    static NOW: AtomicI64 = AtomicI64::new(1_797_975_000_000);
    fn now() -> i64 {
        NOW.load(Ordering::Relaxed)
    }
    let mut window = desk(None);
    window.hands.app.with(|s: &mut Shootouts, _| s.clock = now);
    press(&mut window, "shootout:begin");
    let mut tired = false;
    for i in 0..30 {
        NOW.fetch_add(if i < 14 { 4_000 } else { 30_000 }, Ordering::Relaxed);
        let rates = s(&window).dealt.as_ref().expect("a hand").rates();
        key(&mut window, if rates { "3" } else { "left" });
        if s(&window).asking.is_some() {
            press(&mut window, "shootout:why:skip");
        }
        tired |= s(&window).fatigue.is_some();
        if tired {
            break;
        }
    }
    assert!(tired, "slower than it began");
    says(&window, "Stop here");
    window.click("shootout:carry-on");
    never(&window, "Stop here");
    assert!(s(&window).running());
    NOW.fetch_add(600_000, Ordering::Relaxed);
    let rates = s(&window).dealt.as_ref().expect("a hand").rates();
    key(&mut window, if rates { "3" } else { "left" });
    if s(&window).asking.is_some() {
        press(&mut window, "shootout:why:skip");
    }
    says(&window, "Ten minutes in: a good place to stop. Every answer is kept.");
    says(&window, " min");
    never(&window, "Stop here");
    press(&mut window, "shootout:stop:here");
    assert_eq!(s(&window).view, View::Results);
}

// ---- the files -------------------------------------------------------------------------------------------------------

#[test]
fn a_file_of_hands_this_version_cannot_read_is_left_as_it_is_and_said() {
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let path = file(&window, Some(1));
    fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    fs::write(&path, "{\"version\":1,\"trials\":[{\"id\":").expect("written");
    let mut window = on(window, Some(1));
    says(&window, "The hands kept for this deck are in a file this version cannot read. It is left as it is.");
    key(&mut window, "enter");
    assert!(!s(&window).running());
    assert_eq!(fs::read_to_string(&path).expect("still there"), "{\"version\":1,\"trials\":[{\"id\":");
    // Its other target is as good as ever.
    window.hands.app.with(|s: &mut Shootouts, app| s.choose_opponent(app, None));
    wait(&mut window);
    says(&window, "Which hands");
}

/// The same where it is met in the middle of a session: the answer is not written over it, and it is said.
#[test]
fn a_file_of_hands_torn_while_a_session_goes_on_is_not_written_over() {
    let mut window = desk(Some(1));
    key(&mut window, "enter");
    let path = file(&window, Some(1));
    fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    let torn = "{\"deck\":\"d\",\"trials\":[{\"id\":\"phone-1\"";
    fs::write(&path, torn).expect("a sync");
    answered(&mut window, 1);
    wait(&mut window);
    assert_eq!(fs::read_to_string(&path).expect("still there"), torn);
    let said = note(&window);
    assert!(said.starts_with("The answer could not be written: The hands kept for this deck"), "{said}");
    assert_eq!(s(&window).judged(), 1, "the session has the answer still");
}

#[test]
fn a_file_of_nothing_is_a_deck_with_no_hands_judged() {
    for nothing in ["", " \n", "\0\0\0"] {
        let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
        let path = file(&window, Some(1));
        fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        fs::write(&path, nothing).expect("written");
        let mut window = on(window, Some(1));
        never(&window, "The hands kept for this deck are in a file this version cannot read. It is left as it is.");
        assert_eq!(s(&window).judged(), 0);
        // The first hand judged takes its place.
        key(&mut window, "enter");
        answered(&mut window, 1);
        wait(&mut window);
        let kept = fs::read_to_string(&path).expect("still there");
        assert!(kept.contains("\"trials\":[{"), "{nothing:?} stayed: {kept}");
    }
}

#[test]
fn an_answer_that_cannot_be_written_is_said() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:begin");
    let path = file(&window, Some(1));
    // A folder where the file would be.
    fs::create_dir_all(&path).expect("made");
    key(&mut window, "3");
    assert!(note(&window).starts_with("The answer could not be written: "), "{}", note(&window));
    assert_eq!(s(&window).judged(), 1, "and it is still in the session");
}

#[test]
fn a_deck_changed_while_its_hands_are_read_drops_the_answer() {
    let mut window =
        judged(Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder), Some(1), &Ask::of(30, View::Setup));
    window.click("shootout:results");
    assert!(s(&window).thinking);
    says(&window, "Reading every trial");
    window.hands.app.with(|s: &mut Shootouts, app| s.choose_opponent(app, None));
    wait(&mut window);
    assert!(s(&window).results.is_none() && !s(&window).thinking);
    assert_eq!(s(&window).judged(), 0, "they were the other target's");
}

#[test]
fn a_deck_deleted_or_copied_takes_its_hands_with_it() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:begin");
    key(&mut window, "3");
    let path = file(&window, Some(1));
    assert!(path.is_file());
    let id = window.ids()[0].clone();
    let copy = neue_pages::library::duplicate(&mut window.hands.app, &id).expect("copied");
    let of_copy = data(&window, &shootout_paths::file(&copy, Some(&window.ids()[1])));
    let text = fs::read_to_string(of_copy).expect("the copy's hands");
    let copied = shootout_log::decode(Some(&text)).expect("a log");
    assert_eq!((copied.deck.as_str(), copied.trials.len()), (copy.as_str(), 1));
    neue_pages::library::delete(&mut window.hands.app, &id).expect("deleted");
    assert!(!path.exists());
    assert_eq!(s(&window).deck_id, None);
}

// ---- the results -----------------------------------------------------------------------------------------------------

#[test]
fn the_results_say_what_is_called_and_every_number_opens_its_hands() {
    let mut window = results(120);
    window.is_set(&[
        ("l", "So far"),
        ("T", "Cards, per copy"),
        ("T", "Pairs"),
        ("T", "Opening patterns"),
        ("T", "Siding plans"),
        ("T", "Your reasons"),
    ]);
    says(&window, "Made-up Lantern: worth about");
    says(&window, "Win rate over real hands, by their real odds");
    says(&window, "Waiting for Marsh Choir's plan going second.");
    let numbers = called(&window, "shootout:behind:");
    assert!(numbers.len() > 60, "{}", numbers.len());
    let kinds = ["card", "drawn", "rate", "tag", "deciding", "pattern"];
    for kind in kinds {
        let name = format!("shootout:behind:{kind}:");
        let first = numbers.iter().find(|n| n.starts_with(&name)).unwrap_or_else(|| panic!("no {kind}")).clone();
        press(&mut window, &first);
        let listed = s(&window).behind.clone().expect("a list").trials.expect("read");
        assert!(!listed.is_empty(), "{first}");
        says(&window, &format!("{} behind this number", if listed.len() == 1 { "1 hand" } else { "hands" }));
        window.key("escape");
        assert!(!window.hands.app.dialog_open());
    }
}

/// IMPROVEMENTS 118: after ten hands the page opens with what they say, and with what that is worth. The card named has the highest of
/// every number on the page and stands clear of nothing by its own range; where none does, that is said. Once a card is called it is
/// the call that is said.
#[test]
fn the_first_hands_name_a_card_only_where_it_stands_out() {
    let said = |window: &Window| {
        let ours = |w: &String| w.ends_with("still a guess.") || w.starts_with("No card stands out");
        window.said().into_iter().find(ours).unwrap_or_default()
    };
    assert_eq!(said(&results(9)), "", "too few to say anything");
    let mut named = 0;
    for hands in [10, 16, 20, 25] {
        let window = results(hands);
        says(&window, "Too early to call:");
        let r = s(&window).results.as_ref().expect("results");
        let rated = r.cards.iter().flat_map(|c| c.cells.iter().map(move |(_, cell)| (c.card, cell)));
        let (card, top) = rated
            .filter(|(_, cell)| cell.trials > 0)
            .max_by(|a, b| a.1.estimate.value.total_cmp(&b.1.estimate.value))
            .expect("a number");
        // With every number of the page counted, so that the highest of so many is not taken for more than luck.
        let clear = r.calls(0.2).iter().any(|c| c.gains() && c.card == card && c.estimate == top.estimate);
        let words = said(&window);
        if clear {
            named += 1;
            let id = neue_core::model::card::CardId(card);
            let name = &window.hands.app.builder.cards.by_id(id).expect("a card of the pool").name;
            assert!(words.starts_with(&format!("{name} looks best so far, ")), "{hands}: {words:?}, and {name}");
            assert!(words.ends_with(&format!("After {hands} hands that is still a guess.")), "{words:?}");
        } else {
            assert_eq!(words, format!("No card stands out yet after {hands} hands."));
        }
    }
    assert!((1..4).contains(&named), "both are said among them: {named}");
    let many = results(120);
    says(&many, "Made-up Lantern: worth about");
    assert_eq!(said(&many), "", "what is called needs no guess");
}

/// Answers drawn by chance, the same for every card: no card is better than another, and few pages say that one is. The highest of a
/// dozen numbers is over nothing by its own range often enough, and oftener the more hands there are.
#[test]
fn answers_by_chance_name_a_best_card_seldom() {
    let mut window = results(30);
    let dealt = log(&window);
    for hands in [20, 30] {
        let mut named = 0;
        for seed in 0..12 {
            let mut luck = Random::new(i64::from(seed));
            let mut log = dealt.clone();
            log.trials.truncate(hands);
            for t in &mut log.trials {
                if t.answer.is_some() {
                    t.answer = Some(Answer::ENTRIES[luck.next_int_until(5) as usize].name().to_string());
                } else {
                    t.prefer = Some(if luck.next_boolean() { LEFT } else { RIGHT }.to_string());
                }
            }
            window.hands.app.with(|s: &mut Shootouts, _| s.stage(5, View::Results, move |_, again| again(log)));
            wait(&mut window);
            named += usize::from(window.said().iter().any(|words| words.ends_with("still a guess.")));
        }
        assert!(named <= 2, "{hands} hands: {named} of 12");
    }
}

/// A classifier of Ai's own, let in here, sorts the hands: its classes stand beside the patterns, open their hands and move no
/// number; one that arrived from another device is not offered.
#[test]
fn a_classifier_of_ai_s_own_is_read_beside_the_patterns_and_moves_no_number() {
    let mut window = results(120);
    let deck = window.ids()[0].clone();
    let put = |window: &Window, path: &str, text: &str| {
        let to = data(window, &format!("ai/{path}"));
        fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        fs::write(to, text).expect("written");
    };
    let package = |name: &str, main: &str| {
        format!(
            r#"{{"name":"{name}","version":1,"kind":"classifier","summary":"x","main":{},"tests":""}}"#,
            neue_core::json::to_text(&neue_core::json::Element::string(main))
        )
    };
    let sorts = package(
        "opener",
        "function main(args, ygo) { var out = {}; for (var k in args.hands) out[k] = args.hands[k][0] % 2 ? 'odd one' : 'even one'; return { lines: [], answer: out }; }",
    );
    let breaks = package("breaks", "function main(args, ygo) { throw new Error('Not today.'); }");
    let arrived = package("arrived", "function main(args, ygo) { return { lines: [], answer: {} }; }");
    for (name, text) in [("opener", &sorts), ("breaks", &breaks), ("arrived", &arrived)] {
        put(&window, &code_package::version(&deck, name, 1), text);
    }
    put(&window, &code_package::manifest(&deck), r#"{"inUse":{"opener":1,"breaks":1,"arrived":1}}"#);
    let passed = r#"{"gates":[{"name":"tests pass twice","ok":true,"words":""}]}"#;
    let here = |text: &str| format!(r#""{}":{passed}"#, code_tools::hash(text));
    put(&window, &code_tools::admitted_path(&deck), &format!("{{{},{}}}", here(&sorts), here(&breaks)));

    never(&window, "Also by Ai's code");
    press(&mut window, "shootout:results");
    press(&mut window, "shootout:results");
    says(&window, "Also by Ai's code");
    assert_eq!(s(&window).classifiers, ["breaks", "opener"]);
    let was = numbers(&window);
    press(&mut window, "shootout:by-code");
    assert_eq!(window.menu(), ["None", "breaks", "opener"]);
    press(&mut window, "menu:shootoutcode:opener");
    assert_eq!(s(&window).by_code.as_deref(), Some("opener"), "{}", note(&window));
    says(&window, "Ai's code's classes \u{2014} a reading of its own, never your ratings");
    says(&window, "odd one");
    assert_eq!(numbers(&window), was);
    // A class's number opens its hands.
    let class = called(&window, "shootout:behind:pattern").into_iter().find(|name| name.contains("odd one"));
    press(&mut window, &class.expect("a class's number"));
    let listed = s(&window).behind.as_ref().and_then(|listed| listed.trials.as_ref()).expect("read");
    assert!(!listed.is_empty() && listed.iter().all(|(t, _)| t.hand[0] % 2 == 1), "{listed:?}");
    window.key("escape");

    // One that fails is said, and what stood stands.
    press(&mut window, "shootout:by-code");
    press(&mut window, "menu:shootoutcode:breaks");
    assert!(note(&window).starts_with("Ai's code did not sort the hands: "), "{}", note(&window));
    assert_eq!(s(&window).by_code.as_deref(), Some("opener"));
    // Another target's hands are not those it sorted.
    window.hands.app.with(|s: &mut Shootouts, app| s.choose_opponent(app, None));
    assert_eq!(s(&window).by_code, None);
}

#[test]
fn a_card_no_hand_has_shown_is_unrated_and_never_a_number() {
    let window = judged(Window::over(Form::Desk, (1920, 6000), 1.0, PageId::Builder), None, &Ask::of(3, View::Results));
    let r = s(&window).results.as_ref().expect("results");
    let unseen = r.cards.iter().filter(|c| c.cells.iter().any(|(_, cell)| cell.trials == 0)).count();
    assert!(unseen > 0);
    let said = window.said().iter().filter(|w| *w == "unrated").count();
    let cells = r.cards.iter().flat_map(|c| &c.cells).filter(|(_, cell)| cell.trials == 0).count();
    assert_eq!(said, cells);
    let shown = r.cards.iter().flat_map(|c| c.cells.iter().map(move |(s, cell)| (c.card, *s, cell.trials)));
    for (card, stratum, trials) in shown {
        let name = format!("shootout:behind:card:{}:{card}", stratum.ordinal());
        assert_eq!(window.has(&name), trials > 0, "{name}");
    }
}

#[test]
fn what_was_answered_is_read_with_the_largest_letters() {
    for (letters, tall) in [(2.0, true), (2.0, false)] {
        let size = if tall { (1080, 2400) } else { (2400, 1080) };
        let mut window = Window::over(Form::Phone { tall }, size, 2.625, PageId::Builder);
        window.hands.app.font_scale = letters;
        let mut window = judged(window, None, &Ask::of(60, View::Results));
        pages::list_hands(&mut window.hands.app, Behind::All);
        wait(&mut window);
        let trials = s(&window).behind.clone().expect("a list").trials.expect("read");
        let given =
            trials.iter().find_map(|t| Answer::ENTRIES.into_iter().find(|a| Some(a.name()) == t.0.answer.as_deref()));
        let words = neue_core::shootout::bench::shootout_words::label(given.expect("one is rated"), true);
        let kit = window.hands.kit.clone().with_text(window.hands.app.text_scale());
        let asked = kit.width_of(words, Role::Label) as f32;
        let mut widths: Vec<f32> = Vec::new();
        for step in 0..40 {
            window.hands.app.scrolls.insert("scroll:dialog:0".to_string(), step as f32 * 300.0);
            window.hands.lay_out();
            let heads = window.hands.page.readings().into_iter();
            let heads = heads.filter(|r| r.value == words && r.exact[3] > r.exact[1]);
            widths = heads.map(|r| r.exact[2] - r.exact[0]).collect();
            if !widths.is_empty() {
                break;
            }
        }
        assert!(
            !widths.is_empty() && widths.iter().all(|w| w + 1.0 >= asked),
            "x{letters}, {tall}: {widths:?} of {asked}"
        );
    }
}

#[test]
fn an_answer_changed_or_a_hand_erased_reads_the_ratings_again_and_undo_puts_it_back() {
    let mut window = results(60);
    // Kept by a first answer of its own, so there is a file to look at.
    let (before, log_before) = (numbers(&window), log(&window));
    let all = "shootout:behind:rate:2";
    press(&mut window, all);
    assert!(window.has("trials:change:0"));
    window.click("trials:change:0");
    let first = s(&window).behind.clone().expect("a list").trials.expect("read")[0].0.clone();
    let answers = called(&window, "trials:to:0:");
    assert_eq!(answers.len(), 5);
    // The answer given is the one in medium ink.
    let answer = Answer::ENTRIES.into_iter().find(|a| Some(a.name()) == first.answer.as_deref()).expect("rated");
    let words = neue_core::shootout::bench::shootout_words::label(answer, false);
    window.is_set(&[("tm", words)]);
    window.click("trials:keep:0");
    assert_eq!(called(&window, "trials:to:0:").len(), 0);
    assert_eq!(log(&window), log_before);
    window.click("trials:change:0");
    let given = first.answer.clone().expect("rated");
    let at = if given == "CLEAR_LOSS" { 0 } else { 4 };
    press(&mut window, &format!("trials:to:0:{at}"));
    assert_ne!(numbers(&window), before);
    let changed = log(&window).trials.iter().find(|t| t.id == first.id).cloned().expect("still there");
    assert_eq!(
        (changed.first, changed.adjusted),
        (Some(given), Some(neue_pages::library::now()).and(changed.adjusted))
    );
    assert!(changed.adjusted.is_some());
    says(&window, "changed from");
    let now = (numbers(&window), log(&window));
    window.click("trials:erase:0");
    says(&window, "Erase this hand? Its notes, and any answer of Ai's to it, go too.");
    press(&mut window, "trials:gone:0");
    assert_eq!(log(&window).trials.len(), 59);
    assert_eq!(kept(&window, Some(1)).trials.len(), 59);
    assert_eq!(note(&window), "Hand erased.");
    assert!(
        s(&window).behind.as_ref().expect("a list").trials.as_ref().expect("read").iter().all(|t| t.0.id != first.id)
    );
    press(&mut window, "shell:note");
    assert_eq!((numbers(&window), log(&window).trials), (now.0, now.1.trials));
}

/// A reason that spoke for the answer goes with it: a loss made a win is no brick any more, and the counts of reasons
/// say so (LATER 66). What may be so of either is kept, and so is what is still true.
#[test]
fn a_reason_that_an_answer_changed_can_no_longer_have_goes_with_it() {
    let mut log = log(&results(3));
    let said = |tags: &[&str]| tags.iter().map(ToString::to_string).collect::<Vec<_>>();
    let id = log.trials.iter().find(|t| t.answer.is_some()).expect("rated").id.clone();
    let of = |log: &ShootoutLog| log.trials.iter().find(|t| t.id == id).expect("there").clone();
    for (was, to, tags, left) in [
        (Answer::ClearLoss, Answer::ClearWin, ["bricked", "interrupted"], &["interrupted"][..]),
        (Answer::LeanLoss, Answer::CoinFlip, ["bricked", "out-resourced"], &["out-resourced"]),
        (Answer::ClearLoss, Answer::LeanLoss, ["bricked", "interrupted"], &["bricked", "interrupted"]),
        (Answer::ClearWin, Answer::ClearLoss, ["interrupted", "opponent-bricked"], &["interrupted"]),
        (Answer::LeanWin, Answer::ClearWin, ["interrupted", "opponent-bricked"], &["interrupted", "opponent-bricked"]),
        // Marked against the answer from the first, it is the person's own word, and no change of the answer's.
        (Answer::LeanWin, Answer::ClearWin, ["bricked", "interrupted"], &["bricked", "interrupted"]),
    ] {
        let at = log.trials.iter().position(|t| t.id == id).expect("there");
        log.trials[at].answer = Some(was.name().into());
        let card = log.trials[at].hand[0];
        let marked = log.marked(&id, &said(&tags), Some(card)).expect("marked");
        let changed = of(&marked.adjusted(&id, to.name(), 1).expect("changed"));
        assert_eq!(changed.tags, said(left), "{was:?} made {to:?}");
        assert_eq!(changed.decisive, Some(card));
    }
}

/// A situation none of its hands was dealt in has no number to show: it said "34% ±115 · 0 hands" (LATER 66).
#[test]
fn a_situation_with_no_hands_shows_no_number() {
    let window = results(1);
    let empty = s(&window).results.as_ref().expect("read").counts.iter().filter(|(_, n)| *n == 0).count();
    assert!(empty > 0);
    assert!(!window.mentions("· 0 hands"), "{:#?}", window.said());
    says(&window, "No hands dealt here yet.");
    says(&window, "· 1 hand");
}

/// Undone once the page is on another opponent's hands, or another deck's, a hand goes back among those it was of (B1316).
#[test]
fn a_hand_erased_goes_back_among_its_own_whatever_the_page_is_on_by_then() {
    let mut window = results(20);
    let ids = window.ids();
    let of = shootout_paths::file(&ids[0], Some(&ids[1]));
    let of = data(&window, &of);
    let hands = |file: &PathBuf| {
        shootout_log::decode(fs::read_to_string(file).ok().as_deref()).map_or(0, |log| log.trials.len())
    };
    press(&mut window, "shootout:behind:rate:2");
    press(&mut window, "trials:erase:0");
    press(&mut window, "trials:gone:0");
    assert_eq!((note(&window).as_str(), hands(&of)), ("Hand erased.", 19));
    let other = window.hands.app.with(|s: &mut Shootouts, app| {
        s.prepare(app, Some(ids[0].clone()), None);
        s.settle(app);
        s.log.as_ref().map_or(0, |log| log.trials.len())
    });
    press(&mut window, "shell:note");
    wait(&mut window);
    assert_eq!(hands(&of), 20);
    assert_eq!(s(&window).log.as_ref().map_or(0, |log| log.trials.len()), other, "none of it in the other's");
}

/// A guide that is gone already is no guide that could not be written.
#[test]
fn a_guide_gone_since_its_lines_were_written_is_no_failure() {
    let mut window = results(120);
    window.click("shootout:write-up");
    window.click("writeup:write");
    for of in ["ai/guides/{}.md", "ai/evidence/{}.json"] {
        fs::remove_file(data(&window, &of.replace("{}", &window.ids()[0]))).expect("there");
    }
    window.click("shell:note");
    assert!(!note(&window).contains("could not be"), "{}", note(&window));
}

/// Lines the disk will not take back out are not said to be out.
#[test]
fn lines_that_could_not_be_taken_back_are_not_said_to_be() {
    let mut window = results(120);
    let guide = data(&window, &format!("ai/guides/{}.md", window.ids()[0]));
    fs::create_dir_all(guide.parent().expect("a folder")).expect("made");
    fs::write(&guide, "# A guide\n\n- An older line.\n").expect("kept");
    window.click("shootout:write-up");
    window.click("writeup:write");
    // A folder, and something in it, where the proofs are: nothing can be put in its place.
    let ledger = data(&window, &format!("ai/evidence/{}.json", window.ids()[0]));
    fs::remove_file(&ledger).expect("there");
    fs::create_dir_all(ledger.join("held")).expect("made");
    window.click("shell:note");
    assert!(note(&window).starts_with("The guide could not be written: "), "{}", note(&window));
}

/// A hand erased of a deck that can be dealt no more goes back all the same: nobody is on the page to be asked (B1316).
#[test]
fn a_hand_erased_goes_back_when_its_deck_can_be_dealt_no_more() {
    let mut window = results(20);
    let ids = window.ids();
    let of = data(&window, &shootout_paths::file(&ids[0], Some(&ids[1])));
    let hands = || shootout_log::decode(fs::read_to_string(&of).ok().as_deref()).map_or(0, |log| log.trials.len());
    press(&mut window, "shootout:behind:rate:2");
    press(&mut window, "trials:erase:0");
    press(&mut window, "trials:gone:0");
    assert_eq!(hands(), 19);
    let mut deck = window.deck(&ids[0]);
    deck.entry.deck.main.truncate(2);
    let library = window.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, &ids[0], &deck.entry.name, &deck.entry.deck, deck.extended.as_ref(), "", 1)
        .expect("saved");
    window.hands.app.with(|s: &mut Shootouts, app| {
        s.prepare(app, Some(ids[0].clone()), Some(ids[1].clone()));
        s.settle(app);
        assert!(s.problem.is_some() && s.log.is_some());
    });
    press(&mut window, "shell:note");
    assert_eq!(hands(), 20);
}

/// What is written in the guide after the lines were stays when they are taken back (B1316).
#[test]
fn lines_taken_back_out_of_the_guide_leave_what_was_written_since() {
    let mut window = results(120);
    let guide = data(&window, &format!("ai/guides/{}.md", window.ids()[0]));
    let ledger = data(&window, &format!("ai/evidence/{}.json", window.ids()[0]));
    fs::create_dir_all(guide.parent().expect("a folder")).expect("made");
    fs::write(&guide, "# A guide\n\n- An older line.\n").expect("kept");
    window.click("shootout:write-up");
    window.click("writeup:write");
    let mut text = fs::read_to_string(&guide).expect("a guide");
    assert!(text.contains("(Shootout, against"), "{text}");
    text.push_str("- A line written since.\n");
    fs::write(&guide, text).expect("kept");
    window.click("shell:note");
    let text = fs::read_to_string(&guide).expect("a guide");
    assert!(text.contains("- An older line.") && text.contains("- A line written since."), "{text}");
    assert!(!text.contains("(Shootout, against"), "{text}");
    assert!(!fs::read_to_string(&ledger).expect("proofs").contains("(Shootout, against"));
    assert_eq!(note(&window), "Those lines are out of the guide again. What was written in it since stays.");
}

/// So do the lines they took the place of, each with its proof: a number come back without one would be nobody's.
#[test]
fn lines_taken_back_bring_the_older_ones_and_their_proofs() {
    let mut window = results(120);
    let guide = data(&window, &format!("ai/guides/{}.md", window.ids()[0]));
    let ledger = data(&window, &format!("ai/evidence/{}.json", window.ids()[0]));
    window.click("shootout:write-up");
    window.click("writeup:write");
    let text = fs::read_to_string(&guide).expect("a guide");
    let line = text.lines().find_map(|line| line.strip_prefix("- ")).expect("a line of its own").to_string();
    // As an earlier reading of other hands had it.
    let older = line.replacen(' ', " once ", 1);
    for file in [&guide, &ledger] {
        let had = fs::read_to_string(file).expect("there");
        assert!(had.contains(&line), "{had}");
        fs::write(file, had.replace(&line, &older)).expect("kept");
    }
    window.click("shootout:write-up");
    window.click("writeup:write");
    let mut text = fs::read_to_string(&guide).expect("a guide");
    assert!(!text.contains(&older) && !fs::read_to_string(&ledger).expect("proofs").contains(&older));
    text.push_str("- A line written since.\n");
    fs::write(&guide, text).expect("kept");
    window.click("shell:note");
    let text = fs::read_to_string(&guide).expect("a guide");
    assert!(text.contains(&older) && text.contains("- A line written since.") && !text.contains(&line), "{text}");
    let proofs = fs::read_to_string(&ledger).expect("proofs");
    assert!(proofs.contains(&older) && !proofs.contains(&line), "{proofs}");
}

#[test]
fn a_called_card_is_tried_in_the_builder_and_sided_out() {
    let window = Window::over(Form::Desk, (1920, 6000), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(120, View::Results));
    let sides = called(&window, "shootout:side:");
    let tries = called(&window, "shootout:try:");
    assert!(!sides.is_empty() && !tries.is_empty(), "{:#?}", window.said());
    press(&mut window, &tries[0].clone());
    window.go(PageId::Builder);
    assert_eq!(window.hands.app.builder.deck_id.as_ref(), Some(&window.ids()[0]));
    assert!(window.hands.app.builder.selection.is_some());
    says(&window, "Shootout against Marsh Choir");
    says(&window, "Points of win chance from your Shootout answers, with the 95 % range");
    window.go(PageId::Shootout);
    let (first, card) = sides[0].strip_prefix("shootout:side:").and_then(|of| of.split_once(':')).expect("a card");
    let (first, card) = (first == "true", card.parse::<i32>().expect("a passcode"));
    press(&mut window, &sides[0].clone());
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    let webs = window.hands.app.held::<Webs>().expect("webs");
    let turn = if first { Turn::First } else { Turn::Second };
    assert_eq!((webs.editor.turn, webs.siding_out), (turn, None));
    let me = webs.deck(&window.ids()[0]).expect("kept").clone();
    let siding = neue_pages::webs::siding_of(&window.hands.app, &me);
    let plan = siding.against(Some(&window.ids()[1]), None).expect("a matchup").plan(turn).clone();
    assert!(plan.out.iter().any(|id| id.0 == card), "one copy of it is out: {plan:?}");
    // Its worth stands on the board, from the results its page has.
    says(&window, "−");
    // The plan is another than the hands were dealt under: the deck is read again (B128), and its results with it.
    window.go(PageId::Shootout);
    for _ in 0..3 {
        wait(&mut window);
    }
    assert_eq!(s(&window).input.as_ref().and_then(|i| i.mine[usize::from(!first)].as_ref()), Some(&plan));
    assert!(s(&window).results.is_some());
}

#[test]
fn the_event_s_rows_say_shootout_s_rates_once_they_are_read() {
    let mut window = results(60);
    window.hands.app.with(|s: &mut Shootouts, app| {
        s.show_results();
        s.settle(app);
    });
    common::demo::prep(&mut window.hands.app);
    window.hands.app.with(|webs: &mut Webs, _| webs.view = neue_pages::webs::View::Event);
    window.go(PageId::Format);
    let rates = &s(&window).results.as_ref().expect("results").win_rates;
    let of = |stratum| rates.iter().find(|(own, _)| *own == stratum).expect("read").1.value.round_ties_even();
    let (first, second) = (of(Stratum::G1First), of(Stratum::G1Second));
    says(&window, &format!("Shootout, Game 1: {first}% first · {second}% second"));
    assert_eq!(window.said().iter().filter(|w| w.starts_with("Shootout, Game 1")).count(), 1);
}

#[test]
fn a_phone_s_results_show_one_situation_at_a_time() {
    let window = Window::over(Form::Phone { tall: true }, (1080, 9000), 2.625, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(60, View::Results));
    let numbers = |window: &Window, s: Stratum| called(window, &format!("shootout:behind:card:{}:", s.ordinal())).len();
    assert!(numbers(&window, Stratum::G1First) > 0 && numbers(&window, Stratum::G1Second) == 0);
    window.tap("shootout:one");
    assert_eq!(window.menu(), ["Game 1 · going first", "Game 1 · going second"]);
    assert_eq!(window.chosen(), ["Game 1 · going first"]);
    window.tap("menu:shootoutone:G1_SECOND");
    assert!(numbers(&window, Stratum::G1First) == 0 && numbers(&window, Stratum::G1Second) > 0);
}

#[test]
fn the_results_are_written_into_the_guide_with_their_proof_and_taken_back() {
    let mut window = results(120);
    let guide = data(&window, &format!("ai/guides/{}.md", window.ids()[0]));
    window.click("shootout:write-up");
    says(&window, "Into the guide of Lantern Parade");
    let lines = called(&window, "writeup:line:").len();
    assert!(lines > 0);
    for i in 0..lines {
        window.click(&format!("writeup:line:{i}"));
    }
    assert_eq!(window.why_not("writeup:write").as_deref(), Some("Turn on a line to write"));
    window.click("writeup:line:0");
    says(&window, "Write 1 line");
    window.click("writeup:write");
    assert!(!window.hands.app.dialog_open());
    assert_eq!(note(&window), "1 line written into the guide of Lantern Parade, each with its proof.");
    let text = fs::read_to_string(&guide).expect("a guide");
    assert_eq!(text.lines().filter(|l| l.starts_with("- ")).count(), 1, "{text}");
    let ledger = data(&window, &format!("ai/evidence/{}.json", window.ids()[0]));
    let proofs = fs::read_to_string(&ledger).expect("proofs");
    assert!(proofs.contains("\"shootout\""), "{proofs}");
    // Again, and the lines it wrote before are replaced.
    window.click("shootout:write-up");
    window.click("writeup:write");
    let again = fs::read_to_string(&guide).expect("a guide");
    assert_eq!(again.lines().filter(|l| l.starts_with("- ")).count(), lines);
    assert_ne!(fs::read_to_string(&ledger).expect("proofs"), proofs);
    window.click("shell:note");
    assert_eq!(fs::read_to_string(&guide).expect("a guide"), text);
    assert_eq!(fs::read_to_string(&ledger).expect("proofs"), proofs);
    assert_eq!(note(&window), "The guide is as it was.");
}

#[test]
fn a_write_up_whose_proofs_cannot_be_kept_leaves_the_guide_as_it_was() {
    let mut window = results(120);
    let guide = data(&window, &format!("ai/guides/{}.md", window.ids()[0]));
    let ledger = data(&window, &format!("ai/evidence/{}.json", window.ids()[0]));
    fs::create_dir_all(guide.parent().expect("a folder")).expect("made");
    fs::write(&guide, "# A guide\n\n- A line of the person's\n").expect("kept");
    // A folder, and something in it, where the proofs would be.
    fs::create_dir_all(ledger.join("held")).expect("made");
    window.click("shootout:write-up");
    window.click("writeup:write");
    assert!(note(&window).starts_with("The guide could not be written: "), "{}", note(&window));
    assert_eq!(fs::read_to_string(&guide).expect("a guide"), "# A guide\n\n- A line of the person's\n");
    assert!(ledger.join("held").is_dir());
    // One that was never there is not left behind.
    fs::remove_file(&guide).expect("there");
    window.click("shootout:write-up");
    window.click("writeup:write");
    assert!(!guide.exists());
}

#[test]
fn a_guide_or_its_proofs_that_cannot_be_read_are_not_written_over() {
    let mut window = results(120);
    let guide = data(&window, &format!("ai/guides/{}.md", window.ids()[0]));
    let ledger = data(&window, &format!("ai/evidence/{}.json", window.ids()[0]));
    fs::create_dir_all(guide.parent().expect("a folder")).expect("made");
    fs::create_dir_all(ledger.parent().expect("a folder")).expect("made");
    // A letter of another encoding, as an editor may leave one: text to a person, and none to this app.
    let own: &[u8] = b"# A guide\n\n- The caf\xe9 line\n";
    for (unread, other) in [(&guide, &ledger), (&ledger, &guide)] {
        fs::write(unread, own).expect("kept");
        window.click("shootout:write-up");
        window.click("writeup:write");
        assert!(
            note(&window).starts_with("The guide could not be read, so nothing is written over it."),
            "{}",
            note(&window)
        );
        assert_eq!(fs::read(unread).expect("still there"), own);
        assert!(!other.exists());
        fs::remove_file(unread).expect("there");
    }
    // Proofs that were read and say nothing this version knows are as little an empty list (B660).
    let torn = r#"[{"entry":"It opens 40% of"#;
    fs::write(&ledger, torn).expect("kept");
    window.click("shootout:write-up");
    window.click("writeup:write");
    let said = note(&window);
    let named = format!("evidence/{}.json is there but this version of Neue cannot read what it says", window.ids()[0]);
    assert!(said.starts_with(&named) && said.contains("from a backup"), "{said}");
    assert_eq!(fs::read_to_string(&ledger).expect("still there"), torn);
    assert!(!guide.exists());
}

// ---- card against card -----------------------------------------------------------------------------------------------

/// Where everything that says `words` is.
fn said_with(window: &Window, words: &str) -> Vec<[f32; 4]> {
    window.hands.page.readings().into_iter().filter(|r| r.value.contains(words)).map(|r| r.exact).collect()
}

#[test]
fn a_phone_says_the_whole_of_what_two_cards_do() {
    let window = Window::over(Form::Phone { tall: true }, (1080, 9000), 3.0, PageId::Builder);
    let mut window = on(window, None);
    let mine = *s(&window).side_cards().first().expect("a side card");
    window.hands.app.with(|s: &mut Shootouts, app| {
        s.view = View::Versus;
        let own = app.builder.deck.main.first().expect("a card").0;
        (s.versus.card, s.versus.substitute) = (Some(own), Some(mine));
    });
    window.settled();
    key(&mut window, "enter");
    assert!(s(&window).compares());
    for i in 0..8 {
        key(&mut window, ANSWERS[i % 5]);
    }
    key(&mut window, "escape");
    assert_eq!(s(&window).versus.phase, Phase::Results);
    let wide: Vec<f32> = said_with(&window, " of the report's").iter().map(|at| (at[2] - at[0]) / 3.0).collect();
    assert!(!wide.is_empty() && wide.iter().all(|w| *w > 250.0), "{wide:?} in 360");
}

/// B843, as every dialog that scrolls itself does; and its cards are scrolled, in a window that shows a few of them.
#[test]
fn a_substitute_is_looked_for_over_the_keyboard_of_a_phone_lying_down() {
    let mut window = desk(None);
    press(&mut window, "shootout:compare");
    let card = called(&window, "versus:card:")[3].clone();
    window.click(&card);
    window.click("versus:substitute");
    window.hands.low("chooser:find", None);
    // The keyboard put away, some of the cards show, and a finger on them scrolls the rest into sight.
    window.hands.dispatch(Input::Query(""));
    window.hands.app.ime = 0;
    window.hands.lay_out();
    let grid = window.hands.page.targets("scroll:").into_iter().rfind(|(name, _)| name.ends_with("chooser"));
    let (name, r) = grid.expect("its cards");
    assert!(window.hands.page.scroll(&name).is_some_and(|(at, most)| at == 0 && most > 40));
    let across = f32::midpoint(r[0], r[2]);
    window.hands.drag((across, r[3] - 4.0), (across, r[3] - 64.0), 8);
    window.hands.wait(1_500);
    assert!(window.hands.page.scroll(&name).is_some_and(|(at, _)| at > 0), "its cards do not scroll");
}

#[test]
fn two_cards_are_weighed_in_a_log_of_their_own() {
    let mut window = desk(None);
    press(&mut window, "shootout:compare");
    window.is_set(&[("T", "Compare two cards"), ("l", "2 · Its substitute")]);
    assert_eq!(window.why_not("versus:begin").as_deref(), Some("Choose the card to compare."));
    assert_eq!(window.why_not("versus:substitute").as_deref(), Some("Choose the card in your deck first"));
    let card = called(&window, "versus:card:")[3].clone();
    window.click(&card);
    let card: i32 = card.strip_prefix("versus:card:").and_then(|id| id.parse().ok()).expect("a card");
    says(&window, "1 · The card in your deck · Made-up");
    assert_eq!(window.why_not("versus:begin").as_deref(), Some("Choose its substitute."));
    window.click("versus:substitute");
    says(&window, "From your side deck");
    let side = called(&window, "chooser:take:");
    assert!(!side.is_empty());
    let own = s(&window).side_cards();
    // A card on both sides of the deck is no substitute for itself.
    window.hands.app.with(|s: &mut Shootouts, _| {
        s.versus.card = Some(own[0]);
        assert_eq!(s.side_cards(), own[1..]);
        s.versus.card = Some(card);
    });
    window.click("chooser:find");
    window.typed("l");
    says(&window, "From your side deck");
    window.typed("antern");
    says(&window, "Cards");
    assert_eq!(called(&window, "chooser:take:").len(), 1);
    window.hands.dispatch(Input::Query("qqqq"));
    window.hands.lay_out();
    says(&window, "No card matches.");
    window.hands.dispatch(Input::Query(""));
    window.hands.lay_out();
    window.click(&side[0]);
    let substitute = s(&window).versus.substitute.expect("a substitute");
    key(&mut window, "enter");
    assert!(s(&window).compares());
    for i in 0..8 {
        if i == 3 {
            window.key("d");
        }
        key(&mut window, ANSWERS[i % 5]);
    }
    says(&window, "8 hands this session");
    says(&window, " on its own, ");
    key(&mut window, "escape");
    assert_eq!(s(&window).versus.phase, Phase::Results);
    window.is_set(&[("T", "On its own"), ("T", "Beside your other cards"), ("T", "The deck overall")]);
    let own = data(&window, &shootout_paths::versus(&window.ids()[0], None, card, substitute));
    let text = fs::read_to_string(own).expect("a log of its own");
    let log = shootout_log::decode(Some(&text)).expect("a log");
    assert_eq!(log.trials.len(), 8);
    assert_eq!(log.versus.map(|v| (v.card, v.substitute)), Some((card, substitute)));
    assert!(!file(&window, None).exists(), "never the deck's ratings");
    assert_eq!(s(&window).judged(), 0);
    // Every card held with them, then the earlier comparison taken up again.
    let few = window.said().len();
    window.click("versus:partners");
    assert!(window.said().len() > few);
    let sides = s(&window).versus.results.as_ref().expect("results").sides.clone();
    let words: Vec<String> = window.hands.page.readings().into_iter().map(|r| r.value).collect();
    let mut from = 0;
    for side in &sides {
        let mut others: Vec<_> = side.partners.iter().collect();
        others.sort_by(|a, b| b.both.value.total_cmp(&a.both.value));
        for p in others {
            let card = window.hands.app.builder.cards.by_id(neue_core::model::card::CardId(p.partner)).expect("a card");
            let beside = format!("Beside {}: ", card.name);
            let at = words[from..].iter().position(|w| w.starts_with(&beside));
            from += at.unwrap_or_else(|| panic!("{beside} after those it is under")) + 1;
        }
    }
    window.click("versus:partners");
    assert_eq!(window.said().len(), few);
    window.click("versus:partners");
    window.hands.lay_out();
    window.hands.app.scrolls.insert("scroll:shootout".into(), 1e6);
    window.hands.lay_out();
    press(&mut window, "versus:others");
    says(&window, "Earlier comparisons");
    press(&mut window, "versus:earlier:0");
    assert_eq!((s(&window).versus.phase, s(&window).partners), (Phase::Results, false));
    press(&mut window, "versus:begin");
    key(&mut window, "3");
    press(&mut window, "versus:stop");
    assert_eq!(s(&window).versus.results.as_ref().map(|r| r.answered), Some(9));
    key(&mut window, "escape");
    key(&mut window, "escape");
    assert_eq!(s(&window).view, View::Setup);
}

#[test]
fn the_earlier_comparisons_are_listed_the_newest_first() {
    let mut window = desk(None);
    let card = s(&window).deck_cards()[3].0;
    let side = s(&window).side_cards();
    let ids = window.ids();
    let at = |days: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_797_975_000 + days * 86_400);
    // Judged one after another, and the files dated so that the second is the newest and the last the oldest.
    for (substitute, days) in side.iter().zip([2, 3, 1]) {
        window.hands.app.with(|s: &mut Shootouts, app| {
            s.open_versus(app);
            s.compare_card(card);
            s.versus.substitute = Some(*substitute);
            s.compare(app, false);
        });
        wait(&mut window);
        key(&mut window, "3");
        key(&mut window, "escape");
        let path = data(&window, &shootout_paths::versus(&ids[0], None, card, *substitute));
        fs::File::options().write(true).open(path).expect("a log").set_modified(at(days)).expect("dated");
    }
    window.hands.app.with(|s: &mut Shootouts, app| s.versus_setup(app));
    let listed: Vec<i32> = s(&window).versus.earlier.iter().map(|(pick, _)| pick.substitute).collect();
    assert_eq!(listed, [side[1], side[0], side[2]]);
}

#[test]
fn against_an_opponent_two_cards_are_weighed_in_game_one() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:compare");
    says(&window, "Against an opponent the cards are compared in game 1");
    assert_eq!(called(&window, "versus:turn:").len(), 3);
    window.click("versus:turn:1");
    assert_eq!(s(&window).versus.pinned, Some(Stratum::G1First));
    window.click("versus:turn:0");
    assert_eq!(s(&window).versus.pinned, None);
    press(&mut window, "shootout:leave");
    assert_eq!(s(&window).view, View::Setup);
}

// ---- what of Ai needs none -------------------------------------------------------------------------------------------

const NOT_HERE: &str = "Ai cannot work in this window: the app's data folder could not be used";

/// Ai connected to `provider`, by a connection nothing here ever opens.
fn connected(window: &mut Window, provider: &str) {
    let connection = AiConnection {
        id: "made-up".into(),
        provider: provider.into(),
        label: String::new(),
        model: String::new(),
        base_url: None,
        program: None,
        window: None,
        ceiling: TierCeiling { write: "allow".into(), outward: "allow".into(), destructive: "allow".into() },
        advisor: String::new(),
    };
    window.hands.app.update_settings(|s| s.ai.connections = vec![connection]);
    window.settled();
}

#[test]
fn ai_not_connected_is_said_before_anything_is_pressed() {
    const JUDGES: &str = "Connect Ai first: Ai judges hands on a connection of yours.";
    const READS: &str = "Connect Ai first: Ai reads the deck on a connection of yours.";
    const DESK_ALONE: &str = "A plan's command-line app runs on the desktop app only.";
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(40, View::Setup));
    window.is_set(&[("tm", JUDGES), ("tq", "Ask Ai to read the deck")]);
    assert_eq!(window.why_not("shootout:read").as_deref(), Some(READS));
    // Over the interview, under the steps.
    let said = window.said();
    let at = |words: &str| said.iter().position(|w| w.starts_with(words)).unwrap_or_else(|| panic!("no {words}"));
    assert!(at("Ai judges alone") < at(JUDGES) && at(JUDGES) < at("Tell Ai how you judge"));
    connected(&mut window, "claude-code");
    never(&window, "Connect Ai first");
    window.is_set(&[("t", "Ask Ai to read the deck")]);
    assert_eq!(window.why_not("shootout:read"), None);
    // A plan's command-line app is the desk's.
    window.hands.app.android = true;
    window.settled();
    window.is_set(&[("tm", DESK_ALONE)]);
    assert_eq!(window.why_not("shootout:read").as_deref(), Some(DESK_ALONE));
    connected(&mut window, "anthropic");
    never(&window, DESK_ALONE);
    window.hands.app.android = false;
    // An exam that nobody can sit says why.
    window.hands.app.update_settings(|s| s.ai.connections = Vec::new());
    let ask = Ask { teach: Some("early".into()), ..Ask::of(40, View::Setup) };
    let mut window = judged(Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder), Some(1), &ask);
    press(&mut window, "shootout:next");
    assert_eq!(s(&window).view, View::Exam);
    window.is_set(&[("tm", JUDGES)]);
}

#[test]
fn with_no_way_to_a_model_every_press_that_would_ask_ai_says_so() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(40, View::Setup));
    connected(&mut window, "anthropic");
    let mut presses = vec!["shootout:read", "shootout:step:2", "shootout:step:3"];
    presses.retain(|name| window.has(name));
    assert_eq!(presses.len(), 3, "{:#?}", window.said());
    for name in presses {
        window.hands.app.notes = neue_pages::shell::Notes::default();
        let before = log(&window);
        press(&mut window, name);
        assert!(note(&window).contains(NOT_HERE), "{name}: {}", note(&window));
        assert_eq!((log(&window), s(&window).view), (before, View::Setup));
    }
}

#[test]
fn a_calibration_set_is_judged_blind_and_its_exam_waits_for_ai() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(40, View::Setup));
    connected(&mut window, "anthropic");
    says(&window, "Begin the calibration set");
    press(&mut window, "shootout:next");
    assert!(s(&window).running());
    says(&window, "Calibration set · judged blind");
    let (at, of) = s(&window).teach.place().expect("a set");
    assert_eq!(at, 1);
    says(&window, &format!("Hand 1 of {of} · calibration"));
    for _ in 0..of {
        assert!(s(&window).asking.is_none());
        key(&mut window, "3");
        if s(&window).asking.is_some() {
            press(&mut window, "shootout:why:skip");
        }
    }
    assert_eq!(s(&window).view, View::Exam);
    says(&window, NOT_HERE);
    let set: Vec<StoredTrial> =
        kept(&window, Some(1)).trials.into_iter().filter(|t| t.mode.as_deref() == Some("calibration")).collect();
    assert_eq!(set.len(), of);
    assert!(set.iter().all(|t| t.session == set[0].session && t.judge == PERSON));
    press(&mut window, "shootout:exam:back");
    assert_eq!(s(&window).view, View::Setup);
    says(&window, "Start the exam");
    press(&mut window, "shootout:next");
    assert_eq!(s(&window).view, View::Exam);
}

#[test]
fn ai_turned_off_takes_its_whole_part_with_it() {
    let mut window =
        judged(Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder), Some(1), &Ask::of(40, View::Setup));
    window.hands.app.update_settings(|s| s.ai.enabled = false);
    window.settled();
    for words in ["Ai", "Trust", "The rubric", "Teach"] {
        assert!(!window.said().iter().any(|w| w.starts_with(words)), "{words}: {:#?}", window.said());
    }
    key(&mut window, "t");
    assert!(!window.hands.app.dialog_open());
    key(&mut window, "enter");
    key(&mut window, "3");
    never(&window, "Note on the last hand");
}

#[test]
fn a_note_goes_with_the_hand_just_answered() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:begin");
    never(&window, "Note on the last hand");
    key(&mut window, "3");
    window.click("shootout:note:on");
    says(&window, "A note on the hand you just answered");
    never(&window, "Hover a card to read it.");
    assert_eq!(window.why_not("shootout:note:keep").as_deref(), Some("Write a line first"));
    window.click("shootout:in:note");
    window.typed("The starter was stopped");
    window.key("enter");
    wait(&mut window);
    let log = kept(&window, Some(1));
    assert_eq!(log.notes.len(), 1);
    let note = &log.notes[0];
    assert_eq!(
        (&note.trial, note.text.as_str(), &note.question),
        (&log.trials[0].id, "The starter was stopped", &None)
    );
    pages::list_hands(&mut window.hands.app, Behind::All);
    wait(&mut window);
    window.is_set(&[("t", "Note: The starter was stopped")]);
    window.key("escape");
    window.click("shootout:note:on");
    window.click("shootout:in:note");
    window.typed("No");
    window.key("escape");
    assert!(s(&window).teach.note.is_some(), "the field first");
    window.key("escape");
    assert!(s(&window).teach.note.is_none() && s(&window).running());
    assert_eq!(kept(&window, Some(1)).notes.len(), 1);
}

#[test]
fn the_trust_panel_reads_the_answers_kept_and_its_settings_are_kept_with_them() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) });
    key(&mut window, "t");
    says(&window, "Which kinds of hand Ai may judge for you on Lantern Parade against Marsh Choir");
    says(&window, "Going first ");
    let before = log(&window);
    window.click("trust:solo:on");
    assert_eq!(log(&window), before, "it is on already");
    press(&mut window, "trust:solo:off");
    window.click("trust:bar");
    assert_eq!(
        (window.menu(), window.chosen()),
        (vec!["80%".into(), "85%".into(), "90%".into(), "95%".into()], vec!["85%".into()])
    );
    let under = window.at("trust:bar").1;
    let menu = window.at("menu:trustbar:80%").1;
    assert!(menu > under && menu < under + 60.0, "{menu} under {under}");
    press(&mut window, "menu:trustbar:95%");
    window.click("trust:sure");
    press(&mut window, "menu:trustsure:70%");
    let trust = kept(&window, Some(1)).trust.expect("kept");
    assert_eq!((format!("{} {}", trust.bar, trust.sure), trust.solo), ("0.95 0.7".to_string(), false));
    assert_eq!(kept(&window, Some(1)).trials, before.trials, "no answer is touched");
    window.click("trust:details");
    says(&window, "Its certainty");
    says(&window, "What Ai's answers moved");
    press(&mut window, "shootout:behind:ai");
    says(&window, "Every answer of Ai's");
    let listed = s(&window).behind.clone().expect("a list").trials.expect("read");
    assert!(!listed.is_empty() && listed.iter().all(|(t, _)| t.judge == AI));
    assert!(
        !window.has("trials:change:0") && window.has("trials:erase:0"),
        "Ai's answer is not the person's to change"
    );
    window.key("escape");
    says(&window, "Which kinds of hand");
    window.key("escape");
    assert!(!window.hands.app.dialog_open());
}

#[test]
fn the_rubric_is_the_person_s_rules() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) });
    window.click("shootout:rubric");
    says(&window, "No rules yet.");
    // A word three of the notes hold.
    window.is_set(&[("tm", "“trap” · 3 hands")]);
    window.click("rubric:turn:0");
    window.click("rubric:draft");
    window.typed("  A starter alone is a coin flip ");
    window.key("enter");
    let path = data(&window, &shootout_paths::rubric(&window.ids()[0], Some(&window.ids()[1])));
    let text = fs::read_to_string(&path).expect("a rubric");
    assert!(text.contains("- The trap again\n") && text.contains("- A starter alone is a coin flip"), "{text}");
    window.click("rubric:remove:0");
    let text = fs::read_to_string(&path).expect("a rubric");
    assert!(!text.contains("The trap again") && text.contains("coin flip"), "{text}");
    window.click("rubric:done");
    assert!(!window.hands.app.dialog_open());
}

#[test]
fn a_rule_that_cannot_be_kept_is_said_and_a_rubric_that_cannot_be_read_is_left_as_it_is() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let path = data(&window, &shootout_paths::rubric(&window.ids()[0], Some(&window.ids()[1])));
    fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    fs::write(&path, b"# Rubric\n\n- The caf\xe9 rule\n").expect("kept");
    let mut window = judged(window, Some(1), &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) });
    window.click("shootout:rubric");
    window.click("rubric:draft");
    window.typed("A rule");
    window.key("enter");
    assert_eq!(note(&window), "The rubric could not be read, so nothing is written over it.");
    assert_eq!(fs::read(&path).expect("still there"), b"# Rubric\n\n- The caf\xe9 rule\n");
    says(&window, "No rules yet.");
    // A folder, and something in it, where the file would be.
    fs::remove_file(&path).expect("there");
    fs::create_dir_all(path.join("held")).expect("made");
    window.click("rubric:draft");
    window.typed("A rule");
    window.key("enter");
    assert!(note(&window).starts_with("The rubric could not be written: "), "{}", note(&window));
    says(&window, "No rules yet.");
}

#[test]
fn a_reading_of_the_deck_is_the_person_s_to_change_line_by_line() {
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let ids = window.ids();
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
    made_up::priors(&window.hands.app, &ids[0], None);
    let mut window = on(window, None);
    says(&window, "Sets up one engine off one starter, and wins the turn after.");
    let roles = s(&window).stand.as_ref().expect("a deck").roles.clone();
    let read = |window: &Window| {
        let text = fs::read_to_string(data(window, &shootout_paths::priors(&window.ids()[0], None))).expect("kept");
        shootout_priors::decode(Some(&text)).expect("a reading")
    };
    let step = |window: &Window, role: &str| read(window).leans.iter().find(|l| l.role == role).map(|l| (l.step, l.on));
    assert_eq!(step(&window, &roles[0]), Some((2, true)));
    assert_eq!(window.why_not("shootout:lean:more:0").as_deref(), Some("The most it can lean"));
    press(&mut window, "shootout:lean:less:0");
    assert_eq!((step(&window, &roles[0]), read(&window).by.as_str()), (Some((1, true)), "person"));
    press(&mut window, "shootout:lean:more:1");
    assert_eq!(step(&window, &roles[1]), Some((0, true)));
    press(&mut window, "shootout:lean:turn:1");
    assert_eq!(step(&window, &roles[1]), Some((0, false)));
    says(&window, "off");
    // Turned off and then moved, it is on again.
    press(&mut window, "shootout:lean:more:1");
    assert_eq!(step(&window, &roles[1]), Some((1, true)));
    press(&mut window, "shootout:lean:less:1");
    press(&mut window, "shootout:lean:turn:1");
    // A role the reading said nothing of leans from neither, and is on.
    press(&mut window, "shootout:lean:more:4");
    assert_eq!(step(&window, &roles[4]), Some((1, true)));
    press(&mut window, "shootout:pair:turn:0");
    assert!(!read(&window).pairs[0].on);
    press(&mut window, "shootout:read:away");
    assert!(s(&window).priors.is_none());
    says(&window, "Ask Ai to read the deck");
}

// ---- from elsewhere --------------------------------------------------------------------------------------------------

#[test]
fn the_palette_s_rows_turn_to_the_page_and_do_what_they_say() {
    let mut window = desk(None);
    window.go(PageId::Builder);
    run(&mut window, DeskAction::ShootoutStart);
    assert_eq!(window.hands.shell.page(), PageId::Shootout);
    assert!(s(&window).running());
    window.go(PageId::Builder);
    assert!(s(&window).running(), "a session waits for its page");
    run(&mut window, DeskAction::ShootoutStop);
    assert!(!s(&window).running());
}

#[test]
fn a_right_click_reads_no_card() {
    let mut window = desk(None);
    key(&mut window, "enter");
    let card = called(&window, "shootout:card:0:")[0].clone();
    let at = window.at(&card);
    window.click_at(at, Button::Secondary);
    assert_eq!(s(&window).marks.decisive, None);
    assert!(window.hands.app.menu.is_none());
    pages::list_hands(&mut window.hands.app, Behind::All);
    wait(&mut window);
    says(&window, "Every hand");
}

// ---- where things stand and how they are set -------------------------------------------------------------------------

/// Every box called `name`, in the page's order.
fn boxes(window: &Window, name: &str) -> Vec<[f32; 4]> {
    window.hands.page.presses().into_iter().filter(|(press, _)| press.name == name).map(|(_, at)| at).collect()
}

/// The window's pixels: how dark a point is, from ink at 0 to paper at 255.
struct Drawn {
    pixels: Vec<u8>,
    width: usize,
}

impl Drawn {
    fn of(window: &Window) -> Self {
        Drawn { pixels: window.picture(), width: usize::try_from(window.hands.size.0).expect("a width") }
    }

    fn at(&self, x: f32, y: f32) -> u8 {
        self.pixels[(y as usize * self.width + x as usize) * 4]
    }

    fn darkest(&self, x: f32, y: f32) -> u8 {
        let near = [-1.0, 0.0, 1.0];
        near.iter().flat_map(|dx| near.map(|dy| self.at(x + dx, y + dy))).min().unwrap_or(255)
    }
}

const INK: u8 = 40;
const PAPER: u8 = 250;

#[test]
fn every_card_stands_on_one_axis_its_ranges_round_it_and_the_rule_at_zero_unbroken() {
    let window = results(60);
    let r = s(&window).results.clone().expect("results");
    // The widest value or 80 % range end any shown card, draw or pair reaches, rounded up to five, ten at least.
    let cells = r.cards.iter().flat_map(|c| c.cells.iter().chain(&c.drawn)).filter(|(_, c)| c.trials > 0);
    let shown = cells.map(|(_, c)| c.estimate).chain(r.pairs.iter().map(|p| p.estimate));
    let reach =
        shown.fold(10.0_f64, |most, e| most.max(e.value.abs()).max(e.range80().0.abs()).max(e.range80().1.abs()));
    let half = (reach / 5.0).ceil() * 5.0;
    let drawn = Drawn::of(&window);
    let (mut lefts, mut checked) = (Vec::new(), 0);
    for (i, stratum) in r.strata.iter().enumerate() {
        for row in &r.cards {
            let (_, cell) = row.cells.iter().find(|(s, _)| s == stratum).expect("a cell");
            if cell.trials == 0 {
                continue;
            }
            let name = format!("shootout:behind:card:{}:{}", stratum.ordinal(), row.card);
            let [number, plot] = boxes(&window, &name)[..] else { panic!("a number and a plot for {name}") };
            let draw = row.drawn.iter().find(|(s, c)| s == stratum && c.trials > 0).map(|(_, c)| c.estimate);
            let tall = if draw.is_some() { (plot[3] - plot[1]) * 2.0 } else { plot[3] - plot[1] };
            assert_eq!(tall.round() as i32, 26, "{name}");
            // The name, 240; its number to 52; 8; the plot; 8; one more copy's 48; 16 between two situations.
            let wide = (1856.0 - 240.0 - 16.0) / 2.0;
            let left = 32.0 + 240.0 + i as f32 * (wide + 16.0) + 60.0;
            assert_eq!((plot[0].round(), (plot[2] - plot[0]).round()), (left, wide - 116.0), "{name}");
            assert!((number[2] - (left - 8.0)).abs() < 0.51, "{name}: to the right of its column");
            lefts.push(plot[0]);
            let x = |v: f64| plot[0] + ((v / half).clamp(-1.0, 1.0) * 0.5 + 0.5) as f32 * (plot[2] - plot[0]);
            let y = plot[1] + if draw.is_some() { 26.0 * 0.36 } else { 13.0 };
            let e = cell.estimate;
            assert!(drawn.darkest(x(e.value), y) < INK, "{name}: its square");
            for (near, far) in [(e.range80().0, e.range95().0), (e.range80().1, e.range95().1)] {
                let inside = f64::midpoint(near, e.value);
                assert!(drawn.darkest(x(inside), y) < INK, "{name}: its 80 % range");
                // Three pixels tall inside, one past it.
                assert!(drawn.at(x(inside), y - 1.0) < 200 && drawn.at(x(inside), y + 0.9) < 200, "{name}");
                if far.abs() < half && x(far) - x(near) != 0.0 {
                    let thin = f64::midpoint(near, far);
                    let tone = drawn.darkest(x(thin), y);
                    let crosses = (x(thin) - x(0.0)).abs() < 3.0;
                    assert!(crosses || (INK..230).contains(&tone), "{name}: its 95 % range, quiet: {tone}");
                }
            }
            if let Some(e) = draw {
                let name = format!("shootout:behind:drawn:{}:{}", stratum.ordinal(), row.card);
                let [under] = boxes(&window, &name)[..] else { panic!("{name}") };
                assert_eq!((under[0], under[1]), (plot[0], plot[3]), "{name}");
                let y = plot[1] + 26.0 * 0.74;
                assert!(drawn.at(x(e.value), y) > PAPER, "{name}: hollow");
                assert!(drawn.darkest(x(e.value) - 3.5, y) < 100, "{name}: its edge");
            }
            if (x(e.range95().0)..x(e.range95().1)).contains(&x(0.0)) {
                continue;
            }
            assert!((INK..230).contains(&drawn.darkest(x(0.0), plot[1] + 3.0)), "{name}: the rule at zero");
            checked += 1;
        }
    }
    assert!(checked > 0);
    lefts.dedup();
    assert_eq!(lefts.len(), 2, "one column a situation");
}

#[test]
fn a_situation_s_rate_stands_on_nought_to_a_hundred_with_a_tick_at_half() {
    let window = results(60);
    let r = s(&window).results.clone().expect("results");
    let drawn = Drawn::of(&window);
    // Four situations across, two of them waiting, a gutter apart.
    let each = (1856.0 - 3.0 * 16.0) / 4.0;
    for (i, stratum) in r.strata.iter().enumerate() {
        let e = r.win_rates.iter().find(|(s, _)| s == stratum).expect("a rate").1;
        let [number] = boxes(&window, &format!("shootout:behind:rate:{}", stratum.ordinal()))[..] else {
            panic!("one number")
        };
        let left = 32.0 + i as f32 * (each + 16.0);
        assert!((number[0] - left).abs() < 0.01, "{number:?} at {left}");
        // The bar is ten tall, four under the number.
        let y = number[3] + 4.0 + 5.0;
        let x = |v: f64| left + (v / 100.0) as f32 * each;
        assert!(drawn.at(x(e.value), y - 3.0) < INK, "its square stands out of its range");
        assert!(drawn.darkest(x(e.value), y) < INK && drawn.darkest(x(e.range80().0) + 2.0, y) < INK);
        assert!((INK..230).contains(&drawn.darkest(x(50.0), y - 4.0)), "the tick at half");
        assert!(drawn.at(x(20.0), y) > PAPER && drawn.at(x(98.0), y) > PAPER);
    }
    // Each situation's name and scale stand over its own plots, and the rule at zero runs on through a group's row.
    let r = s(&window).results.as_ref().expect("results");
    let said = window.hands.page.readings();
    let cards = said.iter().find(|r| r.value == "Cards, per copy").expect("the cards").exact[1];
    for stratum in &r.strata {
        let name = neue_core::shootout::bench::shootout_words::stratum(*stratum);
        let head = said.iter().find(|r| r.value == name && r.exact[1] > cards).expect("over them").exact;
        let plot = called(&window, &format!("shootout:behind:card:{}:", stratum.ordinal()));
        let plot = boxes(&window, &plot[0])[1];
        assert!((head[0] - plot[0]).abs() < 1.0, "{name}: {head:?} over {plot:?}");
        let group = said.iter().find(|r| r.value == "Made-up extenders" && r.exact[1] > cards).expect("a group").exact;
        let middle = f32::midpoint(plot[0], plot[2]);
        assert!((INK..230).contains(&drawn.darkest(middle, group[1] + 4.0)), "{name}: the rule through a group");
    }
    window.is_set(&[
        ("l", "G1 first"),
        ("t", "Made-up Kettle"),
        ("tq", "Waiting"),
        ("t", "Waiting for Marsh Choir's plan going second."),
        ("lq", "1 more"),
        ("lq", "Card"),
        ("lq", "×3"),
        ("l", "Made-up openers"),
        ("l", "How many of each group the hand opens"),
        ("t", "Decided it:"),
        ("t", "Bricked"),
        ("t", "Out-resourced"),
    ]);
}

#[test]
fn a_hand_s_cards_are_as_large_as_their_room() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:hands:1");
    press(&mut window, "shootout:begin");
    let sizes = |window: &Window, which: &str| -> Vec<(i32, i32)> {
        let cards = called(window, which);
        cards.iter().map(|name| boxes(window, name)[0]).map(|b| ((b[2] - b[0]) as i32, (b[3] - b[1]) as i32)).collect()
    };
    let (mine, theirs) = (sizes(&window, "shootout:card:0:"), sizes(&window, "shootout:card:1:"));
    assert_eq!((mine.len(), theirs.len()), (5, 6), "going first: they have drawn");
    // From theirs' head down to the question, less the reading strip, both heads and what parts them.
    let hands = boxes(&window, "shootout:draw:theirs")[0][1];
    let asked =
        window.hands.page.readings().into_iter().find(|r| r.value == "How does this game go for you?").expect("asked");
    let room = asked.exact[1] - 12.0 - 56.0 - 12.0 - hands - 28.0 * 2.0 - 12.0 * 3.0;
    let ratio = neue_pages::builder::CARD_RATIO;
    let want = |share: f32, role: f32, n: f32| {
        let width = ((room * share - role) * ratio).min((1856.0 - 12.0 * (n - 1.0)) / n);
        ((width + 0.5) as i32, (width / ratio + 0.5) as i32)
    };
    // A last card may lose a pixel or two to the row's rounding.
    let close = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() <= 2 && (a.1 - b.1).abs() <= 1;
    assert!(theirs.iter().all(|size| close(*size, want(0.38, 0.0, 6.0))), "{theirs:?} {:?}", want(0.38, 0.0, 6.0));
    assert!(mine.iter().all(|size| close(*size, want(0.62, 16.0, 5.0))), "{mine:?} {:?}", want(0.62, 16.0, 5.0));
    // In the middle, twelve apart, and theirs over yours.
    let at = |which: &str| called(&window, which).iter().map(|n| boxes(&window, n)[0]).collect::<Vec<_>>();
    let row = at("shootout:card:0:");
    assert!(row.windows(2).all(|two| (two[1][0] - two[0][2] - 12.0).abs() < 1.1), "{row:?}");
    assert!((row[0][0] + row[4][2] - 1920.0).abs() < 2.0);
    assert!(at("shootout:card:1:")[0][3] < row[0][1]);
    window.is_set(&[
        ("l", "Their hand · 6 cards · the 6th is their draw"),
        ("tq", "Made-up openers"),
        ("l", "Why, if you like"),
        ("lq", "answer"),
    ]);
    says(&window, keyed("Shift D", "\u{21e7}D"));
}

/// The page on a comparison, dealt from the studio's answers.
fn compares(window: Window, against: Option<usize>) -> Window {
    compares_after(window, against).0
}

/// The same, and how many answers it was dealt after.
fn compares_after(mut window: Window, against: Option<usize>) -> (Window, usize) {
    for answers in 20..90 {
        window = judged(window, against, &Ask::of(answers, View::Trial));
        if s(&window).dealt.as_ref().is_some_and(|dealt| !dealt.rates()) {
            window.hands.app.notes = neue_pages::shell::Notes::default();
            window.hands.lay_out();
            return (window, answers);
        }
    }
    panic!("no comparison dealt")
}

#[test]
fn two_hands_stand_side_by_side_and_a_press_on_either_opens_with_it() {
    let desk = || Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = compares(desk(), Some(1));
    says(&window, "Which would you rather open with?");
    window.is_set(&[("l", "This hand"), ("l", "Or this hand"), ("lq", "choose")]);
    never(&window, "How does this game go for you?");
    never(&window, "Why, if you like");
    let [left, _] = boxes(&window, "shootout:choose:l")[..] else { panic!("the hand and its words") };
    let [right, _] = boxes(&window, "shootout:choose:r")[..] else { panic!("the hand and its words") };
    assert_eq!((left[0], left[1], right[2]), (32.0, right[1], 1888.0));
    assert_eq!((right[0] - left[2], left[2] - left[0]), (24.0, right[2] - right[0]));
    // Each card as wide as half the page lets five of them be, or six.
    for which in ["shootout:card:2:", "shootout:card:3:"] {
        let cards = called(&window, which);
        assert!(cards.len() >= 5);
        let n = cards.len() as f32;
        let one = boxes(&window, &cards[0])[0];
        let wide = (1856.0 / 2.0 - 24.0 - 24.0 - 6.0 * (n - 1.0)) / n;
        assert!(one[2] - one[0] <= wide + 1.0 && one[2] - one[0] > wide * 0.5, "{one:?} of {wide}");
    }
    // A card says which hand it is of.
    let card = called(&window, "shootout:card:3:")[2].clone();
    let shown =
        s(&window).dealt.as_ref().expect("two hands").pair().map(|(_, right)| right.opening.clone()).expect("two");
    window.key("1");
    assert!(s(&window).dealt.as_ref().is_some_and(|d| !d.rates()), "a number is no answer to it");
    press(&mut window, &card);
    let kept = kept(&window, Some(1)).trials.pop().expect("an answer");
    assert_eq!((kept.kind.as_str(), kept.prefer.as_deref()), ("compare", Some("right")));
    let mut held = kept.right.clone();
    for id in shown {
        let at = held.iter().position(|x| *x == id).expect("the hand on the right");
        held.remove(at);
    }
    // One under the other where there is no room beside.
    let narrow = compares(Window::over(Form::Desk, (900, 1400), 1.0, PageId::Builder), None);
    let (left, right) = (boxes(&narrow, "shootout:choose:l")[0], boxes(&narrow, "shootout:choose:r")[0]);
    assert!((left[0] - right[0]).abs() < 0.01 && left[3] < right[1], "{left:?} {right:?}");
    let mut arrows = compares(desk(), None);
    key(&mut arrows, "left");
    assert_eq!(log(&arrows).trials.last().and_then(|t| t.prefer.clone()).as_deref(), Some("left"));
    // The note on it shows the two again.
    window.click("shootout:note:on");
    says(&window, "Or this hand");
    assert!(called(&window, "shootout:card:8:").len() >= 5);
}

#[test]
fn both_decks_plans_written_are_dealt_and_compared() {
    use neue_core::siding::deck_siding::{DeckSiding, Matchup, SidePlan};
    let mut window = Window::over(Form::Desk, (1920, 7000), 1.0, PageId::Builder);
    let ids = window.ids();
    let decks = [window.deck(&ids[0]), window.deck(&ids[1])];
    for (of, against) in [(0, 1), (1, 0)] {
        let deck = &decks[of].entry.deck;
        let plan = |k: usize| SidePlan {
            out: vec![deck.main[k], deck.main[k + 1]],
            into: deck.side.iter().take(2).copied().collect(),
            ..SidePlan::default()
        };
        let matchup = Matchup {
            id: format!("m{of}"),
            name: decks[against].entry.name.clone(),
            deck_id: Some(ids[against].clone()),
            first: plan(0),
            second: plan(5),
            ..Matchup::default()
        };
        let siding = DeckSiding::default().with_matchup(matchup);
        window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &ids[of], &siding)).expect("kept");
    }
    window.hands.app.with(|webs: &mut Webs, app| webs.reread(app));
    let window = judged(window, Some(1), &Ask::of(80, View::Results));
    never(&window, "Waiting for");
    says(&window, "Your plan:");
    says(&window, "Marsh Choir's plan:");
    says(&window, "on the hands it leaves you, against keeping game one's deck");
    says(&window, "on your win rate, against their game one's deck");
    let r = s(&window).results.as_ref().expect("results");
    assert_eq!((r.strata.len(), r.plans.len()), (4, 2));
    // Each plan under its own situation.
    let said = window.hands.page.readings();
    let heads = said.iter().skip_while(|r| r.value != "Siding plans").map(|r| r.value.as_str()).collect::<Vec<_>>();
    let at = |words: &str| heads.iter().position(|w| *w == words).unwrap_or_else(|| panic!("no {words}"));
    let [first, second] = &r.plans[..] else { panic!("two plans") };
    let points = |plan: &neue_core::shootout::bench::shootout_patterns::PlanResult| {
        let worth = neue_core::shootout::bench::shootout_words::points(plan.yours.expect("it moves cards").value);
        at(&format!("{worth} points"))
    };
    let head = |plan: &neue_core::shootout::bench::shootout_patterns::PlanResult| {
        at(neue_core::shootout::bench::shootout_words::stratum(plan.stratum))
    };
    assert!(head(first) < points(first) && points(first) < head(second) && head(second) < points(second));
    for plan in &r.plans {
        let e = plan.yours.expect("it moves cards");
        let points = neue_core::shootout::bench::shootout_words::points;
        says(&window, &format!("{} points", points(e.value)));
        says(&window, &format!("95 %: {} to {}", points(e.range95().0), points(e.range95().1)));
        let names: Vec<String> = called(&window, &format!("shootout:behind:plan:{}:", plan.stratum.ordinal()));
        assert_eq!(names.len(), 2);
    }
}

#[test]
fn what_is_put_down_as_a_question_or_a_page_is_left() {
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, None, &Ask { why: Some("ask".into()), ..Ask::of(60, View::Trial) });
    let asked = s(&window).asking.clone().expect("a question");
    let before = log(&window);
    says(&window, "They had a trap for my only starter");
    // Esc is Skip: nothing of it is kept, though it was written.
    key(&mut window, "escape");
    assert!(s(&window).asking.is_none() && s(&window).running());
    assert_eq!(log(&window), before);
    assert!(asked.decisive.is_some());
    // A field being written in when the page is turned from is let go.
    key(&mut window, "3");
    window.click("shootout:note:on");
    window.click("shootout:in:note");
    window.typed("Half a");
    window.go(PageId::Builder);
    window.go(PageId::Shootout);
    says(&window, "Half a");
    window.key("escape");
    assert!(s(&window).teach.note.is_none(), "no field had the keys");
}

#[test]
fn a_comparison_that_surprised_is_asked_about_in_names() {
    let mut window = compares(Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder), None);
    key(&mut window, "left");
    let trial = log(&window).trials.pop().expect("a comparison");
    window.hands.app.with(|s: &mut Shootouts, _| {
        s.asking = Some(neue_pages::shootout::WhyAsk {
            trial: trial.clone(),
            question: "Why?".into(),
            tags: Vec::new(),
            decisive: None,
            note: String::new(),
        });
    });
    window.settled();
    says(&window, "You chose the first hand.");
    let named = |ids: &[i32]| {
        let cards = &window.hands.app.builder.cards;
        let name = |id: &i32| cards.by_id(neue_core::model::card::CardId(*id)).expect("a card").name.clone();
        ids.iter().map(name).collect::<Vec<_>>().join(", ")
    };
    says(&window, &format!("First: {}", named(&trial.left)));
    says(&window, &format!("Second: {}", named(&trial.right)));
    never(&window, "Why, if you like");
    window.key("b");
    assert!(s(&window).asking.as_ref().expect("still").tags.is_empty(), "a reason is a rating's");
}

#[test]
fn the_exam_kept_from_another_version_is_read_as_it_was_sat() {
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask { teach: Some("exam".into()), ..Ask::of(60, View::Trial) });
    let exam = s(&window).teach.exam.clone().expect("an exam");
    assert!(exam.of > 20 && exam.agreed <= exam.of && exam.problem.is_none());
    let share = (exam.agreed as f64 / exam.of as f64 * 100.0).round_ties_even();
    window.is_set(&[("T", &format!("{} of {} · {share}%", exam.agreed, exam.of)), ("T", "The first exam")]);
    let counted: usize = exam.by_kind.iter().map(|(.., n)| n).sum();
    assert_eq!(counted, exam.of);
    assert!(exam.by_kind.windows(2).all(|two| two[0].2 >= two[1].2), "the commonest first");
    for (_, agreed, n) in &exam.by_kind {
        says(&window, &format!("{agreed} of {n}"));
    }
    window.click("shootout:trust");
    says(&window, "Which kinds of hand Ai may judge for you");
    window.key("escape");
    key(&mut window, "escape");
    assert_eq!(s(&window).view, View::Setup);
}

#[test]
fn a_first_visit_s_words_are_set_as_kotlin_sets_them() {
    let window = desk(None);
    window.is_set(&[
        ("T", "The deck alone"),
        ("l", "A hand looks like this"),
        ("l", "Which hands"),
        ("tm", "Mixed (recommended)"),
        ("tq", "Going first"),
        ("l", "Ai's reading of the deck"),
        ("tm", "Begin a session"),
        ("lq", keyed("Enter", "\u{21a9}")),
        ("l", "Card against card"),
        ("t", "Compare two cards"),
    ]);
    says(&window, "About ten minutes is a session.");
    says(&window, &neue_core::shootout::teach::teach_steps::line(s(&window).tally(), "Ai"));
    let waiting = desk(Some(1));
    waiting.is_set(&[
        ("l", "Waiting"),
        ("t", "Sided · going first"),
        ("tq", "Waiting for Marsh Choir's plan going second."),
    ]);
}

#[test]
fn a_page_with_ai_on_and_the_deck_unread_offers_what_ai_would_do_in_the_deck_s_own_terms() {
    // The builder's own deck has groups; one that has none is asked for its cards' roles.
    says(&desk(None), "which of the deck's groups likely help a hand");
    let mut window = Window::bare(Form::Desk, (1920, 1400), 1.0);
    window.keep("plain", "Plain", &(0..40).map(|i| i % 14).collect::<Vec<_>>(), None);
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some("plain".into()), None));
    window.go(PageId::Shootout);
    wait(&mut window);
    says(&window, "which of the deck's cards' roles likely help a hand");
    run(&mut window, DeskAction::ShootoutStart);
    key(&mut window, "3");
    key(&mut window, "r");
    says(&window, "Cards");
}

#[test]
fn a_list_of_hands_says_whose_answer_each_is_and_what_explains_it() {
    let tall = || Window::over(Form::Desk, (1920, 9000), 1.0, PageId::Builder);
    let mut window = judged(tall(), Some(1), &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) });
    pages::list_hands(&mut window.hands.app, Behind::All);
    wait(&mut window);
    window.is_set(&[
        ("T", "Every hand"),
        ("l", "Clear win"),
        ("tq", "Ai · audit"),
        ("t", "sure · “Reads as the examples nearest it.”"),
        ("t", "Erase"),
    ]);
    let set = window.set();
    assert!(
        set.iter().any(|w| w.starts_with("t Yours: Made-up "))
            && set.iter().any(|w| w.starts_with("tq Theirs: Made-up "))
    );
    never(&window, "Why: ");
    never(&window, "First: ");
    never(&window, " older.");
    let noted = window.hands.page.readings().iter().filter(|r| r.value == "Note: The trap again").count();
    assert_eq!(noted, 1);
    // Only a reason, a card or a surprise is a why; two hands are listed as two.
    let mut window = judged(tall(), Some(1), &Ask { why: Some("reasons".into()), ..Ask::of(230, View::Results) });
    pages::list_hands(&mut window.hands.app, Behind::All);
    wait(&mut window);
    let set = window.set();
    assert!(set.iter().any(|w| w.starts_with("t Why: ")) && set.contains(&"t Change answer".to_string()));
    let compared = log(&window).trials.iter().rev().take(200).filter(|t| t.kind == "compare").count();
    let firsts = window.hands.page.readings().iter().filter(|r| r.value.starts_with("First: ")).count();
    assert!(compared > 0 && firsts == compared, "{firsts} of {compared}");
    let older = window.hands.page.readings().iter().any(|r| r.value == "And 30 older.");
    assert!(older, "two hundred are listed");
    never(&window, "fairly sure");
}

#[test]
fn a_note_shows_the_hand_it_goes_with() {
    let mut window = desk(Some(1));
    for _ in 0..3 {
        run(&mut window, DeskAction::ShootoutStart);
        key(&mut window, "3");
    }
    window.click("shootout:note:on");
    let trial = log(&window).trials.pop().expect("a hand");
    window.is_set(&[
        ("l", "A note on the hand you just answered"),
        ("l", "Their hand"),
        ("l", "Your hand"),
        ("tq", "What decided it"),
        ("tmq", "Keep"),
    ]);
    assert!(!window.has("shootout:note:on"), "one note at a time");
    assert_eq!(window.why_not("shootout:note:keep").as_deref(), Some("Write a line first"));
    // Their hand's strip, then yours; the turn's draw last of its hand and marked.
    for (which, hand, draw) in
        [(6, trial.opponent.as_ref().expect("theirs"), trial.their_turn_draw), (7, &trial.hand, trial.turn_draw)]
    {
        let cards = called(&window, &format!("shootout:card:{which}:"));
        assert_eq!(cards.len(), hand.len());
        let held: Vec<i32> =
            cards.iter().map(|c| c.rsplit(':').next().and_then(|id| id.parse().ok()).expect("a card")).collect();
        let mut want = hand.clone();
        if let Some(draw) = draw {
            let at = want.iter().position(|id| *id == draw).expect("held");
            want.remove(at);
            want.push(draw);
        }
        assert_eq!(held, want);
        let one = boxes(&window, &cards[0])[0];
        assert_eq!((one[2] - one[0]).round() as i32, 44);
    }
    assert_eq!(window.said().iter().filter(|w| *w == "Draw").count(), 1, "one side has drawn");
}

#[test]
fn the_four_steps_are_told_by_how_far_each_has_come() {
    let ask = Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) };
    let mut window = judged(Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder), Some(1), &ask);
    window.is_set(&[
        ("lq", "01"),
        ("t", "Calibration set"),
        ("l", "Done"),
        ("t", "New set"),
        ("l", "02"),
        ("tm", "Apprentice"),
        ("l", "Next"),
        ("t", "23 of 40 hands · no questions yet"),
        ("l", "In progress"),
        ("t", "Begin a session"),
        ("tm", "Begin an apprentice session"),
        ("l", "Waiting"),
    ]);
    says(&window, "Before the first hand, Ai can read the cards");
    window.click("shootout:rubric");
    window.is_set(&[("tm", "“trap” · 3 hands"), ("tq", "A trap on the starter"), ("tq", "The trap again")]);
    never(&window, "Bricked");
    window.key("escape");
    key(&mut window, "t");
    window.click("trust:details");
    window.is_set(&[("lq", "50%"), ("lq", "100%"), ("l", "your bar"), ("t", "97% of 31"), ("tq", "7 judged alone")]);
    // The bar's word stands under its own place on the scale, 85 % of half to whole.
    let at = |words: &str| {
        let all = window.hands.page.readings();
        all.into_iter().rfind(|r| r.value == words).unwrap_or_else(|| panic!("no {words}")).exact
    };
    let (half, whole, bar) = (at("50%")[0], at("100%")[2], at("your bar"));
    let middle = bar[0] + 32.0;
    let want = half + (whole - half) * 0.7;
    assert!((middle - want).abs() < 14.0, "{middle} for {want}");
    // Each kind's bar: the range on the hands Ai was sure of thick, all of them thin, and the person's bar across it.
    let trust = s(&window).teach.trust.as_ref().expect("read").state.kinds.clone();
    let drawn = Drawn::of(&window);
    let across = |v: f64| half + ((v - 0.5) / 0.5).clamp(0.0, 1.0) as f32 * (whole - half);
    let mut seen = 0;
    for kind in trust.iter().filter(|k| k.pairs > 0.0) {
        let share = format!("{}% of {}", (kind.share().expect("a share") * 100.0).round(), kind.pairs);
        let Some(at) = window.hands.page.readings().into_iter().find(|r| r.value == share) else { continue };
        let y = f32::midpoint(at.exact[1], at.exact[3]);
        assert!(drawn.darkest(across(0.85), y - 5.0) < 140, "{share}: your bar");
        if kind.sure_range.upper > kind.sure_range.lower {
            let middle = f64::midpoint(kind.sure_range.lower.max(0.5), kind.sure_range.upper);
            assert!(drawn.darkest(across(middle), y) < INK, "{share}: the sure range");
        }
        seen += 1;
    }
    assert!(seen > 0);
    // A press the panel's field does not take goes on to the panel.
    window.key("escape");
    assert!(!window.hands.app.dialog_open());
    // A deck never judged is not told of steps; one whose first set waits for its exam is offered it.
    let ask = Ask { teach: Some("early".into()), ..Ask::of(40, View::Setup) };
    let early = judged(Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder), Some(1), &ask);
    early.is_set(&[
        ("l", "01"),
        ("tm", "Calibration set"),
        ("t", "12 hands judged · Ai has not sat its exam"),
        ("lq", "02"),
        ("t", "Apprentice"),
        ("tm", "Start the exam"),
    ]);
}

#[test]
fn an_exam_nothing_was_judged_for_says_so() {
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask { teach: Some("exam".into()), ..Ask::of(60, View::Trial) });
    window.hands.app.with(|s: &mut Shootouts, _| {
        let exam = s.teach.exam.as_mut().expect("an exam");
        (exam.of, exam.agreed) = (0, 0);
        exam.by_kind.clear();
    });
    window.settled();
    window.is_set(&[("tm", "No hand was judged.")]);
    never(&window, "hands agreed with you");
}

#[test]
fn a_reading_and_the_guide_s_lines_are_set_line_by_line() {
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let ids = window.ids();
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
    made_up::priors(&window.hands.app, &ids[0], None);
    let mut window = on(window, None);
    let read = s(&window).priors.clone().expect("a reading");
    let roles = &s(&window).stand.as_ref().expect("a deck").roles;
    let leans = read.leans.iter().filter(|l| roles.contains(&l.role)).map(|l| &l.why);
    let whys: Vec<&String> = leans.chain(read.pairs.iter().map(|p| &p.why)).collect();
    assert_eq!(whys.len(), 6);
    for why in whys {
        window.is_set(&[("tq", why)]);
    }
    window.is_set(&[("t", "−"), ("t", "+"), ("t", "helps a lot"), ("tq", "off")]);
    let both = window.set().into_iter().find(|w| w.starts_with("t Made-up ") && w.contains(" + ")).expect("a pair");
    press(&mut window, "shootout:pair:turn:0");
    assert!(window.set().contains(&both.replacen("t ", "tq ", 1)), "off is quiet");
    let mut window = results(120);
    // A pattern clear of its situation is in medium ink, and no other.
    let r = s(&window).results.as_ref().expect("results");
    let called = neue_core::shootout::bench::shootout_patterns::called(&r.patterns, 0.05);
    let set = window.set();
    assert!(!called.is_empty());
    for row in &r.patterns {
        let heavy = called.iter().any(|(key, _)| *key == row.pattern.key);
        let said = format!("{} {}", if heavy { "tm" } else { "t" }, row.pattern.words);
        assert!(set.contains(&said), "{said}");
    }
    press(&mut window, "shootout:write-up");
    let set = window.set();
    assert!(set.contains(&"tm Write 4 lines".to_string()), "{set:#?}");
    assert!(set.iter().any(|w| w.starts_with("t Card roles: [[Made-up Lantern]]")));
    assert!(set.iter().any(|w| w.starts_with("tq Proof: Shootout · ")));
    press(&mut window, "writeup:line:0");
    says(&window, "Write 3 lines");
    let before = log(&window);
    press(&mut window, "writeup:cancel");
    assert!(!window.hands.app.dialog_open() && log(&window) == before);
}

#[test]
fn the_results_say_what_else_is_called_and_where() {
    // Enough hands that a card is called in more than one situation, or more cards than are told apart.
    let window = results(240);
    let set = window.set();
    let also = set.iter().find(|w| w.starts_with("tq Also called: ")).expect("others");
    assert!(also.ends_with(". A called card's name is set heavier below."), "{also}");
    let r = s(&window).results.as_ref().expect("results");
    let one = r.pairs.iter().find(|p| p.trials > 0);
    if let Some(p) = one {
        let points = neue_core::shootout::bench::shootout_words::points(p.estimate.value);
        window.is_set(&[("t", &points)]);
    }
    // The page's own numbers are in ink, a count of hands beside them quiet.
    let settled = &r.settled;
    says(&window, &format!("{} of {} cards known within", settled.known, settled.of));
    for check in r.checks.iter().filter(|k| k.plain_trials >= 2 && r.win_rates.iter().any(|(s, _)| *s == k.stratum)) {
        window.is_set(&[("tq", &neue_core::shootout::bench::shootout_words::random_check(check))]);
    }
    assert!(set.iter().filter(|w| w.starts_with("lq ") && w.ends_with(" hands")).count() >= 2);
    let few = judged(Window::over(Form::Desk, (1920, 6000), 1.0, PageId::Builder), None, &Ask::of(1, View::Results));
    if s(&few).results.as_ref().expect("results").patterns.is_empty() {
        few.is_set(&[("tq", "No pattern is common enough to read yet.")]);
    }
}

#[test]
fn turning_from_the_page_and_back_keeps_the_session_and_its_place() {
    let mut window = desk(None);
    key(&mut window, "enter");
    key(&mut window, "3");
    window.is_set(&[("lq", "Lantern Parade · The deck alone · 1 hand judged"), ("t", "Stop the session")]);
    window.click("shootout:note:on");
    window.is_set(&[("l", "A note on the hand you just answered")]);
    window.go(PageId::Decks);
    window.go(PageId::Shootout);
    wait(&mut window);
    assert!(s(&window).running() && s(&window).judged() == 1);
}

#[test]
fn a_comparison_s_hands_are_timed_from_when_they_are_shown_and_counted_from_when_it_began() {
    static NOW: AtomicI64 = AtomicI64::new(1_797_975_000_000);
    fn now() -> i64 {
        NOW.load(Ordering::SeqCst)
    }
    let mut window = desk(Some(1));
    window.hands.app.with(|s: &mut Shootouts, _| s.clock = now);
    press(&mut window, "shootout:compare");
    let side = s(&window).side_cards();
    assert!(!side.is_empty() && (1..side.len()).all(|i| !side[..i].contains(&side[i])), "each once: {side:?}");
    let card = called(&window, "versus:card:")[3].clone();
    window.click(&card);
    window.click("versus:substitute");
    let take = called(&window, "chooser:take:")[0].clone();
    window.click(&take);
    // The card chosen again as the deck's own keeps its substitute; the substitute itself chosen lets it go.
    window.click(&card);
    let substitute = s(&window).versus.substitute.expect("kept");
    window.hands.app.with(|s: &mut Shootouts, _| s.compare_card(substitute));
    assert_eq!((s(&window).versus.card, s(&window).versus.substitute), (Some(substitute), None));
    assert!(!s(&window).side_cards().contains(&substitute), "it is no substitute of its own");
    window.settled();
    window.click(&card);
    window.click("versus:substitute");
    window.click(&take);
    key(&mut window, "enter");
    says(&window, "Marsh Choir");
    for took in [4_000, 9_000, 2_500] {
        NOW.fetch_add(took, Ordering::SeqCst);
        key(&mut window, "3");
    }
    let shootouts = s(&window);
    let own = shootout_paths::versus(
        &window.ids()[0],
        Some(&window.ids()[1]),
        shootouts.versus.card.expect("a card"),
        shootouts.versus.substitute.expect("a substitute"),
    );
    let read = |window: &Window| {
        shootout_log::decode(Some(&fs::read_to_string(data(window, &own)).expect("kept"))).expect("a log")
    };
    let log = read(&window);
    assert_eq!(log.trials.iter().map(|t| t.ms).collect::<Vec<_>>(), [Some(4_000), Some(9_000), Some(2_500)]);
    assert_eq!(log.opponent_name.as_deref(), Some("Marsh Choir"));
    assert_eq!((shootouts.versus.answers, shootouts.versus.lasted), (3, 15_500));
    // Stopped and begun again, it is a session of its own.
    press(&mut window, "versus:stop");
    says(&window, "Against Marsh Choir");
    press(&mut window, "versus:begin");
    assert_eq!((s(&window).versus.answers, s(&window).versus.lasted), (0, 0));
    key(&mut window, "1");
    assert_eq!(s(&window).versus.answers, 1);
    assert_eq!(read(&window).trials.len(), 4);
}

#[test]
fn another_deck_takes_with_it_what_was_read_of_the_last() {
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask { teach: Some("exam".into()), ..Ask::of(60, View::Trial) });
    assert!(!s(&window).running());
    let exam = s(&window).teach.exam.as_ref().expect("an exam");
    let agreed: usize = exam.by_kind.iter().map(|(_, agreed, _)| agreed).sum();
    assert_eq!(agreed, exam.agreed);
    let ids = window.ids();
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some(ids[2].clone()), None));
    wait(&mut window);
    assert!(s(&window).teach.exam.is_none());
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some(ids[0].clone()), None));
    wait(&mut window);
    let mut window = judged(window, None, &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Trial) });
    assert!(window.has("shootout:note:on"));
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some(ids[2].clone()), None));
    wait(&mut window);
    run(&mut window, DeskAction::ShootoutStart);
    assert!(s(&window).running() && !window.has("shootout:note:on"), "no hand of this deck was answered");
}

/// Ticks given as the waker asks for them until `there`: the window is drawn again by the one that brings it.
fn woken(window: &mut Window, wakes: &std::sync::mpsc::Receiver<()>, there: impl Fn(&Shootouts) -> bool) {
    while !there(s(window)) {
        wakes.recv_timeout(std::time::Duration::from_secs(59)).expect("nobody woke the window");
        window.hands.app.waker.take();
        let outcome = window.hands.dispatch(Input::Tick);
        assert!(outcome.redraw || !there(s(window)), "it is here and is not drawn");
        window.hands.lay_out();
    }
}

#[test]
fn the_window_is_woken_when_the_hands_are_read_and_drawn_again() {
    let mut window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let (wake, wakes) = std::sync::mpsc::channel();
    window.hands.app.waker.bind(move || {
        let _ = wake.send(());
    });
    let deck = window.ids()[0].clone();
    window.go(PageId::Shootout);
    window.settled();
    window.hands.app.waker.take();
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some(deck), None));
    window.settled();
    woken(&mut window, &wakes, |s| s.stand.is_some());
    window.click("shootout:compare");
    let card = called(&window, "versus:card:")[3].clone();
    window.click(&card);
    window.click("versus:substitute");
    let take = called(&window, "chooser:take:")[0].clone();
    window.click(&take);
    window.click("versus:begin");
    woken(&mut window, &wakes, Shootouts::compares);
    says(&window, "Your hand");
}

#[test]
fn a_deck_s_steps_count_the_hands_of_every_matchup_once() {
    let mut window = desk(Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    for i in 0..3 {
        answered(&mut window, i);
        wait(&mut window);
    }
    assert_eq!(kept(&window, Some(1)).trials.len(), 3, "answered");
    key(&mut window, "escape");
    let ids = window.ids();
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some(ids[0].clone()), None));
    wait(&mut window);
    assert_eq!(s(&window).tally().hands, 3, "the other matchup's");
    run(&mut window, DeskAction::ShootoutStart);
    answered(&mut window, 0);
    wait(&mut window);
    key(&mut window, "escape");
    window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some(ids[0].clone()), None));
    wait(&mut window);
    assert_eq!(s(&window).tally().hands, 4, "each once");
}

#[test]
fn a_reading_that_cannot_be_written_is_said() {
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let ids = window.ids();
    window.hands.app.with(|_: &mut Webs, app| neue_pages::library::step_to(app, &ids[0]));
    made_up::priors(&window.hands.app, &ids[0], None);
    let mut window = on(window, None);
    let path = data(&window, &shootout_paths::priors(&ids[0], None));
    fs::remove_file(&path).expect("there");
    // A folder, and something in it, where the file would be.
    fs::create_dir_all(path.join("held")).expect("made");
    window.click("shootout:lean:less:0");
    assert!(note(&window).starts_with("The reading could not be written: "), "{}", note(&window));
}

#[test]
fn the_cards_hands_brick_with_most_are_named_first() {
    let window = results(120);
    let bricks = &s(&window).reasons.bricks;
    assert!(!bricks.is_empty());
    for stratum in Stratum::ENTRIES {
        let gap = |b: &neue_core::shootout::bench::shootout_reasons::Bricks| b.with_share() - b.without_share();
        let gaps: Vec<f64> = bricks.iter().filter(|(of, ..)| *of == stratum).map(|(.., b)| gap(b)).collect();
        assert!(gaps.windows(2).all(|two| two[0] >= two[1]) && gaps.iter().all(|gap| *gap >= 0.1), "{gaps:?}");
    }
    // After few hands there is less to say, and a card a little over is not said.
    for answers in [20, 40, 60] {
        for (_, card, b) in &s(&results(answers)).reasons.bricks {
            assert!(b.with_share() - b.without_share() >= 0.1, "{card} of {answers}: {b:?}");
        }
    }
}

#[test]
fn the_deck_alone_s_hand_fills_the_room_and_a_draw_is_marked_on_its_card() {
    let mut window = desk(None);
    press(&mut window, "shootout:hands:2");
    press(&mut window, "shootout:begin");
    // Going second, six cards of theirs to keep: as wide as the row lets six be.
    let cards = called(&window, "shootout:card:0:");
    assert_eq!(cards.len(), 6);
    let wide = (1856.0 - 12.0 * 5.0) / 6.0;
    let one = boxes(&window, &cards[0])[0];
    assert!((one[2] - one[0] - wide).abs() < 2.0, "{one:?} of {wide}");
    window.is_set(&[("l", "Draw")]);
    // Its key stands on the draw's action and on the keys' line.
    assert_eq!(window.said().iter().filter(|w| *w == "D").count(), 2);
    window.click("shootout:draw:mine");
    let after = boxes(&window, &called(&window, "shootout:card:0:")[0])[0];
    let wide = (1856.0 - 12.0 * 3.0 - 12.0 * 6.0) / 7.0;
    assert!((after[2] - after[0] - wide).abs() < 2.0, "{after:?} of {wide}");
}

#[test]
fn the_bar_stays_lit_and_answers_over_a_dialog_of_the_page_s() {
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) });
    key(&mut window, "t");
    let veil = window.hands.page.press_at("shell:veil").expect("a veil");
    assert_eq!((veil[0], veil[1], veil[3]), (0.0, 48.0, 1400.0), "under the bar");
    window.is_set(&[("t", "Results"), ("T", "Trust")]);
    // The bar's own press is the page's, and the panel stays.
    press(&mut window, "shootout:results");
    assert_eq!((s(&window).view, window.hands.app.dialog_open()), (View::Results, true));
    // A press on the panel's own is still the panel's, and one on the veil puts it away.
    press(&mut window, "trust:solo:off");
    assert_eq!(kept(&window, Some(1)).trust.map(|t| t.solo), Some(false));
    window.click_at((20.0, 700.0), Button::Primary);
    assert!(!window.hands.app.dialog_open());
}

#[test]
fn a_phone_s_answer_that_needs_a_second_line_has_it() {
    let mut window = phone(None);
    press(&mut window, "shootout:begin");
    let said = window.hands.page.readings();
    let tall = |words: &str| {
        let at = said.iter().find(|r| r.value == words).expect("an answer").exact;
        (at[3] - at[1]) / 2.625
    };
    assert!((tall("Plays through") - 40.0).abs() < 0.5 && (tall("Bricks") - 20.0).abs() < 0.5);
}

#[test]
fn a_tablet_says_what_its_keys_do_only_with_a_keyboard_on_it() {
    let mut window = on(Window::over(Form::Tablet, (2560, 1600), 2.0, PageId::Builder), Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    never(&window, "draw for you");
    never(&window, keyed("Shift D", "\u{21e7}D"));
    window.hands.app.keyboard = true;
    window.settled();
    says(&window, "draw for you");
    says(&window, keyed("Shift D", "\u{21e7}D"));
}

#[test]
fn a_tablet_is_told_to_hold_a_card_and_to_tap_one() {
    let mut window = on(Window::over(Form::Tablet, (2560, 1600), 2.0, PageId::Builder), Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    says(&window, "Hold a card to read it.");
    says(&window, "Tap the card that decided it");
    never(&window, "Hover");
    never(&window, "Click");
}

/// What of the head is narrower or shorter than its words need, on a window `wide` dp across.
fn squeezed(wide: i32, view: View) -> Vec<String> {
    let window = Window::over(Form::Tablet, (wide * 2, 2560), 2.0, PageId::Builder);
    let window = judged(window, Some(1), &Ask::of(40, view));
    let mut out = Vec::new();
    for (name, least) in [("deck", 160.0), ("opponent", 160.0), ("results", 44.0), ("trust", 32.0), ("leave", 60.0)] {
        for (press, at) in window.hands.page.presses() {
            let head = press.name == format!("shootout:{name}");
            if head && ((at[2] - at[0]) / 2.0 < least || at[2] > (wide * 2) as f32) {
                out.push(format!("{wide} {view:?} {name} {:.0}", (at[2] - at[0]) / 2.0));
            }
        }
    }
    out
}

#[test]
fn the_head_has_room_at_every_width_of_a_tablet() {
    let widths = [600, 800, 950, 1000, 1050, 1100, 1200, 1400];
    let out: Vec<_> =
        widths.iter().flat_map(|w| [View::Results, View::Versus].map(|v| squeezed(*w, v))).flatten().collect();
    assert!(out.is_empty(), "{out:#?}");
}

#[test]
fn a_reading_is_read_again_only_while_ai_is_on() {
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let ids = window.ids();
    made_up::priors(&window.hands.app, &ids[0], None);
    window.hands.app.update_settings(|s| s.ai.enabled = false);
    let window = on(window, None);
    assert_eq!(window.why_not("shootout:read").as_deref(), Some("Ai is off."));
    assert!(window.has("shootout:read:away"));
}

#[test]
fn the_next_hand_waits_under_the_question_and_its_note_is_held_to_its_length() {
    use neue_core::shootout::bench::shootout_reasons::NOTE_MAX;
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, None, &Ask::of(60, View::Trial));
    for _ in 0..40 {
        let rates = s(&window).dealt.as_ref().expect("a hand").rates();
        key(&mut window, if rates { "5" } else { "left" });
        if s(&window).asking.is_some() {
            break;
        }
    }
    let asked = s(&window).asking.clone().expect("a question").trial;
    window.click("shootout:in:why");
    window.typed(&"a".repeat(NOTE_MAX as usize + 40));
    assert_eq!(s(&window).asking.as_ref().expect("still").note.len(), NOTE_MAX as usize);
    press(&mut window, "shootout:why:done");
    let next = s(&window).dealt.as_ref().expect("the next hand");
    assert!(!next.rates() || next.mine(0).opening != asked.hand, "the hand asked about is not dealt again");
    // A session begun again has no last hand to put a note on.
    key(&mut window, "escape");
    run(&mut window, DeskAction::ShootoutStart);
    assert!(s(&window).running() && !window.has("shootout:note:on"));
}

#[test]
fn the_key_that_opened_the_trust_panel_closes_it_and_no_other_reaches_the_page() {
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Trial) });
    let before = log(&window);
    key(&mut window, "t");
    says(&window, "Which kinds of hand Ai may judge for you");
    for other in ["3", "r", "b", "d", "enter"] {
        key(&mut window, other);
        assert!(window.hands.app.dialog_open() && s(&window).view == View::Trial, "{other}");
    }
    assert_eq!((log(&window), s(&window).drawn), (before, (0, 0)));
    key(&mut window, "t");
    assert!(!window.hands.app.dialog_open());
    // A list of hands is over the page to every key, R's too: only Esc puts it away.
    pages::list_hands(&mut window.hands.app, Behind::All);
    wait(&mut window);
    key(&mut window, "r");
    key(&mut window, "t");
    assert!(window.hands.app.dialog_open() && s(&window).view == View::Trial);
    window.key("escape");
    assert!(!window.hands.app.dialog_open());
}

#[test]
fn a_hand_is_dated_where_the_device_is() {
    let mut window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    window.hands.app.zone = |_| 5 * 3_600_000 + 1_800_000;
    let mut window = judged(window, None, &Ask::of(3, View::Results));
    pages::list_hands(&mut window.hands.app, Behind::All);
    wait(&mut window);
    // 08:53 by UTC.
    window.is_set(&[("lq", "9 Oct, 14:23")]);
}

#[test]
fn a_comparison_that_cannot_begin_says_why_and_one_stopped_is_over() {
    let mut window = desk(Some(1));
    press(&mut window, "shootout:compare");
    let card = called(&window, "versus:card:")[3].clone();
    window.click(&card);
    window.click("versus:substitute");
    let take = called(&window, "chooser:take:")[0].clone();
    window.click(&take);
    // A situation its bench does not hold, a siding plan deleted say: the pin is carried to what it deals, and shown so (B78).
    window.hands.app.with(|s: &mut Shootouts, _| s.versus.pinned = Some(Stratum::AloneFirst));
    key(&mut window, "enter");
    assert!(s(&window).compares());
    assert_eq!(s(&window).versus.pinned, Some(Stratum::G1First));
    key(&mut window, "3");
    press(&mut window, "versus:stop");
    // Its hands cut off by a power cut: they are left as they are, and that is said.
    let folder = file(&window, Some(1)).parent().expect("a folder").join("versus");
    let kept = fs::read_dir(&folder).expect("kept").next().expect("one").expect("read").path();
    let whole = fs::read_to_string(&kept).expect("the hands");
    let cut = &whole[..whole.len() / 2];
    fs::write(&kept, cut).expect("cut");
    window.hands.app.with(|s: &mut Shootouts, _| {
        (s.versus.phase, s.versus.pinned) = (Phase::Setup, None);
    });
    key(&mut window, "enter");
    assert!(note(&window).contains("cannot read"), "{}", note(&window));
    assert!(!s(&window).versus.thinking && !s(&window).compares());
    assert_eq!(s(&window).versus.phase, Phase::Setup);
    assert_eq!(fs::read_to_string(&kept).expect("still there"), cut);
    fs::write(&kept, whole).expect("put back");
    key(&mut window, "enter");
    assert!(s(&window).compares());
    key(&mut window, "3");
    press(&mut window, "versus:stop");
    assert!(s(&window).versus.dealt.is_none(), "nothing is still being dealt");
    // Opened again it is where it was left: its results stay, and a hand with no session behind it does not.
    let open = |window: &mut Window, phase: Phase| {
        window.hands.app.with(|s: &mut Shootouts, app| {
            (s.view, s.versus.phase) = (View::Setup, phase);
            s.open_versus(app);
        });
        (s(window).view, s(window).versus.phase)
    };
    assert_eq!(open(&mut window, Phase::Results), (View::Versus, Phase::Results));
    assert_eq!(open(&mut window, Phase::Trial), (View::Versus, Phase::Setup));
}

/// Another device's hands come while the page is open: they are read, and the next answer is written beside them, not over
/// them. A session under way takes them in and goes on.
#[test]
fn hands_that_come_by_a_sync_are_read_and_never_written_over() {
    let answered = |window: &mut Window| {
        while !s(window).dealt.as_ref().expect("a hand").rates() {
            press(window, "shootout:choose:l");
        }
        key(window, "1");
        if s(window).asking.is_some() {
            press(window, "shootout:why:skip");
        }
    };
    let came = |window: &mut Window, id: &str| {
        let mut log = kept(window, Some(1));
        let theirs = StoredTrial { id: id.to_string(), ..log.trials[0].clone() };
        log.trials.push(theirs);
        fs::write(file(window, Some(1)), shootout_log::encode(&log).expect("a log")).expect("written");
        neue_pages::shootout::read_again(&mut window.hands.app);
        for _ in 0..3 {
            wait(window);
        }
        wait(window);
    };
    let has = |log: &ShootoutLog, id: &str| log.trials.iter().any(|t| t.id == id);
    let mut window = desk(Some(1));
    press(&mut window, "shootout:begin");
    answered(&mut window);
    came(&mut window, "while it goes");
    assert!(s(&window).running() && has(&log(&window), "while it goes"));
    window.hands.app.with(|s: &mut Shootouts, _| s.stop());
    came(&mut window, "on the results");
    assert!(has(&log(&window), "while it goes") && has(&log(&window), "on the results"));
    assert_eq!(s(&window).view, View::Results);
    assert!(s(&window).results.is_some(), "the results are read again, not left waiting");
    window.hands.app.with(|s: &mut Shootouts, _| s.toggle_results());
    window.settled();
    press(&mut window, "shootout:begin");
    answered(&mut window);
    assert!(has(&kept(&window, Some(1)), "on the results"), "{:?}", kept(&window, Some(1)).trials.len());
}

/// A window whose data folder could not be used says that, and not to connect what no key could be kept for.
#[test]
fn with_no_folder_the_folder_is_what_is_said_and_not_the_connection() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(40, View::Setup));
    says(&window, "Connect Ai first: Ai judges hands on a connection of yours.");
    window.hands.app.folder = None;
    window.settled();
    says(&window, NOT_HERE);
    never(&window, "Connect Ai first");
    assert!(window.why_not("shootout:read").is_some_and(|why| why.contains(NOT_HERE)));
}

/// Every card of every hand asked about is on show whole, on phones lying down of three sizes: one hand, theirs over yours,
/// and two to choose from. Kotlin asks there about hands it does not show (B105).
#[test]
fn a_phone_lying_down_shows_the_hands_it_asks_about() {
    let whole = |window: &Window, density: f32, of: &str| {
        let cards =
            window.hands.page.presses().into_iter().filter(|(press, _)| press.name.starts_with("shootout:card:"));
        let cards: Vec<(String, [f32; 4])> = cards.map(|(press, at)| (press.name.clone(), at)).collect();
        assert!(cards.len() >= 5, "{of}: {cards:?}");
        for (name, shown) in &cards {
            let all = window.hands.page.whole(name).expect("drawn");
            let (width, height) = ((shown[2] - shown[0]) / density, (shown[3] - shown[1]) / density);
            let whole = shown.iter().zip(all).all(|(a, b)| (a - b).abs() < 0.5);
            assert!(whole && width >= 24.0 && height >= 34.0, "{of}: {name} shows {shown:?} of {all:?}");
        }
    };
    for against in [None, Some(1)] {
        let mut two_after = None;
        for (size, density) in [((640, 360), 1.0), ((1600, 720), 2.0), ((2402, 1082), 2.625)] {
            let of = format!("{size:?} against {against:?}");
            let lying = || Window::over(Form::Phone { tall: false }, size, density, PageId::Builder);
            let mut window = on(lying(), against);
            // How to begin is there without drawing the page up (B1057).
            let begin = window.hands.page.press_at("shootout:begin").expect("how to begin is in sight");
            assert_eq!(Some(begin), window.hands.page.whole("shootout:begin"), "{of}");
            run(&mut window, DeskAction::ShootoutStart);
            wait(&mut window);
            assert!(s(&window).dealt.as_ref().expect("a hand").rates());
            whole(&window, density, &of);
            for answer in 0..5 {
                let name = format!("shootout:answer:{answer}");
                let (shown, all) = (window.hands.page.press_at(&name), window.hands.page.whole(&name));
                // A window 360 dp high shows the last to under its word, and the rest of it is drawn up.
                let least = if of.starts_with("(2402") { 43.0 } else { 34.0 } * density;
                assert!(shown.is_some_and(|at| at[3] - at[1] >= least), "{of}: {name} shows {shown:?} of {all:?}");
            }
            // The same answers deal the same two hands at every size.
            let window = if let Some(answers) = two_after {
                judged(lying(), against, &Ask::of(answers, View::Trial))
            } else {
                let (window, answers) = compares_after(lying(), against);
                two_after = Some(answers);
                window
            };
            assert!(window.says("Which would you rather open with?"), "{of}");
            whole(&window, density, &format!("{of}, two"));
        }
    }
}

/// B1194: with the system's letters at 200 % the hand had 14 dp or nothing. It keeps its room, whatever is asked of it and whoever
/// it is against, and a finger draws up what is past the window's foot, which answers nothing.
#[test]
fn with_large_letters_the_hands_keep_their_room_on_a_phone_lying_down() {
    let cards = |window: &Window| -> Vec<(String, [f32; 4], [f32; 4])> {
        let cards =
            window.hands.page.presses().into_iter().filter(|(press, _)| press.name.starts_with("shootout:card:"));
        let cards = cards.map(|(press, at)| (press.name.clone(), at));
        cards.filter_map(|(name, at)| window.hands.page.whole(&name).map(|all| (name, at, all))).collect()
    };
    for ((size, letters), against) in [((640, 360), 2.0), ((915, 412), 2.0), ((800, 360), 1.3)]
        .into_iter()
        .flat_map(|of| [None, Some(1)].map(|against| (of, against)))
    {
        for pair in [false, true] {
            let of = format!("{size:?}, letters {letters}, against {against:?}, two {pair}");
            let lying = || {
                let mut window = Window::over(Form::Phone { tall: false }, size, 1.0, PageId::Builder);
                window.hands.app.font_scale = letters;
                window
            };
            let mut window = if pair {
                compares(lying(), against)
            } else {
                let mut window = on(lying(), against);
                run(&mut window, DeskAction::ShootoutStart);
                wait(&mut window);
                window
            };
            assert_eq!(s(&window).dealt.as_ref().expect("a hand").rates(), !pair, "{of}");
            let mut all = BTreeSet::new();
            let in_sight = |window: &Window| -> BTreeSet<String> {
                let whole = |(_, at, all): &(String, [f32; 4], [f32; 4])| at[3] - at[1] >= all[3] - all[1] - 1.0;
                cards(window).into_iter().filter(whole).map(|(name, ..)| name).collect()
            };
            let mut seen = in_sight(&window);
            // Up is a coin flip where nothing is drawn up, and nowhere else.
            let swipes: Vec<String> = window
                .hands
                .page
                .readings()
                .into_iter()
                .map(|r| r.value)
                .filter(|w| w.contains("Swipe right"))
                .collect();
            assert_eq!(swipes.len(), usize::from(!pair), "{of}: {swipes:?}");
            let drawn_up = swipes.iter().any(|w| !w.contains("up for a coin flip"));
            let top = |window: &Window| cards(window).iter().map(|(_, _, all)| all[1]).fold(f32::MAX, f32::min);
            let stood = top(&window);
            let trials = log(&window).trials.len();
            // Over the hands, a little at a time.
            let x = size.0 as f32 * 0.2;
            for stroke in 0..14 {
                let from = size.1 as f32 * 0.7;
                window.hands.finger(0, FingerPhase::Down, (x, from));
                for step in 1..=4 {
                    window.hands.clock += 16;
                    window.hands.finger(0, FingerPhase::Moved, (x, from - 15.0 * step as f32));
                }
                window.hands.clock += 200;
                window.hands.finger(0, FingerPhase::Moved, (x, from - 60.0));
                window.hands.finger(0, FingerPhase::Up, (x, from - 60.0));
                window.settled();
                assert!(stroke > 0 || pair || drawn_up == (top(&window) < stood), "{of}: {drawn_up}");
                seen.extend(in_sight(&window));
                for (name, _, at) in cards(&window) {
                    assert!(at[3] - at[1] >= 38.0, "{of}: {name} is {at:?}");
                    all.insert(name);
                }
            }
            let hands = 1 + usize::from(pair) + usize::from(against.is_some());
            assert!(all.len() >= 5 * hands, "{of}: {all:?}");
            assert_eq!(seen, all, "{of}: every card is reached");
            // Nor does one that goes across first, which is the page's, and then up.
            wait(&mut window);
            if drawn_up {
                let from = (x, size.1 as f32 * 0.65);
                window.hands.finger(0, FingerPhase::Down, from);
                for to in [(20.0, 0.0), (24.0, -60.0), (24.0, -120.0)] {
                    window.hands.clock += 16;
                    window.hands.finger(0, FingerPhase::Moved, (from.0 + to.0, from.1 + to.1));
                }
                window.hands.finger(0, FingerPhase::Up, (from.0 + 24.0, from.1 - 120.0));
                wait(&mut window);
            }
            assert!(
                pair || !drawn_up || log(&window).trials.len() == trials && s(&window).asking.is_none(),
                "{of}: it answered"
            );
        }
    }
}

/// Reading a card lying down moves no answer from under the finger, whichever hands are asked about, and nothing says of a pair
/// that a swipe answers it.
#[test]
fn a_card_read_lying_down_leaves_the_answers_where_they_are() {
    let lying = || Window::over(Form::Phone { tall: false }, (800, 360), 1.0, PageId::Builder);
    let swipe = "Hold a card to read it. Swipe right for a win, left for a loss, up for a coin flip.";
    for (against, pair) in [(None, false), (Some(1), false), (None, true), (Some(1), true)] {
        let mut window = if pair {
            compares(lying(), against)
        } else {
            let mut window = on(lying(), against);
            run(&mut window, DeskAction::ShootoutStart);
            window
        };
        let of = format!("against {against:?}, a pair {pair}");
        assert_eq!(s(&window).dealt.as_ref().expect("a hand").rates(), !pair, "{of}");
        assert_eq!(window.says(swipe), !pair, "{of}: {:?}", window.said());
        let names: Vec<String> = if pair {
            vec!["shootout:choose:l".into(), "shootout:choose:r".into()]
        } else {
            (0..5).map(|i| format!("shootout:answer:{i}")).collect()
        };
        let places = |window: &Window| names.iter().map(|name| window.at(name)).collect::<Vec<_>>();
        let before = places(&window);
        let id = s(&window).dealt.as_ref().expect("a hand").mine(0).opening[0];
        window.hands.app.with(|s: &mut Shootouts, _| s.reading = Some(id));
        window.settled();
        says(&window, &window.hands.app.builder.cards.by_id(neue_core::model::card::CardId(id)).expect("a card").name);
        assert_eq!(places(&window), before, "{of}");
        if against.is_some() && !pair {
            press(&mut window, "shootout:strip:away");
            assert_eq!(s(&window).reading, None);
        }
    }
}

/// The next hand's answers begin at their top, wherever the last one's column was drawn up to for a reason.
#[test]
fn the_answers_begin_at_their_top_with_each_hand() {
    let mut window = on(Window::over(Form::Phone { tall: false }, (640, 360), 1.0, PageId::Builder), Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    let first = "shootout:answer:0";
    let top = window.hands.page.press_at(first).expect("the best answer");
    let column = window.hands.page.targets("scroll:shootout:asks:").remove(0).0;
    window.hands.app.scrolls.insert(column, 1e6);
    window.settled();
    assert_ne!(window.hands.page.press_at(first), Some(top), "drawn up");
    window.hands.app.with(|s: &mut Shootouts, _| s.answer(Answer::ENTRIES[2]));
    wait(&mut window);
    for _ in 0..40 {
        let (asking, rates) =
            (s(&window).asking.is_some(), s(&window).dealt.as_ref().is_some_and(neue_pages::shootout::Dealt::rates));
        if asking {
            window.hands.app.with(|s: &mut Shootouts, _| s.close_why(false));
        } else if !rates {
            window.hands.app.with(|s: &mut Shootouts, _| s.prefer(true));
        } else {
            break;
        }
        wait(&mut window);
    }
    assert_eq!(window.hands.page.press_at(first), Some(top));
}

/// Lying down, a card's words are cut short by the strip they stand in, and a finger draws the rest of them up.
#[test]
fn a_finger_reads_a_card_to_its_end() {
    let mut window = on(Window::over(Form::Phone { tall: false }, (780, 390), 1.0, PageId::Builder), None);
    run(&mut window, DeskAction::ShootoutStart);
    wait(&mut window);
    let hand = s(&window).dealt.as_ref().expect("a hand").mine(0).opening.clone();
    window.hands.app.with(|s: &mut Shootouts, _| s.reading = Some(hand[0]));
    window.settled();
    let name = format!("scroll:shootout:read:{}", hand[0]);
    let place = |window: &Window| match window.hands.page.targets(&name).first() {
        Some((_, at)) => *at,
        None => panic!("{name}: {:#?}", window.said()),
    };
    let [left, top, right, bottom] = place(&window);
    assert!(bottom - top >= 50.0 && right - left > 200.0, "{:?}", place(&window));
    let answers = window.at("shootout:answer:0");
    window.hands.app.scrolls.insert(name.clone(), 20.0);
    window.settled();
    assert_eq!((window.at("shootout:answer:0"), place(&window)), (answers, [left, top, right, bottom]));
}

/// Their side starts from its top with each new hand, however far the one before was drawn up (B1194).
#[test]
fn the_hands_of_a_phone_lying_down_start_from_their_top_with_each_new_hand() {
    let mut window = Window::over(Form::Phone { tall: false }, (640, 360), 1.0, PageId::Builder);
    window.hands.app.font_scale = 2.0;
    let mut window = on(window, Some(1));
    run(&mut window, DeskAction::ShootoutStart);
    wait(&mut window);
    let drawn = |window: &Window| {
        window.hands.app.scrolls.iter().filter(|(name, by)| name.contains("shootout:hands") && **by > 0.0).count()
    };
    let top = |window: &Window| {
        let cards =
            window.hands.page.presses().into_iter().filter(|(press, _)| press.name.starts_with("shootout:card:"));
        cards.filter_map(|(press, _)| window.hands.page.whole(&press.name)).map(|all| all[1]).fold(f32::MAX, f32::min)
    };
    let stood = top(&window);
    let at = (128.0, 250.0);
    window.hands.finger(0, FingerPhase::Down, at);
    for step in 1..=6 {
        window.hands.clock += 16;
        window.hands.finger(0, FingerPhase::Moved, (at.0, at.1 - 15.0 * step as f32));
    }
    window.hands.clock += 200;
    window.hands.finger(0, FingerPhase::Up, (at.0, at.1 - 90.0));
    window.settled();
    assert!(top(&window) < stood && drawn(&window) == 1, "it is drawn up");
    let was = log(&window).trials.len();
    run(&mut window, DeskAction::ShootoutAnswer1);
    wait(&mut window);
    assert_eq!(log(&window).trials.len(), was + 1);
    if s(&window).asking.is_some() {
        window.key("escape");
        wait(&mut window);
    }
    assert!(s(&window).asking.is_none());
    let now = top(&window);
    assert!((now - stood).abs() < 1.0, "{now}, and the first stood at {stood}");
}

/// B1345: a rule put in on the page was put on the rubric as the page had last read it, and what was written in it since went.
#[test]
fn a_rule_added_leaves_what_was_written_in_the_rubric_meanwhile() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask { teach: Some("solo".into()), ..Ask::of(60, View::Setup) });
    let path = data(&window, &shootout_paths::rubric(&window.ids()[0], Some(&window.ids()[1])));
    window.click("shootout:rubric");
    fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    fs::write(&path, "# Rubric\n\n- Written in the brain\n").expect("kept");
    window.click("rubric:draft");
    window.typed("The person's");
    window.key("enter");
    let text = fs::read_to_string(&path).expect("a rubric");
    assert!(text.contains("- Written in the brain\n") && text.contains("- The person's"), "{text}");
    says(&window, "Written in the brain");
}

/// Somebody who hears the page judges by its own keys alone: the hand is said as it is dealt with what is asked of it, the answer said
/// back before the next hand, and so is what a key marks or draws. Nobody else is told anything.
#[test]
fn a_session_can_be_judged_by_ear() {
    let mut w = desk(Some(1));
    w.hands.app.listened = true;
    w.settled();
    let cards = |w: &Window| {
        let hand = s(w).dealt.as_ref().expect("a hand").mine(0).opening;
        let name = |id: &i32| w.hands.app.builder.cards.by_id(CardId(*id)).expect("a card").name.clone();
        hand.iter().map(name).collect::<Vec<_>>().join(", ")
    };
    let first = heard(&mut w, "enter");
    assert!(first.contains(&format!("Your hand: {}", cards(&w))) && first.contains("Their hand: "), "{first}");
    assert!(
        first.ends_with(
            "How does this game go for you? 1 Clear win, 2 Lean win, 3 Coin flip, 4 Lean loss, 5 Clear loss."
        )
    );
    assert_eq!(heard(&mut w, "b"), "Bricked.");
    assert_eq!(heard(&mut w, "b"), "Bricked, taken back.");
    let one = cards(&w).split(", ").next().expect("a card").to_string();
    assert_eq!(heard(&mut w, "c"), format!("Decided by {one}."));
    assert!(heard(&mut w, "d").starts_with("Drew "));
    let next = heard(&mut w, "3");
    assert!(next.starts_with("You answered: Coin flip. ") && next.contains(&cards(&w)), "{next}");
    assert!(!next.contains("How does") && !next.contains("Drew") && !next.contains("decided"), "{next}");
    // A card come to says what it does, which a pointer resting on it shows.
    let card = w.hands.app.builder.cards.by_id(CardId(s(&w).dealt.as_ref().expect("a hand").mine(0).opening[0]));
    let text = card.expect("a card").description.replace('\n', " ");
    let page = w.hands.page.said();
    assert!(page.all().iter().any(|said| said.name.starts_with(&next_name(&w)) && said.name.ends_with(&text)));
    w.hands.app.listened = false;
    assert_eq!(heard(&mut w, "3"), "");
}

/// What whoever listens is told as `name` is pressed.
fn heard(w: &mut Window, name: &str) -> String {
    let was: Vec<u64> = w.hands.app.aloud.said().iter().map(|said| said.id).collect();
    key(w, name);
    let now = w.hands.app.aloud.said().into_iter().filter(|said| !was.contains(&said.id));
    now.map(|said| said.name).collect::<Vec<_>>().join(" ")
}

/// A question about the hand just answered comes after what was answered, and the hand after it waits to be said until it is over; two
/// hands to choose from are told as two.
#[test]
fn a_hand_that_waits_is_not_said_before_its_turn() {
    let window = Window::over(Form::Desk, (1920, 1400), 1.0, PageId::Builder);
    let mut w = judged(window, None, &Ask::of(60, View::Trial));
    w.hands.app.listened = true;
    w.settled();
    assert!(s(&w).dealt.as_ref().expect("a hand").rates());
    let said = heard(&mut w, "5");
    let question = s(&w).asking.as_ref().expect("nobody expected that").question.clone();
    assert_eq!(said, format!("You answered: Bricks. {question}"));
    assert_eq!(heard(&mut w, "b"), "Bricked.");
    let next = heard(&mut w, "enter");
    assert!(!s(&w).dealt.as_ref().expect("a hand").rates(), "the next is two hands");
    assert!(next.starts_with("Going ") && !next.contains("ricked") && !next.contains("answered"), "{next}");
    assert!(next.contains("The left hand: ") && next.contains("The right hand: "), "{next}");
    let after = heard(&mut w, "left");
    assert!(after.starts_with("You chose the first hand. Going "), "{after}");
}

fn next_name(w: &Window) -> String {
    let id = s(w).dealt.as_ref().expect("a hand").mine(0).opening[0];
    w.hands.app.builder.cards.by_id(CardId(id)).expect("a card").name.clone()
}

/// On a phone a note has the page to itself: the hand behind it is not said while it is out of sight, and is as it comes back. Ai's answer
/// to two hands is said as its answer to one is.
#[test]
fn a_hand_behind_a_phones_note_is_said_as_it_comes_back() {
    let mut w = phone(Some(1));
    run(&mut w, DeskAction::ShootoutStart);
    w.hands.app.with(|s: &mut Shootouts, _| s.answer(neue_core::shootout::model::trial::Answer::CoinFlip));
    wait(&mut w);
    w.hands.app.with(|s: &mut Shootouts, _| s.note_on_last());
    w.hands.app.listened = true;
    let heard = |w: &mut Window, does: &dyn Fn(&mut Shootouts)| {
        let was: Vec<u64> = w.hands.app.aloud.said().iter().map(|said| said.id).collect();
        w.hands.app.with(|s: &mut Shootouts, _| does(s));
        w.settled();
        let now = w.hands.app.aloud.said().into_iter().filter(|said| !was.contains(&said.id));
        now.map(|said| said.name).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(heard(&mut w, &|_| ()), "");
    let back = heard(&mut w, &|s| s.send_note());
    assert!(back.contains("Your hand: ") && !back.contains("You answered"), "{back}");
    let says = |side: &str| neue_core::shootout::store::shootout_log::AiVerdict {
        prefer: Some(side.into()),
        ..Default::default()
    };
    assert_eq!(heard(&mut w, &|s| s.teach.verdict = Some(says("left"))), "Ai says: The left hand.");
}

/// A wrong number pressed: Ctrl Z opens that answer again. The log keeps the change as a change, with what was said first, and the hand
/// on screen waits as it was.
#[test]
fn ctrl_z_opens_the_last_answer_to_be_changed() {
    let back = |window: &mut Window| {
        window.hands.dispatch(Input::Key("z", true, false, false));
        window.settled();
    };
    let mut window =
        judged(Window::over(Form::Desk, (1920, 1200), 1.0, PageId::Builder), None, &Ask::of(12, View::Setup));
    back(&mut window);
    assert!(window.mentions("No answer of this sitting to change. An older one: Results"), "{:?}", window.said());
    window.key("enter");
    wait(&mut window);
    let was = log(&window).trials.len();
    window.key("1");
    wait(&mut window);
    if s(&window).asking.is_some() {
        window.key("enter");
        wait(&mut window);
    }
    let hand = |window: &Window| s(window).dealt.as_ref().map(|dealt| format!("{:?}", dealt.proposal)).expect("a hand");
    let dealt = hand(&window);
    let first = kept(&window, None).trials.last().expect("the answer").clone();
    assert_eq!(kept(&window, None).trials.len(), was + 1);
    back(&mut window);
    wait(&mut window);
    window.is_set(&[("T", "Your last answer")]);
    let five = window.does("trials:to:");
    assert_eq!(five.len(), 5, "{five:?}");
    let last = common::ai::called(&window, "trials:to:").pop().expect("the worst");
    window.click(&last);
    wait(&mut window);
    assert!(!window.hands.app.dialog_open(), "and it is over");
    let log = kept(&window, None);
    let now = log.trials.iter().find(|t| t.id == first.id).expect("the same hand");
    assert_eq!((now.first.clone(), now.given() == first.given()), (first.answer.clone(), false));
    assert!(now.adjusted.is_some() && log.trials.len() == was + 1, "one answer, changed");
    assert_eq!(hand(&window), dealt, "the hand on screen is the one it was");
}

/// A hand that the person and Ai both judged is one hand wherever the page counts hands, and its two answers are said beside it (B1759).
#[test]
fn a_hand_that_ai_judged_too_is_one_hand() {
    let counts = |window: &Window| {
        let of = |r: &neue_core::shootout::bench::shootout_results::ShootoutResults| {
            let cells: Vec<usize> = r.cards.iter().flat_map(|c| c.cells.iter().map(|(_, cell)| cell.trials)).collect();
            (r.kept, r.fitted, r.counts.iter().map(|(_, n)| *n).collect::<Vec<_>>(), cells)
        };
        of(s(window).results.as_ref().expect("the results"))
    };
    let mut window = results(24);
    let mut log = log(&window);
    log.trials.retain(|t| t.judge == PERSON);
    let mine = log.trials.len();
    let read_again = |window: &mut Window, log: &ShootoutLog| {
        let at = file(window, Some(1));
        fs::create_dir_all(at.parent().expect("a folder")).expect("made");
        fs::write(at, shootout_log::encode(log).expect("words")).expect("written");
        let ids = window.ids();
        window.hands.app.with(|s: &mut Shootouts, app| s.prepare(app, Some(ids[0].clone()), Some(ids[1].clone())));
        wait(window);
        // Read anew as it is opened, from the page it leads back to.
        while s(window).view != View::Results || s(window).results.is_none() {
            press(window, "shootout:results");
        }
    };
    read_again(&mut window, &log);
    let before = counts(&window);
    assert_eq!(before.0, mine);
    never(&window, "answers,");
    let too: Vec<_> = log.trials[..mine / 2].to_vec();
    log.trials.extend(too.into_iter().map(|t| {
        let (id, of) = (format!("ai-{}", t.id), Some(t.id.clone()));
        StoredTrial { id, of, judge: AI.to_string(), ..t }
    }));
    read_again(&mut window, &log);
    assert_eq!(counts(&window), before, "the same hands");
    says(&window, &format!("{} answers, Ai's among them", mine + mine / 2));
}
