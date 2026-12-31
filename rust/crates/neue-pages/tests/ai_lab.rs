//! The harness lab on screen: its settings and the person's pick. The budget is what the person typed and nothing else's to
//! change; a pick is one tap's, the sides never named, and a chapter reaches the guide by the person's own tap alone.

use neue_pages_common as common;

use std::path::Path;

use common::ai::{Made, called, open};
use common::studies;
use common::window::Window;
use neue_core::ai::evidence::ledger;
use neue_core::ai::lab::lab_judge::Pick;
use neue_core::ai::lab::lab_log::{self, LabEvent};
use neue_core::ai::lab::lab_trial::LabPaths;
use neue_core::ai::report::book::guide_book;
use neue_core::ai::{ai_settings, ai_tools};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{Element, parse};
use neue_core::kotlinx;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::LabPrefs;
use neue_pages::builder::Form;
use neue_pages::lab::{self as harness, Labs};
use neue_pages::menus::Ask;
use neue_pages::reader::exports;
use neue_pages::reader::shelf::Books;
use neue_pages::shell::PageId;
use neue_store::decks;
use serde_json::{Value, json};

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2400), 1.0);
const RUN: &str = "settings:lab:run";
const RUN_DOLLARS: &str = "settings:lab:run-dollars";
const ALL: &str = "settings:lab:all";

fn write(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("kept");
}

fn kept(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    Some(String::from_utf8(root.read(path).ok()?).expect("words"))
}

