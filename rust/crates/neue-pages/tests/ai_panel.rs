//! What the hands do to Ai's panel, over a made-up run: what is sent, queued, stopped and asked (`AiQueueTest.kt`'s cases by
//! their names), what is behind More, and how the conversation keeps its place.

use neue_pages_common as common;

use common::ai::{
    DESK, Made, ai, called, connected, connection, draft, found, kept, long, open, put_on, queued, results, send, show,
    tell, window,
};
use common::window::Window;
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::CardId;
use neue_core::stored::generated::AiConnection;
use neue_kit::layout::Placed;
use neue_pages::ai::run::{Answer, Asked, Problem, Told, Work};
use neue_pages::ai::{AiState, Standing, hands};
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel};
use neue_pages::shell::PageId;

/// The conversation as it was last begun, with `turns` after it.
fn grown(made: &Made, turns: Vec<ChatTurn>) -> AiSession {
    let mut session = made.0.borrow().begun.last().expect("begun").session.clone();
    session.turns.extend(turns);
    session
}

fn session(of: AiSession) -> Told {
    Told::Session(Box::new(of))
}

const OVER: Told = Told::Over { problem: None, out_of_steps: false };

/// B1097: the note is all that anybody sees of it, and it comes whether or not an answer is on its way.
#[test]
fn a_conversation_that_could_not_be_saved_is_said_by_its_name() {
    let (mut w, made) = open(DESK);
    for (title, which) in [("Lamps", "The conversation \u{201c}Lamps\u{201d}"), (" ", "A conversation")] {
        made.0.borrow_mut().unkept = Some((title.into(), "the disk is full".into()));
        w.settled();
        assert!(w.says(&format!("{which} could not be saved: the disk is full")), "{:?}", w.said());
        assert!(!ai(&w).running());
    }
}

#[test]
fn a_message_sent_while_it_works_is_queued_and_read_with_the_next_results() {
    let (mut w, made) = open(DESK);
    send(&mut w, "What is one and one?");
    assert!(ai(&w).running());
    send(&mut w, "Also, keep it short");
    assert_eq!(queued(&w), ["Also, keep it short"]);
    assert_eq!(draft(&w), "", "the box is free again");
    assert!(ai(&w).running(), "the run goes on");
    assert!(w.says("Queued \u{b7} Ai reads it at its next step"));
    // The run reads it from its own thread, at its next step.
    let inbox = made.0.borrow().begun[0].inbox.clone();
    let read = std::thread::spawn(move || inbox.take()).join().expect("read");
    assert_eq!(read.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["Also, keep it short"]);
    let read = grown(&made, vec![results(&["Also, keep it short"])]);
    tell(&mut w, &made, [Told::Event(AgentEvent::Appended(results(&[]))), session(read)]);
    assert!(queued(&w).is_empty());
    assert!(w.says("You \u{b7} read while it worked") && w.says("Also, keep it short"));
    let round = AgentEvent::Round { usage: Usage::default(), measured: true, served: "paper-lamp-9".into() };
    let ended = grown(&made, vec![results(&["Also, keep it short"]), ChatTurn::assistant("Two, and noted.", 0)]);
    tell(&mut w, &made, [Told::Event(round), session(ended), OVER]);
    assert!(!ai(&w).running() && w.says("Two, and noted."));
    assert_eq!(made.0.borrow().begun.len(), 1, "nothing left to send after");
    assert!(w.said().iter().any(|words| words.contains("paper-lamp-2 \u{2192} paper-lamp-9")), "{:?}", w.said());
}

#[test]
fn a_message_queued_during_the_last_round_is_the_next_message() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Build the Main Deck");
    send(&mut w, "And the Extra Deck?");
    send(&mut w, "And the Side Deck?");
    w.click("ai:box");
    w.typed("typing");
    let ended = grown(&made, vec![ChatTurn::assistant("The Main Deck is done.", 0)]);
    tell(&mut w, &made, [session(ended), OVER]);
    assert_eq!(made.0.borrow().begun.len(), 2);
    let next = made.0.borrow().begun[1].session.turns.last().expect("a turn").clone();
    assert_eq!((next.role, next.text().as_str()), (Role::User, "And the Extra Deck?\n\nAnd the Side Deck?"));
    assert!(queued(&w).is_empty() && ai(&w).running());
    assert_eq!(draft(&w), "typing", "what is being typed stays");
}

#[test]
fn stop_gives_the_queue_back_to_the_box() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Study the whole format");
    send(&mut w, "first thought");
    send(&mut w, "second thought");
    // One of them has been read and not shown.
    let first = made.0.borrow().begun[0].inbox.take();
    assert_eq!(first.len(), 2);
    send(&mut w, "third thought");
    w.click("ai:box");
    w.typed("typing");
    made.0.borrow_mut().left = Some(grown(&made, vec![ChatTurn::assistant("So far \u{2026}", 0)]));
    w.click("ai:stop");
    assert!(!ai(&w).running() && queued(&w).is_empty(), "nothing left queued");
    assert_eq!(draft(&w), "typing\n\nfirst thought\n\nsecond thought\n\nthird thought", "in order, never lost");
    assert!(w.says("So far \u{2026}"), "what was written is kept");
    // Nothing is told of it after, nor read by it.
    assert!(made.0.borrow().begun[0].inbox.take().is_empty());
    tell(&mut w, &made, [OVER]);
    assert_eq!(made.0.borrow().begun.len(), 1, "nothing was sent after the Stop");
}

/// `stopDuringASummaryGivesTheQueueBackAndStartsNothing`: what the run itself does is held in `neue-ai`.
#[test]
fn stop_during_a_summary_gives_the_queue_back_and_starts_nothing() {
    let (mut w, made) = open(DESK);
    show(&mut w, long(6));
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    w.click("ai:context:compact");
    assert_eq!(made.0.borrow().begun.last().map(|b| b.work.clone()), Some(Work::Summary(None)));
    assert!(ai(&w).running(), "summarising");
    send(&mut w, "Now the plan for going second");
    assert_eq!(queued(&w), ["Now the plan for going second"]);
    w.click("ai:stop");
    assert!(!ai(&w).running() && queued(&w).is_empty());
    assert_eq!(draft(&w), "Now the plan for going second", "back in the box at once");
    tell(&mut w, &made, [OVER]);
    assert_eq!(made.0.borrow().begun.len(), 1, "nothing started after the Stop");
    made.0.borrow_mut().tells.clear();
    // The next answer is not taken for a stopped one.
    w.click("ai:box");
    w.key("enter");
    assert!(ai(&w).running() && draft(&w).is_empty());
    let ended = grown(&made, vec![ChatTurn::assistant("Going second, then.", 0)]);
    tell(&mut w, &made, [session(ended), OVER]);
    assert!(!ai(&w).running() && w.says("Going second, then."), "{:?}", w.said());
}

#[test]
fn escape_in_the_box_stops_it_and_shift_enter_breaks_the_line() {
    let (mut w, made) = open(DESK);
    w.click("ai:box");
    w.typed("one");
    w.hands.dispatch(Input::Key("enter", false, true, false));
    w.typed("two");
    assert_eq!(draft(&w), "one\ntwo");
    w.key("enter");
    assert_eq!(made.0.borrow().begun[0].session.turns[0].text(), "one\ntwo");
    w.key("escape");
    assert_eq!((ai(&w).running(), made.0.borrow().stops), (false, 1));
    assert!(hands::open(&w.hands.app), "the panel stays");
    w.key("escape");
    assert_eq!(made.0.borrow().stops, 1, "at rest it lets go of the box");
    assert_eq!(hands::field(&w.hands.app), None);
}

