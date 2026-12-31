//! An app Ai made, in its window (`apps/AppWindow.kt`, `apps/AppTools.kt`, `docs/world/DESKTOP.md` §8.4): its screen, the tree
//! its `view` handed back, drawn with the kit's own words, actions and choices, so an app looks like the app it lives in. **The
//! widgets are the whole of what an app can say**: nothing here takes a colour, a font, a size or a place from it. A part that
//! would not read says why where it stands, and a call that threw is a line over the app, with its line in `main.js`.
//!
//! What a hand and a key do in it is [`super::app_hands`]'.

use std::cell::Cell;

use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_core::world::apps::ui_node::{self, Tone, Ui, UiNode};
use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::world::Board;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::app_hands::{Part, name_of};
use super::boards::Paints;
use super::view::View;
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::library::fixed;
use crate::parts;
use crate::shell::App;
use crate::world::AppHost;

/// `PAGE`: how many rows of a table are in sight at once.
pub(super) const PAGE: usize = 50;
/// How many cards a picker offers.
const FOUND: usize = 6;
/// How many of a column's longest words are measured.
const LONGEST: usize = 12;
/// How many addresses stand under an app's words.
const LINKS: usize = 8;
/// What the box a widget of an app is in is called: this, its window's key, a bar and its id.
pub(super) const WIDGET: &str = "world:widget:";

/// What the box an app's screen scrolls in is called.
pub(super) fn scroll(slug: &str) -> String {
    format!("scroll:world:app:{slug}")
}

/// `space(n)`: the spacing scale, `s1` to `s6`, dp.
fn space(n: i32) -> f32 {
    match n {
        0 => 0.0,
        1 => 4.0,
        2 => 8.0,
        3 => 12.0,
        4 => 16.0,
        5 => 24.0,
        _ => 32.0,
    }
}

/// `fmt(d)`: a whole number whole, another to two places.
pub(super) fn figure(d: f64) -> String {
    if whole(d) { format!("{d:.0}") } else { fixed(d, 2) }
}

/// Whether a number is a whole one, and small enough to be written as one.
pub(super) fn whole(d: f64) -> bool {
    d.fract() == 0.0 && d.abs() < 1e15
}

/// How wide each of a row's children is, which share `room` pixels by their weights as the kit's row shares it.
fn shared(room: i32, weights: &[f32]) -> Vec<i32> {
    let unit = room as f32 / weights.iter().sum::<f32>().max(1.0);
    let mut left = room - weights.iter().map(|w| kotlin_round(w * unit)).sum::<i32>();
    let one = |w: &f32| {
        let by = left.signum();
        left -= by;
        (kotlin_round(w * unit) + by).max(0)
    };
    weights.iter().map(one).collect()
}

/// The `world://` addresses in an app's words, each once: they are links under them (`AppMarkdown`).
pub(super) fn links(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("world://") {
        let from = &rest[at..];
        let body = &from["world://".len()..];
        let ends = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ')' | ']' | '>' | '"' | '\'');
        let long = body.find(ends).unwrap_or(body.len());
        let address = &from[..from.len() - body.len() + long];
        if long > 0 && ui_node::allowed(address) && !out.iter().any(|a| a == address) {
            out.push(address.to_string());
        }
        rest = &body[long..];
    }
    out.truncate(LINKS);
    out
}

/// What is said of a widget to the avatar: the id its events carry (`idOf`).
pub(super) fn id_of(ui: &Ui) -> Option<&str> {
    match ui {
        Ui::Button { id, .. } => Some(id.as_str()).filter(|id| !id.is_empty()),
        Ui::Input { id, .. }
        | Ui::Stepper { id, .. }
        | Ui::Slider { id, .. }
        | Ui::Select { id, .. }
        | Ui::Segmented { id, .. }
        | Ui::Toggle { id, .. }
        | Ui::Checks { id, .. }
        | Ui::CardPicker { id, .. }
        | Ui::DeckPicker { id, .. } => Some(id),
        Ui::Table { id, .. } | Ui::Cards { id, .. } | Ui::Card { id, .. } => id.as_deref(),
        _ => None,
    }
}

/// An app's screen as it is being drawn: whose it is, and how many of its widgets have been.
struct Screen<'a> {
    view: View<'a>,
    slug: &'a str,
    drawn: Cell<usize>,
}

