//! The panel's conversation and the app's tools over a model of the test's own on this machine: what the person allowed by
//! tier and by connection, asking first by their own press, several tools in a round, a stop in the middle of each, and what
//! a message and a summary carry of what is open.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use neue_core::ai::asked::Said;
use neue_core::ai::chat::{AiSession, MODE_DUEL, MODE_MATCH, MODE_PRINCIPLES, Part, Role, ToolResult, ToolUse};
use neue_core::ai::compaction::SUMMARY_ASK;
use neue_core::ai::tool_tiers::{ALLOW, ASK, DENIED, OFF};
use neue_core::json;
use neue_core::kotlinx;
use neue_core::stored::generated::{AiConnection, TierCeiling, TierPrefs};
use neue_pages::ai::{AiState, hands};
use neue_pages::desk::{Button, Input};
use neue_pages::tools::{Caller, Host as Tools, read_by};
use neue_pages::webs::Webs;
use neue_pages::world::Worlds;

use crate::crews::tests::{Room, Says};

const NOTE: Says = Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#);
const PAGE: Says = Says::Calls("web_fetch", r#"{"url":"https://lanterns.example.com/three"}"#);

/// How many tools the conversation in `body` has heard from.
pub fn heard(body: &str) -> usize {
    body.matches("\"role\":\"tool\"").count()
}

/// A model that calls once, and then answers.
fn once(call: impl Fn() -> Says + Send + Sync + 'static) -> impl Fn(&str) -> Says + Send + Sync + 'static {
    move |body| if heard(body) == 0 { call() } else { Says::Words("So.") }
}

/// What the tools of `talk` said, in order.
pub fn results(talk: &AiSession) -> Vec<ToolResult> {
    let parts = talk.turns.iter().flat_map(|turn| &turn.parts);
    parts.filter_map(|part| if let Part::ToolResult(said) = part { Some(said.clone()) } else { None }).collect()
}

fn tiers(room: &mut Room, write: &str, outward: &str, destructive: &str) {
    room.host.app.update_settings(|s| {
        s.ai.tiers = TierPrefs { write: write.into(), outward: outward.into(), destructive: destructive.into() };
        // Deleting is asked about unless the person said never to ask.
        s.ai.always_allow = destructive == ALLOW;
    });
}

/// The tools' web: every page asked for, and one page for all of them.
fn web(room: &mut Room) -> Arc<Mutex<Vec<String>>> {
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let heard = asked.clone();
    let page = move |url: &str| {
        heard.lock().expect("held").push(url.to_string());
        Ok("<title>Lanterns</title><p>Three to a string.</p>".to_string())
    };
    read_by(&mut room.host.app, Arc::new(page));
    asked
}

/// What waits under the conversation, and whether it is the tools' own.
pub fn waits(room: &mut Room) -> Option<u64> {
    room.host.app.with(|tools: &mut Tools, _| tools.asking().map(|(id, _)| id))
}

/// The person's own press on `name`, where the window drew it.
pub fn press(room: &mut Room, name: &str) {
    let at = room.until(name, |room| {
        let at = room.host.lay_out()?.placed.press_at(name)?;
        Some((f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3])))
    });
    room.host.dispatch(Input::Moved(at.0, at.1));
    room.host.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    room.host.dispatch(Input::Released(at.0, at.1, Button::Primary));
}

fn at_work(room: &Room) -> bool {
    room.host.app.held::<Tools>().is_some_and(|tools| tools.talk.working.is_some() || tools.talk.tool.is_some())
}

fn notes(room: &Room) -> String {
    room.root.read("ai/MEMORY.md").map(|kept| String::from_utf8_lossy(&kept).into_owned()).unwrap_or_default()
}

fn webs(room: &mut Room) -> Vec<String> {
    room.host.app.with(|webs: &mut Webs, _| webs.library().webs.iter().map(|web| web.id.clone()).collect())
}