#[test]
fn a_run_that_fails_says_why_and_loses_nothing() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Hello");
    send(&mut w, "And this");
    let problem = Problem { message: "The key was refused.".into(), auth: true };
    tell(&mut w, &made, [Told::Over { problem: Some(problem), out_of_steps: false }]);
    assert!(w.says("The key was refused.") && w.has("ai:fix") && !ai(&w).running());
    assert_eq!(draft(&w), "And this");
    // One that never begins: the message is in the conversation, and why is under it.
    made.0.borrow_mut().refuses = Some("No such program.".into());
    w.key("enter");
    assert!(w.says("No such program.") && !w.says("The key was refused.") && w.says("And this"));
}

#[test]
fn a_connection_that_reads_the_queue_late_says_so_and_a_message_waiting_is_changed_or_taken_off() {
    let (mut w, made) = open(DESK);
    made.0.borrow_mut().reads_late = true;
    send(&mut w, "Go");
    send(&mut w, "one");
    send(&mut w, "two");
    assert!(w.says("Queued \u{b7} sent when it finishes"));
    w.click("ai:remove:1");
    assert_eq!(queued(&w), ["two"]);
    // Nor is it given back once the app was ended at this moment; the one that waits is.
    let kept = |w: &Window| {
        let read = w.hands.app.folder.as_ref().expect("a folder").read("ai/run/unsent.json");
        read.map(|bytes| String::from_utf8(bytes).expect("words")).unwrap_or_default()
    };
    assert!(kept(&w).contains("\"two\"") && !kept(&w).contains("\"one\""), "{}", kept(&w));
    w.click("ai:box");
    w.typed("and");
    w.click("ai:edit:2");
    assert_eq!((queued(&w).len(), draft(&w).as_str()), (0, "and\ntwo"));
    assert!(kept(&w).contains("and\\ntwo") && !kept(&w).contains("\"two\""), "{}", kept(&w));
}

fn asks(what: Asked) -> Told {
    Told::Asks { id: 7, what }
}

fn question(multiple: bool) -> Asked {
    Asked::Question {
        question: "Which?".into(),
        options: vec!["Lantern".into(), "Heron".into()],
        multiple,
        cards: vec![CardId(900_000_001)],
        heard: vec!["You want short answers.".into()],
    }
}

#[test]
fn asking_first_is_answered_by_its_own_presses_alone() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Clear out the old decks");
    let confirm = Asked::Confirm {
        title: "Delete 3 decks?".into(),
        detail: "Gone.".into(),
        action: "Delete".into(),
        whole: String::new(),
    };
    tell(&mut w, &made, [asks(confirm.clone())]);
    assert!(w.says("Delete 3 decks?"));
    // Enter in the box, a press on the page and the panel put away and back are no answer.
    w.key("enter");
    w.click("ai:chat");
    hands::toggle(&mut w.hands.app);
    w.settled();
    hands::toggle(&mut w.hands.app);
    w.settled();
    assert!(made.0.borrow().answers.is_empty() && w.has("ai:yes"));
    w.click("ai:no");
    assert_eq!(made.0.borrow().answers, [(7, Answer::Confirmed(false))]);
    assert!(!w.has("ai:yes") && !w.has("ai:no"));
    tell(&mut w, &made, [asks(confirm)]);
    w.click("ai:yes");
    assert_eq!(made.0.borrow().answers[1], (7, Answer::Confirmed(true)));
}

/// A model nothing is heard of for a minute is said, with Stop there, and no more once it says something; a tool at work is no silence
/// (LATER 41).
#[test]
fn a_model_that_says_nothing_is_said_after_a_minute() {
    const NOTHING: &str = "nothing heard from the model for";
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    w.hands.wait(58_000);
    assert!(!w.mentions(NOTHING));
    w.hands.wait(3_000);
    assert!(w.mentions(&format!("{NOTHING} 1 minute")) && w.has("ai:stop"), "{:?}", w.said());
    w.hands.wait(60_000);
    assert!(w.mentions(&format!("{NOTHING} 2 minutes")));
    tell(&mut w, &made, [Told::Event(AgentEvent::Reasoning("Lanterns".into()))]);
    assert!(!w.mentions(NOTHING));
    let call = r#"{"id":"c1","name":"hand_odds","input":{}}"#;
    let call = AgentEvent::ToolRunning(neue_core::kotlinx::constant::<ToolUse>(call));
    tell(&mut w, &made, [Told::Event(call)]);
    w.hands.wait(600_000);
    assert!(!w.mentions(NOTHING), "a tool is at work");
    tell(&mut w, &made, [Told::Event(AgentEvent::ToolDone(ToolResult::new("c1", "hand_odds", "2")))]);
    w.hands.wait(61_000);
    assert!(w.mentions(NOTHING));
}

#[test]
fn a_question_is_answered_by_a_choice_several_or_in_words() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    tell(&mut w, &made, [asks(question(false))]);
    assert!(w.says("What I heard") && w.says("You want short answers."));
    w.click("ai:option:1");
    tell(&mut w, &made, [asks(question(true))]);
    assert_eq!(w.why_not("ai:answer").as_deref(), Some("Choose or type an answer"));
    w.click("ai:option:1");
    w.click("ai:option:0");
    w.click("ai:option:1");
    w.click("ai:own");
    w.typed("or neither");
    w.key("enter");
    tell(&mut w, &made, [asks(question(false))]);
    w.click("ai:own");
    w.typed("Kettle");
    w.click("ai:answer");
    let said = |words: &str| (7, Answer::Said(words.into()));
    assert_eq!(made.0.borrow().answers, [said("Heron"), said("Lantern; or neither"), said("Kettle")]);
}

#[test]
fn what_was_typed_to_a_question_that_is_gone_is_in_the_box() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    tell(&mut w, &made, [asks(question(false))]);
    w.click("ai:own");
    w.typed("half an answer");
    tell(&mut w, &made, [OVER]);
    assert!(!w.has("ai:own"));
    assert_eq!(draft(&w), "half an answer");
    assert!(made.0.borrow().answers.is_empty());
}

#[test]
fn words_arrive_as_they_are_written_and_go_when_the_turn_is_kept() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    let text = |words: &str| Told::Event(AgentEvent::Text(words.into()));
    let thinks = Told::Event(AgentEvent::Reasoning("Two copies.".into()));
    tell(&mut w, &made, [thinks, text("Bring in [[Made-up"), text(" Lantern]] and **tw")]);
    assert!(w.says("Thinking") && w.says("Two copies."));
    assert!(w.mentions("Bring in Made-up Lantern and"), "{:?}", w.said());
    assert!(w.has("ai:card:900000001") && !w.said().iter().any(|words| words.contains("**")));
    let turn = ChatTurn::assistant("Bring in two.", 0);
    tell(&mut w, &made, [Told::Event(AgentEvent::Appended(turn.clone())), session(grown(&made, vec![turn])), OVER]);
    assert!(w.says("Bring in two.") && !w.says("Thinking"));
    let done =
        AgentEvent::Done { stop: StopReason::End, usage: Usage::default(), out_of_steps: false, served: String::new() };
    tell(&mut w, &made, [Told::Event(done)]);
    assert!(!ai(&w).running(), "nothing is heard of a run that is over");
}

