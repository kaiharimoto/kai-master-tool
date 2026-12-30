//! A rule for every mistake Ai makes (`ai/lint/`): made, tested, counted, stopped, kept and joined. Every card and word is made up.

use neue_core::ai::lint::claim::{self, Claim, Move};
use neue_core::ai::lint::forms;
use neue_core::ai::lint::rule::{self, Mistake, Rule, Rules, Says};
use neue_core::ai::lint::standing::{self, Held, Kept, Made, Standing};
use neue_core::ai::playbook::playbook::{Check, Going, Kind, Play, Source, Step, line_print};
use neue_core::json::{Element, Object, parse};
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::Turn;
use neue_core::sync::sync::{ConflictRule, rule as sync_rule};

const TEXT: &str =
    "You can target 1 card in the GY;\nshuffle it into the Deck. You can only use this effect once per turn.";
const FOX: &str = "Lantern Fox";
const REED: &str = "Quiet Reed";
const KITE: &str = "Paper Kite";

fn cards() -> CardIndex {
    let card = |(i, name): (i32, &str)| Card {
        id: CardId(900_000_001 + i),
        name: name.into(),
        description: TEXT.into(),
        ..Card::default()
    };
    CardIndex::build([(0, FOX), (1, REED), (2, KITE), (3, "Fox")].map(card).to_vec())
}

fn names(all: &[&str]) -> Vec<String> {
    all.iter().map(ToString::to_string).collect()
}

fn plan(against: &str, going: &str, out: &[&str], into: &[&str]) -> Claim {
    claim::of_plan(("", against), Move { going: going.into(), out: names(out), into: names(into) }, "")
}

fn words(text: &str, about: &[&str]) -> Claim {
    claim::of_words(names(&[text]), names(about))
}

fn never_out(card: &str, against: &str, going: &str) -> Says {
    Says {
        form: rule::MOVE.into(),
        out: names(&[card]),
        against: against.into(),
        going: going.into(),
        ..Says::default()
    }
}

fn mistake(claim: Claim, why: &str, when: i64) -> Mistake {
    Mistake { claim, place: "siding".into(), why: why.into(), when }
}

fn kept(name: &str, claim: Claim, when: i64) -> Kept {
    Kept { name: name.into(), claim, when }
}

/// A rule made of a mistake at 100, and how it stands.
fn made(rules: &mut Rules, says: &Says, from: &str, claim: Claim, held: &Held) -> (String, Standing) {
    let index = cards();
    let id = match standing::make(
        rules,
        says.clone(),
        from,
        mistake(claim, "It is their best answer.", 100),
        held,
        &index,
    ) {
        Ok(Made::New(id) | Made::Again(id) | Made::Refused(id)) => id,
        Err(why) => panic!("{why}"),
    };
    let how = standing::stands(rules.rule(&id).expect("the rule"), held, &index);
    (id, how)
}

fn object(text: &str) -> Object {
    match parse(text) {
        Ok(Element::Object(o)) => o,
        other => panic!("{other:?}"),
    }
}

fn filled(text: &str) -> Result<Says, String> {
    let across = |said: &str| forms::same_name(said, "marsh").then(|| ("w-1".to_string(), "Marsh".to_string()));
    forms::fill(&object(text), &cards(), &across)
}

// ---- the design's own "done when" -----------------------------------------------------------------------------------------

/// The wrong plan of finding A1, marked Never again: refused as a siding plan, a playbook's matchup and a passage of a guide; the
/// same plan for another matchup is left to the other checks.
#[test]
fn a_wrong_plan_marked_never_again_is_refused_at_every_door_and_nowhere_else() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let wrong = plan("Marsh", claim::SECOND, &["1 Lantern Fox"], &["3 Quiet Reed"]);
    let says = Says { into: names(&[REED]), ..never_out(FOX, "Marsh", claim::SECOND) };
    let (id, how) = made(&mut rules, &says, rule::PERSON, wrong.clone(), &held);
    assert_eq!(how, Standing::Counts, "the person's own correction counts at once");
    let refused = |c: &Claim| standing::judge(&rules, &held, &index, c).refused;
    let said = refused(&wrong);
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].0, id);
    assert_eq!(
        said[0].1,
        "a rule of this deck refuses it: Never side out Lantern Fox for Quiet Reed against Marsh, going second. (It is their best answer.)"
    );
    // As a playbook has it.
    let entry = |against: &str, body: &str| {
        let sources = vec![Source { ref_: "a replay".into(), note: String::new() }];
        Play { against: against.into(), body: body.into(), sources, ..Play::new("matchup-1", Kind::Matchup, "Marsh") }
    };
    let body = "Going second, out: 2 Lantern Fox, 1 Paper Kite\nGoing second, in: 3 Quiet Reed";
    assert_eq!(
        refused(&claim::of_play(&entry("marsh", body), false)).len(),
        1,
        "however many copies, and what else goes"
    );
    // Another matchup, the other turn, or half of the move.
    for left in [
        claim::of_play(&entry("Tower", body), false),
        plan("Tower", claim::SECOND, &[FOX], &[REED]),
        plan("Marsh", claim::FIRST, &[FOX], &[REED]),
        plan("Marsh", claim::SECOND, &[FOX], &[KITE]),
        plan("Marsh", claim::SECOND, &[REED], &[FOX]),
        plan("", claim::SECOND, &[FOX], &[REED]),
    ] {
        assert!(refused(&left).is_empty(), "{left:?}");
    }
    assert_eq!(refused(&plan("Marsh", "", &[FOX], &[REED])).len(), 1, "a plan that names no turn is for both");
}

