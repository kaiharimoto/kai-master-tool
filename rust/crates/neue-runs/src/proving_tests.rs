//! What an agent wrote after reading the web, from its write to the person's word (IMPROVEMENTS 126, kai's second answer): what the app would have
//! written itself goes in, the rest is one question, a yes keeps it and a no takes it out.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::crews::reviews::{BookWrite, Writer};
use neue_core::ai::crew::crew_review::{CrewWrite, KEPT, PENDING, UNDONE};
use neue_core::ai::crew::proven_alone;
use neue_core::ai::questions::reading;
use neue_core::ai::questions::tray::{self, Question, State, Tray};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckEntry;
use neue_core::operator::decision_log::{self, DecidedWho};
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::crews::Engine;
use neue_store::decks::{self, StoredDeck};

use crate::crews::tests::{Room, Says};

mod help_tests;
mod one_evening_tests;
mod ten_nights_tests;
mod ten_plans_tests;
mod waiting_noes_tests;

const DECK: &str = "deck-1";
const GUIDE: &str = "ai/guides/deck-1.md";
const WORKER: Writer<'static> = Writer { crew: "s", task: "t1", role: "worker" };

/// Three Harbours in forty.
const OWN: &str = "Opening hand, going first: at least 1 of \u{201c}Made-up Harbour\u{201d}, 33.8% of the time.";
const QUOTE: &str = "Made-up Harbour: \u{201c}Draw 1 card.\u{201d}";
const QUOTE_OF_THE_MOTH: &str = "Made-up Moth: \u{201c}Banish 1 card.\u{201d}";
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
    // Its show has been seen: it would break in by the clock.
    room.host.app.update_settings(|s| s.ai.takeover = "seen".into());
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

/// The hour of a write, never the same twice: the app tells two writes apart by it.
fn hour() -> i64 {
    static LAST: AtomicI64 = AtomicI64::new(0);
    let now = crate::talk::now();
    LAST.fetch_max(now - 1, Ordering::Relaxed);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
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
        .wrote(Writer { crew, ..WORKER }, ("memory", "Wrote what the page says"), &before, None, hour())
        .expect("put down");
}

/// The write `n` kept in the swarm's own block, as its Keep does it.
fn keeps_in_the_chat(room: &Room, n: i32) {
    Engine::keep(&*room.runs, "s", n).expect("kept");
}

/// The write `n` taken back there, as its Undo does it.
fn undoes_in_the_chat(room: &Room, n: i32) {
    Engine::undo(&*room.runs, "s", n).expect("undone");
}

