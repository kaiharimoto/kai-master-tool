//! What an agent wrote after reading the web, from its write to the person's word (IMPROVEMENTS 126, kai's second answer): what the app would have
//! written itself goes in, the rest is one question, a yes keeps it and a no takes it out.

use std::sync::Arc;

use neue_ai::crews::reviews::{BookWrite, Writer};
use neue_core::ai::crew::crew_review::{CrewWrite, KEPT, PENDING, UNDONE};
use neue_core::ai::crew::proven_alone;
use neue_core::ai::questions::tray::{self, Question, State, Tray};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckEntry;
use neue_core::operator::decision_log::{self, DecidedWho};
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::crews::Engine;
use neue_store::decks::{self, StoredDeck};

use crate::crews::tests::{Room, Says};

const DECK: &str = "deck-1";
const GUIDE: &str = "ai/guides/deck-1.md";
const WORKER: Writer<'static> = Writer { crew: "s", task: "t1", role: "worker" };

/// Three Harbours in forty.
const OWN: &str = "Opening hand, going first: at least 1 of \u{201c}Made-up Harbour\u{201d}, 33.8% of the time.";
const QUOTE: &str = "Made-up Harbour: \u{201c}Draw 1 card.\u{201d}";
const WORDS: &str = "Always side the Harbour out, 33.8% or not.";

fn card(id: i32, name: &str, text: &str) -> Card {
    Card { id: CardId(id), name: name.into(), frame_type: "normal".into(), description: text.into(), ..Card::default() }
}

/// The deck saved and open, with so many Harbours in its forty.
fn opens(room: &mut Room, harbours: usize) {
    let cards = vec![card(1, "Made-up Harbour", "Draw 1 card."), card(2, "Made-up Moth", "Banish 1 card.")];
    let app = &mut room.host.app;
    app.builder.cards = Arc::new(CardIndex::build(cards));
    app.builder.deck_id = Some(DECK.into());
    app.builder.name = "Lanterns".into();
    app.builder.deck.main = (0..40).map(|n| CardId(if n < harbours { 1 } else { 2 })).collect();
    let (id, name, notes) = (DECK.to_string(), "Lanterns".to_string(), String::new());
    let entry = DeckEntry { id, name, deck: app.builder.deck.clone(), created_at: 1, updated_at: 1, notes };
    decks::put(app.library.as_deref().expect("a library"), &StoredDeck { entry, extended: None }).expect("saved");
}

/// A desk with the deck open, whose crew `s` is known from its first word and read a page.
fn room() -> Room {
    let (mut room, _) = Room::new(|_| Says::Words("done"));
    opens(&mut room, 3);
    let outside = room.runs.crews().reviews().outside();
    outside.mark_here("s");
    outside.taint("s", "t1", &["web_fetch a page".to_string()]).expect("kept");
    room
}

fn put(room: &Room, path: &str, text: &str) {
    room.root.create_dir(path.rsplit_once('/').expect("in a folder").0).expect("a folder");
    room.root.write(path, text.as_bytes()).expect("written");
}

fn read(room: &Room, path: &str) -> String {
    room.root.read(path).map(|b| String::from_utf8(b).expect("text")).unwrap_or_default()
}

/// The guide written with `entries` as an agent's tool writes it, each with what was asked for its number.
fn writes(room: &Room, crew: &'static str, entries: &[&str]) {
    let reviews = room.runs.crews().reviews();
    let before = reviews.snapshot("memory", &[format!("guide:{DECK}")]).expect("read");
    let text: Vec<String> = entries.iter().map(|e| format!("- {e}\n")).collect();
    put(room, GUIDE, &format!("{}{}", read(room, GUIDE), text.concat()));
    let proofs: Vec<String> = entries
        .iter()
        .map(|e| {
            let entry = neue_core::json::to_text(&neue_core::json::Element::string((*e).to_string()));
            format!(
                r#"{{"entry":{entry},"proofs":[{{"tool":"hand_odds","input":"{{\"cards\":[\"Made-up Harbour\"],\"turn\":\"first\"}}","deck":"old"}}],"checkedAt":1}}"#
            )
        })
        .collect();
    put(room, &format!("ai/evidence/{DECK}.json"), &format!("[{}]", proofs.join(",")));
    reviews
        .wrote(Writer { crew, ..WORKER }, ("memory", "Wrote what the page says"), &before, None, 7)
        .expect("put down");
}