#[test]
fn the_plan_and_what_it_does_are_said_as_it_works() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    let happens = Told::Event;
    let call = |name: &str, input: &str| {
        let text = format!(r#"{{"id":"c1","name":"{name}","input":{input}}}"#);
        AgentEvent::ToolRunning(neue_core::kotlinx::constant::<ToolUse>(&text))
    };
    tell(&mut w, &made, [happens(AgentEvent::Status("Asking once more".into()))]);
    assert!(w.mentions("asking once more"), "{:?}", w.said());
    tell(&mut w, &made, [happens(AgentEvent::Status(String::new()))]);
    assert!(w.mentions("thinking") && !w.mentions("asking once more"), "that is over: {:?}", w.said());
    tell(&mut w, &made, [happens(call("hand_odds", "{}"))]);
    assert!(w.mentions("hand odds") && !w.mentions("asking once more"), "{:?}", w.said());
    let steps = r#"{"items":["[x] Read the deck","[>] Work out the odds","[ ] Suggest cuts"]}"#;
    let seen = AgentEvent::ToolSeen { name: "field".into(), summary: "Read 12 lists".into() };
    let done = AgentEvent::ToolDone(ToolResult::new("c1", "hand_odds", "2"));
    tell(&mut w, &made, [happens(done), happens(call("mcp__neue__todo_write", steps)), happens(seen)]);
    assert!(w.says("Plan \u{b7} 1 of 3 done") && w.says("Work out the odds") && w.says("Read 12 lists"));
    let served =
        |served: &str| happens(AgentEvent::Round { usage: Usage::default(), measured: true, served: served.into() });
    tell(&mut w, &made, [served("")]);
    assert_eq!(ai(&w).answered_by(), None, "a round that does not say leaves it unsaid");
    tell(&mut w, &made, [served("paper-lamp-2-mini")]);
    assert_eq!(ai(&w).answered_by(), Some("paper-lamp-2-mini"));
    // The results land and the turn's own line says what was done; the plan stays once it is over.
    let turn = results(&[]);
    tell(&mut w, &made, [happens(AgentEvent::Appended(turn.clone())), session(grown(&made, vec![turn])), OVER]);
    assert!(!w.says("Read 12 lists") && w.says("Worked it out") && w.says("Plan \u{b7} 1 of 3 done"));
    w.hands.app.with(|ai: &mut AiState, _| ai.show(None));
    hands::new_chat(&mut w.hands.app);
    w.settled();
    send(&mut w, "Again");
    assert!(!w.mentions("Plan \u{b7}"), "a fresh conversation has no plan");
}

