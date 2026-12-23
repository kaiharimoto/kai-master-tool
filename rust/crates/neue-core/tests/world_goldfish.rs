//! `:core`'s `GoldfishInstrumentTest`, transcribed whole, over its own toy cards (`GoldfishFixtures`): the instrument's
//! question, method and finding in its lines, the library's print said, boards with notes, the same answer for the same
//! arguments, and errors that show a call that works.

use std::rc::Rc;

use neue_core::ai::evidence::evidence;
use neue_core::duel::ai::combos::Combo;
use neue_core::duel::effects::card_script::CardScript;
use neue_core::duel::effects::fx_check::FxReport;
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_library::FxEntry;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_trust::{FxPlayed, FxTrust};
use neue_core::duel::effects::goldfish::goldfish_result::{self, GoldfishDoc, decode_target};
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx;
use neue_core::model::card::{Attribute, Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::world::goldfish_instrument::GoldfishHost;
use neue_core::world::instruments::{self, Answer};
use neue_core::world::world_api::WorldHost;

const FROG: i32 = 900_000_600;
const CALLER: i32 = 900_000_601;
const STONE: i32 = 900_000_602;
const ELDER: i32 = 900_000_603;

/// "Special Summon 1 Pond monster from your Deck."
const CALL: &str = r#"{"card":900000601,"name":"Pond Caller","effects":[{"id":"e1","label":"Call","kind":"ACTIVATION","from":["HAND","SPELL_ZONE"],"does":[{"op":{"t":"special","pick":{"from":[{"area":"DECK"}],"where":{"t":"all","all":[{"t":"name-has","word":"Pond"},{"t":"kind","type":"MONSTER"}]}}}}]}]}"#;

/// Two of the pond's monsters.
const TWO: &str = r#"{"id":"t-two","name":"Two Pond monsters","deck":"pond","all":[{"t":"controls","where":{"t":"all","all":[{"t":"name-has","word":"Pond"},{"t":"kind","type":"MONSTER"}]},"n":2}]}"#;

fn monster(id: i32, name: &str, frame: &str, type_name: &str, level: i32) -> Card {
    Card {
        id: CardId(id),
        name: name.to_string(),
        type_name: type_name.to_string(),
        frame_type: frame.to_string(),
        race: Some("Aqua".to_string()),
        attribute: Attribute::Water,
        atk: Some(1000),
        def: Some(1000),
        level: Some(level),
        ..Card::default()
    }
}

struct Pond {
    cards: Vec<Card>,
    deck: DeckEntry,
    combos: Vec<Combo>,
    library: bool,
}

fn pond() -> Pond {
    let caller = Card {
        id: CardId(CALLER),
        name: "Pond Caller".to_string(),
        type_name: "Spell Card".to_string(),
        frame_type: "spell".to_string(),
        race: Some("Normal".to_string()),
        ..Card::default()
    };
    let mut cards = vec![
        monster(FROG, "Pond Frog", "normal", "Normal Monster", 3),
        caller,
        monster(STONE, "Dry Stone", "effect", "Effect Monster", 4),
        // Its text is not written, so the goldfish plays it as inert.
        monster(ELDER, "Pond Elder", "effect", "Effect Monster", 4),
    ];
    cards.extend(fx_ref::cards());
    let main = [(FROG, 3), (CALLER, 3), (STONE, 34)].into_iter().flat_map(|(c, n)| vec![CardId(c); n]).collect();
    let deck = DeckEntry {
        id: "pond".to_string(),
        name: "Pond".to_string(),
        deck: Deck { main, ..Deck::default() },
        created_at: 0,
        updated_at: 0,
        notes: String::new(),
    };
    Pond { cards, deck, combos: Vec::new(), library: true }
}

impl WorldHost for Pond {
    fn card_by_id(&self, id: i32) -> Option<&Card> {
        self.cards.iter().find(|c| c.id.0 == id)
    }

    fn card_named(&self, name: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    fn search(&self, _query: &str, _limit: i32) -> Vec<&Card> {
        Vec::new()
    }

    fn deck(&self, id: Option<&str>) -> Option<DeckEntry> {
        id.is_none_or(|id| id == "pond").then(|| self.deck.clone())
    }

    fn decks(&self) -> Vec<DeckEntry> {
        vec![self.deck.clone()]
    }

    fn pool(&self) -> &[Card] {
        &self.cards
    }

    fn combos(&self, _deck: &str) -> Vec<Combo> {
        self.combos.clone()
    }

    fn goldfish(&self) -> Option<&dyn GoldfishHost> {
        self.library.then_some(self as &dyn GoldfishHost)
    }
}

impl GoldfishHost for Pond {
    fn trust(&self) -> FxTrust {
        let s: CardScript = kotlinx::decode(CALL, &FxCodec::JSON).expect("a script");
        let mut e = FxEntry::new(CALLER);
        e.source_hash = Some("h".to_string());
        e.report = Some(FxReport { card: CALLER, findings: Vec::new() });
        e.compiled = Some(FxRead::Script(s));
        FxTrust::new(vec![(CALLER, e)], FxPlayed::decode(Some("{}")), Rc::new(|c| c))
    }

    fn doc(&self, deck: &str) -> GoldfishDoc {
        let targets = vec![decode_target(TWO).expect("a target")];
        GoldfishDoc { version: goldfish_result::VERSION, deck: deck.to_string(), targets, results: Vec::new() }
    }

    fn default_hands(&self) -> i32 {
        300
    }
}

fn args(text: &str) -> Object {
    json::parse(text).expect("json").as_object().expect("an object").clone()
}

fn run(text: &str, host: &Pond) -> Answer {
    instruments::run("goldfish", &args(text), host).expect("an answer")
}

fn refused(text: &str, host: &Pond) -> String {
    instruments::run("goldfish", &args(text), host).expect_err("no answer")
}

fn said<'a>(r: &'a Answer, key: &str) -> &'a str {
    r.answer.as_object().and_then(|o| o.get(key)).and_then(Element::content).expect("a word")
}

