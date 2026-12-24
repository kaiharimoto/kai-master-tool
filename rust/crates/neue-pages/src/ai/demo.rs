//! "What can you do?" (`AiDemoView.kt`): a made-up conversation for each thing Ai does, played in the panel as a real one is:
//! the person's line, what Ai did as it did it, then its answer written out. No model is asked, so it costs nothing and says
//! the same every time. It asks for frames only while it writes; written out, it sleeps.

use neue_core::ai::ai_demo::{SCENES, Scene};
use neue_core::ai::text::chat_markdown;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::state::{AiState, Writing};
use super::talk::{self, Talk};
use crate::shell::{App, Drawn};

/// The box a scene scrolls in.
const SCROLL: &str = "scroll:ai:demo";
const SKIP: &str = "ai:demo:skip";
const BACK: &str = "ai:demo:back";
const NEXT: &str = "ai:demo:next";
const START: &str = "ai:demo:start";

/// Before the first line of what it did, between two, and from the last to its answer, in milliseconds.
const FIRST: i64 = 500;
const EACH: i64 = 420;
const REST: i64 = 300;
/// How many letters it writes in a millisecond: about 260 a second, quick enough to read along.
const LETTERS: f64 = 0.26;
/// The answer is followed down each time it has grown by this many letters.
const FOLLOWS: usize = 120;
/// Until the next letters, while it writes.
const FRAME: i64 = 16;

/// The demo, while it is open in the panel.
pub(super) struct Demo {
    /// The scene on show.
    at: usize,
    /// When its scene began, on the ticks' clock; none until it is first given a tick.
    begun: Option<i64>,
    /// How many lines of what Ai did are shown, and how many letters of its answer.
    lines: usize,
    shown: usize,
    /// When the next line or letters are due; none once all of it is shown.
    due: Option<i64>,
}

impl Demo {
    /// The scene `at`, from its beginning, or written out whole.
    fn new(at: usize, still: bool) -> Self {
        let scene = scene(at);
        if still {
            let shown = scene.reply.chars().count();
            return Demo { at, begun: None, lines: scene.activity.len(), shown, due: None };
        }
        Demo { at, begun: None, lines: 0, shown: 0, due: Some(i64::MIN) }
    }

    /// The scene as it is at `time`. Whether more of it shows.
    fn plays(&mut self, time: i64) -> bool {
        if self.due.is_none_or(|due| time < due) {
            return false;
        }
        let since = time - *self.begun.get_or_insert(time);
        let scene = scene(self.at);
        let did = i64::try_from(scene.activity.len()).unwrap_or(0);
        let lines = ((since - FIRST) / EACH).clamp(0, did);
        let writes = FIRST + EACH * did + REST;
        let long = scene.reply.chars().count();
        let shown = (((since - writes).max(0) as f64 * LETTERS) as usize).min(long);
        self.due = if lines < did {
            Some(time - since + FIRST + EACH * (lines + 1))
        } else if since < writes {
            Some(time - since + writes)
        } else {
            (shown < long).then_some(time + FRAME)
        };
        let lines = usize::try_from(lines).unwrap_or(0);
        let more = (lines, shown) != (self.lines, self.shown);
        (self.lines, self.shown) = (lines, shown);
        more
    }
}

fn scene(at: usize) -> &'static Scene {
    &SCENES[at.min(SCENES.len() - 1)]
}

/// The demo opened in the panel, from its first scene; a picture of it asks for a scene `still`, counted from none.
pub fn show(app: &mut App, still: Option<usize>) {
    let demo = Demo::new(still.unwrap_or(0), still.is_some());
    to_the_end(app, i32::MAX);
    app.with(|ai: &mut AiState, _| {
        ai.demo = Some(demo);
        ai.writing = None;
    });
}

impl AiState {
    /// The keys in the message box, where there is one: the demo has none.
    pub(super) fn writes(&mut self) {
        self.writing = self.demo.is_none().then_some(Writing::Box);
    }

    /// The demo come back to begins again at its first scene, as it is made anew.
    pub(super) fn demo_again(&mut self) {
        if self.demo.is_some() {
            self.demo = Some(Demo::new(0, false));
        }
    }
}

/// The scene's box scrolled `by` pixels down, or as far as it goes.
fn to_the_end(app: &mut App, by: i32) {
    app.scrolls.insert(SCROLL.to_string(), by as f32);
}