/// Each tier, each way the person may have set it: what is allowed is done, what is asked about waits for their press and does
/// what it says, and what is off is neither offered nor done when it is called all the same.
#[test]
fn each_tier_is_the_persons_to_set() {
    // What is chosen, what the person presses, and whether it is done.
    let ways = [(ALLOW, None, true), (ASK, Some("ai:yes"), true), (ASK, Some("ai:no"), false), (OFF, None, false)];
    for (way, pressed, done) in ways {
        for tier in ["write", "outward", "destructive"] {
            let named: Arc<Mutex<&'static str>> = Arc::default();
            let its_call = named.clone();
            let (mut room, asked) = Room::new(once(move || match tier {
                "write" => NOTE,
                "outward" => PAGE,
                _ => Says::Calls("delete_web", *its_call.lock().expect("held")),
            }));
            let of = |own: &str| if own == tier { way } else { ALLOW };
            tiers(&mut room, of("write"), of("outward"), of("destructive"));
            let pages = web(&mut room);
            let made = room.host.app.with(|webs: &mut Webs, app| webs.create(app, "Paper Regional"));
            *named.lock().expect("held") = Box::leak(format!(r#"{{"web_id":"{made}"}}"#).into_boxed_str());
            let did = |room: &mut Room| match tier {
                "write" => notes(room).contains("Lanterns hang in threes."),
                "outward" => !pages.lock().expect("held").is_empty(),
                _ => !webs(room).contains(&made),
            };
            room.says("Go on");
            if let Some(press_on) = pressed {
                room.until("a card", waits);
                assert!(!did(&mut room), "{tier}: it waits for the person");
                press(&mut room, press_on);
            }
            let talk = room.answered();
            let at = format!("{tier}, {way}, {pressed:?}");
            assert_eq!(did(&mut room), done, "{at}: {:?}", results(&talk));
            let [said] = &results(&talk)[..] else { panic!("{at}: one answer") };
            assert_eq!(said.is_error, !done, "{at}: {}", said.content);
            if pressed == Some("ai:no") {
                assert_eq!(said.content, DENIED, "{at}");
            }
            assert!(!at_work(&room) && waits(&mut room).is_none(), "{at}");
            let name = ["memory", "web_fetch", "delete_web"]
                [["write", "outward", "destructive"].iter().position(|own| *own == tier).expect("one")];
            let offered = asked.lock().expect("held")[0].contains(&format!("\"name\":\"{name}\""));
            assert_eq!(offered, way != OFF, "{at}: offered");
        }
    }
}

/// A connection's own limit lowers what the person allows, and one that they lower while a call waits holds from then.
#[test]
fn a_connections_limit_holds_whatever_the_tiers_say() {
    let limit = |write: &str| TierCeiling { write: write.into(), ..kotlinx::constant("{}") };
    let set = |room: &mut Room, write: &str| {
        room.host.app.update_settings(|s| s.ai.connections[0].ceiling = limit(write));
    };
    let (mut room, asked) = Room::new(once(|| NOTE));
    set(&mut room, OFF);
    room.says("Go on");
    let talk = room.answered();
    assert!(results(&talk)[0].is_error && notes(&room).is_empty(), "{:?}", results(&talk));
    assert!(!asked.lock().expect("held")[0].contains("\"name\":\"memory\""), "and it was not offered");

    let (mut room, _) = Room::new(once(|| NOTE));
    set(&mut room, ASK);
    room.says("Go on");
    room.until("a card", waits);
    set(&mut room, OFF);
    press(&mut room, "ai:yes");
    let talk = room.answered();
    assert!(results(&talk)[0].is_error && notes(&room).is_empty(), "a yes to what is off by now: {:?}", results(&talk));
}

/// Another connection taken up while Ai works gives the run under way nothing more than its own had.
#[test]
fn a_run_is_judged_on_the_connection_it_began_on() {
    let (go, held) = channel::<()>();
    let held = Mutex::new(held);
    let (mut room, _) = Room::new(once(move || {
        let _ = held.lock().expect("held").recv_timeout(Duration::from_secs(20));
        NOTE
    }));
    room.host.app.update_settings(|s| {
        let free = s.ai.connections[0].clone();
        s.ai.connections[0].ceiling = TierCeiling { write: OFF.into(), ..kotlinx::constant("{}") };
        s.ai.connections.push(AiConnection { id: "free".into(), ..free });
    });
    room.says("Go on");
    room.host.app.update_settings(|s| s.ai.active = Some("free".into()));
    go.send(()).expect("told");
    let talk = room.answered();
    assert!(results(&talk)[0].is_error && notes(&room).is_empty(), "{:?}", results(&talk));
}

/// What a mode closes is not offered in it, and is refused when it is called all the same; and a match of two of them is
/// never carried on in the panel.
#[test]
fn a_modes_closed_tools_are_refused_whatever_is_called() {
    for (mode, call, name) in [(MODE_PRINCIPLES, PAGE, "web_fetch"), (MODE_DUEL, NOTE, "memory")] {
        let call = Mutex::new(Some(call));
        let (mut room, asked) = Room::new(once(move || call.lock().expect("held").take().expect("once")));
        let pages = web(&mut room);
        let mut begun = AiSession::new("begun");
        begun.connection = Some("c".into());
        begun.mode = mode.into();
        room.host.app.with(|ai: &mut AiState, _| ai.show(Some(begun)));
        room.says("Go on");
        let talk = room.answered();
        assert_eq!((talk.id.as_str(), talk.mode.as_str()), ("begun", mode));
        assert!(results(&talk)[0].is_error, "{mode}: {:?}", results(&talk));
        assert!(pages.lock().expect("held").is_empty() && notes(&room).is_empty(), "{mode}");
        assert!(!asked.lock().expect("held")[0].contains(&format!("\"name\":\"{name}\"")), "{mode}");
    }
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    let mut read = AiSession::new("match");
    read.connection = Some("c".into());
    read.mode = MODE_MATCH.into();
    room.host.app.with(|ai: &mut AiState, _| ai.show(Some(read)));
    room.says("Go on");
    assert_ne!(room.answered().id, "match");
}

/// Two tools in one round are done in the order they were called, and each has its own answer.
#[test]
fn two_tools_in_a_round_are_done_in_turn() {
    let (mut room, asked) = Room::new(|body| match heard(body) {
        0 => Says::Both([
            ("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
            ("memory_read", r#"{"scope":"agent"}"#),
        ]),
        _ => Says::Words("So."),
    });
    room.says("Go on");
    let talk = room.answered();
    let said = results(&talk);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.iter().all(|one| !one.is_error) && said[0].id != said[1].id, "{said:?}");
    assert!(said[1].content.contains("Lanterns hang in threes."), "the second reads what the first wrote: {said:?}");
    let asked = asked.lock().expect("held").clone();
    assert_eq!((asked.len(), heard(&asked[1])), (2, 2), "one round, told of both");

    // The first is refused by the person, and the second is asked about by itself.
    let (mut room, _) = Room::new(|body| match heard(body) {
        0 => Says::Both([
            ("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
            ("memory", r#"{"action":"add","scope":"agent","text":"Paper burns."}"#),
        ]),
        _ => Says::Words("So."),
    });
    tiers(&mut room, ASK, ALLOW, ALLOW);
    room.says("Go on");
    let first = room.until("a card", waits);
    press(&mut room, "ai:no");
    room.until("the second's card", |room| waits(room).filter(|id| *id != first));
    press(&mut room, "ai:yes");
    let said = results(&room.answered());
    assert_eq!(said.iter().map(|one| one.is_error).collect::<Vec<_>>(), [true, false], "{said:?}");
    assert!(notes(&room).contains("Paper burns.") && !notes(&room).contains("Lanterns"), "{}", notes(&room));
}

/// A question is answered in the person's own words, by their press; what they typed for it is not lost to a stop.
#[test]
fn a_question_waits_for_the_persons_answer() {
    let (mut room, _) = Room::new(once(|| {
        Says::Calls("ask_user", r#"{"question":"Which lantern?","options":["The red one","The paper one"]}"#)
    }));
    room.says("Go on");
    room.until("a question", waits);
    assert!(room.talk().is_some_and(|talk| results(&talk).is_empty()), "nothing answers it but the person");
    press(&mut room, "ai:option:1");
    let said = results(&room.answered());
    assert!(!said[0].is_error && said[0].content.contains("The paper one"), "{said:?}");
}

/// A web that keeps whoever reads it waiting until it is let go.
fn slow_web(room: &mut Room) -> (Arc<AtomicBool>, Sender<()>) {
    let (go, held): (Sender<()>, Receiver<()>) = channel();
    let (reads, held) = (Arc::new(AtomicBool::new(false)), Mutex::new(held));
    let begun = reads.clone();
    let page = move |_: &str| {
        begun.store(true, Ordering::Release);
        let _ = held.lock().expect("held").recv_timeout(Duration::from_secs(20));
        Ok("<p>Three to a string.</p>".to_string())
    };
    read_by(&mut room.host.app, Arc::new(page));
    (reads, go)
}

fn call(id: &str, name: &str, input: &str) -> ToolUse {
    let input = json::parse(input).expect("json").as_object().expect("an object").clone();
    ToolUse { id: id.into(), name: name.into(), input, extra: None, extra_from: String::new() }
}

/// The moment after the press of Stop and before the run's own thread has heard of it, held open: a "yes" then is nobody's, a
/// call sent then is not begun, and another run's calls are answered as ever.
#[test]
fn from_the_press_of_stop_none_of_a_runs_calls_go_on() {
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    tiers(&mut room, ASK, ALLOW, ALLOW);
    let all = room.host.app.with(|tools: &mut Tools, _| tools.calls());
    let (stopped, other) = (all.of_a_run(), all.of_a_run());
    let note = |id: &str| call(id, "memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#);
    // Neither is let go of by whoever asked: only the press has been.
    let _asks = stopped.ask(note("first"), Caller::default);
    let id = room.until("the question", waits);
    stopped.ends();
    let _late = stopped.ask(note("second"), Caller::default);
    room.host.app.with(|tools: &mut Tools, app| tools.say(app, id, Said::Confirmed(true)));
    for _ in 0..5 {
        room.host.dispatch(Input::Tick);
    }
    assert!(waits(&mut room).is_none() && notes(&room).is_empty(), "{}", notes(&room));
    let _goes = other.ask(note("third"), Caller::default);
    let id = room.until("the other's question", waits);
    room.host.app.with(|tools: &mut Tools, app| tools.say(app, id, Said::Confirmed(true)));
    room.until("its note", |room| (!notes(room).is_empty()).then_some(()));
}

/// A call that runs for no answer on screen, let go of while it runs, is no longer said to be at work.
#[test]
fn a_call_nobody_waits_for_is_not_said_to_be_at_work() {
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    tiers(&mut room, ALLOW, ALLOW, ALLOW);
    let (reads, go) = slow_web(&mut room);
    let run = room.host.app.with(|tools: &mut Tools, _| tools.calls()).of_a_run();
    let _asked = run.ask(call("one", "web_fetch", r#"{"url":"https://lanterns.example.com/three"}"#), Caller::default);
    room.until("the page asked for", |_| reads.load(Ordering::Acquire).then_some(()));
    assert!(at_work(&room));
    run.ends();
    room.host.dispatch(Input::Tick);
    assert!(!at_work(&room), "nobody waits for it, though the page has not come");
    let _ = go.send(());
}

/// Two that wait on the person at once are asked one after the other: the next is there as the first is answered.
#[test]
fn the_next_question_is_there_as_the_first_is_answered() {
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    room.says("Go on");
    room.answered();
    let all = room.host.app.with(|tools: &mut Tools, _| tools.calls());
    let ask = |words: &str| call(words, "ask_user", &format!(r#"{{"question":"{words}","options":["Red"]}}"#));
    let _first = all.of_a_run().ask(ask("Which lantern?"), Caller::default);
    let first = room.until("the first", waits);
    let _second = all.of_a_run().ask(ask("Which paper?"), Caller::default);
    for _ in 0..5 {
        room.host.dispatch(Input::Tick);
    }
    assert_eq!(waits(&mut room), Some(first), "one at a time");
    press(&mut room, "ai:option:0");
    assert_ne!(waits(&mut room), Some(first));
    let laid = room.host.lay_out().expect("the window");
    assert!(laid.placed.press_at("ai:option:0").is_some(), "with no tick between");
}

/// Stopped while a tool runs, while the person is asked whether to, while they are asked something, and before the second of
/// two: nothing is said to be at work, nothing waits, nothing is done after, and the next message is answered.
#[test]
fn a_stop_in_the_middle_of_a_tool_leaves_nothing_at_work() {
    for case in ["running", "asked", "question", "second"] {
        let (mut room, _) = Room::new(move |body| {
            if body.contains("And then?") {
                return Says::Words("Then this.");
            }
            if heard(body) > 0 {
                return Says::Words("So.");
            }
            match case {
                "running" => PAGE,
                "asked" => NOTE,
                "question" => Says::Calls("ask_user", r#"{"question":"Which lantern?","options":["Red"]}"#),
                _ => Says::Both([
                    ("web_fetch", r#"{"url":"https://lanterns.example.com/three"}"#),
                    ("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
                ]),
            }
        });
        tiers(&mut room, if case == "asked" { ASK } else { ALLOW }, ALLOW, ALLOW);
        let (reads, go) = slow_web(&mut room);
        room.says("Go on");
        let waiting = room.until("a tool at work", |room| match case {
            "running" | "second" => reads.load(Ordering::Acquire).then_some(None),
            _ => waits(room).map(Some),
        });
        hands::stops(&mut room.host.app);
        // An answer that was on its way as it stopped comes too late, and changes nothing.
        if let Some(id) = waiting {
            room.host.app.with(|tools: &mut Tools, app| tools.say(app, id, Said::Confirmed(true)));
        }
        let _ = go.send(());
        for _ in 0..20 {
            room.host.dispatch(Input::Tick);
            thread::sleep(Duration::from_millis(3));
        }
        assert!(!at_work(&room), "{case}: still said to be at work");
        assert!(waits(&mut room).is_none(), "{case}: still asked");
        assert!(notes(&room).is_empty(), "{case}: done after the stop: {}", notes(&room));
        let left = room.talk().expect("the conversation");
        let calls = left.turns.iter().flat_map(|t| &t.parts).filter(|p| matches!(p, Part::ToolUse(_))).count();
        assert_eq!(results(&left).len(), calls, "{case}: every call has an answer, or the next request is refused");
        room.says("And then?");
        assert_eq!(room.answered().turns.last().expect("a turn").text(), "Then this.", "{case}");
    }
}

/// When the answer is over nobody works in Ai World: the editor is the person's no more than before, and Ai is not there.
#[test]
fn ai_world_is_left_when_the_answer_ends() {
    let (mut room, _) = Room::new(once(|| Says::Calls("world_new", r#"{"title":"Lantern counts"}"#)));
    room.host.app.with(|worlds: &mut Worlds, _| worlds.taken_over = true);
    room.says("Go on");
    let talk = room.answered();
    assert!(!results(&talk)[0].is_error, "{:?}", results(&talk));
    room.host.dispatch(Input::Tick);
    let worlds = room.host.app.held::<Worlds>().expect("the worlds");
    assert!(worlds.open.is_some() && !worlds.taken_over);
}

/// The words in front of the message `body` ends with.
pub fn told(body: &str) -> &str {
    let at = body.rfind("<app_context>").expect("a context");
    let to = body[at..].find("</app_context>").expect("its end");
    &body[at..at + to]
}

/// A message is told what is open, and the deck's guide once: with the first, not again, and again when another deck is open.
#[test]
fn a_message_is_told_what_is_open_and_the_guide_once() {
    let (mut room, asked) = Room::new(|_| Says::Words("So."));
    room.root.create_dir("ai/guides").expect("a folder");
    for (deck, line) in [("lamps", "Hang three before anything."), ("kites", "Fly low in wind.")] {
        room.root.write(&format!("ai/guides/{deck}.md"), format!("# Guide\n\n- {line}\n").as_bytes()).expect("kept");
    }
    let open = |room: &mut Room, id: &str, name: &str| {
        room.host.app.builder.deck_id = Some(id.into());
        room.host.app.builder.name = name.into();
    };
    open(&mut room, "lamps", "Paper Lamps");
    room.says("One");
    room.answered();
    room.says("Two");
    room.until("the second", |room| {
        (asked.lock().expect("held").len() == 2 && room.answered().turns.len() == 4).then_some(())
    });
    open(&mut room, "kites", "Paper Kites");
    room.says("Three");
    room.until("the third", |room| {
        (asked.lock().expect("held").len() == 3 && room.answered().turns.len() == 6).then_some(())
    });
    let bodies = asked.lock().expect("held").clone();
    let each: Vec<&str> = bodies.iter().map(|body| told(body)).collect();
    assert!(
        each[0].contains("Date: ") && each[0].contains("Paper Lamps") && each[0].contains("Hang three"),
        "{}",
        each[0]
    );
    assert!(each[1].contains("Paper Lamps") && !each[1].contains("Hang three"), "{}", each[1]);
    assert!(each[2].contains("Paper Kites") && each[2].contains("Fly low in wind."), "{}", each[2]);
    let last = room.talk().expect("the conversation");
    let said: Vec<String> = last
        .turns
        .iter()
        .filter(|t| t.role == Role::User)
        .flat_map(neue_core::ai::chat::ChatTurn::person_words)
        .collect();
    assert_eq!(said, ["One", "Two", "Three"], "none of it is the person's word");
}

/// A summary stands for the turns that held the guide, so the guide stands beside it, read afresh.
#[test]
fn a_summary_keeps_the_guide_beside_it() {
    let (mut room, asked) = Room::new(|body| {
        if body.contains(&neue_core::ai::compaction::SUMMARY_ASK[..24]) {
            Says::Words("They spoke of lamps.")
        } else {
            Says::Words("So.")
        }
    });
    room.root.create_dir("ai/guides").expect("a folder");
    let guide = |room: &Room, line: &str| {
        room.root.write("ai/guides/lamps.md", format!("# Guide\n\n- {line}\n").as_bytes()).expect("kept");
    };
    guide(&room, "Hang three before anything.");
    room.host.app.builder.deck_id = Some("lamps".into());
    room.host.app.builder.name = "Paper Lamps".into();
    for (at, words) in ["One", "Two", "Three", "Four", "Five", "Six"].into_iter().enumerate() {
        room.says(words);
        room.until("an answer", |room| (room.answered().turns.len() == 2 * at + 2).then_some(()));
    }
    guide(&room, "Hang four before anything.");
    press(&mut room, "ai:context");
    press(&mut room, "ai:context:whole");
    press(&mut room, "ai:context:compact");
    let talk = room.until("a summary", |room| {
        room.host.app.held::<AiState>().filter(|ai| !ai.running())?;
        room.talk().filter(|talk| !talk.summary.is_empty())
    });
    assert!(talk.summary.starts_with("They spoke of lamps."), "{}", talk.summary);
    assert!(talk.summary.contains("(Still in force after the summary.)"), "{}", talk.summary);
    assert!(talk.summary.contains("Hang four before anything."), "as it is now: {}", talk.summary);
    room.says("Seven");
    room.until("the seventh", |room| (room.answered().turns.len() == 14).then_some(()));
    let last = asked.lock().expect("held").last().cloned().expect("asked");
    assert!(last.contains("They spoke of lamps.") && last.contains("Hang four before anything."), "{last}");
}

/// A summary Ai asked for is made once its answer is done, and in no other conversation; an answer that was stopped, or failed, takes it along
/// (B1533).
#[test]
fn a_summary_ai_asked_for_goes_with_the_answer_it_was_asked_in() {
    for case in ["done", "stopped", "stopped, and the same", "failed", "failed, and the same", "off"] {
        let (same, stopped) = (case == "done" || case.ends_with("same"), case.starts_with("stopped") || case == "off");
        let (mut room, asked) = Room::new(move |body| {
            if body.contains(&SUMMARY_ASK[..24]) {
                return Says::Words("A summary.");
            }
            if !body.contains("Go on") || body.contains("Seven") {
                return Says::Words("So.");
            }
            match heard(body) {
                0 => Says::Calls("compact", r#"{"focus":"lamps"}"#),
                _ if stopped => PAGE,
                _ if case.starts_with("failed") => Says::Refused,
                _ => Says::Words("Done."),
            }
        });
        tiers(&mut room, ALLOW, ALLOW, ALLOW);
        for (at, words) in ["One", "Two", "Three", "Four", "Five", "Six"].into_iter().enumerate() {
            room.says(words);
            room.until("an answer", |room| (room.answered().turns.len() == 2 * at + 2).then_some(()));
        }
        let first = room.talk();
        let (reads, go) = slow_web(&mut room);
        if !same {
            room.host.app.with(|ai: &mut AiState, _| ai.show(None));
        }
        room.says("Go on");
        if stopped {
            room.until("a tool at work", |_| reads.load(Ordering::Acquire).then_some(()));
            if case == "off" {
                room.host.app.update_settings(|s| s.ai.enabled = false);
                room.host.dispatch(Input::Tick);
                room.host.app.update_settings(|s| s.ai.enabled = true);
            } else {
                hands::stops(&mut room.host.app);
            }
            let _ = go.send(());
        }
        let quiet = |room: &mut Room| {
            for _ in 0..60 {
                room.host.dispatch(Input::Tick);
                thread::sleep(Duration::from_millis(3));
            }
            room.until("it is over", |room| (!room.host.app.held::<AiState>()?.running()).then_some(()));
        };
        quiet(&mut room);
        if !same {
            room.host.app.with(|ai: &mut AiState, _| ai.show(first));
        }
        if case != "done" {
            room.says("Seven");
            quiet(&mut room);
            assert_eq!(room.talk().and_then(|talk| Some(talk.turns.last()?.text())).as_deref(), Some("So."), "{case}");
        }
        let sums = asked.lock().expect("held").iter().filter(|body| body.contains(&SUMMARY_ASK[..24])).count();
        let summed = room.talk().expect("it").summarized;
        assert_eq!((sums, summed > 0), if case == "done" { (1, true) } else { (0, false) }, "{case}");
    }
}