impl View<'_> {
    /// `AppWindow`: the window of the app `slug`, `size` pixels.
    pub(super) fn app_window(&self, slug: &str, size: (i32, i32)) -> Node {
        let kit = self.kit;
        let starting = AppHost::default();
        let host = self.worlds.apps.live(slug).unwrap_or(&starting);
        let line = |top: f32, words: Node, actions: Vec<Node>| {
            let mut row = vec![words.weighted(1.0, true)];
            row.extend(actions);
            Node::row(self.px(8.0), Bias::CENTER, row)
                .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(self.px(12.0), self.px(top), self.px(4.0), 0)])
        };
        let own = |part: Part| Press::new(name_of(slug, 0, part, ""));
        let mut parts = Vec::new();
        if let Some(failure) = &host.failure {
            // What went wrong, in words with its line, over the app: never a blank window.
            let words = kit.nu_text(&failure.words(), Role::TextMedium, kit.colors.ink, Some(3), TextAlign::Left);
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            let mut actions = vec![self.act("Show code", goes, own(Part::Code))];
            if host.offer_fresh {
                actions.push(self.act("Start fresh", ActionStyle::default(), own(Part::Fresh)));
            }
            parts.push(line(8.0, words, actions));
        }
        if let Some(note) = &host.note {
            let dismiss = self.act("Dismiss", ActionStyle::default(), own(Part::Dismiss));
            parts.push(line(6.0, kit.words(note, false, true), vec![dismiss]));
        }
        let pad = self.px(16.0);
        let body = match &host.tree {
            _ if host.missing => {
                parts::empty(kit, "No such app.", "It was deleted, or has not reached this device yet.", None)
            }
            None if host.failure.is_none() => {
                kit.words("Starting\u{2026}", false, true).with(Modifier::Padding(pad, pad, pad, pad))
            }
            None => {
                let ai = crate::pages::duel::ai_name(self.app);
                let words =
                    format!("Its first call failed: the line above says where. Ask {ai} to fix it, or open its code.");
                parts::empty(kit, "It did not start.", &words, None)
            }
            Some(tree) => {
                let screen = Screen { view: *self, slug, drawn: Cell::new(0) };
                let scroll = scroll(slug);
                screen.node(&tree.root, (size.0 - 2 * pad).max(0)).outside(vec![
                    Modifier::FillMaxSize,
                    Modifier::Alpha(if host.stale { 0.45 } else { 1.0 }),
                    Modifier::Named(scroll.clone()),
                    Modifier::VerticalScrolled(0, self.app.scrolled(&scroll)),
                    Modifier::Padding(pad, pad, pad, pad),
                ])
            }
        };
        let body = Node::stack((Bias::START, Bias::START), vec![body]).with(Modifier::FillMaxWidth);
        parts.push(body.weighted(1.0, true));
        Node::column(0, Bias::START, parts).outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)])
    }

    /// `WorldAppTools`: *Working* while an event is at it, and the app's own menu.
    pub(super) fn app_tools(&self, slug: &str) -> Vec<Node> {
        let mut said = Vec::new();
        if self.worlds.apps.live(slug).is_some_and(|host| host.busy(self.worlds.now())) {
            said.push(self.bar_words("Working"));
        }
        let more =
            Press::new(name_of(slug, 0, Part::More, "")).tip("The app's code, its versions, a fresh start", None);
        said.push(self.bar_action("More", true, more));
        vec![Node::row(self.px(8.0), Bias::CENTER, said).with(Modifier::FillMaxHeight)]
    }
}

