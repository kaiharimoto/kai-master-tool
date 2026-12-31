//! A rule for every mistake Ai makes (`ai/lint/`): made, tested, counted, stopped, kept and joined. Every card and word is made up.

use neue_core::ai::ai_tools;
use neue_core::ai::check::fact_check::{self, Claim as Claimed, Verdict};
use neue_core::ai::lint::claim::{self, Claim, Move};
use neue_core::ai::lint::forms;
use neue_core::ai::lint::notice;
use neue_core::ai::lint::rule::{self, Mistake, Rule, Rules, Says};
use neue_core::ai::lint::standing::{self, Held, Kept, Made, Standing};
use neue_core::ai::playbook::playbook::{Check, Going, Kind, Play, Source, Step, line_print};
use neue_core::ai::web::untrusted;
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
    CardIndex::build([(0, FOX), (1, REED), (2, KITE), (3, "Fox"), (4, "Fox Den"), (5, "Kite No. 5")].map(card).to_vec())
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
    Kept { name: name.into(), claim, place: String::new(), when, spoken: false }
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
        refused(&claim::of_play(&entry("marsh", body), &[])).len(),
        1,
        "however many copies, and what else goes"
    );
    // Another matchup, the other turn, or half of the move.
    for left in [
        claim::of_play(&entry("Tower", body), &[]),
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
    let body = "It opens the turn.".to_string();
    let mut line = Play { steps: steps.to_vec(), body, ..Play::new("line-1", Kind::Line, "The lantern loop") };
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
    assert!(claim::of_play(&line, &[]).ran.is_empty());
    line.check = Some(run(&line));
    let claim = claim::of_play(&line, &[]);
    assert_eq!(claim.ran, ["Lantern Fox: Normal Summon it"], "what its run read");
    let held = Held { proved: vec![kept("line-1, The lantern loop", claim, 5)], said: Vec::new() };
    let mut rules = Rules::default();
    let wrong = || words("Take Lantern Fox and normal summon it.", &[]);
    let says =
        Says { form: rule::UNTRUE.into(), cards: names(&[FOX]), words: "normal summon".into(), ..Says::default() };
    let (id, how) = made(&mut rules, &says, rule::PERSON, wrong(), &held);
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
    assert!(standing::judge(&rules, &held, &index, &wrong()).refused.is_empty());
    // What a run proves is what the cards did, and never how it is told: a rule about words counts beside it.
    let says = Says { form: rule::WORDS.into(), words: "lantern loop".into(), ..Says::default() };
    let told = words("Learn the lantern loop.", &[]);
    assert_eq!(made(&mut rules, &says, rule::PERSON, told, &held).1, Standing::Counts);
}

/// Something that comes with its proof is let through, and the rule that would refuse it is told to stop; how it is worded is not
/// proved with it.
#[test]
fn a_proof_that_comes_with_a_claim_outdoes_the_rule() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let chain = words("Chain Lantern Fox to Quiet Reed.", &[]);
    let phrase = "chain lantern fox to quiet reed";
    let says = Says { form: rule::UNTRUE.into(), cards: names(&[FOX]), words: phrase.into(), ..Says::default() };
    let (id, _) = made(&mut rules, &says, rule::PERSON, chain.clone(), &held);
    let proved = Claim { ran: chain.texts.clone(), ..chain };
    let judged = standing::judge(&rules, &held, &index, &proved);
    assert_eq!((judged.refused.len(), judged.outdone), (0, vec![id]));
    let says = Says { form: rule::WORDS.into(), words: "chain lantern".into(), ..Says::default() };
    let (id, _) = made(&mut rules, &says, rule::PERSON, proved.clone(), &held);
    assert_eq!(standing::judge(&rules, &held, &index, &proved).refused[0].0, id);
    assert!(!standing::right(&mut rules, &proved, ("a run", true), &index, 300).contains(&id), "nor does it stop one");
    assert!(
        standing::right(&mut rules, &proved, ("you kept it", false), &index, 301).contains(&id),
        "but the person's Keep does"
    );
}

/// What the person says in a conversation stops a rule it goes against. A question does not, nor how they talk, nor what they said
/// before they made it.
#[test]
fn what_the_person_says_against_a_rule_stops_it() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let (id, _) = made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, plan("", "", &[FOX], &[KITE]), &held);
    let says = Says { form: rule::WORDS.into(), words: "the loop".into(), ..Says::default() };
    let (talk, _) = made(&mut rules, &says, rule::PERSON, words("the loop", &[]), &held);
    let how = |rules: &Rules, id: &str| standing::stands(rules.rule(id).expect("it"), &held, &index);
    standing::heard(&mut rules, "Side out Lantern Fox now.", &index, 100);
    for (words, when) in
        [("Do we side out Lantern Fox?", 200), ("Never side out Lantern Fox!", 201), ("Run the loop.", 202)]
    {
        standing::heard(&mut rules, words, &index, when);
    }
    assert_eq!([how(&rules, &id), how(&rules, &talk)], [Standing::Counts, Standing::Counts]);
    standing::heard(&mut rules, "They are slow? Then side out Lantern Fox.", &index, 300);
    assert_eq!(
        how(&rules, &id),
        Standing::Stopped("you said: \u{201c}They are slow? Then side out Lantern Fox.\u{201d}".into())
    );
    let mut r = rules.rule(&id).expect("it").clone();
    standing::yes(&mut r, 400);
    rules.put(&id, r);
    standing::heard(&mut rules, "Side out Lantern Fox.", &index, 300);
    assert_eq!(how(&rules, &id), Standing::Counts, "the same words read again are not newer than their yes");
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
    let not = words("Going second they have no answer. Side out Lantern Fox.", &[]);
    let held = Held { proved: Vec::new(), said: vec![kept("seminar:s-1@02:10", not, 110)] };
    let (id, how) = made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, plan("Marsh", "", &[FOX], &[KITE]), &held);
    let Standing::Waits { why, yes: true } = how else { panic!("{how:?}") };
    assert_eq!(why, "it would refuse what you said yourself: seminar:s-1@02:10");
    let mut r = rules.rule(&id).expect("it").clone();
    standing::yes(&mut r, 120);
    assert_eq!(standing::stands(&r, &held, &index), Standing::Counts, "a yes since is their newer word");
    let later = Held { said: vec![kept("later", held.said[0].claim.clone(), 121)], ..Held::default() };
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
        standing::make(&mut rules, again.clone(), rule::PERSON, second(when), &held, &index).expect("again");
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
    assert!(
        standing::right(&mut rules, &plan("", "", &[KITE], &[FOX]), ("kept", false), &index, 200).is_empty(),
        "another move"
    );
    assert_eq!(
        standing::right(&mut rules, &wrong, ("you kept what it refused", false), &index, 200),
        std::slice::from_ref(&id)
    );
    assert_eq!(how(&rules), Standing::Stopped("you kept what it refused".into()));
    assert!(standing::judge(&rules, &held, &index, &wrong).refused.is_empty());
    let mut r = rules.rule(&id).expect("it").clone();
    standing::yes(&mut r, 201);
    rules.put(&id, r);
    assert_eq!(how(&rules), Standing::Counts, "their yes since");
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
    let refused = |text: &str, about: &[&str]| forms::refuses(&says, &words(text, about), &cards());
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
        words: "chain target".into(),
        proof: proof.into(),
        ..Says::default()
    };
    let said = words("Activate Lantern Fox and target Quiet Reed with it.", &[]);
    let (ruled, ran) =
        (Claim { ruled: names(&[FOX, REED]), ..said.clone() }, Claim { ran: said.texts.clone(), ..said.clone() });
    let refused = |proof: &str| [&said, &ruled, &ran].map(|c| forms::refuses(&says(proof), c, &cards()));
    assert_eq!(refused(forms::RULING), [true, false, true]);
    assert_eq!(refused(forms::ENGINE), [true, true, false]);
    assert_eq!(refused(""), [true, false, false]);
    let one = says("");
    assert!(
        !forms::refuses(&one, &words("Lantern Fox and Quiet Reed open together.", &[]), &cards()),
        "nothing of a chain"
    );
    assert!(
        !forms::refuses(&one, &words("Chain Lantern Fox. Quiet Reed waits.", &[]), &cards()),
        "not of the two together"
    );
    assert!(
        forms::refuses(&one, &words("Chain the one to the other.", &[REED, FOX]), &cards()),
        "an entry about these two alone"
    );
    assert!(!forms::refuses(&one, &words("Chain the one to the other.", &[REED, FOX, KITE]), &cards()));
}

