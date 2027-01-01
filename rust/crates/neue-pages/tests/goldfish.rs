//! The goldfish pressed as a window presses it (`GoldfishPane.kt`, `GoldfishRuns.kt`): a board made from the deck's art, a run
//! stopped half way and one seen through, a number's hands, a result kept and read back, and a file that does not read.

use neue_pages_common as common;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::effects::open;
use common::mapper::{DECK, KNIGHT, SCOUT, WRITTEN, app, never, over, says, until};
use common::quick::quick;
use common::window::Window;
use neue_core::duel::effects::goldfish::end_board::{BoardCond, EndBoard, board_cond};
use neue_core::duel::effects::goldfish::goldfish::GoldfishSetup;
use neue_core::duel::effects::goldfish::goldfish_browse::{self as browse, HandPick};
use neue_core::duel::effects::goldfish::goldfish_result::{GoldfishDoc, HandEnd};
use neue_core::duel::effects::goldfish::target_draft::{BoardPlace, Needed, TargetDraft};
use neue_core::model::card::CardId;
use neue_pages::builder::Form;
use neue_pages::desk::Button;
use neue_pages::effects::goldfish::GoldfishRuns;
use neue_pages::effects::goldfish_deck;
use neue_pages::library;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;

fn file(w: &Window) -> PathBuf {
    w.dir.path().join("data").join("effects").join("goldfish").join(format!("{DECK}.json"))
}

fn doc(w: &Window) -> GoldfishDoc {
    GoldfishDoc::decode(fs::read_to_string(file(w)).ok().as_deref())
}

fn runs(w: &Window) -> &GoldfishRuns {
    w.hands.app.held::<GoldfishRuns>().expect("the goldfish")
}

/// A board with the scout on the field.
fn scout() -> EndBoard {
    let draft = TargetDraft::default().add(BoardPlace::Field, &Needed::Card(SCOUT));
    draft.board("t1", DECK, "person", 5, &|_| "Example Scout".into())
}

/// The goldfish's tab, over a deck file of `text` when there is one.
fn page(form: Form, size: (i32, i32), density: f32, text: Option<&str>) -> Window {
    let mut w = over(form, size, density, PageId::Builder, &WRITTEN);
    if let Some(text) = text {
        fs::create_dir_all(file(&w).parent().expect("a folder")).expect("a folder");
        fs::write(file(&w), text).expect("written");
    }
    open(&mut w);
    w.click("effects:tab:1");
    until(&mut w, "the deck's file", |w| runs(w).read());
    w.settled();
    w
}

fn with(board: &EndBoard) -> String {
    GoldfishDoc { deck: DECK.into(), ..GoldfishDoc::default() }.put_target(board).encode().expect("written")
}

fn tall(text: Option<&str>) -> Window {
    page(Form::Desk, (1920, 3000), 1.0, text)
}

fn ran(w: &mut Window) {
    until(w, "the run's end", |w| runs(w).running().is_none());
    w.settled();
}

/// `n` hands dealt with the board there is.
fn dealt(w: &mut Window, n: i32) {
    app(w).with(|g: &mut GoldfishRuns, _| g.hands = Some(n));
    w.settled();
    w.click("goldfish:run");
    ran(w);
}

// ---- the end boards ---------------------------------------------------------------------------------------------------

