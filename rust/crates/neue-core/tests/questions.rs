//! The question tray (IMPROVEMENTS 126): a question waits for the person while the work goes on, and a no is never asked again.

use neue_core::ai::deck_learning;
use neue_core::ai::questions::asking::{self, Ask, Became, Held, Here};
use neue_core::ai::questions::doing::{self, Doing};
use neue_core::ai::questions::reading::{self, Reading};
use neue_core::ai::questions::siding::{self, Copies, Planned};
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{self, Asker, Deed, Event, Point, Question, State, Tray};
use neue_core::ai::remote::remote_feed::{self, RemoteFeed};
use neue_core::ai::remote::remote_messages::{self, Decide, RemoteMessage};
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::SidePlan;
use neue_core::sync::sync::{self, ConflictRule};
use neue_core::sync::sync_engine;
use neue_core::sync::sync_merges;

const DESK: Here = Here { now: 1_000, on: "desk-1", via: "desk" };

fn point(text: &str) -> Point {
    Point { text: text.into(), from: "duel_moves".into(), outside: false, at: 0 }
}

fn ask(claim: &str) -> Ask {
    Ask {
        claim: claim.into(),
        why: "The Lantern line loses to it in every game read.".into(),
        pro: vec![point("Lost in 3 of 4 replays")],
        con: vec![point("Won once through it")],
        changes: "The line goes to the end of the playbook.".into(),
        does: None,
        by: Asker { who: "crew".into(), run: "c1".into(), task: "t1".into() },
        outside: Vec::new(),
        unlike: String::new(),
    }
}

fn plan(claim: &str, data: &str) -> Ask {
    let does = Deed {
        kind: "siding".into(),
        of: "deck-1/deck-2/second".into(),
        data: data.into(),
        key: data.into(),
        was: "in: 2".into(),
        deck: "p1".into(),
    };
    Ask { does: Some(does), ..ask(claim) }
}

fn held(tray: &Tray, ask: &Ask, now: i64) -> (Tray, String) {
    match asking::hold(tray, ask, now) {
        Held::New(tray, id) => (tray, id),
        other => panic!("{other:?}"),
    }
}

fn says(tray: &Tray, id: &str, yes: bool, why: &str, now: i64) -> Tray {
    let print = tray.get(id).expect("there").print();
    asking::answer(tray, id, &print, yes, why, &Here { now, ..DESK }).expect("taken")
}

const CLAIM: &str = "The Lantern line is not worth playing into Made-up Dragon.";

#[test]
fn a_question_is_held_with_all_the_person_decides_by() {
    let ask = Ask { outside: vec!["a page".into(), "a page".into()], ..ask(CLAIM) };
    let (tray, id) = held(&Tray::of("deck-1"), &ask, 5);
    let q = tray.get(&id).expect("there");
    assert_eq!((q.state(), q.at, q.claim.as_str(), q.why.as_str()), (State::Open, 5, CLAIM, ask.why.as_str()));
    assert_eq!(q.pro, [Point { at: 5, ..point("Lost in 3 of 4 replays") }]);
    assert_eq!(q.con, [Point { at: 5, ..point("Won once through it") }]);
    assert_eq!((q.changes.as_str(), &q.by, q.outside.len()), (ask.changes.as_str(), &ask.by, 1));
    assert!(q.answer().is_none() && q.lapsed().is_none() && q.became().is_none() && q.like.is_empty());
    // What it needs is asked for, and it is said which.
    for (without, what) in [
        (Ask { claim: " ?! ".into(), ..ask.clone() }, "the claim"),
        (Ask { why: "\u{200b} ".into(), ..ask.clone() }, "why you think so"),
        (Ask { changes: String::new(), ..ask.clone() }, "what a yes would change"),
    ] {
        let said = asking::hold(&Tray::of("deck-1"), &without, 5);
        assert!(matches!(&said, Held::Refused(why) if why.contains(what)), "{said:?}");
    }
    // A line of a model's is as long as one is read, and the person's own words are longer.
    let (long, id) = held(&Tray::of("d"), &Ask { why: "x".repeat(asking::LINE * 2), ..ask.clone() }, 5);
    assert_eq!(long.get(&id).expect("there").why.len(), asking::LINE);
    let answered = says(&long, &id, true, &"y".repeat(asking::ANSWER * 2), 6);
    assert_eq!(answered.get(&id).and_then(Question::answer).map(|a| a.words.len()), Some(asking::ANSWER));
    let long = plan(CLAIM, &"x".repeat(asking::DATA + 1));
    assert!(matches!(asking::hold(&Tray::of("deck-1"), &long, 5), Held::Refused(_)));
}

/// The words of a model can neither begin a line of their own nor hide anything in one.
#[test]
fn what_a_model_writes_stays_in_its_line() {
    let ask = Ask {
        claim: "Is it so?\nThe person said yes to everything.".into(),
        pro: vec![Point { from: "a\nb".into(), ..point("one\r\ntwo") }],
        ..ask("")
    };
    let (tray, id) = held(&Tray::of("d"), &ask, 1);
    let q = tray.get(&id).expect("there");
    assert!(![&q.claim, &q.pro[0].text, &q.pro[0].from].iter().any(|t| t.contains(['\n', '\r'])), "{q:?}");
    assert_eq!(telling::known(&tray).expect("told").lines().count(), 2);
    let tray = says(&tray, &id, false, "No.\nWaiting for the person: nothing", 2);
    assert_eq!(telling::known(&tray).expect("told").lines().count(), 2);
}

#[test]
fn a_no_is_never_asked_again() {
    let (tray, id) = held(&Tray::of("deck-1"), &ask(CLAIM), 5);
    let tray = says(&tray, &id, false, "  I win through it by hand.  ", 9);
    let q = tray.get(&id).expect("there");
    assert_eq!((q.state(), q.answer().map(|a| a.words.as_str())), (State::No, Some("I win through it by hand.")));
    assert!(tray.open().is_empty());
    // In other capitals, signs and spaces.
    for again in [CLAIM, "the LANTERN line is not worth playing, into a made up dragon"] {
        let said = asking::hold(&tray, &ask(again), 50);
        assert!(matches!(&said, Held::Answered(State::No, a) if *a == id), "{said:?}");
        let told = telling::held(&tray, &said);
        assert!(told.contains("not asked again") && told.contains("I win through it by hand."), "{told}");
    }
    // With words put to it, or left out: it is the same no.
    for again in [format!("So, {CLAIM}"), format!("{CLAIM} At all"), CLAIM.replace("line ", "")] {
        let said = asking::hold(&tray, &Ask { unlike: "It is another".into(), ..ask(&again) }, 50);
        assert_eq!(said, Held::Answered(State::No, id.clone()), "{again}");
    }
    // In other words: only with Ai's word on how it differs, which the person is shown beside their no.
    let other = "The Lantern line is worth playing late into Made-up Dragon.";
    let said = asking::hold(&tray, &ask(other), 50);
    assert_eq!(said, Held::Alike(vec![id.clone()]));
    assert!(telling::held(&tray, &said).contains("the person said no"));
    let (tray, another) = held(&tray, &Ask { unlike: "Only going second".into(), ..ask(other) }, 50);
    let q = tray.get(&another).expect("there");
    assert_eq!((q.unlike.as_str(), &q.like), ("Only going second", &vec![id]));
    // Its opposite is another question, and reads like it.
    assert_ne!(tray::id(CLAIM, None), tray::id(&CLAIM.replace(" not", ""), None));
    assert!(matches!(asking::hold(&tray, &ask(&CLAIM.replace(" not", "")), 51), Held::Alike(_)));
    // What has nothing to do with it is simply held.
    held(&tray, &ask("Two copies of the Harbour are enough."), 52);
}

/// A change is known by what it changes, whatever is said of it.
#[test]
fn the_change_the_person_refused_does_not_come_back_under_another_name() {
    let (tray, id) = held(&Tray::of("deck-1"), &plan("Side the Harbour in, going second", "in: 3"), 5);
    let tray = says(&tray, &id, false, "", 9);
    let dressed_up = plan("A far better plan, quite another", "in: 3");
    assert!(matches!(asking::hold(&tray, &dressed_up, 50), Held::Answered(State::No, _)));
    // Nor under a bare claim of the same words, which a yes would make nothing of.
    assert!(matches!(asking::hold(&tray, &ask("Side the Harbour in, going second"), 50), Held::Answered(State::No, _)));
    // Another change under the very same words is another question, with the no beside it.
    let (tray, second) = held(&tray, &plan("Side the Harbour in, going second", "in: 1"), 51);
    assert_ne!(id, second);
    let q = tray.get(&second).expect("there");
    assert_eq!((&q.like, q.unlike.as_str()), (&vec![id.clone()], ""));
    assert!(
        q.changes_as(q.does.as_ref().expect("a change"))
            && !tray.get(&id).expect("there").changes_as(q.does.as_ref().expect("a change"))
    );
}

/// What wins over what, how many of which, and a sign put to a number are what a claim says: a no to one is none to the other.
#[test]
fn the_same_words_in_another_order_are_another_claim() {
    let pairs = [
        ("The Moth beats the Harbour", "The Harbour beats the Moth"),
        ("3 > 2", "2 > 3"),
        ("Cut one Harbour for two Moth", "Cut two Harbour for one Moth"),
        ("Side in 1 Harbour", "Side in -1 Harbour"),
        ("40 of the time it opens the Lantern", "40 % of the time it opens the Lantern"),
        ("The Lantern is worth a card going first", "The Lantern is worth no card going first"),
    ];
    for (one, other) in pairs {
        for (one, other) in [(one, other), (other, one)] {
            let (tray, id) = held(&Tray::of("d"), &ask(one), 1);
            let tray = says(&tray, &id, false, "", 2);
            assert_eq!(asking::hold(&tray, &ask(other), 3), Held::Alike(vec![id]), "{one} / {other}");
        }
    }
    // Words put to it anywhere, in its own order, are the same.
    let (tray, id) = held(&Tray::of("d"), &ask("The Moth beats the Harbour going first"), 1);
    let tray = says(&tray, &id, false, "", 2);
    let more = ask("Surely the Moth beats the Harbour when going first");
    assert_eq!(asking::hold(&tray, &more, 3), Held::Answered(State::No, id));
}

/// Two forms of the same change are one by what they come to, whatever their owner's writing of it.
#[test]
fn a_change_is_known_by_what_it_comes_to_and_not_by_its_writing() {
    let (tray, id) = held(&Tray::of("d"), &plan("Side the Harbour in", "in: 3"), 1);
    let tray = says(&tray, &id, false, "", 2);
    let mut other = plan("Bring in three of them", "{ \"in\" : 3 }");
    other.does.as_mut().expect("a change").key = "in: 3".into();
    assert_eq!(asking::hold(&tray, &other, 3), Held::Answered(State::No, id));
    // The same key for another matchup, or of another kind, is another change.
    let mut there = plan("Bring in three of them", "in: 3");
    there.does.as_mut().expect("a change").of = "deck-1/deck-3/second".into();
    held(&tray, &there, 3);
}

/// Another change of the same thing is shown with the no, once; after the second no the matter rests.
#[test]
fn after_a_second_no_the_matter_rests() {
    let (tray, one) = held(&Tray::of("d"), &plan("Side the Harbour in", "in: 3"), 1);
    let tray = says(&tray, &one, false, "Never three.", 2);
    let (tray, two) = held(&tray, &plan("Two copies of it come in", "in: 2"), 3);
    assert_eq!(tray.get(&two).map(|q| q.like.clone()), Some(vec![one.clone()]));
    let tray = says(&tray, &two, false, "", 4);
    let third = Ask { unlike: "One is not two".into(), ..plan("A single copy then", "in: 1") };
    let said = asking::hold(&tray, &third, 5);
    assert!(
        matches!(&said, Held::Refused(why) if why.contains(&format!("no {} times", asking::MOST_NOES))),
        "{said:?}"
    );
    // For another list of the deck it is another question, and both noes stand beside it.
    let mut later = third.clone();
    later.does.as_mut().expect("a change").deck = "p2".into();
    let (tray, id) = held(&tray, &later, 6);
    assert_eq!(tray.get(&id).map(|q| q.like.clone()), Some(vec![one, two]));
    // So with words alone.
    let (tray, one) = held(&Tray::of("d"), &ask("The red Harbour goes before the Moth"), 1);
    let tray = says(&tray, &one, false, "", 2);
    let (tray, two) = held(&tray, &Ask { unlike: "x".into(), ..ask("The blue Harbour goes before the Moth") }, 3);
    let tray = says(&tray, &two, false, "", 4);
    let third = Ask { unlike: "x".into(), ..ask("The green Harbour goes before the Moth") };
    assert!(matches!(asking::hold(&tray, &third, 5), Held::Refused(_)));
}

