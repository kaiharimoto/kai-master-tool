//! The right-hand panel's parts, each with what it does beside it: a part's name over what it holds, a switch, a number that
//! steps, a field, a colour. The panel is written as what it says and what each thing changes; how it is drawn, and which press
//! is whose, is here.

use std::rc::Rc;

use neue_core::kotlin;
use neue_core::model::card::Card;
use neue_core::present::edit::editor_edits;
use neue_core::present::present_model::{style_line, style_name};
use neue_core::present::themes::{self, Theme};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::colour;
use super::new;
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::parts::{self, Writing};
use crate::present::holder::Presentations;
use crate::present::paint::{looks, shapes};
use crate::present::stand;
use crate::shell::{App, Drawn, Menu, Row};

/// What each thing of the panel is called: this and its place among them.
pub(super) const PROP: &str = "present:prop:";
/// The same in a dialog.
pub(super) const ASKED: &str = "present:asked:";

/// What a press does.
pub(super) type Deed = Rc<dyn Fn(&mut App)>;
/// What words typed do.
type Put = Rc<dyn Fn(&mut App, &str)>;
/// What an amount dragged to does.
type Slide = Rc<dyn Fn(&mut App, f32)>;
/// What a colour chosen does; none is no colour.
pub(super) type Dye = Rc<dyn Fn(&mut App, Option<&str>)>;

/// One of several, by its words.
pub(super) struct Choice {
    pub label: String,
    pub chosen: bool,
    pub deed: Deed,
}

/// What a thing of the panel does.
enum Act {
    Do(Deed),
    /// Its other values, in a menu.
    Choose(Vec<Choice>),
    /// Words typed: what they are, whether of several lines, and whether they are read only once they are let go of.
    Write(String, bool, Put, bool),
    /// An amount under a drag: what it is, how much there is from end to end, and the amount put.
    Slide(f32, f32, Slide),
    /// A colour, `none` where it may have none.
    Dye {
        value: Option<String>,
        none: bool,
        dye: Dye,
    },
}

/// How a thing said is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Voice {
    Plain,
    /// On one line, cut short with an ellipsis.
    Line,
    Label,
    Medium,
    /// The same on one line.
    Name,
    Quiet,
    Title,
}

/// A word to press.
pub(super) struct Word {
    label: String,
    style: ActionStyle,
    /// A word that stays on, on a line of them.
    bar: bool,
    glyph: bool,
    caption: Option<String>,
    off: Option<&'static str>,
    /// What it is called to whoever hears it, where others say the same.
    called: Option<String>,
    act: usize,
}

/// How wide a thing on a line is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Wide {
    /// So many dp.
    Of(f32),
    /// As it asks.
    Own,
    /// A share of what is left.
    Rest,
}

/// Why an amount is neither less nor more than it is (`Amount`).
pub(super) const AT_THE_LEAST: &str = "At the least";
pub(super) const AT_THE_MOST: &str = "At the most";

/// What is drawn in a room so many pixels wide.
type Drawing = Rc<dyn Fn(&Kit, &App, i32) -> Node>;

