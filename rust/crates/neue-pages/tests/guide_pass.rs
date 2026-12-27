//! A writing pass over one chapter: what a model is handed of it and what of its answer may stand, by Kotlin's tests' own names
//! (`ChapterPassTest`), and the dialog from the request to what is kept. Every card and guide here is made up.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::ai::window;
use common::window::Window;
use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::Verdict;
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::helping::{Asker, Ending, Models, Plain, Question, Takes, Watched};
use neue_core::ai::report::book::guide_book::{self, Block, GuideBook};
use neue_core::json;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::reader::pass::{self, Change, Pass};
use neue_pages::reader::{page, shelf};
use neue_pages::shell::App;
use neue_profile::DataRoot;
use tempfile::TempDir;

const RAW: &str = r#"{
    "title":"Deck", "futureRoot":true, "writingStyle":"Stay on the player's side.",
    "chapters":[
        {"id":"one","title":"Why play?","summary":"Make a decision.", "deckPrint":"old",
         "sections":[{"id":"intro","title":"Opening","blocks":[
            {"type":"text","id":"p","text":"You open [[Tin Whistle]] in 58.9% of hands.","future":"keep"},
            {"type":"callout","id":"note","kind":"note","text":"Another point."},
            {"type":"future","text":"Untouchable"}
         ]}]},
        {"id":"two","title":"Deep dive","sections":[{"title":"Unrelated","blocks":[
            {"type":"text","text":"Another chapter"}
        ]}]}
    ]
}"#;

struct Desk {
    app: App,
    _dir: TempDir,
}

impl Desk {
    fn new(raw: &str) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let mut app = common::scene();
        app.folder = Some(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        let desk = Desk { app, _dir: dir };
        desk.write(raw);
        desk
    }

    fn write(&self, text: &str) {
        shelf::write(&self.app, &guide_book::path("first"), text).expect("written");
    }

    fn raw(&self) -> String {
        shelf::read(&self.app, &guide_book::path("first")).expect("the guide's file")
    }
}

fn book(raw: &str) -> GuideBook {
    guide_book::read(Some(raw)).expect("a guide").with_ids()
}

fn of(raw: &str) -> Pass {
    let book = book(raw);
    Pass::new("first", &book, &book.chapters[0]).expect("a chapter with words in it")
}

#[test]
fn a_request_holds_only_this_chapter_and_the_guides_style() {
    let pass = of(RAW);
    let batches = pass.batches();
    assert_eq!(batches.len(), 1);
    let asks = pass.request(batches[0], " Keep the example ");
    assert!(asks.system.contains("Stay on the player's side."), "{}", asks.system);
    let handed = json::parse_strict(&asks.words).expect("JSON");
    let handed = handed.as_object().expect("an object");
    assert_eq!(handed.get("direction").and_then(|d| d.content()), Some("Keep the example"));
    assert!(asks.words.contains("[[Tin Whistle]]"));
    assert!(!asks.words.contains("Another chapter") && !asks.words.contains("Untouchable"), "{}", asks.words);
    let keys: Vec<&str> = pass.lines.iter().map(|line| line.part.key.as_str()).collect();
    assert_eq!(keys, ["summary", "text", "text"]);
    let labels: Vec<&str> = pass.lines.iter().map(|line| line.label.as_str()).collect();
    assert_eq!(labels[1], "Opening \u{b7} Paragraph \u{b7} Text");
}

#[test]
fn every_request_has_the_end_of_a_long_style_and_no_passage_is_cut() {
    let style = format!("{}Last private instruction.", "Keep related sentences together. ".repeat(600));
    let long = "A lantern is lit. ".repeat(300);
    let raw = RAW.replace("Stay on the player's side.", &style).replace("Another point.", long.trim_end_matches(' '));
    let raw = raw.replace("Make a decision.", long.trim_end_matches(' '));
    let pass = of(&raw);
    let batches = pass.batches();
    // The first passage is long, the second short beside it, and the third has no room left there.
    assert_eq!(batches.iter().map(|b| b.len()).collect::<Vec<_>>(), [2, 1]);
    for batch in batches {
        let asks = pass.request(batch, "");
        assert!(asks.system.contains(&style) && !asks.words.contains("Last private instruction."));
    }
}