#[test]
fn a_board_is_made_from_the_deck_s_art_and_kept() {
    let mut w = tall(None);
    says(&w, "No end board yet. Make one: what the deck wants on the table after its first turn.");
    assert_eq!(w.why_not("goldfish:run").as_deref(), Some("Make an end board first"));
    w.click("goldfish:new");
    says(&w, "New end board");
    says(&w, "Nothing asked yet.");
    assert_eq!(w.why_not("goldfish:save"), TargetDraft::default().problem());
    w.click("goldfish:add:0:");
    w.click(&format!("goldfish:art:0:{SCOUT}"));
    w.click(&format!("goldfish:art:0:{SCOUT}"));
    w.click("goldfish:kind:0:6");
    let name = app(&mut w).builder.cards.by_id(CardId(SCOUT)).expect("the scout").name.clone();
    says(&w, &format!("Reads: 2 face-up {name} on your field and 1 face-up spell(s) on your field."));
    // One more and one fewer, never none; × takes it out.
    w.click("goldfish:need:0:0+");
    says(&w, &format!("Reads: 3 face-up {name}"));
    w.click("goldfish:need:0:0-");
    w.click("goldfish:need:0:0-");
    assert!(w.why_not("goldfish:need:0:0-").is_some());
    says(&w, "Any one of these is enough");
    w.click("goldfish:any:0:on");
    says(&w, &format!("Reads: (1 face-up {name} on your field or 1 face-up spell(s) on your field)."));
    w.click("goldfish:any:0:off");
    w.click("goldfish:take:0:1");
    never(&w, "Any one of these is enough");
    w.click("goldfish:add:0:");
    assert!(!w.has(&format!("goldfish:art:0:{SCOUT}")));
    // The hand is asked of the Main Deck alone.
    w.click("goldfish:add:1:");
    let extra = app(&mut w).builder.deck.extra[0].0;
    assert!(w.has(&format!("goldfish:art:1:{SCOUT}")) && !w.has(&format!("goldfish:art:1:{extra}")));
    w.click("goldfish:set:+");
    w.click("goldfish:interruptions:+");
    w.click("goldfish:interruptions:-");
    assert!(w.why_not("goldfish:interruptions:-").is_some() && w.why_not("goldfish:set:-").is_none());
    w.click("effects:in:board");
    w.typed("The one we want");
    w.key("enter");
    w.click("goldfish:save");
    until(&mut w, "the board kept", |w| runs(w).doc().is_some_and(|doc| !doc.targets.is_empty()));
    let kept = doc(&w);
    assert_eq!((kept.deck.as_str(), kept.targets.len()), (DECK, 1));
    let board = &kept.targets[0];
    assert_eq!((board.name.as_str(), board.by.as_str(), board.all.len()), ("The one we want", "person", 2));
    assert!(board.id.starts_with('t') && board.at > 1_700_000_000_000);
    says(&w, "The one we want");
    assert_eq!(runs(&w).target_id.as_ref(), Some(&board.id));
    // Edited, it is the same board; put down, it is as it was.
    w.click(&format!("goldfish:edit:{}", board.id));
    says(&w, "Edit end board");
    w.click("goldfish:set:+");
    w.click("goldfish:cancel");
    assert_eq!(doc(&w), kept);
    w.click(&format!("goldfish:edit:{}", board.id));
    w.click("goldfish:set:+");
    w.click("goldfish:save");
    until(&mut w, "the board kept again", |w| doc(w) != kept);
    let again = doc(&w);
    assert_eq!((again.targets.len(), &again.targets[0].id), (1, &board.id));
    assert_eq!(TargetDraft::of(&again.targets[0]).set, 2);
}

#[test]
fn a_board_is_deleted_once_it_is_said_twice() {
    let ai = EndBoard { id: "t2".into(), name: "Theirs".into(), by: "ai".into(), ..scout() };
    let text = GoldfishDoc::decode(Some(&with(&scout()))).put_target(&ai).encode().expect("written");
    let mut w = tall(Some(&text));
    says(&w, "Ai's");
    w.click("goldfish:edit:t2");
    says(&w, "Ai named this one. Saved here, it is yours.");
    w.click("goldfish:cancel");
    w.click("goldfish:board:t2");
    assert_eq!(runs(&w).chosen().map(|t| t.id.as_str()), Some("t2"));
    w.click("goldfish:delete:t2");
    says(&w, "Delete \u{201c}Theirs\u{201d}? Kept results keep their copy of it.");
    w.click("goldfish:spare");
    assert_eq!(doc(&w).targets.len(), 2);
    w.click("goldfish:delete:t2");
    w.click("goldfish:drop");
    until(&mut w, "the board gone", |w| runs(w).doc().is_some_and(|doc| doc.targets.len() == 1));
    assert_eq!(doc(&w).targets[0].id, "t1");
    assert_eq!(runs(&w).chosen().map(|t| t.id.as_str()), Some("t1"), "a run uses the first when none is chosen");
}

// ---- a run --------------------------------------------------------------------------------------------------------------

