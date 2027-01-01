//! Ai asks before it changes a siding plan that stands (IMPROVEMENTS 132): the old plan stays until the person's yes, a yes makes that one
//! change once, and what it took the place of comes back with it. Every card, deck and word is made up.

use neue_pages_common as common;

use std::time::Duration;

use common::window::Window;
use neue_core::ai::chat::{AiSession, ToolResult, ToolUse};
use neue_core::ai::lint::claim::{self, Move};
use neue_core::ai::lint::rule::{self, Mistake, Rule, Rules, Says};
use neue_core::ai::questions::siding::{self, Planned};
use neue_core::ai::questions::tray::{self, Deed, Question, State, Tray};
use neue_core::json::{Element, parse};
use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::{DeckSiding, Matchup, SidePlan, Turn};
use neue_pages::ai::AiState;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::tools::{Caller, Host, Study};
use neue_pages::webs::Webs;
use serde_json::{Value, json};

const FOE: &str = "The made-up foe";

struct Room {
    w: Window,
    deck: String,
    /// Four cards of its Main Deck, and one of its Side Deck.
    out: Vec<String>,
    into: String,
}

impl Room {
    fn on(form: Form, size: (i32, i32), density: f32) -> Self {
        let mut w = Window::bare(form, size, density);
        w.hands.app.update_settings(|s| s.ai.enabled = true);
        neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
        let builder = &w.hands.app.builder;
        let name = |id: &CardId| builder.cards.by_id(*id).expect("a card").name.clone();
        let mut out: Vec<String> = Vec::new();
        for card in builder.deck.main.iter().map(name) {
            if !out.contains(&card) {
                out.push(card);
            }
        }
        out.truncate(4);
        let (into, deck) = (name(&builder.deck.side[0]), builder.deck_id.clone().expect("a deck"));
        let talk = AiSession::new("talk-1");
        w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(talk)));
        w.settled();
        Self { w, deck, out, into }
    }

    fn new() -> Self {
        Self::on(Form::Desk, (1920, 1080), 1.0)
    }

    fn asked_by(&mut self, caller: impl FnOnce() -> Caller + Send + 'static, input: &Value) -> ToolResult {
        let Element::Object(input) = parse(&input.to_string()).expect("JSON") else { panic!("not an object") };
        let name = "set_siding_plan".to_string();
        let call = ToolUse { id: "t1".into(), name, input, extra: None, extra_from: String::new() };
        let calls = self.w.hands.app.with(|host: &mut Host, _| host.calls());
        let waiting = calls.ask(call, caller);
        for _ in 0..60_000 {
            self.w.settled();
            if let Some(result) = waiting.now() {
                return result;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("it never came back")
    }

    /// The plan with the `n`th card out, as Ai writes it.
    fn input(&self, n: usize, why: &str) -> Value {
        json!({ "deck_id": self.deck, "against": FOE, "turn": "second", "out": [self.out[n]], "in": [self.into], "why": why })
    }

    fn plan(&mut self, n: usize, why: &str) -> ToolResult {
        let input = self.input(n, why);
        self.asked_by(Caller::default, &input)
    }

    /// The first card of what goes out going second as the deck is kept, and why.
    fn stands(&mut self) -> (Vec<String>, String) {
        let deck = self.deck.clone();
        let plan = self.w.hands.app.with(|webs: &mut Webs, app| {
            let stored = webs.as_kept(app, &deck).expect("it is kept");
            let siding = neue_pages::webs::siding_of(app, &stored);
            siding.against(None, Some(FOE)).map(|m| m.plan(Turn::Second).clone()).unwrap_or_default()
        });
        let cards = &self.w.hands.app.builder.cards;
        let out = plan.out.iter().map(|id| cards.by_id(*id).expect("a card").name.clone()).collect();
        (out, plan.note)
    }

    fn is(&mut self, n: usize, why: &str) {
        let card = self.out[n].clone();
        assert_eq!(self.stands(), (vec![card], why.to_string()));
    }

    fn read(&self, path: &str) -> Option<String> {
        let root = self.w.hands.app.folder.clone().expect("a folder");
        String::from_utf8(root.read(&format!("ai/{path}")).ok()?).ok()
    }

    fn put(&self, path: &str, text: &str) {
        let root = self.w.hands.app.folder.clone().expect("a folder");
        let path = format!("ai/{path}");
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        root.write(&path, text.as_bytes()).expect("written");
    }

    fn tray(&self) -> Tray {
        self.read(&tray::path(&self.deck)).and_then(|t| tray::read(&t)).unwrap_or_else(|| Tray::of(&self.deck))
    }

    fn open(&self) -> Vec<Question> {
        self.tray().open().into_iter().cloned().collect()
    }

    fn state(&self, id: &str) -> State {
        let tray = self.tray();
        tray.state(tray.get(id).expect("it is there"))
    }

    fn rules(&self) -> Rules {
        rule::read(self.read(&rule::path(&self.deck)).as_deref()).expect("they read")
    }

    /// Siding open on this deck against the foe, going second.
    fn sides(&mut self) {
        let deck = self.deck.clone();
        self.w.hands.app.with(|webs: &mut Webs, app| webs.side(app, &deck, None));
        self.w.settled();
        // Going first is where the page opens.
        self.w.hands.app.with(|webs: &mut Webs, _| webs.editor.turn = Turn::Second);
        self.w.settled();
    }

    /// A question of the other turn, as which is asked the trays are read again.
    fn first(&mut self) {
        for n in [0, 1] {
            let mut first = self.input(n, "First.");
            first["turn"] = json!("first");
            assert!(!self.asked_by(Caller::default, &first).is_error);
        }
    }

    fn press(&mut self, what: &str) {
        let name = self.w.hands.page.presses().iter().map(|(p, _)| p.name.clone()).find(|n| n.starts_with(what));
        self.w.click(&name.unwrap_or_else(|| panic!("no {what}: {:?}", self.w.said())));
    }

    /// The person's own hand on the Siding page: the plan with the `was`th card out has the `n`th in its place.
    fn by_hand(&mut self, was: usize, n: usize) {
        self.sides();
        let cards = &self.w.hands.app.builder.cards;
        let id = cards.by_name(&self.out[was]).expect("a card").id.0;
        let main = &self.w.hands.app.builder.deck.main;
        let next = cards.by_name(&self.out[n]).expect("a card").id;
        let at = main.iter().position(|c| *c == next).expect("in the deck");
        self.press(&format!("siding:out:1:{id}:0"));
        self.press(&format!("siding:card:main:{at}"));
        self.w.settled();
    }
}

/// Another plan for a matchup and turn that have one leaves it, and is one question with both. The yes makes that change and no other;
/// taken back, the plan before is there whole and is known for Ai's again.
#[test]
fn a_plan_that_stands_is_changed_by_the_persons_yes_alone() {
    let mut r = Room::new();
    let said = r.plan(0, "It is slow.");
    assert!(!said.is_error && r.open().is_empty(), "where none stands it is written: {}", said.content);
    r.is(0, "It is slow.");
    let said = r.plan(0, " it is  SLOW ");
    assert!(!said.is_error && said.content.contains("stands already") && r.open().is_empty(), "{}", said.content);
    let said = r.plan(1, "They have an answer.");
    assert!(!said.is_error && said.content.contains("Nothing is changed yet"), "{}", said.content);
    r.is(0, "It is slow.");
    let [q] = r.open().try_into().expect("one question");
    assert_eq!((q.by.who.as_str(), q.by.run.as_str()), ("ai", "talk-1"));
    // The page says so over the plan, and shows both.
    r.sides();
    assert!(r.w.mentions("asks to change this"), "{:?}", r.w.said());
    r.press("siding:asked:1");
    let (old, new, into) = (r.out[0].clone(), r.out[1].clone(), r.into.clone());
    for words in [
        format!("out 1 {old}; in 1 {into}, because \u{201c}It is slow.\u{201d}"),
        format!("out 1 {new}; in 1 {into}, because \u{201c}They have an answer.\u{201d}"),
    ] {
        assert!(r.w.mentions(&words), "{words}: {:?}", r.w.said());
    }
    r.press("tray:yes:");
    r.is(1, "They have an answer.");
    assert_eq!(r.state(&q.id), State::Yes);
    assert!(r.w.does("tray:never:").is_empty(), "it is what they wanted");
    r.press("tray:close");
    assert!(r.w.has("siding:again:1"), "the new one is Ai's: {:?}", r.w.said());
    // What is asked over the new one goes with it.
    r.plan(2, "Better still.");
    assert_eq!(r.open().len(), 1);
    r.first();
    r.w.click("siding:asked:0");
    r.press("tray:answered");
    r.press("tray:back:");
    assert!(!r.open().iter().any(|q| q.why == "Better still."), "{:?}", r.open());
    r.is(0, "It is slow.");
    r.press("tray:close");
    r.sides();
    assert!(r.w.has("siding:again:1"), "it was Ai's, and is again: {:?}", r.w.said());
}

/// A why with no card chosen yet is a plan of the person's that has begun, for either turn: Ai's plan is asked of them, and theirs stays.
#[test]
fn a_why_alone_is_not_written_over() {
    for turn in Turn::ENTRIES {
        let mut r = Room::new();
        let deck = r.deck.clone();
        let theirs = SidePlan { note: "Keep the slow ones, I think.".into(), ..SidePlan::default() };
        let matchup =
            Matchup { id: "m1".into(), name: FOE.into(), ..Matchup::default() }.with_plan(turn, theirs.clone());
        let kept = DeckSiding::default().with_matchup(matchup);
        r.w.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &deck, &kept)).expect("it is kept");
        let stands = |r: &mut Room| {
            r.w.hands.app.with(|webs: &mut Webs, app| {
                let stored = webs.as_kept(app, &deck).expect("it is kept");
                neue_pages::webs::siding_of(app, &stored).against(None, Some(FOE)).map(|m| m.plan(turn).clone())
            })
        };
        assert_eq!(stands(&mut r), Some(theirs.clone()), "{turn:?}: it is there to begin with");
        for (n, why) in [(0, "It is slow."), (1, "")] {
            let mut input = r.input(n, why);
            input["turn"] = json!(if turn == Turn::First { "first" } else { "second" });
            let said = r.asked_by(Caller::default, &input);
            assert!(!said.is_error && said.content.contains("Nothing is changed yet"), "{turn:?}: {}", said.content);
            assert_eq!(stands(&mut r), Some(theirs.clone()), "{turn:?}: theirs is written over");
        }
        assert!(!r.open().is_empty(), "{turn:?}: nobody is asked");
    }
}

