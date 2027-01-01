//! What stands between the words of Ai's conversation, in every state each has: a check and its claims, a summary, a question, a
//! change proposed and effects offered, and how the rows make room for one another.

use neue_pages_common as common;

use std::sync::Arc;

use common::ai::{DESK, ai, called, long, open, put_on, send, show, tell};
use common::window::Window;
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::{AiSession, ChatTurn, SESSION_JSON};
use neue_core::ai::unanswered::{BROKE_OFF, NONE};
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::stored::generated::{PrepDoc, TestGame};
use neue_pages::ai::queue::Attached;
use neue_pages::ai::run::{Asked, Told};
use neue_pages::ai::{AiState, Standing};
use neue_pages::builder::Form;
use neue_pages::webs::Webs;
use serde_json::{Value, json};

/// A game with nothing said of it.
const GAME: &str =
    r#"{"id":"g","at":1,"deckId":null,"opponent":"o","opponentName":"Ferns","turn":"FIRST","result":"W"}"#;

fn session(of: &Value) -> AiSession {
    kotlinx::decode(&of.to_string(), &SESSION_JSON).unwrap_or_else(|why| panic!("{why:?}: {of}"))
}

/// A conversation of `turns`, with `more` of its own.
fn put(w: &mut Window, turns: &Value, more: &Value) {
    let mut of = json!({"id": "a", "createdAt": 0, "updatedAt": 0, "connection": "one", "turns": turns});
    of.as_object_mut().expect("it").extend(more.as_object().expect("more").clone());
    show(w, session(&of));
}

fn said(words: &str) -> Value {
    json!({"role": "ASSISTANT", "at": 0, "parts": [{"type": "text", "text": words}]})
}

fn asked(words: &str) -> Value {
    json!({"role": "USER", "at": 0, "parts": [{"type": "text", "text": words}]})
}

/// A turn of what the tool called `name` answered, with `line` in it.
fn told(name: &str, line: &str) -> Value {
    json!({"role": "USER", "at": 0, "parts": [{"type": "tool_result", "id": "t", "name": name, "content": line, "summary": "It"}]})
}

/// Where `words` stand, from the top.
fn top(w: &Window, words: &str) -> f32 {
    let read = w.hands.page.readings().into_iter().find(|r| r.value == words);
    read.unwrap_or_else(|| panic!("{words}: {:?}", w.said())).exact[1]
}

fn stand(w: &mut Window, standing: Standing) {
    w.hands.app.with(|ai: &mut AiState, _| ai.stand(standing));
    w.settled();
}

#[test]
fn what_opens_makes_its_own_room_and_gives_it_back() {
    let (mut w, _) = open(DESK);
    let claims = json!([
        {"claim": "One", "verdict": "OK", "source": "card text"},
        {"claim": "Two", "verdict": "WRONG", "correction": "Not two."},
        {"claim": "Three", "verdict": "UNSURE", "correction": " ", "source": " "},
        {"claim": "Four", "verdict": "WRONG", "kind": "opinion"},
    ]);
    let more = json!({"checks": [{"turn": 1, "claims": claims}], "summary": "They play lanterns.", "carriedFrom": "b"});
    put(&mut w, &json!([asked("Hello"), said("So."), asked("And after?")]), &more);
    let was = top(&w, "And after?");
    let opens = called(&w, "ai:opens:");
    assert_eq!(opens.len(), 2);
    assert!(w.says("Carried on from an earlier conversation \u{b7} Show the summary"));
    w.click(&opens[1]);
    for words in ["Right", "One", "card text", "Wrong", "Two", "In fact: Not two.", "Could not be confirmed", "Three"] {
        assert!(w.says(words), "{words}: {:?}", w.said());
    }
    w.is_set(&[("lq", "Right"), ("l", "Wrong"), ("tm", "In fact: Not two."), ("t", "Two"), ("tq", "card text")]);
    assert!(w.says("Opinion, unchecked") && !w.says(" ") && !w.says("In fact:  "));
    assert_eq!(w.said().iter().filter(|said| *said == "Wrong").count(), 1, "an opinion is never wrong");
    let now = top(&w, "And after?");
    assert!(now > was + 150.0 && now > top(&w, "Four"), "{was} {now}");
    w.click(&opens[1]);
    assert!((top(&w, "And after?") - was).abs() < 0.01);
    w.click(&opens[0]);
    assert!(w.says("They play lanterns.") && top(&w, "And after?") > was + 20.0);
    assert!(w.says("Carried on from an earlier conversation \u{b7} Hide the summary"));
    w.click(&opens[0]);
    assert!(!w.says("They play lanterns.") && (top(&w, "And after?") - was).abs() < 0.01);
}

#[test]
fn whose_words_they_are_and_what_came_with_them_is_said() {
    let (mut w, _) = open(DESK);
    let picture = json!({"type": "image", "file": "p.png", "mime": "image/png", "width": 1, "height": 1});
    let with = |n: usize| json!({"role": "USER", "at": 0, "parts": vec![picture.clone(); n]});
    let mut claude = asked(&format!("{}Look.", neue_core::ai::operator_words::LEAD));
    claude["by"] = json!(neue_core::ai::operator_words::BY);
    put(&mut w, &json!([with(1), with(2), claude]), &json!({}));
    w.is_set(&[("l", "You"), ("t", "Look.")]);
    for words in ["You", "Claude, for you", "Look."] {
        assert!(w.says(words), "{words}: {:?}", w.said());
    }
}

