//! The builder's gestures held to Kotlin's (`docs/rust/R3.md`): each script of `fixtures/ui/builder/gestures/` played
//! through the Rust builder's own hands ([`neue_pages::desk`]) on the made-up scene, at the same fractions of the page,
//! the same frames apart, as the studio played it through Kotlin's (`GestureStudio.kt`). After every step the deck is
//! Kotlin's, by passcode in every section, with the same selection, history, search, lens and arrangement; at the end
//! the page stands where the studio's did, every named element at its bounds, and its pixels are within R3's bound.

mod common;

use std::collections::BTreeSet;

use common::gestures::{Driver, Script, kotlin_log, play, played, scripts};

#[test]
fn every_step_leaves_kotlin_s_deck() {
    let mut wrong = Vec::new();
    for script in scripts() {
        let theirs = kotlin_log(&script.name);
        let (_, ours) = played(&script);
        assert_eq!(theirs.len(), ours.len(), "{}: the studio logged {} steps", script.name, theirs.len());
        for (i, ((step, kotlin), (_, rust))) in theirs.iter().zip(&ours).enumerate() {
            if kotlin != rust {
                wrong.push(format!("{} step {i} {step}:\n    Kotlin {}\n    Rust   {}", script.name, kotlin.0, rust.0));
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "{} scripts leave another deck:\n  {}", wrong.len(), wrong.join("\n  "));
}

/// One reading not where the studio's is: its script, property, words, the studio's bounds and ours.
type NotYet = (&'static str, &'static str, &'static str, [i32; 4], [i32; 4]);

/// What a script's last page says that the Rust page says elsewhere: the list `tests/bounds.rs` keeps for the shots
/// ("New question", a hair wider in Compose's Skia), for the same reason, on every script that ends with the groups out.
/// May only shrink.
const NOT_YET: &[NotYet] = &[
    ("groups-keys", "Text", "New question", [1560, 134, 1649, 154], [1560, 134, 1648, 154]),
    ("groups-gap", "Text", "New question", [1560, 134, 1649, 154], [1560, 134, 1648, 154]),
];

/// Every way `ours` is not `theirs`, less what is listed for `name`.
fn differences(name: &str, theirs: &BTreeSet<common::Read>, ours: &[common::Read]) -> Vec<String> {
    let read = |p: &str, v: &str, b: [i32; 4]| (p.to_string(), v.to_string(), common::milli(b));
    let mut theirs = theirs.clone();
    let mut ours: BTreeSet<common::Read> = ours.iter().cloned().collect();
    for (script, property, words, studio, rust) in NOT_YET.iter().filter(|n| n.0 == name) {
        let (studio, rust) = (read(property, words, *studio), read(property, words, *rust));
        assert!(theirs.remove(&studio), "{script}: {words:?} is listed and not the studio's");
        // The references are Linux's text: there it is said where the list says, elsewhere it may be in either place.
        let said = ours.remove(&rust) || (!cfg!(target_os = "linux") && ours.remove(&studio));
        assert!(said, "{script}: {words:?} is listed and not said where the list says: take it off");
    }
    let show = |r: &common::Read| format!("{} {:?} at {}", r.0, r.1, common::pixels(r.2));
    let mut wrong: Vec<String> = theirs.difference(&ours).map(|r| format!("the studio's {}", show(r))).collect();
    wrong.extend(ours.difference(&theirs).map(|r| format!("ours {}", show(r))));
    wrong
}

#[test]
fn every_script_ends_on_the_studio_s_page() {
    let mut report = Vec::new();
    for script in scripts() {
        let (driver, _) = played(&script);
        let page = driver.laid_out();
        let ours = common::ours(&page);
        let mut said = BTreeSet::new();
        // Two things scrolled out of sight are both read at the empty rectangle, as Compose reads them.
        let twice: Vec<&common::Read> = ours.iter().filter(|r| r.2 != [0; 4] && !said.insert(*r)).collect();
        assert!(twice.is_empty(), "{}: said twice: {twice:?}", script.name);
        let wrong = differences(&script.name, &common::gesture_reference(&script.name), &ours);
        if !wrong.is_empty() {
            report.push(format!("{}: {} differ\n    {}", script.name, wrong.len(), wrong.join("\n    ")));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// A script with each of its steps changed by `change`.
fn changed(name: &str, change: impl Fn(&str) -> String) -> common::gestures::Script {
    let script = scripts().into_iter().find(|s| s.name == name).expect("the script");
    let gestures = script.gestures.split(';').map(&change).collect::<Vec<_>>().join(";");
    common::gestures::Script { gestures, ..script }
}

#[test]
fn a_gesture_read_as_another_or_a_drop_a_card_off_is_noticed() {
    let differs = |script: &common::gestures::Script| {
        let theirs = kotlin_log(&script.name);
        let (_, ours) = played(script);
        theirs.iter().zip(&ours).any(|((_, kotlin), (_, rust))| kotlin != rust)
    };
    // Every script as it is leaves Kotlin's deck.
    for script in scripts() {
        assert!(!differs(&script), "{} leaves another deck", script.name);
    }
    // A right-click read as a click: nothing taken out of the deck.
    assert!(differs(&changed("deck-remove", |s| s.replacen("right@", "left@", 1))));
    // Shift lost on the right-click that asks for another copy: a copy taken out instead.
    assert!(differs(&changed("deck-remove", |s| s.replace("shift-right@", "right@"))));
    // The pool card let go a card's width further along the row.
    assert!(differs(&changed("pool-drag", |s| s.replace(">0.3833,", ">0.4417,"))));
    // The reorder's card let go one card short.
    assert!(differs(&changed("deck-reorder", |s| s.replace(">0.3833,0.7509", ">0.3445,0.7509"))));
    // Redo read as undo.
    assert!(differs(&changed("undo-redo", |s| s.replace("ctrl+shift+z", "ctrl+z"))));
    // The wheel turned the other way over the pool: it stays at the top, and another card is right-clicked in.
    assert!(differs(&changed("pool-wheel", |s| s.replace("0.6000,5", "0.6000,-5"))));
    // Shift dropped over the pool: a list down the page scrolls a turn it should have taken as across.
    assert!(differs(&changed("pool-wheel", |s| s.replace("shift-wheel@", "wheel@"))));
    // The wheel turned the other way over the deck: larger, where it is already as large as it goes.
    assert!(differs(&changed("deck-zoom", |s| s.replacen("0.4000,3", "0.4000,-3", 1))));
    // Shift dropped with the groups out: the deck sized and the gap left as it was.
    assert!(differs(&changed("groups-gap", |s| s.replace("shift-wheel@", "wheel@"))));
    // A notch read as X11's three lines rather than the studio's one: the pool scrolls three times as far.
    let script = scripts().into_iter().find(|s| s.name == "pool-wheel").expect("the script");
    let mut driver = Driver::new(&script);
    driver.wheel.1 = 3.0;
    let (_, ours) = play(driver, &script);
    assert!(kotlin_log("pool-wheel").iter().zip(&ours).any(|((_, kotlin), (_, rust))| kotlin != rust));
}

#[test]
fn a_query_typed_into_the_search_is_the_studio_s() {
    // The studio sets its query in the field; here it is typed: `/`, each letter, and Esc to give the keys back.
    for script in scripts().into_iter().filter(|s| s.query.is_some()) {
        let words = script.query.clone().expect("a query");
        let mut driver = Driver::new(&Script { query: None, ..clone(&script) });
        driver.type_query(&words);
        assert!(!driver.app.builder.search_focused, "Esc gives the keys back");
        let (driver, ours) = play(driver, &script);
        let theirs = kotlin_log(&script.name);
        assert_eq!(theirs.last().map(|t| &t.1), ours.last().map(|o| &o.1), "{}: the deck after typing", script.name);
        let page = driver.laid_out();
        let wrong = differences(&script.name, &common::gesture_reference(&script.name), &common::ours(&page));
        assert!(wrong.is_empty(), "{}: typed, the page differs:\n  {}", script.name, wrong.join("\n  "));
    }
    // Letters typed with the search not given the keys search for nothing; `k` is the groups' key then.
    let script = scripts().into_iter().find(|s| s.name == "query").expect("the query script");
    let mut driver = Driver::new(&Script { query: None, ..clone(&script) });
    driver.input(neue_pages::desk::Input::Typed("ca"));
    driver.input(neue_pages::desk::Input::Key("k", false, false, false));
    assert!(driver.app.builder.query.is_empty() && driver.app.builder.groups_on);
    // Given the keys, `k` is a letter of the search, and Backspace takes it off again.
    driver.input(neue_pages::desk::Input::Key("slash", false, false, false));
    driver.input(neue_pages::desk::Input::Key("k", false, false, false));
    driver.input(neue_pages::desk::Input::Typed("k"));
    assert_eq!((driver.app.builder.query.as_str(), driver.app.builder.groups_on), ("k", true));
    driver.input(neue_pages::desk::Input::Key("backspace", false, false, false));
    assert!(driver.app.builder.query.is_empty());
}

fn clone(script: &Script) -> Script {
    Script { name: script.name.clone(), query: script.query.clone(), gestures: script.gestures.clone() }
}
