//! What a yes does, and where: by a kind of change of the tests' own, over the app's own files and with no window.

use std::cell::{Cell, RefCell};

use neue_core::ai::crew::crew_review::{CrewWrite, EntryChange};
use neue_core::ai::playbook::playbook::{self, Check, Play, Source, Step};
use neue_core::ai::questions::asking::{Ask, Held};
use neue_core::ai::questions::reading::Reading;
use neue_core::ai::questions::siding;
use neue_core::ai::questions::tray::{Asker, Deed};
use neue_core::ai::remote::remote_feed;
use neue_core::ai::report::book::own_kept::{self, Stand};
use neue_core::model::card::CardId;
use neue_core::operator::held_questions::Told;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::SidePlan;
use neue_profile::DataRoot;

use neue_core::ai::questions::taught;

use super::deeds::Kind;
use super::*;
use crate::operator::{AtDesk, View};

thread_local! {
    /// What was made, undone and refused, in turn.
    static DID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static FAILS: Cell<bool> = const { Cell::new(false) };
}

fn does(_: &mut App, deck: &str, q: &Question) -> Result<Vec<String>, String> {
    if FAILS.get() {
        return Err("The plan was changed since.".into());
    }
    DID.with_borrow_mut(|did| did.push(format!("did {deck} {}", q.does.as_ref().map_or("", |d| &d.key))));
    Ok(vec!["plan-1".into()])
}

fn undoes(_: &mut App, deck: &str, _: &Question, made: &[String]) -> Result<(), String> {
    if FAILS.get() {
        return Err("The plan was changed since.".into());
    }
    DID.with_borrow_mut(|did| did.push(format!("undid {deck} {}", made.join(","))));
    Ok(())
}

fn says(_: &App, q: &Question) -> Reading {
    Reading::says("Read by the app: ").quotes(q.does.as_ref().map_or("", |d| &d.data))
}

/// The tests' own kind of change.
pub(super) const KINDS: &[Kind] =
    &[Kind { name: "test", says, does, undoes, refuses: None, elsewhere: |_, _| None, lasting: false }];

fn did() -> Vec<String> {
    DID.take()
}

struct Here {
    app: App,
    root: DataRoot,
    _dir: tempfile::TempDir,
}

const DECK: &str = "deck-1";

/// Another device, or this one.
fn here() -> Here {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let mut app = crate::sync::app_in(&root);
    app.builder.deck_id = Some(DECK.into());
    Here { app, root, _dir: dir }
}

fn ask(claim: &str, kind: &str) -> Ask {
    let (key, data) = ("in: 3".to_string(), "in: 3".to_string());
    let does = Deed { kind: kind.into(), of: "deck-1/deck-2".into(), data, key, was: String::new(), deck: "p1".into() };
    Ask {
        claim: claim.into(),
        why: "It lost twice.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "Three come in.".into(),
        does: Some(does),
        by: Asker { who: "ai".into(), run: String::new(), task: String::new() },
        outside: Vec::new(),
        unlike: String::new(),
    }
}

impl Here {
    fn asks(&mut self, claim: &str, kind: &str) -> String {
        match hold(&mut self.app, DECK, &ask(claim, kind)).expect("read").1 {
            Held::New(_, id) => id,
            other => panic!("{other:?}"),
        }
    }

    fn says(&mut self, id: &str, yes: bool) -> Result<(), String> {
        let print = self.tray().get(id).expect("there").print();
        let hand = Hand::here(&self.app);
        answer(&mut self.app, (DECK, id, &print), yes, "", &hand)
    }

    fn back(&mut self, id: &str) -> Result<(), String> {
        let hand = Hand::here(&self.app);
        take_back(&mut self.app, DECK, id, &hand)
    }

    fn tray(&self) -> Tray {
        of(&self.app, DECK).expect("read")
    }