fn wheel(w: &mut Window, notches: f32) {
    let r = w.hands.page.targets("scroll:ai").first().expect("the conversation").1;
    w.point((f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
    w.hands.dispatch(Input::Wheel(Wheel {
        notches,
        shift: false,
        system: neue_pages::desk::WheelSystem::Linux,
        lines: 3.0,
    }));
    w.hands.lay_out();
}

/// The questions in sight, by their number.
fn questions(page: &Placed) -> Vec<usize> {
    let shown = page.readings().into_iter().filter(|r| r.exact[1] < r.exact[3]);
    shown.filter_map(|r| r.value.strip_prefix("Question ")?.parse().ok()).collect()
}

#[test]
fn a_long_conversation_lays_out_only_what_is_on_show_and_stands_where_it_is_left() {
    let (mut w, made) = open(DESK);
    show(&mut w, long(500));
    let words = |w: &Window| w.hands.page.readings().iter().filter(|r| r.value.starts_with("Question ")).count();
    assert!(words(&w) < 12, "{} laid out", words(&w));
    assert_eq!(questions(&w.hands.page)[0], 0, "come back to at its beginning");
    for _ in 0..30 {
        wheel(&mut w, 1.0);
    }
    let on = questions(&w.hands.page);
    assert!(on[0] > 3 && words(&w) < 12, "{on:?}");
    wheel(&mut w, -1.0);
    wheel(&mut w, 1.0);
    assert_eq!(questions(&w.hands.page), on, "there and back");
    // Something said while it is read elsewhere moves nothing.
    let mut more = long(500);
    more.turns.push(ChatTurn::assistant("The last.", 0));
    show(&mut w, more.clone());
    assert_eq!(questions(&w.hands.page), on);
    // Sent from there, it goes to its end, and stays at it.
    send(&mut w, "And now?");
    assert!(w.says("And now?"));
    made.0.borrow_mut().tells.push_back(Told::Event(AgentEvent::Text("Words\n\n".repeat(80))));
    w.settled();
    assert!(!w.says("And now?"), "the end is followed");
    for _ in 0..3 {
        wheel(&mut w, -3.0);
    }
    let on = w.said();
    tell(&mut w, &made, [Told::Event(AgentEvent::Text("More\n\n".repeat(20)))]);
    assert_eq!(w.said(), on, "what is being read stands still");
    for _ in 0..60 {
        wheel(&mut w, 3.0);
    }
    tell(&mut w, &made, [Told::Event(AgentEvent::Text("The very last".into()))]);
    assert!(w.says("The very last"), "let go at the end, it is followed on");
}

#[test]
fn a_thought_a_check_and_a_summary_open_and_stay_so() {
    let (mut w, _) = open(DESK);
    put_on(&mut w, "steps");
    let name = called(&w, "ai:thought:")[0].clone();
    // Folded, its first two lines, cut where they run out of room.
    let tall = |w: &Window| {
        let read = w.hands.page.readings().into_iter().find(|r| r.value.starts_with("The deck has nine"));
        read.map(|r| r.exact[3] - r.exact[1]).expect("the thought")
    };
    assert!(w.says("+") && tall(&w) < 41.0);
    w.click(&name);
    assert!(w.says("\u{2212}") && tall(&w) > 59.0);
    w.click(&name);
    assert!(w.says("+") && tall(&w) < 41.0);
    w.hands.app.update_settings(|s| s.ai.show_reasoning = "hidden".into());
    w.settled();
    assert!(!w.says("How it thought"));
    put_on(&mut w, "checked");
    let line = "1 of 3 claims was wrong \u{2014} corrected below";
    assert!(w.says(&format!("{line}\u{2026}")), "{:?}", w.said());
    let name = called(&w, "ai:opens:")[0].clone();
    w.click(&name);
    assert!(w.says(line) && w.says("In fact: only while you control no cards"));
    assert!(w.says("Right") && w.says("Wrong") && w.says("Could not be confirmed"));
}

#[test]
fn effects_offered_are_written_by_the_person_s_own_press_or_not_now() {
    let (mut w, _) = open(DESK);
    put_on(&mut w, "offered");
    assert!(w.says("The starters of this deck") && w.says("Write these 4"), "{:?}", w.said());
    assert!(w.says("1 Normal Monster has no effect to write."));
    let (write, not_now) = (called(&w, "ai:write:")[0].clone(), called(&w, "ai:notnow:")[0].clone());
    // Written, it is `effects_asks.rs`'s.
    w.click(&not_now);
    assert!(w.says("Not now: nothing was asked.") && !w.has(&write) && !w.has(&not_now));
    // Put off, it stays so when the conversation is come back to.
    let was = ai(&w).session().cloned().expect("on screen");
    show(&mut w, long(1));
    show(&mut w, was);
    assert!(w.says("Not now: nothing was asked."));
}

#[test]
fn an_offer_and_a_proposal_wait_while_it_answers() {
    for (name, lead) in [("offered", "ai:write:"), ("proposed", "ai:apply:")] {
        let (mut w, _) = open(DESK);
        put_on(&mut w, name);
        let goes = called(&w, lead)[0].clone();
        assert_eq!(w.why_not(&goes), None, "{name}");
        send(&mut w, "And another thing");
        assert_eq!(w.why_not(&goes).as_deref(), Some("Ai is still answering: Stop it first, or wait"), "{name}");
    }
    let (mut w, _) = open(DESK);
    put_on(&mut w, "proposed");
    let not_now = called(&w, "ai:decline:")[0].clone();
    w.click(&not_now);
    assert!(w.says("Not now: the deck was left as it was.") && called(&w, "ai:apply:").is_empty());
}

#[test]
fn effects_asked_for_already_say_how_far_they_are() {
    let mut w = Window::bare(DESK.0, DESK.1, DESK.2);
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir("effects").expect("a folder");
    let asked = r#"{"asks":[{"card":900000001,"state":"written","tokens":21000},{"card":900000002,"tokens":3000}],
        "requests":[{"id":"made-up-offer","cards":[900000001,900000002,900000003,900000004]}]}"#;
    root.write("effects/asked.json", asked.as_bytes()).expect("kept");
    put_on(&mut w, "offered");
    let line = "Asked \u{b7} 1 of 4 written \u{b7} 24,000 tokens so far";
    assert!(w.says(line) && called(&w, "ai:write:").is_empty(), "{:?}", w.said());
}

#[test]
fn a_card_named_opens_large_on_whatever_page_is_on_show() {
    for page in [PageId::Builder, PageId::Decks] {
        let (mut w, _) = open(DESK);
        w.go(page);
        show(&mut w, long(1));
        w.click("ai:card:900000002");
        assert_eq!(w.hands.app.desk.viewing, Some(CardId(900_000_002)), "{page:?}");
        assert!(w.has("viewer:close"), "{page:?}");
        w.key("escape");
        assert_eq!(w.hands.app.desk.viewing, None);
        assert!(hands::open(&w.hands.app));
        w.click("ai:chip:900000002");
        w.click("viewer:close");
        assert_eq!(w.hands.app.desk.viewing, None, "{page:?}");
    }
}

#[test]
fn off_nothing_of_it_is_left_anywhere() {
    let (mut w, _) = open(DESK);
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.settled();
    let trace = |w: &Window| w.hands.page.presses().iter().any(|(press, _)| press.name.starts_with("ai:"));
    for page in PageId::ALL {
        w.hands.app.go(page, None);
        w.settled();
        assert!(!trace(&w), "{page:?}");
    }
    w.go(PageId::Builder);
    w.hands.dispatch(Input::Key("i", true, false, false));
    assert!(!trace(&w) && !hands::open(&w.hands.app));
    w.hands.app.run(DeskAction::Palette);
    w.settled();
    w.typed("Ai:");
    assert!(!w.said().iter().any(|words| words.starts_with("Ai: ")), "{:?}", w.said());
}

#[test]
fn ctrl_i_opens_it_and_puts_it_away_and_with_no_connection_it_is_set_up() {
    let (mut w, _) = window(DESK);
    let ctrl_i = |w: &mut Window| w.hands.dispatch(Input::Key("i", true, false, false));
    ctrl_i(&mut w);
    assert!(hands::open(&w.hands.app) && w.has("ai:box"));
    assert_eq!(hands::field(&w.hands.app), Some(""), "ready to be written in");
    w.hands.clock += 1_000;
    ctrl_i(&mut w);
    assert!(!hands::open(&w.hands.app) && !w.has("ai:box") && w.has("ai:badge"));
    w.click("ai:badge");
    assert!(w.has("ai:box"));
    w.click("ai:badge");
    w.hands.app.update_settings(|s| s.ai.connections = Vec::new());
    w.click("ai:badge");
    assert!(!hands::open(&w.hands.app));
    assert!(hands::setting_up(&w.hands.app) && w.says("Meet Ai."), "{:?}", w.said());
}

#[test]
fn it_stands_beside_every_page_and_its_edge_is_dragged_for_its_width() {
    let (mut w, _) = open(DESK);
    w.go(PageId::Settings);
    let left = |w: &Window| w.hands.page.press_at("ai:edge").expect("the edge")[0];
    assert!((left(&w) - 1_520.0).abs() < 1.0);
    let at = w.at("ai:edge");
    w.hands.dispatch(Input::Pressed(at.0, at.1, neue_pages::desk::Button::Primary, false));
    w.hands.dispatch(Input::Moved(at.0 - 40.0, at.1 + 9.0));
    w.hands.dispatch(Input::Moved(at.0 - 60.0, at.1));
    w.hands.dispatch(Input::Released(at.0 - 60.0, at.1, neue_pages::desk::Button::Primary));
    w.hands.dispatch(Input::Moved(at.0 - 300.0, at.1));
    assert!((left(&w) - 1_460.0).abs() < 1.0, "let go, it is held no more");
    assert!((w.hands.app.settings().ai.panel_width - 460.0).abs() < 0.5);
    assert!(w.hands.app.unsaved(), "and it is kept");
    w.go(PageId::Builder);
    assert!(!w.has("ai:edge"), "on the builder its width is the column's");
}

#[test]
fn its_name_is_changed_where_it_stands() {
    let (mut w, _) = open(DESK);
    w.click("ai:name");
    w.typed(" Lamp");
    w.key("escape");
    assert_eq!(w.hands.app.settings().ai.name, "Ai");
    w.click("ai:name");
    w.typed(" Lamp");
    w.key("enter");
    assert_eq!(w.hands.app.settings().ai.name, "Ai Lamp");
    w.click("ai:name");
    w.typed("s");
    w.click("ai:chat");
    assert_eq!(w.hands.app.settings().ai.name, "Ai Lamps", "a press elsewhere keeps it");
}

#[test]
fn a_name_given_in_the_middle_of_a_conversation_is_said_with_the_next_message_once() {
    let (mut w, made) = open(DESK);
    let told = |made: &Made| {
        let made = made.0.borrow();
        let turn = made.begun.last().expect("begun").session.turns.last().expect("a message").clone();
        let said = turn.parts.iter().filter_map(|part| match part {
            Part::Context(context) => Some(context.text.clone()),
            _ => None,
        });
        said.flat_map(|text| text.lines().map(String::from).collect::<Vec<_>>())
            .filter(|line| line.contains("renamed you"))
            .collect::<Vec<_>>()
    };
    // Before anything is said there is nothing it was called by.
    hands::rename(&mut w.hands.app, "Lamp");
    show(&mut w, long(1));
    send(&mut w, "Hello");
    assert!(told(&made).is_empty(), "{:?}", told(&made));
    tell(&mut w, &made, [OVER]);
    show(&mut w, long(1));
    hands::rename(&mut w.hands.app, "Lantern");
    send(&mut w, "Who are you?");
    let line = "The person renamed you: you are Lantern from now on, whatever the instructions above call you.";
    assert_eq!(told(&made), [line]);
    tell(&mut w, &made, [OVER]);
    show(&mut w, long(1));
    send(&mut w, "And now?");
    assert!(told(&made).is_empty(), "it is said once: {:?}", told(&made));
}

#[test]
fn past_conversations_are_found_read_opened_and_deleted() {
    let (mut w, _) = open((Form::Desk, (1920, 1600), 1.0));
    kept(&w, "a", "Lanterns", "How many lanterns do I play in the deck of paper?");
    kept(&w, "b", "Kettles", "And how many kettles?");
    w.hands.app.folder.as_ref().expect("a folder").write("ai/sessions/broken.json", b"{").expect("kept");
    w.click("ai:more");
    found(&mut w, "Lanterns");
    assert!(w.says("Kettles") && w.says("New conversation"));
    w.typed("PAPER");
    found(&mut w, "in the deck of paper?");
    assert!(!w.says("Kettles"));
    w.key("down");
    w.key("enter");
    found(&mut w, "So it is.");
    assert!(w.has("ai:directory:open") && w.says("So it is."), "read before it is opened: {:?}", w.said());
    w.click("ai:directory:open");
    assert_eq!(ai(&w).session().map(|s| s.id.as_str()), Some("a"));
    assert!(w.says("So it is.") && w.has("ai:box"));
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    found(&mut w, "Kettles");
    let row = called(&w, "ai:directory:row:").len();
    assert_eq!(row, 2);
    w.typed("lanterns");
    w.until("one alone is listed", |w| w.has("ai:directory:row:0") && !w.has("ai:directory:row:1"));
    w.key("enter");
    found(&mut w, "Open conversation");
    w.click("ai:directory:delete");
    w.click("ai:directory:keep");
    assert!(w.has("ai:directory:delete"));
    w.click("ai:directory:delete");
    w.click("ai:directory:really");
    let root = w.hands.app.folder.as_ref().expect("a folder");
    assert!(root.read("ai/sessions/a.json").is_err() && root.read("ai/sessions/b.json").is_ok());
    assert!(ai(&w).session().is_none(), "the one on screen was it");
    w.key("escape");
    assert!(w.has("ai:box"), "Esc goes back to the conversation");
}

/// B1295: what is opened is the conversation as it is by then: carried on as it was when the reading began, its next save wrote over
/// the answer that came meanwhile.
#[test]
fn a_conversation_read_behind_more_is_opened_as_it_is_by_then() {
    let (mut w, made) = open((Form::Desk, (1920, 1600), 1.0));
    let read = |w: &mut Window, title: &str| {
        w.click("ai:more");
        found(w, title);
        w.typed(title);
        w.until("it alone is listed", |w| w.has("ai:directory:row:0") && !w.has("ai:directory:row:1"));
        w.key("down");
        w.key("enter");
        found(w, "Open conversation");
    };
    // The one on screen, whose answer comes while it is read.
    send(&mut w, "How many heron lanterns?");
    read(&mut w, "How many heron lanterns?");
    let ended = grown(&made, vec![ChatTurn::assistant("Three of them.", 0)]);
    tell(&mut w, &made, [session(ended), OVER]);
    assert!(w.says("Three of them."), "it is read as it goes on: {:?}", w.said());
    w.click("ai:directory:open");
    send(&mut w, "And kettles?");
    let turns = |made: &Made| {
        let begun = &made.0.borrow().begun;
        begun.last().expect("begun").session.turns.iter().map(ChatTurn::text).collect::<Vec<_>>()
    };
    assert_eq!(turns(&made), ["How many heron lanterns?", "Three of them.", "And kettles?"]);
    tell(&mut w, &made, [OVER]);
    // Another's, whose file says more by then: a scheduled run's report, or what another device wrote.
    kept(&w, "b", "Paper boats", "How many boats?");
    read(&mut w, "Paper boats");
    kept(&w, "b", "Paper boats", "How many boats, all told?");
    w.click("ai:directory:open");
    assert!(w.says("How many boats, all told?"), "{:?}", w.said());
    // Gone meanwhile, it is said so, and the one on screen stays behind the rows.
    kept(&w, "c", "Paper kites", "How many kites?");
    read(&mut w, "Paper kites");
    w.hands.app.folder.as_ref().expect("a folder").remove_file("ai/sessions/c.json").expect("gone");
    w.click("ai:directory:open");
    assert!(w.says("This conversation is no longer available.") && w.has("ai:directory:find"), "{:?}", w.said());
    assert_eq!(ai(&w).session().map(|s| s.id.as_str()), Some("b"));
}

#[test]
fn on_a_phone_it_has_the_screen_and_back_goes_from_it_a_step_at_a_time() {
    let (mut w, made) = open((Form::Phone { tall: true }, (1080, 2400), 2.625));
    assert!(w.has("ai:box") && w.hands.app.covered());
    w.tap("ai:box");
    w.typed("Hello");
    assert!(!w.has("ai:teach"), "what teaches it steps aside for the keyboard");
    w.tap("ai:send");
    assert_eq!(made.0.borrow().begun.len(), 1);
    w.tap("ai:more");
    assert!(w.hands.shell.back(&mut w.hands.app));
    w.settled();
    assert!(w.has("ai:box"), "from More to the conversation");
    assert!(w.hands.shell.back(&mut w.hands.app));
    w.settled();
    assert!(!w.has("ai:box") && !w.hands.app.covered(), "and from it to the page");
    assert!(ai(&w).running(), "which it goes on answering behind");
}

/// The way out stands at the head's end however large the letters are (IMPROVEMENTS 103): what it costs gives way first, and then of Chat and Groups
/// the one that is shown already.
#[test]
fn on_a_phone_the_way_out_of_it_is_always_in_sight() {
    for (size, density) in [((1080, 2340), 3.0), ((2340, 1080), 3.0), ((720, 1280), 2.25)] {
        for letters in [1.0, 1.5, 2.0, 2.6] {
            let at = format!("{size:?} at {letters}");
            let (mut w, _) = open((Form::Phone { tall: size.1 > size.0 }, size, density));
            w.hands.app.font_scale = letters;
            show(&mut w, AiSession { context: 9_000, ..long(2) });
            w.settled();
            let close = w.hands.page.press_at("ai:close").unwrap_or_else(|| panic!("{at}: no way out"));
            let more = w.hands.page.press_at("ai:more").expect("More");
            assert!(
                close[2] <= size.0 as f32 && close[0] >= more[2] - 1.0 && more[0] >= 0.0,
                "{at}: {more:?} {close:?}"
            );
            let both = w.has("ai:chat") && w.has("ai:groups");
            assert!(w.has("ai:groups"), "{at}: the groups are a press away");
            assert!(both || letters > 1.0, "{at}: there is room for both");
            if !both {
                w.tap("ai:groups");
                assert!(w.has("ai:chat") && !w.has("ai:groups"), "{at}: and then the way back");
                w.tap("ai:chat");
            }
            w.tap("ai:more");
            w.tap("ai:close");
            assert!(!w.has("ai:box") && !w.hands.app.covered(), "{at}: from More to the page");
            hands::set_open(&mut w.hands.app, true);
            w.settled();
            assert!(w.has("ai:box") && ai(&w).session().is_some(), "{at}: opened again it is as it was");
        }
    }
    let (w, _) = open(DESK);
    assert!(!w.has("ai:close"), "beside the page it covers nothing");
}

#[test]
fn quick_settings_are_kept_as_they_are_chosen() {
    let (mut w, _) = open(DESK);
    w.hands
        .app
        .update_settings(|s| s.ai.connections.push(AiConnection { label: "Tin Lamp".into(), ..connection("two") }));
    w.click("ai:model");
    let ai = |w: &Window| w.hands.app.settings().ai.clone();
    w.click("ai:quick:typed");
    w.typed("-large");
    assert_eq!(ai(&w).connections[0].model, "paper-lamp-2", "until it is used");
    w.click("ai:quick:use");
    assert_eq!(ai(&w).connections[0].model, "paper-lamp-2-large");
    w.click("ai:quick:window");
    w.typed("6x4000");
    assert_eq!(ai(&w).connections[0].window, Some(64_000));
    w.key("enter");
    let press = |row: usize, at: usize| format!("ai:quick:choice:{row}:{at}");
    for (row, at) in [(1, 2), (2, 1), (4, 1), (5, 2), (6, 2), (7, 1)] {
        w.click(&press(row, at));
    }
    let now = ai(&w);
    assert_eq!((now.voice_model.as_str(), now.speak_replies.as_str()), ("small.en", "never"));
    assert_eq!((now.fact_check, now.show_reasoning.as_str()), (false, "hidden"));
    assert_eq!((now.tune_intensity.as_str(), now.always_allow), ("deep", true));
    assert!(!w.has(&press(3, 0)), "with answers on screen there is no pace to choose");
    w.click("ai:quick:connection");
    let row = called(&w, "menu:").into_iter().find(|name| name.contains("two")).expect("a row");
    w.click(&row);
    w.settled();
    assert_eq!(ai(&w).active.as_deref(), Some("two"));
    w.click("ai:quick:name");
    w.typed(" Two");
    w.click("ai:quick:done");
    assert_eq!(ai(&w).name, "Ai Two");
}

#[test]
fn old_tool_results_are_cleared_and_the_conversation_kept() {
    let (mut w, _) = open(DESK);
    let mut s = long(3);
    s.turns.push(results(&[]));
    s.context = 9_000;
    show(&mut w, s);
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert!(w.says("9.0k") && w.says("Compact now"));
    w.click("ai:context:clear");
    assert_eq!(w.why_not("ai:context:clear").as_deref(), Some("No tool results to clear"));
    let session = ai(&w).session().expect("it");
    assert_eq!((session.cleared_before, session.context, session.turns.len()), (7, 0, 7));
    let root = w.hands.app.folder.as_ref().expect("a folder");
    assert!(root.read("ai/sessions/long.json").is_ok(), "kept as it is now");
    w.click("ai:context:done");
    assert!(w.mentions("Old tool results are sent cut short from now on"));
}

#[test]
fn a_turn_kept_takes_its_live_words_with_it_while_the_run_goes_on() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    let happens = Told::Event;
    let seen = || AgentEvent::ToolSeen { name: "field".into(), summary: "Read 12 lists".into() };
    let live = |w: &Window| (w.mentions("Bring in"), w.says("Two copies."), w.says("Read 12 lists"));
    let says = || {
        [
            happens(AgentEvent::Reasoning("Two copies.".into())),
            happens(AgentEvent::Text("Bring in two".into())),
            happens(seen()),
        ]
    };
    tell(&mut w, &made, says());
    assert_eq!(live(&w), (true, true, true));
    // The person's own words read mid-run leave them; a tool's results take the steps; an answer kept takes all.
    let mine = ChatTurn::user("Wait", None, 0, Vec::new());
    tell(&mut w, &made, [happens(AgentEvent::Appended(mine))]);
    assert_eq!(live(&w), (true, true, true));
    tell(&mut w, &made, [happens(AgentEvent::Appended(results(&[])))]);
    assert_eq!(live(&w), (true, true, false));
    tell(&mut w, &made, [happens(AgentEvent::Retrying)]);
    assert_eq!(live(&w), (true, false, false), "asked again, it thinks again");
    tell(&mut w, &made, says());
    tell(&mut w, &made, [happens(AgentEvent::Appended(ChatTurn::assistant("Kept.", 0)))]);
    assert_eq!(live(&w), (false, false, false));
    assert!(ai(&w).running());
}

