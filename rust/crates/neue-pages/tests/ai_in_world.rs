//! Ai asked on its own computer's page: the panel's run answers, in a conversation of the World's, and Thoughts shows it as it
//! comes; the panel and what is written in its box stay as they were.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

mod common;

use common::ai::{Made, ai, draft, tell};
use common::window::Window;
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chat::{AiSession, ChatTurn, MODE_CHAT, MODE_WORLD, SESSION_JSON};
use neue_core::kotlinx;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::avatar_status::AiNow;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::world::YOU;
use neue_pages::ai::face::worn;
use neue_pages::ai::hands;
use neue_pages::ai::run::{Asked, Told};
use neue_pages::builder::Form;
use neue_pages::shell::PageId;
use neue_pages::world::Worlds;

const FIELD: &str = "world:field:thoughts";
const ASKED: &str = "In Ai World, in the world \u{201c}Sums\u{201d}: how often?";

/// A world open with Thoughts over its desktop, the panel put away.
fn world() -> (Window, Made) {
    let (mut w, made) = common::ai::window((Form::Desk, (1920, 1080), 1.0));
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (0, false));
    w.go(PageId::World);
    w.hands.app.with(|x: &mut Worlds, app| {
        x.create(app, "Sums", None, YOU);
        x.desk.open(&BuiltInApp::Thoughts.app());
        let at = x.now();
        x.desk.apply(&DeskOp::ToggleMaximise { app: BuiltInApp::Thoughts.id().into(), at });
    });
    w.settled();
    w.settled();
    (w, made)
}

fn asks(w: &mut Window, words: &str) {
    w.click(FIELD);
    w.typed(words);
    w.key("enter");
    w.settled();
}

fn begun(made: &Made) -> AiSession {
    made.0.borrow().begun.last().expect("begun").session.clone()
}

/// The answer under way ends with `words`.
fn answered(w: &mut Window, made: &Made, words: &str) {
    let mut session = begun(made);
    let turn: ChatTurn = kotlinx::decode(
        &format!(r#"{{"role":"ASSISTANT","parts":[{{"type":"text","text":"{words}"}}]}}"#),
        &SESSION_JSON,
    )
    .expect("a turn");
    session.turns.push(turn);
    tell(w, made, [Told::Session(Box::new(session)), Told::Over { problem: None, out_of_steps: false }]);
}

#[test]
fn a_question_on_its_page_is_answered_there_as_it_comes() {
    let (mut w, made) = world();
    asks(&mut w, "how often?");
    let session = begun(&made);
    assert_eq!((session.mode.as_str(), session.turns.len()), (MODE_WORLD, 1));
    assert_eq!(session.turns[0].text(), ASKED);
    assert!(!w.hands.app.settings().ai.panel_open, "the panel does not come by itself");
    assert!(w.says(ASKED), "{:?}", w.said());
    for (more, all) in [("One in ", "One in"), ("three.", "One in three.")] {
        tell(&mut w, &made, [Told::Event(AgentEvent::Text(more.into()))]);
        assert!(w.says(all), "{all}: {:?}", w.said());
    }
    assert!(!w.has("world:thought:new"), "it is at work");
    answered(&mut w, &made, "One in four.");
    assert!(w.says("One in four.") && !w.says("One in three."), "{:?}", w.said());
    // It goes on in the conversation; another topic is another, with nothing in it yet.
    asks(&mut w, "and with two?");
    let second = begun(&made);
    assert_eq!((&second.id, second.turns.len()), (&session.id, 3));
    answered(&mut w, &made, "More.");
    w.click("world:thought:new");
    w.settled();
    assert!(!w.says("More.") && !w.says(ASKED), "{:?}", w.said());
    assert_eq!(made.0.borrow().begun.len(), 2, "nothing is asked by it");
    asks(&mut w, "how often?");
    let third = begun(&made);
    assert_eq!((third.mode.as_str(), third.turns.len()), (MODE_WORLD, 1));
    assert_ne!(third.id, session.id);
}

/// What its avatar says, wherever it is at work.
#[test]
fn its_plate_says_that_it_thinks_answers_and_waits_for_the_person() {
    let (mut w, made) = world();
    let plate = |w: &mut Window| w.hands.app.with(|x: &mut Worlds, _| x.talk.now.clone());
    assert_eq!(plate(&mut w), AiNow::default());
    asks(&mut w, "how often?");
    assert_eq!(plate(&mut w), AiNow { running: true, ..AiNow::default() });
    tell(&mut w, &made, [Told::Event(AgentEvent::Text("One".into()))]);
    assert!(plate(&mut w).answering);
    let what = Asked::Confirm { title: "Delete it?".into(), detail: String::new(), action: "Delete".into() };
    tell(&mut w, &made, [Told::Asks { id: 4, what }]);
    assert!(plate(&mut w).asking);
    answered(&mut w, &made, "One in four.");
    assert_eq!(plate(&mut w), AiNow::default());
}

#[test]
fn a_question_at_work_or_beside_another_conversation_is_one_of_its_own() {
    let (mut w, made) = world();
    asks(&mut w, "how often?");
    let first = begun(&made);
    asks(&mut w, "how often?");
    assert_ne!(begun(&made).id, first.id, "what was at work is stopped, as Kotlin does");
    assert_eq!(made.0.borrow().stops, 1);
    answered(&mut w, &made, "Often.");
    // The panel's own conversation is no part of the World's, and what is written in its box is left.
    hands::new_chat(&mut w.hands.app);
    w.settled();
    common::ai::send(&mut w, "Look at this deck.");
    assert_eq!(begun(&made).mode, MODE_CHAT);
    answered(&mut w, &made, "It is forty cards.");
    w.click("ai:box");
    w.typed("half a thought");
    asks(&mut w, "how often?");
    let own = begun(&made);
    assert_eq!((own.mode.as_str(), own.turns.len()), (MODE_WORLD, 1));
    assert_eq!(draft(&w), "half a thought");
}

#[test]
fn with_no_connection_the_panel_opens_on_its_setup_with_the_question_in_its_box() {
    let (mut w, made) = world();
    w.hands.app.update_settings(|s| s.ai.connections.clear());
    w.settled();
    asks(&mut w, "how often?");
    assert!(made.0.borrow().begun.is_empty() && hands::setting_up(&w.hands.app));
    w.hands.app.update_settings(|s| s.ai.connections = vec![common::ai::connection("one")]);
    hands::set_open(&mut w.hands.app, false);
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    assert!(ai(&w).session().is_none());
    assert_eq!(draft(&w), ASKED);
}

/// Back and forth over its face on the desktop is petting, as in the panel; under a window it is that window's.
#[test]
fn a_hand_on_its_face_on_the_desktop_is_answered_and_one_on_a_window_over_it_is_not() {
    let pets = |window_over: bool| {
        let (mut w, _) = world();
        w.hands.app.with(|x: &mut Worlds, _| x.desk.avatar.shown = true);
        if !window_over {
            w.hands.app.with(|x: &mut Worlds, _| {
                x.desk.apply(&DeskOp::Minimise(BuiltInApp::Thoughts.id().into()));
            });
        }
        w.hands.wait(3_000);
        w.settled();
        let on = w.hands.rect("world:avatar");
        let (x, y) = (f32::midpoint(on[0], on[2]), f32::midpoint(on[1], on[3]));
        for step in 0..14 {
            w.hands.clock += 60;
            w.point((x + if step % 2 == 0 { 14.0 } else { -14.0 }, y));
        }
        worn(&w.hands.app)
    };
    assert_eq!(pets(false), Expression::Shy);
    assert_ne!(pets(true), Expression::Shy);
}
