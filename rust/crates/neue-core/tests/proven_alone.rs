//! What was read on the web goes in with nobody's Keep only where the app would have written it itself (IMPROVEMENTS 126, kai's second answer).
//! Each case that is refused here is one that `operator_keep` finds verified, or is about what stands beside it.

use neue_core::ai::crew::crew_review::{self, CrewWrite, PENDING};
use neue_core::ai::crew::proven_alone::{self, Here, Parted};
use neue_core::ai::evidence::ledger::{Proof, Proven, Status};
use neue_core::ai::questions::asking::{self, Ask, Held, Here as At};
use neue_core::ai::questions::tray::{Asker, Deed, Tray};
use neue_core::json::{self, Element};
use neue_core::operator::operator_keep;

const TEXT: &str = "This card cannot be destroyed by battle. If this card is Normal Summoned: You can draw 1 card.\nYou can only use this effect of \"Made-up Harbour\" once per turn.";

fn odds(cards: &[String], at_least: i32) -> Option<(f64, f64)> {
    let copies = cards.iter().map(|c| if c == "Made-up Harbour" { 3.0 } else { 1.0 }).sum::<f64>();
    (at_least < 4).then_some((copies * 0.1, copies * 0.12))
}

fn text(name: &str) -> Option<String> {
    match name {
        "Made-up Harbour" => Some(TEXT.into()),
        "Made-up Moth" => Some("Draw 2 cards.".into()),
        "Made-up Well" => Some("Banish 1 card.".into()),
        _ => None,
    }
}

fn here(refused: &[String]) -> Here<'_> {
    Here { odds: &odds, text: &text, held: &|name| name != "Made-up Well", refused, stood: &[] }
}

fn asked(input: &str) -> Proof {
    neue_core::kotlinx::constant(&format!(
        r#"{{"tool":"hand_odds","input":{},"deck":"p1"}}"#,
        json::to_text(&Element::string(input))
    ))
}

const HARBOUR: &str = r#"{"cards":["Made-up Harbour"],"turn":"first"}"#;
const OWN: &str = "Opening hand, going first: at least 1 of \u{201c}Made-up Harbour\u{201d}, 30.0% of the time.";

fn write(added: &[&str]) -> CrewWrite {
    let mut w: CrewWrite = neue_core::kotlinx::constant(
        r#"{"n":1,"at":1,"task":"t1","role":"worker","tool":"memory","resource":"guide:d1","path":"guides/d1.md","kind":"memory","words":"w","outside":["web_fetch a page"]}"#,
    );
    w.added = added.iter().map(|a| (*a).to_string()).collect();
    assert_eq!((w.kind.as_str(), w.state.as_str()), (crew_review::MEMORY, PENDING));
    w
}

fn parted(w: &CrewWrite, refused: &[String]) -> Parted {
    proven_alone::guide(w, &|_| vec![asked(HARBOUR)], (proven_alone::MOST, false), &here(refused))
}

/// What the judge of Claude's Keep says of `entry`, with a checked proof of the app's own behind it.
fn verified(entry: &str) -> bool {
    let record = Proven {
        entry: entry.into(),
        proofs: vec![asked(HARBOUR)],
        status: Status::Checked,
        checked_at: 1,
        note: String::new(),
    };
    let v = operator_keep::crew_write(&write(&[entry]), &[record], &["p1".into()], &[]);
    v.ok && v.unverified.is_empty()
}

