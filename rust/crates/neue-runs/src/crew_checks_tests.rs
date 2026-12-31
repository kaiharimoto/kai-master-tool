//! A swarm under the app's own settings, whose answers are looked at (B1631): its run's last alone, by a helper that its budget pays for. Every
//! request the made-up model got is in the crew's log, and a conversation of the person's own is as it always was.

use std::sync::{Arc, Mutex};

use neue_core::ai::chat::{AiSession, ChatTurn, Role};
use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::run_profile::{self, LOOK_ONLY, OVERNIGHT, RunBudget, RunProfile};
use neue_core::ai::operator_words;
use neue_core::stored::generated::AiPrefs;
use neue_pages::ai::AiState;

use crate::crews::tests::{Room, Says, begun};

/// An answer worth a look, one claim of it wrong.
const ANSWER: &str = "[[Made-up Lantern]] is a level 4 with 1500 ATK, and it cannot be destroyed by battle. You should summon it first: \
                      it negates 2 effects each turn.";
const WRONG: &str = r#"{\"claims\": [{\"claim\": \"It negates 2 effects each turn\", \"verdict\": \"wrong\", \"correction\": \"It negates 1\", \"source\": \"card_info\"}]}"#;

fn checks(body: &str) -> bool {
    body.contains("You check another assistant's")
}

fn corrects(body: &str) -> bool {
    let last = &body[body.rfind("\"role\":\"user\"").unwrap_or(0)..];
    !checks(body) && last.contains("found these claims wrong")
}

/// The app as it is installed: nothing of Ai's settings turned off.
fn room() -> (Room, Arc<Mutex<Vec<String>>>) {
    let (mut room, asked) = Room::new(|body| match () {
        () if checks(body) && !body.contains("\"role\":\"tool\"") => {
            Says::Calls("card_info", r#"{"cards":["Made-up Lantern"]}"#)
        }
        () if checks(body) => Says::Words(WRONG),
        () if corrects(body) => Says::Words("**Correction:** it negates one effect each turn."),
        () => Says::Words(ANSWER),
    });
    room.host.app.update_settings(|s| s.ai.fact_check = neue_core::kotlinx::constant::<AiPrefs>("{}").fact_check);
    assert!(room.host.app.settings().ai.fact_check, "on as the app comes");
    (room, asked)
}

/// Until its run is over and nothing is looked at any more.
fn over(room: &mut Room, id: &str) -> (AiSession, CrewSnapshot) {
    let quiet = |room: &Room| {
        let still = room.host.app.held::<AiState>().is_some_and(|ai| !ai.running() && !ai.is_checked_now());
        (still && room.runs.crews().budgeted(id).is_none()).then_some(())
    };
    room.until("it is over", |room| quiet(room));
    room.ticks(30);
    room.until("it is over", |room| quiet(room));
    (room.talk().expect("a talk"), room.runs.crews().shown(id).expect("a crew"))
}

fn begins(room: &mut Room, profile: RunProfile) -> String {
    let runs = room.runs.clone();
    let start = begun(move || runs.starts("Say what the lantern does", &profile, operator_words::BY));
    room.until("it is begun", |_| start.is_finished().then_some(()));
    start.join().expect("ended").expect("begun")
}

/// How many calls the crew's log has, and what they read.
fn logged(room: &Room, id: &str) -> (usize, i64) {
    let log = room.runs.crews().of(id).entries();
    let spent = || log.iter().filter(|e| e.kind == crew_log::SPENT);
    (spent().count(), spent().map(|e| e.input).sum())
}

#[test]
fn the_last_answer_of_a_run_is_looked_at_and_the_run_pays_for_it() {
    for preset in [OVERNIGHT, LOOK_ONLY] {
        let (mut room, asked) = room();
        let parts = if preset == OVERNIGHT { vec!["The lantern".to_string(), "The bell".into()] } else { Vec::new() };
        let profile =
            RunProfile { parts, budget: RunBudget::of_minutes(60), ..run_profile::preset(preset, "ask", None, None) };
        let id = begins(&mut room, profile);
        let (talk, crew) = over(&mut room, &id);
        let count = |of: &dyn Fn(&str) -> bool| asked.lock().expect("held").iter().filter(|body| of(body)).count();
        let (all, looked, put_right) = (count(&|_| true), count(&checks), count(&corrects));
        assert_eq!((looked, put_right), (2, 1), "{preset}: one look of two rounds, and one answer put right");
        let answers = talk.turns.iter().filter(|t| t.role == Role::Assistant && t.text() == ANSWER).count();
        assert_eq!(all, answers + 3, "{preset}");
        assert!(preset == LOOK_ONLY || answers > 1, "it was cued on: {answers}");
        // Under the last answer of the run, and under no other.
        let last = talk.turns.iter().rposition(|t| t.text() == ANSWER).expect("an answer");
        let of: Vec<_> = talk.checks.iter().map(|c| usize::try_from(c.turn).expect("a turn")).collect();
        assert_eq!(of, [last], "{preset}");
        assert_eq!(
            talk.turns.last().map(ChatTurn::text).as_deref(),
            Some("**Correction:** it negates one effect each turn.")
        );
        // Each request once, with what it read.
        let sum = i64::try_from(all).expect("few") * 10;
        assert_eq!(logged(&room, &id), (all, sum), "{preset}");
        assert_eq!((crew.spent.input, talk.usage.input), (sum, sum), "{preset}");

        // What the person asks there afterwards is theirs: looked at as ever, and no part of the run.
        room.says("And the bell?");
        room.until("it is looked at", |room| (room.talk()?.checks.len() == 2).then_some(()));
        let (talk, _) = over(&mut room, &id);
        assert_eq!((talk.checks.len(), count(&corrects)), (2, 2), "{preset}");
        assert_eq!(logged(&room, &id), (all, sum), "{preset}: the run is over");
    }
}

/// Nothing is left to look with: that is said under the answer, and nobody is asked.
#[test]
fn an_answer_nobody_can_pay_to_look_at_says_so() {
    let (mut room, asked) = room();
    // A model that the price list does not have: a budget in dollars cannot be read, and is spent.
    let profile =
        RunProfile { budget: RunBudget::of_dollars(1.0), ..run_profile::preset(LOOK_ONLY, "ask", None, None) };
    let id = begins(&mut room, profile);
    let (talk, _) = over(&mut room, &id);
    assert!(!asked.lock().expect("held").iter().any(|body| checks(body) || corrects(body)));
    let [check] = &talk.checks[..] else { panic!("{:?}", talk.checks) };
    assert_eq!(check.claims[0].claim, "The check could not be made");
    assert_eq!(check.claims[0].source, "the swarm's budget is spent");
    assert_eq!(logged(&room, &id).0, asked.lock().expect("held").len());
}