#[test]
fn a_run_says_what_it_was_counted_over_and_every_number_opens_its_hands() {
    let mut w = tall(Some(&with(&scout())));
    w.click("effects:in:seed");
    for _ in 0..3 {
        w.key("backspace");
    }
    w.typed("4x2");
    w.key("enter");
    assert_eq!(runs(&w).seed(), 42);
    dealt(&mut w, 60);
    let shown = runs(&w).shown.clone().expect("a result");
    let r = &shown.result;
    assert_eq!((r.hands, r.seed, r.first, r.reached + r.no_line + r.undecided), (60, 42, true, 60));
    assert!(r.reached > 0 && !r.lines.is_empty(), "the scout is Summoned from a hand that holds it");
    says(&w, "60 hands");
    says(&w, "seed 42, going first");
    says(&w, "played as inert: the true number may be higher");
    says(&w, "Keep this result");
    // Its hands, listed and put away again.
    w.click("goldfish:pick:reached");
    says(&w, "Press a hand to watch it as a replay on the Duel page");
    let hands = browse::hands(r, HandPick::End(HandEnd::Reached));
    let rows = |w: &Window| {
        let all = w.hands.page.presses();
        all.iter().filter(|(press, _)| press.name.starts_with("goldfish:hand:")).count()
    };
    assert_eq!(rows(&w), hands.len().min(24));
    w.click("goldfish:pick:reached");
    assert_eq!(rows(&w), 0);
    w.click("goldfish:line:0");
    assert_eq!(rows(&w), usize::try_from(r.lines[0].count).expect("a count").min(24));
    w.click("goldfish:put-away");
    assert_eq!(rows(&w), 0);
    w.click("goldfish:pick:held");
    assert_eq!(rows(&w), usize::try_from(r.held_unknown).expect("a count").min(24));
    if r.held_unknown > 24 {
        w.click("goldfish:more");
        // More than are laid out at once: each is there where the page is scrolled to it.
        let mut listed = std::collections::BTreeSet::new();
        let most = w.hands.page.scroll("scroll:effects").expect("it scrolls").1;
        for by in (0..most).step_by(700).chain([most]) {
            w.hands.app.scrolls.insert("scroll:effects".into(), by as f32);
            w.hands.lay_out();
            let hands = w.hands.page.presses().into_iter().map(|(press, _)| press.name.clone());
            listed.extend(hands.filter(|name| name.starts_with("goldfish:hand:")));
        }
        assert_eq!(listed.len(), usize::try_from(r.held_unknown).expect("a count").min(48));
    }
    // A hand is played again on the duel's page, and is not kept unless it is asked for.
    w.hands.app.scrolls.clear();
    w.settled();
    w.click("goldfish:pick:reached");
    let k = hands[0].index;
    w.click(&format!("goldfish:hand:{k}"));
    until(&mut w, "the replay", |w| w.hands.shell.page() == PageId::Duel);
    let duels = w.hands.app.held::<Duels>().expect("the duel");
    let replay = duels.replay.as_ref().expect("a replay");
    assert_eq!(replay.record.name, browse::replay_name(r, k));
    assert!(!w.dir.path().join("data").join("duel").join("replays").exists(), "nothing of it is kept by itself");
}

#[test]
fn a_run_stops_at_once_and_says_how_far_it_was() {
    quick(Duration::from_secs(1), stopped_run);
}

fn stopped_run() -> Duration {
    let mut w = tall(Some(&with(&scout())));
    app(&mut w).with(|g: &mut GoldfishRuns, _| g.hands = Some(20_000));
    w.settled();
    w.click("goldfish:run");
    says(&w, "Running \u{201c}");
    says(&w, "going first, 20,000 hands, seed 1");
    until(&mut w, "some of it", |w| runs(w).progress().is_some_and(|p| p.done > 0));
    says(&w, "of 20,000 hands");
    assert!(!w.has("goldfish:run"));
    let begun = Instant::now();
    w.click("goldfish:stop");
    let took = begun.elapsed();
    says(&w, "of 20,000 hands: nothing was kept. Run it again to see it through.");
    assert!(runs(&w).running().is_none() && runs(&w).shown.is_none());
    // Another begins straight away, and what the first still had to say is heard by no one.
    dealt(&mut w, 12);
    assert_eq!(runs(&w).shown.as_ref().map(|s| s.result.hands), Some(12));
    never(&w, "nothing was kept");
    took
}