/// The swarm's conversation deleted.
fn deletes_its_chat(room: &Room) {
    Engine::gone(&*room.runs, "s").expect("gone");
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
    if ["tray:yes:", "tray:no:", "tray:later:"].iter().any(|of| what.starts_with(of)) {
        // A question that came in another's place rests until the second click of two is past.
        thread::sleep(Duration::from_millis(720));
    }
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

/// A conversation this desk does not know the whole of puts nothing in, nor does one that took something out: not one begun elsewhere, and
/// not one begun here that a sync has brought back since (B1456).
#[test]
fn nothing_goes_in_by_itself_where_the_app_does_not_know_all() {
    for (crew, begun_here) in [("t", false), ("u", true)] {
        let mut room = room();
        let outside = room.runs.crews().reviews().outside();
        if begun_here {
            outside.mark_here(crew);
            outside.arrived(crew).expect("kept");
        }
        outside.taint(crew, "t1", &["web_fetch a page".to_string()]).expect("kept");
        writes(&room, crew, &[OWN]);
        let q = asked(&mut room);
        assert!(q.does.as_ref().is_some_and(|d| d.data.contains("Opening hand")), "{q:?}");
        assert_eq!(room.runs.crews().reviews().of(crew)[0].state, PENDING, "{crew}");
    }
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
    assert!(!names.iter().any(|n| n.starts_with("tray:back:") || n == "shell:note"), "{names:?}");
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

const BOOK: &str = "ai/guides/deck-1.book.json";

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
/// Waited until a question that the press at `last` brought can be answered.
fn rests(last: &mut Instant) {
    thread::sleep(Duration::from_millis(720).saturating_sub(last.elapsed()));
    *last = Instant::now();
}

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

/// Three writes of one swarm after one page: a note, and two chapters.
fn three(room: &mut Room) {
    writes(room, "s", &[WORDS]);
    adds_chapter(room, "What stands", "The Lantern stands until they act.");
    adds_chapter(room, "What falls", "The Moth falls first.");
    room.until("three questions", |room| (trays(room).open().len() == 3).then_some(()));
}

fn names(room: &mut Room) -> Vec<String> {
    room.until("drawn", |room| {
        let drawn = room.host.lay_out()?;
        Some(drawn.placed.presses().iter().map(|(p, _)| p.name.clone()).collect())
    })
}

fn states(room: &Room) -> Vec<String> {
    review(room).iter().map(|w| w.state.clone()).collect()
}

/// What one swarm wrote after reading a page is one question: each thing by its name, opened by a press, one yes to all of it, and that yes taken back.
#[test]
fn what_one_swarm_wrote_is_asked_at_once() {
    let mut room = room();
    three(&mut room);
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("1 question for you"), "{all}");
    press(&mut room, "ai:tray");
    let all = on_show(&mut room).join("\n");
    for words in [
        "is right: 3 things",
        "In the guide: \u{201c}What stands\u{201d}",
        "In the guide: \u{201c}What falls\u{201d}",
        "In the guide: \u{201c}Always side",
    ] {
        assert!(all.contains(words), "{words}: {all}");
    }
    assert!(!all.contains("The Moth falls first."), "closed until it is opened: {all}");
    let last = trays(&room).all().find(|q| q.claim.contains("What falls")).map(|q| q.id.clone()).expect("asked");
    press(&mut room, &format!("tray:open:{last}"));
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("\u{201c}The Moth falls first.\u{201d}") && !all.contains("The Lantern stands"), "{all}");
    press(&mut room, "tray:yes:@");
    assert_eq!(states(&room), [KEPT, KEPT, KEPT]);
    assert!(trays(&room).all().all(|q| q.state() == State::Yes));
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("You said yes to all 3."), "{all}");
    press(&mut room, "shell:note");
    assert_eq!(states(&room), [UNDONE, UNDONE, UNDONE]);
    assert!(!read(&room, GUIDE).contains(WORDS) && !read(&room, BOOK).contains("The Moth"), "{}", read(&room, BOOK));
    room.ticks(5);
    assert!(trays(&room).open().is_empty(), "there is nothing left to say yes or no to");
    assert!(on_show(&mut room).join("\n").contains("Taken back"));
}

/// A no takes all of it out, the newest first.
#[test]
fn a_no_to_all_takes_all_of_it_out() {
    let mut room = room();
    three(&mut room);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:no:@");
    assert_eq!(states(&room), [UNDONE, UNDONE, UNDONE]);
    assert!(!read(&room, GUIDE).contains(WORDS) && !read(&room, BOOK).contains("The "), "{}", read(&room, BOOK));
    assert!(trays(&room).all().all(|q| q.state() == State::No));
    assert!(!names(&mut room).iter().any(|n| n == "shell:note"), "what a no took out stays out");
}

