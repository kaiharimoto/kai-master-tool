//! A guide's numbers held to the deck (`ai/recheck.rs`): the ones worked out on another list are asked again out of sight, and
//! nothing else is touched.

use neue_pages_common as common;

use common::ai::{Made, window};
use common::window::Window;
use neue_core::ai::evidence::evidence;
use neue_core::ai::evidence::ledger::{self, Proof, Proven, Status};
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::recheck;
use neue_pages::builder::Form;

const AT: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const DECK: &str = "lanterns";
const GUIDE: &str = "ai/guides/lanterns.md";

fn write(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("kept");
}

fn proofs(w: &Window) -> Vec<Proven> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    let text = root.read(&format!("ai/{}", ledger::path(DECK))).expect("the ledger");
    ledger::read(Some(std::str::from_utf8(&text).expect("words")))
}

fn proof(tool: &str, input: &str, deck: &str) -> Proof {
    Proof {
        tool: tool.into(),
        input: input.into(),
        excerpt: String::new(),
        at: 1,
        deck: deck.into(),
        library: String::new(),
        code: String::new(),
    }
}

fn proven(entry: &str, status: Status, proofs: Vec<Proof>) -> Proven {
    Proven { entry: entry.into(), proofs, status, checked_at: 1, note: String::new() }
}

/// The builder on a deck of its own, whose guide says `all`.
fn with(all: &[Proven]) -> (Window, Made) {
    let (mut w, made) = window(AT);
    w.hands.app.builder.deck_id = Some(DECK.into());
    let entries: Vec<&str> = all.iter().map(|p| p.entry.as_str()).collect();
    write(&w, GUIDE, &format!("# Guide\n\n- {}\n", entries.join("\n- ")));
    write(&w, &format!("ai/{}", ledger::path(DECK)), &ledger::write(all).expect("written"));
    w.settled();
    (w, made)
}