#[test]
fn a_queued_message_that_cannot_go_is_back_in_the_box() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    send(&mut w, "Then this");
    made.0.borrow_mut().refuses = Some("The key was refused.".into());
    tell(&mut w, &made, [OVER]);
    assert!(w.says("The key was refused.") && !ai(&w).running());
    assert!(queued(&w).is_empty());
    let said = ai(&w).session().is_some_and(|s| s.turns.iter().any(|turn| turn.text() == "Then this"));
    assert!(said || draft(&w) == "Then this", "its words are never lost");
    // Nothing waiting, nothing is sent after an answer.
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    w.typed("Half a thought");
    tell(&mut w, &made, [OVER]);
    assert_eq!((made.0.borrow().begun.len(), draft(&w).as_str()), (1, "Half a thought"));
}

#[test]
fn an_answer_of_nothing_is_none_and_the_keys_leave_the_question_with_it() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    tell(&mut w, &made, [asks(question(false))]);
    w.click("ai:own");
    w.key("enter");
    assert!(made.0.borrow().answers.is_empty() && w.has("ai:own"));
    w.typed("Neither");
    w.key("enter");
    assert_eq!(made.0.borrow().answers.len(), 1);
    assert_eq!(hands::field(&w.hands.app), None);
}

#[test]
fn another_conversation_is_not_begun_where_the_last_was_left() {
    let (mut w, _) = open(DESK);
    show(&mut w, long(40));
    wheel(&mut w, 3.0);
    let mut other = long(40);
    other.id = "other".into();
    show(&mut w, other);
    assert!(w.says("Question 0"), "{:?}", questions(&w.hands.page));
}

