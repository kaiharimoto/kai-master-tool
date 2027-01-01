//! Ai asked on its own computer's page: the panel's run answers, in a conversation of the World's, and Thoughts shows it as it
//! comes; the panel and what is written in its box stay as they were.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::ai::{Made, ai, draft, tell};
use common::window::Window;
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::{AiSession, ChatTurn, MODE_CHAT, MODE_WORLD, SESSION_JSON};
use neue_core::kotlinx;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::avatar_status::AiNow;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_notices::NoticeKind;
use neue_core::world::world::YOU;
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
    let what = Asked::Confirm {
        title: "Delete it?".into(),
        detail: String::new(),
        action: "Delete".into(),
        whole: String::new(),
    };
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

/// B1458: what Ai asks is told on its own computer, once for each asking, and again to whoever comes back to the page while it
/// waits; never while the page is away, nor after the answer.
#[test]
fn a_question_is_told_on_the_page_once_and_again_to_whoever_comes_back_to_it() {
    let (mut w, made) = world();
    let told = |w: &mut Window| {
        let waiting = |x: &mut Worlds| x.desk.notices.tray.iter().filter(|n| n.kind == NoticeKind::Waiting).count();
        w.hands.app.with(|x: &mut Worlds, _| waiting(x))
    };
    asks(&mut w, "how often?");
    w.hands.app.with(|x: &mut Worlds, app| x.arrive(app, BuiltInApp::Editor, &AiDoes::Write("a.js".into())));
    w.settled();
    assert_eq!(told(&mut w), 0);
    let sure = |id| {
        let what = Asked::Confirm {
            title: "Delete it?".into(),
            detail: String::new(),
            action: "Delete".into(),
            whole: String::new(),
        };
        Told::Asks { id, what }
    };
    tell(&mut w, &made, [sure(4)]);
    assert_eq!(told(&mut w), 1);
    assert!(w.mentions("Ai is waiting on you"), "{:#?}", w.said());
    (0..4).for_each(|_| w.settled());
    assert_eq!(told(&mut w), 1, "once for one asking");
    tell(&mut w, &made, [sure(5)]);
    assert_eq!(told(&mut w), 2);
    w.go(PageId::Decks);
    w.settled();
    tell(&mut w, &made, [sure(6)]);
    assert_eq!(told(&mut w), 2, "nobody is on the page to be told");
    w.go(PageId::World);
    w.settled();
    assert_eq!(told(&mut w), 3, "it still waits");
    answered(&mut w, &made, "One in four.");
    w.settled();
    assert_eq!(told(&mut w), 3);
}