#[test]
fn what_is_no_source_is_refused_where_nothing_else_is_named() {
    let says = Says { form: rule::SOURCE.into(), words: "common sense".into(), theirs: true, ..Says::default() };
    let entry = |kind: Kind, refs: &[&str]| {
        let sources = refs.iter().map(|r| Source { ref_: (*r).into(), note: String::new() }).collect();
        claim::of_play(&Play { sources, ..Play::new("x-1", kind, "Marsh") }, &[])
    };
    let refused = |c: &Claim| forms::refuses(&says, c, &cards());
    assert!(refused(&entry(Kind::Matchup, &["Common sense, 2026"])));
    assert!(!refused(&entry(Kind::Matchup, &["common sense", "a replay"])), "it names another");
    assert!(!refused(&entry(Kind::Matchup, &[])), "none is for another check");
    assert!(!refused(&entry(Kind::Principle, &["common sense"])), "nothing of an opponent");
    assert!(forms::refuses(
        &Says { theirs: false, ..says.clone() },
        &entry(Kind::Principle, &["common sense"]),
        &cards()
    ));
}

#[test]
fn words_never_to_be_written_are_found_whole() {
    let says = Says { form: rule::WORDS.into(), words: "Fox loop".into(), ..Says::default() };
    let refused = |text: &str| forms::refuses(&says, &words(text, &[]), &cards());
    assert!(refused("Begin the **fox-loop** at once"));
    assert!(refused("Never begin the fox loop"), "written is written");
    assert!(!refused("Foxes loop. The fox loops."));
}