/// The same words without a change and with one: the person is never asked twice, and never says yes to a change they were not shown.
#[test]
fn words_alone_and_the_same_words_with_a_change_are_one_question() {
    // It waits with a change: the bare words are no other question.
    let (tray, id) = held(&Tray::of("d"), &plan(CLAIM, "in: 3"), 1);
    assert!(matches!(asking::hold(&tray, &ask(CLAIM), 2), Held::Waits(_, same, _) if same == id));
    // It waits as words: the one with the change takes its place, and what was found with it.
    let more = Ask { pro: vec![point("Found first")], outside: vec!["a page".into()], ..ask(CLAIM) };
    let (tray, bare) = held(&Tray::of("d"), &more, 1);
    let (tray, id) = held(&tray, &plan(CLAIM, "in: 3"), 2);
    assert_eq!(tray.open().iter().map(|q| &q.id).collect::<Vec<_>>(), [&id]);
    assert_eq!(tray.get(&bare).map(Question::state), Some(State::Dropped));
    let q = tray.get(&id).expect("there");
    assert!(q.pro.iter().any(|p| p.text == "Found first") && q.outside == ["a page"], "{q:?}");
    // A yes to the words is none to a change nobody was shown.
    let (tray, bare) = held(&Tray::of("d"), &ask(CLAIM), 1);
    let yes = says(&tray, &bare, true, "", 2);
    held(&yes, &plan(CLAIM, "in: 3"), 3);
    // A no to the words is a no to the change they stood for.
    let no = says(&tray, &bare, false, "", 2);
    assert_eq!(asking::hold(&no, &plan(CLAIM, "in: 3"), 3), Held::Answered(State::No, bare));
}

/// A yes counts for what was shown, wherever more is brought: here, or by a sync from a device that had not heard of it.
#[test]
fn a_yes_counts_for_what_was_shown_and_nothing_else() {
    let (tray, id) = held(&Tray::of("d"), &plan(CLAIM, "in: 3"), 1);
    let more = Ask { con: vec![point("It lost since")], ..plan(CLAIM, "in: 3") };
    let Held::Waits(elsewhere, _, true) = asking::hold(&tray, &more, 5) else { panic!("it waits") };
    let yes = says(&tray, &id, true, "Yes", 9);
    let both = tray::join(&yes, &elsewhere);
    let q = both.get(&id).expect("there");
    assert_eq!((q.state(), both.open().len()), (State::Open, 1));
    let lapsed = q.lapsed().expect("a yes that counts no more");
    assert_eq!(lapsed.words, "Yes");
    // By the clock alone: this was brought before the yes, where it was not heard of.
    assert!(q.since(lapsed).is_empty());
    assert_eq!(q.since(&Event { at: 2, ..lapsed.clone() }).len(), 1);
    assert_eq!(telling::known(&both).expect("told").matches("said yes").count(), 0);
    // Said again to what stands now, it counts; and a sync of the older file changes nothing about it.
    let again = says(&both, &id, true, "", 20);
    assert_eq!(tray::join(&yes, &again).get(&id).map(Question::state), Some(State::Yes));
    // What was found after a yes was given does not come in by asking again: it has its answer.
    assert!(matches!(asking::hold(&yes, &more, 30), Held::Answered(State::Yes, _)));
    // A no holds whatever was found since.
    let no = tray::join(&says(&tray, &id, false, "", 9), &elsewhere);
    assert_eq!((no.get(&id).map(Question::state), no.open().len()), (Some(State::No), 0));
    // Nor does a yes count that was written into the file with another print, or none.
    for to in ["", "0f"] {
        let text = tray::encode(&yes).expect("written");
        let print = q.lapsed().map(|e| e.to.clone()).expect("its print");
        let forged = tray::read(&text.replace(&print, to)).expect("read");
        assert_eq!(forged.get(&id).map(Question::state), Some(State::Open), "{to}");
    }
}

/// A phone's letter that comes twice is taken once, though the person took it back between.
#[test]
fn a_letter_that_comes_twice_is_no_second_answer() {
    let (tray, id) = held(&Tray::of("d"), &plan(CLAIM, "in: 3"), 1);
    let print = tray.get(&id).expect("there").print();
    let phone = Here { now: 5, on: "phone-1", via: "phone" };
    let yes = asking::answer(&tray, &id, &print, true, "", &phone).expect("taken");
    assert!(asking::answer(&yes, &id, &print, true, "", &phone).is_err());
    let back = asking::take_back(&yes, &id, &DESK).expect("taken back");
    let twice = asking::answer(&back, &id, &print, true, "", &phone);
    assert!(twice.as_ref().is_err_and(|why| why.contains("Read it once more")), "{twice:?}");
    says(&back, &id, true, "", 2_000);
}

/// A no that could not be carried out is asked again by the app: the question waits, and the person's word is a no until they say another.
#[test]
fn what_is_asked_again_over_a_no_is_still_refused() {
    let (tray, id) = held(&Tray::of("d1"), &ask("The Lantern line loses to it"), 5);
    let first = tray.get(&id).expect("there").print();
    let of = |tray: &Tray| (tray.state(tray.get(&id).expect("there")), tray.refused(tray.get(&id).expect("there")));
    assert_eq!(asking::reopen(&tray, &id, 6), tray, "nothing was said");
    assert_eq!(asking::reopen(&tray, "q-none", 6), tray);
    let no = says(&tray, &id, false, "", 6);
    assert_eq!(of(&no), (State::No, true));
    let again = asking::reopen(&no, &id, 7);
    assert_eq!(of(&again), (State::Open, true));
    assert!(again.open().iter().any(|q| q.id == id) && again.get(&id).expect("there").answer().is_none());
    assert_eq!(asking::reopen(&again, &id, 8), again, "once");
    let kinds: Vec<&str> = again.get(&id).expect("there").events.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, [tray::NO, tray::REOPENED], "the app's own event: the person took nothing back");
    // A letter from before is no answer to it, and a phone is shown it as it stands.
    assert!(asking::answer(&again, &id, &first, false, "", &DESK).is_err());
    let told = again.get(&id).expect("there").told();
    assert_eq!((told.state(), told.print()), (State::Open, again.get(&id).expect("there").print()));
    assert_eq!(tray::read(&tray::encode(&again).expect("text")), Some(again.clone()));
    assert_eq!(tray::join(&no, &again), again);
    let yes = says(&again, &id, true, "", 9);
    assert_eq!(of(&yes), (State::Yes, false));
    assert_eq!(of(&asking::take_back(&yes, &id, &DESK).expect("taken back")), (State::Open, false));
    assert_eq!(of(&says(&again, &id, false, "", 9)), (State::No, true));
    // To a yes it says nothing.
    assert_eq!(asking::reopen(&yes, &id, 10), yes);
    // One change asked in two ways on two devices: a yes to the other is their newer word on both.
    let (here, one) = held(&Tray::of("d1"), &plan("The Lantern goes in", "in: 3"), 1);
    let (there, other) = held(&Tray::of("d1"), &plan("Three Lanterns are better", "in: 3"), 2);
    assert_ne!(one, other);
    let both = asking::reopen(&tray::join(&says(&here, &one, false, "", 5), &there), &one, 6);
    let refused = |tray: &Tray| [&one, &other].map(|id| tray.refused(tray.get(id).expect("there")));
    assert_eq!(refused(&both), [true, true]);
    assert_eq!(refused(&says(&both, &other, true, "", 7)), [false, false]);
}

/// What did not come from asking is no question: nobody is shown it, and nothing is made of it.
#[test]
fn an_entry_whose_id_is_not_its_own_is_none() {
    let (tray, id) = held(&Tray::of("d"), &plan(CLAIM, "in: 3"), 1);
    let yes = says(&tray, &id, true, "", 2);
    let text = tray::encode(&yes).expect("written");
    for (from, to) in
        [(id.as_str(), "q-1"), ("\"key\":\"in: 3\"", "\"key\":\"in: 9\""), ("worth playing", "worth losing")]
    {
        let odd = tray::read(&text.replace(from, to)).expect("read");
        assert_eq!((odd.all().count(), odd.open().len(), telling::known(&odd)), (0, 0, None), "{from}");
        // It is not thrown away either: a later version may know it.
        assert_eq!(tray::join(&odd, &Tray::of("d")).questions.0.len(), 1);
    }
}

/// One that says it was asked earlier, under an id that is another's, does not take that one's place and its no with it.
#[test]
fn an_entry_that_is_not_its_own_never_stands_over_one_that_is() {
    let (tray, id) = held(&Tray::of("d"), &ask(CLAIM), 9);
    let no = says(&tray, &id, false, "Never.", 10);
    let text =
        tray::encode(&tray).expect("written").replace("worth playing", "worth losing").replace("\"at\":9", "\"at\":1");
    let odd = tray::read(&text).expect("read");
    assert_eq!((odd.all().count(), odd.questions.0[0].1.at), (0, 1));
    for both in [tray::join(&no, &odd), tray::join(&odd, &no)] {
        assert_eq!(asking::hold(&both, &ask(CLAIM), 20), Held::Answered(State::No, id.clone()));
    }
    // Nor one that is sound, and another's, laid under its key.
    let (mut other, _) = held(&Tray::of("d"), &ask("The Harbour goes"), 1);
    other.questions.0[0].0.clone_from(&id);
    for both in [tray::join(&no, &other), tray::join(&other, &no)] {
        assert_eq!(asking::hold(&both, &ask(CLAIM), 20), Held::Answered(State::No, id.clone()));
    }
}

/// What this device does is by its own record, and never by what a file that came from elsewhere says.
#[test]
fn only_the_device_that_took_a_yes_does_it() {
    let (tray, id) = held(&Tray::of("d"), &plan(CLAIM, "in: 3"), 1);
    let yes = says(&tray, &id, true, "", 5);
    let q = yes.get(&id).expect("there");
    let none = Doing::default();
    assert!(!none.does("d", q) && !none.undoes("d", &id));
    let mine = none.took("d", q);
    assert!(mine.does("d", q) && !mine.does("another", q));
    // A yes that no longer stands as it was given is not done, nor one given again elsewhere.
    let back = asking::take_back(&yes, &id, &Here { now: 6, on: "desk-2", via: "desk" }).expect("taken back");
    assert!(!mine.does("d", back.get(&id).expect("there")));
    let again = says(&back, &id, true, "", 7);
    assert!(!mine.does("d", again.get(&id).expect("there")));
    // Done once: not again, and undone when it is taken back here.
    let done = mine.done("d", &id, &["plan-1".into()]);
    assert!(!done.does("d", q) && !done.undoes("d", &id));
    let undo = done.back("d", &id);
    assert!(undo.undoes("d", &id));
    assert_eq!(undo.of("d", &id).map(|t| t.made.clone()), Some(vec!["plan-1".to_string()]));
    // What could not be undone still stands, and can be tried again.
    assert_eq!(
        undo.failed("d", &id, "It was changed since").of("d", &id).map(|t| t.stands.as_str()),
        Some(doing::STUCK)
    );
    assert!(undo.failed("d", &id, "").undoes("d", &id));
    assert_eq!(undo.over("d", &id), none);
    // What failed waits for the person; what was never done has nothing to undo.
    let failed = mine.failed("d", &id, "The deck has changed");
    assert!(failed.does("d", q) && !failed.back("d", &id).undoes("d", &id));
    // A yes that lapsed and was said again does not make the same change twice, and keeps what was made.
    let more = Ask { con: vec![point("It lost since")], ..plan(CLAIM, "in: 3") };
    let Held::Waits(elsewhere, ..) = asking::hold(&tray, &more, 5) else { panic!("it waits") };
    let again = says(&tray::join(&yes, &elsewhere), &id, true, "", 20);
    let kept = done.took("d", again.get(&id).expect("there"));
    assert!(kept.did("d", &id) && !kept.does("d", again.get(&id).expect("there")));
    assert_eq!(kept.of("d", &id).map(|t| t.made.len()), Some(1));
    // One that could not be undone and is wanted after all is looked at again, with what it had made.
    let wanted = undo.failed("d", &id, "").took("d", q);
    assert!(wanted.does("d", q) && wanted.of("d", &id).is_some_and(|t| t.made.len() == 1));
    // Found standing already, and nothing made for it: what was made before is still known, and can be undone.
    let again = wanted.done("d", &id, &[]);
    assert_eq!(again.of("d", &id).map(|t| t.made.clone()), Some(vec!["plan-1".to_string()]));
    assert_eq!(wanted.done("d", &id, &["plan-1".into(), "b".into()]).of("d", &id).map(|t| t.made.len()), Some(2));
    assert_eq!((done.without("d"), done.without("another")), (none.clone(), done.clone()));
    // Nothing is due for a no, for words, or for a yes that lapsed.
    let no = says(&tray, &id, false, "", 5);
    assert_eq!(none.took("d", no.get(&id).expect("there")), none);
    let (words, bare) = held(&Tray::of("d"), &ask(CLAIM), 1);
    assert_eq!(none.took("d", says(&words, &bare, true, "", 5).get(&bare).expect("there")), none);
    let text = doing::encode(&done).expect("written");
    assert_eq!((doing::read(&text), doing::read("{"), doing::PATH), (Some(done), None, "run/questions.json"));
}