#[test]
fn a_result_is_kept_and_is_stale_once_the_deck_is_another() {
    let mut w = tall(Some(&with(&scout())));
    dealt(&mut w, 12);
    w.click("goldfish:keep");
    until(&mut w, "the result kept", |w| runs(w).shown.as_ref().is_some_and(|s| s.kept));
    w.settled();
    assert!(!w.has("goldfish:keep"));
    says(&w, "Kept result");
    let kept = doc(&w);
    assert_eq!(kept.results.len(), 1);
    assert_eq!(kept.results[0].hands, 12);
    assert_eq!(kept.targets.len(), 1, "the boards beside it stand");
    w.click("goldfish:close");
    assert!(runs(&w).shown.is_none());
    w.click("goldfish:kept:0");
    says(&w, "Kept result");
    never(&w, "Stale: ");
    // Another deck: the number is said to be stale, and its hands are not opened on it.
    w.click("goldfish:close");
    app(&mut w).builder.deck.main.pop();
    w.settled();
    says(&w, "stale: the deck");
    w.click("goldfish:kept:0");
    says(&w, "Stale: ");
    w.click("goldfish:pick:held");
    says(&w, "The deck changed since this run: its hands are not the deck's now. Run it again.");
    let hand = kept.results[0].outcomes.iter().find(|o| o.held_unknown).expect("one").index;
    assert!(w.why_not(&format!("goldfish:hand:{hand}")).is_some());
}

#[test]
fn a_board_no_line_can_reach_says_which_cards_it_needs() {
    let board = TargetDraft::default().add(BoardPlace::Field, &Needed::Card(KNIGHT));
    let extra = board.board("t1", DECK, "person", 5, &|_| "A knight".into());
    let mut w = tall(Some(&with(&extra)));
    app(&mut w).builder.deck.main.retain(|id| id.0 != KNIGHT);
    app(&mut w).builder.deck.extra.retain(|id| id.0 != KNIGHT);
    w.settled();
    w.click("goldfish:run");
    assert!(runs(&w).running().is_none() && runs(&w).refusal.is_some(), "{:?}", w.said());
    says(&w, "Not computable yet");
}

// ---- the file -----------------------------------------------------------------------------------------------------------

/// `Effects.GOLDFISH_HELD`.
const HELD: &str = "This deck's goldfish targets and results are there but could not be read just now, so nothing was \
                    written and they are as they were. Try again in a moment.";
const BROKEN: &str = "{\"version\":1,\"deck\":\"example-scouts\",\"targets\":[";

fn noted(w: &mut Window) {
    until(w, "the note", |w| w.hands.app.notes.said().is_some_and(|note| note.words() == HELD));
    app(w).note("Said");
    w.settled();
}

/// A file that did not read at the opening is asked for again by the next change, and the board made meanwhile is kept in the
/// editor until its file is.
#[test]
fn a_file_that_does_not_read_is_never_written_over_and_is_asked_for_again() {
    let mut w = tall(Some(BROKEN));
    says(&w, "This deck's end boards and results could not be read. Their file is left as it is");
    w.click("goldfish:new");
    w.click("goldfish:add:0:");
    w.click(&format!("goldfish:art:0:{SCOUT}"));
    let made = runs(&w).editing.as_ref().map(|e| e.draft.clone());
    w.click("goldfish:save");
    noted(&mut w);
    assert_eq!(runs(&w).editing.as_ref().map(|e| e.draft.clone()), made, "what was made stays in the editor");
    assert_eq!(runs(&w).target_id, None);
    assert_eq!(fs::read_to_string(file(&w)).expect("there"), BROKEN);
    // Whole again, with a board of its own: both are in it.
    fs::write(file(&w), with(&scout())).expect("written");
    w.click("goldfish:save");
    until(&mut w, "the board kept", |w| runs(w).editing.is_none());
    let kept = doc(&w);
    assert_eq!(kept.targets.len(), 2);
    assert_eq!(kept.targets[0].id, "t1");
    assert_eq!(runs(&w).target_id.as_ref(), Some(&kept.targets[1].id));
}