/// A yes is spent once it is done. The person sides something else by hand, Ai wants the same again: theirs stands, and it is a new question,
/// over their plan and over the first again.
#[test]
fn a_yes_that_was_done_is_no_yes_to_the_next() {
    let mut r = Room::new();
    r.plan(0, "One.");
    for round in 0..2 {
        r.plan(1, "Two.");
        assert_eq!(r.open().len(), 1, "{round}");
        r.sides();
        r.press("siding:asked:1");
        r.press("tray:yes:");
        r.press("tray:close");
        r.is(1, "Two.");
        r.by_hand(1, 2);
        r.is(2, "Two.");
        let said = r.plan(1, "Two.");
        assert!(said.content.contains("Nothing is changed yet"), "{round}: {}", said.content);
        r.is(2, "Two.");
        assert_eq!(r.open().len(), 1, "{round}: one new question");
        // Back at the first by hand, what was asked over the plan that is gone is dropped.
        r.by_hand(2, 0);
        assert!(r.open().is_empty(), "{round}");
    }
}

/// A no is to the moves: with another reason, over another plan, and where it came from another device. Ai is told so, and nothing is held.
#[test]
fn a_no_holds_whatever_plan_stands() {
    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    r.sides();
    r.press("siding:asked:1");
    r.w.click("tray:why");
    r.w.typed("Never that one");
    r.press("tray:no:");
    assert!(!r.w.does("tray:never:").is_empty(), "{:?}", r.w.said());
    r.press("tray:close");
    r.holds("here");
    // Another device: it never saw the question, and has one of its own. The no comes to it as a sync joins the two files.
    let theirs = r.tray();
    r.by_hand(2, 0);
    r.put(&tray::path(&r.deck), "");
    r.plan(3, "Three.");
    let own = r.tray();
    assert!(own.all().all(|q| theirs.get(&q.id).is_none()), "{own:?}");
    let joined = tray::join(&own, &theirs);
    r.put(&tray::path(&r.deck), &tray::encode(&joined).expect("written"));
    r.holds("by a sync");
}