/// A rule that would refuse a proven line never begins to count, whoever made it and whatever is said to it.
#[test]
fn a_rule_against_something_proved_never_counts() {
    let index = cards();
    let steps = [(FOX, "Normal Summon it"), (REED, "Special Summon it")];
    let steps = steps.map(|(card, action)| Step { card: card.into(), action: action.into(), result: String::new() });
    let mut line = Play { steps: steps.to_vec(), ..Play::new("line-1", Kind::Line, "The lantern loop") };
    let run = |line: &Play| Check {
        tool: "engine".into(),
        at: 5,
        seed: None,
        note: String::new(),
        entry: line_print(line),
        deck: String::new(),
        library: String::new(),
        first: None,
        cards: Vec::new(),
    };
    assert!(!claim::of_play(&line, false).ran);
    line.check = Some(run(&line));
    let claim = claim::of_play(&line, false);
    assert!(claim.ran, "its run stands behind it");
    let held = Held { proved: vec![kept("line-1, The lantern loop", claim, 5)], said: Vec::new() };
    let mut rules = Rules::default();
    let says = Says { form: rule::WORDS.into(), words: "lantern loop".into(), ..Says::default() };
    let (id, how) = made(&mut rules, &says, rule::PERSON, words("Learn the lantern loop.", &[]), &held);
    let against = |how: Standing| match how {
        Standing::Waits { why, yes } => {
            assert_eq!(why, "it would refuse what the app has proved: line-1, The lantern loop");
            yes
        }
        other => panic!("{other:?}"),
    };
    assert!(!against(how));
    let mut rule = rules.rule(&id).expect("it").clone();
    standing::yes(&mut rule, 1_000);
    assert!(!against(standing::stands(&rule, &held, &index)), "and no yes outweighs a proof");
    assert_eq!(standing::stands(&rule, &Held::default(), &index), Standing::Counts);
    rules.put(&id, rule);
    assert!(standing::judge(&rules, &held, &index, &words("the lantern loop", &[])).refused.is_empty());
}

/// Turned off, it refuses nothing, and what it alone refused is there to go through the other checks again, once.
#[test]
fn turned_off_what_a_rule_alone_refused_comes_back() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let wrong = plan("Marsh", claim::SECOND, &[FOX], &[KITE]);
    let (id, _) = made(&mut rules, &never_out(FOX, "Marsh", ""), rule::PERSON, wrong.clone(), &held);
    let mut r = rules.rule(&id).expect("it").clone();
    r.refuse(false, "siding", "{\"plan\":1}", true, 200);
    r.refuse(false, "siding", "{\"plan\":1}", true, 201);
    r.refuse(false, "siding", "{\"plan\":2}", false, 202);
    r.refuse(false, "guide:c1", &"x".repeat(rule::HELD + 1), true, 203);
    assert_eq!((r.times(), r.refused.0.len()), (4, 3));
    let waits = |r: &Rule| r.to_put_back().iter().map(|(_, x)| x.held.clone()).collect::<Vec<_>>();
    assert_eq!(waits(&r), ["{\"plan\":1}"], "not what something else refused too, nor what was too long to keep");
    standing::hand(&mut r, rule::OFF, 300);
    assert_eq!(standing::stands(&r, &held, &index), Standing::Off);
    rules.put(&id, r.clone());
    assert!(standing::judge(&rules, &held, &index, &wrong).refused.is_empty());
    let key = r.to_put_back()[0].0.to_string();
    r.put_back(&key, 301);
    assert!(waits(&r).is_empty());
    // On again, and refused again: it waits again.
    standing::yes(&mut r, 400);
    assert_eq!((standing::stands(&r, &held, &index), r.hand.as_str()), (Standing::Counts, ""));
    r.refuse(false, "siding", "{\"plan\":1}", true, 401);
    assert_eq!(waits(&r).len(), 1);
}

// ---- made and tested -------------------------------------------------------------------------------------------------------

