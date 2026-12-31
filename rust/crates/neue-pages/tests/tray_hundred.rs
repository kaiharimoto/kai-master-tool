//! Ten nights' questions at once (IMPROVEMENTS 126): a hundred over four decks, answered by the keys alone, and every answer still within reach.

use neue_pages_common as common;

use common::window::Window;
use neue_core::ai::chat::ToolUse;
use neue_core::ai::questions::asking::{self, Ask, Held, Here};
use neue_core::ai::questions::tray::{self, Asker, State, Tray};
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
    let mut w = Window::over(Form::Desk, (1280, 800), 1.0, PageId::Builder);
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
