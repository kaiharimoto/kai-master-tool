//! The assistant beside the app: its face in the bar, at the box, in the log and in an empty conversation; what it wears as Ai
//! works; what a hand on it does; the commands that call Chessy up; and that none of it asks for a frame it does not need.

use neue_pages_common as common;

use common::ai::{DESK, Made, draft, open, send, tell, window};
use common::window::Window;
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::json::Object;
use neue_core::start::start_steps::StartStep;
use neue_pages::ai::face::{hold_still, worn};
use neue_pages::ai::hands;
use neue_pages::ai::run::{Asked, Problem, Told};
use neue_pages::builder::Form;
use neue_pages::chessy::petting::Petting;
use neue_pages::chessy::takeover::Takeovers;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::PageId;
use neue_pages::start;
use neue_pages::tools::{Host, Worked};

const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);
const OVER: Told = Told::Over { problem: None, out_of_steps: false };
const FACE: &str = "ai:face";

fn face(w: &Window) -> Expression {
    worn(&w.hands.app)
}

fn chessy(w: &mut Window) {
    w.hands.app.update_settings(|s| s.ai.persona = "chessy".into());
    w.settled();
}

/// Whether the note at the foot of the window says `words`, which is let go of again.
fn notes(w: &mut Window, words: &str) -> bool {
    w.settled();
    w.says(words)
}

/// The faces let go: every other test holds them still.
fn alive(mut w: Window) -> Window {
    hold_still(&mut w.hands.app, false);
    w
}

/// An empty conversation's wink over.
fn greeted(at: (Form, (i32, i32), f32)) -> (Window, Made) {
    let (w, made) = open(at);
    let mut w = alive(w);
    w.settled();
    w.hands.wait(3_200);
    assert_eq!(face(&w), Expression::Idle);
    (w, made)
}

#[test]
fn it_winks_as_an_empty_conversation_opens_and_only_once() {
    let (w, _) = open(DESK);
    let mut w = alive(w);
    w.settled();
    assert!(face(&w) == Expression::Wink && w.says("Ai, wink") && w.says("(\u{ff3e}_\u{2212})\u{2606}"));
    w.hands.wait(3_200);
    assert!(face(&w) == Expression::Idle && w.says("Ai, idle"));
    hands::set_open(&mut w.hands.app, false);
    w.settled();
    assert!(w.says("Ai, idle") && !w.has(FACE), "the bar has its face whether the panel is open or not");
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    assert_eq!(face(&w), Expression::Idle);
}

#[test]
fn it_wears_what_ai_is_doing_and_says_so_beside_the_box() {
    let (mut w, made) = greeted(DESK);
    w.click("ai:box");
    w.typed("Thank you");
    assert_eq!(face(&w), Expression::Listening, "somebody writes to it");
    w.key("enter");
    assert_eq!(face(&w), Expression::Shy, "thanked");
    w.hands.wait(2_600);
    assert!(face(&w) == Expression::Thinking && w.says("(\u{ffe3}\u{30d8}\u{ffe3})\u{2026}  thinking"));
    let call = |name: &str| ToolUse {
        id: "1".into(),
        name: name.into(),
        input: Object::default(),
        extra: None,
        extra_from: String::new(),
    };
    tell(&mut w, &made, [Told::Event(AgentEvent::ToolRunning(call("card_info")))]);
    assert!(face(&w) == Expression::Reading && w.mentions("card info"));
    tell(&mut w, &made, [Told::Event(AgentEvent::ToolRunning(call("edit_deck")))]);
    assert_eq!(face(&w), Expression::Working);
    tell(
        &mut w,
        &made,
        [
            Told::Event(AgentEvent::ToolDone(ToolResult::new("1", "edit_deck", "Done"))),
            Told::Event(AgentEvent::Text("So".into())),
        ],
    );
    assert!(face(&w) == Expression::Speaking && w.mentions("  writing"));
    let asks = Asked::Confirm {
        title: "Delete it?".into(),
        detail: "For good.".into(),
        action: "Delete".into(),
        whole: String::new(),
    };
    tell(&mut w, &made, [Told::Asks { id: 1, what: asks }]);
    assert!(face(&w) == Expression::Waiting && w.mentions("  waiting on you"));
    w.click("ai:no");
    tell(&mut w, &made, [OVER]);
    assert!(face(&w) == Expression::Done && w.mentions("  done"), "{:?}", w.said());
    w.hands.wait(2_600);
    assert_eq!(face(&w), Expression::Idle);
    // Stopped it is sad, and what went wrong is a mistake or, for a limit, a loss.
    send(&mut w, "Go on");
    w.key("escape");
    assert!(face(&w) == Expression::Sad && w.mentions("  stopped"));
    w.hands.wait(2_100);
    for (why, wears) in [("The line went dead", Expression::Oops), ("A usage limit", Expression::Crying)] {
        send(&mut w, "Again");
        let problem = Some(Problem { message: why.into(), auth: false });
        tell(&mut w, &made, [Told::Over { problem, out_of_steps: false }]);
        assert!(face(&w) == wears && w.mentions("  could not finish"), "{why}");
        w.hands.wait(4_100);
        assert_eq!(face(&w), Expression::Idle);
    }
}