#[test]
fn a_rule_refuses_the_mistake_it_came_from_or_is_not_that_rule() {
    let mut rules = Rules::default();
    let wrong = mistake(plan("Marsh", claim::SECOND, &[REED], &[KITE]), "", 100);
    let why = standing::make(&mut rules, never_out(FOX, "Marsh", ""), rule::PERSON, wrong, &Held::default(), &cards())
        .expect_err("not it");
    assert_eq!(
        why,
        "this rule would not have stopped the mistake it is for: \u{201c}Never side out Lantern Fox against Marsh.\u{201d}"
    );
    assert!(rules.rules.is_empty());
}

#[test]
fn what_ai_only_thinks_watches_until_the_person_says_yes() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let wrong = plan("Marsh", "", &[FOX], &[KITE]);
    let (id, how) = made(&mut rules, &never_out(FOX, "", ""), rule::AI, wrong.clone(), &held);
    assert_eq!(how, Standing::Watches);
    let judged = standing::judge(&rules, &held, &index, &wrong);
    assert_eq!((judged.refused.len(), judged.watched), (0, vec![id.clone()]));
    let mut r = rules.rule(&id).expect("it").clone();
    r.refuse(true, "siding", "a plan", true, 150);
    assert_eq!((r.times(), r.watched.0.len(), r.to_put_back().len()), (0, 1, 0), "it refused nothing");
    standing::yes(&mut r, 200);
    assert_eq!(standing::stands(&r, &held, &index), Standing::Counts);
    // One of a proof counts at once.
    assert_eq!(made(&mut Rules::default(), &never_out(FOX, "", ""), rule::PROVED, wrong, &held).1, Standing::Counts);
}

#[test]
fn a_rule_against_the_persons_own_words_waits_for_their_yes() {
    let (index, mut rules) = (cards(), Rules::default());
    let said = words("Side out Lantern Fox when they go first.", &[]);
    let not = words("Going second they have no answer. Side out Lantern Fox.", &[]);
    assert!(!forms::refuses(&never_out(FOX, "", ""), &said), "a sentence of what they do is not theirs to side by");
    let held = Held { proved: Vec::new(), said: vec![kept("seminar:s-1@02:10", not, 90)] };
    let (id, how) = made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, plan("Marsh", "", &[FOX], &[KITE]), &held);
    let Standing::Waits { why, yes: true } = how else { panic!("{how:?}") };
    assert_eq!(why, "it would refuse what you said yourself: seminar:s-1@02:10");
    let mut r = rules.rule(&id).expect("it").clone();
    standing::yes(&mut r, 100);
    assert_eq!(standing::stands(&r, &held, &index), Standing::Counts, "a yes since is their newer word");
    let later = Held { said: vec![kept("later", held.said[0].claim.clone(), 101)], ..Held::default() };
    assert!(
        matches!(standing::stands(&r, &later, &index), Standing::Waits { yes: true, .. }),
        "and what they say after it newer still"
    );
    // How they talk is no rule for how the guide is written.
    let loud = Held { said: vec![kept("said", words("the lantern loop again", &[]), 999)], ..Held::default() };
    let says = Says { form: rule::WORDS.into(), words: "lantern loop".into(), ..Says::default() };
    assert_eq!(made(&mut rules, &says, rule::PERSON, words("The lantern loop.", &[]), &loud).1, Standing::Counts);
}

#[test]
fn a_rule_said_again_is_one_rule_with_both_mistakes() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let says = never_out(FOX, "Marsh", claim::SECOND);
    let (id, _) = made(&mut rules, &says, rule::AI, plan("Marsh", claim::SECOND, &[FOX], &[KITE]), &held);
    let again =
        Says { against: "MARSH".into(), against_id: "w-9".into(), out: names(&["lantern fox"]), ..says.clone() };
    assert_eq!(rule::id(&again), id, "however it is written, and whatever id the list came in under");
    let second = |when| mistake(plan("marsh", "", &[FOX], &[REED]), "Never do that.", when);
    let out = standing::make(&mut rules, again.clone(), rule::PERSON, second(200), &held, &index);
    assert_eq!(out, Ok(Made::Again(id.clone())));
    let r = rules.rule(&id).expect("it");
    assert_eq!((rules.rules.len(), r.mistakes.len(), r.from.as_str(), r.made), (1, 2, rule::PERSON, 100));
    assert_eq!(standing::stands(r, &held, &index), Standing::Counts, "the person's word makes it theirs");
    // The first is kept, which it is tested on, and the last ones.
    for when in 300..330 {
        standing::make(&mut rules, again.clone(), rule::AI, second(when), &held, &index).expect("again");
    }
    let whens: Vec<i64> = rules.rule(&id).expect("it").mistakes.iter().map(|m| m.when).collect();
    assert_eq!((whens.len(), whens[0], whens[rule::MISTAKES - 1]), (rule::MISTAKES, 100, 329));
}

