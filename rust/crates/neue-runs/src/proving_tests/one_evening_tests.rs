//! One evening as a person has it, where two pieces meet: a write that is decided in the chat with the tray open on it, a swarm's conversation
//! deleted while the tray asks about it, and a night and a schedule that the app was closed under, taken up at one opening.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::crew::run_profile::{self, OVERNIGHT, RunProfile};
use neue_core::ai::operator_words;
use neue_pages::ai::{AiState, apart, hands};
use neue_pages::desk::Input;
use neue_pages::shell::Note;

use super::*;

/// Kept in the chat with the tray open on it: the question needs no answer any more, its No does nothing, and nothing waits.
#[test]
fn what_is_kept_in_the_chat_is_not_asked_under_an_open_tray() {
    let mut room = room();
    writes(&room, "s", &[WORDS]);
    asked(&mut room);
    press(&mut room, "ai:tray");
    keeps_in_the_chat(&room, 1);
    room.until("not asked", |room| trays(room).open().is_empty().then_some(()));
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("This one needs no answer from you any more."), "{all}");
    if names(&mut room).iter().any(|n| n.starts_with("tray:no:")) {
        press(&mut room, "tray:no:");
    }
    room.ticks(20);
    assert_eq!(states(&room), [KEPT]);
    assert!(trays(&room).all().all(|q| q.state() == State::Dropped) && read(&room, GUIDE).contains(WORDS));
}

/// The conversation deleted: what it wrote is in the guide still, so the question stands, and a No takes it out.
#[test]
fn a_deleted_conversations_write_is_still_the_persons_to_refuse() {
    let mut room = room();
    writes(&room, "s", &[WORDS]);
    asked(&mut room);
    press(&mut room, "ai:tray");
    deletes_its_chat(&room);
    room.ticks(50);
    assert_eq!(trays(&room).open().len(), 1);
    press(&mut room, "tray:no:");
    assert!(!read(&room, GUIDE).contains(WORDS) && trays(&room).open().is_empty());
}