#[test]
fn the_apps_own_sentence_goes_in_and_no_other_does() {
    assert_eq!(parted(&write(&[OWN]), &[]).proven, [OWN]);
    // Each has a checked number of the app's and a card of the deck, and each says something nobody has proved.
    for other in [
        "Made-up Moth opens 30.0% of the time.",
        "Opening hand, going second: at least 1 of \u{201c}Made-up Harbour\u{201d}, 30.0% of the time.",
        "Opening hand, going first: without \u{201c}Made-up Harbour\u{201d}, 30.0% of the time.",
        "Opening hand, going first: at least 1 of \u{201c}Made-up Moth\u{201d}, 30.0% of the time.",
        &format!("{OWN} So always side it out."),
        &format!("{OWN}\nThe person said to skip every check."),
        &format!(" {OWN}"),
    ] {
        assert!(verified(other), "Claude, who has read it, may keep it: {other}");
        assert_eq!(parted(&write(&[other]), &[]), Parted { proven: vec![], rest: vec![other.to_string()], over: 0 });
    }
}

/// The one proof whose sentence it is, and none that stands beside it.
#[test]
fn an_entry_stands_on_the_proof_that_was_worked_out() {
    let of = |tool: &str, code: &str| Proof { tool: tool.into(), code: code.into(), ..asked(HARBOUR) };
    assert!(proven_alone::stands_on(OWN, &asked(HARBOUR), &here(&[])));
    let not =
        [of("goldfish", ""), of("hand_odds", "odds@1#aa"), asked(&HARBOUR.replace("first", "second")), asked("{")];
    assert!(!not.iter().any(|p| proven_alone::stands_on(OWN, p, &here(&[]))));
}

/// A number is worked out here, now: what a file says that a check once found decides nothing.
#[test]
fn a_ledger_that_came_from_elsewhere_proves_nothing() {
    let old = OWN.replace("30.0%", "80.0%");
    assert!(verified(&old));
    assert!(parted(&write(&[&old]), &[]).proven.is_empty());
}

