//! The Shootout page pressed as a window presses it, over the made-up web and the studio's own answers
//! ([`common::shootout`]): a session by keys, clicks and a finger, what it keeps, what the results say and open, card against
//! card, and what of Ai needs none (`ShootoutPage.kt`, `ShootoutResultsView.kt`, `ShootoutVersusView.kt`,
//! `ShootoutTeachViews.kt`, `ShootoutTrustView.kt`, `ShootoutReadingView.kt`). A rating moves by answers alone: every other
//! press is held to that.

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};

use common::shootout::{self as made_up, Ask};
use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::shootout::bench::shootout_results::Behind;
use neue_core::shootout::model::trial::{Answer, Stratum};
use neue_core::shootout::store::shootout_log::{self, AI, PERSON, ShootoutLog, StoredTrial};
use neue_core::shootout::store::{shootout_paths, shootout_priors};
use neue_core::siding::deck_siding::Turn;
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
    says(&window, "Decided it");
    says(&window, "Decided by Made-up");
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

#[test]
fn a_called_card_is_tried_in_the_builder_and_sided_out() {
    let window = Window::over(Form::Desk, (1920, 6000), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(120, View::Results));
    let sides = called(&window, "shootout:side:");
    let tries = called(&window, "shootout:try:");
    assert!(!sides.is_empty() && !tries.is_empty(), "{:#?}", window.said());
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
    window.go(PageId::Shootout);
    press(&mut window, &tries[0].clone());
    window.go(PageId::Builder);
    assert_eq!(window.hands.app.builder.deck_id.as_ref(), Some(&window.ids()[0]));
    assert!(window.hands.app.builder.selection.is_some());
    says(&window, "Shootout against Marsh Choir");
    says(&window, "Points of win chance from your Shootout answers, with the 95 % range");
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
    let proofs = fs::read_to_string(data(&window, &format!("ai/evidence/{}.json", window.ids()[0]))).expect("proofs");
    assert!(proofs.contains("\"shootout\""), "{proofs}");
    // Again, and the lines it wrote before are replaced.
    window.click("shootout:write-up");
    window.click("writeup:write");
    let again = fs::read_to_string(&guide).expect("a guide");
    assert_eq!(again.lines().filter(|l| l.starts_with("- ")).count(), lines);
    window.click("shell:note");
    assert_eq!(fs::read_to_string(&guide).expect("a guide"), text);
}

// ---- card against card -----------------------------------------------------------------------------------------------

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

const NOT_HERE: &str = "is not in this version yet";

#[test]
fn every_press_that_would_ask_ai_says_it_is_not_here() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(40, View::Setup));
    let mut presses = vec!["shootout:read", "shootout:interview", "shootout:step:2", "shootout:step:3"];
    presses.retain(|name| window.has(name));
    assert_eq!(presses.len(), 4, "{:#?}", window.said());
    for name in presses {
        window.hands.app.notes = neue_pages::shell::Notes::default();
        let before = log(&window);
        press(&mut window, name);
        assert!(note(&window).contains(NOT_HERE), "{name}: {}", note(&window));
        assert_eq!((log(&window), s(&window).view), (before, View::Setup));
    }
    window.click("shootout:rubric");
    window.click("rubric:interview");
    assert!(!window.hands.app.dialog_open());
}

#[test]
fn a_calibration_set_is_judged_blind_and_its_exam_waits_for_ai() {
    let window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let mut window = judged(window, Some(1), &Ask::of(40, View::Setup));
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