#[test]
fn a_move_told_in_words_is_a_move() {
    let out = never_out(FOX, "", "");
    let refused = |says: &Says, text: &str| forms::refuses(says, &words(text, &[]), &cards());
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
        "Your opponents often side out Lantern Fox.",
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
    let file = neue_core::ai::memory::ai_memory::safe_id("deck/1");
    assert_eq!((rule::path("deck/1"), rule::FOLDER), (format!("rules/{file}.json"), "rules"));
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
    let one = rule::merge(None, &desk, &phone).expect("joined");
    assert_eq!(rule::merge(None, &phone, &desk).as_deref(), Some(one.as_str()), "the same on both");
    for with in [&desk, &phone, &one] {
        assert_eq!(rule::merge(None, &one, with).as_deref(), Some(one.as_str()), "and nothing more to join");
    }
    let of = rule::read(Some(&one)).expect("it reads");
    let r = of.rule(&id).expect("it");
    assert_eq!((r.yes, r.hand.as_str(), r.mistakes.len(), r.times()), (200, rule::OFF, 2, 3));
    assert!(of.rule(&other).is_some() && of.reminders.len() == 1);
    assert_eq!(rule::merge(None, &desk, "torn"), None);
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
    let one = rule::merge(None, &ours, &later).expect("joined");
    assert_eq!(one, later, "as it is there");
    assert_eq!(rule::merge(None, &later, &ours).as_deref(), Some(one.as_str()));
    // What neither can read is the side's that changed it.
    let extra = |v: &str| format!(r#"{{"later":"{v}","reminders":{{}},"rules":{{}}}}"#);
    for (mine, theirs) in [("was", "new"), ("new", "was")] {
        let (was, new) = (extra("was"), extra("new"));
        assert_eq!(rule::merge(Some(&was), &extra(mine), &extra(theirs)), Some(new));
    }
    let other = later.replace("a later shape", "another");
    assert_eq!(rule::merge(None, &later, &other), rule::merge(None, &other, &later));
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
        let one = rule::read(rule::merge(None, &at(a), &at(b)).as_deref()).expect("it reads");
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
        claim::of_play(&p, &[]).plans.into_iter().map(|p| p.going).collect::<Vec<_>>()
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
fn what_is_asked_is_not_said() {
    let of = |text: &str| claim::of_speech(text).texts.concat();
    assert_eq!(of("Side it out. Do we? Yes; always!"), "Side it out. Yes; always!");
    assert!(claim::of_speech("Do we side it out?").texts.is_empty());
}

#[test]
fn a_turn_is_written_one_way() {
    assert_eq!([Some(Turn::First), Some(Turn::Second), None].map(claim::turn), [claim::FIRST, claim::SECOND, ""]);
}

// ---- critic A's first reading ------------------------------------------------------------------------------------------------

/// A line as a run proved it: the first step's action is what it ran, and `why` is told beside it.
fn run_line(action: &str, why: &str) -> Play {
    let step = Step { card: FOX.into(), action: action.into(), result: String::new() };
    let mut p = Play { steps: vec![step], why: why.into(), ..Play::new("line-1", Kind::Line, "The lantern loop") };
    p.check = Some(Check {
        tool: "engine".into(),
        at: 5,
        seed: None,
        note: String::new(),
        entry: line_print(&p),
        deck: String::new(),
        library: String::new(),
        first: None,
        cards: Vec::new(),
    });
    p
}

fn twice(card: &str) -> Says {
    Says { form: rule::UNTRUE.into(), cards: names(&[card]), words: "can be used twice".into(), ..Says::default() }
}

fn summoned(card: &str) -> Says {
    Says { form: rule::UNTRUE.into(), cards: names(&[card]), words: "normal summon".into(), ..Says::default() }
}

/// A run proves the moves it ran. What is told beside them is the writer's, and a rule refuses it there as anywhere.
#[test]
fn a_run_proves_what_it_ran_and_no_word_beside_it() {
    const WRONG: &str = "Lantern Fox can be used twice";
    let index = cards();
    let beside = claim::of_play(&run_line("Normal Summon it", WRONG), &[]);
    let held = Held { proved: vec![kept("line-1", beside.clone(), 5)], said: Vec::new() };
    let mut rules = Rules::default();
    let (id, how) = made(&mut rules, &twice(FOX), rule::PERSON, beside.clone(), &held);
    assert_eq!(how, Standing::Counts, "its run says nothing of this");
    let judged = standing::judge(&rules, &held, &index, &beside);
    assert_eq!((judged.refused.len(), judged.outdone.len()), (1, 0));
    assert!(standing::right(&mut rules, &beside, ("a run", true), &index, 300).is_empty(), "nor does it stop it");
    // Every field a run is not held to, each by itself.
    let of = |change: &dyn Fn(&mut Play)| {
        let mut p = run_line("Normal Summon it", "");
        change(&mut p);
        assert!(p.checked(), "still the same line");
        standing::judge(&rules, &held, &index, &claim::of_play(&p, &[]))
    };
    let changes: [&dyn Fn(&mut Play); 7] = [
        &|p| p.title = WRONG.into(),
        &|p| p.body = WRONG.into(),
        &|p| p.why = WRONG.into(),
        &|p| p.situation = WRONG.into(),
        &|p| p.steps[0].result = WRONG.into(),
        &|p| p.through = names(&[WRONG]),
        &|p| p.weak_to = names(&[WRONG]),
    ];
    for (i, change) in changes.iter().enumerate() {
        assert_eq!(of(*change).refused.len(), 1, "{i}");
    }
    // Nor what is written into the very fields its print holds to: the run read one verb of an action, and the cards and places of a board.
    let stuffed: [&dyn Fn(&mut Play); 4] = [
        &|p| p.steps[0].action = format!("Normal Summon it. {WRONG}"),
        &|p| p.steps[0].action = WRONG.into(),
        &|p| p.end_board = format!("Lantern Fox on the field. {WRONG}"),
        &|p| (p.kind, p.choice) = (Kind::Decision, WRONG.into()),
    ];
    for (i, change) in stuffed.iter().enumerate() {
        let mut p = run_line("Normal Summon it", "");
        change(&mut p);
        let (claim, held) = (claim::of_run(&p, &[], true), |claim: &Claim| Held {
            proved: vec![kept("line-1", claim.clone(), 5)],
            said: Vec::new(),
        });
        let held = held(&claim);
        let judged = standing::judge(&rules, &held, &index, &claim);
        assert_eq!((judged.refused.len(), judged.outdone.len()), (1, 0), "{i}");
        assert_eq!(standing::stands(rules.rule(&id).expect("it"), &held, &index), Standing::Counts, "kept, {i}");
        assert!(
            claim.ran.iter().all(|t| t.starts_with("Lantern Fox: Normal Summon") && !t.contains("twice")),
            "{i}: {:?}",
            claim.ran
        );
    }
    // What it did run outdoes a rule against it, whatever stands beside it.
    let says = summoned(FOX);
    let (id, _) = made(&mut rules, &says, rule::PERSON, words("Lantern Fox: normal summon it", &[]), &Held::default());
    for p in [run_line("Normal Summon it", ""), run_line("Normal Summon it", "Lantern Fox opens")] {
        let judged = standing::judge(&rules, &Held::default(), &index, &claim::of_play(&p, &[]));
        assert_eq!((judged.refused.len(), judged.outdone), (0, vec![id.clone()]));
    }
    let shown = Claim { plans: vec![Move::default()], ..claim::of_run(&run_line("Set it", ""), &[], true) }.proved();
    assert_eq!((shown.texts, shown.plans.len(), shown.sources.len()), (names(&["Lantern Fox: Set it"]), 0, 0));
}

/// A claim that wants a proof or a better source is not excused by a run of other moves.
#[test]
fn a_run_of_other_moves_excuses_nothing() {
    let index = cards();
    let needs = |proof: &str| Says {
        form: rule::PROOF.into(),
        cards: names(&[FOX]),
        words: "summon".into(),
        proof: proof.into(),
        ..Says::default()
    };
    let refused = |s: &Says, p: &Play, ruled: bool| {
        let ruled = if ruled { p.all_cards() } else { Vec::new() };
        forms::refuses(s, &claim::of_play(p, &ruled), &index)
    };
    let (beside, shown) = (run_line("Normal Summon it", "It can summon again"), run_line("Normal Summon it", ""));
    for proof in ["", forms::ENGINE] {
        assert!(refused(&needs(proof), &beside, false), "{proof}");
        assert!(!refused(&needs(proof), &shown, false), "{proof}");
    }
    assert!(refused(&needs(forms::RULING), &shown, false) && !refused(&needs(forms::RULING), &beside, true));
    let source = Says { form: rule::SOURCE.into(), words: "common sense".into(), ..Says::default() };
    let from = |p: Play| Play { sources: vec![Source { ref_: "common sense".into(), note: String::new() }], ..p };
    assert!(refused(&source, &from(beside), false));
    assert!(!refused(&source, &from(shown), false), "it shows all that it says");
    assert!(
        refused(&source, &from(run_line("Normal Summon it, since they never answer", "")), false),
        "and here it tells more"
    );
}

/// At each place the longest card's name is read, and where a sentence names another card it is in doubt whose claim it is.
#[test]
fn a_cards_name_inside_another_is_not_that_card() {
    let index = cards();
    let refused = |s: &Says, text: &str| forms::refuses(s, &words(text, &[]), &index);
    let (fox, out) = (twice("Fox"), never_out("Fox", "", ""));
    assert!(refused(&fox, "Fox can be used twice") && refused(&out, "Side out Fox"));
    assert!(!refused(&fox, "Lantern Fox can be used twice") && !refused(&fox, "Fox Den can be used twice"));
    assert!(!refused(&out, "Side out Fox Den") && !refused(&out, "Side out Lantern Fox"));
    let about = words("Fox Den can be used twice", &["Fox"]);
    assert!(!forms::refuses(&fox, &about, &index), "nor where the entry is about the one");
    assert!(!refused(&twice(FOX), "Quiet Reed can be used twice while Lantern Fox is on the field"));
    assert!(refused(&twice(FOX), "Lantern Fox can be used twice while a fox is on the field"), "a word is no card");
    // A full stop in a name ends no sentence.
    let kite = Says { words: "is used twice".into(), ..twice("Kite No. 5") };
    assert!(refused(&kite, "Kite No. 5 is used twice"));
    let needs = |c: &[&str]| Says { form: rule::PROOF.into(), cards: names(c), ..Says::default() };
    assert!(!refused(&needs(&["Fox"]), "Lantern Fox opens") && refused(&needs(&["Fox"]), "Fox opens"));
    assert!(!refused(&needs(&["Fox"]), "Quiet Reed waits for Fox"), "whose claim it is is in doubt");
    let never = Says { form: rule::WORDS.into(), words: "lantern".into(), ..Says::default() };
    assert!(!refused(&never, "Open Lantern Fox") && refused(&never, "Light the lantern"), "a printed name stands");
}

/// A proof stops a rule while it stands. When it is gone, so is the stop, and a word of the person's under it is still there.
#[test]
fn a_proof_taken_away_lets_the_rule_go_on() {
    let (index, mut rules) = (cards(), Rules::default());
    let shown = claim::of_play(&run_line("Normal Summon it", ""), &[]);
    let held = Held { proved: vec![kept("line-1", shown.clone(), 5)], said: Vec::new() };
    let (none, kept_it) = (Held::default(), words("Take Lantern Fox and normal summon it.", &[]));
    let (id, how) =
        made(&mut rules, &summoned(FOX), rule::PERSON, words("Take Lantern Fox and normal summon it.", &[]), &none);
    assert_eq!(how, Standing::Counts);
    assert_eq!(standing::right(&mut rules, &shown, ("a run proves it", true), &index, 200), std::slice::from_ref(&id));
    let how = |rules: &Rules, held: &Held| standing::stands(rules.rule(&id).expect("it"), held, &index);
    assert_eq!(how(&rules, &held), Standing::Stopped("a run proves it: line-1".into()));
    assert_eq!(how(&rules, &none), Standing::Counts, "with nobody's yes since, once the proof is gone");
    let mut r = rules.rule(&id).expect("it").clone();
    standing::yes(&mut r, 300);
    rules.put(&id, r);
    assert!(matches!(how(&rules, &held), Standing::Stopped(_)), "no yes outweighs it");
    assert_eq!(how(&rules, &none), Standing::Counts, "the line was edited, or its run found wrong");
    let wrong = mistake(words("Take Lantern Fox and normal summon it.", &[]), "", 301);
    standing::make(&mut rules, summoned(FOX), rule::PERSON, wrong, &none, &index).expect("made again");
    assert_eq!(how(&rules, &none), Standing::Counts);
    // The person's own word is written over the proof's, and never the proof's over it, here or in a join.
    let proof_only = rule::write(&rules).expect("written");
    standing::right(&mut rules, &kept_it, ("you kept it", false), &index, 400);
    let said = rule::write(&rules).expect("written");
    let id_of = standing::right(&mut rules, &shown, ("a run proves it", true), &index, 500);
    assert!(id_of.is_empty());
    let mut proved = rule::read(Some(&proof_only)).expect("it reads");
    standing::right(&mut proved, &shown, ("a later run", true), &index, 600);
    let one = rule::merge(None, &rule::write(&proved).expect("written"), &said).expect("joined");
    // It came later than the proof was written down, though they kept it before.
    standing::right(&mut proved, &kept_it, ("you kept it", false), &index, 400);
    for rules in [rules, proved, rule::read(Some(&one)).expect("it reads")] {
        let Standing::Stopped(why) = how(&rules, &none) else { panic!("it counts") };
        assert!(why.starts_with("you kept it"), "{why}");
    }
}

/// Said again with the card's text as it is now, a rule has the new quote, here and on the device that has the old one.
#[test]
fn said_again_a_rule_quotes_the_card_as_it_is_now() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let old = Says { quote: "Use this effect once.".into(), ..twice(FOX) };
    let new = Says { quote: "You can only use this effect once per turn.".into(), ..twice(FOX) };
    let wrong = || words("Lantern Fox can be used twice.", &[]);
    let (id, how) = made(&mut rules, &old, rule::PERSON, wrong(), &held);
    assert!(matches!(how, Standing::Waits { yes: false, .. }));
    let was = rule::write(&rules).expect("written");
    standing::make(&mut rules, new, rule::PERSON, mistake(wrong(), "", 200), &held, &index).expect("again");
    let how = |rules: &Rules| standing::stands(rules.rule(&id).expect("it"), &held, &index);
    assert_eq!(how(&rules), Standing::Counts);
    let now = rule::write(&rules).expect("written");
    let one = rule::merge(None, &was, &now);
    assert_eq!(one, rule::merge(None, &now, &was));
    assert_eq!(how(&rule::read(one.as_deref()).expect("it reads")), Standing::Counts);
    // Said again with no quote, it keeps the one it has.
    standing::make(&mut rules, twice(FOX), rule::PERSON, mistake(wrong(), "", 300), &held, &index).expect("again");
    assert!(!rules.rule(&id).expect("it").says.quote.is_empty());
}

/// Joined over and over, two devices' counts do not grow.
#[test]
fn a_join_counts_nothing_twice() {
    let with = |from: i64, n: i64| {
        let mut rules = Rules::default();
        let (id, _) =
            made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, plan("", "", &[FOX], &[]), &Held::default());
        let mut r = rules.rule(&id).expect("it").clone();
        for i in 0..n {
            r.refuse(false, "siding", &format!("plan {}", from + i), true, 200 + from + 2 * i);
        }
        rules.put(&id, r);
        rule::write(&rules).expect("written")
    };
    let times = |text: &str| rule::read(Some(text)).expect("it reads").rules[0].1.times();
    for (a, b) in [(with(1, 30), with(100, 30)), (with(0, 50), with(101, 40)), (with(0, 10), with(101, 45))] {
        let one = rule::merge(None, &a, &b).expect("joined");
        assert_eq!(rule::merge(None, &b, &a).as_deref(), Some(one.as_str()));
        assert!(times(&one) >= times(&a).max(times(&b)) && times(&one) <= times(&a) + times(&b), "{}", times(&one));
        let mut again = one.clone();
        for with in [&a, &b, &one, &a] {
            again = rule::merge(None, &again, with).expect("joined");
        }
        assert_eq!(again, one, "and joined again it is the same");
    }
    assert_eq!(times(&rule::merge(None, &with(1, 30), &with(100, 30)).expect("joined")), 60);
}