impl Room {
    /// The person's no to the plan with the second card out, over the plan with the first out and over another by hand.
    fn holds(&mut self, at: &str) {
        let waits = self.open().len();
        for (why, over) in [("Another reason.", 0), ("Two.", 2)] {
            if over == 2 {
                self.by_hand(0, 2);
            }
            let said = self.plan(1, why);
            assert!(said.is_error && said.content.contains("Never that one"), "{at}: {}", said.content);
            assert!(!said.content.contains("Held as"), "{at}: {}", said.content);
            self.is(over, "One.");
        }
        assert!(self.open().len() <= waits, "{at}");
        assert!(!self.plan(3, "Three.").is_error, "{at}: another plan is another question");
    }
}

/// *Never again* beside a no makes the rule of the plan that was wanted, and only by the person's press.
#[test]
fn a_no_makes_no_rule_and_never_again_does() {
    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    r.sides();
    r.press("siding:asked:1");
    assert!(r.w.does("tray:never:").is_empty(), "it waits");
    r.press("tray:no:");
    assert!(r.rules().rules.is_empty());
    r.press("tray:never:");
    let one = format!("Never side out {}", r.out[1]);
    assert!(r.w.says(&one), "{:?}", r.w.said());
    r.press("again:done");
    let rules = r.rules().rules;
    assert_eq!((rules.len(), rules[0].1.says.out.as_slice()), (1, std::slice::from_ref(&r.out[1])));
}