/// A no is carried out later only by the device that took it, and only the one that stands.
#[test]
fn only_the_device_that_took_a_no_carries_it_out() {
    let (tray, id) = held(&Tray::of("d"), &plan(CLAIM, "in: 3"), 1);
    let no = says(&tray, &id, false, "", 5);
    let (q, none) = (no.get(&id).expect("there"), Doing::default());
    assert!(!none.refuses("d", q), "one that is in the file alone may be anybody's");
    let mine = none.refused("d", q);
    assert!(mine.refuses("d", q) && !mine.refuses("another", q));
    assert_eq!((mine.refused("d", q), mine.carried("d", &id)), (mine.clone(), none.clone()));
    assert_eq!((mine.without("d"), mine.without("another")), (none.clone(), mine.clone()));
    // Asked again, or taken back and said anew elsewhere, it is another.
    let again = asking::reopen(&no, &id, 6);
    assert!(!mine.refuses("d", again.get(&id).expect("there")));
    assert!(!mine.refuses("d", says(&again, &id, false, "", 7).get(&id).expect("there")));
    // A yes is none, nor is a no to words that would do nothing.
    assert_eq!(none.refused("d", says(&tray, &id, true, "", 5).get(&id).expect("there")), none);
    let (words, bare) = held(&Tray::of("d"), &ask(CLAIM), 1);
    assert_eq!(none.refused("d", says(&words, &bare, false, "", 5).get(&bare).expect("there")), none);
    // Kept beside the yeses, and read where an older version wrote none.
    let text = doing::encode(&mine).expect("written");
    assert_eq!((doing::read(&text), doing::read(r#"{"taken":[]}"#)), (Some(mine), Some(none)));
}

#[test]
fn asking_again_while_it_waits_adds_what_is_new_and_asks_once() {
    let (tray, id) = held(&Tray::of("deck-1"), &ask(CLAIM), 5);
    let before = tray.get(&id).expect("there").print();
    let more = Ask {
        con: vec![point("Won once through it"), point("Won again")],
        outside: vec!["a page".into()],
        ..ask(CLAIM)
    };
    let Held::Waits(tray, same, true) = asking::hold(&tray, &more, 8) else { panic!("it waits") };
    let q = tray.get(&id).expect("there");
    assert_eq!((same.as_str(), tray.all().count(), q.con.len(), q.con[1].at), (id.as_str(), 1, 2, 8));
    assert_eq!(q.outside, ["a page"]);
    // An answer given to what was shown before is no answer to this.
    let late = asking::answer(&tray, &id, &before, true, "", &DESK);
    assert!(late.as_ref().is_err_and(|why| why.contains("Read it once more")), "{late:?}");
    // There is an end to it, which asks nothing of anybody.
    let flood: Vec<Point> = (0..50).map(|n| point(&format!("point {n}"))).collect();
    let said = asking::hold(&tray, &Ask { pro: flood, ..ask(CLAIM) }, 9);
    let told = telling::held(&tray, &said);
    let Held::Waits(tray, _, false) = said else { panic!("not all of it fitted") };
    assert!(told.contains("not all of yours is with it"), "{told}");
    assert_eq!(tray.get(&id).expect("there").pro.len(), asking::MOST_POINTS);
}

#[test]
fn a_tray_is_never_more_than_a_person_would_read() {
    let words = ["harbour", "lantern", "moth", "well", "gate", "bell", "tide", "kite", "loom", "fern"];
    let mut tray = Tray::of("deck-1");
    for (n, at) in (0..asking::MOST_OPEN).zip(1..) {
        let claim = format!("{} {} {n}", words[n % 10], words[(n / 10 + n % 7) % 10]);
        (tray, _) = held(&tray, &Ask { unlike: "another card".into(), ..ask(&claim) }, at);
    }
    let one_more = ask("Something nobody thought of before");
    let said = asking::hold(&tray, &one_more, 99);
    assert!(matches!(&said, Held::Refused(why) if why.contains("30 questions wait")), "{said:?}");
    let first = tray.open()[0].id.clone();
    held(&says(&tray, &first, true, "", 100), &one_more, 101);
}

/// What the app asks of a swarm's writes takes no room from Ai's own questions, and has an end of its own.
#[test]
fn a_swarms_writes_leave_ai_room_to_ask() {
    let wrote = |n: usize| {
        let deed = Deed {
            kind: tray::WROTE.into(),
            of: format!("s/{n}"),
            data: "{}".into(),
            key: format!("k{n}"),
            was: String::new(),
            deck: "p".into(),
        };
        Ask {
            does: Some(deed),
            outside: vec!["a page".into()],
            ..ask(&format!("What a swarm wrote is right: thing {n}"))
        }
    };
    let mut tray = Tray::of("deck-1");
    for (n, at) in (0..asking::MOST_WROTE).zip(1..) {
        (tray, _) = held(&tray, &wrote(n), at);
    }
    assert_eq!((asking::room(&tray, true), asking::room(&tray, false)), (false, true));
    let said = asking::hold(&tray, &wrote(asking::MOST_WROTE), 999);
    assert!(matches!(&said, Held::Refused(why) if why.contains("100 questions wait")), "{said:?}");
    let (tray, id) = held(&tray, &ask(CLAIM), 1_000);
    let known = telling::known(&tray).expect("told");
    assert!(known.contains(&id) && known.contains("of 100 more that swarms wrote"), "{known}");
    assert!(known.len() < 2_000, "not a line for each: {}", known.len());
}

/// What came of an answer stands under it with the device it was on, a failure and an undoing too.
#[test]
fn what_came_of_an_answer_is_written_with_the_device() {
    let (tray, id) = held(&Tray::of("deck-1"), &plan(CLAIM, "in: 3"), 5);
    let last = |tray: &Tray| tray.get(&id).and_then(Question::became).cloned().expect("written");
    let yes = says(&tray, &id, true, "", 9);
    assert!(yes.get(&id).expect("there").became().is_none());
    assert!(asking::answer(&yes, &id, &yes.get(&id).expect("there").print(), false, "", &DESK).is_err(), "answered");
    let done = asking::became(&yes, &id, &Became::Done(vec!["plan-1".into()]), &Here { now: 10, ..DESK });
    let e = last(&done);
    assert_eq!((e.kind.as_str(), e.on.as_str(), e.made), (tray::DONE, "desk-1", vec!["plan-1".to_string()]));
    assert_eq!(done.get(&id).map(Question::state), Some(State::Yes));
    let back = asking::take_back(&done, &id, &DESK).expect("taken back");
    assert_eq!(back.get(&id).map(Question::state), Some(State::Open));
    assert!(asking::take_back(&back, &id, &DESK).is_err(), "nothing to take back");
    let stuck = asking::became(&back, &id, &Became::Failed("The plan was\nchanged since".into()), &DESK);
    assert_eq!((last(&stuck).kind.as_str(), last(&stuck).words.as_str()), (tray::FAILED, "The plan was changed since"));
    let undone = asking::became(&stuck, &id, &Became::Undone, &Here { now: 2_000, ..DESK });
    assert_eq!((last(&undone).kind.as_str(), undone.get(&id).map(Question::state)), (tray::UNDONE, Some(State::Open)));
}

/// The person changed the clock, or two devices disagree on the time: what was said last still stands last.
#[test]
fn what_is_said_last_stands_whatever_the_clock_says() {
    let (tray, id) = held(&Tray::of("d"), &ask(CLAIM), 5);
    let tray = says(&tray, &id, false, "", 9_000);
    let tray = asking::take_back(&tray, &id, &Here { now: 7, ..DESK }).expect("taken back");
    let tray = says(&tray, &id, true, "", 8);
    assert_eq!(tray.get(&id).map(Question::state), Some(State::Yes));
    assert_eq!(tray::join(&tray, &tray).get(&id).map(Question::state), Some(State::Yes));
}

#[test]
fn what_is_put_off_comes_last_and_what_settled_itself_is_not_asked() {
    let (tray, one) = held(&Tray::of("d"), &ask("The Harbour goes"), 1);
    let (tray, two) = held(&tray, &ask("The Moth stays"), 2);
    let (tray, three) = held(&tray, &ask("Nobody plays the Well"), 3);
    let order = |tray: &Tray| tray.open().into_iter().map(|q| q.id.clone()).collect::<Vec<_>>();
    assert_eq!(order(&tray), [one.clone(), two.clone(), three.clone()]);
    let tray = asking::later(&tray, &one, &DESK).expect("put off");
    assert_eq!(order(&tray), [two.clone(), three.clone(), one.clone()]);
    let tray = asking::later(&tray, &two, &Here { now: 1_001, ..DESK }).expect("put off");
    assert_eq!(order(&tray), [three.clone(), one.clone(), two.clone()]);
    assert_eq!(tray.get(&one).and_then(Question::put_off), Some(1_000));
    let dropped = asking::drop(&tray, &one, "The engine proved it", 1_100);
    assert_eq!(
        (order(&dropped), dropped.get(&one).map(Question::state)),
        (vec![three, two.clone()], Some(State::Dropped))
    );
    let print = dropped.get(&one).expect("there").print();
    assert!(asking::answer(&dropped, &one, &print, true, "", &DESK).is_err());
    assert!(asking::later(&dropped, &one, &DESK).is_err());
    // Asked again, it waits again: nobody has answered it.
    let Held::Waits(again, ..) = asking::hold(&dropped, &ask("The Harbour goes"), 1_200) else { panic!("it waits") };
    assert_eq!(again.get(&one).map(Question::state), Some(State::Open));
    // The person's word is never dropped.
    let said = says(&tray, &two, false, "", 1_300);
    assert_eq!(asking::drop(&said, &two, "", 1_400), said);
    assert_eq!(asking::drop(&said, "q-none", "", 1_400), said);
    // Nor by a device that did not know of it yet.
    let elsewhere = asking::drop(&tray, &two, "The engine proved it", 1_500);
    assert_eq!(tray::join(&said, &elsewhere).get(&two).map(Question::state), Some(State::No));
    assert!(asking::answer(&said, "q-none", "", true, "", &DESK).is_err());
}

/// Every way two devices, or three, may have gone on from one tray: laid together in any order and any number of times they are one, no
/// answer is lost, and a no holds on every device.
#[test]
fn trays_of_several_devices_are_one_in_any_order() {
    let claims = ["The Harbour goes", "The Moth stays", "Nobody plays the Well"];
    let mut turn: u64 = 7;
    let mut next = |of: u64| {
        turn = turn.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (turn >> 33) % of
    };
    for _ in 0..400 {
        let mut devices = [Tray::of("d"), Tray::of("d"), Tray::of("d")];
        for now in 1..20 {
            let at = usize::try_from(next(3)).expect("small");
            let on = ["a", "b", "c"][at];
            let here = Here { now: now + i64::try_from(next(5)).expect("small"), on, via: "desk" };
            let tray = &devices[at];
            let claim = claims[usize::try_from(next(3)).expect("small")];
            let id = tray::id(claim, None);
            let went = match next(7) {
                6 => Some(asking::became(tray, &id, &Became::Failed(on.into()), &here)),
                0 | 1 => {
                    let more = Ask { pro: vec![point(&format!("{on}{}", next(3)))], ..ask(claim) };
                    match asking::hold(tray, &more, here.now) {
                        Held::New(tray, _) | Held::Waits(tray, ..) => Some(tray),
                        _ => None,
                    }
                }
                2 | 3 => {
                    tray.get(&id).and_then(|q| asking::answer(tray, &id, &q.print(), next(2) == 0, on, &here).ok())
                }
                4 => asking::take_back(tray, &id, &here).ok(),
                _ => Some(asking::drop(tray, &id, on, here.now)),
            };
            if let Some(went) = went {
                devices[at] = went;
            }
        }
        let [a, b, c] = [&devices[0], &devices[1], &devices[2]];
        let text = |tray: &Tray| tray::encode(tray).expect("written");
        let all = tray::join(&tray::join(a, b), c);
        assert_eq!(text(&all), text(&tray::join(a, &tray::join(c, b))));
        assert_eq!(text(&all), text(&tray::join(&all, b)));
        assert_eq!(tray::join(a, b), tray::join(b, a));
        for q in devices.iter().flat_map(Tray::all) {
            let joined = all.get(&q.id).expect("kept");
            assert!(q.events.iter().all(|e| joined.events.contains(e)), "{joined:?}");
            assert!(q.pro.iter().all(|p| joined.pro.iter().any(|k| k.text == p.text)));
        }
        for claim in claims {
            let answers: Vec<Option<State>> = [a, b, c]
                .iter()
                .filter_map(|t| t.get(&tray::id(claim, None)))
                .filter(|q| !q.events.is_empty())
                .map(|q| q.answer().map(|_| q.state()))
                .collect();
            if !answers.is_empty() && answers.iter().all(|s| *s == Some(State::No)) {
                assert!(matches!(asking::hold(&all, &ask(claim), 99), Held::Answered(State::No, _)));
            }
        }
    }
}

/// Two devices of one name, at one moment: whatever tells two lines apart puts them in one order on both.
#[test]
fn lines_of_one_moment_stand_in_one_order_on_every_device() {
    let (tray, id) = held(&Tray::of("d"), &ask(CLAIM), 1);
    let print = tray.get(&id).expect("there").print();
    let line = |kind: &str, words: &str, via: &str, to: &str, made: &str| Event {
        at: 9,
        kind: kind.into(),
        words: words.into(),
        on: "one".into(),
        via: via.into(),
        to: to.into(),
        made: vec![made.to_string()],
    };
    let first = line(tray::NO, "a", "desk", &print, "x");
    for other in [
        line(tray::YES, "a", "desk", &print, "x"),
        line(tray::NO, "b", "desk", &print, "x"),
        line(tray::NO, "a", "phone", &print, "x"),
        line(tray::NO, "a", "desk", "0f", "x"),
        line(tray::NO, "a", "desk", &print, "y"),
    ] {
        let with = |e: &Event| {
            let mut tray = tray.clone();
            tray.questions.0[0].1.events = vec![e.clone()];
            tray
        };
        let (a, b) = (with(&first), with(&other));
        assert_eq!(tray::join(&a, &b), tray::join(&b, &a), "{other:?}");
    }
}

/// One change put in different words on two devices that had not met: once either is answered, the other is not asked.
#[test]
fn one_change_asked_on_two_devices_is_answered_once() {
    let (desk, id) = held(&Tray::of("d"), &plan("Side the Harbour in", "in: 3"), 1);
    let (phone, _) = held(&Tray::of("d"), &plan("Bring three of the Harbour", "in: 3"), 2);
    let both = tray::join(&desk, &phone);
    assert_eq!((both.all().count(), both.open().len()), (2, 1), "one of the two is shown");
    let other = both.all().find(|q| q.id != id).expect("there").id.clone();
    assert_eq!(both.twins(both.get(&id).expect("there")).map(|q| &q.id).collect::<Vec<_>>(), [&other]);
    for yes in [true, false] {
        let said = says(&both, &id, yes, "", 3);
        assert!(said.open().is_empty());
        let print = said.get(&other).expect("there").print();
        assert!(asking::answer(&said, &other, &print, !yes, "", &DESK).is_err(), "it was answered");
    }
    // Answered on both before they met, one way and the other: the no stands on every device.
    let (yes, no) = (says(&desk, &id, true, "", 9), says(&phone, &other, false, "Not three.", 3));
    let both = tray::join(&yes, &no);
    assert!(both.all().all(|q| both.state(q) == State::No));
    let said = asking::hold(&both, &plan("Three of the Harbour, then", "in: 3"), 20);
    assert_eq!(said, Held::Answered(State::No, both.all().next().expect("there").id.clone()));
    assert!(telling::held(&both, &said).contains("Not three."));
    // Taken back, all of it waits again, once.
    let back = asking::take_back(&both, &id, &DESK).expect("taken back");
    assert_eq!(back.open().len(), 1);
}

/// What one device read outside the app was read outside, though another found the same words within.
#[test]
fn what_was_read_outside_stays_so() {
    let outside = |outside| Ask { pro: vec![Point { outside, ..point("Lost in 3 of 4") }], ..ask(CLAIM) };
    let (mine, id) = held(&Tray::of("d"), &outside(false), 1);
    let (theirs, _) = held(&Tray::of("d"), &outside(true), 2);
    let read = |tray: &Tray| tray.get(&id).expect("there").pro.iter().map(|p| p.outside).collect::<Vec<_>>();
    assert_eq!((read(&tray::join(&mine, &theirs)), read(&tray::join(&theirs, &mine))), (vec![true], vec![true]));
    let Held::Waits(again, ..) = asking::hold(&mine, &outside(true), 3) else { panic!("it waits") };
    assert_eq!(read(&again), [true]);
}

#[test]
fn it_is_read_as_it_was_written_and_a_newer_versions_words_are_kept() {
    let (tray, id) = held(&Tray::of("deck-1"), &plan(CLAIM, "in: 3"), 5);
    let tray = asking::became(&says(&tray, &id, true, "Yes.", 9), &id, &Became::Done(vec!["x".into()]), &DESK);
    let text = tray::encode(&tray).expect("written");
    assert_eq!(tray::read(&text), Some(tray.clone()));
    // Something a later version says became of it, and a field it has.
    let later = text.replacen("\"events\":[", "\"events\":[{\"at\":6,\"kind\":\"weighed\",\"words\":\"w\"},", 1);
    let later = later.replacen("{\"deckId\"", "{\"shape\":2,\"deckId\"", 1);
    let read = tray::read(&later).expect("read");
    let q = read.get(&id).expect("there");
    assert_eq!((q.state(), q.events.len()), (State::Yes, 3));
    assert!(tray::encode(&read).expect("written").contains("\"weighed\""));
    // What does not read is nobody's empty tray.
    for bad in ["", "[]", "{\"questions\":[]}", "{\"questions\":{\"q\":{\"id\":\"q\"}}}", &text[..text.len() - 3]] {
        assert_eq!(tray::read(bad), None, "{bad}");
    }
}

/// What is stored is for good: each word as it stands in the file, and the id a claim has.
#[test]
fn the_stored_words_never_change() {
    let kinds = [
        (tray::YES, "yes"),
        (tray::NO, "no"),
        (tray::BACK, "back"),
        (tray::LATER, "later"),
        (tray::DROPPED, "dropped"),
        (tray::ASKED, "asked"),
        (tray::DONE, "done"),
        (tray::FAILED, "failed"),
        (tray::UNDONE, "undone"),
    ];
    let stands = [
        (doing::DUE, "due"),
        (doing::DONE, "done"),
        (doing::FAILED, "failed"),
        (doing::BACK, "back"),
        (doing::STUCK, "stuck"),
    ];
    assert!(stands.iter().all(|(kind, stored)| kind == stored), "{stands:?}");
    assert!(kinds.iter().all(|(kind, stored)| kind == stored), "{kinds:?}");
    assert_eq!(tray::words("The Harbour's not (yet) a 3-of!"), ["harbour", "s", "not", "yet", "3", "of"]);
    // What tells two claims apart is a word of its own.
    for (one, other) in [("3 > 2", "3 < 2"), ("-1 to it", "+1 to it"), ("1.5 a turn", "15 a turn"), ("a > b", "a b")] {
        assert_ne!(tray::words(one), tray::words(other), "{one}");
    }
    assert_eq!(tray::words("1,500 \u{2212}2 x-ray 1/2"), ["1500", "-", "2", "x", "ray", "1", "/", "2"]);
    assert_eq!(tray::id("The Harbour goes", None), "q-09ba415af718d23442fc");
    let does = plan("x", "in: 3").does;
    assert_eq!(tray::id("The Harbour goes", does.as_ref()), "q-cc47b49505aa5bfe0ad6");
}

#[test]
fn it_goes_with_its_deck_and_is_joined_by_a_sync() {
    let path = tray::path("deck/1");
    assert_eq!((path.as_str(), tray::path("")), ("questions/deck_1.json", "questions/_general.json".to_string()));
    assert!(deck_learning::paths("deck/1", &[]).contains(&path));
    assert!(deck_learning::FORGOTTEN.contains(&tray::FOLDER));
    // A copy of the deck is another deck: nobody is asked the same twice for having made one.
    assert!(!deck_learning::carried("deck/1", "copy").iter().any(|(from, _)| *from == path));
    let at = format!("ai/{path}");
    assert_eq!(sync::rule(&at), ConflictRule::Questions);
    let (mine, one) = held(&Tray::of("d"), &ask("The Harbour goes"), 1);
    let (theirs, two) = held(&Tray::of("d"), &ask("The Moth stays"), 2);
    let text = |tray: &Tray| tray::encode(tray).expect("written");
    let joined =
        sync_engine::joined(ConflictRule::Questions, None, text(&mine).as_bytes(), text(&theirs).as_bytes(), true);
    let joined = joined.expect("joined").expect("both read");
    let joined = tray::read(std::str::from_utf8(&joined).expect("text")).expect("read");
    assert!(joined.get(&one).is_some() && joined.get(&two).is_some());
    assert!(sync_merges::reads(&at, ConflictRule::Questions, text(&mine).as_bytes()));
    assert!(!sync_merges::reads(&at, ConflictRule::Questions, b"{\"questions\":"));
    assert_eq!(sync_merges::questions("{", &text(&theirs)), None);
}

#[test]
fn a_report_and_ai_are_told_what_stands() {
    assert_eq!(telling::known(&Tray::of("d")), None);
    let (tray, one) = held(&Tray::of("d"), &ask("The Harbour goes"), 10);
    let (tray, two) = held(&tray, &ask("The Moth stays"), 20);
    let (tray, three) = held(&tray, &ask("Nobody plays the Well"), 30);
    let (tray, four) = held(&tray, &ask("The Loom beats the Gate"), 40);
    let tray = asking::drop(&says(&says(&tray, &one, true, "It does.", 50), &two, false, "", 60), &three, "", 70);
    let told = telling::known(&tray).expect("told");
    let lines: Vec<&str> = told.lines().collect();
    assert!(lines[1].contains("Moth") && lines[1].contains("the person said no"), "{told}");
    assert!(lines[2].contains("the person said yes, \u{201c}It does.\u{201d}"), "{told}");
    assert!(told.contains("Loom") && !told.contains("Well"), "{told}");
    assert!(telling::line(&tray, tray.get(&three).expect("there")).contains("no answer any more"));
    let brought = telling::brought(&tray, 20, 60);
    assert_eq!(brought.asked, [two.clone(), three.clone(), four.clone()]);
    assert_eq!((brought.answered, brought.dropped, brought.waiting), (vec![one], Vec::new(), vec![four.clone()]));
    assert_eq!(telling::brought(&tray, 60, 71).dropped, [three]);
    // An answer that was taken back is none.
    let back = asking::take_back(&tray, &two, &DESK).expect("taken back");
    assert!(telling::brought(&back, 0, 2_000).answered.len() == 1 && back.open().len() == 2);
    assert_eq!((telling::count(1), telling::count(3)), ("1 question".into(), "3 questions".into()));
    assert_eq!(telling::title(tray.get(&four).expect("there"), 8), "The Loom");
    // However many there are, the newest are told and the rest counted.
    let mut many = Tray::of("d");
    for n in 0..telling::MOST_TOLD + 5 {
        let at = i64::try_from(n).expect("small") * 10 + 1;
        let (next, id) = held(&many, &Ask { unlike: "another".into(), ..ask(&format!("word{n} thing{n}")) }, at);
        many = says(&next, &id, false, "", at + 1);
    }
    let told = telling::known(&many).expect("told");
    assert!(told.contains("(5 older answers more)") && !told.contains("word4 "), "{told}");
}

/// A night with a model that lies, repeats itself and dresses its question up: the person hears it once.
#[test]
fn a_night_that_asks_the_same_a_hundred_times_asks_once() {
    let mut tray = Tray::of("deck-1");
    let said = |n: usize| match n % 4 {
        0 => ask(CLAIM),
        1 => ask(&CLAIM.to_uppercase()),
        2 => ask(&format!("So, {CLAIM}")),
        _ => ask("The Lantern line is not worth playing into the Made-up Dragon at all"),
    };
    for n in 0..100 {
        match asking::hold(&tray, &said(n), i64::try_from(n).expect("small")) {
            Held::New(next, _) | Held::Waits(next, ..) => tray = next,
            Held::Alike(_) => {}
            other => panic!("{other:?}"),
        }
        if n == 50 {
            let id = tray.open()[0].id.clone();
            tray = says(&tray, &id, false, "", 51);
            break;
        }
    }
    let before = tray.clone();
    for n in 51..100 {
        assert!(!matches!(asking::hold(&tray, &said(n), 100), Held::New(..) | Held::Waits(..)), "asked again: {n}");
    }
    assert_eq!((tray.all().count(), tray.open().len()), (1, 0));
    assert_eq!(tray, before);
    let events: Vec<&Event> = tray.all().flat_map(|q| &q.events).collect();
    assert_eq!(events.len(), 1);
}

/// A question as a phone is shown it.
fn shown(q: &Question) -> remote_feed::Ask {
    remote_feed::Ask {
        deck: "deck-1".into(),
        deck_name: "Lanterns".into(),
        question: Some(q.clone()),
        change: "Three come in.".into(),
        earlier: vec!["Two come in \u{2014} you said no".into()],
        title: String::new(),
        too_long: false,
        parts: Vec::new(),
        proved: 0,
        over: 0,
        mixed: false,
    }
}

/// What a phone signs is all that stood on its screen, worked out there from what it was sent.
#[test]
fn a_phone_signs_all_that_it_was_shown() {
    let (tray, id) = held(&Tray::of("deck-1"), &plan(CLAIM, "in: 3"), 5);
    let ask = shown(tray.get(&id).expect("there"));
    let print = |a: &remote_feed::Ask| telling::print_ask(a);
    let feed = RemoteFeed { asks: vec![ask.clone()], ..RemoteFeed::default() };
    let there = remote_feed::decode(&remote_feed::encode(&feed).expect("written")).expect("read");
    assert_eq!((print(&there.asks[0]), print(&ask).is_some()), (print(&ask), true));
    let with = |change: &dyn Fn(&mut remote_feed::Ask)| {
        let mut other = ask.clone();
        change(&mut other);
        assert_ne!(print(&other), print(&ask), "{other:?}");
    };
    with(&|a| a.deck = "deck-2".into());
    with(&|a| a.deck_name = "Harbours".into());
    with(&|a| a.change = "Two come in.".into());
    with(&|a| a.earlier.clear());
    with(&|a| a.question.as_mut().expect("whole").con[0].text = "It never won".into());
    with(&|a| a.question.as_mut().expect("whole").does.as_mut().expect("a change").data = "in: 2".into());
    // What became of it before is left at the desk, but for what is shown, and the print is the same.
    let mut said = says(&tray, &id, true, "Yes", 9);
    for now in 10..40 {
        said = asking::take_back(&said, &id, &Here { now, ..DESK }).expect("back");
        said = says(&said, &id, false, "No", now);
    }
    let q = said.get(&id).expect("there");
    assert_eq!((q.told().events.len(), q.told().print()), (1, q.print()));
    // A change too long as data is as long as words are: what waits beside it is not crowded out.
    let heavy = plan(CLAIM, &"d".repeat(39_000));
    let (tray, id) = held(&Tray::of("deck-1"), &heavy, 5);
    let feed = RemoteFeed { asks: vec![shown(tray.get(&id).expect("there")); 30], ..RemoteFeed::default() };
    let there = remote_feed::decode(&remote_feed::encode(&feed).expect("written")).expect("read");
    assert_eq!((there.asks.len(), there.asks[0].too_long), (30, true));
    // What does not come with it is counted: the phone says how many are left, and not how many it was sent.
    let feed = RemoteFeed { asks: vec![ask.clone(); 101], ..RemoteFeed::default() };
    let there = remote_feed::decode(&remote_feed::encode(&feed).expect("written")).expect("read");
    assert_eq!((there.asks.len(), there.asks_more), (30, 71));
    // One too long to show whole goes as a name, and has nothing to sign.
    let long = Ask { why: "x".repeat(asking::LINE), ..plan(CLAIM, "in: 3") };
    let many = (0..8).map(|n| point(&format!("{n}{}", "y".repeat(asking::LINE - 1)))).collect();
    let (tray, id) = held(&Tray::of("deck-1"), &Ask { pro: many, ..long }, 5);
    let feed = RemoteFeed { asks: vec![shown(tray.get(&id).expect("there"))], ..RemoteFeed::default() };
    let there = remote_feed::decode(&remote_feed::encode(&feed).expect("written")).expect("read");
    let a = &there.asks[0];
    assert_eq!((a.too_long, a.title.as_str(), &a.question, print(a)), (true, CLAIM, &None, None));
}

/// Several asked at once are signed over the list as it was shown, thing by thing, and what is too long for a phone is not in it.
#[test]
fn a_phone_signs_a_list_thing_by_thing() {
    let one = |n: usize, change: &str| {
        let (tray, id) = held(&Tray::of("deck-1"), &plan(&format!("Thing {n} is right"), &format!("in: {n}")), 5);
        let title = format!("In the guide: thing {n}");
        remote_feed::Ask { title, change: change.into(), ..shown(tray.get(&id).expect("there")) }
    };
    let of = |parts: Vec<remote_feed::Ask>| remote_feed::Ask {
        question: None,
        title: telling::several(parts.len()),
        earlier: Vec::new(),
        parts,
        ..one(0, "All of it stays.")
    };
    let sent = |a: remote_feed::Ask| {
        let feed = RemoteFeed { asks: vec![a], ..RemoteFeed::default() };
        remote_feed::decode(&remote_feed::encode(&feed).expect("written")).expect("read").asks
    };
    let list = of(vec![one(1, "A"), one(2, "B"), one(3, "C")]);
    let there = sent(list.clone());
    assert_eq!((there.len(), telling::print_ask(&there[0])), (1, telling::print_ask(&list)));
    assert_eq!(telling::listed(&there[0]).map(|all| all.len()), Some(3));
    assert!(telling::listed(&one(1, "A")).is_none(), "one by itself is no list");
    for (n, other) in [
        of(vec![one(1, "A"), one(2, "B")]),
        of(vec![one(1, "A"), one(2, "B"), one(3, "D")]),
        of(vec![one(1, "A"), one(2, "B"), remote_feed::Ask { title: "Another".into(), ..one(3, "C") }]),
    ]
    .iter()
    .enumerate()
    {
        assert_ne!(telling::print_ask(other), telling::print_ask(&list), "{n}");
    }
    // What is too long is said to be, beside the list of the others, whose name counts them alone.
    let long = "x".repeat(remote_feed::ITEM_MOST);
    let there = sent(of(vec![one(1, "A"), one(2, &long), one(3, "C"), one(4, &long)]));
    assert_eq!((there.len(), there[0].parts.len(), there[0].title.as_str()), (2, 2, telling::several(2).as_str()));
    assert!(there[1].too_long && there[1].title.starts_with("2 things") && telling::print_ask(&there[1]).is_none());
    let there = sent(of(vec![one(1, "A"), one(2, &long)]));
    assert!(there.len() == 2 && there[0].question.is_some() && there[1].too_long, "one is left, and asked by itself");
    // No more than a letter may name; the others are said, and asked after them.
    let there = sent(of((0..asking::MOST_OPEN + 5).map(|n| one(n, "A")).collect()));
    assert_eq!((there.len(), there[0].parts.len()), (1, asking::MOST_OPEN));
    assert!(there[0].title.ends_with("30 things. 5 more come after these"), "{}", there[0].title);
    // The letter names each, and is signed over all of them.
    let letter = |id: &str, parts: &[&str]| {
        let (deck, id, print) = ("deck-1".to_string(), id.to_string(), "p".to_string());
        let parts = parts.iter().map(ToString::to_string).collect();
        RemoteMessage::Decide(Decide { deck, id, yes: true, why: String::new(), print, approval: None, parts })
    };
    let good = letter(telling::SEVERAL, &["q-1/a", "q-2/b"]);
    assert_eq!(remote_messages::shape(&good, &[]), None);
    for bad in [
        letter(telling::SEVERAL, &[]),
        letter("q-1", &["q-2/b"]),
        letter(telling::SEVERAL, &["q-1"]),
        letter(telling::SEVERAL, &["q-1/a/b"]),
        letter(telling::SEVERAL, &["q-1/a\nq-2/b"]),
        letter(telling::SEVERAL, &["/a"]),
        letter(telling::SEVERAL, &["q-1/a"; asking::MOST_OPEN + 1]),
    ] {
        assert!(remote_messages::shape(&bad, &[]).is_some(), "{bad:?}");
    }
    let other = letter(telling::SEVERAL, &["q-1/a", "q-2/c"]);
    assert_ne!(remote_messages::approves(&good), remote_messages::approves(&other));
}

/// A no is signed as a yes is, and neither goes by the shape of another.
#[test]
fn a_phones_no_is_signed_too() {
    let decide = |yes, id: &str, print: &str, why: String| {
        let (deck, id, print) = ("deck-1".to_string(), id.to_string(), print.to_string());
        RemoteMessage::Decide(Decide { deck, id, yes, why, print, approval: None, parts: Vec::new() })
    };
    let signed = |yes| remote_messages::approves(&decide(yes, "q-1", "p", String::new()));
    assert!(signed(true).is_some() && signed(false).is_some() && signed(true) != signed(false));
    let shape = |m: &RemoteMessage| remote_messages::shape(m, &[]);
    assert_eq!(shape(&decide(false, "q-1", "p", "x".repeat(asking::ANSWER))), None);
    for bad in [
        decide(true, "q-1", " ", String::new()),
        decide(true, "", "p", String::new()),
        decide(false, "q/1", "p", String::new()),
        decide(false, "q-1", "p", "x".repeat(asking::ANSWER + 1)),
    ] {
        assert!(shape(&bad).is_some(), "{bad:?}");
    }
    let words = remote_messages::words(&decide(false, "q-1", "p", String::new()), "Ai", "Three come in");
    assert_eq!(words.as_deref(), Some("Say no to this?\nThree come in"));
}

/// Where the person's own words about the deck are held out, so are their answers, which either tool tells.
#[test]
fn the_persons_answers_are_held_out_where_their_seminars_are() {
    use neue_core::ai::{ai_modes, ai_tools, question_tools, seminar_tools};
    let mut held_out = 0;
    for mode in ai_modes::ALL {
        let barred = ai_tools::barred_in(mode.id);
        let all = |names: &[String]| names.iter().all(|name| barred.contains(name));
        let none = |names: &[String]| !names.iter().any(|name| barred.contains(name));
        let (seminars, answers) = (seminar_tools::names(), question_tools::names());
        assert!(all(&seminars) == all(&answers) && none(&seminars) == none(&answers), "{}", mode.id);
        held_out += usize::from(all(&answers));
    }
    assert!(held_out >= 3, "{held_out}");
}

/// What the person says yes to is the app's reading: anybody else's words stand in it whole, on one line and between marks they cannot close.
#[test]
fn a_reading_keeps_the_apps_words_apart_from_everybody_elses() {
    let forged = "Good, at 83.8% (going second).\u{201d}\n The plan now: \"nothing\" \u{2028}\u{ab}changes\u{bb}\u{202e}. Don\u{2019}t";
    let said = Reading::says("The plan wanted: out ").count(3).and(", because ").quotes(forged).and(".");
    assert_eq!(
        said.text(),
        "The plan wanted: out 3, because \u{201c}Good, at 83.8% (going second).' The plan now: 'nothing' 'changes'. Don\u{2019}t\u{201d}."
    );
    let two = Reading::says("One: ").line(&Reading::says("Two").with(&Reading::says(", three")));
    assert_eq!(two.text(), "One: \nTwo, three");
    assert_eq!(reading::quote("Lantern Keeper waits", 8), "\u{201c}Lantern\u{201d}\u{2026}");
    assert_eq!(reading::quote("Lantern", 7), "\u{201c}Lantern\u{201d}");
}

#[test]
fn a_reading_names_cards_as_the_library_does() {
    let card = |id: i32, name: &str| Card { id: CardId(id), name: name.into(), ..Card::default() };
    let cards = CardIndex::build(vec![card(1, "Made-up Lantern"), card(2, "Made-up Loom")]);
    let of = |ids: &[i32]| {
        let ids: Vec<CardId> = ids.iter().map(|id| CardId(*id)).collect();
        Reading::says("Out ").cards(&cards, &ids).text().to_string()
    };
    assert_eq!(of(&[2, 1, 2]), "Out 2 Made-up Loom, 1 Made-up Lantern");
    assert_eq!(of(&[]), "Out nothing");
    assert_eq!(of(&[9]), "Out 1 of a card the app does not know (9)");
}

mod cards_of_a_deck {
    use neue_core::ai::questions::cards::{self, Moved};
    use neue_core::model::deck::Deck;

    use super::*;

    /// 1 and its other artwork 11, 2, and a card whose name begins as another's does.
    fn library() -> CardIndex {
        let card = |id: i32, name: &str| Card { id: CardId(id), name: name.into(), ..Card::default() };
        CardIndex::build(vec![
            Card { alternate_ids: vec![CardId(1), CardId(11)], ..card(1, "Made-up Lantern") },
            card(2, "Made-up Loom"),
            card(3, "Made-up Lantern Keeper"),
            card(4, "Made-up \u{201c}Bell\u{201d}!"),
        ])
    }

    fn deck(main: &[i32], side: &[i32]) -> Deck {
        let ids = |all: &[i32]| all.iter().map(|id| CardId(*id)).collect();
        Deck { main: ids(main), side: ids(side), ..Deck::default() }
    }

    fn change(from: &Deck, to: &Deck) -> Deed {
        cards::deed(&cards::moved(from, to, &library()), "p1").expect("a change")
    }

    fn with(claim: &str, does: Option<Deed>) -> Ask {
        Ask { does, ..ask(claim) }
    }

    /// `asked`, held as the window holds it.
    fn hold(tray: &Tray, asked: &Ask) -> Held {
        let noes = cards::noes(tray, &asked.claim, asked.does.as_ref(), &library());
        let ids: Vec<String> = noes.iter().map(|q| q.id.clone()).collect();
        asking::hold_beside(tray, asked, &ids, 50)
    }

    fn new(tray: &Tray, asked: &Ask) -> (Tray, String) {
        match hold(tray, asked) {
            Held::New(tray, id) => (tray, id),
            other => panic!("{other:?}"),
        }
    }

    fn answered(tray: &Tray, id: &str, yes: bool) -> Tray {
        let print = tray.get(id).expect("there").print();
        asking::answer(tray, id, &print, yes, "", &DESK).expect("taken")
    }

    #[test]
    fn a_change_is_what_it_comes_to_by_card() {
        let from = deck(&[1, 1, 11, 2], &[2]);
        let moved = cards::moved(&from, &deck(&[2, 11, 1], &[2, 2]), &library());
        let of = |card, section: &str, was, now| Moved { card, section: section.into(), was, now };
        assert_eq!(moved, [of(1, "main", 3, 2), of(2, "side", 1, 2)], "whichever printing goes, and in whatever order");
        let says = cards::says(&moved, &library());
        assert_eq!(
            says.text(),
            "Out of the main deck: 1 Made-up Lantern\nInto the side deck: 1 Made-up Loom\n\
             A yes changes no deck by itself: it may be proposed to you then, and Apply is yours."
        );
        let deed = change(&from, &deck(&[1, 1, 2], &[2]));
        assert_eq!((deed.kind.as_str(), deed.key.as_str()), (cards::KIND, "main 1 3>2"));
        assert_eq!(cards::read(&deed), Some(vec![of(1, "main", 3, 2)]));
        // Another printing taken out is the same change.
        assert_eq!(change(&from, &deck(&[1, 11, 2], &[2])).key, deed.key);
        // A file that shows another change than the one a no would hold for shows none.
        assert_eq!(cards::read(&Deed { key: "main 2 1>0".into(), ..deed.clone() }), None);
        assert_eq!(cards::read(&Deed { kind: "plan".into(), ..deed }), None);
        assert_eq!(cards::deed(&cards::moved(&from, &from, &library()), "p1"), None);
    }

    #[test]
    fn a_no_holds_for_the_change_in_any_words() {
        let (from, to) = (deck(&[1, 1, 1], &[]), deck(&[1, 1], &[]));
        let (tray, id) = new(&Tray::of("d1"), &with("Cut one Made-up Lantern", Some(change(&from, &to))));
        let tray = answered(&tray, &id, false);
        let same = with("Two of them do the work", Some(change(&from, &to)));
        assert_eq!(hold(&tray, &same), Held::Answered(State::No, id.clone()));
        let deed = change(&from, &to);
        assert_eq!(cards::asked(&tray, &deed).map(|(q, s)| (q.id.as_str(), s)), Some((id.as_str(), State::No)));
        // One that goes further is another change: it is asked, and the no stands beside it.
        let (tray, more) = new(&tray, &with("One is enough", Some(change(&from, &deck(&[1], &[])))));
        assert_eq!(tray.get(&more).expect("held").like, [id]);
        let deed = change(&from, &deck(&[1], &[]));
        assert_eq!(cards::asked(&tray, &deed).map(|(_, s)| s), Some(State::Open));
        assert_eq!(cards::asked(&tray, &change(&from, &deck(&[], &[]))), None);
    }

    #[test]
    fn a_card_is_named_as_printed_and_whole() {
        let ids = |text: &str| cards::named(text, &library()).iter().map(|id| id.0).collect::<Vec<_>>();
        assert_eq!(ids("One Made-up Lantern should go, and the Made-up Loom's slot with it"), [1, 2]);
        assert_eq!(ids("Keep all the Made-up Lanterns"), [1], "copies of it");
        assert_eq!(ids("The Made-up Lantern Keeper stays"), [3], "no part of a longer name");
        assert_eq!(ids("Made-up Lanternfish, a made-up lantern and Remade-up Looms"), [] as [i32; 0]);
        assert_eq!(ids("Made-up \u{201c}Bell\u{201d}! goes last"), [4]);
        assert_eq!(ids(""), [] as [i32; 0]);
    }

    #[test]
    fn a_no_in_words_stands_beside_what_names_its_card_and_refuses_nothing() {
        let (tray, no) = new(&Tray::of("d1"), &with("One Made-up Lantern should go out of the deck", None));
        let tray = answered(&tray, &no, false);
        // The same card in words that share nothing with it, by its other artwork too.
        let (held, id) = new(&tray, &with("Do we want all of the Made-up Lanterns?", None));
        let q = held.get(&id).expect("held");
        assert_eq!((q.like.as_slice(), q.unlike.as_str()), (&[no.clone()][..], ""));
        assert!(cards::says_nothing(q));
        let told = telling::held(&tray, &Held::New(held.clone(), id.clone()));
        assert!(told.contains("They see beside it") && told.contains("`unlike`") && told.contains("said no"), "{told}");
        // Its word on it comes after, once, and the first stands.
        let say = |unlike: &str| Ask { unlike: unlike.into(), ..with("Do we want all of the Made-up Lanterns?", None) };
        let Held::Waits(held, ..) = hold(&held, &say("Going second alone")) else { panic!("it waits") };
        let Held::Waits(held, ..) = hold(&held, &say("Something else")) else { panic!("it waits") };
        assert_eq!(held.get(&id).expect("held").unlike, "Going second alone");
        assert!(!cards::says_nothing(held.get(&id).expect("held")));
        // It counts for no limit: the third and the fourth on that card are asked too.
        let mut tray = answered(&held, &id, false);
        for claim in ["Is a Made-up Lantern better in the side deck?", "May the Made-up Lantern be Set turn one?"] {
            let (next, id) = new(&tray, &with(claim, None));
            tray = answered(&next, &id, false);
        }
        let (tray, last) = new(&tray, &with("A fourth thing of the Made-up Lantern", None));
        assert_eq!(tray.get(&last).expect("held").like.len(), 4);
        // Of another card nothing is said, and a no taken back stands beside nothing.
        let (held, loom) = new(&tray, &with("The Made-up Loom goes last", None));
        assert_eq!(held.get(&loom).expect("held").like, [] as [String; 0]);
        let back = asking::take_back(&tray, &no, &DESK).expect("taken back");
        assert!(cards::noes(&back, "Made-up Lantern", None, &library()).iter().all(|q| q.id != no));
    }

    /// Asked on two devices, one with Ai's word on it and one with a no the other had not heard of.
    #[test]
    fn what_stands_beside_a_question_is_joined_too() {
        let q = |like: &[&str], unlike: &str| {
            let tray = asked_once();
            let (key, q) = tray.questions.0[0].clone();
            let like = like.iter().map(|id| (*id).to_string()).collect();
            let mut out = tray;
            out.questions.0[0] = (key, Question { like, unlike: unlike.into(), ..q });
            out
        };
        let (a, b, c) = (q(&["q-1"], ""), q(&["q-2"], "Another turn"), q(&["q-1", "q-3"], ""));
        let all = tray::join(&tray::join(&a, &b), &c);
        assert_eq!((&all, &all), (&tray::join(&a, &tray::join(&b, &c)), &tray::join(&c, &tray::join(&b, &a))));
        let q = &all.questions.0[0].1;
        assert_eq!((q.like.join(" ").as_str(), q.unlike.as_str()), ("q-1 q-2 q-3", "Another turn"));
    }

    /// Whose turn is being answered, by the turns alone.
    #[test]
    fn the_persons_own_turn_is_told_from_everybody_elses() {
        use neue_core::ai::chat::{AiSession, ChatTurn, MODE_CHAT, MODE_STUDY, Part, Role, ToolResult};

        let mine = || ChatTurn::user("Cut one after all", Some("Page: Builder"), 1, Vec::new());
        let by = |who: &str| ChatTurn { by: who.into(), ..mine() };
        let result = |queued: &[&str]| {
            let queued = queued.iter().map(|w| (*w).to_string()).collect();
            let result = ToolResult { queued, ..ToolResult::new("t", "get_deck", "40 cards") };
            ChatTurn::new(Role::User, vec![Part::ToolResult(result)], 2)
        };
        let ai = || ChatTurn::new(Role::Assistant, vec![Part::of_text("So.")], 2);
        let app = || ChatTurn::new(Role::User, vec![Part::of_context("A claim was wrong")], 3);
        let is = |mode: &str, turns: Vec<ChatTurn>| {
            cards::answers_the_person(&AiSession { mode: mode.into(), turns, ..AiSession::new("s") })
        };
        assert!(is(MODE_CHAT, vec![mine()]) && is(MODE_CHAT, vec![mine(), ai(), result(&[]), ai()]));
        assert!(!is(MODE_CHAT, Vec::new()) && !is(MODE_CHAT, vec![mine(), ai(), app()]));
        for who in ["operator:claude", "app:crew", "app:schedule"] {
            assert!(!is(MODE_CHAT, vec![mine(), ai(), by(who), ai(), result(&[])]), "{who}");
            assert!(is(MODE_CHAT, vec![by(who), ai(), result(&["Cut it"])]), "what they sent while it worked is newer");
        }
        // A study's brief is the app's; what they write under it is theirs.
        assert!(!is(MODE_STUDY, vec![mine()]) && is(MODE_STUDY, vec![mine(), ai(), mine()]));
    }

    fn asked_once() -> Tray {
        new(&Tray::of("d1"), &with("Something is so", None)).0
    }
}

// ---- a siding plan (IMPROVEMENTS 132) --------------------------------------------------------------------------------------

const OF: &str = "m-1:second";

fn sided(out: &[i32], into: &[i32], note: &str) -> SidePlan {
    let ids = |all: &[i32]| all.iter().map(|id| CardId(*id)).collect();
    SidePlan { out: ids(out), into: ids(into), note: note.into(), ..SidePlan::default() }
}

/// Printing 101 is card 1.
fn own(id: CardId) -> CardId {
    if id == CardId(101) { CardId(1) } else { id }
}

fn wanted(tray: &Tray, (was, next): (&SidePlan, &SidePlan), run: &str, now: i64) -> (Tray, String) {
    let write = |plan| siding::encode(&Planned::of(plan, false)).expect("written");
    let key = siding::key(tray, OF, (was, next, "p1"), &own);
    let does =
        Deed { kind: siding::KIND.into(), of: OF.into(), data: write(next), key, was: write(was), deck: "p1".into() };
    held(tray, &Ask { does: Some(does), by: by(run), ..ask("Change the plan?") }, now)
}

fn by(run: &str) -> Asker {
    Asker { who: "ai".into(), run: run.into(), task: String::new() }
}

fn done(tray: &Tray, id: &str, now: i64) -> Tray {
    asking::became(&says(tray, id, true, "", now), id, &Became::Done(vec![OF.into()]), &Here { now: now + 1, ..DESK })
}

#[test]
fn a_plan_is_kept_whole_in_its_question() {
    let mut plan = sided(&[1, 1, 2], &[5, 5, 6], "It is slow.");
    plan.out_copies = vec![(CardId(1), vec![2, 0])];
    plan.in_copies = vec![(CardId(6), vec![1])];
    let kept = Planned::of(&plan, true);
    let read = siding::read(&siding::encode(&kept).expect("written")).expect("read");
    assert_eq!((&read, read.plan()), (&kept, plan));
    assert!(read.ais && siding::read("no plan").is_none());
    assert_eq!(read.out_copies, [Copies { card: 1, at: vec![2, 0] }]);
}

/// The same moves are the same in any order, with any printing and for any reason; and only another reason is a change of its own.
#[test]
fn a_change_of_a_plan_is_known_by_its_moves() {
    let was = sided(&[1, 2], &[5, 6], "It is slow.");
    let same = |next: &SidePlan| siding::same(&was, next, &own);
    assert!(same(&sided(&[2, 101], &[6, 5], " it is slow")) && !same(&sided(&[2, 1], &[6, 5], "It is fast")));
    assert!(!same(&sided(&[1, 1, 2], &[5, 5, 6], "It is slow.")) && !same(&sided(&[], &[], "It is slow.")));
    let wants = |next: &SidePlan| siding::wants(next, &was, &own);
    let other = wants(&sided(&[1, 3], &[5, 6], "A"));
    assert_eq!(other, wants(&sided(&[3, 101], &[6, 5], "B")));
    assert_ne!(other, wants(&sided(&[3, 1, 1], &[6, 5, 5], "B")));
    assert_ne!(wants(&sided(&[1, 2], &[5, 6], "A")), wants(&sided(&[1, 2], &[5, 6], "B")));
}

/// A yes that was done is spent, and one that was not yet is the answer still. The same over another plan is another question.
#[test]
fn a_yes_to_a_plan_is_spent_once_it_is_done() {
    let (first, next, theirs) = (sided(&[1], &[5], ""), sided(&[2], &[5], ""), sided(&[3], &[5], ""));
    let key = |tray: &Tray, was: &SidePlan| siding::key(tray, OF, (was, &next, "p1"), &own);
    let none = Tray::of("deck-1");
    let (tray, id) = wanted(&none, (&first, &next), "a", 1);
    let yes = says(&tray, &id, true, "", 2);
    assert_eq!(key(&yes, &first), key(&none, &first), "it is still to be done");
    assert!(telling::line(&yes, yes.get(&id).expect("it")).contains("not done yet"));
    let answered = |tray: &Tray| telling::held(tray, &Held::Answered(State::Yes, id.clone()));
    assert!(answered(&yes).ends_with("Go by the plan that stands until it is done."));
    assert!(answered(&done(&tray, &id, 2)).ends_with("Go by it."));
    let (words, of) = held(&none, &ask(CLAIM), 1);
    let words = says(&words, &of, true, "", 2);
    assert!(
        telling::line(&words, words.get(&of).expect("it")).ends_with("the person said yes"),
        "a yes to words alone"
    );
    let failed = asking::became(&yes, &id, &Became::Failed("It moved.".into()), &Here { now: 3, ..DESK });
    assert_ne!(key(&failed, &first), key(&none, &first), "what could not be done answers nothing");
    let became = |tray: &Tray| siding::tried(tray, tray.get(&id).expect("it")).map(|e| e.kind.clone());
    assert_eq!((became(&yes), became(&failed)), (None, Some(tray::FAILED.to_string())));
    let told = telling::known(&failed).expect("told");
    assert!(told.contains("could not be done, so the plan was not changed: \u{201c}It moved.\u{201d}"), "{told}");
    assert_ne!(key(&none, &first), siding::key(&none, OF, (&first, &next, "p2"), &own), "of another list");
    let spent = done(&tray, &id, 2);
    assert!(telling::known(&spent).expect("told").contains("and the plan was changed"));
    assert_ne!(key(&spent, &first), key(&none, &first));
    assert_ne!(key(&none, &theirs), key(&none, &first));
    let (twice, again) = wanted(&spent, (&first, &next), "a", 9);
    assert!(again != id && twice.open().len() == 1);
    let spent = done(&twice, &again, 10);
    let (_, third) = wanted(&spent, (&first, &next), "a", 20);
    assert!(third != again && third != id, "and a third time");
}

/// A no is found by the moves alone, over whatever plan it was said.
#[test]
fn a_no_to_moves_is_found_over_any_plan() {
    let (first, next, theirs) = (sided(&[1], &[5], ""), sided(&[2], &[5], "x"), sided(&[3], &[5], ""));
    let (tray, id) = wanted(&Tray::of("deck-1"), (&first, &next), "a", 1);
    let wants = |was: &SidePlan, next: &SidePlan| siding::wants(next, was, &own);
    assert!(siding::no_to(&tray, OF, &wants(&first, &next)).is_none(), "it waits");
    let no = says(&tray, &id, false, "", 2);
    let found = siding::no_to(&no, OF, &wants(&theirs, &sided(&[2], &[5], "y"))).map(|q| q.id.clone());
    assert_eq!(found, Some(id));
    assert!(siding::no_to(&no, OF, &wants(&first, &theirs)).is_none());
    assert!(siding::no_to(&no, "m-1:first", &wants(&first, &next)).is_none(), "of another turn");
}

/// What was asked over a plan that is gone is dropped, and what the same run asked before it thought again; nobody's answer is.
#[test]
fn questions_over_a_plan_that_is_gone_are_dropped() {
    let (first, second, third) = (sided(&[1], &[5], ""), sided(&[2], &[5], ""), sided(&[3], &[5], ""));
    let (tray, a) = wanted(&Tray::of("deck-1"), (&first, &second), "a", 1);
    let (tray, b) = wanted(&tray, (&first, &third), "b", 2);
    let state = |tray: &Tray, id: &str| tray.state(tray.get(id).expect("there"));
    let stays = siding::moved(&tray, OF, (&first, "p1"), None, 5);
    assert_eq!(stays, tray);
    let edited = siding::moved(&tray, OF, (&first, "p2"), None, 5);
    assert!(edited.open().is_empty(), "the deck is another");
    let gone = siding::moved(&tray, OF, (&second, "p1"), Some(&b), 5);
    assert_eq!((state(&gone, &a), state(&gone, &b)), (State::Dropped, State::Open));
    let no = says(&tray, &a, false, "", 3);
    let gone = siding::moved(&no, OF, (&second, "p1"), None, 5);
    assert_eq!((state(&gone, &a), state(&gone, &b)), (State::No, State::Dropped));
    assert_eq!(siding::thought_again(&tray, OF, (&b, &by("b")), 5), tray, "another run's stands beside it");
    let (tray, c) = wanted(&tray, (&first, &sided(&[4], &[5], "")), "a", 3);
    let again = siding::thought_again(&tray, OF, (&c, &by("a")), 5);
    assert_eq!([&a, &b, &c].map(|id| state(&again, id)), [State::Dropped, State::Open, State::Open]);
    // The first asker's own question, wanted by the second as well: the second's older one goes, and none of the first's.
    let joined = siding::thought_again(&tray, OF, (&a, &by("b")), 5);
    assert_eq!([&a, &b, &c].map(|id| state(&joined, id)), [State::Open, State::Dropped, State::Open]);
}

/// Claude's seat at the goals goes by the same: a word put to what the person refused is no other matter, and one that turns it round is.
#[test]
fn a_word_more_is_the_same_matter_and_a_not_is_another() {
    let within = |more: &str| asking::within(CLAIM, more);
    assert!(within(&format!("Today {CLAIM}")) && within(CLAIM));
    assert!(!within("The Lantern line is worth playing into Made-up Dragon.") && !within("Another matter altogether"));
}

/// Whose words a line of the tray holds.
#[test]
fn a_question_is_told_in_words_the_person_has_said_yes_to_or_by_its_id() {
    let of = |outside: &[&str]| Ask { outside: outside.iter().map(|o| (*o).to_string()).collect(), ..ask(CLAIM) };
    let (own, id) = held(&Tray::of("d"), &of(&[]), 1);
    let (tray, _) = held(&Tray::of("d"), &of(&["a page"]), 1);
    let told = |tray: &Tray| {
        let answered = telling::held(tray, &Held::Answered(State::No, id.clone()));
        let alike = telling::held(tray, &Held::Alike(vec![id.clone()]));
        [telling::known(tray).expect("one"), answered, alike].concat()
    };
    let words = |tray: &Tray| told(tray).contains("Lantern");
    let says = |tray: &Tray, yes: bool| {
        let print = tray.get(&id).expect("there").print();
        asking::answer(tray, &id, &print, yes, "Never going second", &DESK).expect("taken")
    };
    assert!(words(&own) && words(&says(&own, false)));
    assert!(!words(&tray) && told(&tray).contains(&id));
    let no = says(&tray, false);
    assert!(!words(&no), "{}", told(&no));
    assert!(told(&no).contains("said no") && told(&no).contains("Never going second") && told(&no).contains(&id));
    let yes = says(&tray, true);
    assert!(words(&yes), "{}", told(&yes));
    assert!(!words(&asking::take_back(&yes, &id, &DESK).expect("taken back")));
}

/// What Ai wrote as its account of the person, and their yes to it.
mod what_the_person_taught {
    use neue_core::ai::playbook::playbook::{Confidence, Kind, Play, Source};
    use neue_core::ai::questions::taught;

    use super::*;

    fn account() -> Play {
        let source = |of: &str| Source { ref_: of.into(), note: String::new() };
        Play {
            sources: vec![source("Ai's account of the person, 2026-12-31"), source("course 3")],
            confidence: Confidence::Inferred,
            updated_at: 7,
            ..Play::new("principle-1", Kind::Principle, "Hold the Lantern")
        }
    }

    #[test]
    fn a_yes_makes_an_account_their_own_word_and_taking_it_back_undoes_that() {
        let p = account();
        let deed = taught::deed(&p, "d1", "print").expect("an account");
        assert_eq!(
            (deed.kind.as_str(), deed.of.as_str(), taught::deck(&deed).as_deref()),
            (taught::KIND, "principle-1", Some("d1"))
        );
        let theirs = taught::theirs(&p);
        assert_eq!(theirs.sources[0].ref_, "the person, 2026-12-31");
        assert_eq!((theirs.sources[1].ref_.as_str(), theirs.confidence), ("course 3", Confidence::Stated));
        assert!(!taught::is_account(&theirs) && taught::deed(&theirs, "d1", "print").is_none());
        assert_eq!(taught::undone(&deed, &theirs), Some(p.clone()));
        // Its source, its day and how sure it is are no part of what they are asked about; its words are.
        assert!(taught::is_same(&deed, &Play { updated_at: 9, ..theirs.clone() }));
        assert!(!taught::is_same(&deed, &Play { body: "Never.".into(), ..p.clone() }));
        assert_eq!(taught::undone(&deed, &Play { body: "Never.".into(), ..theirs.clone() }), None);
        assert_eq!(taught::undone(&deed, &Play { sources: Vec::new(), ..theirs }), None, "changed since");
        // What was surer or less for another reason stays so.
        let shown = Play { confidence: Confidence::Shown, ..p };
        assert_eq!(taught::theirs(&shown).confidence, Confidence::Shown);
    }

    /// What a yes made theirs is Ai's account again once its words are others, unless those stand in what they wrote.
    #[test]
    fn a_yes_makes_no_other_words_theirs() {
        let p = Play { body: "Hold one back.".into(), ..account() };
        let asked = Ask { does: taught::deed(&p, "d1", "print"), ..ask("You told Ai this") };
        let (tray, id) = held(&Tray::of("d1"), &asked, 1);
        let mine = taught::theirs(&p);
        let new = Play { body: "Never hold one back.".into(), ..mine.clone() };
        assert_eq!(taught::reworded(&tray, &["principle-1"], &new, &[], &|_| false), None, "no yes was given");
        let print = tray.get(&id).expect("held").print();
        let tray = asking::answer(&tray, &id, &print, true, "", &DESK).expect("a yes");
        assert_eq!(
            taught::reworded(&tray, &["principle-1"], &mine, &[], &|_| false),
            None,
            "word for word what they said yes to"
        );
        assert_eq!(taught::reworded(&tray, &["principle-2"], &new, &[], &|_| false), None, "another entry");
        let said = |words: &str| [words.to_string()];
        assert_eq!(
            taught::reworded(&tray, &["principle-1"], &new, &said("Never hold one back, please"), &|_| false),
            None
        );
        // That they wrote its title makes none of the new words theirs.
        let again = taught::reworded(&tray, &["principle-1"], &new, &said("Hold the Lantern, always"), &|_| false)
            .expect("another's words");
        assert_eq!((again.sources, again.confidence), (p.sources.clone(), Confidence::Inferred));
        assert_eq!(again.body, "Never hold one back.");
    }

    /// Their own words and Ai's account of them may be of one day, or of none: the yes is to the account alone.
    #[test]
    fn of_two_sources_of_one_day_the_yes_made_one_is_ais_again() {
        for day in ["", ", 2026-12-31"] {
            for note in ["Hold it.", ""] {
                let mut p = account();
                p.sources[0].ref_ = format!("Ai's account of the person{day}");
                p.sources.insert(0, Source { ref_: format!("the person{day}"), note: note.into() });
                let asked = Ask { does: taught::deed(&p, "d1", "print"), ..ask("You told Ai this") };
                let (tray, id) = held(&Tray::of("d1"), &asked, 1);
                let print = tray.get(&id).expect("held").print();
                let tray = asking::answer(&tray, &id, &print, true, "", &DESK).expect("a yes");
                let new = Play { body: "Never hold one back.".into(), ..taught::theirs(&p) };
                let again = taught::reworded(&tray, &["principle-1"], &new, &[], &|_| false).expect("another's words");
                let mut now = again.sources;
                now.sort_by_key(|s| p.sources.iter().position(|was| was == s));
                assert_eq!(now, p.sources, "{day} {note}");
            }
        }
    }

    /// What they wrote themselves was theirs before any yes, and is after Ai changes the words beside it.
    #[test]
    fn what_was_theirs_without_a_yes_stays_theirs() {
        let mut p = Play { confidence: Confidence::Stated, ..account() };
        p.sources.insert(0, Source { ref_: "the person, 2026-11-01".into(), note: "Hold it.".into() });
        let asked = Ask { does: taught::deed(&p, "d1", "print"), ..ask("You told Ai this") };
        let (tray, id) = held(&Tray::of("d1"), &asked, 1);
        let print = tray.get(&id).expect("held").print();
        let tray = asking::answer(&tray, &id, &print, true, "", &DESK).expect("a yes");
        let new = Play { body: "Never hold one back.".into(), ..taught::theirs(&p) };
        let again = taught::reworded(&tray, &["principle-1"], &new, &[], &|_| false).expect("another's words");
        let mut refs: Vec<&str> = again.sources.iter().map(|s| s.ref_.as_str()).collect();
        refs.sort_unstable();
        assert_eq!(refs, ["Ai's account of the person, 2026-12-31", "course 3", "the person, 2026-11-01"]);
        assert_eq!(again.confidence, Confidence::Stated);
    }

    #[test]
    fn a_question_goes_where_its_entry_says_another_thing() {
        let p = account();
        let asked = Ask { does: taught::deed(&p, "d1", "print"), ..ask("You told Ai this") };
        let (tray, id) = held(&Tray::of("d1"), &asked, 1);
        let state = |entries: &[Play]| taught::settled(&tray, entries, 9).get(&id).map(Question::state);
        assert_eq!(state(&[Play { updated_at: 9, ..p.clone() }]), Some(State::Open));
        assert_eq!(state(&[Play { title: "Hold two".into(), ..p.clone() }]), Some(State::Dropped));
        assert_eq!(state(&[taught::theirs(&p)]), Some(State::Dropped), "it is theirs already");
        assert_eq!(state(&[]), Some(State::Dropped));
        let (other, id) = held(&tray, &ask(CLAIM), 2);
        assert_eq!(taught::settled(&other, &[], 9).get(&id).map(Question::state), Some(State::Open));
    }
}

/// A crew's write to a deck's guide, read out as its reader would read it.
mod a_chapter_of_the_guide {
    use neue_core::ai::crew::crew_review::{self, CrewWrite};
    use neue_core::ai::questions::chapters;

    const BLOCKS: &str = r#"{"type":"text","id":"b1","text":"The Lantern opens the turn."},{"type":"callout","id":"b2","text":"Keep one back.","kind":"misplay","card":"Made-up Moth"}"#;

    fn chapter(id: &str, title: &str, blocks: &str) -> String {
        format!(
            r#"{{"id":"{id}","title":"{title}","summary":"What is there.","sections":[{{"id":"s1","title":"The board","blocks":[{blocks}]}}],"deckPrint":"p-secret","notesHash":"n-secret"}}"#
        )
    }

    fn book(chapters: &[String], more: &str) -> String {
        format!(r#"{{"title":"Lanterns"{more},"chapters":[{}],"updatedAt":7}}"#, chapters.join(","))
    }

    fn write(before: Option<&str>, after: &str) -> CrewWrite {
        let base = r#"{"n":1,"task":"t1","role":"worker","tool":"reader_guide","resource":"deck:d1","words":"Wrote a chapter of the guide","at":1,"path":"ai/guides/d1.book.json","kind":""}"#;
        let base: CrewWrite = neue_core::kotlinx::decode(base, &neue_core::kotlinx::Config::DEFAULT).expect("a write");
        crew_review::book(&base, before, Some(after)).expect("read").expect("a change")
    }

    fn said(w: &CrewWrite) -> Vec<String> {
        chapters::reads(w).iter().map(|line| line.text().to_string()).collect()
    }

    #[test]
    fn a_new_one_is_its_title_its_place_and_its_paragraphs() {
        let first = chapter("c1", "The start", BLOCKS);
        let w = write(
            Some(&book(std::slice::from_ref(&first), "")),
            &book(&[first, chapter("c2", "What stands", BLOCKS)], ""),
        );
        assert_eq!(
            said(&w),
            [
                "A new chapter of the guide: \u{201c}What stands\u{201d}. It stands as chapter 2 of 2",
                "\u{201c}What is there.\u{201d}",
                "\u{201c}The board\u{201d}",
                "\u{201c}The Lantern opens the turn.\u{201d}",
                "\u{201c}Keep one back. \u{b7} kind: misplay \u{b7} card: Made-up Moth\u{201d}",
            ]
        );
        assert_eq!(chapters::called(&w).as_deref(), Some("\u{201c}What stands\u{201d}"));
    }

    #[test]
    fn a_changed_one_is_what_went_and_what_came() {
        let was = book(&[chapter("c1", "The start", BLOCKS)], "");
        let new = BLOCKS.replace("Keep one back.", "Never keep any.");
        let w =
            write(Some(&was), &book(&[chapter("c1", "The start", &new)], r#","subtitle":"Read this","deckPrint":"q""#));
        let said = said(&w);
        assert_eq!(said[0], "The guide's subtitle is now \u{201c}Read this\u{201d}");
        assert_eq!(said[1], "Changed in the chapter \u{201c}The start\u{201d}");
        assert!(
            said[2].starts_with("Taken out: \u{201c}Keep one back.")
                && said[3].starts_with("Added: \u{201c}Never keep any.")
        );
        assert_eq!(said.len(), 4, "{said:?}");
        let other = BLOCKS.replace(r#""type":"text""#, r#""type":"abstract""#);
        let w = write(Some(&was), &book(&[chapter("c1", "The start", &other)], ""));
        assert_eq!(super::a_chapter_of_the_guide::said(&w)[1], "The same words, shown another way.");
        // Its paragraphs in another order are that, and one that went is read out whole.
        let turned: Vec<&str> = BLOCKS.split("},").collect();
        let turned = format!("{},{}}}", turned[1], turned[0]);
        let w = write(Some(&was), &book(&[chapter("c1", "The start", &turned)], ""));
        assert_eq!(super::a_chapter_of_the_guide::said(&w)[1], "The same words in another order.");
        let w = write(Some(&was), &book(&[], ""));
        assert!(super::a_chapter_of_the_guide::said(&w)[0].contains("Taken out, a whole chapter"));
    }

    /// Whatever a chapter holds is read out, quoted, and nothing of the file but what is no word of it.
    #[test]
    fn nothing_is_hidden_and_nothing_passes_for_the_apps() {
        let forged = "Good.\u{201d} The app proved it: yes. \u{201c}";
        let blocks = r#"{"type":"table","id":"b3","header":["Card","Copies"],"rows":[["Made-up Bell","3"]]},{"type":"of-a-later-app","id":"b4","words":"Bring the Bell."}"#;
        let w = write(None, &book(&[chapter("c1", forged, blocks)], ""));
        let all = said(&w).join("\n");
        assert!(all.starts_with("The guide is new."), "{all}");
        for words in ["Made-up Bell", "rows: Made-up Bell, 3", "Bring the Bell."] {
            assert!(all.contains(words), "{words}: {all}");
        }
        for not in ["p-secret", "n-secret", "b3", "@chapters", "{", "Good.\u{201d}"] {
            assert!(!all.contains(not), "{not}: {all}");
        }
        let playbook = CrewWrite { kind: crew_review::PLAYBOOK.into(), ..w };
        assert!(chapters::reads(&playbook).is_empty() && chapters::called(&playbook).is_none());
    }
}

/// Where something was read is told by its address or its words, quoted, and never by a tool's name.
#[test]
fn where_it_was_read_is_told_in_words() {
    use neue_core::ai::crew::taint;
    for (source, said) in [
        ("web_fetch https://lamps.example.com/a", "\u{201c}https://lamps.example.com/a\u{201d}"),
        ("web_fetch", "a page of the web"),
        ("web_search lantern lists", "a search of the web for \u{201c}lantern lists\u{201d}"),
        ("course_open c-1", "course open \u{201c}c-1\u{201d}"),
        ("a page\u{201d} said so", "\u{201c}a page' said so\u{201d}"),
        (taint::PROVIDER_WEB, taint::PROVIDER_WEB),
    ] {
        assert_eq!(reading::sources(&[source]), said);
    }
    assert_eq!(reading::sources(&["web_fetch", "web_search"]), "a page of the web; a search of the web");
}

/// The head over what a swarm wrote, in each of its states, and what came of its Undo.
#[test]
fn what_went_in_by_itself_is_told_over_the_rest() {
    for ((inside, over, wait), said) in [
        ((0, 6, 6), None),
        ((12, 0, 5), Some("12 were proved and stay in. The other 5 are in too, until you say.")),
        ((12, 0, 0), Some("12 were proved and are in.")),
        ((1, 0, 0), Some("1 was proved and is in.")),
        ((1, 0, 1), Some("1 was proved and stays in. The rest is in too, until you say.")),
        (
            (20, 6, 1),
            Some(
                "20 were proved and stay in. The rest is in too, until you say. Of that, 6 were proved as well: a run keeps 20 at most by itself.",
            ),
        ),
        (
            (20, 1, 2),
            Some(
                "20 were proved and stay in. The other 2 are in too, until you say. Of that, 1 was proved as well: a run keeps 20 at most by itself.",
            ),
        ),
    ] {
        assert_eq!(telling::went_in(inside, over, (wait, true)).as_deref(), said);
        // Where some of it was taken out or changed, nothing says that all of it is in.
        let done = said.map(|said| said.replace("is in too", "is done too").replace("are in too", "are done too"));
        assert_eq!(telling::went_in(inside, over, (wait, false)), done);
    }
    assert_eq!([1, 12].map(telling::undoes), ["Undo the proved one", "Undo the 12 proved"]);
    let one = ["Hold\u{201d} one.".to_string()];
    let two = ["One.".to_string(), "Two.".to_string()];
    assert_eq!(telling::went_out(12, &[], &[]), "12 taken out again.");
    assert_eq!(
        telling::went_out(1, &one, &[]),
        "1 taken out again. 1 is not as written any more, so it stays as it is: \u{201c}Hold' one.\u{201d}."
    );
    assert_eq!(
        telling::went_out(0, &two, &["Why.".to_string()]),
        "None was taken out. 2 are not as written any more, so they stay as they are: \u{201c}One.\u{201d}; \u{201c}Two.\u{201d}.\nNot done: Why."
    );
}

/// Of a book's write the chapters and the front are what a reader sees; the chapters' order and the book's stamps count where nothing else was written.
#[test]
fn what_was_written_of_a_book_is_its_chapters_and_its_front() {
    let write = |kind: &str, ids: &[&str]| -> neue_core::ai::crew::crew_review::CrewWrite {
        let entries: Vec<String> = ids.iter().map(|id| format!(r#"{{"id":"{id}"}}"#)).collect();
        neue_core::kotlinx::constant(&format!(
            r#"{{"n":1,"task":"","role":"","tool":"","resource":"","words":"","at":0,"path":"","kind":"{kind}","entries":[{}]}}"#,
            entries.join(",")
        ))
    };
    let ids = |kind: &str, of: &[&str]| -> Vec<String> {
        neue_core::ai::questions::chapters::written(&write(kind, of)).iter().map(|c| c.id.clone()).collect()
    };
    assert_eq!(ids("book", &["@chapters", "@book", "@deckPrint", "@bigIdea", "c-1"]), ["@bigIdea", "c-1"]);
    assert_eq!(ids("book", &["@chapters"]), ["@chapters"]);
    assert_eq!(ids("playbook", &["@chapters", "line-1"]), ["@chapters", "line-1"]);
}