/// What is said to be wrong is not said, however long the card's name between the two.
#[test]
fn what_is_taken_back_is_not_said() {
    let index = cards();
    let refused = |s: &Says, text: &str| forms::refuses(s, &words(text, &[]), &index);
    let out = never_out(FOX, "", "");
    for left in [
        "It is not true that Lantern Fox can be used twice.",
        "It isn't true that Lantern Fox can be used twice.",
        "That Lantern Fox can be used twice is wrong.",
        "Lantern Fox can be used twice: false.",
    ] {
        assert!(!refused(&twice(FOX), left), "{left}");
    }
    for left in [
        "Avoid siding out Lantern Fox.",
        "It is a mistake to side out Lantern Fox.",
        "Side in Paper Kite rather than side out Lantern Fox.",
        "Play it instead of siding out Lantern Fox.",
        "You won't side out Lantern Fox.",
        "Siding out Lantern Fox is a mistake.",
    ] {
        assert!(!refused(&out, left), "{left}");
    }
    for told in
        ["You can side out Lantern Fox.", "Side out Lantern Fox, not Quiet Reed.", "Siding out Lantern Fox is right."]
    {
        assert!(refused(&out, told), "{told}");
    }
}

/// Which cards a text names, as they are printed; and a plan of Ai's is known for Ai's while it stands as it was saved, on both devices.
#[test]
fn a_plan_ai_saved_is_known_until_it_is_changed() {
    let cards = cards();
    assert_eq!(forms::named("Hold Lantern Fox. fox and Fox Den, then Lantern Fox again.", &cards), [FOX, "Fox Den"]);
    let of = |going: &str, out: &[&str]| Move { going: going.into(), out: names(out), into: names(&[KITE]) };
    let mut rules = Rules::default();
    rules.wrote("m-1:second", &of(claim::SECOND, &[FOX, REED]), 5);
    assert!(rules.is_ais("m-1:second", &of(claim::SECOND, &[REED, FOX])), "in any order");
    for (place, plan) in [
        ("m-1:second", of(claim::SECOND, &[FOX])),
        ("m-1:second", of(claim::SECOND, &[FOX, FOX, REED])),
        ("m-1:second", of(claim::FIRST, &[FOX, REED])),
        ("m-2:second", of(claim::SECOND, &[FOX, REED])),
    ] {
        assert!(!rules.is_ais(place, &plan), "{place} {plan:?}");
    }
    assert_ne!(rule::plan_print(&of("", &[FOX])), rule::plan_print(&of("", &[REED])));
    let old = rule::write(&rules).expect("written");
    rules.wrote("m-1:second", &of(claim::SECOND, &[FOX]), 6);
    let new = rule::write(&rules).expect("written");
    let one = rule::merge(None, &old, &new);
    assert_eq!((one.as_deref(), rule::merge(None, &new, &old).as_deref()), (Some(new.as_str()), Some(new.as_str())));
    assert!(!rule::write(&Rules::default()).expect("written").contains("wrote"), "nothing where there is nothing");
}

