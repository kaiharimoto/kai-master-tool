//! Ten nights' questions at once (IMPROVEMENTS 126): a hundred over four decks, answered by the keys alone, and every answer still within reach.

use neue_pages_common as common;

use common::window::Window;
use neue_core::ai::chat::ToolUse;
use neue_core::ai::questions::asking::{self, Ask, Held, Here};
use neue_core::ai::questions::tray::{self, Asker, Deed, State, Tray};
use neue_core::json::{Element, parse};
use neue_pages::builder::Form;
use neue_pages::shell::PageId;
use neue_pages::tools::{Caller, Host};

const DECKS: usize = 4;
const EACH: usize = 25;

/// A word of nobody's language, another for every number.
fn word(n: usize) -> String {
    let parts = ["ba", "ke", "lo", "mi", "nu", "ra", "se", "to", "vi", "zu"];
    [n, n / 10, n / 100].map(|n| parts[n % 10]).concat()
}

/// The `n`th question of a deck, unlike every other.
fn claim(deck: usize, n: usize) -> String {
    let word = |k: usize| word(n * 7 + k * 131 + deck);
    format!("{} {} goes before {} {}", word(1), word(2), word(3), word(4))
}

fn asked(tray: &Tray, claim: String, why: &str, at: usize) -> (Tray, String) {
    let ask = Ask {
        claim,
        why: why.into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "The first line starts with it.".into(),
        does: None,
        by: Asker { who: "crew".into(), run: format!("night-{}", at / 10), task: "t1".into() },
        outside: Vec::new(),
        unlike: String::new(),
    };
    let Held::New(tray, id) = asking::hold(tray, &ask, i64::try_from(at).expect("small")) else { panic!("held") };
    (tray, id)
}

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
    root.write(path, text.as_bytes()).expect("written");
}

/// A window with `trays` in its folder, read as Ai asks one thing more of the open deck, the first.
fn window(trays: &[Tray]) -> Window {
    over(Form::Desk, (1280, 800), 1.0, trays)
}

fn over(form: Form, size: (i32, i32), density: f32, trays: &[Tray]) -> Window {
    let mut w = Window::over(form, size, density, PageId::Builder);
    for (n, tray) in trays.iter().enumerate() {
        w.keep(&tray.deck_id, &format!("Lanterns {n}"), &[1, 2], None);
        put(&w, &format!("ai/{}", tray::path(&tray.deck_id)), &tray::encode(tray).expect("written"));
    }
    w.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.panel_open = true;
        s.ai.connections =
            vec![neue_core::kotlinx::constant(r#"{"id":"c1","provider":"ollama","label":"Lamp","model":"paper"}"#)];
    });
    w.hands.app.builder.deck_id = Some("deck-0".into());
    let input = r#"{"claim":"The newest of all comes last","why":"It is new.","changes":"Nothing much."}"#;
    let Element::Object(input) = parse(input).expect("JSON") else { panic!("an object") };
    let call = ToolUse { id: "t1".into(), name: "hold_question".into(), input, extra: None, extra_from: String::new() };
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let waiting = calls.ask(call, Caller::default);
    let done = std::cell::Cell::new(false);
    w.until("it is held", |_| {
        done.set(done.get() || waiting.now().is_some());
        done.get()
    });
    w.settled();
    w
}

fn key(w: &mut Window, key: &str) {
    w.key(key);
    w.settled();
    w.hands.clock += 200;
}

fn trays(w: &Window) -> Vec<Tray> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    let read = |n: usize| {
        let text = root.read(&format!("ai/{}", tray::path(&format!("deck-{n}")))).ok()?;
        tray::read(std::str::from_utf8(&text).ok()?)
    };
    (0..DECKS).filter_map(read).collect()
}

