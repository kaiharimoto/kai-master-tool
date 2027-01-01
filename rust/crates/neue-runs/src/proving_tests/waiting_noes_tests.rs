//! A no to a write on which a later one stands: it is kept as said, and carried out once the later one is decided, whatever becomes of that and
//! whether or not the app was closed meanwhile. One that cannot be carried out then is asked again.

use neue_core::ai::playbook::playbook::{self, Kind, Play, Playbook};
use neue_core::ai::questions::{asking, telling};
use neue_core::ai::remote::remote_messages::Decide;

use super::*;

const OLD: &str = "An old line.";

/// The guide made `text` by an agent of `crew`, as one write.
fn makes(room: &Room, crew: &str, text: &str) {
    let reviews = room.runs.crews().reviews();
    let outside = reviews.outside();
    outside.begun_here(crew).expect("marked");
    outside.taint(crew, "t1", &["web_fetch a page".to_string()]).expect("kept");
    let before = reviews.snapshot("memory", &[format!("guide:{DECK}")]).expect("read");
    put(room, GUIDE, text);
    let by = Writer { crew, ..WORKER };
    reviews.wrote(by, ("memory", "Wrote what the page says"), &before, None, hour()).expect("put down");
}

/// The one principle of the deck made `body`, as one write.
fn plays(room: &Room, body: &str) {
    let play = Play { body: body.into(), ..Play::new("line-1", Kind::Principle, "The Harbour") };
    let book = Playbook { entries: vec![play], ..Playbook::new(DECK) };
    let reviews = room.runs.crews().reviews();
    let before = reviews.snapshot("playbook_write", &[format!("playbook:{DECK}")]).expect("read");
    put(room, &format!("ai/{}", playbook::path(DECK)), &playbook::write(&book).expect("written"));
    reviews.wrote(WORKER, ("playbook_write", "Wrote it"), &before, None, hour()).expect("put down");
}

/// The person's word on the write `n` of `crew` alone, by a letter of their phone.
fn says(room: &mut Room, crew: &str, n: i32, yes: bool) -> Result<String, String> {
    let of = proven_alone::asked_of(crew, n);
    let q = trays(room).all().find(|q| q.does.as_ref().is_some_and(|d| d.of == of)).expect("asked").clone();
    let asks = room.runs.phone_asks();
    let single = asks.iter().find(|a| a.question.as_ref().is_some_and(|own| own.id == q.id));
    let parts = asks.iter().filter_map(telling::listed).flatten().find(|(id, _)| *id == q.id);
    let letter = Decide {
        deck: DECK.into(),
        id: if single.is_some() { q.id.clone() } else { telling::SEVERAL.to_string() },
        yes,
        why: String::new(),
        print: single.and_then(telling::print_ask).unwrap_or_default(),
        approval: None,
        parts: parts.iter().map(|(id, print)| format!("{id}/{print}")).collect(),
    };
    let said = neue_pages::remote::decided(&mut room.host.app, &letter, "phone-1");
    for _ in 0..3 {
        on_show(room);
    }
    said
}

fn questions(room: &mut Room, n: usize) {
    room.until("they are asked", |room| {
        on_show(room);
        (trays(room).open().len() == n).then_some(())
    });
}

fn state(room: &Room, crew: &str, n: i32) -> String {
    room.runs.crews().reviews().of(crew).iter().find(|w| w.n == n).expect("there").state.clone()
}

/// By the presses of the tray, one by one: said in plain words, and both are out in the end.
#[test]
fn a_no_that_had_to_wait_is_carried_out_once_it_can_be() {
    let mut room = room();
    put(&room, GUIDE, &format!("- {OLD}\n"));
    makes(&room, "s", "- Another line.\n");
    makes(&room, "s", "- Another line.\n- One more.\n");
    questions(&mut room, 2);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:singly");
    press(&mut room, "tray:no:");
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("which waits too.") && !all.contains("It is not asked again."), "{all}");
    assert_eq!(states(&room), [PENDING, PENDING]);
    press(&mut room, "tray:no:");
    room.ticks(20);
    assert_eq!(states(&room), [UNDONE, UNDONE]);
    assert_eq!(read(&room, GUIDE), format!("- {OLD}\n"));
    assert!(trays(&room).all().all(|q| q.became().is_some_and(|e| e.kind == tray::UNDONE)));
}