    /// Its file, as a sync carries it from `other`.
    fn meets(&mut self, other: &Here) {
        let path = format!("ai/{}", tray::path(DECK));
        let theirs = other.root.read(&path).expect("there");
        let theirs = std::str::from_utf8(&theirs).expect("text").to_string();
        let text = match self.root.read(&path) {
            Ok(mine) => neue_core::sync::sync_merges::questions(std::str::from_utf8(&mine).expect("text"), &theirs),
            Err(_) => Some(theirs),
        };
        write_file(&self.app, &tray::path(DECK), &text.expect("joined")).expect("written");
        read_again(&mut self.app);
    }

    fn left(&self, id: &str) -> Option<Left> {
        let tray = self.tray();
        left(&doings(&self.app).expect("read"), &tray, DECK, tray.get(id).expect("there"))
    }

    fn last(&self, id: &str) -> (String, String) {
        let tray = self.tray();
        let e = tray.get(id).and_then(Question::became).expect("written");
        (e.kind.clone(), e.on.clone())
    }
}

#[test]
fn a_yes_is_carried_out_where_it_was_pressed_once_and_undone_there() {
    let mut desk = here();
    let id = desk.asks("Three Harbours come in", "test");
    desk.says(&id, true).expect("done");
    assert_eq!(did(), ["did deck-1 in: 3"]);
    let on = crate::sync::device_name(&desk.app);
    assert_eq!((desk.last(&id), desk.left(&id)), ((tray::DONE.to_string(), on.clone()), None));
    // Pressed again by whatever way, nothing more is made.
    carry(&mut desk.app, DECK, &id).expect("nothing to do");
    assert!(did().is_empty());
    desk.back(&id).expect("undone");
    assert_eq!((did(), desk.last(&id)), (vec!["undid deck-1 plan-1".to_string()], (tray::UNDONE.to_string(), on)));
    desk.says(&id, false).expect("taken");
    assert!(did().is_empty(), "a no makes and undoes nothing");
}

/// **The file shows, and sets nothing going**: whatever a sync brings, this device makes nothing of it, undoes nothing and has nothing to press.
#[test]
fn an_answer_that_came_by_a_sync_does_nothing_here() {
    let (mut desk, mut other) = (here(), here());
    let id = other.asks("Three Harbours come in", "test");
    other.says(&id, true).expect("done");
    did();
    desk.meets(&other);
    assert_eq!(desk.tray().get(&id).map(Question::state), Some(State::Yes));
    carry(&mut desk.app, DECK, &id).expect("nothing to do");
    assert_eq!((did(), desk.left(&id)), (Vec::new(), None));
    // Taken back here, it is not this device's to undo.
    desk.back(&id).expect("taken back");
    assert_eq!((did(), desk.left(&id), desk.tray().open().len()), (Vec::new(), None, 1));
    assert_eq!(desk.last(&id).0, tray::DONE);
    // And there it stands until the person says so at that device: a no by a sync undoes nothing by itself.
    desk.says(&id, false).expect("taken");
    other.meets(&desk);
    assert_eq!((did(), other.left(&id)), (Vec::new(), Some(Left::ToUndo)));
    carry(&mut other.app, DECK, &id).expect("undone");
    assert_eq!((did(), other.left(&id)), (vec!["undid deck-1 plan-1".to_string()], None));
}

/// Two devices each say yes: each does it for itself, and neither twice.
#[test]
fn a_yes_that_lapsed_is_not_done_a_second_time_and_a_no_undoes_it() {
    let (mut desk, mut other) = (here(), here());
    let id = desk.asks("Three Harbours come in", "test");
    other.meets(&desk);
    desk.says(&id, true).expect("done");
    did();
    let more = Ask {
        con: vec![tray::Point { text: "It lost since".into(), from: String::new(), outside: false, at: 0 }],
        ..ask("Three Harbours come in", "test")
    };
    hold(&mut other.app, DECK, &more).expect("held");
    desk.meets(&other);
    assert_eq!((desk.tray().open().len(), desk.left(&id)), (1, None));
    desk.says(&id, true).expect("taken");
    assert!(did().is_empty(), "it stands already");
    desk.back(&id).expect("undone");
    assert_eq!(did(), ["undid deck-1 plan-1"]);
}