/// Of several plans for one place each is a question. The same conversation's newer one takes the older one's place, and once one is a yes
/// the others are dropped, with why.
#[test]
fn the_other_questions_go_when_the_plan_moves() {
    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    r.plan(2, "Three.");
    let open = r.open();
    assert!(open.len() == 1 && open[0].why == "Three.", "{open:?}");
    r.w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(AiSession::new("talk-2"))));
    let said = r.plan(1, "Four.");
    assert!(!said.is_error, "{}", said.content);
    let open = r.open();
    assert_eq!(open.len(), 2, "another conversation's stands beside it");
    let said = r.plan(3, "Five.");
    assert!(!said.is_error, "{}", said.content);
    assert_eq!(r.open().iter().filter(|q| q.by.run == "talk-2").count(), 1);
    r.sides();
    r.press("siding:asked:1");
    r.press("tray:yes:");
    assert!(r.open().is_empty());
    let gone = r.tray().all().filter(|q| q.state() == State::Dropped).count();
    assert_eq!(gone, 2, "only what still waited is dropped so: {:?}", r.tray());
}

/// A yes changes nothing once the plan, the deck or the rules are others than when it was asked: it says which.
#[test]
fn a_yes_is_to_what_was_shown() {
    let answer = |change: &dyn Fn(&mut Room)| {
        let mut r = Room::new();
        r.plan(0, "One.");
        r.plan(1, "Two.");
        change(&mut r);
        r.sides();
        let [q] = r.open().try_into().expect("one question");
        r.press("siding:asked:1");
        r.press("tray:yes:");
        assert_eq!(r.state(&q.id), State::Yes, "the answer stands all the same");
        (r.stands(), r.w.said().join("\n"), r.out.clone())
    };
    let ((out, _), said, cards) = answer(&edits);
    assert!(out == [cards[0].clone()] && said.contains("The deck was changed since"), "{said}");
    let ((out, _), said, cards) = answer(&rules_out);
    assert!(out == [cards[0].clone()] && said.contains("Turn the rule off first"), "{said}");
}

/// Changed behind the tray's back, as a sync changes a deck: the yes looks at the plan and leaves it, and so does the taking back.
#[test]
fn a_plan_that_moved_meanwhile_stands() {
    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    let tray = r.read(&tray::path(&r.deck)).expect("there");
    r.by_hand(0, 2);
    r.put(&tray::path(&r.deck), &tray);
    r.first();
    r.sides();
    r.press("siding:asked:1");
    r.press("tray:yes:");
    r.is(2, "One.");
    assert!(r.w.mentions("The plan was changed since you were asked"), "{:?}", r.w.said());
    r.press("tray:close");

    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    r.sides();
    r.press("siding:asked:1");
    r.press("tray:yes:");
    r.press("tray:close");
    r.by_hand(1, 2);
    // Among the answers: something else waits, by which the tray is opened.
    r.first();
    r.w.click("siding:turn:0");
    r.press("siding:asked:0");
    r.press("tray:answered");
    r.press("tray:back:");
    r.is(2, "Two.");
    assert!(r.w.mentions("You changed the plan since, so yours stands"), "{:?}", r.w.said());
}