/// The yes is to the list as it was drawn. What was decided since is none of it, and what was written since is asked after it.
#[test]
fn a_yes_to_all_is_to_what_was_listed_and_to_nothing_else() {
    let mut room = room();
    three(&mut room);
    press(&mut room, "ai:tray");
    let yes = |names: Vec<String>| names.into_iter().find(|n| n.starts_with("tray:yes:@")).expect("a yes");
    let first = yes(names(&mut room));
    adds_chapter(&room, "Written since", "Nobody was shown this.");
    room.until("a fourth", |room| (trays(room).open().len() == 4).then_some(()));
    assert_eq!(yes(names(&mut room)), first, "the list stays as it is under their hand");
    assert!(!on_show(&mut room).join("\n").contains("Written since"));
    Engine::undo(&*room.runs, "s", 1).expect("taken out in the review");
    // Looked at as the window is laid out, which the person's own press in the review has it do.
    room.until("not asked", |room| {
        on_show(room);
        (trays(room).open().len() == 3).then_some(())
    });
    let all = on_show(&mut room).join("\n");
    assert!(
        all.contains("What falls") && !all.contains("Always side") && !all.contains("decided in the swarm"),
        "decided, it is not listed: {all}"
    );
    press(&mut room, "tray:yes:@");
    assert_eq!(states(&room), [UNDONE, KEPT, KEPT, PENDING]);
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("Nobody was shown this."), "by itself now: {all}");
}

/// Whoever wants them one by one gets each as it was.
#[test]
fn one_by_one_opens_them_singly() {
    let mut room = room();
    three(&mut room);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:singly");
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("3 left") && all.contains("is right: \u{201c}Always side"), "{all}");
    press(&mut room, "tray:no:q");
    assert_eq!(states(&room), [UNDONE, PENDING, PENDING]);
    press(&mut room, "tray:yes:q");
    assert_eq!(states(&room), [UNDONE, KEPT, PENDING]);
}

/// A phone's letter over the list is taken for each as the phone showed it.
#[test]
fn a_phone_answers_for_what_its_list_showed() {
    use neue_core::ai::questions::telling;
    use neue_core::ai::remote::remote_feed::{self, RemoteFeed};
    use neue_core::ai::remote::remote_messages::Decide;
    let mut room = room();
    three(&mut room);
    let feed = RemoteFeed { asks: room.runs.phone_asks(), ..RemoteFeed::default() };
    let there = remote_feed::decode(&remote_feed::encode(&feed).expect("written")).expect("read");
    let list = &there.asks[0];
    let parts: Vec<String> =
        telling::listed(list).expect("several").iter().map(|(id, print)| format!("{id}/{print}")).collect();
    let print = telling::print_ask(list).expect("whole");
    let letter = Decide {
        deck: DECK.into(),
        id: telling::SEVERAL.into(),
        yes: true,
        why: String::new(),
        print,
        approval: None,
        parts: parts.clone(),
    };
    // One of them says another thing now.
    let mut other = letter.clone();
    other.parts[0] = format!("{}/another", parts[0].split('/').next().expect("an id"));
    let said = neue_pages::remote::decided(&mut room.host.app, &other, "phone-1").expect("taken");
    assert!(said.contains("yes to all 2") && said.contains("1 of the list is not as you were shown"), "{said}");
    assert_eq!(states(&room).iter().filter(|s| *s == KEPT).count(), 2);
    let twice = neue_pages::remote::decided(&mut room.host.app, &other, "phone-1");
    assert!(twice.is_err(), "a letter that comes twice is no answer the second time");
}

/// A write on top of another is taken out before it, whichever way they were asked.
#[test]
fn what_rests_on_another_goes_first() {
    let mut room = room();
    adds_chapter(&room, "What stands", "The Lantern stands.");
    let reviews = room.runs.crews().reviews();
    let before = reviews.snapshot("reader_guide", &[format!("deck:{DECK}")]).expect("read");
    let was = read(&room, BOOK);
    let is = was.replace("The Lantern stands.", "The Moth stands.");
    put(&room, BOOK, &is);
    let wrote = BookWrite { before: Some(was), after: Some(is) };
    reviews.wrote(WORKER, ("reader_guide", "Wrote it again"), &before, Some(&wrote), 8).expect("put down");
    room.until("two questions", |room| (trays(room).open().len() == 2).then_some(()));
    press(&mut room, "ai:tray");
    press(&mut room, "tray:no:@");
    assert_eq!(states(&room), [UNDONE, UNDONE]);
    assert!(!read(&room, BOOK).contains("stands."), "{}", read(&room, BOOK));
}