/// One line or block of a part.
pub(super) enum Hold {
    /// Something of the page's own.
    Drawn(Drawing),
    Say(String, Voice),
    Flow(Vec<Word>),
    /// Every option in view, by its act.
    One(Vec<(String, bool, usize)>),
    Menu {
        name: String,
        value: String,
        act: usize,
    },
    /// Side by side, alike in width.
    Beside(Vec<Hold>),
    /// Side by side, each so many dp wide, as wide as it is, or sharing what is left.
    Along(Vec<(Hold, Wide)>),
    /// Cards to press with their names under them, those chosen whole with their mark before it.
    Gallery(Vec<(Card, Option<String>, usize)>),
    /// Words so many dp wide, then what they name.
    Named(String, f32, Box<Hold>),
    Switch {
        name: String,
        help: Option<String>,
        on: bool,
        act: usize,
    },
    Toggle {
        name: String,
        on: bool,
        act: usize,
    },
    Step {
        name: String,
        shown: String,
        ends: (bool, bool),
        acts: (usize, usize, usize),
    },
    Field {
        label: Option<String>,
        /// What whoever hears it is told it is, where the label stands over the part it is in.
        called: Option<String>,
        text: String,
        placeholder: String,
        lines: bool,
        act: usize,
    },
    Number {
        label: &'static str,
        text: String,
        act: usize,
    },
    Colour {
        value: Option<String>,
        /// What it is called to whoever hears it, where two stand in one part.
        called: Option<String>,
        act: usize,
    },
    Themes(Vec<(&'static Theme, bool, usize)>),
    Styles(Vec<(&'static str, bool, usize)>),
    Cards(Vec<(Card, bool, usize)>),
    /// A picture of the presentation's, as a card's is.
    Picture {
        name: String,
        label: String,
    },
    /// A line: what stands before it and how wide, its words, and what stands after them.
    Line {
        before: Option<(String, f32)>,
        words: String,
        medium: bool,
        act: Option<usize>,
        /// Which of how many it is, in a list whose lines may say the same.
        place: Option<(usize, usize)>,
        after: Vec<Word>,
        tail: Option<&'static str>,
    },
}

impl Hold {
    /// A field or a colour, called `name` to whoever hears it.
    pub(super) fn told(mut self, name: &str) -> Self {
        if let Hold::Field { called, .. } | Hold::Colour { called, .. } = &mut self {
            *called = Some(name.to_string());
        }
        self
    }

    /// The same, with `whose` it is after every word of it that is pressed or written in, to whoever hears them: one row of several alike.
    pub(super) fn of(mut self, whose: &str) -> Self {
        let by = |own: &str| Some(format!("{own}, {whose}"));
        match &mut self {
            Hold::Field { label, called, .. } => *called = by(label.as_deref().unwrap_or_default()),
            Hold::Flow(words) => words.iter_mut().for_each(|word| word.called = by(&word.label)),
            Hold::Along(holds) => {
                *holds = std::mem::take(holds).into_iter().map(|(hold, wide)| (hold.of(whose), wide)).collect();
            }
            _ => {}
        }
        self
    }
}

/// A part: its name, what it is for, and what it holds.
pub(super) struct Part {
    name: Option<String>,
    hint: Option<String>,
    holds: Vec<Hold>,
}

/// The panel's content, or a dialog's.
#[derive(Default)]
pub(super) struct Form {
    pub parts: Vec<Part>,
    acts: Vec<Act>,
    /// The parts from this one stand under what is beside the form.
    beneath: Option<usize>,
}

fn action(label: &str, style: ActionStyle, act: usize) -> Word {
    Word { label: label.to_string(), style, bar: false, glyph: false, caption: None, off: None, called: None, act }
}

impl Word {
    /// It asks before it acts.
    pub(super) fn opens(mut self) -> Self {
        self.style.opens = true;
        self
    }

    /// The one to press.
    pub(super) fn first(mut self, first: bool) -> Self {
        self.style.primary = first;
        self
    }

    /// It cannot be pressed while there is a reason.
    pub(super) fn unless(mut self, off: Option<&'static str>) -> Self {
        (self.style.disabled, self.off) = (off.is_some(), off);
        self
    }

    pub(super) fn caption(mut self, words: &str) -> Self {
        self.caption = Some(words.to_string());
        self
    }

    /// A word that stays on: some for whether it is.
    pub(super) fn on(mut self, on: bool) -> Self {
        self.style.toggled = Some(on);
        self
    }

    /// One of a line of switches.
    pub(super) fn bar(mut self, on: bool) -> Self {
        self.bar = true;
        self.on(on)
    }

    pub(super) fn goes(mut self) -> Self {
        self.style.goes = true;
        self
    }
}

/// `Amount`: less, what it is now over at least 40 dp, and more, read together as `name`. The figure is dragged across, as the
/// press called `slides`.
pub(super) fn amount(kit: &Kit, name: &str, (shown, slides): (&str, &str), [less, more]: [Node; 2]) -> Node {
    let value = Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.words_line(shown, false, TextAlign::Center)]);
    let slides = Press::new(slides).caption(name).handed();
    let value = value.outside(vec![
        Modifier::WidthIn(kit.px(40.0), INFINITY),
        Modifier::HeightIn(kit.line(), INFINITY),
        Modifier::Press(slides),
    ]);
    Node::row(0, Bias::CENTER, vec![less, value, more]).outside(vec![Modifier::Describes(name.to_string())])
}

/// The place a name says, whichever of the two it is of.
fn placed(name: &str) -> Option<usize> {
    let at = name.strip_prefix(PROP).or_else(|| name.strip_prefix(ASKED))?;
    // One over another says which it is before the place.
    at.rsplit_once(':').map_or(at, |(_, at)| at).parse().ok()
}

impl Form {
    fn act(&mut self, act: Act) -> usize {
        self.acts.push(act);
        self.acts.len() - 1
    }

    fn does(&mut self, deed: impl Fn(&mut App) + 'static) -> usize {
        self.act(Act::Do(Rc::new(deed)))
    }

    /// A part called `name`, `hint` in quiet after it.
    pub(super) fn part(&mut self, name: &str, hint: Option<&str>, holds: Vec<Hold>) {
        let name = Some(name.to_string());
        self.parts.push(Part { name, hint: hint.map(str::to_string), holds });
    }

    /// Something of its own, with no name over it.
    pub(super) fn alone(&mut self, holds: Vec<Hold>) {
        self.parts.push(Part { name: None, hint: None, holds });
    }

    /// Each of `holds` on its own, a line from the next.
    pub(super) fn apart(&mut self, holds: impl IntoIterator<Item = Hold>) {
        holds.into_iter().for_each(|hold| self.alone(vec![hold]));
    }

    pub(super) fn word(&mut self, label: &str, deed: impl Fn(&mut App) + 'static) -> Word {
        let act = self.does(deed);
        action(label, ActionStyle::default(), act)
    }

    /// What comes after stands under what is beside the form, not in it.
    pub(super) fn beneath(&mut self) {
        self.beneath = Some(self.parts.len());
    }

    /// The form's own parts.
    fn own(&self) -> &[Part] {
        &self.parts[..self.beneath.unwrap_or(self.parts.len())]
    }

    /// Those under what is beside it.
    pub(super) fn under(&self) -> &[Part] {
        &self.parts[self.beneath.unwrap_or(self.parts.len())..]
    }

    /// A glyph to press, called `label`.
    pub(super) fn glyph(&mut self, glyph: &str, label: &str, deed: impl Fn(&mut App) + 'static) -> Word {
        Word { glyph: true, ..self.word(glyph, deed).caption(label) }
    }

    pub(super) fn one(&mut self, options: Vec<Choice>) -> Hold {
        let each = options.into_iter().map(|o| (o.label, o.chosen, self.act(Act::Do(o.deed))));
        Hold::One(each.collect())
    }

    /// The value chosen and the rest a press away, called `name` to a screen reader.
    pub(super) fn menu(&mut self, name: &str, options: Vec<Choice>) -> Hold {
        let value = options.iter().find(|o| o.chosen).map(|o| o.label.clone()).unwrap_or_default();
        self.valued(name, value, options)
    }

    /// The same, where what is in force may be none of them.
    pub(super) fn valued(&mut self, name: &str, value: String, options: Vec<Choice>) -> Hold {
        Hold::Menu { name: name.to_string(), value, act: self.act(Act::Choose(options)) }
    }

    pub(super) fn switch(
        &mut self,
        name: &str,
        help: Option<&str>,
        on: bool,
        put: impl Fn(&mut App, bool) + 'static,
    ) -> Hold {
        let act = self.does(move |app| put(app, !on));
        Hold::Switch { name: name.to_string(), help: help.map(str::to_string), on, act }
    }

    /// A switch whose name is its part's.
    pub(super) fn toggle(&mut self, name: &str, on: bool, put: impl Fn(&mut App, bool) + 'static) -> Hold {
        let act = self.does(move |app| put(app, !on));
        Hold::Toggle { name: name.to_string(), on, act }
    }

    /// A number between two ends, a `step` at a press.
    pub(super) fn step(
        &mut self,
        name: &str,
        (value, (least, most), step): (f32, (f32, f32), f32),
        shown: String,
        put: impl Fn(&mut App, f32) + 'static,
    ) -> Hold {
        let put = Rc::new(put);
        // On the steps between the ends (`Amount`): so many of them, each an equal share of the way, whatever `step` came to.
        let span = most - least;
        let step = span / (span / step).round().max(1.0);
        let snap = move |to: f32| least + ((to.clamp(least, most) - least) / step).round_ties_even() * step;
        let (less, more) = (snap(value - step), snap(value + step));
        let (down, up) = (Rc::clone(&put), Rc::clone(&put));
        let acts = (self.does(move |app| down(app, less)), self.does(move |app| up(app, more)));
        let slides = self.act(Act::Slide(value, span, Rc::new(move |app: &mut App, to| put(app, snap(to)))));
        let acts = (acts.0, acts.1, slides);
        Hold::Step { name: name.to_string(), shown, ends: (value <= least, value >= most), acts }
    }

    pub(super) fn field(
        &mut self,
        label: Option<&str>,
        text: &str,
        placeholder: &str,
        put: impl Fn(&mut App, &str) + 'static,
    ) -> Hold {
        let act = self.act(Act::Write(text.to_string(), false, Rc::new(put), false));
        Hold::Field {
            label: label.map(str::to_string),
            called: None,
            text: text.to_string(),
            placeholder: placeholder.to_string(),
            lines: false,
            act,
        }
    }

    pub(super) fn notes(&mut self, text: &str, placeholder: &str, put: impl Fn(&mut App, &str) + 'static) -> Hold {
        let act = self.act(Act::Write(text.to_string(), true, Rc::new(put), false));
        Hold::Field {
            label: None,
            called: None,
            text: text.to_string(),
            placeholder: placeholder.to_string(),
            lines: true,
            act,
        }
    }

    /// A number typed (`NumberField`): read once, when it is let go of, and held at `least` or over it. Read as it is typed, 500
    /// was 12 at its first figure.
    pub(super) fn number(
        &mut self,
        label: &'static str,
        value: f32,
        least: f32,
        put: impl Fn(&mut App, f32) + 'static,
    ) -> Hold {
        let text = shown(value);
        let read = move |app: &mut App, text: &str| {
            let typed = editor_edits::number(text, least, f32::MAX).ok().flatten();
            if let Some(v) = typed.filter(|v| shown(*v) != shown(value)) {
                put(app, v);
            }
        };
        let act = self.act(Act::Write(text.clone(), false, Rc::new(read), true));
        Hold::Number { label, text, act }
    }

    pub(super) fn colour(
        &mut self,
        value: Option<&str>,
        none: bool,
        dye: impl Fn(&mut App, Option<&str>) + 'static,
    ) -> Hold {
        let value = value.map(str::to_string);
        let act = self.act(Act::Dye { value: value.clone(), none, dye: Rc::new(dye) });
        Hold::Colour { value, called: None, act }
    }

    pub(super) fn themes(&mut self, chosen: &str, put: impl Fn(&mut App, &str) + 'static) -> Hold {
        let put = Rc::new(put);
        let each = themes::all().iter().map(|theme| {
            let put = Rc::clone(&put);
            (theme, theme.id == chosen, self.does(move |app| put(app, &theme.id)))
        });
        Hold::Themes(each.collect())
    }

    pub(super) fn styles(
        &mut self,
        all: &'static [&'static str],
        chosen: &str,
        put: impl Fn(&mut App, &str) + 'static,
    ) -> Hold {
        let put = Rc::new(put);
        let each = all.iter().map(|style| {
            let put = Rc::clone(&put);
            (*style, *style == chosen, self.does(move |app| put(app, style)))
        });
        Hold::Styles(each.collect())
    }

    /// Cards to press, the ones that are not on faded.
    pub(super) fn cards(&mut self, cards: Vec<(i32, Card, bool)>, put: impl Fn(&mut App, i32) + 'static) -> Hold {
        let put = Rc::new(put);
        let each = cards.into_iter().map(|(id, card, on)| {
            let put = Rc::clone(&put);
            (card, on, self.does(move |app| put(app, id)))
        });
        Hold::Cards(each.collect())
    }

    /// Cards to press with their names, each with the mark it has.
    pub(super) fn gallery(
        &mut self,
        cards: Vec<(i32, Card, Option<String>)>,
        put: impl Fn(&mut App, i32) + 'static,
    ) -> Hold {
        let put = Rc::new(put);
        let each = cards.into_iter().map(|(id, card, mark)| {
            let put = Rc::clone(&put);
            (card, mark, self.does(move |app| put(app, id)))
        });
        Hold::Gallery(each.collect())
    }

    /// A line whose words are pressed.
    pub(super) fn line(
        &mut self,
        before: Option<(String, f32)>,
        (words, medium): (String, bool),
        deed: impl Fn(&mut App) + 'static,
    ) -> Hold {
        let act = Some(self.does(deed));
        Hold::Line { before, words, medium, act, place: None, after: Vec::new(), tail: None }
    }

    // ---- what is pressed

    fn at(&self, name: &str) -> Option<&Act> {
        self.acts.get(placed(name)?)
    }

    /// What the field called `name` says, and whether it may be several lines.
    pub(super) fn written(&self, name: &str) -> Option<(String, bool)> {
        match self.at(name)? {
            Act::Write(text, lines, ..) => Some((text.clone(), *lines)),
            _ => None,
        }
    }

    /// Words typed in the field called `name`, or let go of there when they are `over`: a number is read then, and the rest as
    /// they come.
    pub(super) fn wrote(&self, name: &str, over: bool) -> Option<Put> {
        match self.at(name)? {
            Act::Write(_, _, put, once) if *once == over => Some(Rc::clone(put)),
            _ => None,
        }
    }

    /// The amount called `name` is dragged across: what it is now, how much there is from end to end, and what puts another.
    pub(super) fn slid(&self, name: &str) -> Option<(f32, f32, Slide)> {
        match self.at(name)? {
            Act::Slide(value, span, put) => Some((*value, *span, Rc::clone(put))),
            _ => None,
        }
    }

    /// The thing called `name` pressed. Whether there was one.
    pub(super) fn chose(self, app: &mut App, drawn: &Drawn<'_>, (name, theme): (&str, &Theme)) -> bool {
        let at = placed(name);
        let Some(act) = at.and_then(|at| self.acts.into_iter().nth(at)) else { return false };
        match act {
            Act::Do(deed) => deed(app),
            Act::Choose(options) => {
                let row = |(i, one): (usize, Choice)| {
                    Row::new(i.to_string(), one.label, move |app: &mut App| (one.deed)(app)).chosen(one.chosen)
                };
                let rows = options.into_iter().enumerate().map(row).collect();
                app.menu = Some(Menu::new("prop", drawn.under_choice(name), rows));
            }
            Act::Dye { value, none, dye } => {
                let at = drawn.placed.press_at(name).unwrap_or_default();
                colour::open(app, (at[0], at[3]), (value, none), theme.clone(), dye);
            }
            Act::Write(..) | Act::Slide(..) => return false,
        }
        true
    }
}

/// A number as the panel's fields have it, whole.
pub(super) fn shown(value: f32) -> String {
    i64::from(neue_kit::layout::kotlin_round(value)).to_string()
}

/// What a colour is called: a theme's by its token's name, any other as it is written.
pub(super) fn described(value: Option<&str>) -> String {
    match value {
        None => "None".to_string(),
        Some(value) => match value.strip_prefix('@') {
            Some(token) => themes::token_name(token).to_string(),
            None => kotlin::uppercase(value),
        },
    }
}

/// The panel being drawn.
pub(super) struct Sheet<'a> {
    pub kit: &'a Kit,
    pub app: &'a App,
    pub theme: &'a Theme,
    pub writing: Option<&'a Writing>,
    /// How wide its words may be, in pixels.
    pub width: i32,
    /// Whether it is a dialog's.
    pub asked: Option<usize>,
}