/// Kept, refused, or taken out in the chat, with the app closed and opened in between: what was refused goes out by itself, once.
#[test]
fn whatever_becomes_of_the_later_one_the_no_is_carried_out() {
    for later in ["yes", "no", "chat", "restart"] {
        let mut room = room();
        put(&room, GUIDE, &format!("- {OLD}\n"));
        makes(&room, "s", "- Another line.\n");
        makes(&room, "s", "- Another line.\n- One more.\n");
        questions(&mut room, 2);
        let said = says(&mut room, "s", 1, false).expect("taken");
        assert!(said.contains("later change to the same place"), "{said}");
        assert_eq!((states(&room), trays(&room).open().len()), (vec![PENDING.to_string(); 2], 1), "{later}");
        if later == "restart" {
            room = room.cut();
            opens(&mut room, 3);
            on_show(&mut room);
        }
        match later {
            "yes" | "restart" => drop(says(&mut room, "s", 2, true).expect("taken")),
            "no" => drop(says(&mut room, "s", 2, false).expect("taken")),
            _ => undoes_in_the_chat(&room, 2),
        }
        room.until("it is out", |room| {
            on_show(room);
            (state(room, "s", 1) == UNDONE).then_some(())
        });
        let guide = read(&room, GUIDE);
        assert!(guide.contains(OLD) && !guide.contains("Another line."), "{later}: {guide}");
        assert_eq!(guide.contains("One more."), ["yes", "restart"].contains(&later), "{later}: {guide}");
        assert!(trays(&room).open().is_empty(), "{later}");
    }
}

/// A line that a later write, of the same swarm or of another night's, put another in place of: a no to both leaves neither.
#[test]
fn what_was_refused_does_not_come_back_with_a_no_to_what_replaced_it() {
    for second in ["s", "n2"] {
        for order in [[0, 1], [1, 0]] {
            let mut room = room();
            makes(&room, "s", "- The first.\n");
            makes(&room, second, "- The second.\n");
            questions(&mut room, 2);
            let both = [("s", 1), (second, if second == "s" { 2 } else { 1 })];
            for at in order {
                let (crew, n) = both[at];
                says(&mut room, crew, n, false).expect("taken");
            }
            assert_eq!(both.map(|(crew, n)| state(&room, crew, n)), [UNDONE, UNDONE], "{second} {order:?}");
            assert!(!read(&room, GUIDE).contains("The "), "{second} {order:?}: {}", read(&room, GUIDE));
        }
    }
}

/// Three writes, each of which put a line in place of the one before, and a no to each, the oldest first: the last one frees them all.
#[test]
fn a_no_to_the_last_of_several_frees_each_before_it() {
    let mut room = room();
    for (crew, line) in [("s", "first"), ("n2", "second"), ("n3", "third")] {
        makes(&room, crew, &format!("- The {line}.\n"));
    }
    questions(&mut room, 3);
    for crew in ["s", "n2", "n3"] {
        says(&mut room, crew, 1, false).expect("taken");
    }
    assert_eq!(["s", "n2", "n3"].map(|crew| state(&room, crew, 1)), [UNDONE, UNDONE, UNDONE]);
    assert!(!read(&room, GUIDE).contains("The "), "{}", read(&room, GUIDE));
}