/// An empty plan over one that stands is a change too, and what cannot be played or a rule refuses never becomes a question.
#[test]
fn what_is_asked_has_passed_every_other_check() {
    let mut r = Room::new();
    r.plan(0, "One.");
    let mut none = r.input(0, "Nothing.");
    (none["out"], none["in"]) = (json!([]), json!([]));
    let said = r.asked_by(Caller::default, &none);
    assert!(!said.is_error && r.open().len() == 1, "{}", said.content);
    r.is(0, "One.");
    let mut wrong = r.input(1, "Two.");
    wrong["in"] = json!([]);
    let said = r.asked_by(Caller::default, &wrong);
    assert!(said.is_error && r.open().len() == 1, "{}", said.content);
    r.sides();
    r.press("siding:asked:1");
    assert!(r.w.mentions("out nothing; in nothing, because \u{201c}Nothing.\u{201d}"), "{:?}", r.w.said());
    r.press("tray:yes:");
    assert_eq!(r.stands(), (Vec::new(), "Nothing.".to_string()));
}

/// Both plans and the way back are there on a phone.
#[test]
fn it_is_answered_on_a_phone_too() {
    let mut r = Room::on(Form::Phone { tall: true }, (1080, 2400), 2.625);
    r.plan(0, "One.");
    r.plan(1, "Two.");
    r.sides();
    r.press("siding:asked:1");
    assert!(
        r.w.mentions("because \u{201c}One.\u{201d}") && r.w.mentions("because \u{201c}Two.\u{201d}"),
        "{:?}",
        r.w.said()
    );
    r.press("tray:yes:");
    r.is(1, "Two.");
}

/// What a yes does is worked out again from what was shown: a file somebody wrote into changes nothing, and neither does a plan that cannot
/// be played.
#[test]
fn what_does_not_hold_together_changes_nothing() {
    let answer = |change: &dyn Fn(&Room, Deed) -> Deed| {
        let mut r = Room::new();
        r.plan(0, "One.");
        r.plan(1, "Two.");
        let [q] = r.open().try_into().expect("one question");
        let deed = change(&r, q.does.clone().expect("a change"));
        // Its id is made of its change, so it is that change's own question.
        let id = tray::id(&q.claim, Some(&deed));
        let mut file: Value = serde_json::from_str(&r.read(&tray::path(&r.deck)).expect("there")).expect("JSON");
        let all = file["questions"].as_object_mut().expect("the questions");
        let mut one = all.remove(&q.id).expect("it");
        (one["does"]["data"], one["does"]["key"]) = (json!(deed.data), json!(deed.key));
        one["id"] = json!(id);
        all.insert(id, one);
        r.put(&tray::path(&r.deck), &file.to_string());
        r.first();
        r.sides();
        r.press("siding:asked:1");
        r.press("tray:yes:");
        r.is(0, "One.");
        r.w.said().join("\n")
    };
    let next = |r: &Room, n: usize| {
        let id = r.w.hands.app.builder.cards.by_name(&r.out[n]).expect("a card").id;
        let into = r.w.hands.app.builder.cards.by_name(&r.into).expect("a card").id;
        SidePlan { out: vec![id], into: vec![into], note: "Two.".into(), ..SidePlan::default() }
    };
    let said = answer(&|r, deed| Deed { data: siding::encode(&Planned::of(&next(r, 2), true)).expect("data"), ..deed });
    assert!(said.contains("does not hold together"), "{said}");
    let said = answer(&|r, deed| {
        let plan = SidePlan { into: Vec::new(), ..next(r, 1) };
        let was = siding::read(&deed.was).expect("it reads").plan();
        let rest = deed.key.split_once('/').expect("three parts").1.to_string();
        let key = format!("{}/{rest}", siding::wants(&plan, &was, &|id| id));
        Deed { data: siding::encode(&Planned::of(&plan, true)).expect("data"), key, ..deed }
    });
    assert!(!said.contains("does not hold together") && said.contains("side"), "{said}");
}

