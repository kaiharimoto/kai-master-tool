//! One evening as a person has it, where two pieces meet: a write that is decided in the chat with the tray open on it, a swarm's conversation
//! deleted while the tray asks about it, and a night and a schedule that the app was closed under, taken up at one opening.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::crew::run_profile::{self, OVERNIGHT, RunProfile};
use neue_core::ai::operator_words;
use neue_pages::ai::{AiState, apart, hands};

use super::*;

/// Kept in the chat with the tray open on it: the question needs no answer any more, its No does nothing, and nothing waits.
#[test]
fn what_is_kept_in_the_chat_is_not_asked_under_an_open_tray() {
    let mut room = room();
    writes(&room, "s", &[WORDS]);
    asked(&mut room);
    press(&mut room, "ai:tray");
    Engine::keep(&*room.runs, "s", 1).expect("kept");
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
    Engine::gone(&*room.runs, "s").expect("gone");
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
