//! A question before there is an app, in a window of its own: a heading, what it is about, and two answers in words. The first stands ready, and
//! is the answer of whoever closes the window. Nothing of the person's has been read yet, so it is always the light look, as the page that
//! waits is ([`crate::waiting`]).
//!
//! The system's own box is not asked: on Windows its buttons say Yes and No, or the program needs a part of the system named in its file.

use accesskit::{ActionRequest, TreeUpdate};
use neue_kit::fonts::Fonts;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, Modifier, Node, Placed, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Does, Is, What};
use neue_kit::tokens::{Look, tokens};
use neue_pages::desk::Ask;
use skia_safe::Canvas;
use skia_safe::textlayout::TextAlign;

use crate::reader::{self, Asked};

/// How large its window opens on a desk, in dp.
pub const SIZE: (f64, f64) = (560.0, 340.0);

/// The room round its words, in dp.
const PADDING: f32 = 32.0;

/// What a key does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Tab, or an arrow: the keys go to the other answer.
    Other,
    /// Enter, or the space bar: the answer the keys are on.
    Takes,
    /// Escape: the first.
    Leaves,
}

/// The question as it stands in its window.
pub struct Question {
    title: String,
    words: String,
    answers: [&'static str; 2],
    /// The answer the keys are on.
    on: usize,
    /// The one a press went down on.
    down: Option<usize>,
    placed: Option<Placed>,
}

impl Question {
    /// `words` under `title`, to which `answers` are the two answers.
    #[must_use]
    pub fn new(title: &str, words: &str, answers: [&'static str; 2]) -> Self {
        Question { title: title.to_string(), words: words.to_string(), answers, on: 0, down: None, placed: None }
    }

    /// It drawn on `canvas`, `room` its pixels and how many make a dp.
    pub fn paint(&mut self, canvas: &Canvas, fonts: &Fonts, room: ((i32, i32), f32)) {
        canvas.clear(tokens().colors(Look::Light, false).paper);
        let mut placed = self.laid(fonts, room);
        placed.paint(canvas);
        self.placed = Some(placed);
    }

    fn laid(&self, fonts: &Fonts, (size, density): ((i32, i32), f32)) -> Placed {
        let kit = Kit::new(fonts.clone(), *tokens().colors(Look::Light, false), density);
        let room = kit.px(PADDING);
        let answer = |n: usize| {
            let style = ActionStyle { primary: n == self.on, ..ActionStyle::default() };
            kit.action(self.answers[n], style).pressing(Press::new(self.answers[n]))
        };
        let mut said =
            vec![kit.nu_text(&self.title, Role::Title, kit.colors.ink, None, TextAlign::Left).is(Is::a(What::Heading))];
        said.extend(self.words.split("\n\n").map(|words| kit.words(words, false, false)));
        said.push(
            Node::row_along(0, Along::At(Bias::END), Bias::CENTER, vec![answer(1), answer(0)])
                .with(Modifier::FillMaxWidth),
        );
        let page = Node::column(kit.px(tokens().grid.line as f32), Bias::START, said)
            .with(Modifier::Padding(room, room, room, room));
        measure(&page, Constraints::fixed(size.0.max(1), size.1.max(1)))
    }

    fn at(&self, x: f32, y: f32) -> Option<usize> {
        let (press, _) = self.placed.as_ref()?.pressed(x, y)?;
        self.answers.iter().position(|answer| *answer == press.name)
    }

    /// The pointer went down at `x`, `y`.
    pub fn down(&mut self, x: f32, y: f32) {
        self.down = self.at(x, y);
        self.on = self.down.unwrap_or(self.on);
    }

    /// It came up there: which answer that is, where it is one.
    pub fn up(&mut self, x: f32, y: f32) -> Option<usize> {
        let down = self.down.take();
        self.at(x, y).filter(|at| Some(*at) == down)
    }

    /// A key: which answer that gives, where it gives one.
    pub fn key(&mut self, key: Key) -> Option<usize> {
        match key {
            Key::Other => self.on = 1 - self.on,
            Key::Takes => return Some(self.on),
            Key::Leaves => return Some(0),
        }
        None
    }

    /// The same for a screen reader, in a window called `window`; none before it was drawn.
    #[must_use]
    pub fn told(&self, window: &str) -> Option<TreeUpdate> {
        let page = self.placed.as_ref()?.said();
        let focus = reader::focused(&page, self.answers.get(self.on).copied());
        Some(reader::tree(&page, focus, window, None))
    }

    /// What a screen reader asks of it: which answer that gives, where it gives one.
    pub fn asked(&mut self, request: &ActionRequest) -> Option<usize> {
        let Asked::Of(Does::Press(name), ask) = reader::asked(&self.placed.as_ref()?.said(), request)? else {
            return None;
        };
        let n = self.answers.iter().position(|answer| *answer == name)?;
        self.on = n;
        (ask == Ask::Press).then_some(n)
    }
}

#[cfg(test)]
mod tests {
    use accesskit::{Action, NodeId, Role as Told, TreeId};
    use neue_core::files::open_there::{Here, OPENS, OpenThere, STAYS, is_still_open, stands_still};