#[test]
fn the_edge_keeps_to_the_pointer_whatever_size_the_words_are() {
    let (mut w, _) = open(DESK);
    w.go(PageId::Settings);
    w.hands.app.update_settings(|s| s.scale = 1.25);
    w.settled();
    let was = w.hands.app.settings().ai.panel_width;
    hands::widen(&mut w.hands.app, 40.0);
    assert!((w.hands.app.settings().ai.panel_width - was - 50.0).abs() < 0.01);
}

#[test]
fn the_button_beside_stop_queues_what_is_written() {
    let (mut w, _) = open(DESK);
    send(&mut w, "Go");
    assert!(!w.has("ai:queue") && !w.has("ai:send"), "with nothing written there is only Stop");
    w.typed("And this");
    w.click("ai:queue");
    assert_eq!(queued(&w), ["And this"]);
    assert_eq!(draft(&w), "");
}

#[test]
fn it_is_writing_once_there_are_words_and_the_last_problem_is_over_once_it_is_asked_again() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    let problem = Some(Problem { message: "The line dropped.".into(), auth: false });
    tell(&mut w, &made, [Told::Over { problem, out_of_steps: false }]);
    assert!(w.says("The line dropped."));
    send(&mut w, "Again");
    assert!(!w.says("The line dropped.") && w.mentions("thinking"));
    tell(&mut w, &made, [Told::Event(AgentEvent::Text("So".into()))]);
    assert!(w.mentions("  writing") && !w.mentions("thinking"), "{:?}", w.said());
}

/// A line that dropped leaves the question in the conversation: it is asked again from there, not typed again and not said twice.
#[test]
fn what_a_dropped_line_left_unanswered_is_asked_again_in_one_press() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Is my deck legal?");
    let over = |auth| Told::Over { problem: Some(Problem { message: "Dropped.".into(), auth }), out_of_steps: false };
    tell(&mut w, &made, [over(false)]);
    w.click("ai:ask-again");
    assert!(!w.says("Dropped.") && w.mentions("thinking"), "{:?}", w.said());
    assert_eq!(w.said().iter().filter(|words| words.contains("Is my deck legal?")).count(), 1);
    // A key that was refused is mended first.
    tell(&mut w, &made, [over(true)]);
    assert!(w.says("Dropped.") && !w.has("ai:ask-again"));
}