/// A yes taken back while a later write stands on it: taken out as soon as that one is decided.
#[test]
fn a_yes_taken_back_waits_for_the_later_one_too() {
    let mut room = room();
    makes(&room, "s", "- The first.\n");
    questions(&mut room, 1);
    says(&mut room, "s", 1, true).expect("taken");
    makes(&room, "n2", "- The second.\n");
    questions(&mut room, 1);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:answered");
    press(&mut room, "tray:back:");
    on_show(&mut room);
    assert_eq!((state(&room, "s", 1).as_str(), state(&room, "n2", 1).as_str()), (KEPT, PENDING));
    says(&mut room, "n2", 1, false).expect("taken");
    room.until("it is out", |room| {
        on_show(room);
        (state(room, "s", 1) == UNDONE).then_some(())
    });
    assert!(!read(&room, GUIDE).contains("The "), "{}", read(&room, GUIDE));
    room.ticks(20);
    assert!(trays(&room).open().is_empty());
}

/// Yes, taken back, and then no or not, all under a later write: the page says what waits and offers nothing to press for it, the no stands, and it is
/// carried out as the others are.
#[test]
fn a_no_after_a_yes_waits_too() {
    for no in [false, true] {
        let mut room = room();
        makes(&room, "s", "- The first.\n");
        questions(&mut room, 1);
        let id = trays(&room).open()[0].id.clone();
        press(&mut room, "ai:tray");
        press(&mut room, "tray:yes:");
        makes(&room, "n2", "- The second.\n");
        questions(&mut room, 1);
        press(&mut room, "ai:tray");
        press(&mut room, "tray:answered");
        press(&mut room, &format!("tray:back:{id}"));
        press(&mut room, "tray:waiting");
        if no {
            press(&mut room, &format!("tray:no:{id}"));
        }
        assert_eq!(trays(&room).get(&id).map(Question::state) == Some(State::No), no);
        let all = on_show(&mut room).join("\n");
        assert!(all.contains(if no { "which waits too." } else { "until the later change" }), "{all}");
        assert!(!all.contains("decide it first"), "{all}");
        assert!(!names(&mut room).iter().any(|n| n.starts_with("tray:do:")));
        assert_eq!(state(&room, "s", 1), KEPT);
        says(&mut room, "n2", 1, false).expect("taken");
        room.until("it is out", |room| {
            on_show(room);
            (state(room, "s", 1) == UNDONE).then_some(())
        });
        assert!(!read(&room, GUIDE).contains("The "), "{}", read(&room, GUIDE));
    }
}

/// A line of play written again by a later write that is kept: what stands is the later one's, so the no cannot be carried out. It is asked again and
/// says why, and nothing is taken out.
#[test]
fn a_no_that_cannot_be_carried_out_any_more_is_asked_again() {
    let mut room = room();
    plays(&room, "It is kept.");
    plays(&room, "It is played.");
    questions(&mut room, 2);
    // A yes first, which leaves nothing for the no to wait for.
    says(&mut room, "s", 2, true).expect("taken");
    let why = says(&mut room, "s", 1, false).expect_err("it cannot");
    assert!(why.contains("so it is asked again"), "{why}");
    assert_eq!((state(&room, "s", 1).as_str(), trays(&room).open().len()), (PENDING, 1));
    assert!(read(&room, &format!("ai/{}", playbook::path(DECK))).contains("It is played."));
    // Asked again, their word is a no still: nobody but them keeps it.
    let reviews = room.runs.crews().reviews();
    assert!(
        reviews.keep("s", 1, "Claude, for you at the desk").is_err_and(|why| why.contains("said no to this write"))
    );
    assert!(!trays(&room).all().any(|q| q.events.iter().any(|e| e.kind == tray::BACK)), "and nobody took it back");
    press(&mut room, "ai:tray");
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("it could not be done or undone"), "{all}");
    room.ticks(50);
    let asked = trays(&room).all().map(|q| q.events.len()).sum::<usize>();
    room.ticks(50);
    assert_eq!(trays(&room).all().map(|q| q.events.len()).sum::<usize>(), asked, "once, and not again and again");
}