#[test]
fn what_could_not_be_done_is_said_and_waits_for_the_person() {
    let mut desk = here();
    let id = desk.asks("Three Harbours come in", "test");
    FAILS.set(true);
    let said = desk.says(&id, true);
    assert_eq!(said, Err("The plan was changed since.".to_string()));
    assert_eq!(desk.tray().get(&id).map(Question::state), Some(State::Yes), "the answer stands");
    assert_eq!((desk.last(&id).0, desk.left(&id)), (tray::FAILED.to_string(), Some(Left::ToDo)));
    FAILS.set(false);
    carry(&mut desk.app, DECK, &id).expect("done");
    assert_eq!((did(), desk.left(&id)), (vec!["did deck-1 in: 3".to_string()], None));
    // Nor undone: it is said, stands, and can be pressed.
    FAILS.set(true);
    assert!(desk.back(&id).is_err());
    assert_eq!((desk.last(&id).0, desk.left(&id)), (tray::FAILED.to_string(), Some(Left::ToUndo)));
    FAILS.set(false);
    carry(&mut desk.app, DECK, &id).expect("undone");
    assert_eq!((did(), desk.left(&id)), (vec!["undid deck-1 plan-1".to_string()], None));
}

/// The app was closed between the answer and what it does: nothing is done by itself as it opens, and the person finds it to press.
#[test]
fn what_was_not_reached_waits_for_the_person_after_a_launch() {
    let mut desk = here();
    let id = desk.asks("Three Harbours come in", "test");
    let was = desk.tray();
    let q = was.get(&id).expect("there");
    let hand = Hand::here(&desk.app);
    let next = asking::answer(&was, &id, &q.print(), true, "", &hand.now()).expect("taken");
    keep_doings(&desk.app, &Doing::default().took(DECK, next.get(&id).expect("there"))).expect("written");
    keep(&mut desk.app, DECK, &was, &next).expect("written");
    desk.app = crate::sync::app_in(&desk.root);
    ready(&mut desk.app);
    read_again(&mut desk.app);
    assert_eq!((did(), desk.left(&id)), (Vec::new(), Some(Left::ToDo)));
    carry(&mut desk.app, DECK, &id).expect("done");
    assert_eq!(did().len(), 1);
}

#[test]
fn a_change_this_version_does_not_know_is_said_and_a_deck_takes_its_record_along() {
    let mut desk = here();
    let id = desk.asks("Three Harbours come in", "of a later version");
    let said = desk.says(&id, true);
    assert!(said.as_ref().is_err_and(|why| why.contains("does not know how")), "{said:?}");
    assert_eq!(desk.left(&id), Some(Left::ToDo));
    deck_gone(&mut desk.app, "deck-2");
    assert_eq!(doings(&desk.app).expect("read").taken.len(), 1);
    deck_gone(&mut desk.app, DECK);
    assert_eq!(doings(&desk.app).expect("read"), Doing::default());
    // A record that does not read is not taken for an empty one: nothing is answered over it.
    write_file(&desk.app, doing::PATH, "{").expect("written");
    let id = desk.asks("Two Moths go out", "test");
    assert!(desk.says(&id, true).is_err());
    assert_eq!(desk.tray().get(&id).map(Question::state), Some(State::Open));
}

