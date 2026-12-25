//! `world_app` where Kotlin's own answers (`fixtures/tools/world.json`) do not go: the person is writing, two calls come at once,
//! and the one who asked no longer waits.

use neue_pages_common as common;

use std::time::Duration;

use common::window::Window;
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::json::{Element, Object};
use neue_core::world::world::YOU;
use neue_pages::builder::Form;
use neue_pages::shell::{App, PageId};
use neue_pages::tools::{Caller, Host, Waiting};
use neue_pages::world::Worlds;

const TALLY: &str = "function init() { return { n: 0 }; }
function view(s) { return ui.stat({ value: String(s.n), label: 'Count' }); }
function on(s, e) { s.n = s.n + Number(e.value); return s; }";

fn on<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    w.hands.app.with(does)
}

fn asks(w: &mut Window, input: &[(&str, &str)]) -> Waiting {
    let mut o = Object::default();
    for (key, value) in input {
        let value = if *key == "value" { Element::literal(*value) } else { Element::string(*value) };
        o.put(*key, value);
    }
    let (extra, extra_from) = (None, String::new());
    let call = ToolUse { id: "call".into(), name: "world_app".into(), input: o, extra, extra_from };
    w.hands.app.with(|h: &mut Host, _| h.calls()).ask(call, Caller::default)
}

fn answer(w: &mut Window, waiting: &Waiting) -> ToolResult {
    for _ in 0..20_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("it never came back")
}

fn window(typing: i32) -> Window {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (typing, false));
    on(&mut w, |x, app| x.create(app, "Apps", None, YOU));
    w
}

fn made(w: &mut Window) {
    let made = asks(w, &[("action", "make"), ("slug", "tally"), ("code", TALLY)]);
    let said = answer(w, &made);
    assert!(!said.is_error && said.content.contains("stat: 0"), "{}", said.content);
}

#[test]
fn an_app_is_made_without_a_letter_of_the_person_s_being_lost() {
    let mut w = window(0);
    on(&mut w, |x, app| {
        x.write(app, "lab/mine.js", "// mine", YOU).expect("written");
        x.show_file(Some("lab/mine.js".into()));
        (x.editor_text, x.edited) = ("// mine, and more".into(), true);
    });
    made(&mut w);
    on(&mut w, |x, _| {
        assert_eq!((x.editor_path.as_deref(), x.editor_text.as_str()), (Some("lab/mine.js"), "// mine, and more"));
        assert!(x.edited);
    });
}

#[test]
fn its_code_is_typed_out_for_whoever_watches_and_the_editor_owes_nothing_after() {
    let mut w = window(60);
    w.go(PageId::World);
    let making = asks(&mut w, &[("action", "make"), ("slug", "tally"), ("code", TALLY)]);
    let mut seen = 0;
    for _ in 0..20_000 {
        w.settled();
        let here = on(&mut w, |x, _| (x.is_typing(), x.editor_text.len()));
        if here.0 && here.1 > 0 && here.1 < TALLY.len() {
            seen += 1;
            assert!(on(&mut w, |x, _| x.desk.apps.is_empty()), "nothing is made before it was tried");
            on(&mut w, Worlds::skip);
        }
        if let Some(said) = making.now() {
            assert!(!said.is_error, "{}", said.content);
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(seen > 0, "it was never seen on its way");
    on(&mut w, |x, _| assert!(!x.edited && x.editor_path.as_deref() == Some("apps/tally/main.js")));
}

#[test]
fn two_presses_at_once_are_each_answered_with_their_own_screen() {
    let mut w = window(0);
    made(&mut w);
    let press = [("action", "press"), ("slug", "tally"), ("id", "add")];
    let ones = asks(&mut w, &[&press[..], &[("value", "1")]].concat());
    let tens = asks(&mut w, &[&press[..], &[("value", "10")]].concat());
    let (ones, tens) = (answer(&mut w, &ones), answer(&mut w, &tens));
    assert!(ones.content.contains("stat: 1 "), "{}", ones.content);
    assert!(tens.content.contains("stat: 11 "), "{}", tens.content);
}