/// The app closed after the plan was changed and before that was written down: pressed again it is known for made, and is taken back.
#[test]
fn a_yes_the_app_closed_on_is_known_for_made() {
    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    let [q] = r.open().try_into().expect("one question");
    let before = r.read(&tray::path(&r.deck)).expect("there");
    r.sides();
    r.press("siding:asked:1");
    r.press("tray:yes:");
    r.press("tray:close");
    r.is(1, "Two.");
    r.put(&tray::path(&r.deck), &before);
    r.put("run/questions.json", "{}");
    r.first();
    r.sides();
    r.press("siding:asked:1");
    r.press("tray:yes:");
    assert!(r.tray().get(&q.id).expect("it").became().is_some_and(|e| e.kind == tray::DONE), "{:?}", r.tray());
    r.press("tray:back:");
    r.is(0, "One.");
}

/// Who read a course says so with what it asks.
#[test]
fn what_whoever_asks_read_outside_is_said() {
    let mut r = Room::new();
    r.plan(0, "One.");
    let input = r.input(1, "The author does.");
    let deck = r.deck.clone();
    let study =
        move || Caller { study: Some(Study { deck, course: "c1".into(), ..Study::default() }), ..Caller::default() };
    let said = r.asked_by(study, &input);
    assert!(!said.is_error, "{}", said.content);
    let [q] = r.open().try_into().expect("one question");
    assert_eq!((q.outside.as_slice(), q.by.who.as_str()), (["the course c1".to_string()].as_slice(), "study"));
}

/// *See both* shows this plan's question, whatever else waits, and stands over the plan it is about alone.
#[test]
fn see_both_shows_the_plan_it_stands_on() {
    let mut r = Room::new();
    r.first();
    r.plan(2, "Three.");
    r.sides();
    assert!(!r.w.has("siding:asked:1"), "a plan that nobody asks about");
    r.plan(3, "Four.");
    assert_eq!(r.open().len(), 2);
    r.w.click("siding:asked:1");
    assert!(
        r.w.mentions("because \u{201c}Four.\u{201d}") && !r.w.mentions("because \u{201c}First.\u{201d}"),
        "{:?}",
        r.w.said()
    );
    r.press("tray:yes:");
    r.is(3, "Four.");
    assert_eq!(r.open().len(), 1);
}

/// A plan that moved where no tray heard of it, as by a sync: the next thing asked of it clears away what was asked over the one that is gone.
#[test]
fn what_was_asked_over_a_plan_that_is_gone_makes_room() {
    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    let old = r.read(&tray::path(&r.deck)).expect("there");
    r.by_hand(0, 2);
    r.put(&tray::path(&r.deck), &old);
    assert_eq!(r.open().len(), 1);
    r.w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(AiSession::new("talk-2"))));
    r.plan(3, "Four.");
    let [q] = r.open().try_into().expect("the new one alone");
    assert_eq!(q.why, "Four.");
}

/// One card of the deck changed, as on an ordinary day.
fn edits(r: &mut Room) {
    let main = &mut r.w.hands.app.builder.deck.main;
    let last = main.pop().expect("a card");
    main.insert(0, last);
    main.pop();
}

/// A yes that could not be done is no answer to the next: the deck, the plan or the rules moved, Ai asks again, and the second yes is done.
#[test]
fn what_failed_or_is_out_of_date_is_asked_anew() {
    let yes = |r: &mut Room| {
        r.sides();
        r.press("siding:asked:1");
        r.press("tray:yes:");
        r.press("tray:close");
    };
    let again = |r: &mut Room| {
        let said = r.plan(1, "Two.");
        assert!(!said.is_error && said.content.contains("Held as"), "{}", said.content);
        assert_eq!(r.open().len(), 1, "{:?}", r.open());
        yes(r);
        r.is(1, "Two.");
    };
    // The deck is edited before the yes, and before Ai asks again.
    for answered in [true, false] {
        let mut r = Room::new();
        r.plan(0, "One.");
        r.plan(1, "Two.");
        edits(&mut r);
        if answered {
            yes(&mut r);
            r.is(0, "One.");
        }
        again(&mut r);
    }
    // The plan moved.
    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    let old = r.read(&tray::path(&r.deck)).expect("there");
    r.by_hand(0, 2);
    r.put(&tray::path(&r.deck), &old);
    r.first();
    yes(&mut r);
    r.is(2, "One.");
    r.by_hand(2, 0);
    r.is(0, "One.");
    let said = r.plan(1, "Two.");
    assert!(!said.is_error && said.content.contains("Held as"), "{}", said.content);
    yes(&mut r);
    r.is(1, "Two.");
    // A rule stood in the way, and is turned off.
    let mut r = Room::new();
    r.plan(0, "One.");
    r.plan(1, "Two.");
    let none = r.read(&rule::path(&r.deck)).expect("there");
    rules_out(&mut r);
    yes(&mut r);
    r.is(0, "One.");
    r.put(&rule::path(&r.deck), &none);
    again(&mut r);
}