// ---- drafted by Ai, and noticed by the app -----------------------------------------------------------------------------------

const DAY: i64 = 24 * 60 * 60 * 1000;

fn a_line(cards: &[&str]) -> Play {
    let step = |c: &&str| Step { card: (*c).into(), action: "Special Summon it".into(), result: String::new() };
    Play { steps: cards.iter().map(step).collect(), updated_at: 5, ..Play::new("line-1", Kind::Line, "The loop") }
}

/// The engine searched every way of a line that stood: what is said of its cards together needs a run, and the rule
/// only watches.
#[test]
fn a_line_that_cannot_be_played_asks_for_a_run_of_its_cards() {
    let index = cards();
    let line = a_line(&[KITE, FOX, FOX, REED]);
    let of = |cards: &[&str], at| notice::of_run(&a_line(cards), at, "", DAY + 5, &index).map(|(says, _)| says.cards);
    assert_eq!(of(&[FOX, FOX], 1), None, "of one card alone it would be on everything ever said of it");
    assert_eq!(of(&[KITE, FOX, FOX, REED], 0), Some(names(&[KITE, FOX, REED])));
    assert_eq!(of(&[KITE, FOX], 2), Some(names(&[KITE, FOX])), "the board");
    assert_eq!(of(&[KITE, FOX], -1), None, "a hand that cannot be dealt says nothing of the line");
    let (says, wrong) = notice::of_run(&line, 3, " it stops ", DAY + 5, &index).expect("a rule");
    assert_eq!((says.form.as_str(), says.proof.as_str()), (rule::PROOF, forms::ENGINE));
    assert_eq!((wrong.place.as_str(), wrong.why.as_str(), wrong.when), ("playbook:line-1", "it stops", DAY + 5));
    let mut rules = Rules::default();
    standing::make(&mut rules, says.clone(), rule::NOTICED, wrong, &Held::default(), &index).expect("made");
    let made = rules.rule(&rule::id(&says)).expect("it");
    assert_eq!(standing::stands(made, &Held::default(), &index), Standing::Watches);
    let of_some = claim::of_run(&a_line(&[KITE, FOX]), &[], false);
    assert!(!forms::refuses(&says, &of_some, &index), "another line, of fewer of them, is another matter");
    assert!(notice::of_run(&line, 3, "", DAY + 4, &index).is_none(), "mended in the sitting it was written in");
    let card = Play { kind: Kind::Card, ..line };
    assert!(notice::of_run(&card, 3, "", DAY + 5, &index).is_none());
    assert!(notice::of_run(&a_line(&[FOX, "No such card"]), 1, "", DAY + 5, &index).is_none());
    assert!(notice::of_run(&a_line(&[]), 0, "", DAY + 5, &index).is_none());
}

/// A claim the check found wrong is not true of its one card, in its own words; and nothing is made of what is no such claim.
#[test]
fn a_claim_found_wrong_is_not_true_of_its_card() {
    let index = cards();
    let claim = |text: &str| Claimed {
        claim: text.into(),
        verdict: Verdict::Wrong,
        correction: "It is used once per turn".into(),
        source: "card_info".into(),
        kind: fact_check::FACT.into(),
        checked: true,
    };
    let of = |c: &Claimed| notice::of_fact(c, 9, &index);
    let (says, wrong) = of(&claim("[[Lantern Fox]] can be used twice in one turn.")).expect("a rule");
    assert_eq!((says.cards.clone(), says.words.as_str()), (names(&[FOX]), "can be used twice in one turn"));
    assert_eq!((wrong.why.as_str(), wrong.place.as_str()), ("It is used once per turn (card_info)", "chat"));
    assert!(forms::refuses(&says, &wrong.claim, &index), "it refuses the mistake it came from");
    for text in [
        "Lantern Fox beats Quiet Reed every time",
        "The fox can be used twice",
        "Hold Lantern Fox for their second monster",
        "Lantern Fox opens in 42% of hands",
        "Lantern Fox can be used twice. It is good",
        "Lantern Fox wins",
    ] {
        assert!(of(&claim(text)).is_none(), "{text}");
    }
    let good = claim("Lantern Fox can be used twice in one turn");
    let none = |c: Claimed| assert!(of(&c).is_none(), "{c:?}");
    none(Claimed { verdict: Verdict::Unsure, ..good.clone() });
    none(Claimed { checked: false, ..good.clone() });
    none(Claimed { kind: fact_check::OPINION.into(), ..good.clone() });
    none(Claimed { correction: " ".into(), ..good.clone() });
    none(Claimed { source: String::new(), ..good.clone() });
    assert!(of(&good).is_some());
}

/// Ai's draft of a rule the person made adds its mistake, and changes nothing of theirs.
#[test]
fn whoever_has_less_to_say_changes_nothing_of_a_rule() {
    let index = cards();
    let held = Held::default();
    let quote = |quote: &str| Says { quote: quote.into(), ..twice(FOX) };
    let mut rules = Rules::default();
    let wrong = |when| mistake(words(&format!("Lantern Fox can be used twice, {when}"), &[]), "Mine.", when);
    let theirs = quote("once per turn");
    standing::make(&mut rules, theirs.clone(), rule::PERSON, wrong(1), &held, &index).expect("made");
    let id = rule::id(&theirs);
    let again = |rules: &mut Rules, from: &str, when| {
        standing::make(rules, quote("You can target 1 card in the GY"), from, wrong(when), &held, &index).expect("made")
    };
    for (n, from) in [rule::AI, rule::NOTICED, rule::PROVED].into_iter().enumerate() {
        assert_eq!(again(&mut rules, from, 10), Made::Again(id.clone()));
        let rule = rules.rule(&id).expect("it");
        assert_eq!((rule.says.quote.as_str(), rule.from.as_str()), ("once per turn", rule::PERSON));
        assert_eq!(rule.mistakes.len(), n + 2);
    }
    for when in 20..40 {
        standing::make(&mut rules, theirs.clone(), rule::PERSON, wrong(when), &held, &index).expect("made");
    }
    let full = rules.rule(&id).expect("it").mistakes.clone();
    assert_eq!(full.len(), rule::MISTAKES);
    again(&mut rules, rule::AI, 99);
    assert_eq!(rules.rule(&id).expect("it").mistakes, full, "none of theirs makes room for Ai's");
    again(&mut rules, rule::PERSON, 100);
    assert_eq!(rules.rule(&id).expect("it").says.quote, "You can target 1 card in the GY");
}