#[test]
fn what_to_ask_first_is_of_what_is_open() {
    let (mut w, _) = open(DESK);
    let ideas = |w: &Window| -> Vec<String> {
        let all = [
            "Assess this deck",
            "Sort this deck into groups",
            "Build me a deck",
            "Which cards here are limited?",
            "Explain going first versus second",
            "Write siding plans for my web",
            "What is topping in the TCG right now?",
            "Build a web of the current field",
        ];
        w.said().into_iter().filter(|said| all.contains(&said.as_str())).collect()
    };
    let deck = ["Assess this deck", "Sort this deck into groups", "Build me a deck", "Which cards here are limited?"];
    let field = ["What is topping in the TCG right now?", "Build a web of the current field"];
    assert_eq!(ideas(&w), [&deck[..], &field].concat());
    w.hands.app.with(|webs: &mut Webs, app| webs.create(app, "Field"));
    w.settled();
    assert_eq!(ideas(&w)[4..], ["Write siding plans for my web", "What is topping in the TCG right now?"]);
    // The Side Deck alone is still a deck.
    let mut deck = w.hands.app.builder.deck.clone();
    (deck.main, deck.extra) = (Vec::new(), Vec::new());
    w.hands.app.builder.deck = deck.clone();
    w.settled();
    assert_eq!(ideas(&w)[0], "Assess this deck");
    (deck.extra, deck.side) = (deck.side, Vec::new());
    w.hands.app.builder.deck = deck.clone();
    w.settled();
    assert_eq!(ideas(&w)[0], "Assess this deck", "and so is the Extra Deck");
    deck.extra = Vec::new();
    w.hands.app.builder.deck = deck;
    w.settled();
    assert_eq!(ideas(&w)[..2], ["Build me a deck", "Explain going first versus second"]);
}

#[test]
fn a_question_with_less_in_it_says_less() {
    let (mut w, _) = open(DESK);
    show(&mut w, long(1));
    let question = |multiple: bool, heard: Vec<String>, cards: Vec<CardId>| {
        Some(Asked::Question {
            question: "Which?".into(),
            options: vec!["A".into(), "B".into()],
            multiple,
            cards,
            heard,
        })
    };
    stand(&mut w, Standing { asked: question(false, Vec::new(), Vec::new()), ..Standing::default() });
    assert!(w.says("Which?") && w.mentions("waiting on you"), "{:?}", w.said());
    assert!(!w.says("What I heard") && !w.has("ai:answer"), "one press answers it");
    let bare = top(&w, "Which?");
    w.click("ai:own");
    w.typed("C");
    assert!(w.has("ai:answer") && w.why_not("ai:answer").is_none());
    w.key("backspace");
    assert!(!w.has("ai:answer"));
    let heard = vec!["You play lanterns.".to_string()];
    stand(&mut w, Standing { asked: question(true, heard, vec![CardId(900_000_001)]), ..Standing::default() });
    assert!(w.says("What I heard") && w.says("You play lanterns.") && w.says("Made-up Lantern"));
    assert!(top(&w, "Which?") > bare || called(&w, "ai:card:").len() == 1);
    assert_eq!(w.why_not("ai:answer").as_deref(), Some("Choose or type an answer"));
}

#[test]
fn a_change_proposed_says_what_became_of_it() {
    let proposal = |of: Value| {
        let (mut w, _) = open(DESK);
        let mut p = json!({"id": "p", "ops": [{"op": "set", "card": "Made-up Heron", "count": 2}]});
        p.as_object_mut().expect("it").extend(of.as_object().expect("more").clone());
        put(&mut w, &json!([told("deck_propose", &format!("Proposal card: {p}"))]), &json!({}));
        w
    };
    // One with no title is called by what it does, and what is set to a number goes in.
    let w = proposal(json!({"title": " "}));
    assert_eq!(w.said().iter().filter(|said| *said == "Made-up Heron to 2").count(), 2, "{:?}", w.said());
    assert!(w.says("In") && !w.says("Out") && !w.mentions("From: ") && w.says("Apply"));
    let w = proposal(json!({"title": "Two Heron", "state": "applied", "evidence": ["hand_odds"]}));
    assert!(
        w.says("Two Heron") && w.says("Applied on the builder: save the deck to keep it.") && w.says("From: hand_odds")
    );
    assert!(called(&w, "ai:apply:").is_empty() && called(&w, "ai:decline:").is_empty());
    w.is_set(&[("t", "Two Heron"), ("tq", "From: hand_odds"), ("l", "A change, proposed")]);
    let w = proposal(json!({"title": "Two Heron", "state": "declined"}));
    assert!(w.says("Not now: the deck was left as it was.") && called(&w, "ai:apply:").is_empty());
}