/// What the demo shows at `time`, followed down as it grows. Whether more of it shows.
pub(super) fn plays(app: &mut App, drawn: &Drawn<'_>, time: i64) -> bool {
    let (more, grew) = app.with(|ai: &mut AiState, _| {
        let Some(demo) = &mut ai.demo else { return (false, false) };
        let at = (demo.shown / FOLLOWS, demo.lines);
        (demo.plays(time), at != (demo.shown / FOLLOWS, demo.lines))
    });
    // Between two of its steps down it stays where it was drawn.
    if more && let Some((by, most)) = drawn.placed.scroll(SCROLL) {
        to_the_end(app, if grew { most } else { by });
    }
    more
}

/// When the demo next has something to show; none while it has not.
pub(super) fn due(app: &App) -> Option<i64> {
    app.held::<AiState>()?.demo.as_ref()?.due
}

/// A press on something of the demo's. Whether it was.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    let turn = |app: &mut App, by: isize| {
        app.with(|ai: &mut AiState, _| {
            let still = ai.demo.as_ref().map(|demo| demo.at.saturating_add_signed(by));
            ai.demo = still.map(|at| Demo::new(at, false));
        });
    };
    match name {
        SKIP | START => app.with(|ai: &mut AiState, _| {
            ai.demo = None;
            ai.writing = (name == START).then_some(Writing::Box);
        }),
        BACK => turn(app, -1),
        NEXT => turn(app, 1),
        _ => return false,
    }
    true
}

impl Talk<'_> {
    /// The demo in a box as tall as it is given.
    pub(super) fn demo(&self, demo: &Demo) -> Node {
        let kit = self.sheet.kit;
        let (around, between) = (kit.px(16.0), kit.px(12.0));
        let unit = kit.px(tokens().grid.unit as f32);
        let scene = scene(demo.at);
        let (last, done) = (SCENES.len() - 1, demo.shown >= scene.reply.chars().count());
        let plain = ActionStyle::default();
        let action = |words: &str, name: &str, style| kit.action(words, style).pressing(Press::new(name));
        let place = kit.label(&format!("{} of {}", demo.at + 1, SCENES.len()), true).weighted(1.0, true);
        let person =
            Node::column(unit, Bias::START, vec![kit.label("You", false), kit.words(scene.person, false, false)]);
        let mut parts = vec![
            Node::row(0, Bias::CENTER, vec![place, action("Skip", SKIP, plain)]),
            kit.nu_text(scene.title, Role::Title, kit.colors.ink, Some(2), TextAlign::Left),
            kit.words(scene.caption, false, false),
            person.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(4.0), 0, 0)]),
        ];
        parts.extend(scene.activity.iter().take(demo.lines).map(|line| self.did(line, false)));
        if demo.shown > 0 {
            let text: String = scene.reply.chars().take(demo.shown).collect();
            let blocks = self.sheet.blocks(&chat_markdown::parse(&text, !done), self.width - 2 * around);
            let who = talk::named_in(kit, &self.app.settings().ai.name, true);
            parts.push(Node::column(kit.px(8.0), Bias::START, vec![who, blocks]));
        }
        let scrolled = Node::column(between, Bias::START, parts).outside(vec![
            Modifier::Named(SCROLL.into()),
            Modifier::FillMaxWidth,
            Modifier::VerticalScrolled(kit.px(crate::builder::SCROLL_REACH), self.app.scrolled(SCROLL)),
            Modifier::Padding(around, around, around, around),
        ]);
        let mut foot = Vec::new();
        if demo.at > 0 {
            foot.push(action("Back", BACK, plain).outside(vec![kit.flush_start()]));
        }
        foot.push(Node::space().weighted(1.0, true));
        let on = ActionStyle { goes: true, ..plain };
        foot.push(if demo.at < last {
            action("Next", NEXT, ActionStyle { primary: done, ..on })
        } else {
            action("Start chatting", START, ActionStyle { primary: true, ..on })
        });
        let foot = Node::row(0, Bias::CENTER, foot)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(around, between, around, between)]);
        Node::column(0, Bias::START, vec![scrolled.weighted(1.0, true), foot]).with(Modifier::FillMaxSize)
    }
}