#[test]
fn a_draft_writes_nothing_and_only_what_is_picked_is_kept() {
    let desk = Desk::new(RAW);
    let pass = of(RAW);
    let answer = "```json\n{\"3\":\"Skip this suggestion.\",\"1\":\"Decide early.\",\
                  \"2\":\"My opponent opens [[Tin Whistle]] in 58.9% of hands.\"}\n```";
    let draft = pass::read(&pass.lines, answer).expect("a draft");
    assert_eq!(draft.iter().map(|c| c.line.number).collect::<Vec<_>>(), [1, 2, 3], "in the chapter's order");
    assert_eq!(desk.raw(), RAW);
    // A change made elsewhere in the guide since is not lost.
    desk.write(&RAW.replace("Another chapter", "Other device"));
    pass.apply(&desk.app, &draft[..2]).expect("kept");
    let now = desk.raw();
    for kept in
        ["Decide early.", "My opponent opens [[Tin Whistle]]", "Other device", "Another point.", "futureRoot", "keep"]
    {
        assert!(now.contains(kept), "{kept}: {now}");
    }
    assert!(now.contains("Untouchable") && !now.contains("Skip this suggestion."));
    assert_eq!(book(&now).chapters[0].deck_print, "old");
}

#[test]
fn hands_and_lists_keep_their_shape() {
    let raw = RAW.replace(
        r#"{"type":"future","text":"Untouchable"}"#,
        r#"{"type":"hands","id":"h","hands":[{"cards":["Tin Whistle"],"verdict":"Keep.","answer":"Wait."}]},
           {"type":"checklist","id":"c","title":"Before play","items":["Draw.","Check."]}"#,
    );
    let desk = Desk::new(&raw);
    let pass = of(&raw);
    let rows = pass::read(&pass.lines, r#"{"4":"Playable.","5":"Hold it.","7":"Check the field."}"#).expect("a draft");
    pass.apply(&desk.app, &rows).expect("kept");
    let blocks = book(&desk.raw()).chapters[0].sections[0].blocks.0.clone();
    let Block::Hands(hands) = &blocks[2] else { panic!("{blocks:?}") };
    assert_eq!((hands.hands[0].verdict.as_str(), hands.hands[0].answer.as_str()), ("Playable.", "Hold it."));
    assert_eq!(hands.hands[0].cards, ["Tin Whistle"]);
    let Block::Checklist(list) = &blocks[3] else { panic!("{blocks:?}") };
    assert_eq!(list.items, ["Draw.", "Check the field."]);
}

#[test]
fn each_cards_note_is_a_passage_of_its_own_and_kept_on_its_card() {
    let raw = RAW.replace(
        r#"{"type":"future","text":"Untouchable"}"#,
        r#"{"type":"cards","id":"k","cards":[{"card":"Tin Whistle","note":"It calls."},
            {"card":"Paper Lamp","note":"It is lit."}]}"#,
    );
    let desk = Desk::new(&raw);
    let pass = of(&raw);
    let labels: Vec<&str> = pass.lines[3..].iter().map(|line| line.label.as_str()).collect();
    assert_eq!(labels, ["Opening \u{b7} Card note \u{b7} Tin Whistle", "Opening \u{b7} Card note \u{b7} Paper Lamp"]);
    let rows = pass::read(&pass.lines, r#"{"5":"It burns."}"#).expect("a draft");
    pass.apply(&desk.app, &rows).expect("kept");
    let blocks = book(&desk.raw()).chapters[0].sections[0].blocks.0.clone();
    let Block::CardNotes(notes) = &blocks[2] else { panic!("{blocks:?}") };
    assert_eq!(notes.cards.iter().map(|c| c.note.as_str()).collect::<Vec<_>>(), ["It calls.", "It burns."]);
}