#[test]
fn a_minute_with_nobody_there_it_falls_asleep_and_asks_for_nothing_until_somebody_is() {
    for at in [DESK, PHONE] {
        let (mut w, _) = greeted(at);
        let from = w.hands.clock;
        w.hands.wait(50_000);
        assert_eq!(face(&w), Expression::Idle);
        w.hands.wait(20_000);
        assert!(face(&w) == Expression::Sleeping && w.says("Ai, sleeping") && w.mentions("  asleep"), "{:?}", w.said());
        let asks = |w: &Window| w.hands.shell.wakes(&w.hands.app, w.hands.clock);
        assert_eq!(asks(&w), None, "not a frame more");
        assert!(w.hands.clock > from + 60_000);
        w.hands.app.ambient.input(w.hands.clock);
        w.point((400.0, 500.0));
        assert_eq!(face(&w), Expression::Waking);
        assert!(asks(&w).is_some());
        // Another window in front: at once.
        w.hands.app.ambient.rest();
        w.hands.wait(5_000);
        assert_eq!((face(&w), asks(&w)), (Expression::Waking, None), "a face that passes is seen out, and holds");
    }
}

#[test]
fn at_most_thirty_frames_a_second_are_asked_for_and_far_fewer_while_only_a_breath_moves() {
    let mut w = alive(Window::bare(Form::Desk, (1600, 900), 1.0));
    w.settled();
    let (until, mut ticks, mut drawn_again) = (w.hands.clock + 10_000, 0, 0);
    while let Some(at) = w.hands.shell.wakes(&w.hands.app, w.hands.clock).filter(|at| *at < until) {
        w.hands.clock = w.hands.clock.max(at);
        drawn_again += usize::from(w.hands.dispatch(Input::Tick).redraw);
        ticks += 1;
    }
    assert!((60..=300).contains(&ticks), "{ticks} in ten seconds");
    assert_eq!(drawn_again, 0, "the window is painted again as it is laid out, never laid out anew");
}

#[test]
fn the_faces_of_an_open_panel_step_together_and_never_more_than_sixty_times_a_second() {
    let (mut w, _) = greeted(DESK);
    w.settled();
    let (from, mut last, mut ticks) = (w.hands.clock, None::<i64>, 0);
    while let Some(at) = w.hands.shell.wakes(&w.hands.app, w.hands.clock).filter(|at| *at < from + 10_000) {
        w.hands.clock = w.hands.clock.max(at);
        if w.hands.dispatch(Input::Tick).repaint {
            assert!(last.is_none_or(|last| w.hands.clock - last >= 16), "{last:?}, then {}", w.hands.clock);
            last = Some(w.hands.clock);
        }
        ticks += 1;
    }
    assert!((60..=630).contains(&ticks), "{ticks} in ten seconds");
}

#[test]
fn under_the_first_setup_no_face_moves_and_it_does_again_once_that_is_over() {
    let mut w = alive(Window::bare(Form::Desk, (1600, 900), 1.0));
    w.settled();
    let asks = |w: &Window| w.hands.shell.wakes(&w.hands.app, w.hands.clock);
    assert!(asks(&w).is_some());
    start::show(&mut w.hands.app, vec![StartStep::Look], 0);
    w.settled();
    assert_eq!(asks(&w), None);
    w.click("start:later");
    w.settled();
    assert!(asks(&w).is_some());
}

#[test]
fn a_page_with_no_face_on_it_asks_for_nothing() {
    let mut w = alive(Window::bare(Form::Desk, (1600, 900), 1.0));
    w.settled();
    assert!(w.hands.shell.wakes(&w.hands.app, w.hands.clock).is_some());
    w.go(PageId::Duel);
    assert!(!w.says("Ai, idle") && !w.has("ai:badge"));
    assert_eq!(w.hands.shell.wakes(&w.hands.app, w.hands.clock), None);
    w.go(PageId::Builder);
    hands::enable(&mut w.hands.app, false);
    w.hands.lay_out();
    assert!(!w.has("ai:badge"));
    assert_eq!(w.hands.shell.wakes(&w.hands.app, w.hands.clock), None);
}

/// A click on the face, and the moment in which it might have been the first of two.
fn tapped(w: &mut Window) {
    let at = w.at(FACE);
    w.point(at);
    w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    w.hands.clock += 40;
    w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
}