/// A yes taken back takes out what they were shown, and nothing that is another by now.
#[test]
fn only_what_a_yes_let_in_is_taken_out() {
    let mut room = room();
    writes(&room, "s", &[WORDS]);
    asked(&mut room);
    assert!(Engine::takes_out(&*room.runs, "s", 1).is_err(), "nobody has kept it");
    assert_eq!(states(&room), [PENDING]);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:yes:");
    let path = format!("ai/{}", neue_core::ai::crew::crew_review::path("s"));
    let there = read(&room, &path);
    let other = there.replace("Wrote what the page says", "Wrote another thing");
    assert_ne!(there, other);
    put(&room, &path, &other);
    press(&mut room, "shell:note");
    assert_eq!(states(&room), [KEPT]);
    assert!(on_show(&mut room).join("\n").contains("not as you were shown it any more"));
    put(&room, &path, &there);
    press(&mut room, "shell:note");
    press(&mut room, "tray:do:");
    assert_eq!(states(&room), [UNDONE]);
    assert!(!read(&room, GUIDE).contains(WORDS));
}

/// A whole night's writes are one question, answered at one press, and Ai's own is asked beside them.
#[test]
fn a_nights_writes_are_one_question_beside_ais_own() {
    use neue_core::ai::questions::asking::{self, Ask, Held};
    use neue_core::ai::questions::tray::Asker;
    const MANY: usize = 40;
    let mut room = room();
    for n in 0..MANY {
        writes(&room, "s", &[&format!("Always side Harbour number {n} out.")]);
    }
    room.until("asked", |room| {
        on_show(room);
        (trays(room).open().len() == MANY).then_some(())
    });
    let own = Ask {
        claim: "The Moth comes first".into(),
        why: "It won.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "The first line.".into(),
        does: None,
        by: Asker { who: "ai".into(), run: "s".into(), task: String::new() },
        outside: Vec::new(),
        unlike: String::new(),
    };
    assert!(matches!(asking::hold(&trays(&room), &own, 9), Held::New(..)));
    press(&mut room, "ai:tray");
    press(&mut room, "tray:yes:@");
    assert!(states(&room).iter().all(|s| s == KEPT));
    press(&mut room, "shell:note");
    assert!(states(&room).iter().all(|s| s == UNDONE));
}

/// What found no room is asked once there is some.
#[test]
fn what_found_no_room_is_asked_when_there_is_some() {
    use neue_core::ai::questions::asking::MOST_WROTE;
    let mut room = room();
    for n in 0..=MOST_WROTE {
        writes(&room, "s", &[&format!("Always side Harbour number {n} out.")]);
    }
    room.until("asked", |room| {
        on_show(room);
        (trays(room).open().len() == MOST_WROTE).then_some(())
    });
    press(&mut room, "ai:tray");
    press(&mut room, "tray:yes:@");
    room.until("the last", |room| {
        on_show(room);
        (trays(room).open().len() == 1).then_some(())
    });
    assert_eq!(states(&room).iter().filter(|s| *s == PENDING).count(), 1);
}