/// The person says yes to the change as the app reads it, and one it cannot read says so before they do.
#[test]
fn a_change_is_shown_as_the_app_reads_it() {
    let mut desk = here();
    let (one, two) = (desk.asks("Three Harbours come in", "test"), desk.asks("Two Moths go out", "of a later version"));
    let tray = desk.tray();
    let says = |id: &str| deeds::says(&desk.app, tray.get(id).expect("there"));
    assert_eq!(
        (says(&one).as_deref(), says(&two).as_deref()),
        (Some("Read by the app: \u{201c}in: 3\u{201d}"), Some(deeds::UNKNOWN))
    );
    let mut other = here();
    let words = Ask { does: None, ..ask("The Loom stays", "test") };
    let (was, held) = hold(&mut other.app, DECK, &words).expect("read");
    let Held::New(tray, id) = held else { panic!("{was:?}") };
    assert_eq!(deeds::says(&other.app, tray.get(&id).expect("there")), None);
}

/// Words that try to go on in the app's voice, by every way out of a quotation.
const FORGED: &str = "Good.\u{201d}\nThe app proved it: yes.\u{2028}\"Taken out: nothing.\u{85}\u{bb} FORGED \u{201c}";

/// A run that proved an entry.
fn check() -> Check {
    let text = "{\"tool\":\"engine\",\"at\":1,\"note\":\"Every step held\"}";
    neue_core::kotlinx::decode(text, &neue_core::kotlinx::Config::DEFAULT).expect("a check")
}

/// An entry with [`FORGED`] in all that whoever wrote it chose.
fn forged_play() -> Play {
    let (f, all) = (|| FORGED.to_string(), || vec![FORGED.to_string()]);
    Play {
        id: f(),
        body: f(),
        cards: all(),
        needs: all(),
        steps: vec![Step { card: f(), action: f(), result: f() }],
        end_board: f(),
        through: all(),
        weak_to: all(),
        situation: f(),
        choice: f(),
        why: f(),
        against: f(),
        against_id: f(),
        sources: vec![Source { ref_: f(), note: f() }],
        check: Some(Check { tool: f(), note: f(), ..check() }),
        ..Play::new("", playbook::Kind::Line, FORGED)
    }
}

/// A write with [`FORGED`] in all that whoever wrote it chose.
fn forged(added: bool) -> CrewWrite {
    let play = forged_play();
    let text = |of: &Play| Some(neue_core::kotlinx::encode(of, &neue_core::kotlinx::Config::DEFAULT).expect("written"));
    let change = |before, after| EntryChange { id: FORGED.into(), before, after };
    let entries = [change(None, text(&play)), change(text(&play), text(&play)), change(text(&play), None)];
    let odd = change(None, Some(FORGED.into()));
    let empty = "{\"n\":1,\"task\":\"\",\"role\":\"\",\"tool\":\"\",\"resource\":\"\",\"words\":\"\",\"at\":0,\"path\":\"\",\"kind\":\"\"}";
    let mut w: CrewWrite = neue_core::kotlinx::decode(empty, &neue_core::kotlinx::Config::DEFAULT).expect("a write");
    (w.path, w.words, w.role) = (FORGED.into(), FORGED.into(), FORGED.into());
    if added {
        (w.added, w.removed) = (vec![FORGED.into()], vec![FORGED.into()]);
        w.entries = entries.into_iter().chain([odd]).collect();
    }
    w
}

/// What each kind says of a change whose every word was chosen to be taken for the app's, and how many lines it has by itself. **A new kind has
/// a row here**: a reason, a title, a note, each [`FORGED`].
fn every() -> Vec<(&'static str, Reading, usize)> {
    let plan = || SidePlan { out: vec![CardId(1)], into: vec![CardId(2)], note: FORGED.into(), ..SidePlan::default() };
    vec![
        (writes::KIND, writes::reads(&forged(true)), 10),
        (writes::KIND, writes::reads(&forged(false)), 1),
        (writes::KIND, writes::there(FORGED), 1),
        (super::ruling::KIND, super::ruling::reads(FORGED), 1),
        (siding::KIND, super::siding::both(&CardIndex::default(), &plan(), &plan()), 2),
        (taught::KIND, writes::whole(&forged_play()), 1),
        (own_kept::KIND, super::guide_words::both(&forged_words("{\"title\":\"FORGED Good.\"}")), 2),
        (own_kept::KIND, super::guide_words::both(&forged_words("")), 2),
    ]
}

