//! The rules made of Ai's mistakes at the app's own doors (`lint.rs`, IMPROVEMENTS 132): a plan the person marked wrong is refused as
//! a siding plan, a playbook's matchup, a siding table of the guide and a line of its notes, and nowhere else.

use neue_pages_common as common;

use std::sync::Arc;
use std::time::Duration;

use common::window::Window;
use neue_core::ai::chat::{AiSession, ChatTurn, ToolResult, ToolUse};
use neue_core::ai::lint::claim::{self, Claim, Move};
use neue_core::ai::lint::rule::{self, Mistake, Rules, Says};
use neue_core::ai::lint::standing::{self, Held, Made};
use neue_core::json::{Element, parse};
use neue_core::model::card::CardId;
use neue_pages::ai::AiState;
use neue_pages::builder::Form;
use neue_pages::lint;
use neue_pages::tools::{Caller, Host};
use serde_json::{Value, json};

const FOE: &str = "The made-up foe";

/// The app on a deck of its own that is kept, whose rules are `rules`; the first card of its Main Deck and two of its Side Deck.
struct Room {
    w: Window,
    deck: String,
    out: String,
    into: String,
    other: String,
}

impl Room {
    fn new() -> Self {
        let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
        neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
        let builder = &w.hands.app.builder;
        let name = |id: &CardId| builder.cards.by_id(*id).expect("a card").name.clone();
        let mut side: Vec<String> = builder.deck.side.iter().map(name).collect();
        side.dedup();
        let (out, into) = (name(&builder.deck.main[0]), side[0].clone());
        let other = builder.deck.main.iter().map(name).find(|n| *n != out).expect("another card");
        let deck = builder.deck_id.clone().expect("a deck");
        Self { w, deck, out, into, other }
    }

    /// A rule of the person's made of `wrong`, in this deck's file or in every deck's.
    fn rule(&mut self, says: Says, wrong: Claim, of: &str) -> String {
        let mut rules = self.rules(of);
        let wrong = Mistake { claim: wrong, place: "siding".into(), why: "It is what stops them.".into(), when: 100 };
        let cards = self.w.hands.app.builder.cards.clone();
        let made = standing::make(&mut rules, says, rule::PERSON, wrong, &Held::default(), &cards).expect("a rule");
        let Made::New(id) = made else { panic!("{made:?}") };
        self.put(&rule::path(of), &rule::write(&rules).expect("written"));
        id
    }

    fn never_out(&mut self) -> String {
        let out = vec![self.out.clone()];
        let says = Says { form: rule::MOVE.into(), against: FOE.into(), out: out.clone(), ..Says::default() };
        let plan = Move { out, into: vec![self.into.clone()], ..Move::default() };
        let deck = self.deck.clone();
        self.rule(says, claim::of_plan(("", FOE), plan, ""), &deck)
    }

    fn put(&self, path: &str, text: &str) {
        let root = self.w.hands.app.folder.clone().expect("a folder");
        let path = format!("ai/{path}");
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        root.write(&path, text.as_bytes()).expect("written");
    }

    fn read(&self, path: &str) -> Option<String> {
        let root = self.w.hands.app.folder.clone().expect("a folder");
        String::from_utf8(root.read(&format!("ai/{path}")).ok()?).ok()
    }

    fn rules(&self, of: &str) -> Rules {
        rule::read(self.read(&rule::path(of)).as_deref()).expect("they read")
    }