fn settled(w: &mut Window) {
    for _ in 0..12_000 {
        w.settled();
        if !recheck::under_way(&w.hands.app) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it never ended");
}

fn of(w: &Window, entry: &str) -> Proven {
    proofs(w).into_iter().find(|p| p.entry == entry).expect("an entry")
}

/// The first card of the builder's deck asked after in an opening five, and how often it is there, in words to a tenth.
fn odds(w: &Window) -> (String, String) {
    let state = &w.hands.app.builder;
    let (id, size) = (state.deck.main[0], state.deck.main.len());
    let copies = state.deck.main.iter().filter(|card| **card == id).count();
    let none: f64 = (0..5).map(|drawn| (size - copies - drawn) as f64 / (size - drawn) as f64).product();
    let name = &state.cards.by_id(id).expect("a card").name;
    (serde_json::json!({"cards": [name], "turn": "first"}).to_string(), format!("{:.1}%", (1.0 - none) * 100.0))
}

#[test]
fn a_stale_number_is_worked_out_again_on_the_deck_as_it_is() {
    let (asked, there) = odds(&window(AT).0);
    let right = &*format!("Odds: it is in the opener {there} of the time.");
    let wrong = "Odds: it is in the opener 99.9% of the time.";
    let theirs = "A line of Ai's code: 30%.";
    let goldfish = "A line gets there 50% of the time.";
    let code = Proof { code: "odds@1#1a2b3c4d5e6f".into(), ..proof("code_run", "{}", "old") };
    let all = [
        proven(right, Status::Checked, vec![proof("hand_odds", &asked, "another list")]),
        proven(wrong, Status::Checked, vec![proof("hand_odds", &asked, "another list")]),
        proven(theirs, Status::Stale, vec![code]),
        proven(goldfish, Status::Stale, vec![proof("goldfish", "{}", "another list")]),
    ];
    let (mut w, _made) = with(&all);
    recheck::read(&mut w.hands.app, DECK);
    assert!(proofs(&w).iter().all(|p| p.status == Status::Stale), "marked there and then: {:?}", proofs(&w));
    assert!(recheck::under_way(&w.hands.app));
    settled(&mut w);
    let state = &w.hands.app.builder;
    let print = ledger::fingerprint(&state.deck, Some(&|id: CardId| state.cards.by_id(id)));
    let checked = of(&w, right);
    assert_eq!((checked.status, checked.proofs[0].deck.as_str()), (Status::Checked, print.as_str()), "{checked:?}");
    assert!(checked.checked_at > 1 && checked.note.is_empty());
    let said = of(&w, wrong);
    assert_eq!(said.status, Status::Contradicted, "{said:?}");
    assert!(said.note.starts_with("the check now says: ") && said.note.contains("at least 1 of"), "{}", said.note);
    // One by Ai's code is never revived, and one the app cannot work out alone stays as it was.
    assert_eq!([of(&w, theirs).status, of(&w, goldfish).status], [Status::Stale; 2]);
    // The guide Ai reads says so, and is not asked again of what is settled.
    let read = recheck::read(&mut w.hands.app, DECK);
    assert!(read[0].starts_with(right) && read[1].contains("the check now says"), "{read:?}");
}

/// `ChecksBeforeCardsTest.aGuidesNumberIsNotCalledStale`: the deck's first card stands in another printing, which only the cards
/// can tell.
#[test]
fn before_the_cards_are_read_no_number_is_called_stale() {
    let entry = "A line gets there 50% of the time.";
    let (mut w, _made) = with(&[proven(entry, Status::Checked, vec![proof("goldfish", "{}", "")])]);
    let state = &mut w.hands.app.builder;
    let first = state.cards.by_id(state.deck.main[0]).expect("a card").clone();
    let other = CardId(900_000_911);
    let known = CardIndex::build(vec![Card { alternate_ids: vec![other], ..first }]);
    state.deck.main[0] = other;
    let print = ledger::fingerprint(&state.deck, Some(&|id: CardId| known.by_id(id)));
    assert_ne!(print, ledger::fingerprint(&state.deck, Some(&|_: CardId| None)));
    state.cards = std::sync::Arc::default();
    let held = [proven(entry, Status::Checked, vec![proof("goldfish", "{}", &print)])];
    write(&w, &format!("ai/{}", ledger::path(DECK)), &ledger::write(&held).expect("written"));
    assert_eq!(recheck::read(&mut w.hands.app, DECK), [format!("{entry} [checked by goldfish]")]);
    assert_eq!(proofs(&w), held);
}

/// `CodeProofStaleTest.aRecheckNeverRevivesCodeAndTurningItOffStalesIt`.
#[test]
fn a_recheck_never_revives_code_and_turning_it_off_stales_it() {
    let by = |deck: &str| vec![Proof { code: "odds@1#1a2b3c4d5e6f".into(), ..proof("code_run", "{}", deck) }];
    let all = [proven("Stale 30%.", Status::Stale, by("")), proven("Checked 40%.", Status::Checked, by("x"))];
    let (mut w, _made) = with(&all);
    w.hands.app.update_settings(|s| s.ai.code_proofs = false);
    recheck::read(&mut w.hands.app, DECK);
    settled(&mut w);
    assert!(proofs(&w).iter().all(|p| p.status == Status::Stale), "{:?}", proofs(&w));
}

/// An instrument is asked again with the arguments it had, of this deck where it named none.
#[test]
fn an_instruments_number_is_asked_again_of_the_instrument() {
    let input = r#"{"name": "openings", "args": {"conditions": ["Made-up openers>=0"], "hands": 100}}"#;
    let entry = "Openings: it holds 100% of the time.";
    let none = r#"{"name": "no such study"}"#;
    let kept = "A study that is gone: 12%.";
    let all = [
        proven(entry, Status::Stale, vec![proof("world_tool", input, "another list")]),
        proven(kept, Status::Stale, vec![proof("world_tool", none, "another list")]),
    ];
    let (mut w, _made) = with(&all);
    recheck::read(&mut w.hands.app, DECK);
    settled(&mut w);
    assert_eq!(of(&w, entry).status, Status::Checked, "{:?}", of(&w, entry));
    assert_eq!(of(&w, kept), all[1], "one that cannot be asked leaves it as it was");
}

/// What the person said in a proof counts still when the number beside it is asked again: it never hung on the deck.
#[test]
fn what_the_person_said_still_proves_its_own_number() {
    let (asked, there) = odds(&window(AT).0);
    let entry = &*format!("Odds: in the opener {there} of the time, and I win 61.7% of those games.");
    let said = Proof { excerpt: "I win 61.7% of those games".into(), ..proof(evidence::PERSON, "", "") };
    let all = [proven(entry, Status::Stale, vec![proof("hand_odds", &asked, "another list"), said.clone()])];
    let (mut w, _made) = with(&all);
    recheck::read(&mut w.hands.app, DECK);
    settled(&mut w);
    let now = of(&w, entry);
    assert_eq!((now.status, &now.proofs[1]), (Status::Checked, &said), "{now:?}");
}

/// A number kept once because it was put into the calculator is told from one the app worked out, when it is asked again and not before.
#[test]
fn a_number_put_into_a_sum_loses_its_mark_when_it_is_asked_again() {
    let (asked, there) = odds(&window(AT).0);
    let bare = Proof { excerpt: "61.7 = 61.7".into(), ..proof("calculate", "{}", "") };
    let worked = Proof { excerpt: "617/1000 = 0.617 (61.7%)".into(), ..proof("calculate", "{}", "") };
    let cut = Proof { excerpt: format!("0.617+{}", "0+".repeat(197)), ..proof("calculate", "{}", "") };
    let entry = |of: &str| format!("Odds: {of}, in the opener {there} of the time, and I win 61.7% of those games.");
    let hand = |list: &str| proof("hand_odds", &asked, list);
    let all = [
        proven(&entry("one"), Status::Stale, vec![hand("another list"), bare.clone()]),
        proven(&entry("two"), Status::Stale, vec![hand("another list"), worked]),
        proven(&entry("three"), Status::Stale, vec![hand("another list"), cut]),
        proven("I win 61.7% of games.", Status::Checked, vec![bare]),
    ];
    let (mut w, _made) = with(&all);
    recheck::read(&mut w.hands.app, DECK);
    settled(&mut w);
    let now = of(&w, &entry("one"));
    assert_eq!((now.status, &*now.note), (Status::Stale, ledger::PUT_INTO_A_SUM), "nothing says it is wrong: {now:?}");
    let worn = recheck::read(&mut w.hands.app, DECK);
    let told = "[stale: the number was only put into a sum, which does not work it out \u{2014} compute it before relying on it]";
    assert!(worn.iter().any(|e| *e == format!("{} {told}", entry("one"))), "{worn:?}");
    assert!(!recheck::under_way(&w.hands.app), "what asking again does not mend is not asked at each reading");
    assert_eq!(of(&w, &entry("two")).status, Status::Checked);
    assert_eq!(of(&w, &entry("three")).note, ledger::PUT_INTO_A_SUM, "a sum cut short holds no answer");
    assert_eq!(of(&w, "I win 61.7% of games."), all[3], "what is not asked again stands");
}

/// Odds asked of another deck are that deck's, and never this one's.
#[test]
fn odds_of_another_deck_are_asked_of_it_again() {
    let (asked, here) = odds(&window(AT).0);
    let mut asked: serde_json::Value = serde_json::from_str(&asked).expect("json");
    asked["deck_id"] = "other".into();
    // Every card of the other deck is the one asked after.
    let entry = "Odds: the other list opens it 100% of the time.";
    assert_ne!(here, "100.0%");
    let (mut w, _made) = with(&[proven(entry, Status::Stale, vec![proof("hand_odds", &asked.to_string(), "x")])]);
    let mut deck = w.hands.app.builder.deck.clone();
    let first = deck.main[0];
    deck.main.fill(first);
    let library = w.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "other", "Other", &deck, None, "", 1).expect("kept");
    recheck::read(&mut w.hands.app, DECK);
    settled(&mut w);
    assert_eq!(of(&w, entry).status, Status::Checked, "{:?}", of(&w, entry));
}