#[test]
fn a_change_put_aside_is_kept_in_its_decks_book_and_stands_so_afterwards() {
    let (mut w, _) = open(DESK);
    let root = w.hands.app.folder.clone().expect("a folder");
    let book = "ai/proposals/lanterns.json";
    let turn = |id: &str| {
        let p = json!({"id": id, "deckId": "lanterns", "title": "Two Heron",
            "ops": [{"op": "set", "card": "Made-up Heron", "count": 2}]});
        json!([told("deck_propose", &format!("Proposal card: {p}"))])
    };
    let aside = "Not now: the deck was left as it was.";
    put(&mut w, &turn("p"), &json!({}));
    w.click("ai:decline:0");
    assert!(w.says(aside));
    let kept = || String::from_utf8(root.read(book).expect("the book")).expect("words");
    let read: Value = serde_json::from_str(&kept()).expect("json");
    assert_eq!((&read["deckId"], &read["proposals"][0]["state"]), (&json!("lanterns"), &json!("declined")));
    assert!(read["proposals"][0]["decidedAt"].as_i64().is_some_and(|at| at > 0));
    // Another is kept beside it, and each is as its book has it when its conversation is opened again.
    put(&mut w, &turn("q"), &json!({"id": "b"}));
    assert!(w.says("Apply") && !w.says(aside));
    w.click("ai:decline:0");
    let read: Value = serde_json::from_str(&kept()).expect("json");
    assert_eq!(read["proposals"].as_array().map(Vec::len), Some(2));
    put(&mut w, &turn("p"), &json!({}));
    w.settled();
    assert!(w.says(aside) && !w.says("Apply"), "{:?}", w.said());
    // A book that does not read is never written over, and the change is still to be decided.
    root.write(book, b"{ lost").expect("written");
    put(&mut w, &turn("r"), &json!({"id": "c"}));
    w.click("ai:decline:0");
    assert!(w.says("Apply") && !w.says(aside) && kept() == "{ lost");
}

/// The person's Apply: on the builder as one step back, kept as applied in its deck's book, and never made a second time.
#[test]
fn a_change_applied_is_on_the_builder_once_and_says_what_the_games_since_say() {
    let (mut w, _) = open(DESK);
    w.keep("lanterns", "Lanterns", &[0, 0, 1], None);
    let name = |w: &Window, at: usize| w.hands.app.builder.cards.cards()[at].name.clone();
    let turn = |id: &str, op: Value| {
        let p = json!({"id": id, "deckId": "lanterns", "title": "One more", "ops": [op]});
        json!([told("deck_propose", &format!("Proposal card: {p}"))])
    };
    let one_more = json!({"op": "add", "card": name(&w, 2), "count": 1});
    let mains = |w: &Window| w.hands.app.builder.deck.main.len();

    // Another deck's unsaved changes are never thrown away for it, and the card says why nothing was done.
    let (was, other) = (mains(&w), w.hands.app.builder.name.clone());
    w.hands.app.builder.dirty = true;
    put(&mut w, &turn("p", one_more.clone()), &json!({}));
    w.click("ai:apply:0");
    let why = format!("\u{201c}{other}\u{201d} has unsaved changes on the builder: save them first, then Apply.");
    assert!(w.says(&why) && w.has("ai:apply:0"), "{:?}", w.said());
    assert_eq!((mains(&w), w.hands.app.builder.name.clone()), (was, other));

    w.hands.app.builder.dirty = false;
    w.click("ai:apply:0");
    w.settled();
    assert_eq!((w.hands.app.builder.deck_id.as_deref(), mains(&w)), (Some("lanterns"), 4));
    assert!(w.mentions("Applied: ") && !w.has("ai:apply:0") && !w.has("ai:decline:0"), "{:?}", w.said());
    let root = w.hands.app.folder.clone().expect("a folder");
    let kept = || -> Value {
        serde_json::from_slice(&root.read("ai/proposals/lanterns.json").expect("the book")).expect("json")
    };
    let p = kept()["proposals"][0].clone();
    assert_eq!(p["state"], json!("applied"));
    w.hands.app.builder.undo();
    assert_eq!(mains(&w), 3, "one step back takes all of it");

    // The same card come back to as it was first drawn: it stands as its book has it, with the games since.
    let game = |id: &str, print: &Value, result: &str| {
        let (deck_id, deck_print) = (Some("lanterns".to_string()), print.as_str().map(String::from));
        TestGame { id: id.into(), deck_id, deck_print, result: result.into(), ..kotlinx::constant(GAME) }
    };
    let doc = PrepDoc {
        games: vec![game("1", &p["fromPrint"], "L"), game("2", &p["toPrint"], "W")],
        ..kotlinx::constant("{}")
    };
    w.prepare(doc);
    put(&mut w, &turn("p", one_more), &json!({"id": "b"}));
    w.settled();
    assert!(w.mentions("Since: ") && !w.has("ai:apply:0"), "{:?}", w.said());

    // Nothing to change is said, and stays to be decided.
    put(&mut w, &turn("q", json!({"op": "remove", "card": "Nobody's Lantern", "count": 1})), &json!({"id": "c"}));
    w.click("ai:apply:0");
    assert!(w.mentions("Nothing changed: ") && w.has("ai:apply:0"), "{:?}", w.said());
    assert_eq!(kept()["proposals"].as_array().map(Vec::len), Some(1));
}