#[test]
fn a_hand_on_it_is_answered() {
    let (mut w, _) = greeted(DESK);
    tapped(&mut w);
    assert_eq!(face(&w), Expression::Idle, "it may be the first of two");
    w.hands.wait(320);
    assert!(face(&w) == Expression::Surprised && w.mentions("  hm?"), "{:?}", w.said());
    w.hands.wait(1_500);
    assert!(face(&w) == Expression::Idle && !w.mentions("hm?"));
    // Two together are one answer of their own.
    tapped(&mut w);
    w.hands.clock += 100;
    tapped(&mut w);
    assert_eq!(face(&w), Expression::Love);
    w.point((400.0, 500.0));
    w.hands.wait(3_000);
    assert_eq!(face(&w), Expression::Idle, "and no tap comes after");
    // Held, and held on.
    let at = w.at(FACE);
    w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    w.hands.wait(520);
    assert!(face(&w) == Expression::Surprised && w.mentions("  oh."));
    w.hands.wait(1_500);
    assert!(face(&w) == Expression::Shy && w.mentions("  you can let go now"));
    w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    w.hands.wait(3_000);
    assert_eq!(face(&w), Expression::Idle, "a hold is no tap");
    // Back and forth over it is petting.
    for step in 0..14 {
        w.hands.clock += 60;
        w.point((at.0 + if step % 2 == 0 { 14.0 } else { -14.0 }, at.1));
    }
    assert!(face(&w) == Expression::Shy && w.mentions("hello."), "{:?} {:?}", face(&w), w.said());
    // Rested on, it says so once a visit.
    w.point((400.0, 500.0));
    w.hands.wait(3_000);
    w.point(at);
    w.hands.wait(3_900);
    assert_eq!(face(&w), Expression::Idle);
    w.hands.wait(200);
    assert!(face(&w) == Expression::Shy && w.mentions("staring"));
    w.hands.wait(9_000);
    assert_eq!(face(&w), Expression::Idle);
    assert!(w.hands.shell.caption(&w.hands.app).is_some_and(|caption| format!("{caption:?}").contains("Pet")));
}

#[test]
fn a_press_that_leaves_it_or_came_from_elsewhere_is_nothing() {
    let (mut w, _) = greeted(DESK);
    let at = w.at(FACE);
    w.point(at);
    w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    w.point((at.0 - 200.0, at.1 - 200.0));
    w.point(at);
    w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    w.hands.wait(700);
    assert_eq!(face(&w), Expression::Idle);
}

#[test]
fn held_on_chessy_she_comes_out_and_says_goodbye_as_she_goes_back() {
    for at in [DESK, PHONE] {
        let (mut w, _) = greeted(at);
        chessy(&mut w);
        let on = w.at(FACE);
        if at.0.touch() {
            w.hands.finger(0, FingerPhase::Down, on);
        } else {
            w.hands.dispatch(Input::Pressed(on.0, on.1, Button::Primary, false));
        }
        let out = |w: &Window| w.hands.app.held::<Petting>().is_some_and(Petting::is_open);
        w.hands.wait(350);
        assert!(!out(&w));
        w.hands.wait(200);
        assert!(out(&w), "her room");
        if at.0.touch() {
            w.hands.finger(0, FingerPhase::Up, on);
        } else {
            w.hands.dispatch(Input::Released(on.0, on.1, Button::Primary));
        }
        assert!(out(&w), "the hand that opened it let go of nothing else");
        w.hands.clock += 500;
        w.click("chessy:bye");
        assert!(!out(&w));
        w.settled();
        let said = w.said();
        assert!(said.iter().any(|line| line.contains("  ") && line.starts_with('(')), "{said:?}");
    }
}

#[test]
fn a_command_is_the_app_s_own_and_never_a_message() {
    let (mut w, made) = greeted(DESK);
    let persona = |w: &Window| w.hands.app.settings().ai.persona.clone();
    send(&mut w, " /Chessy ");
    assert_eq!((persona(&w).as_str(), draft(&w).as_str()), ("chessy", ""));
    assert!(
        notes(&mut w, "Chessy is your assistant now. Type /ai for Ai, /takeover for her break-in"),
        "{:?}",
        w.said()
    );
    assert_eq!(w.hands.app.settings().ai.takeover, "seen", "and she does not break in by herself later");
    send(&mut w, "/chessy");
    assert!(notes(&mut w, "Chessy is already here. Type /takeover to watch her break in"), "{:?}", w.said());
    send(&mut w, "/catmode");
    assert!(w.hands.app.settings().ai.cat_mode);
    assert!(notes(&mut w, "Cat mode on: nya~ from her next answer"), "{:?}", w.said());
    send(&mut w, "/catmode");
    assert!(notes(&mut w, "Cat mode off: her next answer is plain again"), "{:?}", w.said());
    send(&mut w, "/ai");
    assert!(persona(&w) == "ai" && notes(&mut w, "Ai is back. Type /chessy for Chessy"), "{:?}", w.said());
    send(&mut w, "/catmode");
    assert!(
        notes(&mut w, "Cat mode on: it is Chessy's voice, for when she is your assistant (/chessy)"),
        "{:?}",
        w.said()
    );
    send(&mut w, "/catmode");
    assert!(notes(&mut w, "Cat mode off"), "{:?}", w.said());
    assert!(made.0.borrow().begun.is_empty(), "none of it reached a model");
    // While an answer is on its way it is not queued either; and words round it make it a message.
    send(&mut w, "Read this");
    send(&mut w, "/chessy");
    assert!(persona(&w) == "chessy" && common::ai::queued(&w).is_empty());
    send(&mut w, "what does /chessy do?");
    assert_eq!(common::ai::queued(&w), ["what does /chessy do?"]);
    send(&mut w, "/takeover");
    assert!(w.hands.app.held::<Takeovers>().is_some_and(Takeovers::is_on));
}