#[test]
fn what_the_person_undid_is_not_made_again_but_by_them() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let says = never_out(FOX, "", "");
    let wrong = || mistake(plan("Marsh", "", &[FOX], &[KITE]), "", 300);
    let (id, _) = made(&mut rules, &says, rule::AI, wrong().claim, &held);
    let mut r = rules.rule(&id).expect("it").clone();
    standing::hand(&mut r, rule::UNDONE, 200);
    rules.put(&id, r);
    for from in [rule::AI, rule::PROVED] {
        assert_eq!(
            standing::make(&mut rules, says.clone(), from, wrong(), &held, &index),
            Ok(Made::Refused(id.clone()))
        );
        assert_eq!(standing::stands(rules.rule(&id).expect("it"), &held, &index), Standing::Undone);
    }
    assert_eq!(standing::make(&mut rules, says, rule::PERSON, wrong(), &held, &index), Ok(Made::Again(id.clone())));
    assert_eq!(standing::stands(rules.rule(&id).expect("it"), &held, &index), Standing::Counts);
}

#[test]
fn two_rules_never_take_away_each_others_grounds() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let once = Says {
        form: rule::UNTRUE.into(),
        cards: names(&[FOX]),
        words: "twice per turn".into(),
        quote: "You can only use this effect once per turn.".into(),
        ..Says::default()
    };
    made(&mut rules, &once, rule::PERSON, words("Use it twice per turn.", &[FOX]), &held);
    let other = Says { words: "once per turn".into(), quote: String::new(), ..once };
    let wrong = mistake(words("Lantern Fox works once per turn.", &[FOX]), "", 200);
    let why = standing::make(&mut rules, other, rule::PERSON, wrong, &held, &index).expect_err("they clash");
    assert!(why.starts_with("it goes against a rule there is: \u{201c}Not true of Lantern Fox"), "{why}");
    assert_eq!(rules.rules.len(), 1);
}

#[test]
fn a_rule_stops_at_once_when_what_it_refused_proves_right() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let wrong = plan("Marsh", "", &[FOX], &[KITE]);
    let (id, _) = made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, wrong.clone(), &held);
    let how = |rules: &Rules| standing::stands(rules.rule(&id).expect("it"), &held, &index);
    assert!(standing::right(&mut rules, &plan("", "", &[KITE], &[FOX]), "kept", false, 200).is_empty(), "another move");
    assert_eq!(standing::right(&mut rules, &wrong, "you kept what it refused", false, 200), std::slice::from_ref(&id));
    assert_eq!(how(&rules), Standing::Stopped("you kept what it refused".into()));
    assert!(standing::judge(&rules, &held, &index, &wrong).refused.is_empty());
    let mut r = rules.rule(&id).expect("it").clone();
    standing::yes(&mut r, 201);
    rules.put(&id, r);
    assert_eq!(how(&rules), Standing::Counts, "their yes since");
    // A proof is outweighed by no yes, and by no word after it.
    standing::right(&mut rules, &wrong, "a run reached the board", true, 300);
    let mut r = rules.rule(&id).expect("it").clone();
    standing::yes(&mut r, 400);
    rules.put(&id, r);
    assert!(standing::right(&mut rules, &wrong, "you kept it", false, 500).is_empty());
    assert_eq!(how(&rules), Standing::Stopped("a run reached the board".into()));
}

#[test]
fn a_card_that_changed_tests_the_rule_again() {
    let held = Held::default();
    let mut rules = Rules::default();
    let says = filled(&format!(
        r#"{{"form":"not_true","cards":["{FOX}"],"words":"can be used twice","quote":"use this effect once per turn"}}"#
    ))
    .expect("filled");
    let (id, how) = made(&mut rules, &says, rule::PERSON, words("It can be used twice.", &[FOX]), &held);
    assert_eq!(how, Standing::Counts);
    let with = |text: &str, name: &str| {
        let card = Card { id: CardId(900_000_001), name: name.into(), description: text.into(), ..Card::default() };
        standing::stands(rules.rule(&id).expect("it"), &held, &CardIndex::build(vec![card]))
    };
    let why = |how: Standing| match how {
        Standing::Waits { why, yes: false } => why,
        other => panic!("{other:?}"),
    };
    assert_eq!(why(with("Use it as you like.", FOX)), "the text of Lantern Fox has changed since");
    assert_eq!(why(with(TEXT, "Another Name")), "no card is called Lantern Fox any more");
    assert_eq!(
        standing::stands(rules.rule(&id).expect("it"), &held, &CardIndex::empty()),
        Standing::Unknown,
        "no cards read yet"
    );
}

// ---- the forms -------------------------------------------------------------------------------------------------------------