/// A line that finds no room is followed by the engine once: the window comes to rest, what was written after it is asked about, and the line is asked
/// with what was found of it once there is room.
#[test]
fn a_line_with_no_room_is_followed_once() {
    use neue_core::ai::playbook::playbook::{self, Kind, Play, Playbook, Step};
    use neue_core::ai::questions::asking::{self, Ask, Held, MOST_WROTE};
    use neue_core::ai::questions::tray::{Asker, Deed};
    let full = |most: usize| {
        (0..most).fold(Tray::of(DECK), |tray, n| {
            let (of, key) = (format!("another/{n}"), format!("k{n}"));
            let (kind, data) = (tray::WROTE.to_string(), "[]".to_string());
            let ask = Ask {
                claim: format!("Thing {n} is right"),
                why: "It says so.".into(),
                pro: Vec::new(),
                con: Vec::new(),
                changes: "It stays.".into(),
                does: Some(Deed { kind, of, data, key, was: String::new(), deck: String::new() }),
                by: Asker { who: "crew".into(), run: "another".into(), task: String::new() },
                outside: Vec::new(),
                unlike: String::new(),
            };
            let Held::New(tray, _) = asking::hold(&tray, &ask, 5) else { panic!("held") };
            tray
        })
    };
    let mut room = room();
    put(&room, &tray_file(), &tray::encode(&full(MOST_WROTE)).expect("written"));
    let line = Play {
        cards: vec!["Made-up Harbour".into()],
        needs: vec!["Made-up Harbour".into()],
        steps: vec![Step { card: "Made-up Harbour".into(), action: "activate".into(), result: "draws a card".into() }],
        end_board: "Made-up Harbour".into(),
        ..Play::new("line-1", Kind::Line, "The Harbour opens")
    };
    let book = Playbook { entries: vec![line], ..Playbook::new(DECK) };
    let reviews = room.runs.crews().reviews();
    let before = reviews.snapshot("playbook_write", &[format!("playbook:{DECK}")]).expect("read");
    put(&room, &format!("ai/{}", playbook::path(DECK)), &playbook::write(&book).expect("written"));
    reviews.wrote(WORKER, ("playbook_write", "Wrote a line"), &before, None, 7).expect("put down");
    let web = |room: &Room, n: usize| {
        let reviews = room.runs.crews().reviews();
        let before = reviews.snapshot("memory", &["web:w-1".to_string()]).expect("read");
        let text: Vec<String> = (1..=n).map(|n| format!("- The field is slow, {n}.\n")).collect();
        put(room, "ai/webs/w-1.md", &text.concat());
        reviews.wrote(WORKER, ("memory", "Wrote of the field"), &before, None, 7).expect("put down");
    };
    web(&room, 1);
    let general = |room: &Room| {
        let file = read(room, &format!("ai/{}", tray::path("")));
        tray::read(&file).map_or(0, |tray| tray.open().len())
    };
    room.until("what came after the line", |room| {
        on_show(room);
        (general(room) == 1).then_some(())
    });
    assert_eq!(trays(&room).open().len(), MOST_WROTE, "the line found no room");
    put(&room, &tray_file(), &tray::encode(&full(MOST_WROTE - 1)).expect("written"));
    web(&room, 2);
    let line = room.until("the line", |room| {
        on_show(room);
        trays(room).open().iter().find(|q| q.claim.contains("The Harbour opens")).map(|q| (*q).clone())
    });
    assert!(
        line.con.iter().any(|p| p.text.contains("The Harbour opens")),
        "what the engine found is with it: {line:?}"
    );
}

/// Every line on show, once `words` is one of them.
fn shows(room: &mut Room, words: &str) -> Vec<String> {
    room.until(words, |room| {
        let all = told(room);
        all.iter().any(|line| line == words).then_some(all)
    })
}

fn told(room: &mut Room) -> Vec<String> {
    let Some(drawn) = room.host.lay_out() else { return Vec::new() };
    drawn.placed.readings().into_iter().map(|r| r.value).collect()
}

/// What went in by itself is told over the question of the rest, and its Undo takes out that and nothing else.
#[test]
fn the_question_says_how_many_are_in_and_undo_takes_those_out() {
    let mut room = room();
    writes(&room, "s", &[OWN, WORDS, QUOTE]);
    let q = asked(&mut room);
    assert_eq!(q.changes, "It is in the guide already. Yes keeps it. No takes it out again.");
    press(&mut room, "ai:tray");
    shows(&mut room, "2 were proved and stay in. The rest is in too, until you say.");
    // One of the two is changed by the person since: it stays, and is named.
    put(&room, GUIDE, &read(&room, GUIDE).replace(OWN, "At least one Harbour, a third of the time."));
    press(&mut room, "tray:out:");
    shows(
        &mut room,
        &format!(
            "1 taken out again. 1 is not as written any more, so it stays as it is: {}.",
            reading::quote(OWN, 160)
        ),
    );
    let guide = read(&room, GUIDE);
    assert!(guide.contains("a third of the time") && guide.contains(WORDS) && !guide.contains(QUOTE), "{guide}");
    assert_eq!(review(&room).iter().map(|w| w.state.as_str()).collect::<Vec<_>>(), [PENDING, UNDONE]);
    assert_eq!(trays(&room).open().len(), 1, "the question waits as before");
}