impl Screen<'_> {
    fn px(&self, dp: f32) -> i32 {
        self.view.px(dp)
    }

    fn words(&self, words: &str, quiet: bool) -> Node {
        self.view.kit.words(words, false, quiet)
    }

    /// Words cut after `lines` lines.
    fn lines(&self, words: &str, quiet: bool, lines: usize) -> Node {
        let kit = self.view.kit;
        let colour = if quiet { kit.colors.quiet } else { kit.colors.ink };
        kit.nu_text(words, Role::Text, colour, Some(lines), TextAlign::Left)
    }

    /// `BrokenLine`: a part of the screen that would not draw, said in its place.
    fn broken(&self, words: &str) -> Node {
        let (kit, down) = (self.view.kit, self.px(4.0));
        kit.nu_text(words, Role::TextMedium, kit.colors.ink, Some(3), TextAlign::Left)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
    }

    /// Children one under another.
    fn under(&self, children: &[UiNode], gap: f32, width: i32) -> Node {
        let children = children.iter().map(|k| self.node(k, width)).collect();
        Node::column(self.px(gap), Bias::START, children).with(Modifier::FillMaxWidth)
    }

    /// Children side by side, each its share of `width`; `weights` may be more than they are, for the room at the end.
    fn beside(&self, children: &[UiNode], weights: &[f32], gap: f32, width: i32) -> Node {
        let gap = self.px(gap);
        let gaps = gap * i32::try_from(weights.len()).unwrap_or(1).saturating_sub(1);
        let wide = shared((width - gaps).max(0), weights);
        let of = |(i, weight): (usize, &f32)| match children.get(i) {
            Some(k) => Node::stack((Bias::START, Bias::START), vec![self.node(k, wide[i])]).weighted(*weight, true),
            None => Node::space().weighted(*weight, true),
        };
        Node::row(gap, Bias::START, weights.iter().enumerate().map(of).collect()).with(Modifier::FillMaxWidth)
    }

    /// `Part`: a label over a control, its hint under it.
    fn part(&self, label: &str, hint: &str, control: Vec<Node>) -> Node {
        let mut said = Vec::new();
        if !kotlin::is_blank(label) {
            said.push(self.view.kit.label(label, false));
        }
        said.extend(control);
        if !kotlin::is_blank(hint) {
            said.push(self.words(hint, true));
        }
        Node::column(0, Bias::START, said)
    }

    /// A widget, and where Ai finds it by its id.
    fn node(&self, n: &UiNode, width: i32) -> Node {
        let at = self.drawn.get();
        self.drawn.set(at + 1);
        let drawn = self.widget(n, at, width);
        match id_of(&n.ui) {
            Some(id) => {
                let key = AppRef::Made(self.slug.to_string()).key();
                Node::stack((Bias::START, Bias::START), vec![drawn]).named(format!("{WIDGET}{key}|{id}"))
            }
            None => drawn,
        }
    }

    #[allow(clippy::too_many_lines)] // One arm a widget, as `Widget` has them.
    fn widget(&self, n: &UiNode, at: usize, width: i32) -> Node {
        let kit = self.view.kit;
        match &n.ui {
            Ui::Col { children, gap } => self.under(children, space(*gap), width),
            Ui::Row { children, gap } => {
                let weights: Vec<f32> = children.iter().map(|k| k.weight.unwrap_or(1) as f32).collect();
                self.beside(children, &weights, space(*gap), width)
            }
            Ui::Grid { children, columns, gap } => {
                let across = usize::try_from(*columns).unwrap_or(1).max(1);
                let rows = children.chunks(across).map(|row| self.beside(row, &vec![1.0; across], space(*gap), width));
                Node::column(self.px(space(*gap)), Bias::START, rows.collect()).with(Modifier::FillMaxWidth)
            }
            Ui::Section { title, children } => {
                let mut said = vec![kit.label(title, false)];
                said.extend(children.iter().map(|k| self.node(k, width)));
                Node::column(self.px(8.0), Bias::START, said)
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, self.px(8.0), 0, 0)])
            }
            // A divider is space.
            Ui::Divider => Node::space().with(Modifier::HeightIn(self.px(tokens().grid.line as f32 / 2.0), INFINITY)),
            Ui::Space { size } => Node::space().with(Modifier::Height(self.px(space(*size)))),
            Ui::Text { text, tone, .. } => kit.words(text, *tone == Tone::Strong, *tone == Tone::Muted),
            Ui::Kv { rows } => {
                let row = |(k, v): &(String, String)| {
                    let down = self.px(3.0);
                    let said = vec![self.lines(k, true, 2).weighted(1.0, true), self.lines(v, false, 1)];
                    Node::row(self.px(12.0), Bias::START, said)
                        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
                };
                Node::column(0, Bias::START, rows.iter().map(row).collect()).with(Modifier::FillMaxWidth)
            }
            Ui::Stat { value, label, note } => {
                let mut said = vec![kit.nu_text(value, Role::Title, kit.colors.ink, None, TextAlign::Left)];
                if !kotlin::is_blank(label) {
                    said.push(kit.words(label, true, false));
                }
                if !kotlin::is_blank(note) {
                    said.push(self.words(note, true));
                }
                Node::column(self.px(4.0), Bias::START, said)
            }
            Ui::Note { text } => self.words(text, true),
            Ui::Markdown { text } => self.markdown(text, at, width),
            Ui::Button { id, label, primary, disabled, .. } => {
                let words = [label, id].into_iter().find(|w| !kotlin::is_blank(w)).map_or("Press", String::as_str);
                let style = ActionStyle { primary: *primary, disabled: *disabled, ..ActionStyle::default() };
                let press = self.press(at, Part::Press, id).unless(*disabled, Some("The app has it turned off"));
                self.view.act_flush(words, style, press)
            }
            Ui::Input { id, label, value, placeholder, hint, .. } => {
                self.part(label, hint, vec![self.field(at, id, value, value, placeholder)])
            }
            Ui::Stepper { id, label, value, min, max, step, hint } => {
                self.stepper((at, id), (*value, *min, *max), (label, hint, step.max(1.0)))
            }
            Ui::Slider { id, label, value, min, max, hint, .. } => {
                let now = self.view.page.held.amount(&name_of(self.slug, at, Part::Slide, id), *value);
                let (least, most) = (now <= *min as f32, now >= *max as f32);
                self.part(label, hint, vec![self.amount((at, id), label, now, (least, most))])
            }
            Ui::Select { id, label, value, options } => {
                let of = options.iter().find(|o| Some(&o.value) == value.as_ref());
                let shown = of.map_or("Choose", |o| o.label.as_str());
                self.part(label, "", vec![self.menu(at, id, shown, Some(label))])
            }
            Ui::Segmented { id, label, value, options } => {
                let chosen = options.iter().position(|o| Some(&o.value) == value.as_ref()).unwrap_or(0);
                let one = |(i, o): (usize, &ui_node::UiOption)| {
                    kit.chosen_word(&o.label, i == chosen, i == chosen).pressing(self.press(at, Part::Option(i), id))
                };
                let row = kit.across(0, options.iter().enumerate().map(one).collect());
                self.part(label, "", vec![row.outside(vec![kit.flush_start()])])
            }
            Ui::Toggle { id, label, value } => {
                let mut said = Vec::new();
                if !kotlin::is_blank(label) {
                    said.push(self.words(label, false));
                }
                said.push(self.toggle(self.press(at, Part::Press, id), *value, label, false));
                Node::row(self.px(10.0), Bias::CENTER, said)
            }
            Ui::Checks { id, label, options, values } => {
                let one = |(i, o): (usize, &ui_node::UiOption)| {
                    let press = self.press(at, Part::Option(i), id);
                    self.toggle(press, values.contains(&o.value), &o.label, true)
                };
                let list = Node::column(0, Bias::START, options.iter().enumerate().map(one).collect());
                self.part(label, "", vec![list.outside(vec![kit.flush_start()])])
            }
            Ui::CardPicker { id, label, value } => self.part(label, "", self.card_picker(at, id, *value)),
            Ui::DeckPicker { id, label, value } => {
                let of = self.view.page.held.decks.iter().find(|(id, _)| Some(id) == value.as_ref());
                let shown = of.map_or("Choose a deck", |(_, name)| name.as_str());
                self.part(label, "", vec![self.menu(at, id, shown, Some("deck"))])
            }
            Ui::Table { .. } => self.table(&n.ui, at, width),
            Ui::Cards { id, cards, pickable } => {
                let strip = cards.iter().enumerate().map(|(i, raw)| {
                    let press = self.press(at, Part::Option(i), id.as_deref().unwrap_or_default());
                    let face = self.chat_card(&self.name_of_card(raw), (at, i), 72.0, pickable.then_some(&press));
                    if *pickable { face.outside(vec![Modifier::Press(Self::picks(press))]) } else { face }
                });
                Node::flow(self.px(6.0), neue_kit::layout::Along::Start, self.px(6.0), strip.collect())
            }
            Ui::Card { card, large, label, id, pickable } => {
                self.card((at, id.as_deref().unwrap_or_default()), (card, label), *large, *pickable)
            }
            Ui::Board { kind, payload, title } => {
                let mut said = Vec::new();
                if !kotlin::is_blank(title) {
                    said.push(kit.label(title, false));
                }
                // The same chart as on a page: the boards' own painter.
                let board = Board {
                    title: title.clone(),
                    kind: kind.serial_name().to_string(),
                    payload: payload.clone(),
                    ..Board::new(&format!("{}-{at}", self.slug))
                };
                let v = &self.view;
                let paints = Paints { kit, app: v.app, worlds: v.worlds, pictures: &v.page.pictures };
                said.push(paints.body(&board, (width, self.px(260.0))));
                Node::column(self.px(6.0), Bias::START, said)
            }
            Ui::Progress { value, label } => {
                let label = if kotlin::is_blank(label) { "Progress" } else { label };
                let done = (value.clamp(0.0, 1.0) * 100.0).trunc();
                kit.working(label, Some(&format!("{done:.0}%")))
            }
            Ui::Empty { text } => {
                let down = self.px(16.0);
                self.words(text, true).outside(vec![Modifier::Padding(0, down, 0, down)])
            }
            Ui::Broken { kind, why } => self.broken(&format!("{kind}: {why}")),
            Ui::Unknown { kind } => self.broken(&format!(
                "\u{201c}{kind}\u{201d} is a widget from a newer version of the app: update to see it."
            )),
        }
    }

    /// Something of the widget `at` to press.
    fn press(&self, at: usize, part: Part, id: &str) -> Press {
        Press::new(name_of(self.slug, at, part, id))
    }

    /// The press of something to pick.
    fn picks(press: Press) -> Press {
        Press { shows_words: true, ..press }.caption("Pick")
    }

    /// A line to write on: what is being written, else what is held of it, else `said`.
    fn field(&self, at: usize, id: &str, value: &str, said: &str, placeholder: &str) -> Node {
        let name = name_of(self.slug, at, Part::Field, id);
        let kept = self.view.page.held.text(&name, value).unwrap_or(said);
        let (said, caret) = parts::written(self.view.page.writing.as_ref(), &name, kept);
        self.view.kit.field_typed(said, None, placeholder, caret, None).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Named(name.clone()),
            Modifier::Press(Press::field(name)),
        ])
    }

    /// `Choice.menu`: the value, the rest a press away.
    fn menu(&self, at: usize, id: &str, shown: &str, what: Option<&str>) -> Node {
        let what = what.filter(|what| !kotlin::is_blank(what));
        let caption = what.map_or_else(|| "Choose".to_string(), |what| format!("Choose the {what}"));
        let mut of = vec![Modifier::FillMaxWidth];
        of.extend(what.map(|what| Modifier::Describes(what.to_string())));
        of.push(Modifier::Press(self.press(at, Part::Menu, id).caption(caption)));
        self.view.kit.choice_menu(shown).outside(of)
    }

    fn toggle(&self, press: Press, on: bool, name: &str, bar: bool) -> Node {
        let press = Press { label: Some(name.to_string()).filter(|n| !kotlin::is_blank(n)), ..press };
        let mut of = Vec::new();
        if !bar && !kotlin::is_blank(name) {
            of.push(Modifier::Describes(name.to_string()));
        }
        of.push(Modifier::Press(press.caption(if on { "Turn off" } else { "Turn on" })));
        self.view.kit.toggle(on, name, bar).outside(of)
    }

    fn glyph(&self, glyph: &str, press: Press, off: bool, why: &str) -> Node {
        self.view.kit.glyph(glyph, off, false).pressing(press.unless(off, Some(why)))
    }

    /// `ui.stepper`: whole steps on the kit's count.
    fn stepper(&self, (at, id): (usize, &str), (value, min, max): (f64, f64, f64), of: (&str, &str, f64)) -> Node {
        let (label, hint, step) = of;
        let shown = value.trunc();
        let name = |part: Part, does: &str| Press::labelled(name_of(self.slug, at, part, id), does);
        let mut control = vec![Node::row(
            0,
            Bias::CENTER,
            vec![
                self.glyph("\u{2212}", name(Part::Lower, "Remove one"), shown <= min.trunc(), "None to remove"),
                self.view
                    .kit
                    .words_line(&format!("{shown:.0}"), false, TextAlign::Center)
                    .with(Modifier::WidthIn(self.px(tokens().grid.line as f32), INFINITY)),
                self.glyph("+", name(Part::Raise, "Add one"), shown >= max.trunc(), "No more allowed"),
            ],
        )];
        if (step - 1.0).abs() > f64::EPSILON {
            control.push(self.words(&format!("steps of {}", figure(step)), true));
        }
        self.part(label, hint, control)
    }

    /// `ui.slider`: an amount, stepped by its glyphs and scrubbed by a drag across its figure.
    fn amount(&self, (at, id): (usize, &str), label: &str, now: f32, (least, most): (bool, bool)) -> Node {
        let kit = self.view.kit;
        let named = !kotlin::is_blank(label);
        let does = |word: &str| if named { format!("{word} {label}") } else { word.to_string() };
        let name = |part: Part, word: &str| Press::labelled(name_of(self.slug, at, part, id), does(word));
        let mut slides = self.press(at, Part::Slide, id).handed();
        slides.caption = named.then(|| label.to_string());
        let shown = kit.words_line(&figure(f64::from(now)), false, TextAlign::Center);
        let value = Node::stack((Bias::CENTER, Bias::CENTER), vec![shown]).outside(vec![
            Modifier::WidthIn(self.px(40.0), INFINITY),
            Modifier::HeightIn(kit.line(), INFINITY),
            Modifier::Press(slides),
        ]);
        Node::row(
            0,
            Bias::CENTER,
            vec![
                self.glyph("\u{2212}", name(Part::Lower, "Less"), least, "At the least"),
                value.weighted(1.0, false),
                self.glyph("+", name(Part::Raise, "More"), most, "At the most"),
            ],
        )
        .outside(
            vec![kit.flush_start()].into_iter().chain(named.then(|| Modifier::Describes(label.to_string()))).collect(),
        )
    }

    /// `CardPicker`: the pool's own search, by a card's name.
    fn card_picker(&self, at: usize, id: &str, value: Option<i32>) -> Vec<Node> {
        let (view, held) = (&self.view, &self.view.page.held);
        let chosen = value.and_then(|code| view.app.builder.cards.by_id(CardId(code)));
        let was = value.map(|v| v.to_string()).unwrap_or_default();
        let name = name_of(self.slug, at, Part::Field, id);
        let said = chosen.map_or("", |card| card.name.as_str());
        let open = held.is_open(&name, &was);
        let field = self.field(at, id, &was, said, "Search the cards");
        let mut row = Vec::new();
        if let Some(card) = chosen.filter(|_| !open) {
            row.push(self.face(card, (at, 0), 26.0));
        }
        row.push(field.weighted(1.0, true));
        let mut said = vec![Node::row(self.px(10.0), Bias::CENTER, row)];
        let query = held.text(&name, &was).unwrap_or_default();
        let found = if open { nearest(view.app, query) } else { Vec::new() };
        if !found.is_empty() {
            let one = |(i, card): (usize, &&Card)| {
                let down = self.px(4.0);
                Node::row(
                    self.px(10.0),
                    Bias::CENTER,
                    vec![self.face(card, (at, i + 1), 20.0), self.lines(&card.name, false, 1)],
                )
                .outside(vec![
                    Modifier::FillMaxWidth,
                    Modifier::Press(self.press(at, Part::Option(i), id).caption("Choose")),
                    Modifier::Padding(0, down, 0, down),
                ])
            };
            let list = found.iter().enumerate().map(one).collect();
            said.push(Node::column(0, Bias::START, list).with(Modifier::FillMaxWidth));
        }
        said
    }

    /// `AppTable`: a page of rows at a time.
    fn table(&self, table: &Ui, at: usize, width: i32) -> Node {
        let Ui::Table { id, columns, rows, more, pickable, open, card_columns } = table else { return Node::space() };
        let kit = self.view.kit;
        let id = id.as_deref().unwrap_or_default();
        let (page, across) =
            (self.view.page.held.page(&name_of(self.slug, at, Part::Next, id), rows.len()), self.px(8.0));
        let head = columns
            .iter()
            .map(|c| kit.label(c, false).outside(vec![Modifier::Padding(across, 0, across, 0)]).weighted(1.0, true));
        let down = self.px(6.0);
        let head = Node::row(0, Bias::START, head.collect())
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)]);
        let stacked = self.view.app.builder.form.phone() && self.too_narrow(table, width);
        let mut said = if stacked { Vec::new() } else { vec![head] };
        for (i, row) in rows.iter().enumerate().skip(page * PAGE).take(PAGE) {
            let cell = |c: usize| {
                let words = row.get(c).map_or("", String::as_str);
                let cell = if stacked && c == 0 { kit.words(words, true, false) } else { self.lines(words, false, 2) };
                let art = i32::try_from(c).is_ok_and(|c| card_columns.contains(&c)) && !kotlin::is_blank(words);
                let cell = if art {
                    let chip = self.chip(words, (at, i * columns.len() + c), 20.0);
                    Node::row(self.px(8.0), Bias::CENTER, vec![chip, cell])
                } else {
                    cell
                };
                if stacked {
                    let head = columns.get(c).filter(|head| c > 0 && !kotlin::is_blank(head));
                    let head = head.map(|head| kit.label(head, true));
                    return Node::row(self.px(6.0), Bias::CENTER, head.into_iter().chain([cell]).collect());
                }
                cell.outside(vec![Modifier::Padding(across, 0, across, 0)]).weighted(1.0, true)
            };
            let down = self.px(5.0);
            let address = open.get(i).is_some_and(Option::is_some);
            let mut of = vec![Modifier::FillMaxWidth];
            if *pickable || address {
                let press = self.press(at, Part::Option(i), id);
                of.push(Modifier::Press(press.caption(if address { "Open" } else { "Pick" })));
            }
            of.push(Modifier::Padding(0, down, 0, down));
            let cells: Vec<Node> = (0..columns.len()).map(cell).collect();
            let row = if stacked {
                let mut cells = cells.into_iter();
                let first = cells.next().into_iter();
                let rest = Node::flow_across(self.px(16.0), Bias::CENTER, 0, cells.collect());
                Node::column(0, Bias::START, first.chain([rest]).collect())
            } else {
                Node::row(0, Bias::CENTER, cells)
            };
            said.push(row.outside(of));
        }
        if rows.is_empty() {
            said.push(self.words("No rows.", true).with(Modifier::Padding(across, across, across, across)));
        }
        let pages = rows.len().div_ceil(PAGE).max(1);
        if pages > 1 || *more > 0 {
            let (from, to) = (page * PAGE + 1, rows.len().min((page + 1) * PAGE));
            let name = |part: Part, does: &str| Press::labelled(name_of(self.slug, at, part, id), does);
            let foot = vec![
                kit.label(&format!("{from}\u{2013}{to} of {}", rows.len() + more), true),
                Node::space().weighted(1.0, true),
                self.glyph("\u{2039}", name(Part::Back, "Previous page"), page == 0, "The first page"),
                self.glyph("\u{203a}", name(Part::Next, "Next page"), page + 1 >= pages, "The last page"),
            ];
            said.push(
                Node::row(0, Bias::CENTER, foot)
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, 0, 0)]),
            );
        }
        Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth)
    }

    /// Whether a word of the table, a column's own or a cell's, is wider than its column's share of `width`: such a word was broken in
    /// the middle, so the table goes a row at a time, each figure beside its column's word.
    fn too_narrow(&self, table: &Ui, width: i32) -> bool {
        let Ui::Table { columns, rows, card_columns, .. } = table else { return false };
        let kit = self.view.kit;
        let share = width / i32::try_from(columns.len().max(1)).unwrap_or(1) - self.px(16.0);
        let wide = |word: &str, role| kit.width_of(word, role);
        (0..columns.len()).any(|c| {
            let art = if i32::try_from(c).is_ok_and(|c| card_columns.contains(&c)) { self.px(28.0) } else { 0 };
            // Of every row, so that a page turned has the form of the one before it; the longest few alone are measured, for a table may
            // have two thousand rows.
            let mut words: Vec<&str> =
                rows.iter().filter_map(|row| row.get(c)).flat_map(|cell| cell.split(' ')).collect();
            words.sort_unstable_by_key(|word| (std::cmp::Reverse(word.chars().count()), *word));
            words.dedup();
            columns[c].split(' ').any(|word| wide(word, Role::Label) > share)
                || words.iter().take(LONGEST).any(|word| wide(word, Role::Text) + art > share)
        })
    }

    /// What a card an app names is called: a passcode's card by its name.
    fn name_of_card(&self, raw: &str) -> String {
        let code = kotlin::to_int_or_null(raw);
        let card = code.and_then(|code| self.view.app.builder.cards.by_id(CardId(code)));
        card.map_or_else(|| raw.to_string(), |card| card.name.clone())
    }

    /// `AppCard`: its art small beside its name, or large with its label under it.
    fn card(&self, (at, id): (usize, &str), (raw, label): (&str, &str), large: bool, pickable: bool) -> Node {
        let name = self.name_of_card(raw);
        let press = self.press(at, Part::Press, id);
        let art = self.press(at, Part::Art, id);
        let picks = pickable.then_some(&art);
        let said = !kotlin::is_blank(label);
        let drawn = if large {
            let mut parts = vec![self.chat_card(&name, (at, 0), 168.0, picks)];
            if said {
                parts.push(self.lines(label, false, 2));
            }
            Node::column(self.px(6.0), Bias::START, parts)
        } else {
            let mut words = vec![self.lines(&name, false, 2)];
            if said && label != name {
                words.push(self.lines(label, true, 2));
            }
            let card = self.chat_card(&name, (at, 0), 34.0, picks);
            Node::row(self.px(10.0), Bias::CENTER, vec![card, Node::column(0, Bias::START, words)])
        };
        if pickable { drawn.outside(vec![Modifier::Press(Self::picks(press))]) } else { drawn }
    }

    /// `ChatCard`: a card's art, `width` dp, which a press opens large (and picks, where it is one to pick); its name in quiet
    /// for one the pool does not know.
    fn chat_card(&self, name: &str, at: (usize, usize), width: f32, picks: Option<&Press>) -> Node {
        let (kit, wide) = (self.view.kit, self.px(width));
        let Some(card) = super::boards::named(self.view.app, name) else {
            let pad = self.px(4.0);
            let name = kit.nu_text(name, Role::Label, kit.colors.quiet, Some(5), TextAlign::Left);
            return Node::stack((Bias::START, Bias::START), vec![name]).outside(vec![
                Modifier::Width(wide),
                Modifier::Height(self.px(width / CARD_RATIO)),
                Modifier::Padding(pad, pad, pad, pad),
            ]);
        };
        match picks {
            // Picked and opened by the one press: its name says which card.
            Some(press) => self.art(card, at, width).pressing(press.clone().caption("Open")),
            None => self.face(card, at, width),
        }
    }

    /// `CardChip`: a card's art, small; the room it would take for a name the pool does not know.
    fn chip(&self, name: &str, at: (usize, usize), width: f32) -> Node {
        match super::boards::named(self.view.app, name) {
            Some(card) => self.face(card, at, width),
            None => Node::space().with(Modifier::Width(self.px(width))),
        }
    }

    fn face(&self, card: &Card, at: (usize, usize), width: f32) -> Node {
        let press = Press::new(format!("{}{}", super::CARD, card.id.0)).caption("Open");
        self.art(card, at, width).pressing(press)
    }

    fn art(&self, card: &Card, (at, i): (usize, usize), width: f32) -> Node {
        let (wide, tall) = (self.px(width), self.px(width / CARD_RATIO));
        let slot = Slot::Pinned(1_000 + at * 1_000 + i, card.id.0);
        let shown = Shown { corner: self.view.app.builder.listed(card), ..Shown::default() };
        faces::face(self.view.kit, &self.view.app.faces, slot, card, wide, tall, shown)
    }

    /// `AppMarkdown`: the chat's markdown, and the `world://` addresses in it under the words.
    fn markdown(&self, text: &str, at: usize, width: i32) -> Node {
        let mut said = vec![self.view.markdown(text, width)];
        let links = links(text);
        if !links.is_empty() {
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            let one = |(i, address): (usize, &String)| {
                let words = address.strip_prefix("world://").unwrap_or(address);
                self.view.act(words, goes, self.press(at, Part::Option(i), ""))
            };
            let row = Node::row(0, Bias::START, links.iter().enumerate().map(one).collect());
            said.push(row.outside(vec![self.view.kit.flush_start()]));
        }
        Node::column(self.px(8.0), Bias::START, said)
    }
}

