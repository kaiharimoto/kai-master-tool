//! What two things made apart do together, as reviewer B found them falling on the second joined tree (1 January).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::run_profile::{self, LOOK_ONLY, RunBudget, RunProfile};
use neue_core::ai::operator_words;
use neue_pages::ai::{AiState, hands};

use crate::crews::tests::{Room, Says, begun};
use crate::tools_tests::heard;

fn begins(room: &mut Room) -> String {
    let profile = RunProfile { budget: RunBudget::of_minutes(60), ..run_profile::preset(LOOK_ONLY, "ask", None, None) };
    let runs = room.runs.clone();
    let start = begun(move || runs.starts("Say what the lantern does", &profile, operator_words::BY));
    room.until("it is begun", |_| start.is_finished().then_some(()));
    start.join().expect("ended").expect("begun")
}

fn over(room: &mut Room, id: &str) {
    let quiet = |room: &Room| {
        let still = room.host.app.held::<AiState>().is_some_and(|ai| !ai.running() && !ai.is_checked_now());
        (still && room.runs.crews().budgeted(id).is_none()).then_some(())
    };
    room.until("it is over", |room| quiet(room));
    room.ticks(30);
    room.until("it is over", |room| quiet(room));
    room.runs.crews().settle();
}

fn goes_by(room: &mut Room, time: Duration) {
    let begun = Instant::now();
    while begun.elapsed() < time {
        room.ticks(1);
        thread::sleep(Duration::from_millis(5));
    }
}

/// The last answer of a run is looked at once it is over, and each call of that look is a later line of its log: the night is told once all
/// the same, with what the look cost in it.
#[test]
fn a_night_whose_last_answer_is_looked_at_has_one_report() {
    const ANSWER: &str = "[[Made-up Lantern]] is a level 4 with 1500 ATK, and it cannot be destroyed by battle. You should summon it \
                          first: it negates 2 effects each turn.";
    let (mut room, _) = Room::new(|body| {
        if !body.contains("You check another assistant's") {
            return Says::Words(ANSWER);
        }
        // As long as a look takes beside the reports' own: theirs is every 50 ms here, and every 15 seconds in the app.
        thread::sleep(Duration::from_millis(600));
        if heard(body) == 0 {
            Says::Calls("card_info", r#"{"cards":["Made-up Lantern"]}"#)
        } else {
            Says::Words(r#"{\"claims\": []}"#)
        }
    });
    room.host.app.update_settings(|s| s.ai.fact_check = true);
    room.runs.launch(false);
    let id = begins(&mut room);
    over(&mut room, &id);
    goes_by(&mut room, Duration::from_secs(3));
    assert_eq!(room.root.files("ai/nights").unwrap_or_default().len(), 1);
}

/// What the person asks in a swarm's conversation once its run is over is theirs: answered whole it is no part of the run, and stopped
/// neither.
#[test]
fn a_question_stopped_after_the_run_is_not_the_runs() {
    let asked = Arc::new(AtomicBool::new(false));
    let own = asked.clone();
    let (mut room, _) = Room::new(move |body| {
        if body[body.rfind("\"role\":\"user\"").unwrap_or(0)..].contains("What shall I eat") {
            own.store(true, Ordering::SeqCst);
            thread::sleep(Duration::from_secs(2));
        }
        Says::Words("It lights the way.")
    });
    let id = begins(&mut room);
    over(&mut room, &id);
    let spent = |room: &Room| {
        room.runs.crews().settle();
        (room.runs.crews().shown(&id).expect("a crew").spent, room.runs.crews().cut_off(&id))
    };
    let was = spent(&room);
    room.says("And the bell?");
    room.answered();
    assert_eq!(spent(&room), was, "answered whole");
    room.says("What shall I eat tonight?");
    room.until("it is asked", |_| asked.load(Ordering::SeqCst).then_some(()));
    hands::stops(&mut room.host.app);
    goes_by(&mut room, Duration::from_secs(3));
    assert_eq!(spent(&room), was, "stopped");
}

/// A note of Claude's that found no room beside an agent's long ones was read by nobody as the run ends: Claude is told so.
#[test]
fn a_note_of_claudes_that_found_no_room_is_not_read() {
    const LONG: usize = 2;
    let (sent, go) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
    let (own, waits) = (sent.clone(), go.clone());
    let long: &'static str =
        Box::leak(format!(r#"{{"to":"root","text":"{}"}}"#, "lantern ".repeat(1_400)).into_boxed_str());
    let (mut room, asked) = Room::new(move |body| {
        if body.contains("You are a helper") {
            if own.fetch_add(1, Ordering::SeqCst) < LONG {
                return Says::Calls("agent_send", long);
            }
            let until = Instant::now() + Duration::from_secs(20);
            while !waits.load(Ordering::SeqCst) && Instant::now() < until {
                thread::sleep(Duration::from_millis(5));
            }
            return Says::Words("There were three.");
        }
        match heard(body) {
            0 => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"Count the lanterns"}"#),
            1 => Says::Calls("agent_wait", "{}"),
            _ => Says::Words("Three."),
        }
    });
    let id = begins(&mut room);
    room.until("the notes", |_| (sent.load(Ordering::SeqCst) > LONG).then_some(()));
    room.runs.crews().claude_says(&id, crew_log::ROOT, "Count the tin ones too.").expect("sent");
    go.store(true, Ordering::SeqCst);
    over(&mut room, &id);
    assert!(
        !asked.lock().expect("held").iter().any(|body| body.contains("Count the tin ones too")),
        "it found no room"
    );
    let unread = room.runs.crews().of(&id).unread_from(crew_log::ROOT, operator_words::BY);
    assert_eq!(unread, 1, "by which `root_done` tells Claude that nobody read it, and a tool's answer its root");
}