/// From opening it to the last answer nothing is touched but the keys, four a question at most, and each question on show is answered once.
#[test]
fn a_hundred_are_answered_by_the_keys_alone() {
    let full = |deck: usize| {
        let empty = Tray::of(&format!("deck-{deck}"));
        (0..EACH).fold(empty, |tray, n| asked(&tray, claim(deck, n), "It lost.", n + 1).0)
    };
    let mut w = window(&(0..DECKS).map(full).collect::<Vec<_>>());
    let all = DECKS * EACH + 1;
    assert!(w.mentions(&format!("{all} questions for you")), "{:?}", w.said());
    w.click("ai:tray");
    // The first is walked to: Tab from nowhere, back over the end, to Later.
    for _ in 0..3 {
        w.hands.dispatch(neue_pages::desk::Input::Key("tab", false, true, false));
        w.settled();
    }
    let on = |w: &Window| w.hands.shell.focused().unwrap_or_default().split(':').nth(1).unwrap_or_default().to_string();
    for n in 0..all {
        assert!(w.mentions(&format!("{} left", all - n)) || n + 1 == all, "{n}: {:?}", w.said());
        assert_eq!(on(&w), "later", "{n}");
        // No is one key away and Yes two: every third gets a no.
        for _ in 0..if n % 3 == 0 { 1 } else { 2 } {
            key(&mut w, "tab");
        }
        key(&mut w, "enter");
        assert_eq!(on(&w), if n + 1 == all { "close" } else { "next" }, "{n}");
        if n + 1 < all {
            key(&mut w, "enter");
        }
    }
    let states: Vec<State> = trays(&w).iter().flat_map(|t| t.all().map(|q| t.state(q)).collect::<Vec<_>>()).collect();
    let no = states.iter().filter(|s| **s == State::No).count();
    assert_eq!(
        (states.len(), no, states.iter().filter(|s| **s == State::Yes).count()),
        (all, all.div_ceil(3), all - all.div_ceil(3))
    );
    key(&mut w, "enter");
    assert!(!w.has("tray:close"), "closed by the last of them");
}

/// Nobody has to have a mouse to read a question to its end.
#[test]
fn a_question_longer_than_the_window_is_read_by_the_keys() {
    let (tray, id) = asked(&Tray::of("deck-0"), claim(0, 0), "It lost.", 1);
    let mut tray = tray;
    let long = tray::encode(&tray).expect("written").replace("It lost.", &"It lost every game. ".repeat(300));
    tray = tray::read(&long).expect("read");
    assert!(tray.get(&id).is_some());
    let mut w = window(&[tray]);
    w.click("ai:tray");
    let at = |w: &Window| w.hands.app.scrolled("scroll:dialog:0");
    assert_eq!(at(&w), 0);
    key(&mut w, "down");
    let line = at(&w);
    key(&mut w, "pagedown");
    let page = at(&w);
    assert!(line > 0 && page > line * 3, "{line} {page}");
    key(&mut w, "end");
    let end = at(&w);
    key(&mut w, "down");
    assert!(end > page && at(&w) == end);
    key(&mut w, "pageup");
    assert!(at(&w) < end);
    key(&mut w, "home");
    assert_eq!(at(&w), 0);
    // In the field for the reason they are the words' own.
    w.click("tray:why");
    w.typed("Because");
    let written = at(&w);
    key(&mut w, "home");
    assert_eq!(at(&w), written);
}

/// Whatever the person ever said can be read again and taken back, not the newest alone.
#[test]
fn an_answer_of_long_ago_is_taken_back() {
    let mut tray = Tray::of("deck-0");
    let mut first = String::new();
    for n in 0..70 {
        let (next, id) = asked(&tray, claim(0, n), "It lost.", n + 1);
        let print = next.get(&id).expect("held").print();
        let here = Here { now: 1_000 + i64::try_from(n).expect("small"), on: "Desk", via: "desk" };
        tray = asking::answer(&next, &id, &print, true, "", &here).expect("answered");
        if n == 0 {
            first = id;
        }
    }
    let mut w = window(&[tray]);
    w.click("ai:tray");
    w.click("tray:answered");
    let back = format!("tray:back:{first}");
    let has = |w: &Window| w.hands.page.presses().iter().map(|(p, _)| p.name.clone()).find(|n| n.starts_with(&back));
    assert!(has(&w).is_none());
    key(&mut w, "end");
    w.click("tray:older");
    key(&mut w, "end");
    let name = has(&w).expect("the first of all");
    w.click(&name);
    assert_eq!(trays(&w)[0].get(&first).map(tray::Question::state), Some(State::Open));
    assert!(!w.has("tray:older"));
}