/// Save pressed again before the board is kept is the same board.
#[test]
fn a_board_saved_twice_at_once_is_one_board() {
    let saved_twice = || {
        let mut w = tall(None);
        w.click("goldfish:new");
        w.click("goldfish:add:0:");
        w.click(&format!("goldfish:art:0:{SCOUT}"));
        // What is asked before it, so that it is not kept at once.
        app(&mut w).with(|g: &mut GoldfishRuns, app| (0..50).for_each(|_| g.drop_target(app, "none")));
        let save = w.at("goldfish:save");
        w.click_at(save, Button::Primary);
        let waits = runs(&w).saving() && runs(&w).editing.is_some();
        std::thread::sleep(Duration::from_millis(5));
        w.click_at(save, Button::Primary);
        until(&mut w, "the board kept", |w| runs(w).editing.is_none() && !runs(w).filing());
        assert_eq!(doc(&w).targets.len(), 1);
        waits
    };
    // On a busy computer the first may be kept before the second is pressed: it is given more goes.
    assert!((0..20).any(|_| saved_twice()), "the second is pressed while the first is being kept");
}

#[test]
fn a_board_is_gone_only_once_its_file_says_so() {
    let mut w = tall(Some(&with(&scout())));
    app(&mut w).with(|g: &mut GoldfishRuns, _| g.target_id = Some("t1".into()));
    fs::write(file(&w), BROKEN).expect("written");
    app(&mut w).with(|g: &mut GoldfishRuns, app| g.drop_target(app, "t1"));
    noted(&mut w);
    assert_eq!(runs(&w).target_id.as_deref(), Some("t1"));
    assert!(runs(&w).doc().is_some_and(|doc| doc.targets.len() == 1), "the list on show stays");
    assert_eq!(fs::read_to_string(file(&w)).expect("there"), BROKEN);
    fs::write(file(&w), with(&scout())).expect("written");
    app(&mut w).with(|g: &mut GoldfishRuns, app| g.drop_target(app, "t1"));
    until(&mut w, "the board gone", |w| runs(w).doc().is_some_and(|doc| doc.targets.is_empty()));
    assert_eq!(runs(&w).target_id, None);
}

#[test]
fn a_result_is_kept_only_once_its_file_has_it() {
    let mut w = tall(Some(&with(&scout())));
    dealt(&mut w, 5);
    fs::write(file(&w), BROKEN).expect("written");
    w.click("goldfish:keep");
    noted(&mut w);
    assert!(runs(&w).shown.as_ref().is_some_and(|shown| !shown.kept));
    assert_eq!(fs::read_to_string(file(&w)).expect("there"), BROKEN);
    fs::write(file(&w), with(&scout())).expect("written");
    w.click("goldfish:keep");
    until(&mut w, "the result kept", |w| runs(w).shown.as_ref().is_some_and(|shown| shown.kept));
    assert_eq!(doc(&w).results.len(), 1);
}

#[test]
fn a_deck_that_was_not_saved_and_one_deleted_have_no_boards() {
    let mut w = tall(Some(&with(&scout())));
    app(&mut w).builder.deck_id = None;
    w.settled();
    says(&w, "Save the deck first: its end boards and the results you keep are kept with it.");
    app(&mut w).builder.deck_id = Some(DECK.into());
    w.settled();
    until(&mut w, "the deck's file again", |w| runs(w).doc().is_some_and(|doc| doc.targets.len() == 1));
    app(&mut w).builder.deck = neue_core::model::deck::Deck::default();
    w.settled();
    says(&w, "Open a deck in the builder: the goldfish deals its hands.");
    // Its file goes with the deck.
    library::delete(app(&mut w), DECK).expect("deleted");
    assert!(!file(&w).exists());
}

/// A deck deleted while its file is being written has none in the end, and another opened meanwhile shows its own.
#[test]
fn a_deck_s_file_is_its_own_whatever_is_being_written() {
    let mut w = tall(Some(&with(&scout())));
    assert_eq!((runs(&w).seed_text.as_str(), runs(&w).first), ("1", true));
    let more: Vec<EndBoard> = (0..30)
        .map(|k| {
            TargetDraft::default().add(BoardPlace::Field, &Needed::Card(KNIGHT)).board(
                &format!("k{k}"),
                DECK,
                "person",
                k,
                &|_| "Knight".into(),
            )
        })
        .collect();
    app(&mut w).with(|g: &mut GoldfishRuns, app| more.iter().for_each(|board| g.put_target(app, board.clone())));
    until(&mut w, "every board kept", |w| doc(w).targets.len() == 31);
    app(&mut w).with(|g: &mut GoldfishRuns, app| more.iter().for_each(|board| g.drop_target(app, &board.id)));
    w.keep("other", "Another deck", &[0, 1], None);
    app(&mut w).builder.deck_id = Some("other".into());
    w.settled();
    until(&mut w, "the other's", |w| runs(w).read());
    assert_eq!(runs(&w).doc().map_or(0, |doc| doc.targets.len()), 0, "none of the first deck's boards is shown");
    library::delete(app(&mut w), DECK).expect("deleted");
    until(&mut w, "nothing being written", |w| !runs(w).filing());
    assert!(!file(&w).exists(), "nothing written after it was deleted is left");
}