/// Ticks until `done`, since the lab is read on a thread of its own.
fn until(w: &mut Window, done: impl Fn(&Window) -> bool) {
    for _ in 0..12_000 {
        w.settled();
        if done(w) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it never came: {:?}", w.said());
}

/// The made-up trial the studio's pictures are of, in the window's folder.
fn trial(w: &Window, name: &str) {
    let text =
        std::fs::read_to_string(common::folder().join("../ai").join(format!("{name}.talk.json"))).expect("the talk");
    let talk: Value = serde_json::from_str(&text).expect("json");
    for (path, text) in talk["files"].as_object().expect("files") {
        write(w, path, text.as_str().expect("a text"));
    }
}

/// Ai's runs in Settings, as they are opened.
fn runs(w: &mut Window) {
    w.go(PageId::Builder);
    w.go(PageId::Settings);
    let topic = SettingsTopic::Runs;
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
}

fn shown() -> (Window, Made) {
    let (mut w, made) = open(TALL);
    studies::lab(&mut w);
    runs(&mut w);
    (w, made)
}

fn lab(w: &Window) -> LabPrefs {
    w.hands.app.settings().lab.clone()
}

fn wipe(w: &mut Window, many: usize) {
    for _ in 0..many {
        w.key("backspace");
    }
    w.hands.lay_out();
}

#[test]
fn trials_are_allowed_by_the_person_alone_and_nothing_runs() {
    let (mut w, made) = shown();
    assert!(!lab(&w).allowed && w.says("Nothing running"));
    let before = lab(&w);
    w.click("settings:lab:allow:on");
    assert!(lab(&w).allowed);
    w.click("settings:lab:allow:off");
    assert_eq!(lab(&w), before);
    assert!(made.0.borrow().begun.is_empty());
    // `LabLawTest.aiCanNeitherStartReadNorGradeATrial`.
    assert!(ai_settings::INTERNAL.contains(&"lab"));
    assert!(
        ai_tools::all()
            .iter()
            .all(|tool| !tool.name.split('_').any(|part| part == "lab") && !tool.name.contains("trial"))
    );
    let named = |action: &DeskAction| action.name().split('_').any(|part| ["LAB", "LABS", "TRIAL"].contains(&part));
    assert!(!DeskAction::ENTRIES.iter().any(named));
}

#[test]
fn the_budget_is_kept_as_enter_is_pressed_or_the_field_is_left() {
    let (mut w, _) = shown();
    assert!(w.says("8") && w.says("2.00") && w.says("60") && w.says("10.00") && w.says("20.00"));
    w.click(RUN);
    wipe(&mut w, 1);
    w.typed("1x2");
    assert_eq!(lab(&w).run_tokens, 8_000_000, "nothing is kept while it is typed");
    w.key("enter");
    assert_eq!(lab(&w).run_tokens, 12_000_000);
    w.typed("345");
    w.click(RUN_DOLLARS);
    assert_eq!(lab(&w).run_tokens, 1_234_000_000, "four figures, kept as the next is pressed");
    wipe(&mut w, 4);
    w.typed("3,5");
    w.click("settings:lab:allow:on");
    assert_eq!((lab(&w).run_cents, lab(&w).allowed), (350, true), "one press never costs the other");
    w.hands.lay_out();
    assert!(w.says("3.50"), "said as money is once it is kept: {:?}", w.said());
    w.click(ALL);
    wipe(&mut w, 5);
    w.typed(".");
    w.go(PageId::Builder);
    assert_eq!(lab(&w).total_cents, 2_000, "no number leaves it as it was");
    runs(&mut w);
    assert!(w.says("20.00"));
    w.click(ALL);
    wipe(&mut w, 5);
    w.typed("5");
    w.go(PageId::Builder);
    assert_eq!(lab(&w).total_cents, 500, "a page left keeps what was typed");
}

/// B1200: a number is typed in the figures of the person's own keyboard, and was let go of.
#[test]
fn figures_of_another_script_are_a_number_too() {
    let (mut w, _) = shown();
    w.click(RUN);
    wipe(&mut w, 4);
    w.typed("\u{661}\u{662}x");
    w.key("enter");
    assert_eq!(lab(&w).run_tokens, 12_000_000);
}

/// B1195: "2,50" was 250 dollars.
#[test]
fn a_sum_that_can_be_read_two_ways_is_refused_in_words_and_not_kept() {
    let (mut w, _) = shown();
    let why = "That is not a plain sum. Write it like 2.50 or 1,250.";
    for (typed, cents, refused) in [
        ("12,3456", 200, Some(why)),
        ("1.250,50", 125_050, None),
        ("two", 125_050, Some(why)),
        ("10000000", 125_050, Some("At most $9,999,999.99.")),
        ("2,50", 250, None),
    ] {
        w.click(RUN_DOLLARS);
        // A press puts the caret where the finger is.
        w.key("end");
        wipe(&mut w, 16);
        w.typed(typed);
        w.key("enter");
        w.hands.lay_out();
        assert_eq!(lab(&w).run_cents, cents, "{typed}");
        for said in [why, "At most $9,999,999.99."] {
            assert_eq!(w.says(said), refused == Some(said), "{typed}: {:?}", w.said());
        }
    }
    assert!(w.says("2.50"), "said as it was understood: {:?}", w.said());
}

#[test]
fn a_slash_typed_in_the_budget_is_not_the_search() {
    let (mut w, _) = shown();
    w.click(RUN);
    w.key("slash");
    w.typed("7");
    w.key("enter");
    assert_eq!(lab(&w).run_tokens, 87_000_000);
    w.click("settings:find");
    w.typed("lab");
    assert!(w.has("settings:result:0"));
}

#[test]
fn what_was_spent_is_read_from_its_own_record() {
    let (mut w, _) = shown();
    write(&w, "lab/spend.json", r#"{"date":"2001-01-01","tokens":9,"cents":9.9,"allTokens":5,"allCents":123.9}"#);
    runs(&mut w);
    until(&mut w, |w| w.says("Spent in all: 1.23 of 20.00 dollars"));
    assert!(w.says("Spent today: 0.0 M tokens, 0.00 dollars"), "another day's is not today's");
}

fn asked(name: &str) -> Window {
    let (mut w, _) = shown();
    trial(&w, name);
    runs(&mut w);
    until(&mut w, |w| w.says("Trial paper"));
    w
}

fn picks(w: &Window) -> Vec<Pick> {
    let text = kept(w, "lab/trials/paper/picks.json").expect("picks");
    kotlinx::decode(&text, &LabPaths::JSON).expect("picks")
}

/// The made-up trial's deck's own guide.
const GUIDE: &str = "ai/guides/made-up.book.json";
const COMPARE: &str = "settings:lab:compare:paper";

#[test]
fn a_pair_is_picked_by_one_tap_and_its_ways_are_never_named() {
    let mut w = asked("lab");
    assert!(w.mentions("baseline and short: 2 pairs of books for you to compare."));
    w.click(COMPARE);
    assert!(w.says("Which book teaches better?") && w.says("Pair 1") && w.mentions("2 to compare."));
    let over: Vec<String> = w.said().into_iter().skip_while(|said| said != "Which book teaches better?").collect();
    assert!(!over.iter().any(|said| said.contains("baseline") || said.contains("short")), "{over:?}");
    w.click("ai:lab:reads:left");
    w.click("ai:lab:why");
    w.typed("Clearer");
    // Not now is kept, and the same pair stays with what was said of it.
    w.click("ai:lab:later");
    assert_eq!((picks(&w)[0].chosen.clone(), picks(&w)[0].why.as_str()), (None, "Clearer"));
    assert!(w.says("Pair 1") && w.says("Clearer"));
    w.click("ai:lab:right");
    let first = picks(&w)[0].clone();
    assert_eq!((first.pair, first.chosen.as_ref(), first.reads.as_ref()), (0, Some(&first.right), Some(&first.left)));
    assert!(w.says("Pair 2") && !w.says("Clearer"), "the next is asked of afresh: {:?}", w.said());
    w.click("ai:lab:left");
    let all = picks(&w);
    assert_eq!((all.len(), all[1].reads.clone(), all[1].why.as_str()), (2, None, ""));
    assert!(w.mentions("Every pair of this trial is picked."));
    let log: Vec<LabEvent> = lab_log::read(kept(&w, "lab/log.jsonl").as_deref());
    let said: Vec<(&str, &str)> = log.iter().map(|e| (e.run.as_str(), e.words.as_str())).collect();
    assert_eq!(said, [("pair 0", "not now"), ("pair 0", "a book chosen"), ("pair 1", "a book chosen")]);
    // The books chosen offer the chapters their runs wrote, never the one they were handed.
    until(&mut w, |w| called(w, "ai:lab:keep:").len() == 4);
    assert!(!w.says("The old start"));
    // Its deck is no deck here: nothing is written, and the dialog says why.
    let keep = called(&w, "ai:lab:keep:")[0].clone();
    w.click(&keep);
    assert!(w.says("The deck is gone."), "{:?}", w.said());
    assert_eq!((kept(&w, "lab/kept.jsonl"), kept(&w, GUIDE)), (None, None));
    w.click("ai:lab:close");
    assert!(!w.has(COMPARE) && w.says("picked \u{b7} paper \u{b7} pair 1 \u{b7} a book chosen"));
}

#[test]
fn picks_that_do_not_read_are_never_written_over() {
    let mut w = asked("lab");
    let path = "lab/trials/paper/picks.json";
    write(&w, path, "[{\"pair\":0,\"le");
    w.click(COMPARE);
    w.click("ai:lab:left");
    assert!(w.mentions("Your pick could not be kept") && w.says("Pair 1"));
    assert_eq!(kept(&w, path).as_deref(), Some("[{\"pair\":0,\"le"));
}

#[test]
fn a_chapter_kept_already_says_so() {
    let mut w = asked("lab-picked");
    w.click(COMPARE);
    assert!(w.says("Pair 2") && w.mentions("1 to compare."));
    assert_eq!(called(&w, "ai:lab:keep:"), ["ai:lab:keep:01-short:c1"]);
    assert!(w.has("ai:lab:undo:01-short:What to side") && w.says("Kept"));
}

#[test]
fn a_run_that_does_not_count_makes_no_pair() {
    let (mut w, _) = shown();
    trial(&w, "lab");
    let run = "lab/trials/paper/runs/02-short/run.json";
    let text = kept(&w, run).expect("a run").replace("\"done\"", "\"void\"");
    write(&w, run, &text);
    write(&w, "lab/trials/torn/trial.json", "{\"id\":");
    runs(&mut w);
    until(&mut w, |w| w.says("Trial paper"));
    assert!(w.mentions(": 1 pairs of books"), "{:?}", w.said());
}

/// The made-up trial's deck kept, and the trial made of it as it is.
fn with_deck(w: &Window) {
    let (deck, cards) = (w.hands.app.builder.deck.clone(), w.hands.app.builder.cards.clone());
    let print = ledger::fingerprint(&deck, Some(&|id| cards.by_id(id)));
    let library = w.hands.app.library.as_deref().expect("a library");
    decks::save(library, "made-up", "Lanterns", &deck, None, "", 1).expect("kept");
    for path in ["lab/trials/paper/trial.json", "lab/trials/paper/snapshot.json"] {
        let text = kept(w, path).expect("the trial");
        write(w, path, &text.replacen('{', &format!("{{\"deckPrint\": \"{print}\", "), 1));
    }
}

fn chapters(w: &Window) -> Vec<String> {
    let book = guide_book::read(kept(w, GUIDE).as_deref()).expect("a guide");
    book.chapters.into_iter().map(|c| c.title).collect()
}

#[test]
fn a_chapter_is_put_in_the_guide_and_taken_out_by_the_persons_own_tap() {
    let mut w = asked("lab");
    with_deck(&w);
    let own = r#"{"title": "Lanterns", "chapters": [{"id": "mine", "title": "Mine", "summary": "Kept."}]}"#;
    write(&w, GUIDE, own);
    w.click(COMPARE);
    w.click("ai:lab:right");
    until(&mut w, |w| called(w, "ai:lab:keep:").len() == 2);
    let keep = called(&w, "ai:lab:keep:")[0].clone();
    let version = |w: &Window| w.hands.app.held::<Books>().map_or(0, |books| books.version);
    let before = version(&w);
    w.click(&keep);
    until(&mut w, |w| !called(w, "ai:lab:undo:").is_empty());
    assert!(version(&w) > before, "a reader that has it open reads it again");
    assert!(w.says("Kept"), "{:?}", w.said());
    assert_eq!(chapters(&w).len(), 2, "{:?}", chapters(&w));
    let undo = called(&w, "ai:lab:undo:")[0].clone();
    // What the person wrote in it since is never lost.
    let was = kept(&w, GUIDE).expect("the guide");
    let title = undo.rsplit(':').next().expect("a title").to_string();
    let theirs = was.replace(&format!("\"{title}\""), &format!("\"{title}!\""));
    write(&w, GUIDE, &theirs);
    w.click(&undo);
    assert!(w.mentions("since you kept it: Undo would lose that"), "{:?}", w.said());
    assert_eq!(kept(&w, GUIDE), Some(theirs));
    write(&w, GUIDE, &was);
    w.click(&undo);
    until(&mut w, |w| called(w, "ai:lab:undo:").is_empty());
    assert_eq!(chapters(&w), ["Mine"]);
    assert!(!w.mentions("since you kept it"), "what was said goes with it");
}

/// The first pair picked to the right, its two chapters offered; the first of them kept, by the person's tap.
fn keeps_first(w: &mut Window) {
    w.click(COMPARE);
    w.click("ai:lab:right");
    until(w, |w| called(w, "ai:lab:keep:").len() == 2);
    let keep = called(w, "ai:lab:keep:")[0].clone();
    w.click(&keep);
}

/// A guide of the made-up deck's with `chapters`.
fn own(w: &Window, chapters: &Value) -> String {
    let own = json!({"title": "Lanterns", "chapters": chapters}).to_string();
    write(w, GUIDE, &own);
    own
}

/// B731: the guide is never changed while what it said before cannot be written down.
#[test]
fn a_guide_is_as_it_was_where_the_keep_cannot_be_written_down() {
    let mut w = asked("lab");
    with_deck(&w);
    let was = own(&w, &json!([{"id": "mine", "title": "Mine", "summary": "Kept."}]));
    write(&w, "lab/kept.jsonl/x", "");
    keeps_first(&mut w);
    assert!(w.mentions("It could not be written, and your guide is as it was: "), "{:?}", w.said());
    assert_eq!(kept(&w, GUIDE), Some(was));
    assert!(called(&w, "ai:lab:undo:").is_empty());
}

/// The same of a chapter that would take the place of one the guide has; and once it can be written down, Undo gives it back.
#[test]
fn a_chapter_replaced_is_given_back_and_is_never_lost_to_a_full_disk() {
    let mut w = asked("lab");
    with_deck(&w);
    // Both titles, for the sides are the seed's.
    let theirs = |id: &str, title: &str| json!({"id": id, "title": title, "sections": [{"id": format!("{id}s"), "title": "First", "blocks": [{"type": "text", "id": format!("{id}b"), "text": "Mine from before."}]}]});
    let had = json!([theirs("p", "Going second, short"), theirs("q", "Going second, baseline")]);
    own(&w, &had);
    let path = "lab/trials/paper/snapshot.json";
    let mut snapshot: Value = serde_json::from_str(&kept(&w, path).expect("a snapshot")).expect("json");
    let mut start: Value = serde_json::from_str(snapshot["book"].as_str().expect("a book")).expect("json");
    start["chapters"].as_array_mut().expect("chapters").extend(had.as_array().expect("chapters").clone());
    snapshot["book"] = json!(start.to_string());
    write(&w, path, &snapshot.to_string());
    let was = kept(&w, GUIDE);
    write(&w, "lab/kept.jsonl/x", "");
    keeps_first(&mut w);
    assert!(w.mentions("your guide is as it was"), "{:?}", w.said());
    assert_eq!(kept(&w, GUIDE), was);
    let folder = w.hands.app.folder.as_ref().expect("a folder").file_path("lab/kept.jsonl").expect("a path");
    std::fs::remove_dir_all(folder).expect("gone");
    let keep = called(&w, "ai:lab:keep:")[0].clone();
    w.click(&keep);
    until(&mut w, |w| !called(w, "ai:lab:undo:").is_empty());
    let mine = |w: &Window| kept(w, GUIDE).expect("a guide").matches("Mine from before.").count();
    assert_eq!((mine(&w), chapters(&w).len()), (1, 2), "one of them replaced");
    let undo = called(&w, "ai:lab:undo:")[0].clone();
    w.click(&undo);
    until(&mut w, |w| called(w, "ai:lab:undo:").is_empty());
    assert_eq!((mine(&w), chapters(&w).len()), (2, 2));
}

/// The guide itself cannot be written: folders stand at the names it is first written under, beside it.
#[test]
fn a_chapter_that_never_reached_the_guide_is_not_said_to_be_kept() {
    let mut w = asked("lab");
    with_deck(&w);
    let was = own(&w, &json!([{"id": "mine", "title": "Mine"}]));
    let guide = w.hands.app.folder.as_ref().expect("a folder").file_path(GUIDE).expect("a path");
    let beside = |n: usize| guide.with_file_name(format!("made-up.book.json.writing-{}-{n}.tmp", std::process::id()));
    (0..5_000).for_each(|n| std::fs::create_dir(beside(n)).expect("a folder in its way"));
    keeps_first(&mut w);
    assert!(w.mentions("It could not be written, and your guide is as it was: "), "{:?}", w.said());
    assert_eq!(kept(&w, GUIDE), Some(was));
    w.settled();
    assert_eq!((called(&w, "ai:lab:keep:").len(), called(&w, "ai:lab:undo:").len()), (2, 0));
    let lines = kept(&w, "lab/kept.jsonl").expect("what was tried");
    assert_eq!(lines.lines().count(), 2, "kept, and undone: {lines}");
}

/// Said to be kept while the guide never got it, as an app closed between the two leaves it: one Undo clears it.
#[test]
fn an_undo_clears_a_chapter_said_to_be_kept_that_the_guide_never_got() {
    let mut w = asked("lab");
    with_deck(&w);
    let was = own(&w, &json!([{"id": "mine", "title": "Mine"}]));
    keeps_first(&mut w);
    until(&mut w, |w| !called(w, "ai:lab:undo:").is_empty());
    write(&w, GUIDE, &was);
    let undo = called(&w, "ai:lab:undo:")[0].clone();
    w.click(&undo);
    until(&mut w, |w| called(w, "ai:lab:undo:").is_empty());
    assert_eq!(kept(&w, GUIDE), Some(was), "not written again");
    let keep = called(&w, "ai:lab:keep:")[0].clone();
    w.click(&keep);
    until(&mut w, |w| !called(w, "ai:lab:undo:").is_empty());
    assert_eq!(chapters(&w).len(), 2);
}

/// The guide written over by another thread after Keep read it and before it writes: theirs stands.
#[test]
fn a_guide_changed_while_a_chapter_is_kept_is_not_written_over() {
    let mut w = asked("lab");
    with_deck(&w);
    own(&w, &json!([{"id": "mine", "title": "Mine"}]));
    w.click(COMPARE);
    w.click("ai:lab:right");
    until(&mut w, |w| called(w, "ai:lab:keep:").len() == 2);
    let keep = called(&w, "ai:lab:keep:")[0].clone();
    let theirs = r#"{"title": "Lanterns", "chapters": [{"id": "new", "title": "New"}]}"#;
    let (books, root) = (w.hands.app.books.clone(), w.hands.app.folder.clone().expect("a folder"));
    let (tell, held) = std::sync::mpsc::channel();
    let other = std::thread::spawn(move || {
        books.with(|| {
            tell.send(()).expect("heard");
            // Keep reads the guide, and waits for this lock to write it.
            std::thread::sleep(std::time::Duration::from_secs(1));
            root.write(GUIDE, theirs.as_bytes()).expect("written");
        });
    });
    held.recv().expect("held");
    w.click(&keep);
    other.join().expect("done");
    assert!(w.says("Your guide changed just now: nothing was written. Try again."), "{:?}", w.said());
    assert_eq!((kept(&w, GUIDE).as_deref(), kept(&w, "lab/kept.jsonl")), (Some(theirs), None));
}

#[test]
fn nothing_is_written_over_a_guide_that_does_not_read() {
    let mut w = asked("lab");
    with_deck(&w);
    write(&w, GUIDE, "{\"title\": \"Lant");
    keeps_first(&mut w);
    assert!(w.mentions("Your guide book cannot be read by this version"), "{:?}", w.said());
    assert_eq!((kept(&w, GUIDE).as_deref(), kept(&w, "lab/kept.jsonl")), (Some("{\"title\": \"Lant"), None));
}

/// The guide's own checks hold for a chapter kept: a number nobody worked out is refused.
#[test]
fn a_chapter_the_guides_own_checks_refuse_is_not_kept() {
    let mut w = asked("lab");
    with_deck(&w);
    let was = own(&w, &json!([{"id": "mine", "title": "Mine"}]));
    for run in ["00-baseline", "01-short"] {
        let path = format!("lab/trials/paper/runs/{run}/book.json");
        // The chapters it wrote, and not the one it was handed.
        let of = |id: &str, text: &str| format!("\"{id}\", \"text\": \"{text}\"");
        let said =
            |book: String, id| book.replace(&of(id, "Open on one lantern."), &of(id, "It opens 83.7% of the time."));
        let book = said(said(kept(&w, &path).expect("a book"), "b1"), "b2");
        write(&w, &path, &book);
    }
    keeps_first(&mut w);
    assert!(w.mentions("83.7%"), "{:?}", w.said());
    assert_eq!((kept(&w, GUIDE), kept(&w, "lab/kept.jsonl")), (Some(was), None));
}

/// The pages asked for since, once nothing more is on its way.
fn pages(w: &mut Window) -> Vec<String> {
    let mut shown = Vec::new();
    for _ in 0..12_000 {
        w.settled();
        shown.extend(w.asked());
        if exports::opening(&w.hands.app).is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    w.settled();
    shown.extend(w.asked());
    let page = |ask: Ask| if let Ask::Show(page) = ask { Some(page.display().to_string()) } else { None };
    shown.into_iter().filter_map(page).collect()
}

#[test]
fn both_books_have_their_cards_pictures() {
    const PICTURE: &[u8] = include_bytes!("../../../../fixtures/ui/builder/art/900000006.png");
    let mut w = asked("lab");
    for run in ["00-baseline", "01-short"] {
        let path = format!("lab/trials/paper/runs/{run}/book.json");
        let book = kept(&w, &path).expect("a book").replace("Open on one lantern.", "Open on [[Made-up Lantern]].");
        write(&w, &path, &book);
    }
    let lantern = w.hands.app.builder.cards.by_name("Made-up Lantern").expect("a card").id.0;
    w.hands.app.faces.add(lantern, PICTURE).expect("a picture");
    w.click(COMPARE);
    w.click("ai:lab:read");
    assert_eq!(pages(&mut w).len(), 1);
    let page = |name: &str| kept(&w, &format!("lab/pick/paper-0/{name}.html")).expect("a page");
    let pictures = |name: &str| page(name).matches("data:image/jpeg").count();
    let (left, right) = (pictures("left"), pictures("right"));
    assert!(left > 0 && left == right, "{left} {right}");
}

#[test]
fn the_books_that_open_are_the_pair_asked_about() {
    let mut w = asked("lab");
    w.click(COMPARE);
    w.asked();
    // A pair picked while its books are made: they would open over the next one's question.
    w.click("ai:lab:read");
    w.click("ai:lab:left");
    assert!(w.says("Pair 2"));
    w.click("ai:lab:read");
    let shown = pages(&mut w);
    assert!(shown.len() == 1 && Path::new(&shown[0]).ends_with("lab/pick/paper-1/index.html"), "{shown:?}");
    // Not now asks of the same pair again, whose books still come.
    w.click("ai:lab:read");
    w.click("ai:lab:later");
    assert_eq!(pages(&mut w).len(), 1);
    w.click("ai:lab:read");
    w.click("ai:lab:right");
    assert!(pages(&mut w).is_empty(), "nothing is left to ask of");
}

#[test]
fn a_pairs_books_are_opened_side_by_side_with_nothing_that_names_them() {
    let mut w = asked("lab");
    w.click(COMPARE);
    w.asked();
    w.click("ai:lab:read");
    // Asked for again while they are made, once is enough.
    w.click("ai:lab:read");
    let mut shown = Vec::new();
    for _ in 0..12_000 {
        w.settled();
        shown.extend(w.asked());
        if !shown.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let [Ask::Show(page)] = &shown[..] else { panic!("{} asked: {:?}", shown.len(), w.said()) };
    assert!(page.ends_with("lab/pick/paper-0/index.html"), "{page:?}");
    let read = |name: &str| kept(&w, &format!("lab/pick/paper-0/{name}.html")).expect("a page");
    let (left, right, index) = (read("left"), read("right"), read("index"));
    assert!(index.contains("Left") && index.contains("Right") && !index.contains("baseline"));
    assert!(left != right && [&left, &right].iter().all(|page| !page.contains("The old start")), "their own alone");
    assert!(left.contains("Going second") && right.contains("Going second"));
    // A book that is gone is said in the dialog.
    let gone = "lab/trials/paper/runs/00-baseline/book.json";
    write(&w, gone, "{");
    w.click("ai:lab:read");
    assert!(w.says("The left book is missing.") || w.says("The right book is missing."), "{:?}", w.said());
}

#[test]
fn a_trial_that_runs_is_stopped_from_settings() {
    let (mut w, _) = shown();
    assert!(!w.has("settings:lab:stop"));
    w.hands.app.with(|labs: &mut Labs, _| labs.as_if = true);
    w.settled();
    assert!(w.has("settings:lab:stop"), "shown as it begins");
    w.click("settings:lab:stop");
    w.hands.app.with(|labs: &mut Labs, _| labs.as_if = false);
    w.settled();
    assert!(!w.has("settings:lab:stop") && w.says("Nothing running"));
}

// ---- desk_lab, Claude's one door at the desk -----------------------------------------------------------------------------

fn desk(w: &mut Window, input: &Value) -> Result<String, String> {
    let Ok(Element::Object(input)) = parse(&input.to_string()) else { panic!("an object") };
    harness::desk::run(&mut w.hands.app, &input)
}

#[test]
fn claude_at_the_desk_judges_blind_and_never_picks_or_allows() {
    let mut w = asked("lab");
    let before = lab(&w);
    let mut asks = |input: Value| desk(&mut w, &input);
    let refused = asks(json!({"op": "pick", "trial": "paper"})).expect_err("no such op");
    assert!(refused.starts_with("No op pick"), "{refused}");
    let status = asks(json!({"op": "status"})).expect("said");
    assert!(
        status.starts_with("Lab: nothing running") && status.contains("Trials are not allowed on this computer yet"),
        "{status}"
    );
    assert!(asks(json!({"op": "variants"})).expect("said").starts_with("baseline"));
    let trials = asks(json!({"op": "trials"})).expect("said");
    assert!(
        trials.contains("paper \u{b7} baseline against short \u{b7} 2 pairs") && trials.contains("4 of 4 runs counted")
    );
    let why = asks(json!({"op": "start", "trial": "paper"})).expect_err("not allowed");
    assert!(why.contains("Trials are not allowed on this computer yet"), "{why}");
    assert_eq!(asks(json!({"op": "stop"})).expect("said"), "Nothing of the lab is running.");
    // The measures are not read while a reading is owed, and no arm is named before the verdict.
    let owed = asks(json!({"op": "results", "trial": "paper"})).expect_err("owed");
    assert!(owed.starts_with("Your blind readings of trial paper are still owed"), "{owed}");
    let next = asks(json!({"op": "judge_next", "trial": "paper"})).expect("a pair");
    assert!(next.starts_with("Trial paper, pair 0, reading 1 of 2.") && next.contains("===== RIGHT ====="));
    assert!(!next.contains("00-") && !next.contains("01-"), "{next}");
    let judge = |pair: i32, ask: i32| json!({"op": "judge", "trial": "paper", "pair": pair, "ask": ask, "teaches": "left", "reads": "tie", "why": "Clearer"});
    let why = asks(judge(1, 1)).expect_err("another is owed");
    assert_eq!(why, "The reading owed is pair 0, ask 1: judge what judge_next handed over, in its order.");
    let kept = asks(judge(0, 1)).expect("kept");
    assert!(kept.contains("Left was ") && kept.contains("baseline") && kept.contains("short"), "{kept}");
    // The measures read, no more is judged of it; and nothing is decided without the person's pick.
    let results = asks(json!({"op": "results", "trial": "paper", "unblind": true})).expect("read");
    assert!(results.contains("Runs:\n00 baseline (pair 0): done"), "{results}");
    for asked in [judge(0, 2), json!({"op": "judge_next", "trial": "paper"})] {
        let why = asks(asked).expect_err("no longer blind");
        assert!(why.starts_with("You read trial paper's measures"), "{why}");
    }
    let adopt =
        json!({"op": "decide", "trial": "paper", "variant": "short", "decision": "adopt", "evidence": "It is."});
    assert!(asks(adopt).expect_err("no pick").starts_with("Not written: "));
    assert_eq!(asks(json!({"op": "results", "trial": "gone"})).expect_err("none"), "No trial gone.");
    assert_eq!((kept_picks(&w), lab(&w)), ("[]".to_string(), before), "the person's alone");
    w.hands.app.android = true;
    assert_eq!(desk(&mut w, &json!({"op": "status"})).expect_err("a desk's"), "The harness lab is the desk's alone.");
}

fn kept_picks(w: &Window) -> String {
    kept(w, "lab/trials/paper/picks.json").expect("picks")
}