/// Its deck's book is read as Kotlin reads it: `{}` is an empty one, and one spoilt byte spoils its letter alone. One cut off, or a
/// newer version's, is said and left as it is (B416).
#[test]
fn a_change_is_put_aside_only_in_a_book_that_reads() {
    let p = json!({"id": "p", "deckId": "lanterns", "title": "Two Heron",
        "ops": [{"op": "set", "card": "Made-up Heron", "count": 2}]});
    let aside = "Not now: the deck was left as it was.";
    let spoilt = b"{\"deckId\":\"lanterns\",\"proposals\":[{\"id\":\"older\",\"deckId\":\"lanterns\",\"title\":\"One \xff\",\"ops\":[]}]}";
    let reads: [(&[u8], usize); 3] = [(b"{}", 1), (b"", 1), (spoilt, 2)];
    let torn: [&[u8]; 2] =
        [br#"{"deckId":"lanterns","proposals":[{"id":"older"#, br#"{"proposals":{"of":"a newer shape"}}"#];
    for (had, holds) in reads.into_iter().chain(torn.map(|had| (had, 0))) {
        let (mut w, _) = open(DESK);
        let root = w.hands.app.folder.clone().expect("a folder");
        root.create_dir("ai/proposals").expect("made");
        root.write("ai/proposals/lanterns.json", had).expect("kept");
        put(&mut w, &json!([told("deck_propose", &format!("Proposal card: {p}"))]), &json!({}));
        w.click("ai:decline:0");
        let now = root.read("ai/proposals/lanterns.json").expect("the book");
        assert_eq!(w.says(aside), holds > 0, "{:?}", w.said());
        if holds > 0 {
            let now: Value = serde_json::from_slice(&now).expect("json");
            assert_eq!(now["proposals"].as_array().map(Vec::len), Some(holds));
        } else {
            assert_eq!(now, had);
            let said = "this version of Neue cannot read what it says, so nothing was written";
            assert!(w.mentions(said) && w.has("ai:decline:0"), "{:?}", w.said());
        }
    }
}

/// Made on the builder, but its book cannot be written: it stands as applied, and a second press cannot make it twice.
#[test]
fn a_change_made_that_could_not_be_kept_is_not_offered_again() {
    let (mut w, _) = open(DESK);
    w.keep("lanterns", "Lanterns", &[0, 0, 1], None);
    let card = w.hands.app.builder.cards.cards()[2].name.clone();
    let p =
        json!({"id": "p", "deckId": "lanterns", "title": "One more", "ops": [{"op": "add", "card": card, "count": 1}]});
    let turns = json!([told("deck_propose", &format!("Proposal card: {p}"))]);
    put(&mut w, &turns, &json!({}));
    // A file where the books' folder is to be.
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai").expect("made");
    root.write("ai/proposals", b"in the way").expect("written");
    w.click("ai:apply:0");
    assert_eq!(w.hands.app.builder.deck.main.len(), 4);
    assert!(w.mentions("Applied, but the proposal could not be kept") && !w.has("ai:apply:0"), "{:?}", w.said());
    show(&mut w, long(1));
    put(&mut w, &turns, &json!({}));
    w.settled();
    assert!(!w.has("ai:apply:0") && !w.has("ai:decline:0"), "{:?}", w.said());
}

/// One applied on another device since its card was drawn is not made again by a press on the old card.
#[test]
fn a_change_decided_elsewhere_is_not_made_again() {
    let (mut w, _) = open(DESK);
    w.keep("lanterns", "Lanterns", &[0, 0, 1], None);
    let card = w.hands.app.builder.cards.cards()[2].name.clone();
    let p =
        json!({"id": "p", "deckId": "lanterns", "title": "One more", "ops": [{"op": "add", "card": card, "count": 1}]});
    put(&mut w, &json!([told("deck_propose", &format!("Proposal card: {p}"))]), &json!({}));
    let mut decided = p;
    decided["state"] = json!("applied");
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/proposals").expect("made");
    let book = json!({"deckId": "lanterns", "proposals": [decided]});
    root.write("ai/proposals/lanterns.json", book.to_string().as_bytes()).expect("kept");
    let was = w.hands.app.builder.deck.clone();
    w.click("ai:apply:0");
    assert_eq!(w.hands.app.builder.deck, was);
    assert!(w.says("Applied on the builder: save the deck to keep it.") && !w.has("ai:apply:0"), "{:?}", w.said());
}

#[test]
fn effects_offered_say_what_there_is_to_write() {
    let offer = |of: Value| {
        let (mut w, _) = open(DESK);
        let mut o = json!({"id": "o"});
        o.as_object_mut().expect("it").extend(of.as_object().expect("more").clone());
        put(&mut w, &json!([told("fx_request", &format!("Request card: {o}"))]), &json!({}));
        w
    };
    let w = offer(json!({"write": [900_000_001]}));
    assert!(w.says("Cards to write") && w.says("Write it") && w.says("To write"), "{:?}", w.said());
    assert!(!w.says("To repair") && !w.mentions("Normal Monster"));
    let w = offer(json!({"what": "what Lantern finds", "nothing": [900_000_001, 900_000_002]}));
    assert!(w.says("What Lantern finds") && w.says("2 Normal Monsters have no effect to write."));
    assert!(w.says("Nothing to write: every card here is already done.") && called(&w, "ai:write:").is_empty());
    let w = offer(json!({"what": "whatever finds it", "repair": [900_000_001]}));
    assert!(w.says("whatever finds it") && w.says("To repair") && w.says("Write it"));
}

#[test]
fn no_more_than_a_dozen_cards_stand_under_an_answer() {
    let (mut w, _) = open((Form::Desk, (1920, 1600), 1.0));
    let names: Vec<String> =
        w.hands.app.builder.cards.cards().iter().take(15).map(|c| format!("[[{}]]", c.name)).collect();
    put(&mut w, &json!([said(&names.join(" ")), said("[[Paper Comet of Nowhere]]")]), &json!({}));
    assert_eq!(called(&w, "ai:chip:").len(), 12);
}

#[test]
fn the_plan_stands_above_what_is_being_written() {
    let (mut w, made) = open(DESK);
    show(&mut w, long(1));
    send(&mut w, "Go");
    let todos = ["[X] One", " [ ]  Two ", "Three"].map(str::to_string).to_vec();
    stand(&mut w, Standing { todos, working: Some("reading".into()), streaming: "So".into(), ..Standing::default() });
    assert!(w.says("Plan \u{b7} 1 of 3 done") && w.says("One") && w.says("Two") && w.says("Three"), "{:?}", w.said());
    assert!(top(&w, "Three") < top(&w, "So"));
    tell(&mut w, &made, [Told::Event(AgentEvent::Text(" be it".into()))]);
    assert!(w.says("So be it") || !ai(&w).running(), "{:?}", w.said());
}

/// LATER 36: a question the app ended before it was answered says that no answer comes, and nothing that is on its way does.
#[test]
fn a_question_the_app_ended_on_says_that_no_answer_comes() {
    let (mut w, made) = open(DESK);
    let calls = json!({"role": "ASSISTANT", "at": 0, "parts": [{"type": "tool_use", "id": "t", "name": "calculate", "input": {}}]});
    put(&mut w, &json!([asked("How do I open?")]), &json!({}));
    assert!(w.mentions(NONE) && !w.mentions(BROKE_OFF), "{:?}", w.said());
    put(&mut w, &json!([asked("How do I open?"), calls]), &json!({}));
    assert!(w.mentions(BROKE_OFF) && !w.mentions(NONE));
    put(&mut w, &json!([asked("How do I open?"), calls, told("calculate", "2")]), &json!({}));
    assert!(w.mentions(BROKE_OFF));
    put(&mut w, &json!([asked("How do I open?"), said("Like this.")]), &json!({}));
    let quiet = |w: &Window, at: &str| assert!(!w.mentions(NONE) && !w.mentions(BROKE_OFF), "{at}: {:?}", w.said());
    quiet(&w, "answered");
    // Asked again: steps, a card that asks first, a question of its own and a queued message, looked at at each.
    put(&mut w, &json!([asked("How do I open?")]), &json!({}));
    send(&mut w, "How do I open?");
    quiet(&w, "sent");
    let step = |w: &Window, more: &[Value]| {
        let mut of = made.0.borrow().begun.last().expect("begun").session.clone();
        of.turns.extend(session(&json!({"id": "a", "createdAt": 0, "updatedAt": 0, "turns": more})).turns);
        quiet(w, "before a step");
        Told::Session(Box::new(of))
    };
    let next = step(&w, std::slice::from_ref(&calls));
    tell(&mut w, &made, [next]);
    quiet(&w, "a call");
    send(&mut w, "And then?");
    quiet(&w, "queued");
    let sure = Asked::Confirm { title: "Go?".into(), detail: String::new(), action: "Go".into(), whole: String::new() };
    tell(&mut w, &made, [Told::Asks { id: 1, what: sure }]);
    quiet(&w, "asks first");
    w.click("ai:yes");
    quiet(&w, "its yes");
    let which = Asked::Question {
        question: "Which?".into(),
        options: vec!["Lantern".into(), "Heron".into()],
        multiple: false,
        cards: Vec::new(),
        heard: Vec::new(),
    };
    tell(&mut w, &made, [Told::Asks { id: 2, what: which }]);
    quiet(&w, "its own question");
    w.click("ai:option:1");
    let next = step(&w, &[calls.clone(), told("calculate", "2")]);
    tell(&mut w, &made, [next]);
    quiet(&w, "results");
    // Stopped, the person knows that nothing comes.
    w.click("ai:stop");
    quiet(&w, "stopped");
}

/// Beside those words stands the press that has the answer after all: the question asked as it stands and written once, and what broke off
/// gone on with in the person's name. On another connection there is none, for what is said would begin another conversation.
#[test]
fn a_question_the_app_ended_on_is_asked_again_by_one_press() {
    let (mut w, made) = open(DESK);
    let begun = || made.0.borrow().begun.iter().map(|b| b.session.clone()).collect::<Vec<_>>();
    put(&mut w, &json!([asked("How do I open?")]), &json!({"connection": "another"}));
    assert!(w.says(&format!("{NONE} Send it again to ask.")) && !w.has("ai:ask-again"), "{:?}", w.said());
    put(&mut w, &json!([asked("How do I open?")]), &json!({}));
    assert!(w.says(NONE) && w.says("Ask again"), "{:?}", w.said());
    w.click("ai:ask-again");
    let [first] = &begun()[..] else { panic!("asked once") };
    assert_eq!((first.turns.len(), first.turns[0].person_words()), (1, vec!["How do I open?".to_string()]));
    assert!(ai(&w).running() && !w.mentions(NONE));
    w.click("ai:stop");

    let two = json!({"role": "ASSISTANT", "at": 0, "parts": [
        {"type": "tool_use", "id": "t", "name": "calculate", "input": {}},
        {"type": "tool_use", "id": "u", "name": "calculate", "input": {}}]});
    let results = |first: Value, second: &str| {
        json!({"role": "USER", "at": 0, "parts": [
            first,
            {"type": "tool_result", "id": "u", "name": "calculate", "content": second, "isError": true}]})
    };
    let had = json!({"type": "tool_result", "id": "t", "name": "calculate", "content": "2"});
    let none = "Not run: the answer ended before it ran.";
    let never = json!({"type": "tool_result", "id": "t", "name": "calculate", "content": none, "isError": true});
    // Ended by the model or by Stop, there is no rest.
    let by_hand = "Stopped by the person before it ran.";
    for over in [results(never, none), results(had.clone(), by_hand)] {
        put(&mut w, &json!([asked("How do I open?"), two, over]), &json!({}));
        assert!(!w.mentions(BROKE_OFF) && !w.has("ai:ask-again"), "{:?}", w.said());
    }
    // Between two calls of one step, there is.
    put(&mut w, &json!([asked("How do I open?"), two, results(had, none)]), &json!({}));
    assert!(w.says(BROKE_OFF) && w.says("Go on"), "{:?}", w.said());
    w.click("ai:ask-again");
    let last = begun().pop().expect("begun");
    assert_eq!(last.turns.last().expect("a turn").person_words(), ["Go on"]);
    assert_eq!(last.turns.len(), 4);
}

/// Where Android ended the run that wrote the last of it, that is why; of what another run left, or nobody ended, nothing is said of it
/// (B1712).
#[test]
fn an_answer_android_ended_says_who_ended_it() {
    const WHO: &str = "Android stopped Neue before an answer came.";
    let (mut w, _) = open(DESK);
    let at = |at: i64| {
        let mut asked = asked("How do I open?");
        asked["at"] = json!(at);
        json!([asked])
    };
    for (run, said) in [
        (None, false),
        (Some((1_000, 2_000)), true),
        (Some((1_500, 2_000)), true),
        (Some((1_501, 2_000)), false),
        (Some((0, 1_499)), false),
    ] {
        w.hands.app.taken_out = run;
        put(&mut w, &at(1_500), &json!({}));
        assert!(w.has("ai:ask-again"), "{run:?}: {:?}", w.said());
        assert_eq!((w.mentions(WHO), w.mentions(NONE)), (said, !said), "{run:?}: {:?}", w.said());
    }
    w.hands.app.taken_out = Some((0, 2_000));
    let calls = json!({"role": "ASSISTANT", "at": 0, "parts": [{"type": "tool_use", "id": "t", "name": "calculate", "input": {}}]});
    put(&mut w, &json!([asked("How do I open?"), calls]), &json!({}));
    assert!(w.mentions(&format!("Android stopped Neue while it was out of sight. {BROKE_OFF}")), "{:?}", w.said());
    put(&mut w, &json!([asked("How do I open?"), crate::said("Like this.")]), &json!({}));
    assert!(!w.mentions("Android stopped Neue"), "one that was answered was not cut off");
}

/// The desk may still be at work on what a phone's sync brought: a phone never asks for it a second time.
#[test]
fn a_question_another_device_is_at_work_on_says_nothing() {
    let (mut w, _) = open(DESK);
    let at = |id: &str, updated: i64| {
        let turns = json!([asked("How do I open?")]);
        session(&json!({"id": id, "createdAt": 0, "updatedAt": updated, "turns": turns}))
    };
    let version = |device: &str| json!({"hash": "h", "at": 5_000, "device": device});
    let write = |w: &Window, name: &str, items: Value| {
        let state = json!({"device": "d-here", "items": items}).to_string();
        let root = w.hands.app.folder.as_ref().expect("a folder");
        root.create_dir("sync").and_then(|()| root.write(name, state.as_bytes())).expect("written");
    };
    let state = "sync/state.json";
    write(&w, state, json!({"ai/sessions/desks.json": version("d-there"), "ai/sessions/own.json": version("d-here")}));
    show(&mut w, at("desks", 4_000));
    assert!(!w.mentions(NONE), "the desk may be at work on it");
    show(&mut w, at("own", 4_000));
    assert!(w.mentions(NONE));
    show(&mut w, at("never-synced", 4_000));
    assert!(w.mentions(NONE));
    // Gone on with here since, it is this one's to say.
    show(&mut w, at("desks", 9_000));
    assert!(w.mentions(NONE));
    // Brought by a sync that has not ended, as the desk goes on with one that was ours.
    write(&w, "sync/taken.jsonl", json!({"ai/sessions/own.json": {"hash": "i", "at": 6_000, "device": "d-there"}}));
    show(&mut w, at("own", 5_500));
    assert!(!w.mentions(NONE));
}

#[test]
fn a_thought_folded_is_its_first_two_lines_that_say_anything() {
    let (mut w, _) = open(DESK);
    let thought = json!({"role": "ASSISTANT", "at": 0, "parts": [
        {"type": "reasoning", "text": "  One.\n \nTwo.\nThree."}, {"type": "text", "text": "So."}]});
    put(&mut w, &json!([thought]), &json!({}));
    assert!(w.says("One.\nTwo."), "{:?}", w.said());
    let name = called(&w, "ai:thought:")[0].clone();
    w.click(&name);
    assert!(w.says("One.\n \nTwo.\nThree."), "{:?}", w.said());
    w.hands.app.update_settings(|s| s.ai.show_reasoning = "open".into());
    w.click(&name);
    assert!(w.says("One.\nTwo."), "as it was left by hand, whatever the settings say");
    put_on(&mut w, "steps");
    assert!(w.says("\u{2212}") && !w.says("+"), "and another is as they say: {:?}", w.said());
    w.hands.app.update_settings(|s| s.ai.show_reasoning = "folded".into());
    w.settled();
    assert!(w.says("+") && !w.says("\u{2212}"));
}

#[test]
fn two_answers_in_the_same_words_are_each_as_tall_as_their_own_check() {
    let (mut w, _) = open((Form::Desk, (1920, 2200), 1.0));
    let claim = |n: usize| json!({"claim": format!("Claim {n}"), "verdict": "OK"});
    let checks = json!([
        {"turn": 0, "claims": [claim(0)]},
        {"turn": 1, "claims": (1..6).map(claim).collect::<Vec<_>>()},
    ]);
    put(&mut w, &json!([said("So."), said("So."), asked("And after?")]), &json!({"checks": checks}));
    for name in called(&w, "ai:opens:") {
        w.click(&name);
    }
    assert!(w.says("Claim 0") && top(&w, "And after?") > top(&w, "Claim 5"), "{:?}", w.said());
}

#[test]
fn a_limited_card_of_an_answer_says_so_in_its_corner() {
    use neue_core::model::card::BanStatus;
    let drawn = |status: BanStatus| {
        let (mut w, _) = open(DESK);
        w.hands.app.update_settings(|s| s.limit_marks = true);
        let mut cards = w.hands.app.builder.cards.cards().to_vec();
        cards[1].tcg_ban_status = status;
        let (id, name) = (cards[1].id.0, cards[1].name.clone());
        w.hands.app.builder.cards = std::sync::Arc::new(neue_core::search::card_index::CardIndex::build(cards));
        put(&mut w, &json!([said(&format!("```cards\n1 {name}\n```"))]), &json!({}));
        let at = w.hands.page.press_at(&format!("ai:card:{id}")).expect("the card").map(|v| v as i32);
        w.dark([at[0], at[1], at[0] + 16, at[1] + 16])
    };
    let (free, limited) = (drawn(BanStatus::Unlimited), drawn(BanStatus::Limited));
    assert!((limited - free).abs() > 5, "{free} {limited}");
}

#[test]
fn an_offer_put_off_makes_room_for_what_is_after_it() {
    let (mut w, _) = open((Form::Desk, (1920, 1600), 1.0));
    let offer = |id: &str| {
        let what = "the starters, every one of them, and what each of them finds when it is the first card played";
        told("fx_request", &format!("Request card: {}", json!({"id": id, "what": what, "write": [900_000_001]})))
    };
    put(&mut w, &json!([offer("a"), asked("And after?")]), &json!({}));
    let line = top(&w, "And after?") - top(&w, "Write it");
    let not_now = called(&w, "ai:notnow:")[0].clone();
    w.click(&not_now);
    let now = top(&w, "And after?") - top(&w, "Not now: nothing was asked.");
    assert!(now > 0.0 && (now - line).abs() < 24.0, "{line} {now}");
}

fn pictures(n: usize) -> Vec<Attached> {
    vec![Attached { id: 1, bytes: Arc::default(), mime: "image/png".into(), size: (1, 1), shown: None }; n]
}

#[test]
fn what_waits_says_its_pictures_and_when_it_goes() {
    let (mut w, _) = open(DESK);
    let queued = vec![
        ("Look".to_string(), pictures(1)),
        (" ".to_string(), pictures(1)),
        (String::new(), pictures(2)),
        ("And this".to_string(), Vec::new()),
    ];
    stand(&mut w, Standing { working: Some("reading".into()), queued, ..Standing::default() });
    for line in [
        "Queued \u{b7} sent when it finishes",
        "Look  \u{b7} a picture  \u{b7} when it finishes",
        "A picture  \u{b7} when it finishes",
        "2 pictures  \u{b7} when it finishes",
        "And this",
    ] {
        assert!(w.says(line), "{line}: {:?}", w.said());
    }
    // A picture alone is something to send, and to queue.
    stand(&mut w, Standing::default());
    assert_eq!(w.why_not("ai:send").as_deref(), Some("Write something first"));
    stand(&mut w, Standing { attached: pictures(1), ..Standing::default() });
    assert_eq!(w.why_not("ai:send"), None);
    stand(&mut w, Standing { attached: pictures(1), working: Some("reading".into()), ..Standing::default() });
    assert!(w.has("ai:queue"));
}

#[test]
fn what_it_did_with_nothing_to_say_of_it_is_called_by_its_tool() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    let seen =
        |name: &str, summary: &str| Told::Event(AgentEvent::ToolSeen { name: name.into(), summary: summary.into() });
    tell(&mut w, &made, [seen("web_search", " "), seen("web_fetch", "Read a page")]);
    assert!(w.says("web_search") && w.says("Read a page") && !w.says("web_fetch"), "{:?}", w.said());
}