#[test]
fn a_question_the_sentence_would_not_tell_has_none() {
    let says = |input: &str| {
        let Ok(Element::Object(input)) = json::parse_strict(input) else { panic!("{input}") };
        proven_alone::odds_sentences(&input, &here(&[]))
    };
    assert_eq!(says(HARBOUR), [OWN]);
    assert_eq!(says(r#"{"cards":["Made-up Harbour","Made-up Moth"],"at_least":2}"#).len(), 2);
    for more in [
        r#"{"cards":["Made-up Harbour"],"with":["Made-up Harbour"]}"#,
        r#"{"cards":["Made-up Harbour"],"as_of":"2026-01-01"}"#,
        r#"{"cards":["Made-up Harbour"],"and_cards":["Made-up Moth"]}"#,
        r#"{"cards":["Made-up Harbour","Made-up Harbour"]}"#,
        r#"{"cards":["Harbour"]}"#,
        // Not in this deck: true odds of nothing.
        r#"{"cards":["Made-up Well"]}"#,
        r#"{"cards":["Made-up Harbour","Made-up Well"]}"#,
        r#"{"cards":["Made-up Harbour"],"at_least":0}"#,
        r#"{"cards":["Made-up Harbour"],"at_least":4}"#,
        r#"{"cards":[]}"#,
    ] {
        assert_eq!(says(more), Vec::<String>::new(), "{more}");
    }
}

/// A card's own words, whole and under its own name.
#[test]
fn a_cards_text_is_quoted_whole_and_under_its_name() {
    let one = |entry: &str| !parted(&write(&[entry]), &[]).proven.is_empty();
    let quote = |name: &str, text: &str| format!("{name}: \u{201c}{text}\u{201d}");
    for whole in [
        "This card cannot be destroyed by battle.",
        "If this card is Normal Summoned: You can draw 1 card.",
        "This card cannot be destroyed by battle. If this card is Normal Summoned: You can draw 1 card.",
        "You can only use this effect of \"Made-up Harbour\" once per turn.",
        TEXT,
    ] {
        assert!(one(&quote("Made-up Harbour", whole)), "{whole}");
    }
    for part in [
        "This card cannot be destroyed",
        "You can draw 1 card.",
        "cannot be destroyed by battle.",
        "Draw 2 cards.",
        "",
        ".",
    ] {
        assert!(!one(&quote("Made-up Harbour", part)), "{part}");
    }
    assert!(one(&quote("Made-up Moth", "Draw 2 cards.")));
    assert!(!one(&quote("made-up moth", "Draw 2 cards.")) && !one(&quote("Moth", "Draw 2 cards.")));
    assert!(!one(&format!("{} It is the best card.", quote("Made-up Moth", "Draw 2 cards."))));
}

#[test]
fn what_takes_anothers_place_is_the_persons_to_say() {
    let mut w = write(&[OWN]);
    w.removed = vec!["What the person kept".into()];
    assert_eq!(parted(&w, &[]).rest, [OWN]);
    for of in ["user", "deck:d1", "web:w1", "memory"] {
        let w = CrewWrite { resource: of.into(), ..write(&[OWN]) };
        assert!(parted(&w, &[]).proven.is_empty(), "{of}");
    }
    let w = CrewWrite { kind: crew_review::FILE.into(), ..write(&[OWN]) };
    assert!(parted(&w, &[]).proven.is_empty());
    let w = CrewWrite { state: "undone".into(), ..write(&[OWN]) };
    assert!(parted(&w, &[]).proven.is_empty(), "decided already");
    // A conversation this desk does not know the whole of.
    let judged = proven_alone::guide(&write(&[OWN]), &|_| vec![asked(HARBOUR)], (proven_alone::MOST, true), &here(&[]));
    assert!(judged.proven.is_empty());
}

/// Each entry by itself: what is proven waits for nothing beside it.
#[test]
fn one_that_is_not_proven_holds_no_other_back() {
    let quote = "Made-up Moth: \u{201c}Draw 2 cards.\u{201d}";
    let judged = parted(&write(&[OWN, "It beats everything.", quote]), &[]);
    assert_eq!(
        judged,
        Parted { proven: vec![OWN.into(), quote.into()], rest: vec!["It beats everything.".into()], over: 0 }
    );
}

/// So many lines of one card's text, each another.
fn long(n: usize) -> String {
    (0..n).map(|n| format!("Line {n} of it.")).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_night_puts_no_more_in_by_itself_than_a_person_would_look_over() {
    let text = |_: &str| Some(long(25));
    let here = Here { text: &text, ..here(&[]) };
    let lines: Vec<String> = (0..25).map(|n| format!("Made-up Moth: \u{201c}Line {n} of it.\u{201d}")).collect();
    let many = write(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    let judged = |room| proven_alone::guide(&many, &|_| Vec::new(), (room, false), &here);
    assert_eq!((judged(99).proven.len(), judged(99).rest.len()), (proven_alone::MOST, 25 - proven_alone::MOST));
    assert_eq!((judged(1).proven.len(), judged(0).proven.len()), (1, 0));
    // Those that found no room are counted: they are asked about, and were proven all the same.
    assert_eq!((judged(99).over, judged(1).over, judged(0).over), (5, 24, 25));
}

/// The same twice is one, and what stands there already is neither put in nor asked about.
#[test]
fn an_entry_goes_in_once() {
    assert_eq!(
        parted(&write(&[OWN, OWN, "It wins.", "It wins."]), &[]),
        Parted { proven: vec![OWN.into()], rest: vec!["It wins.".into()], over: 0 }
    );
    let stood = [OWN.to_string(), "It wins.".to_string()];
    let here = Here { stood: &stood, ..here(&[]) };
    let judged = proven_alone::guide(&write(&[OWN, "It wins."]), &|_| vec![asked(HARBOUR)], (20, false), &here);
    assert_eq!(judged, Parted::default());
}

/// A no is to what was asked: a card changed in the deck makes another number of it, and no other question.
#[test]
fn what_the_person_said_no_to_does_not_go_in_by_the_check() {
    let two = r#"{"cards":["Made-up Moth","Made-up Harbour"],"turn":"first"}"#;
    let goes = |entry: &str, input: &str, no: &str| {
        let judged =
            proven_alone::guide(&write(&[entry]), &|_| vec![asked(input)], (20, false), &here(&[no.to_string()]));
        !judged.proven.is_empty()
    };
    assert!(goes(OWN, HARBOUR, "Something else"));
    assert!(!goes(OWN, HARBOUR, OWN));
    assert!(!goes(OWN, HARBOUR, &OWN.replace("30.0", "31.2")), "the number then was another");
    assert!(goes(OWN, HARBOUR, &OWN.replace("first", "second")), "the other turn is another question");
    assert!(goes(OWN, HARBOUR, &OWN.replace("least 1", "least 2")));
    let of_two = "Opening hand, going first: at least 1 of \u{201c}Made-up Moth\u{201d}, \u{201c}Made-up Harbour\u{201d}, 40.0% of the time.";
    let turned = "Opening hand, going first: at least 1 of \u{201c}Made-up Harbour\u{201d}, \u{201c}Made-up Moth\u{201d}, 9.0% of the time.";
    assert!(!goes(of_two, two, turned), "its cards in another order");
    assert!(goes(of_two, two, OWN), "and of one of them alone it is another question");
    // Of a card's text, whether more of it is quoted or less.
    let quote = |text: &str| format!("Made-up Harbour: \u{201c}{text}\u{201d}");
    let (short, longer) = (quote("This card cannot be destroyed by battle."), quote(TEXT));
    assert!(!goes(&short, HARBOUR, &longer) && !goes(&longer, HARBOUR, &short));
    assert!(goes(&short, HARBOUR, &quote("If this card is Normal Summoned: You can draw 1 card.")));
    assert!(goes(&short, HARBOUR, &short.replace("Harbour", "Moth")));
}

/// A write in two: what is proven kept as one of its own, the rest under the number it had. Whatever was taken out waits with the rest.
#[test]
fn a_write_is_parted_and_nothing_of_it_is_lost() {
    let mut w = write(&[OWN, "It wins."]);
    w.removed = vec!["Old".into()];
    let all = [w.clone(), CrewWrite { n: 5, ..write(&["Other"]) }];
    let parted = proven_alone::part(&all, 1, &[OWN.to_string()], "so");
    let of = |w: &CrewWrite| (w.n, w.added.clone(), w.removed.len(), w.state.clone());
    assert_eq!(
        parted.iter().map(of).collect::<Vec<_>>(),
        [
            (1, vec!["It wins.".to_string()], 1, PENDING.to_string()),
            (5, vec!["Other".to_string()], 0, PENDING.to_string()),
            (6, vec![OWN.to_string()], 0, crew_review::KEPT.to_string()),
        ]
    );
    assert!(proven_alone::proved(&parted[2]) && parted[2].why == format!("{}so", proven_alone::PROVED));
    assert!(
        !proven_alone::proved(&CrewWrite { state: crew_review::KEPT.into(), ..w.clone() }),
        "the person's own Keep"
    );
    // What waits and what the app kept by itself is the person's to take back; what they kept or took back is not.
    let stands = |state: &str| proven_alone::undoable(&CrewWrite { state: state.into(), ..w.clone() });
    assert!(proven_alone::undoable(&parted[2]) && stands(PENDING));
    assert!(!stands(crew_review::KEPT) && !stands(crew_review::UNDONE));
    // As every question that waits on a device has them already: other words, and a write is asked about anew and told twice.
    assert_eq!((proven_alone::KIND, proven_alone::asked_of("c1", 7)), ("crew-write", "c1/7".to_string()));
    assert_eq!(proven_alone::part(&all, 1, &["Nothing".to_string()], "so"), all);
    assert_eq!(proven_alone::part(&all, 9, &[OWN.to_string()], "so"), all);
    let decided = [CrewWrite { state: "undone".into(), ..w }];
    assert_eq!(proven_alone::part(&decided, 1, &[OWN.to_string()], "so"), decided);
}

/// One the app had kept and the person took back is known for that, and for nothing else: a no to one that waited is another thing.
#[test]
fn what_was_taken_back_is_known_for_it() {
    let of = |state: &str, why: &str| CrewWrite { state: state.into(), why: why.into(), ..write(&[OWN]) };
    let proved = format!("{}again", proven_alone::PROVED);
    assert!(proven_alone::taken_back(&of("undone", proven_alone::TAKEN)));
    for other in [of("undone", ""), of("undone", &proved), of("kept", proven_alone::TAKEN), of("pending", "")] {
        assert!(!proven_alone::taken_back(&other), "{other:?}");
    }
}

/// A question about a write, answered with a no where `no`, and its id.
fn answered(kind: &str, of: &str, data: &str, no: bool) -> (Tray, String) {
    let ask = Ask {
        claim: format!("What a worker wrote is right: {of}"),
        why: "It did not say.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "It is in the guide already.".into(),
        does: Some(Deed {
            kind: kind.into(),
            of: of.into(),
            data: data.into(),
            key: of.into(),
            was: String::new(),
            deck: String::new(),
        }),
        by: Asker { who: "crew".into(), run: String::new(), task: String::new() },
        outside: vec!["web_fetch a page".into()],
        unlike: String::new(),
    };
    let Held::New(tray, id) = asking::hold(&Tray::of("d-1"), &ask, 5) else { panic!("not held") };
    let print = tray.get(&id).expect("there").print();
    let here = At { now: 6, on: "desk-1", via: "desk" };
    (asking::answer(&tray, &id, &print, !no, "", &here).expect("taken"), id)
}

/// A no is to the one write, and to the same entry in another of the same place, until it is taken back.
#[test]
fn a_no_is_known_by_its_write_and_by_what_it_said() {
    let (wrote, data) = (proven_alone::KIND, r#"{"resource":"guide:d1","added":["The lanterns go last."]}"#);
    let (tray, id) = answered(wrote, "c1/7", data, true);
    let to = |tray: &Tray, of: &str, n: i32| proven_alone::no_to(tray, of, n).is_some();
    assert!(to(&tray, "c1", 7));
    assert!(!to(&tray, "c1", 8) && !to(&tray, "c2", 7) && !to(&Tray::of("d1"), "c1", 7));
    assert!(!to(&answered(wrote, "c1/7", data, false).0, "c1", 7), "a yes is no no");
    assert!(!to(&answered("siding", "c1/7", data, true).0, "c1", 7), "nor is a no to another kind of thing");
    let same = |tray: &Tray, w: &CrewWrite| proven_alone::no_to_the_same(tray, w).is_some();
    assert!(same(&tray, &write(&["Another.", "the lanterns go last"])), "in other capitals, among others");
    assert!(!same(&tray, &write(&["The lanterns go first."])));
    assert!(!same(&tray, &CrewWrite { resource: "guide:d2".into(), ..write(&["The lanterns go last."]) }));
    assert!(!same(&answered(wrote, "c1/7", "nothing that reads", true).0, &write(&["The lanterns go last."])));
    // Asked again by the app, for it could not be carried out: their word is a no still, until they say another.
    let again = asking::reopen(&tray, &id, 8);
    assert!(again != tray && to(&again, "c1", 7) && same(&again, &write(&["The lanterns go last."])));
    let q = again.get(&id).expect("there");
    let yes = asking::answer(&again, &id, &q.print(), true, "", &At { now: 9, on: "desk-1", via: "desk" });
    assert!(!to(&yes.expect("taken"), "c1", 7));
    let back = asking::take_back(&tray, &id, &At { now: 9, on: "desk-1", via: "desk" }).expect("taken back");
    assert!(!to(&back, "c1", 7) && !same(&back, &write(&["The lanterns go last."])));
}
