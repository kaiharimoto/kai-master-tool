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
use neue_pages::ai::{AiState, hands};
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

// ---- what the person sees and does -----------------------------------------------------------------------------------------

impl Room {
    /// The deck's brain open, its rules in the place of what is known.
    fn shows_rules(&mut self) {
        hands::open_brain(&mut self.w.hands.app, &format!("brain/{}", self.deck));
        self.settles();
        self.press("ai:rule:show");
    }

    fn settles(&mut self) {
        for _ in 0..20_000 {
            self.w.settled();
            if !self.w.says("Reading\u{2026}") {
                return;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        panic!("it is still being read");
    }

    fn press(&mut self, name: &str) {
        self.w.click(name);
        self.settles();
    }

    fn sided(&mut self) -> String {
        let deck = json!({ "deck_id": self.deck });
        self.asked("get_siding", &deck).content
    }
}

/// The list says what each rule is, where it is from and how often it refused; turned off, what it alone refused is written, once.
#[test]
fn turned_off_a_rule_gives_back_what_it_alone_refused() {
    let mut r = Room::new();
    let id = r.never_out();
    let entry = json!({ "op": "add", "entry": r.matchup("Against the foe", FOE) });
    let plan = r.plan(FOE, &r.out);
    for (tool, input) in [("set_siding_plan", &plan), ("playbook_write", &entry), ("set_siding_plan", &plan)] {
        assert!(r.asked(tool, input).is_error);
    }
    let says = Says { form: rule::WORDS.into(), words: "lantern loop".into(), ..Says::default() };
    r.rule(says, claim::of_words(vec!["The lantern loop.".into()], Vec::new()), rule::EVERY);
    r.shows_rules();
    assert!(r.w.mentions(&format!("Never side out {} against {FOE}.", r.out)), "{:?}", r.w.said());
    assert!(r.w.mentions("Your correction \u{b7} refused 3 times") && r.w.mentions("It is what stops them."));
    assert!(r.w.mentions("Your correction \u{b7} every deck \u{b7} refused nothing yet"));
    assert!(r.w.mentions(&format!("Refused: Against {FOE}, going second: out {}", r.out)), "{:?}", r.w.said());
    assert!(r.w.mentions("In the playbook: Against the foe"));
    let at = usize::from(r.first_is_every());
    assert!(!r.w.has(&format!("ai:rule:back:{at}:0")), "while it refuses nothing of it can be written");
    r.press(&format!("ai:rule:off:{at}"));
    assert!(r.w.mentions("2 things it had refused are written now."), "{:?}", r.w.said());
    assert!(r.sided().contains(&r.out), "the plan is there");
    assert!(r.read(&format!("playbooks/{}.json", r.deck)).expect("a playbook").contains("Against the foe"));
    let rules = r.rules(&r.deck);
    let kept = rules.rule(&id).expect("the rule");
    assert_eq!((kept.hand.as_str(), kept.to_put_back().len(), kept.times()), (rule::OFF, 0, 3));
    assert!(r.w.says("Turn on"));
}

impl Room {
    /// Whether the rule of every deck stands first: of two made at one time either may.
    fn first_is_every(&self) -> bool {
        let said = self.w.said().join("\n");
        said.find("Never write") < said.find("Never side out")
    }
}

/// What comes back takes nothing's place, and what an agent wrote waits for a press on it alone.
#[test]
fn what_comes_back_overwrites_nothing_and_an_agents_waits() {
    let mut r = Room::new();
    let id = r.never_out();
    assert!(r.asked("set_siding_plan", &r.plan(FOE, &r.out)).is_error);
    // Meanwhile another plan was saved for the same turn.
    let other = r.other.clone();
    assert!(!r.asked("set_siding_plan", &r.plan(FOE, &other)).is_error);
    let mut rules = r.rules(&r.deck);
    let mut rule = rules.rule(&id).expect("it").clone();
    let entry = json!({ "tool": "playbook_write", "deck": r.deck, "byItself": false,
        "input": { "op": "add", "entry": r.matchup("From an agent", FOE) } });
    rule.refuse(false, "playbook:x", &entry.to_string(), true, 5_000);
    rule.refuse(false, "playbook:y", "draft:swarm-1/d-1", true, 5_001);
    rules.put(&id, rule);
    r.put(&rule::path(&r.deck), &rule::write(&rules).expect("written"));
    r.shows_rules();
    r.press("ai:rule:undo:0");
    assert!(r.w.mentions("Not written: there is a plan against") && r.w.says("Make it again"), "{:?}", r.w.said());
    let siding = r.sided();
    assert!(siding.contains(&other), "{siding}");
    assert!(r.read(&format!("playbooks/{}.json", r.deck)).is_none(), "an agent's words wait for their press");
    let three: Vec<String> =
        r.rules(&r.deck).rule(&id).expect("it").to_put_back().iter().map(|(_, x)| x.held.clone()).collect();
    assert_eq!(three.len(), 3, "each is there still");
    let at = |what: &str| three.iter().position(|held| held.contains(what)).expect("it is there");
    r.press(&format!("ai:rule:back:0:{}", at("draft:")));
    assert!(r.w.mentions("Keep it in the campaign"), "{:?}", r.w.said());
    r.press(&format!("ai:rule:back:0:{}", at("From an agent")));
    assert!(r.w.mentions("Written now."), "{:?}", r.w.said());
    assert!(r.read(&format!("playbooks/{}.json", r.deck)).expect("a playbook").contains("From an agent"));
    // Made again, it refuses as it did.
    r.press("ai:rule:yes:0");
    assert!(r.asked("set_siding_plan", &r.plan("The made-up foe", &r.out)).is_error);
    assert!(!r.w.has("ai:rule:back:0:0"));
}

/// Another check still speaks: a plan that is wrong of itself by now does not come back, and why is said.
#[test]
fn what_comes_back_goes_through_every_other_check() {
    let mut r = Room::new();
    let id = r.never_out();
    let mut rules = r.rules(&r.deck);
    let mut rule = rules.rule(&id).expect("it").clone();
    let mut input = r.plan(FOE, &r.out);
    input["in"] = json!(["No such card at all"]);
    let call = json!({ "tool": "set_siding_plan", "deck": r.deck, "byItself": true, "input": input });
    rule.refuse(false, "siding", &call.to_string(), true, 5_000);
    rules.put(&id, rule);
    r.put(&rule::path(&r.deck), &rule::write(&rules).expect("written"));
    r.shows_rules();
    r.press("ai:rule:off:0");
    assert!(r.w.mentions("Not written:") && r.w.mentions("No such card at all"), "{:?}", r.w.said());
    assert!(!r.sided().contains("No such card at all"));
}

/// What Ai only thinks waits for the person's yes, and a reminder is theirs to take away.
#[test]
fn a_rule_of_ais_own_waits_for_a_yes_and_a_reminder_can_go() {
    let mut r = Room::new();
    let id = r.never_out();
    let mut rules = r.rules(&r.deck);
    let mut rule = rules.rule(&id).expect("it").clone();
    rule.from = rule::AI.into();
    rules.put(&id, rule);
    rules.remind("Read the field first", "order", false, 9);
    r.put(&rule::path(&r.deck), &rule::write(&rules).expect("written"));
    assert!(!r.asked("set_siding_plan", &r.plan(FOE, &r.out)).is_error, "it only watches");
    r.shows_rules();
    assert!(r.w.says("watches") && r.w.mentions("it refuses once you say yes"), "{:?}", r.w.said());
    r.press("ai:rule:yes:0");
    assert!(r.w.says("refuses") && !r.w.has("ai:rule:yes:0"));
    assert!(r.asked("set_siding_plan", &r.plan(FOE, &r.out)).is_error);
    assert!(r.w.mentions("Read the field first"));
    r.press("ai:rule:forget:0");
    assert!(!r.w.mentions("Read the field first"));
}

/// Rules that cannot be read are said to the person too, and the list is there on a phone.
#[test]
fn the_list_is_reached_on_a_phone_and_says_when_it_cannot_be_read() {
    let mut r = Room::new();
    r.never_out();
    r.shows_rules();
    let lying = (Form::Phone { tall: false }, (800, 360));
    let upright = (Form::Phone { tall: true }, (360, 740));
    for (form, size) in [lying, upright, (Form::Tablet, (800, 1280))] {
        for name in ["ai:rule:show", "ai:rule:off:0", "ai:rule:undo:0"] {
            r.w.hands.brings(form, size, 1.3, name);
        }
    }
    let mut r = Room::new();
    r.put(&rule::path(&r.deck), "{\"rules\": torn");
    r.shows_rules();
    assert!(r.w.mentions("rules could not be read"), "{:?}", r.w.said());
}

/// Off, Undo, a yes and what comes back are the person's alone: nothing but the list's own presses reaches them.
#[test]
fn no_tool_and_no_action_sets_a_rules_hand() {
    fn read(folder: &std::path::Path, all: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).expect("a folder") {
            let path = entry.expect("a file").path();
            if path.is_dir() {
                read(&path, all);
            } else if path.extension().is_some_and(|end| end == "rs") {
                all.push((
                    path.display().to_string().replace('\\', "/"),
                    std::fs::read_to_string(&path).expect("read"),
                ));
            }
        }
    }
    let mut all = Vec::new();
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    for of in ["neue-pages", "neue-ai", "neue-runs", "neue-operator", "neue-app", "neue-host"] {
        read(&crates.join(of).join("src"), &mut all);
    }
    let uses = |words: &str| -> Vec<&str> {
        let held = all.iter().filter(|(_, text)| text.contains(words)).map(|(path, _)| path.as_str());
        held.map(|path| path.rsplit_once("/src/").expect("in src").1).collect()
    };
    assert_eq!(uses("standing::hand("), ["lint/by_hand.rs"]);
    assert_eq!(uses("standing::yes("), ["lint/by_hand.rs"]);
    for of in ["by_hand::set(", "by_hand::put_back(", "by_hand::forget("] {
        assert_eq!(uses(of), ["ai/memory/ruled.rs"], "{of}");
    }
}
