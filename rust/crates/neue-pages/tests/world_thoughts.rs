//! Thoughts as a window works it: the conversation as one stream and by its words or its actions, a thought opened and folded,
//! what was made opened from its line, the end kept in view while Ai works, and the line that asks.

use neue_pages_common as common;

use std::cell::RefCell;
use std::rc::Rc;

use common::window::Window;
use neue_core::ai::chat::{AiSession, ChatTurn, MODE_CHAT, MODE_WORLD, Part, Reasoning, SESSION_JSON};
use neue_core::json;
use neue_core::kotlinx;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::world::YOU;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::shell::{App, PageId};
use neue_pages::world::{WorldAi, Worlds};

const SCROLL: &str = "scroll:world:thoughts";
const FIELD: &str = "world:field:thoughts";
const ASK: &str = "world:asks:world:field:thoughts";

/// What the assistant was asked, and whether afresh; `new` for another topic.
#[derive(Clone, Default)]
struct Heard(Rc<RefCell<Vec<String>>>);

impl WorldAi for Heard {
    fn ask(&mut self, words: &str, fresh: bool) {
        self.0.borrow_mut().push(format!("{fresh}: {words}"));
    }

    fn new_topic(&mut self) {
        self.0.borrow_mut().push("new".into());
    }
}

fn on<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    let done = w.hands.app.with(does);
    w.hands.dispatch(Input::Tick);
    w.settled();
    done
}

fn over(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::bare(form, size, density);
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (0, false));
    w.go(PageId::World);
    on(&mut w, |x, app| {
        x.create(app, "Sums", None, YOU);
        x.write(app, "sums.js", "print(1)\n", YOU).expect("written");
        x.show_file(None);
        x.desk.open(&BuiltInApp::Thoughts.app());
        let at = x.now();
        x.desk.apply(&DeskOp::ToggleMaximise { app: BuiltInApp::Thoughts.id().into(), at });
    });
    w
}

fn desk() -> Window {
    over(Form::Desk, (1366, 768), 1.0)
}

fn turns(text: &str) -> Vec<ChatTurn> {
    kotlinx::decode(text, &SESSION_JSON).expect("turns")
}

/// A conversation called `id` of `turns`, about the World.
fn talks(w: &mut Window, id: &str, turns: Vec<ChatTurn>) {
    on(w, |x, _| {
        let text = json::parse(&format!("{{\"id\":\"{id}\",\"mode\":\"{MODE_WORLD}\"}}")).expect("json");
        let mut session: AiSession = kotlinx::from_tree(&text, &SESSION_JSON).expect("a session");
        session.turns = turns;
        x.talk.session = Some(session);
    });
}

