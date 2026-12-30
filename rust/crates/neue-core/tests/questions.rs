//! The question tray (IMPROVEMENTS 126): a question waits for the person while the work goes on, and a no is never asked again.

use neue_core::ai::deck_learning;
use neue_core::ai::questions::asking::{self, Ask, Became, Held, Here};
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{self, Asker, Deed, Event, Owed, Point, Question, State, Tray};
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
    assert!(q.answer().is_none() && q.owed().is_none() && q.done().is_none());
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
        assert!(matches!(&said, Held::Answered(State::No, a) if a.at == 9), "{said:?}");
        let told = telling::held(&tray, &said);
        assert!(told.contains("not asked again") && told.contains("I win through it by hand."), "{told}");
    }
    // In other words: only with Ai's word on how it differs, which the person is shown.
    let other = "The Lantern line is not worth playing into Made-up Dragon going second";
    let said = asking::hold(&tray, &ask(other), 50);
    assert_eq!(said, Held::Alike(vec![id]));
    assert!(telling::held(&tray, &said).contains("the person said no"));
    let (tray, another) = held(&tray, &Ask { unlike: "Only going second".into(), ..ask(other) }, 50);
    assert_eq!(tray.get(&another).map(|q| q.unlike.as_str()), Some("Only going second"));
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
    // Another change under the very same words is another question.
    let (tray, second) = held(&tray, &plan("Side the Harbour in, going second", "in: 1"), 51);
    assert_ne!(id, second);
    let q = tray.get(&second).expect("there");
    assert!(
        q.changes_as(q.does.as_ref().expect("a change"))
            && !tray.get(&id).expect("there").changes_as(q.does.as_ref().expect("a change"))
    );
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
    let Held::Waits(tray, same) = asking::hold(&tray, &more, 8) else { panic!("it waits") };
    let q = tray.get(&id).expect("there");
    assert_eq!((same.as_str(), tray.all().count(), q.con.len(), q.con[1].at), (id.as_str(), 1, 2, 8));
    assert_eq!(q.outside, ["a page"]);
    // An answer given to what was shown before is no answer to this.
    let late = asking::answer(&tray, &id, &before, true, "", &DESK);
    assert!(late.as_ref().is_err_and(|why| why.contains("More was found")), "{late:?}");
    // There is an end to it, which asks nothing of anybody.
    let flood: Vec<Point> = (0..50).map(|n| point(&format!("point {n}"))).collect();
    let Held::Waits(tray, _) = asking::hold(&tray, &Ask { pro: flood, ..ask(CLAIM) }, 9) else { panic!("it waits") };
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

#[test]
fn an_answer_can_be_taken_back_and_what_it_did_is_owed_its_undoing() {
    let (tray, id) = held(&Tray::of("deck-1"), &plan(CLAIM, "in: 3"), 5);
    let owed = |tray: &Tray| tray.get(&id).expect("there").owed();
    assert_eq!(owed(&tray), None);
    let yes = says(&tray, &id, true, "", 9);
    assert_eq!(owed(&yes), Some(Owed::Do));
    assert!(asking::answer(&yes, &id, &yes.get(&id).expect("there").print(), false, "", &DESK).is_err(), "answered");
    let done = asking::became(&yes, &id, &Became::Done(vec!["plan-1".into()]), 10);
    assert_eq!(
        (owed(&done), done.get(&id).and_then(Question::done).map(|e| e.made.clone())),
        (None, Some(vec!["plan-1".into()]))
    );
    // Nothing is owed: nothing more is written.
    assert_eq!(asking::became(&done, &id, &Became::Done(Vec::new()), 11), done);
    let back = asking::take_back(&done, &id, &DESK).expect("taken back");
    assert_eq!((back.get(&id).map(Question::state), owed(&back)), (Some(State::Open), Some(Owed::Undo)));
    assert!(asking::take_back(&back, &id, &DESK).is_err(), "nothing to take back");
    let undone = asking::became(&back, &id, &Became::Undone, 2_000);
    assert_eq!(owed(&undone), None);
    // And yes again does it again.
    assert_eq!(owed(&says(&undone, &id, true, "", 3_000)), Some(Owed::Do));
    // What failed says why, and is not tried again and again.
    let failed = asking::became(&yes, &id, &Became::Failed("The deck has changed".into()), 10);
    assert_eq!((owed(&failed), failed.get(&id).map(Question::state)), (None, Some(State::Yes)));
    assert_eq!(failed.get(&id).and_then(|q| q.events.last()).map(|e| e.words.as_str()), Some("The deck has changed"));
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
    let Held::Waits(again, _) = asking::hold(&dropped, &ask("The Harbour goes"), 1_200) else { panic!("it waits") };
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
            let went = match next(6) {
                0 | 1 => {
                    let more = Ask { pro: vec![point(&format!("{on}{}", next(3)))], ..ask(claim) };
                    match asking::hold(tray, &more, here.now) {
                        Held::New(tray, _) | Held::Waits(tray, _) => Some(tray),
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

/// One change put in different words on two devices that had not met: once either is answered, the other is not asked.
#[test]
fn one_change_asked_on_two_devices_is_answered_once() {
    let (desk, id) = held(&Tray::of("d"), &plan("Side the Harbour in", "in: 3"), 1);
    let (phone, _) = held(&Tray::of("d"), &plan("Bring three of the Harbour", "in: 3"), 2);
    let both = tray::join(&desk, &phone);
    assert_eq!(both.open().len(), 2);
    assert!(says(&both, &id, false, "", 3).open().is_empty());
}

#[test]
fn it_is_read_as_it_was_written_and_a_newer_versions_words_are_kept() {
    let (tray, id) = held(&Tray::of("deck-1"), &plan(CLAIM, "in: 3"), 5);
    let tray = asking::became(&says(&tray, &id, true, "Yes.", 9), &id, &Became::Done(vec!["x".into()]), 10);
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
    assert!(kinds.iter().all(|(kind, stored)| kind == stored), "{kinds:?}");
    assert_eq!(tray::words("The Harbour's not (yet) a 3-of!"), ["harbour", "s", "not", "yet", "3", "of"]);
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
    assert!(telling::line(tray.get(&three).expect("there")).contains("no answer any more"));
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
            Held::New(next, _) | Held::Waits(next, _) => tray = next,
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