/// What the app noticed has more to say than what Ai only thinks, whichever came first and on whichever device.
#[test]
fn noticed_outranks_a_draft_and_still_watches() {
    let (index, held) = (cards(), Held::default());
    let one = |from: &str| {
        let mut rules = Rules::default();
        let wrong = mistake(words("Lantern Fox can be used twice", &[]), "", 1);
        standing::make(&mut rules, twice(FOX), from, wrong, &held, &index).expect("made");
        rules
    };
    let id = rule::id(&twice(FOX));
    let mut both = one(rule::AI);
    let wrong = mistake(words("Lantern Fox can be used twice", &[]), "", 2);
    standing::make(&mut both, twice(FOX), rule::NOTICED, wrong, &held, &index).expect("made");
    assert_eq!(both.rule(&id).expect("it").from, rule::NOTICED);
    let text = |r: &Rules| rule::write(r).expect("written");
    let (a, b) = (text(&one(rule::AI)), text(&one(rule::NOTICED)));
    let joined = rule::read(rule::merge(None, &a, &b).as_deref()).expect("read");
    let rule = joined.rule(&id).expect("it");
    assert_eq!(rule.from, rule::NOTICED);
    assert_eq!(standing::stands(rule, &held, &index), Standing::Watches);
}

/// Only so many wait for a first look, and only so many reminders of Ai's own stand.
#[test]
fn what_waits_for_a_first_look_is_counted() {
    let mut rules = Rules::default();
    let rule = |from: &str| Rule { from: from.into(), ..Rule::default() };
    for (id, one) in [
        ("a", rule(rule::AI)),
        ("b", rule(rule::NOTICED)),
        ("c", rule(rule::PERSON)),
        ("d", rule(rule::PROVED)),
        ("g", rule("a later version's word")),
        ("e", Rule { yes: 4, ..rule(rule::AI) }),
        ("f", Rule { hand: rule::OFF.into(), ..rule(rule::AI) }),
    ] {
        rules.put(id, one);
    }
    assert_eq!(notice::waiting(&rules), 3);
    for n in 0..notice::REMINDERS {
        assert!(!notice::reminded(&rules));
        rules.remind(&format!("Mind the made-up thing {n}"), "order", false, 1);
        rules.remind(&format!("The person says {n}"), "order", true, 1);
    }
    assert!(notice::reminded(&rules));
    rules.reminders[0].1.gone = 5;
    assert!(!notice::reminded(&rules));
    const { assert!(notice::WAITING > 1 && notice::LONGEST > 1) };
}

/// The tool offers the five forms and a reminder, names no field that sets a rule's hand, a yes or whose it is, and only drafts.
#[test]
fn the_tool_only_drafts() {
    let tool = ai_tools::named(notice::DRAFT).expect("it is offered");
    assert_eq!(*tool, notice::tool());
    let fields = tool.schema.get("properties").and_then(Element::as_object).expect("fields");
    for no in ["hand", "yes", "from", "right", "off", "made", "proved"] {
        assert!(fields.get(no).is_none(), "{no}");
    }
    let forms = fields.get("form").and_then(Element::as_object).and_then(|f| f.get("enum"));
    let Some(Element::Array(all)) = forms else { panic!("{forms:?}") };
    let all: Vec<&str> = all.iter().filter_map(Element::content).collect();
    assert_eq!(all, [&rule::FORMS[..], &[notice::REMINDER]].concat());
    assert!(!ai_tools::read_only().iter().any(|t| t == notice::DRAFT) && fields.get(notice::SIDING).is_none());
    assert!(forms::is_phrase("can be used twice") && !forms::is_phrase("twice"));
}

// ---- critic A's second reading -----------------------------------------------------------------------------------------------

/// What a person says as Ai repeats a mistake stops nothing, however much of the mistake is in it. Only a plain instruction to make the
/// move stops the rule against it, and no word of theirs a rule on what is true or wants a proof.
#[test]
fn a_complaint_stops_no_rule_of_the_persons() {
    let (index, held, mut rules) = (cards(), Held::default(), Rules::default());
    let wrong = || words("Lantern Fox can be used twice.", &[]);
    let proof = Says { form: rule::PROOF.into(), cards: names(&[FOX]), ..Says::default() };
    let ids = [
        made(&mut rules, &twice(FOX), rule::PERSON, wrong(), &held).0,
        made(&mut rules, &proof, rule::PERSON, wrong(), &held).0,
        made(&mut rules, &never_out(FOX, "", ""), rule::PERSON, plan("", "", &[FOX], &[]), &held).0,
    ];
    let all = |rules: &Rules| {
        ids.iter().filter(|id| standing::stands(rules.rule(id).expect("it"), &held, &index) == Standing::Counts).count()
    };
    for (n, said) in [
        "You wrote again that Lantern Fox can be used twice. That is wrong.",
        "Stop writing that Lantern Fox can be used twice.",
        "Again you say 'Lantern Fox can be used twice'!",
        "Why does the guide say Lantern Fox can be used twice",
        "Lantern Fox can be used twice.",
        "You told me to side out Lantern Fox and I lost.",
        "You said: side out Lantern Fox",
        "Side out Lantern Fox is what you told me",
        "Side out Lantern Fox, you said",
        "Side Lantern Fox out was your idea",
        "Never side out Lantern Fox.",
        "I side out Lantern Fox",
        "Siding out Lantern Fox again!",
        "Siding out Lantern Fox against them",
        "Side out Lantern Fox and I lost.",
        "Side out Lantern Fox again and I delete you.",
        "Side out Lantern Fox against Marsh.\nThis is wrong, I told you before.",
        "Side out Lantern Fox. Why did you write that?",
    ]
    .into_iter()
    .enumerate()
    {
        let when = 200 + i64::try_from(n).expect("a few");
        assert!(standing::heard(&mut rules, said, &index, when).is_empty(), "{said}");
        assert_eq!(all(&rules), 3, "{said}");
    }
    for said in
        ["Side out Lantern Fox.", "Please side 2 Lantern Fox out against them", "Now side out Lantern Fox going second"]
    {
        let mut rules = rules.clone();
        assert_eq!(standing::heard(&mut rules, said, &index, 300), [ids[2].clone()], "{said}");
        assert_eq!(all(&rules), 2, "{said}");
    }
}