/// The nearest cards to a name typed in a picker.
pub(super) fn nearest<'a>(app: &'a App, query: &str) -> Vec<&'a Card> {
    if kotlin::length(kotlin::trim(query)) < 2 {
        return Vec::new();
    }
    app.builder.cards.search(query, &CardFilter::default(), SearchScope::Names, FOUND, || false).cards
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worlds_own_addresses_are_links_each_once_and_no_more_than_that() {
        let two = ["world://boards/b1", "world://home"];
        assert_eq!(links("See (world://boards/b1), or \"world://home\" and world://boards/b1 again."), two);
        for end in [' ', '\t', '\n', '\u{b}', '\u{c}', '\r', ')', ']', '>', '"', '\''] {
            assert_eq!(links(&format!("world://home{end}s")), ["world://home"], "{end:?}");
        }
        // One of a single letter is one; one of nothing, and one of nowhere, is none.
        assert_eq!(links("world://boards/a"), ["world://boards/a"]);
        assert!(links("world:// and world://nowhere/x and https://example.com/world").is_empty());
        let many: String = (0..LINKS + 5).map(|i| format!(" world://boards/b{i}")).collect::<Vec<_>>().concat();
        let kept = links(&many);
        assert_eq!((kept.len(), kept[0].as_str()), (LINKS, "world://boards/b0"));
    }

    #[test]
    fn a_row_is_shared_to_the_last_pixel() {
        assert_eq!(shared(100, &[1.0, 1.0, 1.0]).iter().sum::<i32>(), 100);
        assert_eq!(shared(100, &[1.0, 3.0]), [25, 75]);
        assert_eq!(shared(101, &[1.0, 1.0]).iter().sum::<i32>(), 101);
        // Shares that come to less than one leave the rest empty.
        assert!(shared(0, &[1.0]).iter().all(|w| *w == 0));
    }

    #[test]
    fn a_figure_is_whole_or_to_two_places() {
        assert_eq!([3.0, -2.0, 0.5, 1.005, 12.345].map(figure), ["3", "-2", "0.50", "1.01", "12.35"], "as Java rounds");
        assert!(!whole(1e15) && whole(1e14));
    }
}