/// The board being made is its deck's, and what a deleted deck left on show makes no file again.
#[test]
fn a_board_and_a_result_stay_with_the_deck_they_were_made_for() {
    let mut w = tall(Some(&with(&scout())));
    w.keep("other", "Another deck", &[0, 1], None);
    w.click("goldfish:new");
    w.click("goldfish:add:0:");
    w.click(&format!("goldfish:art:0:{SCOUT}"));
    assert!(runs(&w).editing.is_some());
    app(&mut w).builder.deck_id = Some("other".into());
    w.settled();
    assert!(runs(&w).editing.is_none() && !w.has("goldfish:save"), "it is not the other's");
    app(&mut w).builder.deck_id = Some(DECK.into());
    w.settled();
    until(&mut w, "the deck's file again", |w| runs(w).doc().is_some_and(|doc| doc.targets.len() == 1));
    dealt(&mut w, 12);
    assert!(runs(&w).shown.is_some());
    library::delete(app(&mut w), DECK).expect("deleted");
    assert!(runs(&w).shown.is_none());
    app(&mut w).with(|g: &mut GoldfishRuns, app| g.keep(app));
    until(&mut w, "nothing being written", |w| !runs(w).filing());
    assert!(!file(&w).exists());
    // Nor does a run of it that was under way put a result on show.
    let mut w = tall(Some(&with(&scout())));
    app(&mut w).with(|g: &mut GoldfishRuns, _| g.hands = Some(2_000));
    w.settled();
    w.click("goldfish:run");
    assert!(runs(&w).running().is_some());
    library::delete(app(&mut w), DECK).expect("deleted");
    assert!(runs(&w).running().is_none());
}

/// B1098: a file that holds what cannot be written again stays as it was, and the change that asked for it is told so.
#[test]
fn what_cannot_be_written_leaves_the_file_as_it_was() {
    let other = EndBoard { id: "t2".into(), name: "Theirs".into(), by: "ai".into(), ..scout() };
    let text = GoldfishDoc::decode(Some(&with(&scout()))).put_target(&other).encode().expect("written");
    let (first, rest) = text.split_once("\"t2\"").expect("the second board");
    let odd = format!("{first}\"t2\"{}", rest.replacen("\"all\":[", "\"all\":[{\"t\":\"later\",\"n\":1e400},", 1));
    assert_ne!(odd, text);
    let mut w = tall(Some(&odd));
    app(&mut w).with(|g: &mut GoldfishRuns, app| g.drop_target(app, "t1"));
    until(&mut w, "the change's end", |w| {
        w.said().iter().any(|words| words.contains("The end board was not saved: 1e400"))
    });
    assert_eq!(fs::read_to_string(file(&w)).expect("the file"), odd);
}