/// Where nothing of it is left to ask it is told all the same, with its Undo.
#[test]
fn what_went_in_whole_is_told_where_nothing_waits() {
    let mut room = room();
    writes(&room, "s", &[OWN, QUOTE]);
    room.until("in", |room| review(room).iter().any(proven_alone::proved).then_some(()));
    // Nothing waits, so nothing leads there but the panel's own list.
    press(&mut room, "ai:more");
    let row = room.until("its row", |room| {
        let all = room.host.lay_out()?.placed.readings();
        all.into_iter().find(|r| r.value == "Your yes or no").map(|r| r.exact)
    });
    room.click(row);
    let all = shows(&mut room, "2 were proved and are in.");
    assert!(all.iter().any(|line| line == "What a swarm wrote of Lanterns:"), "{all:?}");
    press(&mut room, "tray:out:");
    shows(&mut room, "2 taken out again.");
    assert!(!read(&room, GUIDE).contains("Harbour"));
    // Taken out by the person, it does not go in again.
    room.ticks(20);
    assert!(review(&room).iter().all(|w| w.state == UNDONE));
}

/// What was proven and found no room is asked, and the head says why.
#[test]
fn what_a_run_has_no_room_for_waits_and_the_head_says_why() {
    let mut room = room();
    let long: Vec<String> = (0..26).map(|n| format!("Line {n} of it.")).collect();
    let cards = vec![card(1, "Made-up Harbour", &long.join("\n")), card(2, "Made-up Moth", "Banish 1 card.")];
    let cards = Arc::new(CardIndex::build(cards));
    room.host.app.builder.cards = cards.clone();
    let lines: Vec<String> = long.iter().map(|line| format!("Made-up Harbour: \u{201c}{line}\u{201d}")).collect();
    writes(&room, "s", &lines.iter().map(String::as_str).collect::<Vec<_>>());
    asked(&mut room);
    press(&mut room, "ai:tray");
    let head = "20 were proved and stay in. The rest is in too, until you say. Of that, 6 were proved as well: a run keeps 20 at most by itself.";
    shows(&mut room, head);
    // Taken out, they make no room for the others: not when the app begins again, nor for what the same swarm writes later.
    press(&mut room, "tray:out:");
    shows(&mut room, "20 taken out again.");
    let mut room = room.cut();
    opens(&mut room, 3);
    room.host.app.builder.cards = cards;
    room.runs.crews().reviews().outside().mark_here("s");
    writes(&room, "s", &[QUOTE_OF_THE_MOTH]);
    room.until("both are asked", |room| (trays(room).open().len() == 2).then_some(()));
    room.ticks(20);
    assert!(!review(&room).iter().any(|w| w.state == KEPT), "{:?}", review(&room));
    assert_eq!(review(&room).iter().filter(|w| w.pending()).map(|w| w.added.len()).collect::<Vec<_>>(), [6, 1]);
}