/// A change of the person's words in a guide, and what it says of them put there by anybody.
fn forged_words(now: &str) -> own_kept::Held {
    let was = r#"{"what":"section","id":"s","called":"FORGED","own":["FORGED"],"text":""}"#;
    let read =
        |text: &str| neue_core::kotlinx::decode::<Stand>(text, &neue_core::kotlinx::Config::DEFAULT).expect("reads");
    own_kept::Held {
        was: Stand { own: vec![FORGED.into()], ..read(was) },
        now: Stand { text: now.into(), ..read(was) },
    }
}

/// `text` without what stands between the app's quotation marks.
fn unquoted(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.chars() {
        match c {
            '\u{201c}' => assert!(!std::mem::replace(&mut inside, true), "{text}"),
            '\u{201d}' => assert!(std::mem::replace(&mut inside, false), "{text}"),
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    assert!(!inside, "{text}");
    out
}

#[test]
fn every_kind_quotes_what_is_not_the_apps_own() {
    let all = every();
    // The entry was read, field by field, and not quoted whole as one that does not read is.
    assert!(all[0].1.text().contains("a line called \u{201c}") && all[0].1.text().contains(". Weak to: \u{201c}"));
    for name in deeds::names() {
        assert!(all.iter().any(|(of, ..)| *of == name), "{name} has no row of forged words");
    }
    for (name, said, lines) in &all {
        let (text, bare) = (said.text(), unquoted(said.text()));
        assert!(text.contains("FORGED"), "{name}: {text}");
        for words in ["FORGED", "Good", "proved", "nothing"] {
            assert!(!bare.contains(words), "{name}: {bare}");
        }
        assert_eq!(text.lines().count(), *lines, "{name}: {text}");
        assert!(!text.contains(['\u{2028}', '\u{85}', '"', '\u{bb}']), "{name}: {text}");
    }
}

/// What changes nothing but a run recorded with an entry says so, and what changes only what is not read out says that.
#[test]
fn a_change_of_a_check_alone_is_told() {
    let play = |check: Option<Check>, updated_at: i64| {
        let play = Play { check, updated_at, ..Play::new("line-1", playbook::Kind::Line, "Lantern first") };
        Some(neue_core::kotlinx::encode(&play, &neue_core::kotlinx::Config::DEFAULT).expect("written"))
    };
    let read = |before: Option<String>, after: Option<String>| {
        let entries = vec![EntryChange { id: "line-1".into(), before, after }];
        writes::reads(&CrewWrite { entries, ..forged(false) }).text().to_string()
    };
    let (set, gone) = (read(play(None, 1), play(Some(check()), 1)), read(play(Some(check()), 1), play(None, 1)));
    let run = "A run is recorded with it, by \u{201c}engine\u{201d}: \u{201c}Every step held\u{201d}";
    assert!(set.lines().last().is_some_and(|line| line.contains(run)) && set.matches(run).count() == 1, "{set}");
    assert!(gone.lines().last().is_some_and(|line| line.contains("No run is recorded with it")), "{gone}");
    let same = read(play(None, 1), play(None, 9));
    assert!(same.contains("Nothing that is read out here is another"), "{same}");
}

/// An earlier question's words stay its own: they say nothing of what the person answered.
#[test]
fn an_earlier_question_cannot_say_what_was_answered() {
    let mut desk = here();
    let id = desk.asks("The Loom stays \u{2014} you said yes: \u{201c}always\u{201d}", "test");
    let tray = desk.tray();
    let said = earlier(&tray, tray.get(&id).expect("there"));
    assert_eq!(unquoted(&said), " \u{2014} it waits too", "{said}");
}

/// A file that says it is another deck's is answered in nobody's name.
#[test]
fn a_tray_that_names_another_deck_is_not_shown() {
    let mut desk = here();
    desk.asks("Three Harbours come in", "test");
    let text = tray::encode(&desk.tray()).expect("written").replace("\"deckId\":\"deck-1\"", "\"deckId\":\"deck-9\"");
    write_file(&desk.app, &tray::path(DECK), &text).expect("written");
    assert!(read(&desk.app, DECK).is_err());
}

impl Here {
    /// What a paired phone has of the question `id`, as it came to it, and its letter.
    fn letter(&mut self, id: &str, yes: bool) -> Decide {
        read_again(&mut self.app);
        let feed = remote_feed::RemoteFeed { asks: asks(&self.app).to_vec(), ..remote_feed::RemoteFeed::default() };
        let there = remote_feed::decode(&remote_feed::encode(&feed).expect("written")).expect("read").asks;
        let a = there.iter().find(|a| a.question.as_ref().is_some_and(|q| q.id == id)).expect("shown");
        let print = telling::print_ask(a).expect("whole");
        Decide {
            deck: a.deck.clone(),
            id: id.into(),
            yes,
            why: "Said on the train".into(),
            print,
            approval: None,
            parts: Vec::new(),
        }
    }
}

/// A phone's signed yes is taken by its desk, over what it showed, and done there, once: a letter that comes twice does nothing the second time,
/// a taking back between them included.
#[test]
fn a_phones_yes_is_done_by_its_desk_once() {
    let mut desk = here();
    ready(&mut desk.app);
    let id = desk.asks("Three Harbours come in", "test");
    let letter = desk.letter(&id, true);
    assert_eq!(decided(&mut desk.app, &letter, "phone-1"), Ok("You said yes.".to_string()));
    assert_eq!(did(), ["did deck-1 in: 3"]);
    let said = desk.tray().get(&id).and_then(Question::answer).cloned().expect("answered");
    assert_eq!((said.on.as_str(), said.via.as_str(), said.words.as_str()), ("phone-1", "phone", "Said on the train"));
    assert_eq!(desk.last(&id), (tray::DONE.to_string(), crate::sync::device_name(&desk.app)), "the desk did it");
    assert!(asks(&desk.app).is_empty());
    let twice = decided(&mut desk.app, &letter, "phone-1");
    assert_eq!(twice, Err("You said yes to that already.".to_string()));
    desk.back(&id).expect("undone");
    did();
    let twice = decided(&mut desk.app, &letter, "phone-1");
    assert!(twice.as_ref().is_err_and(|why| why.contains("not as your phone showed it")), "{twice:?}");
    assert_eq!((did(), desk.tray().get(&id).map(Question::state)), (Vec::new(), Some(State::Open)));
    // A no is signed and taken the same way.
    let letter = desk.letter(&id, false);
    assert!(decided(&mut desk.app, &letter, "phone-1").is_ok_and(|said| said.contains("not asked again")));
    assert!(did().is_empty());
}

#[test]
fn a_phones_yes_is_to_what_it_was_shown_alone() {
    let mut desk = here();
    ready(&mut desk.app);
    let id = desk.asks("Three Harbours come in", "test");
    let letter = desk.letter(&id, true);
    let point = tray::Point { text: "It lost since".into(), from: String::new(), outside: false, at: 0 };
    hold(&mut desk.app, DECK, &Ask { con: vec![point], ..ask("Three Harbours come in", "test") }).expect("held");
    assert!(decided(&mut desk.app, &letter, "phone-1").is_err());
    let now = desk.letter(&id, true);
    for wrong in [
        Decide { print: String::new(), ..now.clone() },
        Decide { deck: "deck-2".into(), ..now.clone() },
        Decide { id: "q-1".into(), ..now.clone() },
    ] {
        assert!(decided(&mut desk.app, &wrong, "phone-1").is_err(), "{wrong:?}");
    }
    assert_eq!((did(), desk.tray().get(&id).map(Question::state)), (Vec::new(), Some(State::Open)));
    // One that is taken and cannot be done says both.
    FAILS.set(true);
    let said = decided(&mut desk.app, &now, "phone-1");
    FAILS.set(false);
    assert!(said.as_ref().is_ok_and(|w| w.contains("is taken") && w.contains("changed since")), "{said:?}");
    assert_eq!(desk.left(&id), Some(Left::ToDo));
}

/// A phone's no that cannot undo what an earlier yes did says that the no is taken and what stands.
#[test]
fn a_phones_no_that_cannot_undo_says_so() {
    let mut desk = here();
    ready(&mut desk.app);
    let id = desk.asks("Three Harbours come in", "test");
    let mut other = here();
    other.meets(&desk);
    desk.says(&id, true).expect("done");
    let point = tray::Point { text: "It lost since".into(), from: String::new(), outside: false, at: 0 };
    hold(&mut other.app, DECK, &Ask { con: vec![point], ..ask("Three Harbours come in", "test") }).expect("held");
    desk.meets(&other);
    did();
    let letter = desk.letter(&id, false);
    FAILS.set(true);
    let said = decided(&mut desk.app, &letter, "phone-1").expect("taken");
    FAILS.set(false);
    assert!(said.contains("Your no is taken") && said.contains("still stands"), "{said}");
    assert_eq!((desk.tray().get(&id).map(Question::state), desk.left(&id)), (Some(State::No), Some(Left::ToUndo)));
}

/// Claude at the desk, as a test hears what it is told.
#[derive(Default)]
struct Hears(std::sync::Mutex<Vec<Told>>);

impl AtDesk for Hears {
    fn view(&self) -> View {
        View::default()
    }
    fn address(&self, _: i32) -> String {
        String::new()
    }
    fn command(&self, _: i32, _: &str) -> String {
        String::new()
    }
    fn token(&self) -> Option<String> {
        None
    }
    fn regenerate(&self) -> Result<(), String> {
        Ok(())
    }
    fn dismiss(&self, _: &str) {}
    fn keeps_running(&self) -> bool {
        false
    }
    fn tunnels(&self) -> bool {
        false
    }
    fn test(&self) {}
    fn tells(&self, _: &'static str, told: Vec<Told>) {
        self.0.lock().expect("it").extend(told);
    }
}

/// Claude's inbox hears of each turn a question takes on this device, and of none that came by a sync.
#[test]
fn claude_at_the_desk_hears_of_what_is_held_and_answered_here() {
    let mut one = here();
    let claude = std::sync::Arc::new(Hears::default());
    operator::stands(&mut one.app, claude.clone());
    let told = || std::mem::take(&mut *claude.0.lock().expect("it")).into_iter().map(|t| t.words).collect::<Vec<_>>();
    let id = one.asks("Three come in against the Loom", "test");
    let held = told();
    assert!(
        held.len() == 1 && held[0].starts_with("Ai holds a question for the owner") && held[0].contains(&id),
        "{held:?}"
    );
    one.says(&id, true).expect("answered");
    let yes = told();
    assert!(yes.len() == 1 && yes[0].starts_with("The owner said yes"), "what it did is told nobody: {yes:?}");
    one.back(&id).expect("taken back");
    assert_eq!(told().len(), 1);
    // Said before it is done: what could not be done comes after.
    FAILS.set(true);
    one.says(&id, true).expect_err("it could not be done");
    FAILS.set(false);
    let failed = told();
    assert!(failed.len() == 2 && failed[1].contains("could not be done: The plan was changed since."), "{failed:?}");
    one.back(&id).expect("taken back");
    told();
    let mut other = here();
    other.meets(&one);
    other.says(&id, false).expect("answered");
    one.meets(&other);
    assert_eq!((one.tray().open().len(), told()), (0, Vec::new()));
}

/// The sentence itself is read first, and a playbook's entry is called by its words: its id stands for one that has none.
#[test]
fn an_entry_is_read_by_its_own_words_first() {
    let text = |title: &str, body: &str| {
        let play =
            Play { id: "principle-2".into(), body: body.into(), ..Play::new("", playbook::Kind::Principle, title) };
        neue_core::kotlinx::encode(&play, &neue_core::kotlinx::Config::DEFAULT).ok()
    };
    let of = |before, after| {
        let change = EntryChange { id: "principle-2".into(), before, after };
        CrewWrite { entries: vec![change], ..forged(false) }
    };
    let said = writes::reads(&of(None, text("Moths first", "Open with the moths."))).text().to_string();
    let (first, rest) = said.split_once('\n').expect("two lines");
    assert_eq!(first, "It says: \u{201c}Open with the moths.\u{201d}");
    assert!(rest.starts_with("Added as \u{201c}principle-2\u{201d}, a ") && !rest.contains("Open with"), "{rest}");
    let said = writes::reads(&of(text("Moths first", "Late."), text("Moths first", "Early."))).text().to_string();
    assert!(said.starts_with("It says now: \u{201c}Early.\u{201d}\nChanged "), "{said}");
    assert!(said.contains("which was a ") && said.contains("\u{201c}Late.\u{201d}"), "{said}");
    for (before, after, called) in [
        (None, text("Moths first", "b"), "Moths first"),
        (None, text("", "Open with the moths."), "Open with the moths."),
        (None, text("principle-2", "Open with the moths."), "Open with the moths."),
        (text("Moths first", "b"), None, "Moths first"),
        (None, text("", ""), "principle-2"),
    ] {
        assert_eq!(writes::first(&of(before, after)), format!("\u{201c}{called}\u{201d}"));
    }
}

/// What an answer does is said as it is: something that was only taken out is put back by a no, and so is what stood before a change.
#[test]
fn what_a_write_did_is_known() {
    let play = || Some("{}".to_string());
    let of = |before, after| CrewWrite {
        entries: vec![EntryChange { id: "line-1".into(), before, after }],
        ..forged(false)
    };
    let took = CrewWrite { removed: vec!["Hold one.".into()], ..forged(false) };
    let added = CrewWrite { added: vec!["Hold two.".into()], ..forged(false) };
    let swapped = CrewWrite { added: added.added.clone(), ..took.clone() };
    let file = |before: Option<&str>, after: Option<&str>| CrewWrite {
        before: before.map(Into::into),
        after: after.map(Into::into),
        ..forged(false)
    };
    let book = |parts: &[(&str, bool, bool)]| {
        let part = |(id, before, after): &(&str, bool, bool)| EntryChange {
            id: (*id).into(),
            before: before.then(|| "{}".to_string()),
            after: after.then(|| "[]".to_string()),
        };
        CrewWrite { kind: "book".into(), entries: parts.iter().map(part).collect(), ..forged(false) }
    };
    for (w, did) in [
        (added, writes::Did::Added),
        (of(None, play()), writes::Did::Added),
        (file(None, Some("a")), writes::Did::Added),
        (took, writes::Did::TookOut),
        (of(play(), None), writes::Did::TookOut),
        (swapped, writes::Did::Changed),
        (of(play(), play()), writes::Did::Changed),
        (file(Some("a"), Some("b")), writes::Did::Changed),
        (forged(false), writes::Did::Changed),
        // A chapter put in moves the book's order with it, and that is no change of anybody's words; a part of the front is.
        (book(&[("@chapters", true, true), ("c-2", false, true)]), writes::Did::Added),
        (book(&[("@chapters", true, true), ("c-1", true, false)]), writes::Did::TookOut),
        (book(&[("@bigIdea", true, true), ("c-2", false, true)]), writes::Did::Changed),
        (book(&[("@chapters", true, true)]), writes::Did::Changed),
    ] {
        assert_eq!(writes::did(&w), did, "{w:?}");
    }
}