#[test]
fn what_is_not_true_of_a_card_is_refused_where_it_is_said_of_it() {
    let says =
        Says { form: rule::UNTRUE.into(), cards: names(&[FOX]), words: "can be used twice".into(), ..Says::default() };
    let refused = |text: &str, about: &[&str]| forms::refuses(&says, &words(text, about));
    assert!(refused("Lantern Fox CAN be used\u{a0}twice, so keep one.", &[]));
    assert!(refused("It opens. It can be used twice.", &[FOX]), "an entry about that card alone");
    for left in
        ["Quiet Reed can be used twice.", "Lantern Fox opens. Quiet Reed can be used twice.", "It can be used twice."]
    {
        assert!(!refused(left, &[FOX, REED]) || left.contains("Fox can"), "{left}");
    }
    for right in [
        "Lantern Fox cannot be used twice.",
        "Lantern Fox can't be used twice.",
        "Never say Lantern Fox can be used twice.",
    ] {
        assert!(!refused(right, &[FOX]), "{right}");
    }
}

#[test]
fn a_claim_that_needs_a_proof_is_refused_without_it() {
    let says = |proof: &str| Says {
        form: rule::PROOF.into(),
        cards: names(&[FOX, REED]),
        words: "chain chained".into(),
        proof: proof.into(),
        ..Says::default()
    };
    let said = words("Chain Lantern Fox to Quiet Reed and it resolves first.", &[]);
    let (ruled, ran) = (Claim { ruled: true, ..said.clone() }, Claim { ran: true, ..said.clone() });
    let refused = |proof: &str| [&said, &ruled, &ran].map(|c| forms::refuses(&says(proof), c));
    assert_eq!(refused(forms::RULING), [true, false, true]);
    assert_eq!(refused(forms::ENGINE), [true, true, false]);
    assert_eq!(refused(""), [true, false, false]);
    let one = says("");
    assert!(!forms::refuses(&one, &words("Lantern Fox and Quiet Reed open together.", &[])), "nothing of a chain");
    assert!(!forms::refuses(&one, &words("Chain Lantern Fox. Quiet Reed waits.", &[])), "not of the two together");
    assert!(
        forms::refuses(&one, &words("Chain the one to the other.", &[REED, FOX])),
        "an entry about these two alone"
    );
    assert!(!forms::refuses(&one, &words("Chain the one to the other.", &[REED, FOX, KITE])));
}

#[test]
fn what_is_no_source_is_refused_where_nothing_else_is_named() {
    let says = Says { form: rule::SOURCE.into(), words: "common sense".into(), theirs: true, ..Says::default() };
    let entry = |kind: Kind, refs: &[&str]| {
        let sources = refs.iter().map(|r| Source { ref_: (*r).into(), note: String::new() }).collect();
        claim::of_play(&Play { sources, ..Play::new("x-1", kind, "Marsh") }, false)
    };
    let refused = |c: &Claim| forms::refuses(&says, c);
    assert!(refused(&entry(Kind::Matchup, &["Common sense, 2026"])));
    assert!(!refused(&entry(Kind::Matchup, &["common sense", "a replay"])), "it names another");
    assert!(!refused(&entry(Kind::Matchup, &[])), "none is for another check");
    assert!(!refused(&entry(Kind::Principle, &["common sense"])), "nothing of an opponent");
    assert!(forms::refuses(&Says { theirs: false, ..says.clone() }, &entry(Kind::Principle, &["common sense"])));
    assert!(!refused(&Claim { ran: true, ..entry(Kind::Matchup, &["common sense"]) }), "a run is its proof");
}

#[test]
fn words_never_to_be_written_are_found_whole() {
    let says = Says { form: rule::WORDS.into(), words: "Fox loop".into(), ..Says::default() };
    let refused = |text: &str| forms::refuses(&says, &words(text, &[]));
    assert!(refused("Begin the **fox-loop** at once"));
    assert!(refused("Never begin the fox loop"), "written is written");
    assert!(!refused("Foxes loop. The fox loops."));
}

#[test]
fn a_move_told_in_words_is_a_move() {
    let out = never_out(FOX, "", "");
    let refused = |says: &Says, text: &str| forms::refuses(says, &words(text, &[]));
    for told in
        ["Side out 2 Lantern Fox.", "Going second, side out all copies of Lantern Fox", "Side both Lantern Fox out"]
    {
        assert!(refused(&out, told), "{told}");
    }
    for left in [
        "Never side out Lantern Fox.",
        "Don't side out Lantern Fox.",
        "Side out Quiet Reed for Lantern Fox.",
        "Side in Lantern Fox.",
        "They side out Lantern Fox.",
        "Lantern Fox is good.",
    ] {
        assert!(!refused(&out, left), "{left}");
    }
    let into = Says { form: rule::MOVE.into(), into: names(&[FOX]), ..Says::default() };
    assert!(refused(&into, "Side in 3x Lantern Fox") && !refused(&into, "Side out Lantern Fox"));
    assert!(!refused(&Says { form: "a_later_form".into(), ..out }, "Side out Lantern Fox"));
}