#[test]
fn turned_back_a_long_conversation_has_no_gap_at_its_top() {
    let (mut w, _) = open(DESK);
    show(&mut w, long(1));
    let first = |w: &Window| {
        let all = w.hands.page.readings();
        let own = all.iter().filter(|r| r.value.starts_with("Question ") || r.value.starts_with("Answer "));
        own.map(|r| r.exact[1]).fold(f32::MAX, f32::min)
    };
    let top = first(&w);
    show(&mut w, AiSession { id: "more".into(), ..long(40) });
    wheel(&mut w, 30.0);
    for _ in 0..12 {
        wheel(&mut w, -1.0);
        assert!(first(&w) < top + 60.0, "{} {:?}", first(&w), questions(&w.hands.page));
    }
}

#[test]
fn what_was_chosen_for_a_question_that_is_gone_is_in_the_box_with_what_was_typed() {
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    w.typed("Mine");
    tell(&mut w, &made, [asks(question(true))]);
    let option = called(&w, "ai:option:")[0].clone();
    let Asked::Question { options, .. } = question(true) else { panic!("a question") };
    w.click(&option);
    w.click("ai:own");
    w.typed(" and the moon ");
    w.click("ai:stop");
    assert_eq!(draft(&w), format!("Mine\n{}; and the moon", options[0]));
    assert!(w.says("Your answer was not sent before the question closed: it is in the box below, to send."));
    w.typed("!");
    assert!(draft(&w).ends_with("moon!"), "and the box has the keys");
    // With nothing chosen or typed there is nothing to say.
    let (mut w, made) = open(DESK);
    send(&mut w, "Go");
    tell(&mut w, &made, [asks(question(true))]);
    w.click("ai:stop");
    assert!(!w.mentions("Your answer was not sent") && draft(&w).is_empty());
}

#[test]
fn a_thought_watched_as_it_came_stays_open_and_one_folded_stays_folded() {
    let thought = "One.\nTwo.\nThree.\nFour.";
    let kept = |made: &Made| {
        let of = neue_core::ai::chat::Reasoning { text: thought.into() };
        let turn = ChatTurn::new(Role::Assistant, vec![Part::Reasoning(of)], 0);
        [Told::Event(AgentEvent::Appended(turn.clone())), session(grown(made, vec![turn]))]
    };
    for folds in [false, true] {
        let (mut w, made) = open(DESK);
        send(&mut w, "Go");
        tell(&mut w, &made, [Told::Event(AgentEvent::Reasoning(thought.into()))]);
        assert!(w.says("Thinking") && w.says("\u{2212}"));
        if folds {
            w.click("ai:thought:live");
        }
        let turns = kept(&made);
        tell(&mut w, &made, turns);
        assert!(w.says("How it thought") && w.says(thought) != folds, "{folds}: {:?}", w.said());
    }
}

#[test]
fn the_model_that_answered_is_the_run_s_whatever_is_chosen_meanwhile() {
    let (mut w, made) = open(DESK);
    w.hands.app.update_settings(|s| s.ai.connections.push(connection("two")));
    send(&mut w, "Go");
    w.hands.app.update_settings(|s| s.ai.active = Some("two".into()));
    let served = "paper-lamp-2-mini".to_string();
    tell(&mut w, &made, [Told::Event(AgentEvent::Round { usage: Usage::default(), measured: true, served })]);
    assert!(!w.mentions("\u{2192}"), "the other connection answered nothing: {:?}", w.said());
    w.hands.app.update_settings(|s| s.ai.active = Some("one".into()));
    w.settled();
    assert!(w.mentions("\u{2192} paper-lamp-2-mini"));
}

#[test]
fn a_card_of_an_answer_under_the_pointer_is_read_beside_the_deck() {
    let (mut w, _) = open(DESK);
    show(&mut w, long(1));
    for name in ["ai:card:900000002", "ai:chip:900000002"] {
        w.point(w.at(name));
        w.hands.lay_out();
        assert_eq!(w.hands.app.builder.hovered, Some(CardId(900_000_002)), "{name}");
        w.point(w.at("ai:box"));
        assert_eq!(w.hands.app.builder.hovered, None, "{name}");
    }
}

#[test]
fn results_cleared_while_it_answers_are_the_run_s_to_clear() {
    let (mut w, made) = open(DESK);
    let mut s = long(3);
    s.turns.push(results(&[]));
    show(&mut w, s);
    send(&mut w, "Go");
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    w.click("ai:context:clear");
    assert_eq!(made.0.borrow().cleared, [8]);
    let root = w.hands.app.folder.as_ref().expect("a folder");
    assert!(root.read("ai/sessions/long.json").is_err(), "the panel writes over nothing of the run's");
}

#[test]
fn what_is_typed_in_the_panel_is_its_own_on_every_page_whatever_its_letters_do_there() {
    const ALL: &str = "The quick brown fox jumps over 13 lazy dogs, a/b. x-y=z? 2 4 5 6 7 8 9 0";
    let (mut w, _) = open(DESK);
    let mut beside = 0;
    for page in PageId::ALL {
        w.go(page);
        w.hands.app.update_settings(|s| s.ai.panel_open = true);
        w.settled();
        if !w.has("ai:box") {
            continue;
        }
        beside += 1;
        let was = (w.hands.app.builder.deck.clone(), w.hands.app.settings().clone());
        w.click("ai:box");
        w.typed(ALL);
        w.settled();
        assert_eq!(draft(&w), ALL, "{page:?}");
        assert!(w.has("ai:box") && w.hands.app.desk.viewing.is_none(), "{page:?}: nothing opened over it");
        assert_eq!(w.hands.shell.page(), page);
        assert!(
            (w.hands.app.builder.deck.clone(), w.hands.app.settings().clone()) == was,
            "{page:?}: nothing else changed"
        );
        // The keys that move and take out are the field's too.
        for key in ["left", "delete", "home", "right", "backspace", "end"] {
            w.key(key);
        }
        assert_eq!(w.hands.app.builder.deck, was.0, "{page:?}");
        w.hands.app.with(|ai: &mut AiState, _| ai.stand(Standing::default()));
        w.settled();
    }
    assert!(beside >= 9, "it stands beside {beside} pages");
    // The name, and the search of what is behind More.
    w.go(PageId::Builder);
    w.click("ai:name");
    w.typed(" of the big lamp");
    w.key("enter");
    assert_eq!(w.hands.app.settings().ai.name, "Ai of the big lamp");
    w.click("ai:more");
    w.click("ai:directory:find");
    w.typed("a lamp, for 2");
    assert!(w.says("a lamp, for 2"), "{:?}", w.said());
}

/// The message box stands over a soft keyboard wherever the panel does, and so does the first setup (`AiPanel.kt` and
/// `SetupScreen.kt`, `imePadding`).
#[test]
fn what_is_written_to_ai_stands_over_a_soft_keyboard() {
    let phone = |tall| Form::Phone { tall };
    for (form, size, density, page, keyboard) in [
        (phone(true), (1080, 2400), 2.625, PageId::Builder, 950),
        (phone(true), (1080, 2400), 2.625, PageId::Decks, 950),
        (phone(false), (2400, 1080), 2.625, PageId::Builder, 560),
        (Form::Tablet, (2560, 1600), 2.0, PageId::Builder, 836),
        (Form::Tablet, (2560, 1600), 2.0, PageId::Decks, 836),
    ] {
        let (mut w, made) = open((form, size, density));
        w.go(page);
        hands::set_open(&mut w.hands.app, true);
        w.settled();
        w.click("ai:box");
        w.hands.app.ime = keyboard;
        w.settled();
        let clear = (size.1 - keyboard) as f32;
        let [_, top, _, foot] = w.hands.page.whole("ai:box").unwrap_or_else(|| panic!("no box: {form:?} {page:?}"));
        assert!(top > 0.0 && foot > top && foot <= clear, "{form:?} {page:?}: {top} to {foot}, over {clear}");
        send(&mut w, "Good luck");
        assert_eq!(made.0.borrow().begun.len(), 1, "{form:?} {page:?}");
        w.hands.app.ime = 0;
        w.settled();
        let back = w.hands.page.whole("ai:box").expect("the box")[3];
        assert!(back > clear, "{form:?} {page:?}: down again, {back}");
        w.hands.app.update_settings(|s| s.ai.connections = Vec::new());
        hands::set_open(&mut w.hands.app, false);
        hands::toggle(&mut w.hands.app);
        w.settled();
        assert!(hands::setting_up(&w.hands.app));
        // Its steps scroll by as much more as the keyboard takes, so the last of them comes out from under it.
        let most = |w: &Window| w.hands.page.scroll("scroll:setup").expect("its box").1;
        let under = |w: &Window| w.hands.page.whole("scroll:setup").expect("its box")[3];
        let was = (most(&w), under(&w));
        w.hands.app.ime = keyboard;
        w.settled();
        assert!(most(&w) > was.0 && under(&w) <= clear, "{form:?}: {was:?}, now {} and {}", most(&w), under(&w));
    }
}