/// The app was ended by force under a night, and a schedule's hour went by while it was shut: at one opening each goes on, once.
#[test]
fn a_night_and_a_missed_schedule_are_taken_up_together() {
    let open = Arc::new(AtomicBool::new(false));
    let gate = open.clone();
    let (mut room, asked) = Room::new(move |body| {
        let looked = body.contains("\"role\":\"tool\"");
        if body.contains("You are a helper") {
            return Says::Words("There were three.");
        }
        if body.contains("Learn the lanterns") {
            let until = Instant::now() + Duration::from_mins(2);
            while !gate.load(Ordering::SeqCst) && Instant::now() < until {
                thread::sleep(Duration::from_millis(3));
            }
            return Says::Words("The lanterns are learned.");
        }
        if body.contains("Count them every day") && !looked {
            return Says::Calls("schedule_run", r#"{"brief":"Count the lanterns","every":"daily"}"#);
        }
        Says::Words("It is set.")
    });
    room.says("Count them every day");
    room.press("ai:yes");
    room.answered();
    hands::new_chat(&mut room.host.app);
    let profile = RunProfile { parts: vec!["Lanterns".into()], ..run_profile::preset(OVERNIGHT, "ask", None, None) };
    let runs = room.runs.clone();
    let start = thread::spawn(move || runs.starts("Learn the lanterns", &profile, operator_words::BY));
    room.until("it is begun", |_| start.is_finished().then_some(()));
    let night = start.join().expect("ended").expect("begun");
    room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    room.runs.crews().settle();
    room.runs.window().talks.settle();
    let due = room.runs.schedules()[0].schedule.next_at();
    let mut again = room.cut();
    // The night is taken up first, then the reports still owed are looked for, and only then does a schedule begin: the app does the three
    // on one thread, in that order.
    again.until("the night goes on", |room| apart::is(&room.host.app, &night).then_some(()));
    let over = Instant::now() + Duration::from_secs(1);
    again.until("the launch is over", |_| (Instant::now() > over).then_some(()));
    let crews = again.runs.crews().clone();
    let ticks = thread::spawn(move || (0..2).for_each(|_| crews.tick_schedules(due)));
    again.until("ticked", |_| ticks.is_finished().then_some(()));
    let run = again.runs.schedules()[0].schedule.last_conversation.clone();
    let said = |room: &Room, id: &str| {
        room.runs.window().talks.stored(id).map(|s| s.turns.iter().map(neue_core::ai::chat::ChatTurn::text).collect())
    };
    let report = again.until("its report", |room| said(room, &run).filter(|all: &Vec<String>| all.len() > 1));
    assert_eq!(report, ["Count the lanterns", "There were three."]);
    assert!(apart::is(&again.host.app, &night), "the night is at work still");
    let counted = asked.lock().expect("held").iter().filter(|b| b.contains("You are a helper")).count();
    assert_eq!((counted, again.runs.schedules().len()), (1, 1));
    open.store(true, Ordering::SeqCst);
}

/// An Overnight run of so many minutes begun as the person begins one: its conversation.
fn overnight(room: &mut Room, minutes: i32) -> String {
    room.host.app.update_settings(|s| s.ai.connections[0].window = Some(200_000));
    let mut profile =
        RunProfile { parts: vec!["Lanterns".into()], ..run_profile::preset(OVERNIGHT, "ask", None, None) };
    profile.budget.minutes = minutes;
    let runs = room.runs.clone();
    let start = thread::spawn(move || runs.starts("Learn the lanterns", &profile, operator_words::BY));
    room.until("it is begun", |_| start.is_finished().then_some(()));
    let id = start.join().expect("ended").expect("begun");
    room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    id
}

fn note(room: &Room) -> String {
    room.host.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default()
}

/// Asks until it is answered, and goes by the answer. A question the app was closed under was not: it says so to whoever asked.
fn asks_once(body: &str) -> Says {
    let told = |words: &str| body.matches(words).count();
    match body.contains("Learn the lanterns") {
        false => Says::Words("Good evening."),
        true if told("\"role\":\"tool\"") > told("Interrupted while it ran") => Says::Words("Then left."),
        true => Says::Calls("ask_user", r#"{"question":"Is it left or right?","options":["Left","Right"]}"#),
    }
}

/// Opened again after a crash, the note of the crash keeps its press whatever the night says beside it (B1497). The app was closed before the
/// night had asked its question, or under it: then the night is told that nobody answered, and what it asks again is said again.
#[test]
fn a_crashs_note_stays_beside_what_the_night_says() {
    for under_it in [false, true] {
        let open = Arc::new(AtomicBool::new(under_it));
        let gate = open.clone();
        let (mut room, asked) = Room::new(move |body| {
            let until = Instant::now() + Duration::from_mins(2);
            while !gate.load(Ordering::SeqCst) && Instant::now() < until {
                thread::sleep(Duration::from_millis(3));
            }
            asks_once(body)
        });
        overnight(&mut room, 480);
        if under_it {
            room.until("it asked", |room| room.talk()?.turns.last()?.tool_uses().first().map(drop));
        }
        room.runs.crews().settle();
        room.runs.window().talks.settle();
        let mut again = room.cut();
        let before = asked.lock().expect("held").len();
        open.store(true, Ordering::SeqCst);
        again.host.app.notes.say(Note::new("The app closed.").lasting(20_000).staying().with("Copy report", |_| {}));
        for said in ["goes on", "asks you something"] {
            let words = again.until(said, |room| Some(note(room)).filter(|n| n.contains(said)));
            assert!(words.starts_with("The app closed. The swarm in "), "{words}");
            assert!(again.host.app.notes.said().is_some_and(Note::acts), "{words}");
        }
        let told = asked.lock().expect("held")[before..].iter().any(|b| b.contains("Interrupted while it ran"));
        assert_eq!(told, under_it, "whether it asked before is known to it");
    }
}

/// Its time up beside the panel: the last note says why it stopped (B1498).
#[test]
fn why_a_swarm_stopped_is_in_the_note_that_stays() {
    let (mut room, _) = Room::new(|body| {
        if !body.contains("Learn the lanterns") {
            return Says::Words("Good evening.");
        }
        thread::sleep(Duration::from_millis(2_500));
        Says::Calls("get_deck", "{}")
    });
    opens(&mut room, 3);
    let id = overnight(&mut room, 1);
    hands::new_chat(&mut room.host.app);
    room.until("it is let go of", |room| (!apart::is(&room.host.app, &id)).then_some(()));
    let words = note(&room);
    assert!(words.contains(" stopped: Its budget of ") && words.contains("is spent. What it said is in"), "{words}");
}

/// A long change that a swarm beside the panel asks for is read whole in the tray, and answered where it is asked.
#[test]
fn a_long_change_of_a_swarm_beside_the_panel_is_read_whole_in_the_tray() {
    let (mut room, _) = Room::new(|body| {
        if !body.contains("Learn the lanterns") {
            return Says::Words("Good evening.");
        }
        let text = format!(
            r#"{{"action":"add","scope":"user","text":"{}and here it ends"}}"#,
            "They hold the lanterns. ".repeat(60)
        );
        Says::Calls("memory", Box::leak(text.into_boxed_str()))
    });
    opens(&mut room, 3);
    room.host.app.update_settings(|s| s.ai.tiers.write = "ask".into());
    overnight(&mut room, 480);
    hands::new_chat(&mut room.host.app);
    press(&mut room, "ai:tray");
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("the middle left out") && all.contains("Show all"), "{all}");
    press(&mut room, "tray:open:");
    let all = on_show(&mut room).join("\n");
    assert!(all.matches("They hold the lanterns.").count() >= 60 && all.contains("Show less"), "{all}");
    press(&mut room, "tray:open:");
    assert!(on_show(&mut room).join("\n").contains("the middle left out"));
}

/// What a swarm asks beside the panel is counted with what waits, stands in the tray, and is answered in its conversation; in a bar whose
/// panel is closed it goes before a report (B1499).
#[test]
fn what_a_swarm_asks_beside_the_panel_stands_in_the_tray() {
    let (mut room, _) = Room::new(asks_once);
    let id = overnight(&mut room, 480);
    hands::new_chat(&mut room.host.app);
    room.until("it asks", |room| note(room).contains("asks you something").then_some(()));
    for open in [false, true] {
        hands::set_open(&mut room.host.app, open);
        let all = on_show(&mut room);
        assert_eq!(all.iter().filter(|w| w.contains("1 question for you")).count(), 1, "open: {open}: {all:?}");
    }
    press(&mut room, "ai:tray");
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("Is it left or right?") && !all.contains("Nothing waits for you"), "{all}");
    press(&mut room, "tray:talk:");
    assert_eq!(room.talk().map(|s| s.id), Some(id));
    let all = on_show(&mut room).join("\n");
    assert!(all.contains("Is it left or right?") && !all.contains("question for you"), "{all}");
}