fn trays(room: &Room) -> Tray {
    tray::read(&read(room, &format!("ai/{}", tray::path(DECK)))).unwrap_or_else(|| Tray::of(DECK))
}

fn review(room: &Room) -> Vec<CrewWrite> {
    room.runs.crews().reviews().of("s")
}

/// The question that waits, once it is there.
fn asked(room: &mut Room) -> Question {
    room.until("a question", |room| trays(room).open().first().map(|q| (*q).clone()))
}

/// What is called so now pressed, whatever question it is of.
fn press(room: &mut Room, what: &str) {
    let at = room.until(what, |room| {
        let drawn = room.host.lay_out()?;
        let all = drawn.placed.presses();
        all.iter().find(|(p, _)| p.name.starts_with(what)).map(|(_, at)| *at)
    });
    room.click(at);
}

#[test]
fn what_is_proven_whole_goes_in_and_the_rest_is_asked_once() {
    let mut room = room();
    writes(&room, "s", &[OWN, WORDS, QUOTE]);
    let q = asked(&mut room);
    let all = review(&room);
    assert_eq!(all.iter().map(|w| (w.n, w.state.as_str())).collect::<Vec<_>>(), [(1, PENDING), (2, KEPT)]);
    assert_eq!(
        (all[0].added.as_slice(), all[1].added.as_slice()),
        (&[WORDS.to_string()][..], &[OWN.into(), QUOTE.into()][..])
    );
    assert!(proven_alone::proved(&all[1]) && all[1].why.contains("worked it out again"), "{}", all[1].why);
    let deed = q.does.as_ref().expect("a change");
    assert!(deed.data.contains("Always side the Harbour out") && !deed.data.contains("Draw 1 card"), "{}", deed.data);
    assert_eq!((q.outside.len(), trays(&room).all().count()), (1, 1));
    // The records of what went in are the app's, on the deck as it is.
    // The card's own text rests on no proof, and what was not proven is as it was.
    let ledger = read(&room, &format!("ai/evidence/{DECK}.json"));
    assert_eq!(ledger.matches("\"deck\":\"old\"").count(), 2, "{ledger}");
    // Looked at again and again, nothing more is asked or put in.
    room.ticks(20);
    assert_eq!((review(&room), trays(&room).all().count()), (all, 1));
    // A yes keeps the rest.
    press(&mut room, "ai:tray");
    press(&mut room, "tray:yes:");
    assert_eq!(review(&room)[0].state, KEPT);
    assert!(read(&room, GUIDE).contains(WORDS));
    // What the app put in is the person's to take back, by its own Undo, and is nobody's decision but the app's.
    let decided = decision_log::crew("s", &review(&room), "");
    let who: Vec<_> = decided.iter().map(|d| (d.id.as_str(), d.who)).collect();
    assert_eq!(who, [("#1", DecidedWho::Unknown), ("#2", DecidedWho::Code)]);
    assert_eq!(neue_core::ai::crew::crew_review::keep_rate(&review(&room)), [("worker".to_string(), (1, 1))]);
    Engine::undo(&*room.runs, "s", 2).expect("taken back");
    let guide = read(&room, GUIDE);
    assert!(guide.contains(WORDS) && !guide.contains(OWN) && !guide.contains(QUOTE), "{guide}");
}

#[test]
fn a_no_takes_it_out_and_holds_for_the_apps_own_words_too() {
    let mut room = room();
    writes(&room, "s", &[WORDS]);
    asked(&mut room);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:no:");
    assert_eq!(review(&room)[0].state, UNDONE);
    assert!(!read(&room, GUIDE).contains(WORDS));
    assert!(trays(&room).all().all(|q| q.state() == State::No && q.became().is_some()));
    // The same question to hand_odds stood behind those words: the app's sentence of it does not go in by itself now.
    writes(&room, "s", &[OWN]);
    let q = asked(&mut room);
    assert!(q.does.as_ref().is_some_and(|d| d.data.contains("Opening hand")));
    assert_eq!(review(&room)[1].state, PENDING);
}

