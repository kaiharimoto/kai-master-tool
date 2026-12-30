//! What an agent wrote after reading the web, from its write to the person's word (IMPROVEMENTS 126, kai's second answer): what the app would have
//! written itself goes in, the rest is one question, a yes keeps it and a no takes it out.

use std::sync::Arc;

use neue_ai::crews::reviews::Writer;
use neue_core::ai::crew::crew_review::{CrewWrite, KEPT, PENDING, UNDONE};
use neue_core::ai::crew::proven_alone;
use neue_core::ai::questions::tray::{self, Question, State, Tray};
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::crews::Engine;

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

/// A desk with the deck open, whose crew `s` is known from its first word and read a page.
fn room() -> Room {
    let (mut room, _) = Room::new(|_| Says::Words("done"));
    let cards = vec![card(1, "Made-up Harbour", "Draw 1 card."), card(2, "Made-up Moth", "Banish 1 card.")];
    let app = &mut room.host.app;
    app.builder.cards = Arc::new(CardIndex::build(cards));
    app.builder.deck_id = Some(DECK.into());
    app.builder.name = "Lanterns".into();
    app.builder.deck.main = (0..40).map(|n| CardId(if n < 3 { 1 } else { 2 })).collect();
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
    let ledger = read(&room, &format!("ai/evidence/{DECK}.json"));
    assert_eq!(ledger.matches("\"deck\":\"old\"").count(), 1, "{ledger}");
    // Looked at again and again, nothing more is asked or put in.
    room.ticks(20);
    assert_eq!((review(&room), trays(&room).all().count()), (all, 1));
    // A yes keeps the rest.
    press(&mut room, "ai:tray");
    press(&mut room, "tray:yes:");
    assert_eq!(review(&room)[0].state, KEPT);
    assert!(read(&room, GUIDE).contains(WORDS));
    // What the app put in is the person's to take back.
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
    room.runs.crews().reviews().keep("s", 1, "").expect("kept");
    room.until("not asked", |room| trays(room).open().is_empty().then_some(()));
    assert!(trays(&room).all().all(|q| q.state() == State::Dropped));
}