#[test]
fn what_opens_says_whether_a_press_shows_or_hides() {
    let (mut w, _) = open(DESK);
    let claims = json!([{"claim": "One", "verdict": "OK"}]);
    let more = json!({"checks": [{"turn": 0, "claims": claims}], "summary": "Before.", "carriedFrom": "b"});
    put(&mut w, &json!([said("So.")]), &more);
    let caption = |w: &Window, name: &str| {
        let all = w.hands.page.presses();
        all.into_iter().find(|(press, _)| press.name == name).and_then(|(press, _)| press.caption.clone())
    };
    let opens = called(&w, "ai:opens:");
    assert_eq!(opens.len(), 2);
    for name in opens {
        assert_eq!(caption(&w, &name).as_deref(), Some("Show"));
        w.click(&name);
        assert_eq!(caption(&w, &name).as_deref(), Some("Hide"));
    }
}

#[test]
fn the_step_in_hand_and_what_is_asked_first_stand_out() {
    let (mut w, _) = open(DESK);
    show(&mut w, long(1));
    let todos = ["[x] One", "[>] Two", "[ ] Three"].map(str::to_string).to_vec();
    let asked = Some(Asked::Confirm {
        title: "Delete it?".into(),
        detail: "Tin.".into(),
        action: "Delete".into(),
        whole: String::new(),
    });
    stand(&mut w, Standing { todos, asked, ..Standing::default() });
    w.is_set(&[("t", "\u{2192}"), ("tm", "Two"), ("tq", "One"), ("t", "Three"), ("tm", "Delete it?"), ("t", "Tin.")]);
}