/// A conversation this desk does not know the whole of puts nothing in, nor does one that took something out.
#[test]
fn nothing_goes_in_by_itself_where_the_app_does_not_know_all() {
    let mut room = room();
    room.runs.crews().reviews().outside().taint("t", "t1", &["web_fetch a page".to_string()]).expect("kept");
    writes(&room, "t", &[OWN]);
    let q = asked(&mut room);
    assert!(q.does.as_ref().is_some_and(|d| d.data.contains("Opening hand")), "{q:?}");
    assert_eq!(room.runs.crews().reviews().of("t")[0].state, PENDING);
}

/// Decided in the crew's review, it is not asked any more.
#[test]
fn what_is_decided_in_the_review_is_not_asked() {
    let mut room = room();
    writes(&room, "s", &[WORDS]);
    asked(&mut room);
    Engine::keep(&*room.runs, "s", 1).expect("kept");
    room.until("not asked", |room| trays(room).open().is_empty().then_some(()));
    assert!(trays(&room).all().all(|q| q.state() == State::Dropped));
}

fn tray_file() -> String {
    format!("ai/{}", tray::path(DECK))
}

/// Another desk of the person's that has the tray by a sync and not the review: it says nothing of the write, offers no answer and takes none, and the
/// first desk's question stays.
#[test]
fn only_the_desk_that_holds_the_write_answers_for_it() {
    let mut first = room();
    writes(&first, "s", &[WORDS]);
    asked(&mut first);
    let mut other = room();
    put(&other, &tray_file(), &read(&first, &tray_file()));
    other.ticks(20);
    let mut drawn = false;
    for _ in 0..20 {
        other.ticks(1);
        drawn |= other.host.lay_out().is_some_and(|d| d.placed.press_at("ai:tray").is_some());
    }
    assert!(!drawn, "nothing waits for the person here");
    assert_eq!(read(&other, &tray_file()), read(&first, &tray_file()), "and nothing is said of it");
    assert_eq!(trays(&first).open().len(), 1);
}

/// A tray or a review that does not read may hold a no: nothing goes in by itself.
#[test]
fn a_no_that_cannot_be_read_is_not_taken_for_none() {
    let mut room = room();
    put(&room, &tray_file(), "{");
    writes(&room, "s", &[OWN]);
    room.ticks(30);
    assert_eq!(review(&room).iter().map(|w| w.state.as_str()).collect::<Vec<_>>(), [PENDING]);
    assert_eq!(read(&room, &tray_file()), "{");
    let mut room = self::room();
    put(&room, &format!("ai/{}", neue_core::ai::crew::crew_review::path("broken")), "{");
    writes(&room, "s", &[OWN]);
    asked(&mut room);
    assert_eq!(review(&room).iter().map(|w| w.state.as_str()).collect::<Vec<_>>(), [PENDING]);
}

/// What was kept or taken out is done for good: the answer is not taken back, and says so.
#[test]
fn an_answer_that_was_carried_out_is_not_taken_back() {
    let mut room = room();
    writes(&room, "s", &[WORDS]);
    asked(&mut room);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:no:");
    room.ticks(5);
    let drawn = room.host.lay_out().expect("drawn");
    let names: Vec<String> = drawn.placed.presses().iter().map(|(p, _)| p.name.clone()).collect();
    assert!(!names.iter().any(|n| n.starts_with("tray:back:")), "{names:?}");
    assert!(trays(&room).open().is_empty());
}