/// A conversation with nothing in it greets whole over a soft keyboard (B793): its face as large as ever, and a finger or a wheel
/// brings its last row up from under the box.
#[test]
fn the_greeting_scrolls_where_a_soft_keyboard_leaves_it_no_room() {
    let phone = |tall| Form::Phone { tall };
    for (form, size, density, keyboard) in [
        (phone(true), (1080, 2400), 2.625, 950),
        // Lying down there is no room for it over a keyboard at all, and too little without one.
        (phone(false), (2400, 1080), 2.625, 0),
        (Form::Tablet, (2560, 1600), 2.0, 836),
    ] {
        let (mut w, _) = open((form, size, density));
        let face = |w: &Window| w.hands.page.whole("spot:face.greeting").expect("the face");
        let tall = |r: [f32; 4]| r[3] - r[1];
        let was = tall(face(&w));
        w.click("ai:box");
        w.hands.app.ime = keyboard;
        w.settled();
        assert!((tall(face(&w)) - was).abs() < 1.0, "{form:?}: {was}, now {}", tall(face(&w)));
        let greets = "scroll:ai:greeting";
        let most = w.hands.page.scroll(greets).expect("its box").1;
        assert!(most > 0, "{form:?}: it is taller than its room");
        let [_, top, _, foot] = w.hands.page.whole(greets).expect("its box");
        assert!(w.hands.page.whole("ai:demo").is_none_or(|r| r[3] > foot), "{form:?}: not on show yet");
        wheel(&mut w, 100.0);
        assert_eq!(w.hands.page.scroll(greets).expect("its box").0, most, "{form:?}: all the way");
        let last = w.hands.page.whole("ai:demo").expect("what it can do");
        assert!(last[1] >= top && last[3] <= foot, "{form:?}: {last:?} in {top} to {foot}");
    }
}

/// The same folder opened again by an app that has just begun: what the one before had in memory is gone (B790).
fn again(w: Window) -> Window {
    let (form, size, density) = DESK;
    let mut next = Window::bare(form, size, density);
    next.hands.app.folder = w.hands.app.folder.clone();
    next.dir = w.dir;
    connected(&mut next.hands.app);
    hands::set_open(&mut next.hands.app, true);
    next.settled();
    next
}

#[test]
fn what_is_half_written_is_back_with_its_conversation_after_the_app_was_ended() {
    let (mut w, _made) = open(DESK);
    kept(&w, "lamps", "Lamps", "Three");
    kept(&w, "boats", "Boats", "Four");
    let file = |w: &Window| w.hands.app.folder.as_ref().expect("a folder").read("ai/run/unsent.json").ok();
    let writes = |w: &mut Window, id: Option<&str>, words: &str| {
        match id {
            Some(id) => hands::open_kept(&mut w.hands.app, id),
            None => hands::new_chat(&mut w.hands.app),
        }
        w.settled();
        w.click("ai:box");
        w.typed(words);
        hands::keep_unsent(&mut w.hands.app);
    };
    writes(&mut w, Some("lamps"), "Half a \"question\"");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let at = w.hands.app.folder.as_ref().expect("a folder").file_path("ai/run/unsent.json").expect("its place");
        assert_eq!(std::fs::metadata(at).expect("there").permissions().mode() & 0o777, 0o600, "its owner's alone");
    }
    let mut w = again(w);
    assert_eq!(draft(&w), "", "it is not this conversation's");
    // Written to none meanwhile, it is back at once the next time, and the other goes on waiting.
    writes(&mut w, None, "To nobody yet");
    let mut w = again(w);
    assert_eq!(draft(&w), "To nobody yet");
    // The box holds other words as its conversation is opened: they are not written over.
    hands::open_kept(&mut w.hands.app, "lamps");
    w.settled();
    assert_eq!(draft(&w), "To nobody yet");
    send(&mut w, "");
    let mut w = again(w);
    hands::open_kept(&mut w.hands.app, "boats");
    w.settled();
    assert_eq!(draft(&w), "");
    hands::open_kept(&mut w.hands.app, "lamps");
    w.settled();
    assert_eq!(draft(&w), "Half a \"question\"");
    // Sent, it is kept nowhere but in its conversation.
    send(&mut w, "");
    let left = file(&w).map(|bytes| String::from_utf8(bytes).expect("words"));
    assert!(left.as_deref().is_none_or(|text| !text.contains("question")), "{left:?}");
}

#[test]
fn a_file_of_half_written_words_that_cannot_be_read_is_never_written_over() {
    let (w, _made) = open(DESK);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/run").and_then(|()| root.write("ai/run/unsent.json", b"[1, 2")).expect("written");
    let mut w = again(w);
    w.click("ai:box");
    w.typed("Good luck");
    hands::keep_unsent(&mut w.hands.app);
    assert_eq!(root.read("ai/run/unsent.json").expect("there"), b"[1, 2");
}

/// Before the card pool is there Ai was told that a good deck has forty rule problems (B1014).
#[test]
fn ai_is_told_that_a_deck_waits_for_its_cards_in_the_bar_s_own_words() {
    use neue_core::search::card_index::CardIndex;
    let (mut w, made) = open(DESK);
    let pool = w.hands.app.builder.cards.cards().to_vec();
    let told = |w: &mut Window, pool: Vec<_>, words: &str| {
        w.hands.app.builder.renew_pool(CardIndex::build(pool));
        w.settled();
        hands::new_chat(&mut w.hands.app);
        w.settled();
        send(w, words);
        format!("{:?}", made.0.borrow().begun.last().expect("begun").session.turns.last())
    };
    let waits = told(&mut w, Vec::new(), "Is it any good?");
    assert!(waits.contains("not checked yet: No card pool yet"), "{waits}");
    assert!(!waits.contains("rule problems") && !waits.contains("legal in"), "{waits}");
    let past = r#"{"date":"2025-04-15","format":"genesys"}"#;
    for (tool, input) in [("get_deck", "{}"), ("validate_deck", "{}"), ("analyze_deck", "{}"), ("past_format", past)] {
        let (_, said) = common::mapper::asked(&mut w, tool, input);
        assert!(said.contains("No card pool yet") && !said.contains("Passcode") && !said.contains("legal"), "{said}");
    }
    let here = told(&mut w, pool, "And now?");
    assert!(here.contains("legal in TCG"), "{here}");
}