/// All of what a card had to cut is one press away, and one press back; and where nothing was cut there is nothing to press.
#[test]
fn what_a_card_cut_is_shown_whole_when_asked_for() {
    let (mut w, _) = open(DESK);
    show(&mut w, long(1));
    let ask = |whole: &str| {
        let (title, detail) = ("Change it?".into(), "40 changes: the first.".into());
        Some(Asked::Confirm { title, detail, action: "edit_deck".into(), whole: whole.into() })
    };
    stand(&mut w, Standing { asked: ask("40 changes: the first, and the last."), ..Standing::default() });
    assert!(w.says("40 changes: the first.") && w.says("Show all"), "{:?}", w.said());
    w.click("ai:ask-whole");
    assert!(w.says("40 changes: the first, and the last.") && w.says("Show less") && !w.says("40 changes: the first."));
    assert!(w.has("ai:yes") && w.has("ai:no"));
    w.click("ai:ask-whole");
    assert!(w.says("40 changes: the first."));
    stand(&mut w, Standing { asked: ask(""), ..Standing::default() });
    assert!(w.says("40 changes: the first.") && !w.has("ai:ask-whole"));
}

#[test]
fn a_narrower_panel_measures_its_rows_again() {
    let (mut w, _) = open(DESK);
    w.go(neue_pages::shell::PageId::Settings);
    w.hands.app.update_settings(|s| s.ai.panel_width = 700.0);
    let words = "A lantern is found by nearly every card of the deck, and so it is the one to hold back when they answer first.";
    put(&mut w, &json!([asked(words), asked("And after?")]), &json!({}));
    let (tall, after) = (top(&w, words), top(&w, "And after?"));
    w.hands.app.update_settings(|s| s.ai.panel_width = 360.0);
    w.settled();
    assert!(top(&w, "And after?") - top(&w, words) > after - tall + 15.0);
    w.hands.app.update_settings(|s| s.ai.panel_width = 700.0);
    w.settled();
    assert!((top(&w, "And after?") - after).abs() < 0.01, "and back");
}