/// One of everything it does, the last two with nowhere to go.
fn all_it_does() -> Vec<ChatTurn> {
    let calls = [
        ("a", "world_write", r#"{"path":"sums.js"}"#, "Wrote sums.js", false),
        ("b", "world_run", "{}", "", false),
        ("c", "world_show", r#"{"id":"b1"}"#, "Pinned a page", false),
        ("d", "world_app", r#"{"slug":"dice"}"#, "Made Dice", false),
        ("e", "world_open", r#"{"address":"world:notes"}"#, "Opened its notes", false),
        ("f", "world_state", "{}", "Looked round", false),
        ("g", "world_read", "{}", "No such file", true),
    ];
    let uses = calls
        .map(|(id, name, input, ..)| format!(r#"{{"type":"tool_use","id":"{id}","name":"{name}","input":{input}}}"#));
    let results = calls.map(|(id, name, _, said, bad)| {
        format!(
            r#"{{"type":"tool_result","id":"{id}","name":"{name}","content":"x","isError":{bad},"summary":"{said}"}}"#
        )
    });
    turns(&format!(
        r#"[{{"role":"USER","parts":[{{"type":"context","text":"unseen by anyone"}},{{"type":"text","text":"How often?"}}]}},
        {{"role":"ASSISTANT","parts":[{{"type":"reasoning","text":"First line.\n\nSecond line.\nThird line."}},
          {{"type":"text","text":"Counting."}},{}]}},
        {{"role":"USER","parts":[{}]}},
        {{"role":"ASSISTANT","parts":[{{"type":"text","text":"One in *two*."}}]}}]"#,
        uses.join(","),
        results.join(",")
    ))
}

/// How often Ai is named in the window of Thoughts: once by the line that asks, whose face is called so, and twice by each
/// reply, whose face and name stand over it.
fn named(w: &Window) -> usize {
    let r = w.hands.page.targets("world:body:thoughts")[0].1;
    let inside = |at: [f32; 4]| r[0] <= at[0] && at[2] <= r[2] && r[1] <= at[1] && at[3] <= r[3] && at[0] < at[2];
    w.hands.page.readings().iter().filter(|said| said.value == "Ai" && inside(said.exact)).count()
}

#[test]
fn the_stream_is_all_of_it_or_its_words_or_its_actions() {
    let mut w = desk();
    assert!(w.mentions("Nothing yet. Ask Ai below") && !w.says("New topic"), "{:?}", w.said());
    talks(&mut w, "one", all_it_does());
    for said in
        ["How often?", "Counting.", "One in two.", "How it thought", "First line.\nSecond line.", "Looked round"]
    {
        assert!(w.says(said), "{said}: {:?}", w.said());
    }
    assert_eq!(named(&w), 1 + 2 * 2, "both replies");
    assert!(w.says("Wrote sums.js \u{2192}") && w.says("world run \u{2192}"), "{:?}", w.said());
    assert!(w.says("No such file") && !w.mentions("unseen by anyone"));
    w.click("world:thought:filter:1");
    assert!(w.says("Counting.") && !w.says("How it thought") && !w.says("Looked round"));
    w.click("world:thought:filter:2");
    assert!(!w.says("Counting.") && !w.says("How often?") && w.says("Looked round"));
    talks(&mut w, "one", vec![ChatTurn::user("Only a question", None, 0, Vec::new())]);
    assert!(w.says("Nothing to show under Actions."));

    // A chat about something else is not the World's.
    on(&mut w, |x, _| x.talk.session.as_mut().expect("one").mode = MODE_CHAT.into());
    assert!(w.mentions("Nothing yet. Ask Ai below") && !w.says("New topic"));
}

#[test]
fn a_thought_is_opened_and_folded_and_stays_so_in_its_conversation() {
    let mut w = desk();
    talks(&mut w, "one", all_it_does());
    let whole = "First line.\n\nSecond line.\nThird line.";
    w.click("world:thought:fold:1");
    assert!(w.says(whole), "{:?}", w.said());
    w.click("world:thought:filter:1");
    w.click("world:thought:filter:0");
    assert!(w.says(whole));
    w.click("world:thought:fold:1");
    assert!(!w.says(whole) && w.says("First line.\nSecond line."));
    w.click("world:thought:fold:1");
    talks(&mut w, "two", all_it_does());
    assert!(!w.says(whole), "another conversation is read afresh");
    // As the settings have it.
    w.hands.app.update_settings(|s| s.ai.show_reasoning = "open".into());
    w.settled();
    assert!(w.says(whole));
    w.hands.app.update_settings(|s| s.ai.show_reasoning = "hidden".into());
    w.settled();
    assert!(!w.mentions("First line.") && !w.says("How it thought"));
}

#[test]
fn what_it_made_opens_from_its_line() {
    let mut w = desk();
    let front = |w: &mut Window| on(w, |x, _| x.desk.desk.front.clone()).unwrap_or_default();
    let back = |w: &mut Window| on(w, |x, _| x.desk.open(&BuiltInApp::Thoughts.app()));
    talks(&mut w, "one", all_it_does());
    w.click("world:thought:go:3:a");
    assert_eq!(front(&mut w), "editor");
    assert_eq!(on(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("sums.js"));
    for (line, app) in [("4:b", "terminal"), ("5:c", "browser"), ("7:e", "browser"), ("6:d", "app:dice")] {
        back(&mut w);
        w.click(&format!("world:thought:go:{line}"));
        assert_eq!(front(&mut w), app, "{line}");
    }
    back(&mut w);
    assert!(!w.has("world:thought:go:8:f") && !w.has("world:thought:go:9:g"), "these go nowhere");
}

#[test]
fn its_end_is_kept_in_view_only_while_the_reader_is_there() {
    let mut w = desk();
    let long =
        |n: usize| (0..n).map(|i| ChatTurn::assistant(&format!("Said {i}, and more of it."), 0)).collect::<Vec<_>>();
    talks(&mut w, "one", long(10));
    let at = |w: &Window| w.hands.page.scroll(SCROLL).expect("the stream");
    let grow = |w: &mut Window, n: usize| on(w, |x, _| x.talk.session.as_mut().expect("one").turns = long(n));
    grow(&mut w, 30);
    let (y, most) = at(&w);
    assert!(most > 0 && y == most, "{y} of {most}");
    grow(&mut w, 40);
    assert_eq!(at(&w).0, at(&w).1);
    // Read further up, it is left where it is.
    w.hands.app.scrolls.insert(SCROLL.into(), 100.0);
    w.hands.dispatch(Input::Tick);
    grow(&mut w, 50);
    assert_eq!(at(&w).0, 100);
    // Back at the end, it keeps up again, and with what is on its way.
    let end = at(&w).1 as f32;
    w.hands.app.scrolls.insert(SCROLL.into(), end);
    w.hands.dispatch(Input::Tick);
    on(&mut w, |x, _| (x.talk.running, x.talk.streaming) = (true, "word ".repeat(400)));
    assert_eq!(at(&w).0, at(&w).1);
    let before = at(&w).1;
    on(&mut w, |x, _| x.talk.streaming.push_str(&"word ".repeat(400)));
    assert!(at(&w).1 > before && at(&w).0 == at(&w).1, "{before}: {:?}", at(&w));
}

#[test]
fn what_is_on_its_way_is_there_as_it_comes_and_a_thought_read_so_stays_open() {
    let mut w = desk();
    talks(&mut w, "one", vec![ChatTurn::user("How often?", None, 0, Vec::new())]);
    assert!(w.says("New topic"));
    let thought = "One.\nTwo.\nThree.\nFour.";
    on(&mut w, |x, _| {
        x.talk.running = true;
        x.talk.reasoning = thought.into();
        x.talk.activity = vec![("Read its notes".into(), false)];
        x.talk.streaming = "So far".into();
    });
    assert!(!w.says("New topic"), "not while it works");
    for said in ["Thinking", thought, "Read its notes", "So far"] {
        assert!(w.says(said), "{said}: {:?}", w.said());
    }
    w.click("world:thought:filter:2");
    assert!(w.says("Read its notes") && !w.says("So far") && !w.says("Thinking"));
    w.click("world:thought:filter:1");
    assert!(!w.says("Read its notes") && w.says("So far") && w.says("Thinking"));
    w.click("world:thought:filter:0");
    // Kept, the thought that was read as it came is open still.
    on(&mut w, |x, _| {
        x.talk.running = false;
        let part = Part::Reasoning(Reasoning { text: thought.into() });
        let mut turn = ChatTurn::assistant("Half.", 0);
        turn.parts.insert(0, part);
        x.talk.session.as_mut().expect("one").turns.push(turn);
        (x.talk.reasoning, x.talk.streaming) = (String::new(), String::new());
        x.talk.activity.clear();
    });
    assert!(w.says("How it thought") && w.says(thought) && !w.says("So far"), "{:?}", w.said());
    // Folded while it comes, it is folded.
    on(&mut w, |x, _| (x.talk.running, x.talk.reasoning) = (true, "Five.\nSix.\nSeven.".into()));
    w.click("world:thought:fold:live");
    assert!(w.says("Five.\nSix."), "{:?}", w.said());
}

#[test]
fn a_question_goes_to_whoever_answers_and_stays_in_its_line_with_nobody() {
    let mut w = desk();
    assert_eq!(w.why_not(ASK).as_deref(), Some("Type a question first"));
    w.click(FIELD);
    w.typed("  how often?  ");
    w.key("enter");
    assert!(w.mentions("how often?") && w.hands.app.notes.said().is_some(), "nobody is here: {:?}", w.said());
    let heard = Heard::default();
    let who = heard.clone();
    on(&mut w, |x, _| x.ai = Some(Box::new(who)));
    w.click(ASK);
    assert!(!w.mentions("how often?"), "it was asked: {:?}", w.said());
    let said = "In Ai World, in the world \u{201c}Sums\u{201d}: how often?";
    assert_eq!(heard.0.borrow_mut().split_off(0), [format!("true: {said}")]);
    // In a conversation under way it goes on; in one at work, or about something else, it is another.
    talks(&mut w, "one", all_it_does());
    let ask = |w: &mut Window| {
        w.click(FIELD);
        w.typed("how often?");
        w.key("enter");
        heard.0.borrow_mut().split_off(0)
    };
    assert_eq!(ask(&mut w), [format!("false: {said}")]);
    on(&mut w, |x, _| x.talk.running = true);
    assert_eq!(ask(&mut w), [format!("true: {said}")]);
    on(&mut w, |x, _| x.talk.running = false);
    w.click("world:thought:new");
    assert_eq!(heard.0.borrow_mut().split_off(0), ["new"]);
    show_again(&mut w);
    assert_eq!(heard.0.borrow().len(), 0);
}

/// Thoughts put away and brought back is as it opens.
fn show_again(w: &mut Window) {
    w.click(FIELD);
    w.typed("half a");
    w.click("world:thought:filter:2");
    on(w, |x, _| x.desk.close(BuiltInApp::Thoughts.id()));
    on(w, |x, _| x.desk.open(&BuiltInApp::Thoughts.app()));
    assert!(!w.mentions("half a") && w.says("Counting."), "{:?}", w.said());
}

#[test]
fn a_suggestion_is_asked_afresh_and_read_in_thoughts() {
    let mut w = desk();
    let heard = Heard::default();
    let who = heard.clone();
    on(&mut w, |x, _| {
        x.ai = Some(Box::new(who));
        x.desk.close(BuiltInApp::Thoughts.id());
    });
    talks(&mut w, "one", all_it_does());
    on(&mut w, |x, app| x.create(app, "Empty", None, YOU));
    w.click("world:suggest:0");
    assert!(heard.0.borrow()[0].starts_with("true: In Ai World"), "{:?}", heard.0.borrow());
    assert_eq!(on(&mut w, |x, _| x.desk.desk.front.clone()).as_deref(), Some("thoughts"));
}

#[test]
fn with_ai_off_it_says_so_and_on_a_phone_all_of_it_fits() {
    let mut w = over(Form::Phone { tall: true }, (1080, 2400), 2.625);
    talks(&mut w, "one", all_it_does());
    for name in ["world:thought:filter:2", "world:thought:new", FIELD, ASK] {
        let [left, _, right, _] = w.hands.page.press_at(name).expect("pressed");
        assert!(left >= 0.0 && right <= 1080.0, "{name}: {left} to {right}");
    }
    let [_, top, _, foot] = w.hands.page.press_at("world:thought:fold:1").expect("pressed");
    assert!(foot - top >= 32.0 * 2.625, "a finger's line");
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.settled();
    let off = "Ai is off. Turn it on in Settings \u{203a} Assistant \u{203a} Connections to watch it think here.";
    assert!(w.says(off) && !w.mentions("Counting."));
}

#[test]
fn every_part_says_what_it_does() {
    let mut w = desk();
    talks(&mut w, "one", all_it_does());
    assert_eq!(
        w.does("world:thought:"),
        [
            "filter:0",
            "filter:1",
            "filter:2",
            "new",
            "fold:1 | Read",
            "go:3:a | Open",
            "go:4:b | Open",
            "go:5:c | Open",
            "go:6:d | Open",
            "go:7:e | Open"
        ]
    );
}

#[test]
fn what_failed_is_in_ink_and_what_was_sent_the_while_is_read_with_it() {
    let mut w = desk();
    let said = turns(
        r#"[{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"a","name":"world_tool","input":{}},
          {"type":"tool_use","id":"b","name":"world_read","input":{"path":"sums.js"}}]},
        {"role":"USER","parts":[{"type":"tool_result","id":"a","name":"world_tool","content":"x","isError":true,"summary":"It would not run"},
          {"type":"tool_result","id":"b","name":"world_read","content":"x","summary":"Read sums.js","queued":["And the kiln?"]}]},
        {"role":"USER","parts":[{"type":"context","text":"unseen"}]},
        {"role":"ASSISTANT","parts":[{"type":"text","text":"  "}]}]"#,
    );
    talks(&mut w, "one", said);
    let darkest = |name: &str| w.darkest_of(w.hands.page.press_at(name).expect("a line").map(|v| v as i32));
    let (failed, did) = (darkest("world:thought:go:0:a"), darkest("world:thought:go:1:b"));
    assert!(w.says("It would not run \u{2192}") && w.says("Read sums.js \u{2192}"));
    assert!(failed < 20 && did > 60, "{failed} and {did}");
    assert_eq!(w.said().iter().filter(|s| *s == "And the kiln?").count(), 1, "{:?}", w.said());
    assert_eq!(w.said().iter().filter(|s| *s == "You").count(), 1);
    assert_eq!(named(&w), 1, "nothing it said");
    w.click("world:thought:go:0:a");
    assert_eq!(on(&mut w, |x, _| x.desk.desk.front.clone()).as_deref(), Some("terminal"));
    // What was being written is saved before a file of its takes the Editor.
    on(&mut w, |x, app| {
        x.write(app, "notes.md", "one", YOU).expect("written");
        x.show_file(Some("notes.md".into()));
        x.person_edited("two".into());
        x.desk.open(&BuiltInApp::Thoughts.app());
    });
    w.click("world:thought:go:1:b");
    assert_eq!(on(&mut w, |x, _| x.peek("notes.md")).as_deref(), Some("two"));
}

#[test]
fn ai_at_work_on_something_else_is_not_at_work_here() {
    let mut w = desk();
    talks(&mut w, "one", all_it_does());
    on(&mut w, |x, _| {
        x.talk.session.as_mut().expect("one").mode = MODE_CHAT.into();
        (x.talk.running, x.talk.reasoning, x.talk.streaming) = (true, "Elsewhere.".into(), "Not here".into());
        x.talk.activity = vec![("Did a thing".into(), false)];
    });
    assert!(!w.says("Elsewhere.") && !w.says("Not here") && !w.says("Did a thing"), "{:?}", w.said());
    // Back here, the first of it to come is all there is, and under a filter nothing is left of it.
    on(&mut w, |x, _| {
        let session = x.talk.session.as_mut().expect("one");
        (session.mode, session.turns) = (MODE_WORLD.into(), Vec::new());
        x.talk.activity.clear();
    });
    assert!(w.says("Elsewhere.") && w.says("Not here") && !w.mentions("Nothing"));
    w.click("world:thought:filter:2");
    assert!(!w.says("Elsewhere.") && !w.says("Not here") && !w.mentions("Nothing to show"), "{:?}", w.said());
}

#[test]
fn the_line_at_its_foot_is_worked_as_every_field_is() {
    let mut w = over(Form::Desk, (1366, 768), 1.0);
    w.works_as_a_field("world:field:thoughts");
}