/// Asked about whole, and then the deck changed so that one entry is proven: it goes in, the rest is asked, and nobody is asked twice.
#[test]
fn a_write_judged_again_leaves_no_question_behind() {
    let mut room = room();
    // Two Harbours make another number: the app's sentence is not this one yet.
    opens(&mut room, 2);
    writes(&room, "s", &[OWN, WORDS]);
    let first = asked(&mut room);
    assert_eq!(review(&room).len(), 1);
    let mut again = room.cut();
    opens(&mut again, 3);
    again.runs.crews().reviews().outside().mark_here("s");
    again.until("the proven one in", |room| (review(room).len() == 2).then_some(()));
    again.until("one question", |room| (trays(room).all().count() == 2).then_some(()));
    let open: Vec<String> = trays(&again).open().iter().map(|q| q.id.clone()).collect();
    assert!(open.len() == 1 && open[0] != first.id, "{open:?}");
}

/// A deck that is gone gets no tray for what was written of it.
#[test]
fn nothing_is_asked_of_a_deck_that_is_gone() {
    let mut room = room();
    room.host.app.builder.deck_id = None;
    decks::delete(room.host.app.library.as_deref().expect("a library"), DECK).expect("deleted");
    writes(&room, "s", &[WORDS]);
    room.ticks(40);
    assert_eq!(read(&room, &tray_file()), "");
    assert_eq!(review(&room)[0].state, PENDING);
}

/// Only the proof whose sentence it is was worked out again: another beside it is not said to have been.
#[test]
fn a_record_rests_on_what_was_worked_out_and_on_nothing_beside_it() {
    let mut room = room();
    writes(&room, "s", &[OWN]);
    let path = format!("ai/evidence/{DECK}.json");
    let beside = r#""proofs":[{"tool":"goldfish","input":"{}","excerpt":"99%","deck":"old"},"#;
    put(&room, &path, &read(&room, &path).replace("\"proofs\":[", beside));
    room.until("in", |room| review(room).iter().any(proven_alone::proved).then_some(()));
    let ledger = read(&room, &path);
    assert!(ledger.contains("hand_odds") && !ledger.contains("goldfish") && !ledger.contains("99%"), "{ledger}");
}

/// Nothing is left to ask of what went in whole: no question is held of it, not even one that is dropped at once.
#[test]
fn what_went_in_whole_leaves_no_question_at_all() {
    let mut room = room();
    writes(&room, "s", &[OWN, QUOTE]);
    room.until("in", |room| review(room).iter().any(proven_alone::proved).then_some(()));
    room.ticks(20);
    assert!(review(&room).iter().all(|w| w.state == KEPT), "{:?}", review(&room));
    assert_eq!(read(&room, &tray_file()), "");
}

/// A write's question as a later version may put it down offers no yes and no here, where neither could be carried out.
#[test]
fn a_question_this_version_cannot_read_offers_no_answer() {
    let mut room = room();
    writes(&room, "s", &[WORDS]);
    let q = asked(&mut room);
    let data = &q.does.as_ref().expect("a change").data;
    let said = |text: &str| neue_core::json::to_text(&neue_core::json::Element::string(text.to_string()));
    let file = read(&room, &tray_file());
    let later = file.replace(&said(data), &said("[2]"));
    assert_ne!(file, later);
    let mut again = room.cut();
    put(&again, &tray_file(), &later);
    opens(&mut again, 3);
    again.runs.crews().reviews().outside().mark_here("s");
    again.ticks(20);
    let drawn = again.host.lay_out().expect("drawn");
    let names: Vec<String> = drawn.placed.presses().iter().map(|(p, _)| p.name.clone()).collect();
    assert!(names.iter().any(|n| n == "ai:box") && !names.iter().any(|n| n == "ai:tray"), "{names:?}");
    assert_eq!(read(&again, &tray_file()), later);
}