/// A night's: what the person takes out by any Undo makes room for nothing else of that swarm, whatever it writes until morning. Another swarm's work is
/// another's.
#[test]
fn an_undo_of_the_persons_makes_no_room_for_others() {
    let mut room = room();
    let long: Vec<String> = (0..30).map(|n| format!("Line {n} of it.")).collect();
    let cards = vec![card(1, "Made-up Harbour", &long.join("\n")), card(2, "Made-up Moth", "Banish 1 card.")];
    let cards = Arc::new(CardIndex::build(cards));
    room.host.app.builder.cards = cards.clone();
    let lines: Vec<String> = long.iter().map(|line| format!("Made-up Harbour: \u{201c}{line}\u{201d}")).collect();
    let some = |of: std::ops::Range<usize>| lines[of].iter().map(String::as_str).collect::<Vec<_>>();
    let inside = |room: &Room| {
        let all = review(room);
        all.iter().filter(|w| proven_alone::proved(w)).map(|w| w.added.len()).sum::<usize>()
    };
    writes(&room, "s", &some(0..12));
    room.until("twelve", |room| {
        on_show(room);
        (inside(room) == 12).then_some(())
    });
    writes(&room, "s", &some(12..24));
    room.until("twenty", |room| {
        on_show(room);
        (inside(room) == 20 && trays(room).open().len() == 1).then_some(())
    });
    // By the Undo in the chat's review, of the first write alone.
    Engine::undo(&*room.runs, "s", 1).expect("taken back");
    room.ticks(20);
    assert_eq!((inside(&room), trays(&room).open().len()), (8, 1));
    writes(&room, "s", &some(24..27));
    room.until("asked", |room| {
        on_show(room);
        (trays(room).open().len() == 2).then_some(())
    });
    let mut room = room.cut();
    opens(&mut room, 3);
    room.host.app.builder.cards = cards;
    let outside = room.runs.crews().reviews().outside();
    for of in ["s", "r"] {
        outside.mark_here(of);
        outside.taint(of, "t1", &["web_fetch a page".to_string()]).expect("kept");
    }
    room.ticks(20);
    assert_eq!((inside(&room), trays(&room).open().len()), (8, 2));
    writes(&room, "r", &some(27..30));
    room.until("the other's", |room| {
        on_show(room);
        let all = room.runs.crews().reviews().of("r");
        all.iter().any(|w| proven_alone::proved(w) && w.added.len() == 3).then_some(())
    });
    assert_eq!(inside(&room), 8);
}

/// A list with one thing added, one changed and one taken out says of none that it is in, and a no puts each back as it stood.
#[test]
fn a_no_to_all_kinds_puts_each_back_and_says_so() {
    let mut room = room();
    let stood = "- Hold the Moth.\n- Never open slow.\n";
    put(&room, GUIDE, stood);
    writes(&room, "s", &[OWN, WORDS]);
    let rewrites = |room: &Room, from: &str, to: &str| {
        let reviews = room.runs.crews().reviews();
        let before = reviews.snapshot("memory", &[format!("guide:{DECK}")]).expect("read");
        put(room, GUIDE, &read(room, GUIDE).replace(from, to));
        reviews.wrote(WORKER, ("memory", "Wrote what the page says"), &before, None, 7).expect("put down");
    };
    rewrites(&room, "- Hold the Moth.\n", "- Hold two Moths.\n");
    rewrites(&room, "- Never open slow.\n", "");
    room.until("three", |room| {
        on_show(room);
        (trays(room).open().len() == 3).then_some(())
    });
    let changes: Vec<String> = trays(&room).open().iter().map(|q| q.changes.clone()).collect();
    assert_eq!(
        changes,
        [
            "It is in the guide already. Yes keeps it. No takes it out again.",
            "It is changed in the guide already. Yes keeps the change. No puts back what stood before.",
            "It is out of the guide already. Yes leaves it out. No puts it back.",
        ]
    );
    press(&mut room, "ai:tray");
    let all = shows(&mut room, "They are done already. Yes leaves them as they are. No undoes them.");
    for words in [
        "1 was proved and stays in. The other 3 are done too, until you say.",
        "In the guide: \u{201c}Always side the Harbour out, 33.8% or not.\u{201d}",
        "Changed in the guide: \u{201c}Hold two Moths.\u{201d}",
        "Taken out of the guide: \u{201c}Never open slow.\u{201d}",
    ] {
        assert!(all.iter().any(|line| line == words), "{words}: {all:?}");
    }
    press(&mut room, "tray:no:");
    let guide = read(&room, GUIDE);
    for (words, there) in
        [("Hold the Moth.", true), ("Never open slow.", true), (OWN, true), ("two Moths", false), (WORDS, false)]
    {
        assert_eq!(guide.contains(words), there, "{words}: {guide}");
    }
}
