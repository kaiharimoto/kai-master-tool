//! A swarm's orchestrator beside the panel (`neue_pages::ai::apart`): it goes on when the person opens another conversation, is there
//! again when they come back to it, is taken up after a restart whichever conversation is open, and ends by everything that ends it in
//! the panel. The model is the test's own.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::asked::Said;
use neue_core::ai::chat::{AiSession, ChatTurn};
use neue_core::ai::compaction::SUMMARY_ASK;
use neue_core::ai::crew::assumptions;
use neue_core::ai::crew::crew_carry_on;
use neue_core::ai::crew::run_profile::{self, OVERNIGHT, RunProfile};
use neue_core::ai::operator_words;
use neue_pages::ai::{AiState, apart, hands};
use neue_pages::tools::Host;

use crate::crews::tests::{Room, Says};

/// A gate the model waits at until the test opens it.
#[derive(Clone, Default)]
struct Gate(Arc<AtomicBool>);

impl Gate {
    fn open(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    fn waits(&self) {
        let until = Instant::now() + Duration::from_mins(2);
        while !self.0.load(Ordering::SeqCst) && Instant::now() < until {
            thread::sleep(Duration::from_millis(3));
        }
    }
}

/// What the model is sent last.
fn last_of(body: &str) -> &str {
    &body[body.rfind("\"role\":\"user\"").unwrap_or(0)..]
}

/// A night on the lanterns, and a model that thinks over what the night is asked with `night`, by all of it and by what came last; it
/// answers the person's own chat at once.
fn night(night: impl Fn(&str, &str) -> Says + Send + Sync + 'static) -> Room {
    let mut room = Room::new(move |body| {
        if body.contains("Learn the lanterns") {
            night(body, last_of(body))
        } else if body.contains("\"role\":\"tool\"") {
            Says::Words("Three more.")
        } else if body.contains("Plan my own") {
            Says::Calls("todo_write", r#"{"items":["[ ] My own"]}"#)
        } else {
            Says::Words("Good evening.")
        }
    })
    .0;
    // Read whole: a small window has the beginning summed up, and this model goes by that.
    room.host.app.update_settings(|s| s.ai.connections[0].window = Some(200_000));
    room
}

fn profile(preset: &str) -> RunProfile {
    RunProfile { parts: vec!["Lanterns".into()], ..run_profile::preset(preset, "ask", None, None) }
}

/// The night begun, and at work: its conversation.
fn begins(room: &mut Room, preset: &str) -> String {
    begins_as(room, profile(preset))
}

fn begins_as(room: &mut Room, profile: RunProfile) -> String {
    let runs = room.runs.clone();
    let start = thread::spawn(move || runs.starts("Learn the lanterns", &profile, operator_words::BY));
    room.until("it is begun", |_| start.is_finished().then_some(()));
    let id = start.join().expect("ended").expect("begun");
    room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    id
}

fn kept(room: &Room, id: &str) -> AiSession {
    room.runs.window().talks.stored(id).expect("it")
}

fn says(talk: &AiSession, words: &str) -> bool {
    talk.turns.iter().any(|t| t.text() == words)
}

fn on(room: &Room) -> Option<String> {
    room.talk().map(|s| s.id)
}

fn is_over(room: &Room, id: &str) -> bool {
    room.runs.crews().budgeted(id).is_none()
}

fn plan(room: &Room) -> Vec<String> {
    room.host.app.held::<AiState>().map(|ai| ai.plan().to_vec()).unwrap_or_default()
}

/// Marks its part once it is cued, and holds its first answer at the gate.
fn holds_then_does(gate: &Gate) -> impl Fn(&str, &str) -> Says + Send + Sync + 'static {
    let open = Gate::default();
    open.open();
    holds_twice(gate, &open)
}

/// The same, what it does once it is cued held at a gate of its own.
fn holds_twice(gate: &Gate, cued: &Gate) -> impl Fn(&str, &str) -> Says + Send + Sync + use<> {
    let (gate, cued) = (gate.clone(), cued.clone());
    move |_, last| match (last.contains("\"role\":\"tool\""), last.contains("Not done yet")) {
        (true, _) => Says::Words("The lanterns are learned."),
        (_, true) => {
            cued.waits();
            Says::Both([
                ("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
                ("todo_write", r#"{"items":["[x] Lanterns"]}"#),
            ])
        }
        _ => {
            gate.waits();
            Says::Words("I looked at them.")
        }
    }
}

#[test]
fn a_new_chat_does_not_end_the_night_and_neither_is_told_of_the_other() {
    let gate = Gate::default();
    let mut room = night(holds_then_does(&gate));
    let id = begins(&mut room, OVERNIGHT);
    hands::new_chat(&mut room.host.app);
    assert!(room.talk().is_none() && apart::is(&room.host.app, &id) && apart::answers(&room.host.app));
    assert!(plan(&room).is_empty(), "the plan is the night's");
    // The person's own conversation is answered while the night works, and its plan is its own.
    room.says("Plan my own");
    let own = room.answered();
    assert!(own.id != id && says(&own, "Three more."), "{:?}", own.turns);
    assert_eq!(plan(&room), ["[ ] My own"]);
    assert!(!is_over(&room, &id) && apart::answers(&room.host.app), "it works on");
    gate.open();
    room.until("the night is done", |room| is_over(room, &id).then_some(()));
    let night = kept(&room, &id);
    assert!(says(&night, "The lanterns are learned."), "{:?}", night.turns);
    assert_eq!(night.turns.iter().filter(|t| t.by == crew_carry_on::BY).count(), 1, "cued on where it was");
    assert!(night.turns.iter().all(|t| !t.text().contains("Plan my own")));
    assert_eq!((on(&room).as_ref(), plan(&room)), (Some(&own.id), vec!["[ ] My own".to_string()]));
    // It is let go of, and the person hears that it is over.
    room.until("it is let go of", |room| (!apart::is(&room.host.app, &id)).then_some(()));
}

#[test]
fn it_is_there_again_when_the_person_comes_back_to_it() {
    let gate = Gate::default();
    let mut room = night(holds_then_does(&gate));
    let id = begins(&mut room, OVERNIGHT);
    for _ in 0..2 {
        hands::new_chat(&mut room.host.app);
        room.says("Good evening");
        room.answered();
        hands::open_kept(&mut room.host.app, &id);
        assert_eq!(on(&room).as_ref(), Some(&id));
        let ai = room.host.app.held::<AiState>().expect("the panel");
        assert!(ai.running() && !apart::is(&room.host.app, &id), "in the panel, at work, and nowhere else");
        assert_eq!(plan(&room), ["[ ] Lanterns"]);
        for _ in 0..30 {
            room.host.dispatch(neue_pages::desk::Input::Tick);
        }
        assert!(!is_over(&room, &id), "coming back ends nothing");
    }
    // What the person writes there now is read by it.
    room.says("How are they?");
    gate.open();
    room.until("the night is done", |room| is_over(room, &id).then_some(()));
    let night = kept(&room, &id);
    assert!(says(&night, "The lanterns are learned.") && says(&night, "How are they?"), "{:?}", night.turns);
}

/// What it asked to have summed up is made in its own conversation, whether the person left it meanwhile or came back, and never in theirs
/// (B1533).
#[test]
fn what_it_asks_to_have_summed_up_is_its_own_conversation() {
    for comes_back in [false, true] {
        let (gate, asks) = (Gate::default(), Gate::default());
        let (waits, asked) = (gate.clone(), asks.clone());
        let mut room = night(move |body, last| {
            if last.contains(&SUMMARY_ASK[..24]) {
                return Says::Words("The lanterns hang.");
            }
            match (body.matches("Not done yet").count(), last.contains("\"role\":\"tool\"")) {
                (2, false) => Says::Calls("compact", "{}"),
                (2, true) => {
                    asked.open();
                    waits.waits();
                    Says::Words("I asked for it.")
                }
                _ => Says::Words("I looked at them."),
            }
        });
        let id = begins(&mut room, OVERNIGHT);
        room.until("it asked", |_| asks.0.load(Ordering::SeqCst).then_some(()));
        hands::new_chat(&mut room.host.app);
        for (n, words) in ["One", "Two", "Three", "Four"].into_iter().enumerate() {
            room.says(words);
            room.until("an answer", |room| (room.answered().turns.len() == 2 * n + 2).then_some(()));
        }
        let own = on(&room).expect("the person's own");
        if comes_back {
            hands::open_kept(&mut room.host.app, &id);
        }
        gate.open();
        room.until("it is summed up", |room| (kept(room, &id).summarized > 0).then_some(()));
        assert!(kept(&room, &id).summary.contains("The lanterns hang."));
        assert_eq!(kept(&room, &own).summarized, 0, "the person's own is as it was");
    }
}

/// It may read and write by its profile, and the screen is the person's.
#[test]
fn beside_the_panel_it_does_not_move_the_screen() {
    let gate = Gate::default();
    let waits = gate.clone();
    let mut room = night(move |body, _| match body.matches("\"role\":\"tool\"").count() {
        0 => {
            waits.waits();
            Says::Calls("navigate", r#"{"page":"PREP"}"#)
        }
        _ => Says::Words("I could not."),
    });
    let id = begins(&mut room, OVERNIGHT);
    let page = room.host.app.page();
    hands::new_chat(&mut room.host.app);
    gate.open();
    let refused = |t: &ChatTurn| t.tool_results().iter().any(|r| r.is_error && r.content.contains("moves the screen"));
    room.until("it is refused", |room| kept(room, &id).turns.iter().any(refused).then_some(()));
    assert_eq!(room.host.app.page(), page);
}

/// What it asks stands in its own conversation: nothing comes before the person where they are, they are told where it asks, and answer
/// it there. Unanswered it is gone on without, as in the panel.
#[test]
fn what_it_asks_beside_the_panel_waits_in_its_own_conversation() {
    for answers in [true, false] {
        let gate = Gate::default();
        let waits = gate.clone();
        let mut room = night(move |body, _| match body.matches("\"role\":\"tool\"").count() {
            0 => {
                waits.waits();
                Says::Calls("ask_user", r#"{"question":"Left or right?","options":["Left","Right"]}"#)
            }
            _ => Says::Words("Then so."),
        });
        if !answers {
            room.runs.crews().stands_for(Duration::from_millis(60));
        }
        let id = begins(&mut room, OVERNIGHT);
        hands::new_chat(&mut room.host.app);
        room.says("Good evening");
        let own = room.answered();
        gate.open();
        let told = room.until("the person is told", |room| room.host.app.notes.said().map(|n| n.words().to_string()));
        assert!(told.contains("asks you something: open that conversation to answer."), "{told}");
        assert_eq!((room.host.app.held::<AiState>().expect("it").asked(), on(&room)), (None, Some(own.id)));
        if answers {
            hands::open_kept(&mut room.host.app, &id);
            let asked = room.until("its question", |room| {
                room.host.app.held::<Host>().and_then(|host| host.asking().map(|(id, _)| id))
            });
            room.host.app.with(|host: &mut Host, app| host.say(app, asked, Said::Words("Left".into())));
        }
        let result = room.until("it is answered", |room| {
            let results =
                kept(room, &id).turns.iter().flat_map(|t| t.tool_results().into_iter().cloned()).collect::<Vec<_>>();
            results.first().map(|r| r.content.clone())
        });
        assert_eq!(result.contains("Left"), answers, "{result}");
        assert_eq!(result == assumptions::UNANSWERED, !answers, "{result}");
    }
}

/// What ends one: how it is called, and the doing of it.
type Ends = (&'static str, fn(&mut Room, &str));

/// Everything that ends an orchestrator in the panel ends it beside it. Nothing is asked of a model after that. (Its conversation
/// deleted: `evening_tests`.)
#[test]
fn it_ends_by_all_that_ends_it_in_the_panel() {
    let ends: [Ends; 5] = [
        ("Stop", |room, id| hands::stops_on(&mut room.host.app, id)),
        ("Ai turned off", |room, _| hands::enable(&mut room.host.app, false)),
        // By another way than its switch in Settings (a sync, a backup): the window sees it at its next tick (B1335).
        ("Ai turned off elsewhere", |room, _| {
            room.host.app.update_settings(|s| s.ai.enabled = false);
            room.host.dispatch(neue_pages::desk::Input::Tick);
        }),
        ("its connection gone", |room, _| hands::forget(&mut room.host.app, "c")),
        ("the app closed", |room, _| hands::shut(&mut room.host.app)),
    ];
    for (how, end) in ends {
        let gate = Gate::default();
        let mut room = night(holds_then_does(&gate));
        let id = begins(&mut room, OVERNIGHT);
        hands::new_chat(&mut room.host.app);
        assert!(apart::answers(&room.host.app), "{how}");
        end(&mut room, &id);
        assert!(!apart::answers(&room.host.app), "{how}");
        gate.open();
        let turns = kept(&room, &id).turns.len();
        let until = Instant::now() + Duration::from_millis(2_500);
        while Instant::now() < until {
            room.host.dispatch(neue_pages::desk::Input::Tick);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!apart::answers(&room.host.app), "{how}: it is not cued again");
        assert_eq!(kept(&room, &id).turns.len(), turns, "{how}");
        // A Stop is over for good; an app that closes leaves it to be taken up.
        assert_eq!(is_over(&room, &id), how != "the app closed", "{how}");
    }
}

/// What is no swarm with a budget of its own stops when it is left, as it always has.
#[test]
fn a_chat_of_the_persons_stops_when_it_is_left() {
    let gate = Gate::default();
    let waits = gate.clone();
    let mut room = Room::new(move |_| {
        waits.waits();
        Says::Words("Good evening.")
    })
    .0;
    room.says("Hello");
    room.until("it answers", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    let id = on(&room).expect("it");
    hands::new_chat(&mut room.host.app);
    assert!(!apart::is(&room.host.app, &id) && !apart::answers(&room.host.app));
    gate.open();
}

/// The app is closed by force under a night whose agents were all done, or that had none: it goes on from where it was, whatever the
/// panel shows when it opens, and says so.
#[test]
fn after_a_restart_the_night_goes_on_whichever_conversation_is_open() {
    // While it answers, and in the moment between an answer and the cue that follows it.
    for between in [false, true] {
        // Neither goes on while its files are copied: the night would be over in some of them and not in others.
        let (gate, cued) = (Gate::default(), Gate::default());
        if between {
            gate.open();
        }
        let mut room = night(holds_twice(&gate, &cued));
        let id = begins(&mut room, OVERNIGHT);
        if between {
            room.until("its first answer", |room| says(&kept(room, &id), "I looked at them.").then_some(()));
        }
        room.runs.crews().settle();
        room.runs.window().talks.settle();
        let mut again = room.cut();
        gate.open();
        cued.open();
        drop(room);
        again.says("Good evening");
        let own = again.answered();
        assert_ne!(own.id, id);
        // A note is there for so long, and the night may take longer.
        let mut told = false;
        again.until("the night is done, and that said", |room| {
            let said = room.host.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
            told |= said.contains("goes on: the app closed while it worked.") || said.contains("has ended");
            let over = is_over(room, &id) && room.runs.crews().shown(&id).is_some_and(|crew| crew.over);
            (over && told).then_some(())
        });
        let night = kept(&again, &id);
        assert!(says(&night, "The lanterns are learned."), "between: {between}: {:?}", night.turns);
        assert_eq!(on(&again).as_ref(), Some(&own.id), "the person's own stays in the panel");
    }
}

/// Another swarm than a night's waits for the person after a restart, as it did.
#[test]
fn another_swarm_waits_for_its_conversation_after_a_restart() {
    let gate = Gate::default();
    let mut room = night(holds_then_does(&gate));
    let id = begins(&mut room, run_profile::FREE_HAND);
    room.runs.crews().settle();
    room.runs.window().talks.settle();
    let mut again = room.cut();
    gate.open();
    drop(room);
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        again.host.dispatch(neue_pages::desk::Input::Tick);
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!apart::is(&again.host.app, &id) && !says(&kept(&again, &id), "The lanterns are learned."));
}

/// Closed in the moment between an answer and the cue that follows it (LATER 55), no other swarm than a night's ends there either with a part of
/// it open: opened again it goes on, by itself where it is to go on after a restart, and else at the person's word, under its budget.
#[test]
fn a_swarm_closed_before_its_cue_is_not_over() {
    for by_itself in [true, false] {
        let (gate, cued) = (Gate::default(), Gate::default());
        gate.open();
        let mut room = night(holds_twice(&gate, &cued));
        let id = begins_as(&mut room, RunProfile { resume: by_itself, ..profile(run_profile::FREE_HAND) });
        room.until("its first answer", |room| says(&kept(room, &id), "I looked at them.").then_some(()));
        room.runs.crews().settle();
        room.runs.window().talks.settle();
        let mut again = room.cut();
        cued.open();
        drop(room);
        let stored = kept(&again, &id);
        again.host.app.with(|ai: &mut AiState, _| ai.show(Some(stored)));
        if !by_itself {
            let until = Instant::now() + Duration::from_millis(2_500);
            while Instant::now() < until {
                again.host.dispatch(neue_pages::desk::Input::Tick);
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(kept(&again, &id).turns.len(), 2, "nobody goes on for the person");
            assert!(!is_over(&again, &id), "its budget still holds it");
            again.says("Go on");
        }
        again.until("it is done", |room| {
            (says(&kept(room, &id), "The lanterns are learned.") && is_over(room, &id)).then_some(())
        });
    }
}

/// While the app was closed the conversation's file became another device's, on another of the person's connections: the night is not carried on there by
/// itself, and nobody is asked.
#[test]
fn a_night_whose_file_names_another_connection_is_not_carried_on() {
    let gate = Gate::default();
    let mut room = night(holds_then_does(&gate));
    let mut other = room.host.app.settings().ai.connections[0].clone();
    other.id = "other".into();
    room.host.app.update_settings(|s| s.ai.connections.push(other));
    let id = begins(&mut room, OVERNIGHT);
    room.runs.crews().settle();
    room.runs.window().talks.settle();
    let came = AiSession { connection: Some("other".into()), ..kept(&room, &id) };
    let text = neue_core::kotlinx::encode(&came, &neue_core::ai::chat::SESSION_JSON).expect("written");
    room.root.write(&format!("ai/sessions/{id}.json"), text.as_bytes()).expect("kept");
    let mut again = room.cut();
    gate.open();
    drop(room);
    again.until("its run is over", |room| room.runs.crews().shown(&id).is_some_and(|crew| crew.over).then_some(()));
    let night = kept(&again, &id);
    assert!(!says(&night, "The lanterns are learned."), "{:?}", night.turns);
    assert_eq!(night.turns.len(), came.turns.len(), "nothing was said in it");
}

/// What another device made of a night's conversation waits until the night is over, in the moment between two answers too: it goes on from what was said here.
#[test]
fn what_comes_from_another_device_waits_until_the_night_is_over() {
    let (gate, cued) = (Gate::default(), Gate::default());
    gate.open();
    let mut room = night(holds_twice(&gate, &cued));
    let id = begins(&mut room, OVERNIGHT);
    hands::new_chat(&mut room.host.app);
    room.until("its first answer is kept", |room| {
        (says(&kept(room, &id), "I looked at them.") && !apart::answers(&room.host.app)).then_some(())
    });
    room.runs.window().talks.settle();
    let came = AiSession { connection: Some("other".into()), ..kept(&room, &id) };
    let text = neue_core::kotlinx::encode(&came, &neue_core::ai::chat::SESSION_JSON).expect("written");
    let takes = |room: &mut Room| apart::came_elsewhere(&mut room.host.app, &id, &text);
    assert!(apart::is(&room.host.app, &id) && !apart::answers(&room.host.app), "it is at rest beside the panel");
    assert!(!takes(&mut room));
    cued.open();
    room.until("the night is over", |room| (is_over(room, &id) && !apart::is(&room.host.app, &id)).then_some(()));
    room.runs.window().talks.settle();
    assert!(says(&kept(&room, &id), "The lanterns are learned.") && takes(&mut room));
}