#[test]
fn what_was_worked_out_for_a_list_that_changed_meanwhile_is_not_written_down() {
    let (asked, there) = odds(&window(AT).0);
    let entry = &*format!("Odds: it is in the opener {there} of the time.");
    let all = [proven(entry, Status::Stale, vec![proof("hand_odds", &asked, "another list")])];
    let (mut w, _made) = with(&all);
    recheck::read(&mut w.hands.app, DECK);
    assert!(recheck::under_way(&w.hands.app));
    w.hands.app.builder.deck.main.pop();
    settled(&mut w);
    assert_eq!(of(&w, entry).status, Status::Stale);
    // Nor for another deck opened meanwhile, though its list is the same.
    let library = w.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, DECK, "Lanterns", &w.hands.app.builder.deck, None, "", 1).expect("kept");
    recheck::read(&mut w.hands.app, DECK);
    w.hands.app.builder.deck_id = Some("another".into());
    settled(&mut w);
    assert_eq!(of(&w, entry).status, Status::Stale);
    w.hands.app.builder.deck_id = Some(DECK.into());
    // An entry written over while it was asked is left as it is now.
    recheck::read(&mut w.hands.app, DECK);
    let other = proven("Rewritten.", Status::Quoted, Vec::new());
    write(&w, &format!("ai/{}", ledger::path(DECK)), &ledger::write(std::slice::from_ref(&other)).expect("written"));
    settled(&mut w);
    assert_eq!(proofs(&w), [other]);
}