#[test]
fn a_card_is_found_by_its_name_or_its_number() {
    let (mut w, _) = open(DESK);
    put(&mut w, &json!([said("```cards\n1 Made-up Lantern\n1 900000002\n1 900000099\n```")]), &json!({}));
    let cards = called(&w, "ai:card:");
    assert_eq!(cards, ["ai:card:900000001", "ai:card:900000002"]);
    assert!(w.says("900000099"), "one nobody has is its words: {:?}", w.said());
}

/// Under a plan's command-line app no check is made, and its answers looked like those one had passed: each that would have had one
/// says so, where the check's line would be, and nothing of it is kept (B1397).
#[test]
fn an_answer_through_a_plans_app_says_that_nothing_checked_it() {
    let words = "Bring in [[Made-up Heron]] going second: it answers their first monster, and it can be used from the hand if you hold no cards of your own.";
    let says = "Not fact-checked: a check is made on an API connection, and this answer came through a plan's app.";
    for (provider, checks, owes) in
        [("claude-code", true, 1), ("codex", true, 1), ("claude-code", false, 0), ("compatible", true, 0)]
    {
        let (mut w, _) = common::ai::open(common::ai::DESK);
        w.hands.app.update_settings(|s| {
            s.ai.connections[0].provider = provider.into();
            s.ai.fact_check = checks;
        });
        let turns = [("What do I side?", words), ("Thanks.", "Any time.")];
        let mut session = common::ai::long(0);
        for (asked, said) in turns {
            session.turns.push(ChatTurn::user(asked, None, 0, Vec::new()));
            session.turns.push(ChatTurn::assistant(said, 0));
        }
        common::ai::show(&mut w, session);
        let said = w.said().iter().filter(|line| line.contains(says)).count();
        assert_eq!(said, owes, "{provider}, {checks}: {:?}", w.said());
        assert!(common::ai::ai(&w).session().expect("it").checks.is_empty());
    }
}
