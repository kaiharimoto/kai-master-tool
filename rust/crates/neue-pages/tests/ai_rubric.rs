//! Shootout's interview, from the button that begins it to the review of what it wrote: whose matchup it is about, what Ai writes
//! while the page turns elsewhere, and that Undo takes back Ai's words and never the person's.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::time::Duration;

use common::ai::{Made, ai};
use common::shootout::{self as made_up, Ask};
use common::window::{Window, field};
use neue_core::ai::chat::{MODE_CHAT, MODE_RUBRIC, ToolResult, ToolUse};
use neue_core::json::{Element, Object};
use neue_core::shootout::store::shootout_paths;
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::shell::{Notes, PageId};
use neue_pages::shootout::{Shootouts, View};
use neue_pages::tools::{Caller, Host};
use neue_pages::webs::Webs;

const RULE: &str = "A starter with a way past one answer is Good.";

/// Shootout on the first deck, against the second.
fn page(connected: bool) -> (Window, Made) {
    let (mut w, made) = common::ai::window((Form::Desk, (1920, 2400), 1.0));
    if !connected {
        w.hands.app.update_settings(|s| s.ai.connections.clear());
    }
    w.hands.app.with(|webs: &mut Webs, app| webs.open(app, &field()).expect("kept").expect("a web"));
    let ids = w.ids();
    made_up::demo(&mut w.hands.app, &ids[0], Some(&ids[1]), &Ask::of(40, View::Setup));
    w.go(PageId::Shootout);
    (w, made)
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

fn path(w: &Window, against: Option<usize>) -> String {
    let ids = w.ids();
    shootout_paths::rubric(&ids[0], against.map(|at| ids[at].as_str()))
}

fn kept(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read(path).ok().map(|bytes| String::from_utf8(bytes).expect("words"))
}

/// `shootout_rubric`, as the run's thread asks it.
fn writes(w: &mut Window, input: &[(&str, &str)]) -> ToolResult {
    let mut o = Object::default();
    for (key, value) in input {
        o.put(*key, Element::string(*value));
    }
    let call =
        ToolUse { id: "call".into(), name: "shootout_rubric".into(), input: o, extra: None, extra_from: String::new() };
    let waiting = w.hands.app.with(|h: &mut Host, _| h.calls()).ask(call, Caller::default);
    for _ in 0..20_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("it never came back")
}

fn rubric(w: &Window) -> Option<String> {
    w.hands.app.held::<Shootouts>().expect("Shootout").teach.rubric.clone()
}

#[test]
fn it_begins_about_the_matchup_on_the_page_from_each_of_its_ways() {
    let ways: [fn(&mut Window); 3] = [
        |w| press(w, "shootout:interview"),
        |w| {
            press(w, "shootout:rubric");
            press(w, "rubric:interview");
        },
        |w| {
            w.go(PageId::Builder);
            w.hands.dispatch(neue_pages::desk::Input::Key("k", true, false, false));
            w.hands.typed("interview: write how");
            w.key("enter");
            w.settled();
        },
    ];
    for (n, way) in ways.into_iter().enumerate() {
        let (mut w, made) = page(true);
        let (id, names) = (w.ids()[0].clone(), w.names());
        way(&mut w);
        assert!(!w.hands.app.dialog_open() && w.hands.app.settings().ai.panel_open, "way {n}");
        let begun = &made.0.borrow().begun;
        let session = &begun.last().unwrap_or_else(|| panic!("way {n} began nothing")).session;
        assert_eq!((session.mode.as_str(), session.deck_id.as_deref()), (MODE_RUBRIC, Some(&*id)));
        assert_eq!(session.deck_name.as_deref(), Some(&*names[0]));
        let words = format!(
            "Let's write how I judge \u{201c}{}\u{201d} against \u{201c}{}\u{201d} in Shootout. Ask me one question at a time, \
             and write the rubric as we go.",
            names[0], names[1]
        );
        assert_eq!(session.turns[0].text(), words);
        assert!(w.mentions("Writing the Shootout rubric"), "{:?}", w.said());
    }
}

#[test]
fn it_begins_nothing_without_a_deck_and_opens_the_setup_without_a_connection() {
    let (mut w, made) = common::ai::window((Form::Desk, (1920, 2400), 1.0));
    w.hands.app.notes = Notes::default();
    neue_pages::ai::interview::start(&mut w.hands.app);
    let said = w.hands.app.notes.said().map(|n| n.words().to_string());
    assert_eq!(said.as_deref(), Some("Choose a saved deck on Shootout first: the rubric is kept with its trials"));
    assert!(made.0.borrow().begun.is_empty());
    let (mut w, made) = page(false);
    press(&mut w, "shootout:interview");
    assert!(made.0.borrow().begun.is_empty() && ai(&w).session().is_none());
    assert!(w.hands.app.settings().ai.panel_open, "the setup stands in the panel");
}

#[test]
fn what_it_writes_is_that_matchup_s_wherever_the_page_turned() {
    let (mut w, _) = page(true);
    press(&mut w, "shootout:interview");
    let (its, alone) = (path(&w, Some(1)), path(&w, None));
    assert_eq!((kept(&w, &its), kept(&w, &alone)), (None, None));
    // The page goes to the deck on its own while the interview is on.
    let id = w.ids()[0].clone();
    made_up::demo(&mut w.hands.app, &id, None, &Ask::of(4, View::Setup));
    w.settled();
    let done = writes(&mut w, &[("action", "add"), ("text", RULE)]);
    assert!(!done.is_error, "{}", done.content);
    assert!(kept(&w, &its).is_some_and(|text| text.contains(RULE)));
    assert_eq!((kept(&w, &alone), rubric(&w)), (None, None), "the page shows its own");
    // Another conversation, and it is the page's again.
    hands::new_chat(&mut w.hands.app);
    w.settled();
    assert!(w.says("What Ai learned") && w.says("Shootout rubric") && w.says(RULE), "{:?}", w.said());
    press(&mut w, "ai:review:keep");
    let done = writes(&mut w, &[("action", "add"), ("text", "Alone, two starters are enough.")]);
    assert!(!done.is_error, "{}", done.content);
    assert!(kept(&w, &alone).is_some_and(|text| text.contains("two starters")));
    assert_eq!(rubric(&w), kept(&w, &alone));
}

#[test]
fn undo_takes_back_what_ai_wrote_and_leaves_the_person_s_own() {
    let (mut w, _) = page(true);
    press(&mut w, "shootout:interview");
    let its = path(&w, Some(1));
    assert!(!writes(&mut w, &[("action", "add"), ("text", RULE)]).is_error);
    assert_eq!(rubric(&w), kept(&w, &its), "the page shows it as it is written");
    // The person writes a rule of their own while it goes on.
    press(&mut w, "shootout:rubric");
    w.click("rubric:draft");
    w.typed("Mine: never call a hand of five blanks Fine.");
    press(&mut w, "rubric:add");
    press(&mut w, "rubric:done");
    press(&mut w, "ai:finish");
    assert!(w.says("Shootout rubric") && w.says(RULE), "{:?}", w.said());
    assert!(!w.says("Mine: never call a hand of five blanks Fine."), "what the person wrote is no news to them");
    press(&mut w, "ai:review:undo-all");
    let text = kept(&w, &its).expect("theirs is left");
    assert!(text.contains("Mine: never call") && !text.contains(RULE), "{text}");
    assert_eq!(rubric(&w).as_deref(), Some(&*text), "and the page says so");
    assert!(ai(&w).session().is_none_or(|s| s.mode == MODE_CHAT));
}