#[test]
fn it_answers_the_question_with_its_method_and_its_library() {
    let ask = r#"{"target":"Two Pond monsters","seed":7}"#;
    let r = run(ask, &pond());
    let question = "goldfish: Pond \u{2014} \u{201c}Two Pond monsters\u{201d}";
    assert!(r.lines[0].starts_with(question), "{}", r.lines[0]);
    assert!(r.lines[0].contains("going first?"));
    let method = &r.lines[1];
    assert!(method.contains("300 hands from seed 7") && method.contains("library "), "{method}");
    assert!(r.lines.iter().any(|l| l.trim_start_matches(' ').starts_with("Gets there in at least ")), "{:?}", r.lines);
    assert_eq!(said(&r, "hands"), "300");
    let read = evidence::library_of(&r.lines.join("\n"));
    assert_eq!(said(&r, "library"), read, "the proof can read the library off the lines");
    assert!(r.boards.iter().any(|b| b.id.as_deref() == Some("goldfish-rate")));
    assert!(r.boards.iter().all(|b| b.note.chars().any(|c| c != ' ')));
    // The same arguments, the same answer.
    assert_eq!(run(ask, &pond()).answer, r.answer);
    // Going second, by its word.
    let second = run(r#"{"target":"t-two","going":"second","hands":100}"#, &pond());
    assert!(second.lines[0].contains("going second"));
}

#[test]
fn a_target_may_be_given_whole_and_a_line_by_its_combo_name() {
    let given = r#"{"target":{"name":"One Pond monster","all":[{"t":"controls","where":{"t":"name-has","word":"Pond"},"n":1}]},"hands":100}"#;
    let r = run(given, &pond());
    assert!(r.lines[0].contains("\u{201c}One Pond monster\u{201d}"), "{}", r.lines[0]);
    let words = |all: [&str; 2]| all.map(String::from).to_vec();
    let combo = Combo {
        id: "c1".to_string(),
        name: "Frog and Call".to_string(),
        deck_id: Some("pond".to_string()),
        needs: words(["Pond Frog", "Pond Caller"]),
        steps: words(["summon Pond Frog to m1", "u Pond Caller e1"]),
        notes: String::new(),
        created: 0,
    };
    let host = Pond { combos: vec![combo], ..pond() };
    let line = run(r#"{"target":"Two Pond monsters","combo":"frog and call","hands":100}"#, &host);
    assert!(line.lines.iter().any(|l| l.contains("This line gets there in")), "{:?}", line.lines);
    assert_eq!(said(&line, "combo"), "c1");
}

#[test]
fn errors_show_a_call_that_works() {
    let why = |text: &str, all: &[&str]| {
        let e = refused(text, &pond());
        assert!(all.iter().all(|w| e.contains(w)), "{all:?}: {e}");
    };
    why("{}", &["give target", "Two Pond monsters"]);
    why(r#"{"target":"Three"}"#, &["no target \u{201c}Three\u{201d}"]);
    why(r#"{"target":"t-two","hands":50000}"#, &["hands: 2000"]);
    why(r#"{"target":{"name":"x","all":[{"t":"lp"}]}}"#, &["controls"]);
    // A target that needs a card played as inert is refused, naming it.
    let elder = r#"{"target":{"name":"Elder","all":[{"t":"controls","where":{"t":"name","card":900000603}}]}}"#;
    why(elder, &["Pond Elder", "fx_request"]);
    // Without the library, it says so.
    refused(r#"{"target":"t-two"}"#, &Pond { library: false, ..pond() });
}