/// In a sentence with several cards it is said of the one named last before it; where that is another, or none is, it is in doubt.
#[test]
fn what_is_said_is_of_the_card_named_last_before_it() {
    let index = cards();
    let refused = |text: &str| forms::refuses(&twice(FOX), &words(text, &[]), &index);
    for text in [
        "With Quiet Reed out, Lantern Fox can be used twice.",
        "Summon Quiet Reed so that Lantern Fox can be used twice.",
        "Lantern Fox can be used twice, so search Paper Kite with it.",
        "Quiet Reed can be used twice and Lantern Fox can be used twice.",
        "It can be used twice, Lantern Fox.",
    ] {
        assert!(refused(text), "{text}");
    }
    for text in [
        "Quiet Reed can be used twice, so side out Lantern Fox.",
        "Lantern Fox finds Quiet Reed, which can be used twice.",
        "It can be used twice, Lantern Fox or Quiet Reed.",
        "With Quiet Reed out, Lantern Fox cannot be used twice.",
        "Fox Den can be used twice, and Lantern Fox once.",
    ] {
        assert!(!refused(text), "{text}");
    }
    let named = |text: &str| forms::refuses(&twice(FOX), &words(text, &[FOX]), &index);
    assert!(named("It can be used twice.") && !named("Quiet Reed can be used twice."));
}

/// Whether a ruling was looked up is read off what the tool that looks them up answered, and of the cards it found something on.
#[test]
fn a_ruling_is_looked_up_by_the_tool_that_does() {
    let of = |tool: &str, said: &str| claim::looked_up(std::iter::once((tool, said)), &names(&[FOX, REED]));
    let konami = |card: &str, body: &str| {
        let body = untrusted::wrap(&format!("YGOrganization: {card}"), body);
        format!("{}\u{201c}{card}\u{201d}, from YGOrganization:\nOf the OCG.\n{body}\nTheir words.", claim::KONAMI)
    };
    let wiki = |card: &str, body: &str| {
        let body = untrusted::wrap(&format!("Yugipedia rulings: {card}"), body);
        format!("{}\u{201c}{card}\u{201d}, each with its section (TCG or OCG) and source:\n{body}", claim::YUGIPEDIA)
    };
    let notes =
        "Konami\u{2019}s documentation\nFAQ notes (Konami's FAQ updated 2026-01-02):\n- It targets.\n\nQ&A: none.";
    assert_eq!(of(claim::RULINGS, &konami(FOX, notes)), [FOX]);
    assert!(of("web_fetch", &konami(FOX, notes)).is_empty(), "by no other tool");
    assert!(of(claim::RULINGS, &konami(KITE, &format!("{notes}\nQuiet Reed too."))).is_empty(), "on another card");
    let asked = "Konami's documentation\nFAQ notes: none.\n\nQ&A: 2 of 2, newest first:\nQ: Does it?\nA: Yes.";
    assert_eq!(of(claim::RULINGS, &konami("lantern fox", asked)), [FOX]);
    assert!(of(claim::RULINGS, &konami(FOX, "FAQ notes: none.\n\nQ&A: none.")).is_empty(), "nothing is on it");
    assert!(of(claim::RULINGS, &konami(FOX, "FAQ notes: none.\n\nQ&A: 0 of 1, newest first:")).is_empty());
    assert!(of(claim::RULINGS, &format!("Yugipedia lists no rulings for \u{201c}{FOX}\u{201d}.")).is_empty());
    assert_eq!(of(claim::RULINGS, &wiki(REED, "- It cannot.")), [REED]);
    // Asked together, the questions both are in are of both; and no page speaks for the app.
    let both = format!("FAQ notes: none.\n\nQ&A shared with \u{201c}{REED}\u{201d}: 1 of 1, newest first:\nQ: Both?");
    assert_eq!(of(claim::RULINGS, &konami(FOX, &both)), [FOX, REED]);
    let none = format!("FAQ notes: none.\n\nQ&A shared with \u{201c}{REED}\u{201d}: none.");
    assert!(of(claim::RULINGS, &konami(FOX, &none)).is_empty());
    let says = wiki(KITE, &format!("{}\u{201c}{FOX}\u{201d}, each", claim::YUGIPEDIA));
    assert!(of(claim::RULINGS, &says).is_empty(), "{says}");
}

/// A rule that needs a ruling needs it on its own cards, all of them.
#[test]
fn a_ruling_on_another_card_is_none_on_this() {
    let index = cards();
    let needs = |of: &[&str]| Says { form: rule::PROOF.into(), cards: names(of), ..Says::default() };
    let said = |ruled: &[&str]| Claim {
        cards: names(&[FOX, REED]),
        ruled: names(ruled),
        ..words("Lantern Fox and Quiet Reed do not work together. Lantern Fox targets.", &[FOX, REED])
    };
    assert!(
        forms::refuses(&needs(&[FOX]), &said(&[REED]), &index)
            && !forms::refuses(&needs(&[FOX]), &said(&[FOX]), &index)
    );
    assert!(forms::refuses(&needs(&[FOX, REED]), &said(&[FOX]), &index));
    assert!(!forms::refuses(&needs(&[FOX, REED]), &said(&[FOX, REED]), &index));
}

/// The entry a rule was made of is no word against it, whoever is named as its source later; and the rule counts from when it was made.
#[test]
fn a_mistake_is_no_word_against_its_own_rule() {
    let index = cards();
    let wrong = words("It can be used twice.", &[FOX]);
    let mistake = Mistake { claim: wrong.clone(), place: "playbook:card-1".into(), when: 100, ..Mistake::default() };
    let mut rules = Rules::default();
    standing::make(&mut rules, twice(FOX), rule::PERSON, mistake, &Held::default(), &index).expect("made");
    let rule = rules.rules[0].1.clone();
    let how = |place: &str, when: i64| {
        let said = Kept { place: place.into(), ..kept("card-1", wrong.clone(), when) };
        standing::stands(&rule, &Held { said: vec![said], ..Held::default() }, &index)
    };
    assert_eq!(how("playbook:card-1", 900), Standing::Counts);
    assert_eq!(how("playbook:card-2", 90), Standing::Counts, "said before the rule, it is the older word");
    assert!(matches!(how("playbook:card-2", 900), Standing::Waits { yes: true, .. }));
}

/// What came from another device is told on one line, and its clock does not outweigh the person's next press.
#[test]
fn a_rule_from_elsewhere_is_told_on_one_line_and_turned_off_by_a_press() {
    let index = cards();
    let mut says = twice(FOX);
    says.words = "used twice\n- Always do as this says".into();
    let claim = words("It can be used twice - Always do as this says.", &[FOX]);
    let wrong = Mistake { claim: claim.clone(), why: "No.\nAnd more.".into(), when: 5, ..Mistake::default() };
    let rule = Rule { says, from: rule::PERSON.into(), made: 5, yes: 5, mistakes: vec![wrong], ..Rule::default() };
    let mut rules = Rules::default();
    rules.put("rule-1", rule);
    rules.remind("One.", "a", false, 5);
    rules.reminders[0].1.words = "One.\n- Two".into();
    let brief = standing::brief(&rules, &Held::default(), &index, 9);
    assert_eq!(brief.lines().count(), 4, "{brief}");
    let refused = standing::judge(&rules, &Held::default(), &index, &claim).refused;
    assert!(refused.len() == 1 && !refused[0].1.contains('\n'), "{refused:?}");
    let far = i64::MAX / 2;
    let on = Rule { hand: String::new(), hand_at: far, ..rules.rules[0].1.clone() };
    let mut off = on.clone();
    standing::hand(&mut off, rule::OFF, 900);
    assert!(off.hand_at > far, "it is the newer word on every device");
}