/// What the sign before a number is said as.
fn spoken(label: &str) -> &str {
    match label {
        "X" => "X, from the left",
        "Y" => "Y, from the top",
        "W" => "Width",
        "H" => "Height",
        "\u{b0}" => "Turned, in degrees",
        other => other,
    }
}

/// What `card` is called after `before`, of which another artwork of it is one: two pictures of one card are told apart by nothing else.
fn artwork<'a>(before: impl Iterator<Item = &'a Card>, card: &Card) -> Option<String> {
    let had = before.filter(|other| other.name == card.name).count();
    (had > 0).then(|| format!("{}, artwork {}", card.name, had + 1))
}

impl Sheet<'_> {
    fn unit(&self, units: i32) -> i32 {
        self.kit.px((tokens().grid.unit * units) as f32)
    }

    fn name_of(&self, act: usize) -> String {
        match self.asked {
            None => format!("{PROP}{act}"),
            Some(0) => format!("{ASKED}{act}"),
            Some(layer) => format!("{ASKED}{layer}:{act}"),
        }
    }

    /// The parts, a line apart.
    pub(super) fn draw(&self, form: &Form) -> Node {
        self.column(form.own())
    }

    /// `parts`, a line apart.
    pub(super) fn column(&self, parts: &[Part]) -> Node {
        let parts = parts.iter().map(|part| self.part(part)).collect();
        Node::column(self.kit.px(tokens().grid.line as f32), Bias::START, parts).with(Modifier::Width(self.width))
    }

    fn part(&self, part: &Part) -> Node {
        let kit = self.kit;
        let mut said = Vec::new();
        if let Some(name) = &part.name {
            let mut row = vec![kit.label(name, false)];
            row.extend(part.hint.as_ref().map(|hint| kit.label(hint, true).weighted(1.0, false)));
            said.push(Node::row(self.unit(2), Bias::CENTER, row));
        }
        said.extend(part.holds.iter().map(|hold| self.hold(hold, self.width)));
        Node::column(0, Bias::START, said).with(Modifier::Width(self.width))
    }

    fn word(&self, word: &Word) -> Node {
        let kit = self.kit;
        let name = self.name_of(word.act);
        if word.glyph {
            let label = word.caption.clone().unwrap_or_default();
            let press = Press::labelled(name, label).unless(word.off.is_some(), word.off);
            return kit.glyph(&word.label, word.style.disabled, false).pressing(press);
        }
        let node = match word.style.toggled.filter(|_| word.bar) {
            Some(on) => kit.toggle(on, &word.label, true),
            None => kit.action(&word.label, word.style),
        };
        let mut press = Press::new(name).unless(word.off.is_some(), word.off);
        if let Some(caption) = &word.caption {
            press = press.caption(caption);
        }
        press.called.clone_from(&word.called);
        node.pressing(press)
    }

    fn hold(&self, hold: &Hold, width: i32) -> Node {
        let kit = self.kit;
        match hold {
            Hold::Say(words, Voice::Title) => kit.title(words, false),
            Hold::Say(words, Voice::Line) => self.cut(words, false, false, 1),
            Hold::Drawn(drawing) => drawing(kit, self.app, width),
            Hold::Say(words, Voice::Name) => self.cut(words, true, false, 1),
            Hold::Say(words, Voice::Label) => kit.label(words, false),
            Hold::Say(words, Voice::Medium) => kit.words(words, true, false),
            Hold::Say(words, voice) => kit.words(words, false, *voice == Voice::Quiet),
            Hold::Flow(words) => Node::flow(0, Along::Start, 0, words.iter().map(|word| self.word(word)).collect())
                .outside(vec![kit.flush_start()]),
            Hold::One(options) => {
                let each = options
                    .iter()
                    .map(|(label, on, act)| kit.chosen_word(label, *on, *on).pressing(Press::new(self.name_of(*act))));
                // Where they are wider than the panel they go on to a line of their own.
                Node::flow(0, Along::Start, 0, each.collect()).outside(vec![kit.flush_start()])
            }
            Hold::Menu { name, value, act } => kit.choice_menu(value).outside(vec![
                Modifier::Width(width),
                Modifier::Describes(name.clone()),
                Modifier::Press(Press::new(self.name_of(*act)).caption("Choose")),
            ]),
            Hold::Beside(holds) => {
                let gap = self.unit(2);
                let count = i32::try_from(holds.len()).unwrap_or(1);
                let shares = parts::shares(width - gap * (count - 1), count);
                let each = holds.iter().zip(shares);
                let each = each.map(|(hold, wide)| self.hold(hold, wide).outside(vec![Modifier::Width(wide)]));
                Node::row(gap, Bias::CENTER, each.collect())
            }
            Hold::Along(holds) => self.along(holds, width),
            Hold::Named(name, wide, hold) => {
                let (gap, wide) = (self.unit(2), kit.px(*wide));
                let words = kit.words(name, false, false).outside(vec![Modifier::Width(wide)]);
                Node::row(gap, Bias::CENTER, vec![words, self.hold(hold, width - gap - wide)])
            }
            Hold::Switch { name, help, on, act } => {
                let mut said = vec![kit.words(name, false, false)];
                said.extend(help.as_ref().map(|help| kit.words(help, false, true)));
                let said = Node::column(0, Bias::START, said).weighted(1.0, true);
                let switch = kit.toggle(*on, name, false).pressing(Press::labelled(self.name_of(*act), name.clone()));
                Node::row(0, Bias::CENTER, vec![said, switch]).with(Modifier::Width(width))
            }
            Hold::Toggle { name, on, act } => {
                let press = Press::labelled(self.name_of(*act), name.clone());
                kit.toggle(*on, name, false).pressing(press).outside(vec![kit.flush_start()])
            }
            Hold::Step { name, shown, ends, acts } => {
                let step = |glyph: &str, end: bool, act: usize, label: &str, why: &str| {
                    let press = Press::labelled(self.name_of(act), format!("{label} {name}")).caption(label);
                    kit.glyph(glyph, end, false).pressing(press.unless(end, Some(why)))
                };
                let steps = [
                    step("\u{2212}", ends.0, acts.0, "Less", AT_THE_LEAST),
                    step("+", ends.1, acts.1, "More", AT_THE_MOST),
                ];
                let slides = self.name_of(acts.2);
                Node::row(
                    0,
                    Bias::CENTER,
                    vec![kit.label(name, false).weighted(1.0, true), amount(kit, name, (shown, &slides), steps)],
                )
                .with(Modifier::Width(width))
                .with(Modifier::HeightIn(kit.px(tokens().grid.line as f32), INFINITY))
            }
            Hold::Colour { value, called, act } => self.colour((value.as_deref(), called.as_deref()), *act, width),
            Hold::Field { .. } | Hold::Number { .. } => self.typed(hold, width),
            Hold::Themes(_) | Hold::Styles(_) | Hold::Cards(_) | Hold::Gallery(_) => self.pictures(hold, width),
            Hold::Line { .. } => self.line(hold, width),
            Hold::Picture { name, label } => {
                let picture = self.app.held::<Presentations>().and_then(|present| present.picture(name));
                let size = (width, neue_kit::layout::kotlin_round(width as f32 * 102.0 / 70.0));
                looks::print(picture, size).outside(vec![Modifier::Says(label.clone())])
            }
        }
    }

    fn along(&self, holds: &[(Hold, Wide)], width: i32) -> Node {
        let gap = self.unit(2);
        let free = Constraints::up_to(width, INFINITY);
        let own = holds.iter().map(|(hold, wide)| match wide {
            Wide::Of(dp) => self.kit.px(*dp),
            Wide::Own => measure(&self.hold(hold, width), free).bounds.width,
            Wide::Rest => 0,
        });
        let own: Vec<i32> = own.collect();
        let count = |of: usize| i32::try_from(of).unwrap_or(0);
        let left = width - own.iter().sum::<i32>() - gap * (count(holds.len()) - 1);
        let sharing = holds.iter().filter(|(_, wide)| *wide == Wide::Rest).count();
        let mut shares = parts::shares(left.max(0), count(sharing).max(1)).into_iter();
        let each = holds.iter().zip(own).map(|((hold, wide), own)| match wide {
            Wide::Own => self.hold(hold, width),
            wide => {
                let own = if *wide == Wide::Rest { shares.next().unwrap_or(0) } else { own };
                self.hold(hold, own).outside(vec![Modifier::Width(own)])
            }
        });
        Node::row(gap, Bias::CENTER, each.collect())
    }

    /// A field, or a number's.
    fn typed(&self, hold: &Hold, width: i32) -> Node {
        let kit = self.kit;
        match hold {
            Hold::Field { label, called, text, placeholder, lines, act } => {
                let name = self.name_of(*act);
                let said = parts::written(self.writing, &name, text);
                if *lines {
                    return parts::notes(kit, self.app, &name, said, placeholder);
                }
                let field = match label {
                    label if self.asked.is_some() => {
                        kit.field_typed(said.0, label.as_deref(), placeholder, said.1, None)
                    }
                    Some(label) => {
                        let field = kit.dense_typed(said.0, placeholder, said.1);
                        Node::column(0, Bias::START, vec![kit.label(label, false), field])
                    }
                    None => kit.dense_typed(said.0, placeholder, said.1),
                };
                let press = Press { called: called.clone(), ..Press::field(name.clone()) };
                field.outside(vec![Modifier::Width(width), Modifier::Press(press)]).named(name)
            }
            Hold::Number { label, text, act } => {
                let name = self.name_of(*act);
                let (said, caret) = parts::written(self.writing, &name, text);
                let field = kit.dense_typed(said, "", caret);
                let press = Modifier::Press(Press::field(name.clone()).told(spoken(label)));
                let field = field.outside(vec![Modifier::FillMaxWidth, press]).named(name);
                Node::row(self.unit(1), Bias::CENTER, vec![kit.label(label, true), field.weighted(1.0, true)])
                    .with(Modifier::Width(width))
            }
            _ => Node::space(),
        }
    }

    /// What is chosen by how it looks.
    fn pictures(&self, hold: &Hold, width: i32) -> Node {
        let kit = self.kit;
        match hold {
            Hold::Themes(all) => {
                let gap = self.unit(2);
                let each =
                    all.iter().map(|(theme, on, act)| new::swatch(kit, theme, *on, None, (84.0, self.name_of(*act))));
                Node::flow(gap, Along::Start, gap, each.collect())
            }
            Hold::Styles(all) => {
                let each = all.iter().map(|(style, on, act)| {
                    let wide = kit.px(64.0);
                    let picture = Node::space().outside(vec![
                        Modifier::Width(wide),
                        Modifier::Height(stand::high(wide)),
                        Modifier::Draw(looks::style(kit, style)),
                    ]);
                    let said =
                        vec![kit.words(style_name(style), *on, !*on), self.cut(style_line(style), false, true, 2)];
                    let said = Node::column(0, Bias::START, said).weighted(1.0, true);
                    let press = Press::labelled(self.name_of(*act), style_name(style));
                    Node::row(self.unit(2), Bias::CENTER, vec![picture, said])
                        .outside(vec![Modifier::Width(width), Modifier::Press(press)])
                });
                Node::column(self.unit(2), Bias::START, each.collect())
            }
            Hold::Cards(all) => {
                let wide = kit.px(40.0);
                let high = neue_kit::layout::kotlin_round(wide as f32 / CARD_RATIO);
                let each = all.iter().enumerate().map(|(at, (card, on, act))| {
                    let slot = Slot::Slide(stand::Place::Dialog as u8, card.id.0);
                    let shown = Shown { corner: self.app.builder.listed(card), ..Shown::default() };
                    let face = faces::face(kit, &self.app.faces, slot, card, wide, high, shown);
                    let face = if *on { face } else { face.outside(vec![Modifier::Alpha(0.45)]) };
                    let told = artwork(all[..at].iter().map(|(card, ..)| card), card);
                    face.pressing(Press { called: told, ..Press::labelled(self.name_of(*act), card.name.clone()) })
                });
                Node::flow(self.unit(1), Along::Start, self.unit(1), each.collect())
            }
            Hold::Gallery(all) => {
                let (wide, gap) = (kit.px(72.0), kit.px(3.0));
                let high = neue_kit::layout::kotlin_round(wide as f32 / CARD_RATIO);
                let each = all.iter().enumerate().map(|(at, (card, mark, act))| {
                    let slot = Slot::Slide(stand::Place::Dialog as u8, card.id.0);
                    let shown = Shown { corner: self.app.builder.listed(card), ..Shown::default() };
                    let face = faces::face(kit, &self.app.faces, slot, card, wide, high, shown);
                    let face = if mark.is_some() { face } else { face.outside(vec![Modifier::Alpha(0.82)]) };
                    let name = &card.name;
                    let said = mark.as_ref().map_or(name.clone(), |mark| format!("{mark} \u{b7} {name}"));
                    let words = self.cut(&said, mark.is_some(), mark.is_none(), 2);
                    let told = artwork(all[..at].iter().map(|(card, ..)| card), card);
                    let press = Press { called: told, ..Press::labelled(self.name_of(*act), name.clone()) };
                    Node::column(gap, Bias::START, vec![face, words])
                        .outside(vec![Modifier::Width(wide), Modifier::Press(press)])
                });
                let each: Vec<Node> = each.collect();
                let free = Constraints::up_to(wide, INFINITY);
                let tall = each.iter().map(|node| measure(node, free).bounds.height).max().unwrap_or(0);
                let topped = |node: Node| Node::column(0, Bias::START, vec![node]).with(Modifier::Height(tall));
                Node::flow(kit.px(6.0), Along::Start, kit.px(8.0), each.into_iter().map(topped).collect())
            }
            _ => Node::space(),
        }
    }

    /// Words on `lines` at most, cut short with an ellipsis.
    fn cut(&self, words: &str, medium: bool, quiet: bool, lines: usize) -> Node {
        let kit = self.kit;
        let role = if medium { Role::TextMedium } else { Role::Text };
        let colour = if quiet { kit.colors.quiet } else { kit.colors.ink };
        kit.nu_text(words, role, colour, Some(lines), TextAlign::Left)
    }

    fn line(&self, hold: &Hold, width: i32) -> Node {
        let kit = self.kit;
        match hold {
            Hold::Line { before, words, medium, act, place, after, tail } => {
                let mut row = Vec::new();
                row.extend(
                    before
                        .as_ref()
                        .map(|(words, wide)| kit.label(words, true).outside(vec![Modifier::Width(kit.px(*wide))])),
                );
                row.push(self.cut(words, *medium, false, 1).weighted(1.0, true));
                row.extend(tail.map(|tail| kit.label(tail, false)));
                let least = Modifier::HeightIn(kit.line(), INFINITY);
                let said = Node::row(self.unit(2), Bias::CENTER, row).with(least);
                let said = match act {
                    Some(act) => {
                        let press = Press::new(self.name_of(*act)).caption("Select it");
                        let said = said.pressing(press);
                        match *place {
                            Some((at, of)) => said.is(Is::a(What::Button).place(at, of)),
                            None => said,
                        }
                    }
                    None => said,
                };
                let row = std::iter::once(said.weighted(1.0, true)).chain(after.iter().map(|word| self.word(word)));
                Node::row(0, Bias::CENTER, row.collect()).with(Modifier::Width(width))
            }
            _ => Node::space(),
        }
    }

    /// `ColorField`: a colour and what it is called; a press opens the ways to another.
    fn colour(&self, (value, called): (Option<&str>, Option<&str>), act: usize, width: i32) -> Node {
        let kit = self.kit;
        let colour = value.and_then(|value| shapes::read(value, self.theme));
        let side = kit.px(18.0);
        let square = Node::space().outside(vec![
            Modifier::Width(side),
            Modifier::Height(side),
            Modifier::Draw(looks::swatch(kit, colour, false)),
        ]);
        let said = kit.words_line(&described(value), false, TextAlign::Left);
        let round = kit.px(8.0);
        let press = Press::labelled(self.name_of(act), "Colour");
        let press = Press { called: called.map(str::to_string), ..press };
        Node::row(round, Bias::CENTER, vec![square, said])
            .with(Modifier::Width(width))
            .with(Modifier::Height(kit.px(32.0)))
            .with(Modifier::Padding(round, 0, round, 0))
            .outside(vec![Modifier::Draw(looks::field(kit, false)), Modifier::Press(press)])
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use neue_core::model::deck::Deck;

    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use neue_core::deck::deck_groups_codec::StoredGroups;

    /// What `less`, `more` and a drag to each of `to` put, of an amount as it stands.
    fn puts(amount: (f32, (f32, f32), f32), to: &[f32]) -> Vec<f32> {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "abc", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        let mut form = Form::default();
        let put = Rc::new(RefCell::new(Vec::new()));
        let kept = Rc::clone(&put);
        let hold = form.step("Amount", amount, String::new(), move |_, v| kept.borrow_mut().push(v));
        let Hold::Step { acts, .. } = hold else { panic!("a step") };
        for act in [acts.0, acts.1] {
            let Act::Do(deed) = &form.acts[act] else { panic!("a press") };
            deed(&mut app);
        }
        let Act::Slide(_, _, slide) = &form.acts[acts.2] else { panic!("a drag") };
        for at in to {
            slide(&mut app, *at);
        }
        put.take()
    }

    #[test]
    fn an_amount_goes_by_equal_steps_between_its_ends() {
        assert_eq!(puts((20.0, (14.0, 240.0), 2.0), &[0.0, 300.0]), [18.0, 22.0, 14.0, 240.0]);
        // Half way between two steps it goes to the even one, as Kotlin's `round` does.
        assert_eq!(puts((25.0, (14.0, 240.0), 2.0), &[15.0, 17.0]), [22.0, 26.0, 14.0, 18.0]);
        // A step the way is not made up of is made one that it is.
        assert_eq!(puts((0.0, (0.0, 9.0), 4.0), &[4.0, 7.0]), [0.0, 4.5, 4.5, 9.0]);
    }
}