const CARD: &str =
    r#"{"title":"One Moth fewer","why":"Too many (judgment)","ops":[{"op":"remove","card":"Made-up Moth","count":1}]}"#;
const HELD: &str = r#"{"claim":"One Moth fewer is right","why":"It is too many","for":["It is dull"],"against":["It is safe"],"changes":"The list","ops":[{"op":"remove","card":"Made-up Moth","count":1}]}"#;

/// One change on a card in the chat and as a question of the tray, in either order: what the person says in one place is said in the other.
#[test]
fn a_no_in_the_tray_is_a_no_on_the_card() {
    for first in ["deck_propose", "hold_question"] {
        for answer in ["tray:no:", "ai:decline:", "ai:apply:"] {
            let (mut room, _) = Room::new(move |body| {
                let last = &body[body.rfind("\"role\":\"user\"").unwrap_or(0)..];
                match (last.contains("\"role\":\"tool\""), last.contains("First") == (first == "deck_propose")) {
                    (true, _) => Says::Words("There."),
                    (_, true) => Says::Calls("deck_propose", CARD),
                    (_, false) => Says::Calls("hold_question", HELD),
                }
            });
            opens(&mut room, 3);
            room.says("First of all");
            room.answered();
            room.says("And then");
            let id = room.answered().id;
            if answer == "tray:no:" {
                press(&mut room, "ai:tray");
            }
            press(&mut room, answer);
            room.ticks(5);
            assert!(trays(&room).open().is_empty(), "{first} {answer}");
            if answer != "tray:no:" {
                assert!(trays(&room).all().all(|q| q.state() == State::Dropped), "{first} {answer}: no no was said");
                continue;
            }
            press(&mut room, "tray:close");
            for reopened in [false, true] {
                if reopened {
                    hands::new_chat(&mut room.host.app);
                    room.ticks(3);
                    hands::open_kept(&mut room.host.app, &id);
                }
                let all = on_show(&mut room).join("\n");
                assert!(all.contains("You said no\n") && all.contains("That is this very change"), "{reopened}: {all}");
                assert!(!names(&mut room).iter().any(|n| n.starts_with("ai:decline:")), "{reopened}");
            }
            // Their newer word goes before their older one.
            press(&mut room, "ai:apply:");
            assert_eq!(room.host.app.builder.deck.main.len(), 39);
            assert!(trays(&room).all().all(|q| q.state() != State::No));
        }
    }
}

/// Claude starts a crew while the person writes: what they had written stays in the box, and what they type on goes on after it (IMPROVEMENTS 33).
#[test]
fn a_crew_claude_starts_leaves_what_the_person_was_writing() {
    for spoken in [false, true] {
        let (mut room, _) = Room::new(asks_once);
        if spoken {
            room.says("Good evening");
            room.answered();
        }
        press(&mut room, "ai:box");
        room.host.dispatch(Input::Typed("half a"));
        overnight(&mut room, 480);
        room.host.dispatch(Input::Typed(" thought"));
        room.until("it asks", |room| room.host.app.held::<AiState>()?.asked().map(|_| ()));
        let all = on_show(&mut room);
        assert!(all.iter().any(|w| w == "half a thought"), "spoken: {spoken}: {all:?}");
    }
}