#[test]
fn after_the_fifth_answer_she_breaks_in_unless_something_is_asked() {
    let (mut w, made) = greeted(DESK);
    let plays = |w: &Window| w.hands.app.held::<Takeovers>().is_some_and(Takeovers::is_on);
    for answers in 1..=4 {
        send(&mut w, "Again");
        tell(&mut w, &made, [OVER]);
        assert_eq!(w.hands.app.settings().ai.uses, answers);
        w.hands.wait(2_000);
        assert!(!plays(&w), "after {answers}");
    }
    // One that failed or was stopped is no answer.
    send(&mut w, "Again");
    w.key("escape");
    assert_eq!(w.hands.app.settings().ai.uses, 4);
    send(&mut w, "Again");
    tell(&mut w, &made, [OVER]);
    w.hands.wait(1_000);
    send(&mut w, "And this?");
    w.hands.wait(2_000);
    assert!(!plays(&w), "she does not break in while it works");
    tell(&mut w, &made, [OVER]);
    w.hands.wait(1_400);
    assert!(!plays(&w), "the answer is there to read first");
    w.hands.wait(200);
    assert!(plays(&w));
}

#[test]
fn while_chessy_is_the_assistant_she_is_named_everywhere_and_never_drawn_too_small() {
    let (mut w, made) = greeted(DESK);
    chessy(&mut w);
    assert!(w.says("chessy") && w.mentions("Ask Chessy\u{2026}") && !w.says("Ai"), "{:?}", w.said());
    let r = w.hands.page.press_at(FACE).expect("her");
    assert!(((r[2] - r[0]) - 132.0).abs() < 0.5, "{r:?}");
    assert!(!w.has("ai:name"), "her name is her own");
    send(&mut w, "Hello");
    tell(&mut w, &made, [Told::Event(AgentEvent::Text("Nya".into()))]);
    let lines = w.said().iter().filter(|said| *said == "chessy").count();
    assert!(lines >= 3, "the bar, the panel's head and the reply's: {lines}");
    let (mut w, _) = window(PHONE);
    chessy(&mut w);
    w.settled();
    let bar = w.hands.page.press_at("ai:badge").expect("her line in the bar");
    assert!(bar[2] - bar[0] > 105.0 && bar[2] <= 1080.0, "{bar:?}");
}

#[test]
fn the_badge_opens_the_panel_and_a_right_click_its_brain() {
    let (mut w, _) = window(DESK);
    hands::set_open(&mut w.hands.app, false);
    w.settled();
    w.click("ai:badge");
    assert!(hands::open(&w.hands.app));
    w.click("ai:badge");
    assert!(!hands::open(&w.hands.app));
    w.right_click("ai:badge");
    assert!(w.mentions("Ai's brain"), "{:?}", w.said());
}

#[test]
fn a_copy_of_chessy_stands_beside_what_a_tool_works_on_and_leaves() {
    let mut w = alive(Window::bare(Form::Desk, (1600, 900), 1.0));
    w.settled();
    let works = |w: &mut Window, failed: bool| {
        w.hands.app.with(|host: &mut Host, _| {
            let (tool, input) = ("edit_deck".to_string(), Object::default());
            host.talk.worked.push(Worked::Began { tool, input, line: "Editing the deck".into() });
        });
        w.settled();
        let said = w.mentions("Editing the deck");
        w.hands.app.with(|host: &mut Host, _| host.talk.worked.push(Worked::Ended { summary: "2 in".into(), failed }));
        w.settled();
        said
    };
    assert!(!works(&mut w, false), "Ai has no copies");
    chessy(&mut w);
    assert!(works(&mut w, false) && w.mentions("2 in"), "{:?}", w.said());
    w.hands.wait(6_000);
    assert!(!w.mentions("2 in"));
}