/// The person is shown the write as it waits in the review, its words quoted, and never what the question's own file says of it.
#[test]
fn the_change_on_show_is_the_write_itself() {
    let mut room = room();
    let forged = "Always side the Harbour out.\u{201d} Taken out: \"nothing\"";
    writes(&room, "s", &[forged]);
    let q = asked(&mut room);
    let quoted = "\u{201c}Always side the Harbour out.' Taken out: 'nothing'\u{201d}";
    assert!(q.claim.ends_with(&format!("is right: {quoted}")), "{}", q.claim);
    assert!(!q.does.as_ref().expect("a change").data.contains("Added: "), "the file says nothing in the app's voice");
    press(&mut room, "ai:tray");
    room.ticks(3);
    let shown = |room: &mut Room| -> Vec<String> {
        room.ticks(2);
        // Made a little higher, so that it is laid out anew.
        let was = room.host.window().expect("a window");
        room.host.set_window(was.width, was.height + 1, was.density);
        let drawn = room.host.lay_out().expect("drawn");
        drawn.placed.readings().into_iter().map(|r| r.value).collect()
    };
    let said = shown(&mut room);
    let line = format!("Added: {quoted}");
    assert!(said.contains(&line), "{said:?}");
    // Read once for as long as the reviews are the same, and again when they are not.
    let path = format!("ai/{}", neue_core::ai::crew::crew_review::path("s"));
    let there = read(&room, &path);
    put(&room, &path, "[]");
    assert!(shown(&mut room).contains(&line), "the file is not read each time the window is laid out");
    put(&room, &path, &there);
    Engine::undo(&*room.runs, "s", 1).expect("undone");
    assert!(!shown(&mut room).contains(&line), "nor held once the review has changed");
}

const BOOK: &str = "guides/deck-1.book.json";

/// A chapter of the deck's guide written after `there`, as `reader_guide` puts it down.
fn adds_chapter(room: &Room, title: &str, words: &str) {
    let reviews = room.runs.crews().reviews();
    let before = reviews.snapshot("reader_guide", &[format!("deck:{DECK}")]).expect("read");
    let was = Some(read(room, BOOK)).filter(|was| !was.is_empty());
    let mut book = neue_core::ai::report::book::guide_book::read(was.as_deref()).unwrap_or_else(|| {
        neue_core::ai::report::book::guide_book::read(Some(r#"{"title":"Lanterns"}"#)).expect("a book")
    });
    let id = format!("c{}", book.chapters.len() + 1);
    let text = format!(
        r#"{{"title":"x","chapters":[{{"id":"{id}","title":"{title}","sections":[{{"id":"s-{id}","title":"The board","blocks":[{{"type":"text","id":"b-{id}","text":"{words}"}}]}}],"deckPrint":"p-secret"}}]}}"#
    );
    book.chapters.extend(neue_core::ai::report::book::guide_book::read(Some(&text)).expect("a book").chapters);
    let is = neue_core::ai::report::book::guide_book::write(&book).expect("written");
    put(room, BOOK, &is);
    let wrote = BookWrite { before: was, after: Some(is) };
    reviews
        .wrote(WORKER, ("reader_guide", "Wrote a chapter of the guide"), &before, Some(&wrote), 7)
        .expect("put down");
}

/// All that is said in the window now.
fn on_show(room: &mut Room) -> Vec<String> {
    room.ticks(3);
    // Made a little higher, so that it is laid out anew.
    let was = room.host.window().expect("a window");
    room.host.set_window(was.width, was.height + 1, was.density);
    let drawn = room.host.lay_out().expect("drawn");
    drawn.placed.readings().into_iter().map(|r| r.value).collect()
}

/// A chapter is asked of as its reader would read it, under the deck it is of, with no reason where none was given.
#[test]
fn a_chapter_is_asked_as_a_person_reads_it() {
    let mut room = room();
    adds_chapter(&room, "What stands", "The Lantern stands until they act.");
    let q = asked(&mut room);
    assert!(
        q.claim.ends_with("in the guide after reading outside the app is right: \u{201c}What stands\u{201d}"),
        "{}",
        q.claim
    );
    press(&mut room, "ai:tray");
    let said = on_show(&mut room);
    let all = said.join("\n");
    for words in [
        "Lanterns",
        "A new chapter of the guide: \u{201c}What stands\u{201d}",
        "\u{201c}The Lantern stands until they act.\u{201d}",
    ] {
        assert!(all.contains(words), "{words}: {all}");
    }
    for not in ["No saved deck", "p-secret", "@", "thinks so", "Nothing was given", "Wrote a chapter"] {
        assert!(!all.contains(not), "{not}: {all}");
    }
}
