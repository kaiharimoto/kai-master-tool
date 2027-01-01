//! What a paired phone asks of the crews at work on this desk, done by the desk's own means.

use std::sync::{Arc, Mutex, OnceLock};

use crew_room::{Room, answered, answers, call, held, plain, round, until, used};
use neue_ai::crews::reviews::Follows;
use neue_ai::remote::on_desk::{Begins, OnDesk};
use neue_ai::remote::standing::Runs;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::remote::remote_feed::Ask;
use neue_core::ai::remote::remote_messages::Decide;
use neue_core::ai::tool_tiers;
use neue_core::stored::generated::TierPrefs;

mod crew_room;

/// The window: what it was told to stop, and how many agents were at work as it was told.
#[derive(Default)]
struct Window {
    crews: OnceLock<neue_ai::crews::running::Crews>,
    stopped: Mutex<Vec<(String, bool)>>,
}

impl Follows for Window {
    fn playbook(&self, _: &Playbook) -> Result<(), String> {
        Ok(())
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }

    fn undone(&self, _: &CrewWrite) {}
}

impl Begins for Window {
    fn begin(&self, _: &str, _: &RunProfile) -> Result<(), String> {
        Ok(())
    }

    fn stops(&self, conversation: &str) {
        let working = self.crews.get().is_some_and(|crews| crews.working(conversation));
        held(&self.stopped).push((conversation.to_string(), working));
    }

    fn asks(&self) -> Vec<Ask> {
        Vec::new()
    }

    fn decide(&self, _: &Decide, _: &str) -> Result<String, String> {
        Err("none".to_string())
    }
}

fn desk_of(room: &Room) -> (OnDesk, Arc<Window>) {
    let window = Arc::new(Window::default());
    let _ = window.crews.set((*room.crews).clone());
    (OnDesk::new((*room.crews).clone(), Arc::default(), window.clone()), window)
}

/// An agent of `conversation` that asks the person for what reaches outside.
fn asks_first(room: &Room, conversation: &str) {
    held(&room.desk.prefs).tiers = TierPrefs { outward: tool_tiers::ASK.into(), ..plain("{}") };
    room.mind(|_, request, _| {
        vec![if answered(request).is_empty() {
            round(vec![call("w1", "web_search", &[("query", "made up")])], used(10, 5, None))
        } else {
            answers("Report")
        }]
    });
    let profile = RunProfile {
        budget: RunBudget::of_minutes(30),
        asks: run_profile::WAIT.into(),
        ..run_profile::preset(run_profile::FREE_HAND, tool_tiers::ASK, None, None)
    };
    room.crews.begin(conversation, &profile).expect("begun");
    assert!(!room.tool(conversation, "agent_spawn", r#"{"role":"scout","brief":"tops"}"#).is_error);
}

/// The phone's yes or no is the question's own answer, as the desk's would be.
#[test]
fn a_phones_answer_reaches_the_question_it_was_shown() {
    for yes in [true, false] {
        let room = Room::new();
        let (desk, _) = desk_of(&room);
        asks_first(&room, "s-asks");
        until("a question", || !desk.waiting().is_empty());
        let asked = desk.waiting().remove(0);
        assert_eq!((asked.conversation.as_str(), asked.who.as_str()), ("s-asks", "t1, a scout"));
        desk.reply("no such question", yes);
        assert_eq!(desk.waiting().len(), 1, "it is to that one alone");
        desk.reply(&asked.id, yes);
        assert!(!room.tool("s-asks", "agent_wait", r#"{"seconds":60}"#).is_error);
        assert!(desk.waiting().is_empty());
        let said: Vec<_> = room.crews.of("s-asks").entries();
        let said: Vec<_> = said.iter().filter(|e| e.kind == crew_log::ANSWERED).map(|e| e.text.as_str()).collect();
        assert_eq!(said, [if yes { "yes" } else { "no" }]);
        let kept = room.read("s-asks/t1/session.json").expect("kept");
        assert_eq!(kept.contains(tool_tiers::DENIED), !yes, "{kept}");
    }
}

/// The phone's Stop ends the crew at once, and its orchestrator before it: that one would go on and start others (B1399).
#[test]
fn a_phones_stop_ends_the_orchestrator_and_then_its_crew() {
    let room = Room::new();
    let (desk, window) = desk_of(&room);
    asks_first(&room, "s-stop");
    until("a question", || !desk.waiting().is_empty());
    assert!(room.crews.working("s-stop"));
    desk.stop("s-stop");
    assert_eq!(*held(&window.stopped), [("s-stop".to_string(), true)], "the window first");
    until("nobody at work", || !room.crews.working("s-stop"));
    assert!(desk.waiting().is_empty(), "nor is anything asked any more");
}