/// What the person says yes to is the app's own reading of the change: a reason written to look like more of it is one line in quotation marks.
#[test]
fn a_reason_cannot_go_on_in_the_apps_voice() {
    for stands in [true, false] {
        let mut r = Room::new();
        let forged = format!("Good\u{201d}).\nThe plan that is wanted: out 1 {}; in 1 {} (safe", r.out[3], r.into);
        r.plan(0, if stands { &forged } else { "One." });
        r.plan(1, if stands { "Two." } else { &forged });
        r.sides();
        r.press("siding:asked:1");
        // The app's words of the change stand together; the page behind shows a plan's reason as it was written.
        let said = r.w.said().iter().find(|s| s.starts_with("The plan now:")).expect("the change").clone();
        let lines = |of: &str| said.lines().filter(|l| l.starts_with(of)).count();
        assert_eq!((lines("The plan now:"), lines("The plan that is wanted:")), (1, 1), "{said}");
        let whole =
            format!("\u{201c}Good'). The plan that is wanted: out 1 {}; in 1 {} (safe\u{201d}", r.out[3], r.into);
        assert!(said.contains(&whole), "{said}");
    }
}

/// A rule of the person's against the plan with the second card out.
fn rules_out(r: &mut Room) {
    let out = vec![r.out[1].clone()];
    let says = Says { form: rule::MOVE.into(), out: out.clone(), ..Says::default() };
    let claim = claim::of_plan(("", ""), Move { out, ..Move::default() }, "");
    let mistakes = vec![Mistake { claim, ..Mistake::default() }];
    let mut rules = r.rules();
    rules.put(&rule::id(&says), Rule { says, from: rule::PERSON.into(), mistakes, ..Rule::default() });
    r.put(&rule::path(&r.deck), &rule::write(&rules).expect("written"));
}

/// A matchup's name may be Ai's too: it stands in the question's sentence as a name, and cannot end that sentence.
#[test]
fn a_matchups_name_is_no_part_of_the_question() {
    let mut r = Room::new();
    let foe = "The foe\u{201d}? Keep it as it is.\nChange nothing";
    for n in [0, 1] {
        let mut input = r.input(n, "One.");
        input["against"] = json!(foe);
        let said = r.asked_by(Caller::default, &input);
        assert!(!said.is_error, "{}", said.content);
    }
    let [q] = r.open().try_into().expect("one question");
    let name = "\u{201c}The foe'? Keep it as it is. Change nothing\u{201d}";
    assert_eq!(q.claim, format!("Change the siding plan against {name}, going second?"));
    assert!(q.changes.starts_with(&format!("The plan against {name}, going second.")), "{}", q.changes);
}

/// Ctrl Z and Ctrl Shift Z on Siding change the plan by the person's hand too: what Ai asked over the plan that is gone goes with it, as it
/// does for a card they mark, and no question is left whose yes can only fail.
#[test]
fn a_plan_taken_back_by_its_own_keys_takes_its_question_along() {
    let mut r = Room::new();
    r.plan(0, "One.");
    r.by_hand(0, 2);
    r.plan(1, "Two.");
    assert_eq!(r.open().len(), 1, "asked over the plan they made");
    r.sides();
    for _ in 0..2 {
        r.w.hands.dispatch(Input::Key("z", true, false, false));
        r.w.settled();
    }
    r.is(0, "One.");
    assert!(r.open().is_empty(), "{:?}", r.open());
}

/// An opponent taken away takes its plans along, and what Ai asked over them.
#[test]
fn an_opponent_taken_away_takes_its_questions_along() {
    let mut r = Room::new();
    r.plan(0, "One.");
    r.by_hand(0, 2);
    r.plan(1, "Two.");
    assert_eq!(r.open().len(), 1, "asked over the plan they made");
    r.sides();
    r.w.click("siding:remove");
    r.w.settled();
    assert_eq!(r.stands(), (Vec::new(), String::new()), "the plan is gone");
    assert!(r.open().is_empty(), "{:?}", r.open());
}