/// On a phone, upright, small or lying down, and with letters twice as large, a question is two taps: what to press after an answer is in sight whole, and
/// the next question begins at its top.
#[test]
fn on_a_phone_a_question_is_two_taps() {
    for (size, density) in [((1080, 2400), 3.0), ((2400, 1080), 3.0), ((720, 1280), 2.0)] {
        for letters in [1.0, 2.0] {
            let long = "It lost every game the other way round, and the playbook says nothing of it. ".repeat(6);
            let why = |n: usize| if n.is_multiple_of(2) { "It lost." } else { &long };
            let tray = (0..5).fold(Tray::of("deck-0"), |tray, n| asked(&tray, claim(0, n), why(n), n + 1).0);
            let mut w = over(Form::Phone { tall: size.1 > size.0 }, size, density, &[tray]);
            w.hands.app.font_scale = letters;
            w.settled();
            w.tap("ai:tray");
            for n in 0..6 {
                let on = format!("{size:?} at {letters}, {n}");
                assert_eq!(w.hands.app.scrolled("scroll:dialog:0"), 0, "{on}");
                let called = |w: &Window, of: &str| {
                    let names = w.hands.page.presses();
                    names.into_iter().map(|(p, _)| p.name.clone()).find(|name| name.starts_with(of))
                };
                let whole = |w: &Window, name: &str| w.hands.page.press_at(name) == w.hands.page.whole(name);
                for of in ["tray:later:", "tray:no:", "tray:yes:"] {
                    let name = called(&w, of).unwrap_or_else(|| panic!("{on}: no {of}"));
                    assert!(whole(&w, &name), "{on}: {of} {:?}", w.hands.page.press_at(&name));
                }
                w.tap(&called(&w, if n % 2 == 0 { "tray:yes:" } else { "tray:no:" }).expect("there"));
                w.settled();
                if n < 5 {
                    assert!(
                        w.has("tray:next") && whole(&w, "tray:next"),
                        "{on}: {:?}",
                        w.hands.page.press_at("tray:next")
                    );
                    w.tap("tray:next");
                    w.settled();
                }
            }
            let left = trays(&w)[0].open().len();
            assert_eq!(left, 0, "{size:?} at {letters}");
        }
    }
}

/// What a swarm wrote on another device is counted as it is asked there: one question about so many things, a deck and a swarm each.
#[test]
fn what_waits_on_another_device_is_counted_as_it_is_asked_there() {
    let wrote = |deck: usize, run: &str, n: usize| Ask {
        claim: claim(deck, n),
        why: "w".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "It stays.".into(),
        does: Some(Deed {
            kind: tray::WROTE.into(),
            of: format!("{run}/{n}"),
            data: format!(r#"{{"desk":"another","at":"Attic","of":"{run}","n":{n},"resource":"guide:deck-{deck}"}}"#),
            key: format!("{run}/{n}"),
            was: String::new(),
            deck: String::new(),
        }),
        by: Asker { who: "crew".into(), run: run.into(), task: "t1".into() },
        outside: vec!["web_fetch https://lamps.example.com".into()],
        unlike: String::new(),
    };
    let of = |runs: &[(usize, &str, usize)]| {
        runs.iter().fold(Tray::of("deck-0"), |tray, (deck, run, n)| {
            match asking::hold(&tray, &wrote(*deck, run, *n), 1) {
                Held::New(tray, _) => tray,
                other => panic!("{other:?}"),
            }
        })
    };
    let there = ". Answer it on \u{201c}Attic\u{201d}, where it was written.";
    for (runs, said) in [
        (vec![(0, "s", 1)], "1 more question"),
        (vec![(0, "s", 1), (0, "s", 2), (0, "s", 3)], "1 more question, about 3 things"),
        (vec![(0, "s", 1), (0, "s", 2), (0, "r", 3)], "2 more questions, about 3 things"),
    ] {
        let mut w = window(&[of(&runs)]);
        w.click("ai:tray");
        assert!(w.said().contains(&format!("{said}{there}")), "{said}: {:?}", w.said());
    }
}
