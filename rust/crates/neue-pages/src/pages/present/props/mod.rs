//! What is selected, on the right (`PropsPanel.kt`): the slide, what is selected on it, its builds in their order, the deck's step
//! and the theme with the camera, a tab each. What each part says and changes is here; [`form`](super::form) draws it.

mod builds;
mod content;
mod deck;
mod element;
mod slide;
mod theme;

use super::editor::Seen;
use super::form::{self, Choice, Form, Hold, Sheet, Voice};
use crate::present::actions;
use crate::present::holder::Tab;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::present::present_model::Element;
use neue_core::present::themes;
use neue_core::present::themes::Theme;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use std::rc::Rc;

use neue_core::present::present_model::{Fill, Presentation, Slide};

use crate::present::holder::Presentations;
use crate::present::takes::Takes;
use crate::shell::App;

/// A tab, by its place.
const TAB: &str = "present:tab:";
/// The tabs' line, and what stands under it.
const TABS: &str = "scroll:across:present:tabs";
const PANEL: &str = "scroll:present:props";

/// What the camera is for, said while it cannot be recorded here.
/// What the camera's zone is for, where a take can be recorded and where none can (`CAMERA_NOTE`).
fn camera_note(app: &App) -> &'static str {
    if app.held::<Takes>().is_some_and(Takes::can) {
        "Your camera stands here while you present, and in the video when you record a take (Ways to present\u{2026} \u{203a} \
         Record a take)."
    } else {
        "Your camera stands here in a take recorded with the desktop app. Recording with OBS? Choose Green screen in the Theme \
         tab."
    }
}

/// The panel, `width` by `height` pixels.
pub(super) fn draw(kit: &Kit, seen: &Seen<'_>, (width, height): (i32, i32)) -> Node {
    let app = seen.app;
    let grid = tokens().grid;
    let (across, down) = (kit.px(grid.gutter as f32), kit.px((grid.unit * 2) as f32));
    let on = seen.present.tab;
    let tabs = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| kit.chosen_word(tab.title(), *tab == on, *tab == on).pressing(Press::new(format!("{TAB}{i}"))));
    let tabs = Node::row(0, Bias::CENTER, tabs.collect()).outside(vec![kit.flush_start()]);
    let tabs = Node::stack((Bias::START, Bias::START), vec![tabs]).outside(vec![
        Modifier::Width(width),
        Modifier::Named(TABS.into()),
        Modifier::HorizontalScrolled(app.scrolled(TABS)),
        Modifier::Padding(across, down, across, down),
    ]);
    let theme = themes::of_presentation(seen.p);
    let sheet = Sheet { kit, app, theme: &theme, writing: seen.writing, width: width - 2 * across, asked: None };
    let form = sheet.draw(&now(app, seen.present)).with(Modifier::Padding(across, down, across, down));
    let form =
        form.outside(vec![Modifier::Width(width), Modifier::VerticalScrolled(0, app.scrolled(PANEL))]).named(PANEL);
    Node::column(0, Bias::START, vec![tabs, form.weighted(1.0, true)])
        .outside(vec![Modifier::Width(width), Modifier::Height(height)])
}

/// A tab pressed. Whether it was one.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    let tab = name.strip_prefix(TAB).and_then(|at| at.parse::<usize>().ok()).and_then(|at| Tab::ALL.get(at));
    let Some(tab) = tab else { return false };
    app.scrolls.remove(PANEL);
    app.with(|present: &mut Presentations, _| present.tab = *tab);
    true
}

/// What the panel holds now.
pub(super) fn now(app: &App, present: &Presentations) -> Form {
    let mut form = Form::default();
    let (Some(p), Some(slide)) = (present.open(), present.slide()) else { return form };
    let theme = themes::of_presentation(p);
    let of = Of { app, present, p, slide, theme };
    match present.tab {
        Tab::Slide => of.slide(&mut form),
        Tab::Element => of.element(&mut form),
        Tab::Animate => of.builds(&mut form),
        Tab::Deck => of.deck(&mut form),
        Tab::Theme => of.theme(&mut form),
    }
    form
}

// ---- how a thing changes what is open --------------------------------------------------------------------------------

/// The slide in view changed; edits that share a `key` are one step.
fn on_slide(app: &mut App, label: &str, key: Option<&str>, change: impl FnMut(Slide) -> Slide) {
    app.with(|present: &mut Presentations, _| actions::on_slide(present, label, key, change));
}

/// What is selected changed.
fn on_elements(app: &mut App, label: &str, key: Option<&str>, change: impl Fn(Element) -> Element) {
    app.with(|present: &mut Presentations, _| {
        let ids = present.selection.clone();
        actions::on_elements(present, &ids, label, key, change);
    });
}

/// The presentation changed.
fn on_all(app: &mut App, label: &str, key: Option<&str>, change: impl FnOnce(Presentation) -> Presentation) {
    app.with(|present: &mut Presentations, _| present.edit(label, key, |p, _| change(p)));
}

/// One of several values, each by its words.
fn choices<T: Clone + PartialEq + 'static>(
    all: impl IntoIterator<Item = T>,
    now: &T,
    name: impl Fn(&T) -> String,
    put: impl Fn(&mut App, &T) + 'static,
) -> Vec<Choice> {
    let put = Rc::new(put);
    let one = |value: T| {
        let put = Rc::clone(&put);
        Choice { label: name(&value), chosen: value == *now, deed: Rc::new(move |app: &mut App| put(app, &value)) }
    };
    all.into_iter().map(one).collect()
}

/// The same for the words a thing is stored by.
fn words(
    all: &[&str],
    now: &str,
    name: impl Fn(&str) -> String,
    put: impl Fn(&mut App, &str) + 'static,
) -> Vec<Choice> {
    choices(all.iter().map(ToString::to_string), &now.to_string(), |v| name(v), move |app, v| put(app, v))
}

/// `LEFT` as `Left`.
fn sentence(word: &str) -> String {
    let lower = kotlin::lowercase(word);
    let first = lower.chars().next().map_or(0, char::len_utf8);
    format!("{}{}", kotlin::uppercase(&lower[..first]), &lower[first..])
}

fn percent(v: f32) -> String {
    format!("{}%", form::shown(v * 100.0))
}

fn quiet(words: &str) -> Hold {
    Hold::Say(words.to_string(), Voice::Quiet)
}

/// What the panel is written from.
struct Of<'a> {
    app: &'a App,
    present: &'a Presentations,
    p: &'a Presentation,
    slide: &'a Slide,
    theme: Theme,
}

/// Which stops a gradient that names none has.
fn stops(fill: &Fill, own: [&str; 2]) -> Vec<String> {
    if fill.stops.is_empty() { own.map(str::to_string).to_vec() } else { fill.stops.clone() }
}

impl Of<'_> {
    fn touch(&self) -> bool {
        self.app.builder.form.touch()
    }

    fn card(&self, id: i32) -> Option<&Card> {
        self.app.builder.cards.by_id(CardId(id))
    }
}