#[test]
fn a_draft_is_held_to_what_is_real() {
    let says =
        filled(r#"{"form":"never_move","out":["lantern fox"],"against":"MARSH","going":"Second"}"#).expect("real");
    assert_eq!((says.out.clone(), says.against.as_str(), says.against_id.as_str()), (names(&[FOX]), "Marsh", "w-1"));
    assert_eq!(forms::sentence(&says), "Never side out Lantern Fox against Marsh, going second.");
    let wrong = [
        (r#"{"form":"be_better"}"#, "one of these forms"),
        (r#"{"form":"never_move"}"#, "which card"),
        (r#"{"form":"never_move","out":["Lantern Wolf"]}"#, "no card is called \u{201c}Lantern Wolf\u{201d}"),
        (r#"{"form":"never_move","out":["Fox"],"against":"Tower"}"#, "no deck is called \u{201c}Tower\u{201d}"),
        (r#"{"form":"never_move","out":["Fox"],"going":"third"}"#, "no turn"),
        (r#"{"form":"not_true","cards":["Fox","Quiet Reed"],"words":"used twice"}"#, "one card"),
        (r#"{"form":"not_true","cards":["Fox"],"words":"twice"}"#, "too few"),
        (
            r#"{"form":"not_true","cards":["Fox"],"words":"used twice","quote":"Use this effect twice"}"#,
            "letter for letter",
        ),
        (r#"{"form":"needs_proof"}"#, "the card or cards"),
        (r#"{"form":"needs_proof","cards":["Fox"],"proof":"a hunch"}"#, "the proof it needs"),
        (r#"{"form":"never_words","words":"a"}"#, "too few"),
        (
            r#"{"form":"never_words","words":"one two three four five six seven eight nine ten eleven twelve more"}"#,
            "at most",
        ),
        (r#"{"form":"not_source"}"#, "too few"),
    ];
    for (draft, says) in wrong {
        let why = filled(draft).expect_err(draft);
        assert!(why.contains(says), "{draft}: {why}");
    }
    let none = forms::fill(&object(r#"{"form":"never_words","words":"the loop"}"#), &CardIndex::empty(), &|_| None);
    assert!(none.expect_err("no cards").contains("try again in a moment"));
}

#[test]
fn each_form_says_itself_in_a_sentence() {
    let of = |draft: &str| forms::sentence(&filled(draft).expect(draft));
    let said = [
        (r#"{"form":"never_move","in":["Fox","Quiet Reed"]}"#, "Never side in Fox and Quiet Reed together."),
        (
            r#"{"form":"not_true","cards":["Fox"],"words":"used twice","quote":"once per turn"}"#,
            "Not true of Fox: \u{201c}used twice\u{201d}. Its text says: \u{201c}once per turn\u{201d}.",
        ),
        (
            r#"{"form":"needs_proof","cards":["Fox","Quiet Reed"],"words":"chain","proof":"ruling"}"#,
            "What is said of Fox and Quiet Reed together (chain) needs a ruling behind it.",
        ),
        (
            r#"{"form":"needs_proof","cards":["Fox"]}"#,
            "What is said of Fox needs a ruling or a run of the engine behind it.",
        ),
        (
            r#"{"form":"not_source","words":"general knowledge","theirs":true}"#,
            "\u{201c}general knowledge\u{201d} is no source for what an opponent plays.",
        ),
        (r#"{"form":"never_words","words":"fox loop"}"#, "Never write \u{201c}fox loop\u{201d}."),
    ];
    for (draft, sentence) in said {
        assert_eq!(of(draft), sentence);
    }
    assert_eq!(rule::FORMS.len(), 5);
}

#[test]
fn only_what_a_cards_text_says_is_of_every_deck_by_itself() {
    let index = cards();
    let of = |draft: &str, person| {
        let says = filled(draft).expect(draft);
        forms::home(&says, &index, "deck-1", person).to_string()
    };
    let quoted = r#"{"form":"not_true","cards":["Fox"],"words":"used twice","quote":"once per turn"}"#;
    assert_eq!(of(quoted, false), rule::EVERY);
    assert_eq!(
        of(&quoted.replace(r#","quote":"once per turn""#, ""), false),
        "deck-1",
        "with nothing quoted it is a word"
    );
    assert_eq!(of(&quoted.replace('}', r#","against":"Marsh"}"#), false), "deck-1");
    let words = r#"{"form":"never_words","words":"fox loop"}"#;
    assert_eq!([of(words, false), of(words, true)], ["deck-1", rule::EVERY]);
}

// ---- kept and joined -------------------------------------------------------------------------------------------------------

/// What a later version adds is handed on, a rule of a form it adds refuses nothing here, and a file that does not read is not none.
#[test]
fn what_this_version_does_not_know_is_kept_as_it_is() {
    let later = r#"{"laterThing":[1],"rules":{"rule-x":{"says":{"form":"later_form","deep":{"a":1}},"from":"person","extra":"kept"},
        "rule-y":{"says":"another shape"}},"reminders":{}}"#;
    let mut rules = rule::read(Some(later)).expect("it reads");
    assert_eq!((rules.rules.len(), rules.unknown()), (1, 2));
    assert_eq!(standing::stands(&rules.rules[0].1, &Held::default(), &cards()), Standing::Unknown);
    let mut r = rules.rules[0].1.clone();
    standing::hand(&mut r, rule::OFF, 9);
    rules.put("rule-x", r);
    made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, plan("Marsh", "", &[FOX], &[KITE]), &Held::default());
    let written = rule::write(&rules).expect("written");
    for kept in [
        r#""laterThing":[1]"#,
        r#""deep":{"a":1}"#,
        r#""extra":"kept""#,
        r#""says":"another shape""#,
        r#""hand":"off""#,
    ] {
        assert!(written.contains(kept), "{kept} in {written}");
    }
    let back = rule::read(Some(&written)).expect("it reads");
    let ids = |r: &Rules| r.rules.iter().map(|(id, _)| id.clone()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!((ids(&back), back.unknown()), (ids(&rules), 2));
    assert!(rules.rules.iter().all(|(id, r)| back.rule(id) == Some(r)));
    assert_eq!(rule::write(&back).expect("written"), written);
    for torn in ["[]", "{\"rules\":", "{\"rules\":[]}", "words"] {
        assert!(rule::read(Some(torn)).is_none(), "{torn}");
    }
    assert_eq!(rule::read(None), Some(Rules::default()));
    assert_eq!(rule::path("deck/1"), format!("rules/{}.json", neue_core::ai::memory::ai_memory::safe_id("deck/1")));
}

/// Two devices that each did something to the same rules come to one file, whichever joins them, and joining again changes nothing.
#[test]
fn two_devices_come_to_one_file_with_everything_either_did() {
    let held = Held::default();
    let mut both = Rules::default();
    let wrong = || plan("Marsh", "", &[FOX], &[KITE]);
    let (id, _) = made(&mut both, &never_out(FOX, "", ""), rule::AI, wrong(), &held);
    let mut desk = both.clone();
    let mut r = desk.rule(&id).expect("it").clone();
    standing::yes(&mut r, 200);
    r.refuse(false, "siding", "one", true, 210);
    r.refuse(false, "siding", "one", true, 211);
    desk.put(&id, r);
    desk.remind("Read the field first", "order", false, 220);
    let mut phone = both.clone();
    let mut r = phone.rule(&id).expect("it").clone();
    standing::hand(&mut r, rule::OFF, 300);
    r.refuse(false, "siding", "one", true, 205);
    r.refuse(false, "guide:c1", "two", true, 206);
    r.mistakes.push(mistake(plan("Tower", "", &[FOX], &[REED]), "again", 207));
    phone.put(&id, r);
    let (other, _) = made(&mut phone, &never_out(REED, "", ""), rule::PERSON, plan("", "", &[REED], &[KITE]), &held);
    let [desk, phone] = [desk, phone].map(|r| rule::write(&r).expect("written"));
    let one = rule::merge(&desk, &phone).expect("joined");
    assert_eq!(rule::merge(&phone, &desk).as_deref(), Some(one.as_str()), "the same on both");
    for with in [&desk, &phone, &one] {
        assert_eq!(rule::merge(&one, with).as_deref(), Some(one.as_str()), "and nothing more to join");
    }
    let of = rule::read(Some(&one)).expect("it reads");
    let r = of.rule(&id).expect("it");
    assert_eq!((r.yes, r.hand.as_str(), r.mistakes.len(), r.times()), (200, rule::OFF, 2, 3));
    assert!(of.rule(&other).is_some() && of.reminders.len() == 1);
    assert_eq!(rule::merge(&desk, "torn"), None);
    assert_eq!(sync_rule("ai/rules/deck-1.json"), ConflictRule::Rules);
}

/// A rule one side has in a shape this version cannot read is a later version's: it stands whole, and no half of the other's.
#[test]
fn a_join_leaves_what_it_cannot_read() {
    let mut rules = Rules::default();
    let (id, _) =
        made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, plan("", "", &[FOX], &[KITE]), &Held::default());
    rules.remind("Read the field first", "order", true, 1);
    let told = rules.reminders[0].0.clone();
    let ours = rule::write(&rules).expect("written");
    let later = format!(r#"{{"reminders":{{"{told}":["later"]}},"rules":{{"{id}":{{"says":["a later shape"]}}}}}}"#);
    let one = rule::merge(&ours, &later).expect("joined");
    assert_eq!(one, later, "as it is there");
    assert_eq!(rule::merge(&later, &ours).as_deref(), Some(one.as_str()));
    let other = later.replace("a later shape", "another");
    assert_eq!(rule::merge(&later, &other), rule::merge(&other, &later));
}

/// Two devices that made the same rule by themselves have one, made when the first of them made it.
#[test]
fn the_same_rule_made_twice_apart_is_one() {
    let at = |when: i64| {
        let (mut rules, wrong) = (Rules::default(), mistake(plan("", "", &[FOX], &[KITE]), "", when));
        standing::make(&mut rules, never_out(FOX, "", ""), rule::PERSON, wrong, &Held::default(), &cards())
            .expect("made");
        rule::write(&rules).expect("written")
    };
    for (a, b) in [(90, 100), (100, 90)] {
        let one = rule::read(rule::merge(&at(a), &at(b)).as_deref()).expect("it reads");
        let [(_, r)] = one.rules.as_slice() else { panic!("{one:?}") };
        assert_eq!((r.made, r.mistakes.iter().map(|m| m.when).collect()), (90, vec![90, 100]));
    }
}

/// A file another device sent is no authority: what is in it is tested here before it counts.
#[test]
fn a_rule_that_came_by_sync_is_tested_here() {
    let says = never_out(FOX, "", "");
    let sent = Rule {
        says,
        from: rule::PERSON.into(),
        mistakes: vec![mistake(plan("", "", &[REED], &[KITE]), "", 1)],
        ..Rule::default()
    };
    let Standing::Waits { why, yes: false } = standing::stands(&sent, &Held::default(), &cards()) else {
        panic!("it counts")
    };
    assert_eq!(why, "it does not refuse the mistake it came from");
}

/// A plan in a matchup's lines is for the turn its line says, or else for the entry's.
#[test]
fn a_matchups_plan_is_of_the_turn_it_says() {
    let of = |body: &str| {
        let p = Play { body: body.into(), going: Going::Second, ..Play::new("m-1", Kind::Matchup, "Marsh") };
        claim::of_play(&p, false).plans.into_iter().map(|p| p.going).collect::<Vec<_>>()
    };
    assert_eq!(of("Going first, out: 1 Lantern Fox\nGoing first, in: 1 Quiet Reed"), [claim::FIRST]);
    assert_eq!(of("Out: 1 Lantern Fox\nIn: 1 Quiet Reed"), [claim::SECOND]);
}

#[test]
fn only_so_many_refusals_are_kept_and_all_are_counted() {
    let mut r = Rule::default();
    for i in 0..50 {
        r.refuse(false, "siding", &format!("plan {i}"), true, i);
    }
    assert_eq!((r.refused.0.len(), r.times()), (rule::REFUSALS, 50));
    assert_eq!(r.refused.0[0].1.held, "plan 20", "the newest");
}

#[test]
fn a_mistake_that_fits_no_form_is_a_reminder_and_three_of_a_sort_want_one() {
    let mut rules = Rules::default();
    rules.remind(" Read the field first. ", "Order", false, 1);
    rules.remind("read the field first", "order", true, 2);
    assert_eq!((rules.reminders.len(), rules.reminders[0].1.person, rules.reminders[0].1.when), (1, true, 1));
    rules.remind("Count the lanterns before the kites", "order", false, 3);
    assert!(rules.forms_wanting().is_empty());
    rules.remind("Begin with the plan", "ORDER", false, 4);
    assert_eq!(rules.forms_wanting(), [("order".to_string(), 3)]);
    rules.reminders[0].1.gone = 5;
    assert!(rules.forms_wanting().is_empty());
    rules.remind("Read the field first", "order", false, 6);
    assert_eq!(rules.reminders[0].1.gone, 5, "taken away, it comes back by the person's word alone");
    rules.remind("Read the field first", "order", true, 7);
    assert_eq!((rules.reminders[0].1.gone, rules.reminders[0].1.when), (0, 7));
    assert!(
        standing::judge(&rules, &Held::default(), &cards(), &words("Read the field first", &[])).refused.is_empty()
    );
}

#[test]
fn whoever_writes_is_told_the_rules_that_count_and_no_other() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let brief = |rules: &Rules, most| standing::brief(rules, &held, &index, most);
    assert_eq!(brief(&rules, 9), "");
    made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, plan("", "", &[FOX], &[KITE]), &held);
    let (hit, _) = made(&mut rules, &never_out(REED, "", ""), rule::PERSON, plan("", "", &[REED], &[KITE]), &held);
    made(&mut rules, &never_out(KITE, "", ""), rule::AI, plan("", "", &[KITE], &[REED]), &held);
    let mut r = rules.rule(&hit).expect("it").clone();
    r.refuse(false, "siding", "a plan", true, 200);
    rules.put(&hit, r);
    rules.remind("Read the field first", "order", true, 7);
    assert_eq!(
        brief(&rules, 1),
        "Rules of this deck. Code refuses what breaks one, so do not write it:\n- Never side out Quiet Reed.\n(1 more: what \
         breaks one of them is refused with the rule's words.)\nMistakes made before, which no code can catch. Keep them in \
         mind:\n- Read the field first"
    );
    assert!(!brief(&rules, 9).contains(KITE), "what only watches is not told as a rule");
}

#[test]
fn a_turn_is_written_one_way() {
    assert_eq!([Some(Turn::First), Some(Turn::Second), None].map(claim::turn), [claim::FIRST, claim::SECOND, ""]);
}
