//! What the hands do to Ai's panel, over a made-up run: what is sent, queued, stopped and asked (`AiQueueTest.kt`'s cases by
//! their names), what is behind More, and how the conversation keeps its place.

mod common;

use common::ai::Made;
use common::window::Window;
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, StopReason, ToolResult, Usage};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::CardId;
use neue_core::stored::generated::AiConnection;
use neue_kit::layout::Placed;
use neue_pages::ai::run::{Answer, Asked, Problem, Told};
use neue_pages::ai::{AiState, hands};
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel};
use neue_pages::shell::PageId;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);

fn connection(id: &str) -> AiConnection {
    let text = format!(r#"{{"id":"{id}","provider":"compatible","label":"Paper Lamp","model":"paper-lamp-2"}}"#);
    neue_core::kotlinx::constant(&text)
}

/// A window with a connection made, Ai put away, and what answers it.
fn window((form, size, density): (Form, (i32, i32), f32)) -> (Window, Made) {
    let mut w = Window::bare(form, size, density);
    let made = Made::default();
    w.hands.app.update_settings(|s| {
        s.ai.connections = vec![connection("one")];
        s.ai.active = Some("one".into());
    });
    let run = made.clone();
    w.hands.app.with(|ai: &mut AiState, _| ai.runs_on(Box::new(run)));
    w.settled();
    (w, made)
}

/// The same with the panel open and its box ready.
fn open(at: (Form, (i32, i32), f32)) -> (Window, Made) {
    let (mut w, made) = window(at);
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    (w, made)
}

fn ai(w: &Window) -> &AiState {
    w.hands.app.held().expect("Ai's")
}

/// What the message box says.
fn draft(w: &Window) -> String {
    let named = |r: &neue_kit::layout::Reading| r.property == neue_kit::layout::Property::EditableText;
    w.hands.page.readings().into_iter().rev().find(named).map(|r| r.value).expect("the box")
}

fn send(w: &mut Window, words: &str) {
    w.click("ai:box");
    w.typed(words);
    w.key("enter");
}

fn queued(w: &Window) -> Vec<String> {
    ai(w).waiting().into_iter().map(|m| m.text).collect()
}

/// The run tells `tells`, and the window hears it.
fn tell(w: &mut Window, made: &Made, tells: impl IntoIterator<Item = Told>) {
    made.0.borrow_mut().tells.extend(tells);
    w.settled();
}

/// What can be pressed whose name begins with `lead`, in order.
fn called(w: &Window, lead: &str) -> Vec<String> {
    let all = w.hands.page.presses().into_iter().map(|(press, _)| press.name.clone());
    all.filter(|name| name.starts_with(lead)).collect()
}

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

/// A turn of a tool's result, the person's `words` read with it.
fn results(words: &[&str]) -> ChatTurn {
    let mut result = ToolResult::new("c1", "calculate", "2");
    result.summary = "Worked it out".into();
    result.queued = words.iter().map(ToString::to_string).collect();
    ChatTurn::new(Role::User, vec![Part::ToolResult(result)], 0)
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
    w.click("ai:box");
    w.typed("and");
    w.click("ai:edit:2");
    assert_eq!((queued(&w).len(), draft(&w).as_str()), (0, "and\ntwo"));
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
    let confirm = Asked::Confirm { title: "Delete 3 decks?".into(), detail: "Gone.".into(), action: "Delete".into() };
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
    assert_eq!(w.hands.shell.wakes(&w.hands.app, w.hands.clock), None, "at rest it asks for no frame");
    let done =
        AgentEvent::Done { stop: StopReason::End, usage: Usage::default(), out_of_steps: false, served: String::new() };
    tell(&mut w, &made, [Told::Event(done)]);
    assert!(!ai(&w).running(), "nothing is heard of a run that is over");
}

/// A conversation of `turns` messages and as many answers.
fn long(turns: usize) -> AiSession {
    let mut s = AiSession::new("long");
    s.connection = Some("one".into());
    for i in 0..turns {
        s.turns.push(ChatTurn::user(&format!("Question {i}"), None, 0, Vec::new()));
        s.turns.push(ChatTurn::assistant(&format!("Answer {i}: bring in [[Made-up Heron]], and keep two back."), 0));
    }
    s
}

fn show(w: &mut Window, s: AiSession) {
    w.hands.app.with(|ai: &mut AiState, _| ai.show(Some(s)));
    w.settled();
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
    put(&mut w, "steps");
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
    put(&mut w, "checked");
    let line = "1 of 3 claims was wrong \u{2014} corrected below";
    assert!(w.says(&format!("{line}\u{2026}")), "{:?}", w.said());
    let name = called(&w, "ai:opens:")[0].clone();
    w.click(&name);
    assert!(w.says(line) && w.says("In fact: only while you control no cards"));
    assert!(w.says("Right") && w.says("Wrong") && w.says("Could not be confirmed"));
}

/// The made-up conversation in `name`'s file, put in the panel.
fn put(w: &mut Window, name: &str) {
    let file = common::folder().join(format!("../ai/{name}.talk.json"));
    let talk = serde_json::from_slice(&std::fs::read(file).expect("the talk")).expect("json");
    common::ai::put(&talk, &mut w.hands.app);
    w.settled();
}

#[test]
fn effects_offered_are_written_by_the_person_s_own_press_or_not_now() {
    let (mut w, made) = open(DESK);
    put(&mut w, "offered");
    assert!(w.says("The starters of this deck") && w.says("Write these 4"), "{:?}", w.said());
    assert!(w.says("1 Normal Monster has no effect to write."));
    let (write, not_now) = (called(&w, "ai:write:")[0].clone(), called(&w, "ai:notnow:")[0].clone());
    w.click(&write);
    assert!(w.mentions("Writing a card's effect is not in this version yet"), "{:?}", w.said());
    assert!(made.0.borrow().begun.is_empty() && w.has(&write), "nothing is asked that cannot be written");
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
        put(&mut w, name);
        let goes = called(&w, lead)[0].clone();
        assert_eq!(w.why_not(&goes), None, "{name}");
        send(&mut w, "And another thing");
        assert_eq!(w.why_not(&goes).as_deref(), Some("Ai is still answering: Stop it first, or wait"), "{name}");
    }
    let (mut w, _) = open(DESK);
    put(&mut w, "proposed");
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
    put(&mut w, "offered");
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
fn ctrl_i_opens_it_and_puts_it_away_and_with_no_connection_it_says_what_is_missing() {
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
    assert!(w.mentions("Setting up a connection to Ai is not in this version yet"), "{:?}", w.said());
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

/// The conversations looked through on their own thread, waited for.
fn found(w: &mut Window, words: &str) {
    for _ in 0..400 {
        w.settled();
        if w.mentions(words) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never found {words}: {:?}", w.said());
}

fn kept(w: &Window, id: &str, title: &str, words: &str) {
    let mut s = AiSession::new(id);
    s.title = title.into();
    s.connection = Some("one".into());
    s.turns = vec![ChatTurn::user(words, None, 0, Vec::new()), ChatTurn::assistant("So it is.", 0)];
    let text = neue_core::kotlinx::encode(&s, &neue_core::ai::chat::SESSION_JSON).expect("written");
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir("ai/sessions").expect("a folder");
    root.write(&format!("ai/sessions/{id}.json"), text.as_bytes()).expect("kept");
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
    for _ in 0..50 {
        w.settled();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    w.key("enter");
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