/// A yes taken back that fails for another reason than a later write is tried once, and then the person's to press.
#[test]
fn what_cannot_be_taken_out_is_not_tried_again_by_itself() {
    let mut room = room();
    plays(&room, "It is kept.");
    plays(&room, "It is played.");
    questions(&mut room, 2);
    for n in [1, 2] {
        says(&mut room, "s", n, true).expect("taken");
    }
    press(&mut room, "ai:more");
    press(&mut room, "ai:directory:find");
    room.host.dispatch(neue_pages::desk::Input::Typed("waiting tray"));
    press(&mut room, "ai:directory:row:");
    let of = proven_alone::asked_of("s", 1);
    let id = trays(&room).all().find(|q| q.does.as_ref().is_some_and(|d| d.of == of)).expect("there").id.clone();
    press(&mut room, &format!("tray:back:{id}"));
    let failed = |room: &Room| {
        let tray = trays(room);
        tray.get(&id).expect("there").events.iter().filter(|e| e.kind == tray::FAILED).count()
    };
    assert_eq!(failed(&room), 1);
    makes(&room, "n2", "- One more.\n");
    questions(&mut room, 1);
    assert_eq!((failed(&room), state(&room, "s", 1).as_str()), (1, KEPT));
}

/// A no in the tray's file that this desk did not take, as a file that came by a sync may hold, sets nothing going.
#[test]
fn a_no_that_was_not_said_here_takes_nothing_out() {
    let mut room = room();
    makes(&room, "s", "- The first.\n");
    questions(&mut room, 1);
    let tray = trays(&room);
    let (id, print) = tray.open().first().map(|q| (q.id.clone(), q.print())).expect("asked");
    let here = asking::Here { now: hour(), on: "desk-9", via: "desk" };
    let no = asking::answer(&tray, &id, &print, false, "", &here).expect("taken");
    put(&room, &tray_file(), &tray::encode(&no).expect("written"));
    room = room.cut();
    opens(&mut room, 3);
    // And something else of the reviews' moves, by which the noes are looked at.
    makes(&room, "n2", "- The first.\n- The second.\n");
    questions(&mut room, 1);
    room.ticks(50);
    assert_eq!(state(&room, "s", 1), PENDING);
    assert!(read(&room, GUIDE).contains("The first."));
    // Nor does the page say that it waits for its turn, where a later write stands on it.
    makes(&room, "n3", "- The second.\n");
    questions(&mut room, 2);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:answered");
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("The first.") && !all.contains("which waits too."), "{all}");
}

/// The same of a write that a yes here had let in: a file with a no and a taking out that waits, as from another desk, leaves it in, and offers the press.
#[test]
fn a_no_that_was_not_said_here_takes_out_nothing_that_a_yes_let_in() {
    let mut room = room();
    makes(&room, "s", "- The first.\n");
    questions(&mut room, 1);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:yes:");
    let tray = trays(&room);
    let q = tray.all().next().expect("there").clone();
    let here = asking::Here { now: hour(), on: "desk-9", via: "desk" };
    let back = asking::take_back(&tray, &q.id, &here).expect("it was a yes");
    let print = back.get(&q.id).expect("there").print();
    let no = asking::answer(&back, &q.id, &print, false, "", &here).expect("taken");
    let failed = asking::Became::Failed(neue_core::ai::crew::crew_review::LATER.to_string());
    let theirs = asking::became(&no, &q.id, &failed, &here);
    put(&room, &tray_file(), &tray::encode(&theirs).expect("written"));
    room = room.cut();
    opens(&mut room, 3);
    makes(&room, "n2", "- The first.\n- One more.\n");
    questions(&mut room, 1);
    room.ticks(50);
    assert_eq!(state(&room, "s", 1), KEPT);
    press(&mut room, "ai:tray");
    press(&mut room, "tray:answered");
    let all = on_show(&mut room).join("\n");
    assert!(!all.contains("which waits too."), "{all}");
    press(&mut room, "tray:do:");
    assert_eq!(state(&room, "s", 1), UNDONE, "by the person's press");
}