    use super::*;

    fn question(density: f32) -> (Question, skia_safe::Surface) {
        let (id, name, run) = ("desk1234".into(), "A computer with quite a long name of its own".into(), "r".into());
        let theirs = OpenThere { id, name, run, opened: 0, renewed: 1_798_985_400_000, closed: false };
        let here = Here { now: 1_798_989_400_000, ahead: 60 };
        let mut question = Question::new(&is_still_open(&theirs), &stands_still(&theirs, here), [STAYS, OPENS]);
        let size = ((SIZE.0 * f64::from(density)) as i32, (SIZE.1 * f64::from(density)) as i32);
        let mut surface = skia_safe::surfaces::raster_n32_premul(size).expect("a surface");
        question.paint(surface.canvas(), &Fonts::new().expect("the family"), (size, density));
        (question, surface)
    }

    fn middle(question: &Question, answer: &str) -> (f32, f32) {
        let [left, top, right, bottom] = question.placed.as_ref().expect("drawn").press_at(answer).expect("there");
        (f32::midpoint(left, right), f32::midpoint(top, bottom))
    }

    /// The first answer stands ready: Enter is no, and only going to the other makes it yes.
    #[test]
    fn whoever_presses_enter_says_no() {
        let (mut question, _) = question(1.0);
        assert_eq!(question.key(Key::Takes), Some(0));
        assert_eq!(question.key(Key::Other), None);
        assert_eq!(question.key(Key::Takes), Some(1));
        assert_eq!(question.key(Key::Leaves), Some(0));
    }

    /// Each answer by the pointer, which has to come up where it went down.
    #[test]
    fn a_press_is_the_answer_it_is_on() {
        let (mut question, _) = question(1.5);
        let (stays, opens) = (middle(&question, STAYS), middle(&question, OPENS));
        for (at, answer) in [(stays, 0), (opens, 1)] {
            question.down(at.0, at.1);
            assert_eq!(question.up(at.0, at.1), Some(answer));
        }
        question.down(opens.0, opens.1);
        assert_eq!(question.up(stays.0, stays.1), None);
        question.down(1.0, 1.0);
        assert_eq!(question.up(opens.0, opens.1), None);
    }

    /// A screen reader is told all of it, and where the keys are, and presses either answer.
    #[test]
    fn a_screen_reader_hears_it_and_answers() {
        let (mut question, _) = question(1.0);
        let told = question.told("Neue").expect("drawn");
        let buttons: Vec<_> = told.nodes.iter().filter(|(_, node)| node.role() == Told::Button).collect();
        assert_eq!(buttons.len(), 2, "{told:?}");
        let id = |words: &str| buttons.iter().find(|(_, node)| node.label() == Some(words)).expect("there").0;
        assert_eq!(told.focus, id(STAYS));
        let press = |target_node: NodeId| ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node,
            data: None,
        };
        assert_eq!((question.asked(&press(id(OPENS))), question.asked(&press(id(STAYS)))), (Some(1), Some(0)));
    }

    /// Every word stands inside the window, under the largest name there is room for.
    #[test]
    fn it_stands_inside_its_window() {
        for density in [1.0, 2.0] {
            let (_, mut surface) = question(density);
            if let Ok(folder) = std::env::var("NEUE_WAITING_PICTURES") {
                let picture = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None);
                std::fs::write(format!("{folder}/question-{density}.png"), &*picture.expect("a picture"))
                    .expect("written");
            }
            let (width, height) = (surface.width(), surface.height());
            let pixels = surface.peek_pixels().expect("its pixels");
            let (paper, edge) = (pixels.get_color((0, 0)), (16.0 * density) as i32);
            for (y, x) in (0..height).flat_map(|y| (0..width).map(move |x| (y, x))) {
                let inside = x >= edge && x < width - edge && y >= edge && y < height - edge;
                assert!(inside || pixels.get_color((x, y)) == paper, "something at {x}, {y}");
            }
        }
    }
}