/// What a press asks for twice is done once, and a board deleted is no longer the one a run uses.
#[test]
fn what_is_asked_twice_is_done_once() {
    let knight = TargetDraft::default().add(BoardPlace::Field, &Needed::Card(KNIGHT));
    let knight = knight.board("t2", DECK, "person", 6, &|_| "Example Knight".into());
    let both = GoldfishDoc::decode(Some(&with(&scout()))).put_target(&knight).encode().expect("written");
    let mut w = tall(Some(&both));
    let chosen = |w: &Window| runs(w).chosen().map(|t| t.id.clone());
    assert_eq!(chosen(&w).as_deref(), Some("t1"), "the first");
    app(&mut w).with(|g: &mut GoldfishRuns, app| {
        g.target_id = Some("t2".into());
        g.drop_target(app, "t1");
    });
    until(&mut w, "the first gone", |w| doc(w).targets.len() == 1 && !runs(w).filing());
    assert_eq!(runs(&w).target_id.as_deref(), Some("t2"), "another's going changes nothing");
    app(&mut w).with(|g: &mut GoldfishRuns, app| g.drop_target(app, "t2"));
    until(&mut w, "the other gone", |w| doc(w).targets.is_empty() && !runs(w).filing());
    assert!(runs(&w).target_id.is_none());
    app(&mut w).with(|g: &mut GoldfishRuns, app| g.put_target(app, scout()));
    until(&mut w, "the board kept", |w| doc(w).targets.len() == 1 && !runs(w).filing());
    assert_eq!(runs(&w).target_id.as_deref(), Some("t1"), "one kept is the one chosen");
    // A run is one at a time, and as long as is asked, from the first moment.
    let deck = goldfish_deck(&w.hands.app);
    let setup = GoldfishSetup { hands: 400, ..GoldfishSetup::new(deck, scout()) };
    app(&mut w).with(|g: &mut GoldfishRuns, app| {
        assert!(g.start(app, setup.clone()));
        assert_eq!(g.progress().map(|p| (p.done, p.total)), Some((0, 400)));
        assert!(!g.start(app, GoldfishSetup { hands: 7, ..setup.clone() }));
    });
    ran(&mut w);
    let r = runs(&w).shown.clone().expect("a result").result;
    assert_eq!(r.hands, 400);
    assert!(r.ms > 0, "how long it took is said");
    app(&mut w).with(|g: &mut GoldfishRuns, app| (0..3).for_each(|_| g.keep(app)));
    until(&mut w, "it kept", |w| runs(w).shown.as_ref().is_some_and(|s| s.kept) && !runs(w).filing());
    app(&mut w).with(|g: &mut GoldfishRuns, app| g.keep(app));
    assert!(!runs(&w).filing(), "it is kept already");
    assert_eq!(doc(&w).results.len(), 1);
    // The next is kept as well.
    dealt(&mut w, 12);
    w.click("goldfish:keep");
    until(&mut w, "it kept", |w| runs(w).shown.as_ref().is_some_and(|s| s.kept));
    assert_eq!(doc(&w).results.len(), 2);
    // Hands are listed from the first again, whichever number is pressed; one is opened at a time.
    app(&mut w).with(|g: &mut GoldfishRuns, app| {
        g.listed = 96;
        g.pick(Some(HandPick::End(HandEnd::Reached)));
        assert_eq!(g.listed, 24);
        g.open(app, 0);
        g.open(app, 1);
        assert_eq!(g.opening(), Some(0));
    });
    until(&mut w, "the replay", |w| w.hands.shell.page() == PageId::Duel);
    // A seed that is no number is the first, and another is any but the last.
    app(&mut w).with(|g: &mut GoldfishRuns, _| {
        g.seed_text = "none".into();
        assert_eq!(g.seed(), 1);
        let clock = 0x018b_cfe5_687b_i64;
        g.reroll(clock);
        assert_eq!(g.seed_text, ((clock ^ (clock >> 29)) & 0x7fff_ffff).to_string());
    });
}

/// Where its folder cannot be made nothing is kept, and that is said.
#[test]
fn a_file_that_cannot_be_written_is_said() {
    let mut w = over(Form::Desk, (1920, 3000), 1.0, PageId::Builder, &WRITTEN);
    fs::write(w.dir.path().join("data/effects/goldfish"), "no folder").expect("written");
    open(&mut w);
    w.click("effects:tab:1");
    until(&mut w, "the deck's file", |w| runs(w).read());
    app(&mut w).with(|g: &mut GoldfishRuns, app| g.put_target(app, scout()));
    until(&mut w, "a word of it", |w| runs(w).said.is_some());
    let said = runs(&w).said.clone().expect("a word");
    assert!(said.contains("was not saved"), "{said}");
    says(&w, &said);
    assert_eq!(fs::read(w.dir.path().join("data/effects/goldfish")).expect("there"), b"no folder");
}

#[test]
fn a_result_is_brought_into_sight_on_a_phone() {
    let mut w = page(Form::Phone { tall: true }, (1080, 2400), 2.625, Some(&with(&scout())));
    app(&mut w).with(|g: &mut GoldfishRuns, _| g.hands = Some(12));
    app(&mut w).scrolls.insert("scroll:effects".into(), 700.0);
    w.settled();
    w.click("goldfish:run");
    ran(&mut w);
    w.settled();
    let at = w.hands.page.whole("goldfish:result").expect("the result");
    let view = w.hands.page.whole("scroll:effects").expect("the page");
    assert!((at[1] - view[1]).abs() <= 1.0, "{at:?} in {view:?}");
}