    fn asked(&mut self, name: &str, input: &Value) -> ToolResult {
        let Element::Object(input) = parse(&input.to_string()).expect("JSON") else { panic!("not an object") };
        let call = ToolUse { id: "t1".into(), name: name.into(), input, extra: None, extra_from: String::new() };
        let calls = self.w.hands.app.with(|host: &mut Host, _| host.calls());
        let waiting = calls.ask(call, Caller::default);
        for _ in 0..60_000 {
            self.w.settled();
            if let Some(result) = waiting.now() {
                return result;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("{name} never came back")
    }

    fn plan(&self, against: &str, out: &str) -> Value {
        json!({ "deck_id": self.deck, "against": against, "turn": "second", "out": [out], "in": [self.into] })
    }

    fn matchup(&self, title: &str, against: &str) -> Value {
        let body = format!("They open slow.\nGoing second, out: 1 {}\nGoing second, in: 1 {}", self.out, self.into);
        json!({ "kind": "matchup", "title": title, "against": against, "body": body, "sources": ["https://example.org/a-list"] })
    }

    fn chapter(&self, against: &str) -> Value {
        let side = json!({ "matchup": against, "sideOut": [self.out], "sideIn": [self.into], "plan": "Slow them." });
        let sections = json!([{ "title": "The foe", "blocks": [{ "type": "ledger", "side": side }] }]);
        json!({ "action": "write_chapter", "chapter": { "title": format!("Against {against}"), "sections": sections } })
    }
}

/// The wrong plan of the red team's first finding, once it was marked: at every door it is refused with the rule and why it was made,
/// the same plan for another matchup goes in, and what was refused is kept with the rule to be put back one day.
#[test]
fn a_plan_marked_wrong_is_refused_at_every_door_and_nowhere_else() {
    let mut r = Room::new();
    let id = r.never_out();
    let add = |entry: Value| json!({ "op": "add", "entry": entry });
    let wrong = [
        ("set_siding_plan", r.plan(FOE, &r.out)),
        ("playbook_write", add(r.matchup("Against the foe", FOE))),
        ("reader_guide", r.chapter(FOE)),
    ];
    for (n, (tool, input)) in wrong.iter().enumerate() {
        let said = r.asked(tool, input);
        assert!(said.is_error, "{tool}: {}", said.content);
        let rule =
            format!("a rule of this deck refuses it: Never side out {} against {FOE}. (It is what stops them.)", r.out);
        assert!(said.content.contains(&rule), "{tool}: {}", said.content);
        let rules = r.rules(&r.deck);
        let kept = rules.rule(&id).expect("the rule");
        assert_eq!(usize::try_from(kept.times()).expect("a count"), n + 1, "{tool}");
        let came = |r: &rule::Refused| serde_json::from_str::<Value>(&r.held).expect("the call as it came");
        let of_it = kept.refused.0.iter().map(|(_, r)| (came(r), r.alone)).find(|(held, _)| held["tool"] == *tool);
        let (held, alone) = of_it.expect("kept");
        assert!(alone, "nothing else refused it");
        assert!(held["input"].to_string().contains(&r.out), "{held}");
    }
    assert!(r.read(&format!("playbooks/{}.json", r.deck)).is_none(), "nothing of it was written");
    let (other, out) = (r.other.clone(), r.out.clone());
    for (tool, input) in [
        ("set_siding_plan", r.plan(FOE, &other)),
        ("set_siding_plan", r.plan("Another foe", &out)),
        ("playbook_write", add(r.matchup("Against another", "Another foe"))),
        ("reader_guide", r.chapter("Another foe")),
    ] {
        let said = r.asked(tool, &input);
        assert!(!said.is_error, "{tool}: {}", said.content);
    }
    assert_eq!(r.rules(&r.deck).rule(&id).expect("the rule").times(), 3);
}

/// Of several entries in one call the one a rule refuses is left out, and the others are written.
#[test]
fn a_rule_refuses_an_entry_and_never_the_call_around_it() {
    let mut r = Room::new();
    let id = r.never_out();
    let entry = |title: &str| json!({ "kind": "principle", "title": title, "body": "Hold it for their starter, and never for their second monster.", "sources": ["a replay"] });
    let entries = json!([entry("Hold the lantern"), r.matchup("Against the foe", FOE), entry("Count the lanterns")]);
    let said = r.asked("playbook_write", &json!({ "op": "add", "entries": entries }));
    assert!(!said.is_error, "{}", said.content);
    assert!(
        said.content.contains("Not written \u{2014} \u{201c}Against the foe\u{201d}: a rule of this deck"),
        "{}",
        said.content
    );
    let book = r.read(&format!("playbooks/{}.json", r.deck)).expect("a playbook");
    assert!(
        book.contains("Hold the lantern") && book.contains("Count the lanterns") && !book.contains("Against the foe")
    );
    let rules = r.rules(&r.deck);
    let held = &rules.rule(&id).expect("the rule").refused.0[0].1.held;
    assert!(held.contains("Against the foe") && !held.contains("Hold the lantern"), "that one alone: {held}");
}

/// Words that are never to be written are refused in the guide's notes, in a chapter's title and in a block of it, of every deck where
/// the rule is of every deck. What the guide says already does not stand in the way of what is written beside it.
#[test]
fn words_never_to_be_written_are_refused_wherever_ai_writes() {
    let mut r = Room::new();
    let says = Says { form: rule::WORDS.into(), words: "lantern loop".into(), ..Says::default() };
    let old = json!({ "action": "write_chapter", "chapter": { "title": "Old", "sections": [{ "title": "One", "blocks": [
        { "type": "text", "text": "The lantern loop wins." }, { "type": "text", "text": "Play it slowly." }] }] } });
    assert!(!r.asked("reader_guide", &old).is_error);
    let wrong = claim::of_words(vec!["Learn the lantern loop.".into()], Vec::new());
    let id = r.rule(says, wrong, rule::EVERY);
    let text = |title: &str, words: &str| {
        let sections = json!([{ "title": "One", "blocks": [{ "type": "text", "text": words }] }]);
        json!({ "action": "write_chapter", "chapter": { "title": title, "sections": sections } })
    };
    for (tool, input) in [
        ("memory", json!({ "action": "add", "scope": "guide", "text": "Game plan: the Lantern Loop first." })),
        ("reader_guide", text("The lantern loop", "Play it slowly.")),
        ("reader_guide", text("The plan", "Begin with the lantern-loop.")),
    ] {
        let said = r.asked(tool, &input);
        assert!(
            said.is_error && said.content.contains("Never write \u{201c}lantern loop\u{201d}"),
            "{tool}: {}",
            said.content
        );
    }
    assert_eq!(r.rules(rule::EVERY).rule(&id).expect("the rule").times(), 3);
    assert!(r.read(&rule::path(&r.deck)).is_none(), "the deck has none of its own");
    // The block that has the words stays, and the one beside it is mended.
    let mend = |id: &str, words: &str| json!({ "action": "replace_block", "id": "old", "block": id, "with": { "type": "text", "text": words } });
    let said = r.asked("reader_guide", &mend("old/one/2", "Play it slowly, and count."));
    assert!(!said.is_error, "{}", said.content);
    let said = r.asked("reader_guide", &mend("old/one/2", "Play the lantern loop slowly."));
    assert!(said.is_error && said.content.contains("Never write"), "{}", said.content);
}

/// A file of rules that does not read lets nothing of Ai's be written past it, is not written over, and leaves reading alone.
#[test]
fn rules_that_do_not_read_are_never_taken_for_none() {
    let mut r = Room::new();
    r.put(&rule::path(&r.deck), "{\"rules\": torn");
    let said = r.asked("set_siding_plan", &r.plan(FOE, &r.out));
    assert!(said.is_error && said.content.contains("rules could not be read"), "{}", said.content);
    let said = r.asked("playbook_write", &json!({ "op": "add", "entry": r.matchup("Against the foe", FOE) }));
    assert!(said.is_error && said.content.contains("rules could not be read"), "{}", said.content);
    let said = r.asked("reader_guide", &r.chapter(FOE));
    assert!(said.is_error && said.content.contains("rules could not be read"), "{}", said.content);
    assert!(!r.asked("reader_guide", &json!({ "action": "outline" })).is_error);
    assert!(!r.asked("get_siding", &json!({ "deck_id": r.deck })).is_error);
    assert_eq!(r.read(&rule::path(&r.deck)).as_deref(), Some("{\"rules\": torn"));
}

/// The person tells Ai to do what their rule refuses: it is their newer word, so the rule stops and the plan is saved.
#[test]
fn what_the_person_says_now_goes_before_the_rule() {
    let mut r = Room::new();
    let id = r.never_out();
    let said = |r: &mut Room, words: String| {
        let turn = ChatTurn::user(&words, None, 200, Vec::new());
        let talk = AiSession { turns: vec![turn], ..AiSession::new("made") };
        r.w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(talk)));
    };
    let says = format!("Do you side out {}?", r.out);
    said(&mut r, says);
    assert!(r.asked("set_siding_plan", &r.plan(FOE, &r.out)).is_error, "a question tells nobody to");
    let says = format!("Against them, side out {}.", r.out);
    said(&mut r, says);
    // Said of no matchup by name, it is held to no rule of a matchup.
    assert!(r.asked("set_siding_plan", &r.plan(FOE, &r.out)).is_error);
    let any = Says { form: rule::MOVE.into(), out: vec![r.out.clone()], ..Says::default() };
    let wrong = claim::of_plan(("", ""), Move { out: vec![r.out.clone()], ..Move::default() }, "");
    let deck = r.deck.clone();
    let wide = r.rule(any, wrong, &deck);
    let plan = r.plan("Another foe", &r.out);
    let answer = r.asked("set_siding_plan", &plan);
    assert!(!answer.is_error, "{}", answer.content);
    let rules = r.rules(&r.deck);
    assert!(rules.rule(&wide).expect("it").stopped.as_ref().is_some_and(|s| s.why.contains("Against them, side out")));
    assert!(rules.rule(&id).expect("it").stopped.is_none());
}

/// Whoever writes is told the rules before it begins, and only where there are some.
#[test]
fn the_rules_are_told_before_anything_is_written() {
    let mut r = Room::new();
    assert_eq!(lint::told(&r.w.hands.app, &r.deck), "");
    r.never_out();
    let told = lint::told(&r.w.hands.app, &r.deck);
    assert!(told.starts_with("Rules of this deck.") && told.contains(&format!("- Never side out {}", r.out)), "{told}");
    r.w.hands.app.builder.cards = Arc::default();
    assert_eq!(lint::told(&r.w.hands.app, &r.deck), "", "nothing is known of a rule while no cards are read");
}