#[test]
fn a_chapter_changed_since_refuses_everything_picked() {
    let desk = Desk::new(RAW);
    let pass = of(RAW);
    let draft = pass::read(&pass.lines, r#"{"1":"Decide early.","3":"Second edit."}"#).expect("a draft");
    let newer = RAW.replace("Another point.", "Changed elsewhere.");
    desk.write(&newer);
    assert!(pass.apply(&desk.app, &draft).is_err());
    assert_eq!(desk.raw(), newer);
}

#[test]
fn an_answer_that_is_not_what_was_asked_for_is_never_offered() {
    let desk = Desk::new(RAW);
    let pass = of(RAW);
    for bad in [
        "Here you are.",
        "[]",
        r#"{"4":"Outside this chapter"}"#,
        r#"{"01":"Named otherwise"}"#,
        r#"{"1":false}"#,
        r#"{"1":""}"#,
        r#"{"2":"My opponent opens [[Tin Whistle]] in 59% of hands."}"#,
        r#"{"2":"My opponent opens [[Tin Whistle]] in 58.9 hands."}"#,
        r#"{"2":"My opponent opens [[Paper Lantern]] in 58.9% of hands."}"#,
        "{\"1\":\"This is \u{201c}invented evidence\u{201d}.\"}",
        r#"{"1":"A claim (estimate)."}"#,
    ] {
        assert!(pass::read(&pass.lines, bad).is_err(), "{bad}");
    }
    assert_eq!(
        pass::read(&pass.lines, r#"{"1":" Make a decision. "}"#),
        Ok(Vec::new()),
        "what stands there is no change"
    );
    let change = |at: usize, after: &str| Change { line: pass.lines[at].clone(), after: after.into() };
    for bad in
        [vec![change(0, "New"), change(1, "Missing card link")], vec![change(0, "New"), change(0, "Newer")], Vec::new()]
    {
        assert!(pass.apply(&desk.app, &bad).is_err(), "{bad:?}");
    }
    // A passage of another pass is none of this one's.
    let mut other = change(0, "New");
    other.line.label = "Elsewhere".into();
    assert!(pass.apply(&desk.app, &[other]).is_err());
    assert_eq!(desk.raw(), RAW);
}

#[test]
fn a_chapter_only_shown_or_not_written_yet_has_no_pass() {
    let mut shown = book(RAW);
    shown.chapters[0].id = "swarm-progress".into();
    assert_eq!(Pass::new("first", &shown, &shown.chapters[0]), None);
    let planned = book(r#"{"title":"Deck","chapters":[{"id":"plan","title":"Planned"}]}"#);
    assert_eq!(Pass::new("first", &planned, &planned.chapters[0]), None);
    let (one, other) = (book(RAW), book(&RAW.replace("Make a decision.", "Wait.")));
    assert_eq!(Pass::new("first", &one, &other.chapters[0]), None, "a chapter of another guide");
}

// ---- the dialog ------------------------------------------------------------------------------------------------------

/// A made-up model: what it was asked, and what it answers.
struct Made {
    asked: Mutex<Vec<(Asker, Plain)>>,
    ended: Mutex<bool>,
    says: Box<dyn Fn(usize) -> Result<String, String> + Send + Sync>,
}

impl Made {
    fn new(says: impl Fn(usize) -> Result<String, String> + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Made { asked: Mutex::default(), ended: Mutex::default(), says: Box::new(says) })
    }
}

impl Models for Made {
    fn writes(&self, by: &Asker, asks: &Plain, ending: &Ending) -> Option<Result<String, String>> {
        let at = {
            let mut asked = self.asked.lock().expect("held");
            asked.push((by.clone(), asks.clone()));
            asked.len()
        };
        let said = (self.says)(at);
        if matches!(&said, Err(why) if why == "hang") {
            while !ending.over() {
                std::thread::sleep(Duration::from_millis(1));
            }
            *self.ended.lock().expect("held") = true;
            return None;
        }
        Some(said)
    }

    fn question(&self, _: &Asker, _: &Question, _: Takes, _: &Ending) -> Option<Result<(), String>> {
        unreachable!("no question")
    }

    fn delegate(
        &self,
        _: &Asker,
        _: (&str, usize),
        _: &mut dyn ToolRunner,
        _: &Ending,
    ) -> Option<Result<String, String>> {
        unreachable!("no helper")
    }

    fn consult(
        &self,
        _: &Asker,
        _: (&str, &[String]),
        _: &mut i32,
        _: &mut dyn ToolRunner,
        _: &Ending,
    ) -> Option<Result<String, String>> {
        unreachable!("no advisor")
    }

    fn critic(&self, _: &Asker, _: (&CodePackage, &Admission), _: &Ending) -> Option<Verdict> {
        unreachable!("no critic")
    }

    fn watch(&self, _: &Asker, _: &str, _: Option<&str>, _: &Ending) -> Option<Watched> {
        unreachable!("no video")
    }
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

fn guide(w: &Window) -> String {
    shelf::read(&w.hands.app, &guide_book::path("d")).expect("the guide")
}

/// The pass opened from the reader's tools over the guide of the deck on the builder.
fn opened(made: &Arc<Made>) -> Window {
    let (mut w, _) = window((Form::Desk, (1920, 1400), 1.0));
    w.keep("d", "Lamps", &[1, 2], None);
    w.hands.app.builder.deck_id = Some("d".into());
    w.hands.app.models = Some(made.clone());
    shelf::write(&w.hands.app, &guide_book::path("d"), RAW).expect("written");
    page::open(&mut w.hands.app, Some("d"));
    w.settled();
    press(&mut w, page::TOOLS);
    press(&mut w, "reader:pass");
    w.settled();
    w
}

fn until(w: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    for _ in 0..10_000 {
        w.hands.dispatch(Input::Tick);
        w.settled();
        if done(w) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("never: {what}; {:?}", w.said());
}

#[test]
fn a_pass_is_asked_for_read_beside_the_old_words_and_kept_line_by_line() {
    let made = Made::new(|_| Ok(r#"{"1":"Decide early.","3":"A second point."}"#.into()));
    let mut w = opened(&made);
    assert!(w.says("Chapter writing pass") && w.says("Why play?"), "{:?}", w.said());
    assert!(w.mentions("your direction to ") && w.mentions(" in one request. Review every change before saving."));
    press(&mut w, "pass:direction");
    w.typed("Shorter");
    press(&mut w, "pass:draft");
    until(&mut w, "the changes", |w| w.says("Review writing changes"));
    {
        let asked = made.asked.lock().expect("held");
        assert_eq!(asked.len(), 1);
        assert!(asked[0].1.words.contains(r#""direction":"Shorter""#), "{}", asked[0].1.words);
        assert!(asked[0].0.tools.is_empty() && asked[0].0.connection.is_some());
    }
    for says in ["Before", "After", "Make a decision.", "Decide early.", "A second point.", "Apply selected (2)"] {
        assert!(w.says(says), "{says}: {:?}", w.said());
    }
    assert_eq!(guide(&w), RAW, "nothing is written by a draft");
    press(&mut w, "pass:include:3");
    assert!(w.says("Apply selected (1)"));
    press(&mut w, "pass:include:1");
    assert!(w.says("Apply selected (0)"));
    press(&mut w, "pass:apply");
    assert_eq!(guide(&w), RAW, "with nothing picked there is nothing to apply");
    press(&mut w, "pass:include:1");
    // Not while a campaign on the desk writes the guide (`swarmWritesOnDesk`).
    let (desk, was) = (common::far_desk::FarDesk::of(&mut w.hands.app), guide(&w));
    desk.shows(Some(common::far_desk::says("d", "running", 0)));
    press(&mut w, "pass:apply");
    assert!(
        w.says("Your desktop is updating this guide. Pause that campaign before applying edits."),
        "{:?}",
        w.said()
    );
    assert_eq!(guide(&w), was);
    desk.shows(None);
    press(&mut w, "pass:apply");
    assert!(!w.has("pass:apply") && w.mentions("Saved changes to \u{201c}Why play?\u{201d}"), "{:?}", w.said());
    let now = guide(&w);
    assert!(now.contains("Decide early.") && now.contains("Another point.") && !now.contains("A second point."));
}

#[test]
fn a_chapter_changed_meanwhile_is_said_and_nothing_of_the_draft_is_written_over_it() {
    let made = Made::new(|_| Ok(r#"{"1":"Decide early."}"#.into()));
    let mut w = opened(&made);
    press(&mut w, "pass:draft");
    until(&mut w, "the changes", |w| w.has("pass:apply"));
    let newer = RAW.replace("Another point.", "Changed elsewhere.");
    shelf::write(&w.hands.app, &guide_book::path("d"), &newer).expect("written");
    // It reached the file before the window heard of it.
    press(&mut w, "pass:apply");
    assert!(w.mentions("This chapter changed during the review."), "{:?}", w.said());
    assert!(w.mentions("The chapter changed elsewhere. Revise the request to use the latest text."));
    assert_eq!(guide(&w), newer);
    press(&mut w, "pass:revise");
    press(&mut w, "pass:draft");
    until(&mut w, "the changes", |w| w.has("pass:apply"));
    press(&mut w, "pass:apply");
    assert!(guide(&w).contains("Decide early.") && guide(&w).contains("Changed elsewhere."));
}

#[test]
fn why_there_is_no_draft_is_said_and_one_under_way_is_ended_with_its_dialog() {
    let made = Made::new(|at| match at {
        1 => Err("The key was refused.".into()),
        2 => Ok("Here you are.".into()),
        3 => Ok("{}".into()),
        _ => Err("hang".into()),
    });
    let mut w = opened(&made);
    for says in [
        "The key was refused.",
        "The assistant returned an invalid draft. Try the pass again.",
        "The assistant suggested no changes.",
    ] {
        press(&mut w, "pass:draft");
        until(&mut w, says, |w| w.says(says));
        assert!(w.has("pass:draft"), "it can be asked again");
    }
    press(&mut w, "pass:draft");
    until(&mut w, "it is under way", |w| w.says("Drafting part 1 of 1\u{2026}"));
    assert!(!w.has("pass:draft"));
    press(&mut w, "pass:cancel");
    assert!(!w.has("pass:cancel"));
    until(&mut w, "the request is ended", |_| *made.ended.lock().expect("held"));
    assert_eq!(guide(&w), RAW);
}

#[test]
fn another_chapter_is_chosen_and_without_a_connection_nothing_is_asked() {
    let made = Made::new(|_| Ok("{}".into()));
    let mut w = opened(&made);
    press(&mut w, "pass:choose");
    assert!(w.says("Choose a chapter") && w.has("pass:chapter:one"));
    press(&mut w, "pass:chapter:two");
    assert!(w.says("Chapter writing pass") && w.says("Deep dive") && !w.has("pass:chapter:one"));
    press(&mut w, "pass:draft");
    until(&mut w, "its answer", |w| w.says("The assistant suggested no changes."));
    assert!(made.asked.lock().expect("held")[0].1.words.contains("Another chapter"));
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.settled();
    assert!(w.says("Set up a connection in Assistant to draft changes."));
    press(&mut w, "pass:draft");
    assert_eq!(made.asked.lock().expect("held").len(), 1);
}