/// Each choice above the run is the run's, and each number of its result opens the hands it counts.
#[test]
fn a_run_is_made_as_it_was_chosen_and_each_number_opens_its_own_hands() {
    let mut w = tall(Some(&with(&scout())));
    assert!(w.has("goldfish:hands:0") && !w.has("goldfish:hands:4"), "four to choose from");
    w.click("goldfish:hands:0");
    w.click("goldfish:first:1");
    let seed = runs(&w).seed_text.clone();
    w.click("goldfish:reroll");
    assert!(runs(&w).seed_text != seed && runs(&w).seed() > 0);
    w.click("goldfish:run");
    ran(&mut w);
    let r = runs(&w).shown.clone().expect("a result").result;
    assert_eq!((r.first, i64::from(r.hands), r.seed), (false, 500, runs(&w).seed()));
    says(&w, "going second");
    for (name, pick, n) in [
        ("reached", HandPick::End(HandEnd::Reached), r.reached),
        ("no-line", HandPick::End(HandEnd::NoLine), r.no_line),
        ("undecided", HandPick::End(HandEnd::Undecided), r.undecided),
        ("held", HandPick::HeldUnknown, r.held_unknown),
        ("touched", HandPick::TouchedUnknown, r.touched_unknown),
    ] {
        assert_eq!(browse::hands(&r, pick).len(), usize::try_from(n).expect("a count"), "{name}");
        if w.has(&format!("goldfish:pick:{name}")) {
            w.click(&format!("goldfish:pick:{name}"));
            assert_eq!(runs(&w).picked, Some(pick), "{name}");
            w.click("goldfish:put-away");
        } else {
            assert_eq!(n, 0, "{name} is offered when it counts any");
        }
    }
    // A count of the person's own stands among the four.
    app(&mut w).with(|g: &mut GoldfishRuns, _| g.hands = Some(777));
    w.settled();
    assert!(w.has("goldfish:hands:4"));
    says(&w, "777");
}

/// What of a board the editor cannot draw it keeps as it was written, until the person takes it out; Ai's becomes theirs.
#[test]
fn a_board_keeps_what_the_editor_cannot_draw() {
    let board = scout();
    let BoardCond::Controls(once) = board.all[0].clone() else { panic!("a card on the field") };
    // The same card asked for twice over: one section shows it once.
    let deep = BoardCond::Controls(board_cond::Matched { n: 3, ..once });
    let ais = EndBoard {
        by: "ai".into(),
        name: "Ai's own".into(),
        all: [board.all.clone(), vec![deep.clone()]].concat(),
        ..board
    };
    let mut w = tall(Some(&with(&ais)));
    until(&mut w, "the board on show", |w| w.has("goldfish:edit:t1"));
    w.click("goldfish:edit:t1");
    says(&w, "Edit end board");
    says(&w, "named this one. Saved here, it is yours.");
    says(&w, "Also, as written");
    w.click("goldfish:need:0:0+");
    w.click("goldfish:save");
    until(&mut w, "the board kept", |w| doc(w).targets.first().is_some_and(|t| t.by == "person"));
    let kept = doc(&w).targets[0].clone();
    assert_eq!((kept.id.as_str(), kept.name.as_str()), ("t1", "Ai's own"));
    assert!(kept.all.contains(&deep), "{:?}", kept.all);
    until(&mut w, "the board on show again", |w| w.has("goldfish:edit:t1"));
    w.click("goldfish:edit:t1");
    never(&w, "Saved here, it is yours.");
    w.click("goldfish:unkeep:0");
    never(&w, "Also, as written");
    // A name is a hundred and twenty characters at most.
    app(&mut w).with(|g: &mut GoldfishRuns, _| g.editing.as_mut().expect("editing").draft.name = String::new());
    w.settled();
    w.click("effects:in:board");
    w.typed(&"n".repeat(130));
    assert_eq!(runs(&w).editing.as_ref().expect("editing").draft.name.len(), 120);
    w.click("goldfish:save");
    until(&mut w, "the board kept", |w| !doc(w).targets[0].all.contains(&deep));
}