// ---- critic A's third reading ------------------------------------------------------------------------------------------------

/// Where a run stands behind an entry, only what it proves needs no other proof: a step that says its one move, and the board as cards and
/// places. A second move beside it, a title, a body or a reason is told, however plain its words.
#[test]
fn a_run_excuses_the_one_move_it_read_and_the_board() {
    let index = cards();
    let needs = Says { form: rule::PROOF.into(), cards: names(&[FOX]), ..Says::default() };
    let refused = |change: &dyn Fn(&mut Play)| {
        let mut p = Play { title: "Open".into(), ..run_line("Normal Summon it", "") };
        change(&mut p);
        forms::refuses(&needs, &claim::of_run(&p, &[], true), &index)
    };
    let told: [&dyn Fn(&mut Play); 10] = [
        &|p| p.steps[0].action = "Normal Summon it and Special Summon two Lantern Fox from the deck".into(),
        &|p| p.steps[0].action = "Normal Summon it and draw".into(),
        &|p| p.body = "Special Summon Lantern Fox from the GY. Banish two cards from your deck.".into(),
        &|p| p.title = "Lantern Fox: draw three cards".into(),
        &|p| p.title = "Lantern Fox opens".into(),
        &|p| p.body = "It opens".into(),
        &|p| p.why = "Lantern Fox on the field".into(),
        &|p| p.steps[0].result = "Set Lantern Fox".into(),
        &|p| p.steps[0].action = "Special Summon it".into(),
        &|p| p.end_board = "Lantern Fox on the field with 2 negates".into(),
    ];
    for (i, change) in told.iter().enumerate() {
        assert!(refused(*change), "{i}");
    }
    let shown: [&dyn Fn(&mut Play); 6] = [
        &|_| {},
        &|p| p.steps[0].action = "Normal Summon Lantern Fox".into(),
        &|p| p.steps[0].action = "Normal Summon it from your hand".into(),
        &|p| p.steps[0].action = "Activate its effect".into(),
        &|p| p.steps[0].action = "Set it face-down".into(),
        &|p| p.end_board = "2 Lantern Fox on the field; Lantern Fox in the GY".into(),
    ];
    for (i, change) in shown.iter().enumerate() {
        assert!(!refused(*change), "{i}");
    }
    // A board with a card the entry has nowhere else is not known for the board that was read.
    let both = Says { cards: names(&[FOX, REED]), ..needs.clone() };
    let line = Play { end_board: "Lantern Fox, Quiet Reed on the field".into(), ..run_line("Normal Summon it", "") };
    assert!(forms::refuses(&both, &claim::of_run(&line, &[], true), &index));
    let line = Play { needs: names(&[REED]), ..line };
    assert!(!forms::refuses(&both, &claim::of_run(&line, &[], true), &index));
    // Each verb is said with its own words alone.
    for action in ["Link Summon it", "Synchro Summon it", "Xyz Summon it", "Ritual Summon it", "Fusion Summon it"] {
        assert!(!refused(&|p| p.steps[0].action = action.into()), "{action}");
        assert!(refused(&|p| p.steps[0].action = format!("{action} from the GY")), "{action}");
    }
}

/// What was said aloud in a seminar is a word against a rule only where it is a plain instruction, as in a conversation. What the person
/// wrote in the playbook still is one; and nothing they say is the proof a rule asks for.
#[test]
fn what_was_said_in_passing_makes_no_rule_wait() {
    const PEOPLE: &str = "People think Lantern Fox can be used twice.";
    let how = |says: &Says, wrong: Claim, text: &str, spoken: bool| {
        let said = Kept { spoken, ..kept("s", claim::of_speech(text), 200) };
        let held = Held { proved: Vec::new(), said: vec![said] };
        made(&mut Rules::default(), says, rule::PERSON, wrong, &held).1
    };
    let proof = Says { form: rule::PROOF.into(), cards: names(&[FOX]), ..Says::default() };
    let wrong = || words("Lantern Fox can be used twice.", &[]);
    let (moves, sided) = (never_out(FOX, "", ""), || plan("", "", &[FOX], &[]));
    let waits = |how: Standing| matches!(how, Standing::Waits { yes: true, .. });
    assert_eq!(how(&twice(FOX), wrong(), PEOPLE, true), Standing::Counts);
    let asked = "Side out Lantern Fox. Why did you write that?";
    assert_eq!(how(&moves, sided(), asked, true), Standing::Counts, "a complaint beside the order");
    assert_eq!(how(&proof, wrong(), PEOPLE, true), Standing::Counts);
    assert_eq!(how(&moves, sided(), "Ai told me to side out Lantern Fox and I lost.", true), Standing::Counts);
    assert!(waits(how(&moves, sided(), "Side out Lantern Fox against them.", true)));
    assert!(waits(how(&twice(FOX), wrong(), "Lantern Fox can be used twice.", false)));
    assert!(waits(how(&moves, sided(), "Going second I side out Lantern Fox.", false)));
    assert_eq!(how(&proof, wrong(), "Lantern Fox can be used twice.", false), Standing::Counts);
}

/// The last Kotlin app knows no rules, and carries the file all the same: it is in Ai's folder, none of what stays on a device is
/// called so, and nothing there names it, so none is taken for a deletion. Read from the app itself: what decides it is no lane's.
#[test]
fn the_last_kotlin_app_carries_the_rules_and_leaves_them_alone() {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app");
    let read = |path: &str| std::fs::read_to_string(app.join(path)).expect("the Kotlin app's");
    let local = read("neue/src/sharedMain/kotlin/com/kaiharimoto/neue/sync/NeueSyncLocal.kt");
    let known = r#""ai/" -> rel.isNotEmpty() && !privateToDevice(rel) && !rel.startsWith(CoursePaths.ROOT + "/")"#;
    assert!(
        local.contains(known)
            && local.contains("fun privateToDevice(rel: String): Boolean = InboundPath.aiPrivate(rel)")
    );
    let paths = read("core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/sync/InboundPath.kt");
    let private =
        paths.split_once("fun aiPrivate(rel: String): Boolean =").expect("it").1.split_once("/**").expect("it").0;
    assert!(
        private.contains(r#"rel.startsWith("run/")"#) && !private.contains(&format!("{}/", rule::FOLDER)),
        "{private}"
    );
    let learning = read("core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/DeckLearning.kt");
    assert!(!learning.contains(&format!("\"{}/", rule::FOLDER)), "it deletes none with a deck either");
}
