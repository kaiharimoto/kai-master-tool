//! What a hand and the keys do in the window of an app Ai made (`apps/AppWindow.kt`, `apps/AppTools.kt`): what is pressed is
//! known by its app, its widget and the part of it, found again in the screen as it is now, and becomes an event the app's
//! `on` hears. What the desktop does for the app on a press (words copied, an address opened) it does itself; the app's own
//! code can do neither.
//!
//! What a widget holds between two answers of its app (a line half written, a page of a table) is [`Held`], and is only good
//! for the value it was begun on.

use std::collections::HashMap;

use neue_core::json::Element;
use neue_core::kotlin;
use neue_core::world::apps::app_codec;
use neue_core::world::apps::ui_node::{CHANGE, PICK, PRESS, Ui, UiNode, allowed};
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::world::YOU;

use super::World;
use super::app_window::{PAGE, links, nearest, whole};
use crate::menus::Ask;
use crate::parts::Writing;
use crate::shell::{App, Drawn, Field, Menu, Note, Row};
use crate::webs::Webs;
use crate::world::{AppHost, Worlds, on_worlds};

/// What everything to press in an app's window is called: this, the app, which widget of its screen, which part of that and
/// the widget's own id, a colon between each.
pub(super) const MADE: &str = "world:made:";

/// A part of a widget, or of the window round it, that is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    /// The window's own: its code shown.
    Code,
    /// The app started afresh.
    Fresh,
    /// The note put away.
    Dismiss,
    /// The app's menu.
    More,
    /// The widget itself.
    Press,
    /// The art of a card to pick.
    Art,
    /// One of several, by its place.
    Option(usize),
    /// Its line, written on.
    Field,
    /// Its choices.
    Menu,
    /// A step down.
    Lower,
    /// A step up.
    Raise,
    /// An amount's figure, dragged.
    Slide,
    /// The page before.
    Back,
    /// The page after.
    Next,
}

impl Part {
    const NAMED: [(Part, &str); 13] = [
        (Part::Code, "code"),
        (Part::Fresh, "fresh"),
        (Part::Dismiss, "dismiss"),
        (Part::More, "more"),
        (Part::Press, "press"),
        (Part::Art, "art"),
        (Part::Field, "field"),
        (Part::Menu, "menu"),
        (Part::Lower, "lower"),
        (Part::Raise, "raise"),
        (Part::Slide, "slide"),
        (Part::Back, "back"),
        (Part::Next, "next"),
    ];

    fn of(word: &str) -> Option<Part> {
        match word.parse() {
            Ok(i) => Some(Part::Option(i)),
            Err(_) => Self::NAMED.iter().find(|(_, name)| *name == word).map(|(part, _)| *part),
        }
    }
}

/// What a part of the widget `at` of the app `slug` is called.
pub(super) fn name_of(slug: &str, at: usize, part: Part, id: &str) -> String {
    match part {
        Part::Option(i) => format!("{MADE}{slug}:{at}:{i}:{id}"),
        part => {
            let word = Part::NAMED.iter().find(|(p, _)| *p == part).map_or("", |(_, word)| word);
            format!("{MADE}{slug}:{at}:{word}:{id}")
        }
    }
}

/// The app, the widget, its part and its id that `name` says.
fn read(name: &str) -> Option<(&str, usize, Part, &str)> {
    let mut of = name.strip_prefix(MADE)?.splitn(4, ':');
    Some((of.next()?, of.next()?.parse().ok()?, Part::of(of.next()?)?, of.next()?))
}

/// Whether `name` is a line of an app's to write on.
pub(super) fn is_field(name: &str) -> bool {
    read(name).is_some_and(|(_, _, part, _)| part == Part::Field)
}

/// The widget `at` places into a screen, in the order it is drawn.
fn nth(n: &UiNode, at: &mut usize) -> Option<Ui> {
    if *at == 0 {
        return Some(n.ui.clone());
    }
    *at -= 1;
    match &n.ui {
        Ui::Col { children, .. }
        | Ui::Row { children, .. }
        | Ui::Grid { children, .. }
        | Ui::Section { children, .. } => children.iter().find_map(|k| nth(k, at)),
        _ => None,
    }
}

/// The widget `at` of the app `slug` as its screen is now, if that is still the one its id says.
fn widget(w: &Worlds, slug: &str, at: usize, id: &str) -> Option<Ui> {
    let ui = nth(&w.apps.live(slug)?.tree.as_ref()?.root, &mut { at })?;
    (super::app_window::id_of(&ui).unwrap_or_default() == id).then_some(ui)
}

/// What of one widget its window holds, and the value it was begun on.
#[derive(Debug, Clone, Default, PartialEq)]
struct Kept {
    was: String,
    /// What its app had there as it was last written in, while the app has not heard all of it.
    from: Option<String>,
    text: String,
    open: bool,
    amount: f32,
    page: usize,
}

/// What the widgets of every window hold (`remember`), by name; and the library's decks, for a picker of them.
#[derive(Default)]
pub(super) struct Held {
    of: HashMap<String, Kept>,
    /// Each deck's id and what it is called, the open one first.
    pub decks: Vec<(String, String)>,
    /// The same as the library has them, by their names.
    pub all: Vec<(String, String)>,
    /// The amount a hand is scrubbing, and what it was as that began.
    slides: Option<(String, f32)>,
}

impl Held {
    fn kept(&self, name: &str, was: &str) -> Option<&Kept> {
        self.of.get(name).filter(|k| k.was == was)
    }

    fn keep(&mut self, name: &str, was: &str) -> &mut Kept {
        let kept = self.of.entry(name.to_string()).or_default();
        if kept.was != was {
            *kept = Kept { was: was.to_string(), ..Kept::default() };
        }
        kept
    }

    /// The live lines of the apps against what their apps have there now. What an app makes of a line is the line's once it has
    /// heard all of it: an answer to its first letters never takes back the ones typed since.
    pub fn follows(&mut self, w: &Worlds) {
        self.of.retain(|name, kept| {
            let Some((slug, at, Part::Field, id)) = read(name) else { return true };
            let Some(Ui::Input { value, live: true, number, .. }) = widget(w, slug, at, id) else { return true };
            if kept.was != value {
                let was = std::mem::replace(&mut kept.was, value.clone());
                kept.from.get_or_insert(was);
            }
            if !w.apps.live(slug).is_some_and(AppHost::idle) {
                return true;
            }
            // A number that is the one written stays as it is written: "1." on the way to "1.5".
            let amount = |words: &str| kotlin::to_double_or_null(kotlin::trim(words));
            let same = number && amount(&kept.text) == amount(&value);
            kept.from.take().is_none_or(|from| from == value || same)
        });
    }

    /// The words of a line begun while its app had `value` there.
    pub fn text(&self, name: &str, value: &str) -> Option<&str> {
        self.kept(name, value).map(|k| k.text.as_str())
    }

    /// Whether a picker offers its cards.
    pub fn is_open(&self, name: &str, value: &str) -> bool {
        self.kept(name, value).is_some_and(|k| k.open)
    }

    /// An amount as a hand left it, until its app answers.
    pub fn amount(&self, name: &str, value: f64) -> f32 {
        self.kept(name, &value.to_string()).map_or(value as f32, |k| k.amount)
    }

    /// Which page of a table of `rows` rows is shown.
    pub fn page(&self, name: &str, rows: usize) -> usize {
        self.kept(name, &rows.to_string()).map_or(0, |k| k.page)
    }

    /// The hand on an amount is no longer: it stays where it is, and nobody is told.
    pub fn stop(&mut self) {
        self.slides = None;
    }

    /// What was held of the app `slug`, let go of with its window.
    pub fn forget(&mut self, slug: &str) {
        let of = format!("{MADE}{slug}:");
        self.of.retain(|name, _| !name.starts_with(&of));
    }

    /// The library's decks read again (`DeckPicker`).
    pub fn read_decks(&mut self, app: &mut App) {
        let mut decks: Vec<(String, String)> = app.with(|webs: &mut Webs, app| {
            webs.follow(app);
            webs.saved().iter().map(|d| (d.entry.id.clone(), d.entry.name.clone())).collect()
        });
        decks.sort_by_cached_key(|(_, name)| kotlin::lowercase(name).encode_utf16().collect::<Vec<_>>());
        self.all.clone_from(&decks);
        let open = app.builder.deck_id.clone().map(|id| (id, format!("{} (open)", app.builder.name)));
        decks.retain(|(id, _)| open.as_ref().is_none_or(|(open, _)| open != id));
        self.decks = open.into_iter().chain(decks).collect();
    }
}

/// `num(d)`: a number as an event carries it, a whole one whole.
fn num(d: f64) -> Element {
    Element::literal(if whole(d) { format!("{:.0}", d + 0.0) } else { kotlin::double_to_string(d) })
}

/// A number no less than one end and no more than the other.
fn within(d: f64, least: f64, most: f64) -> f64 {
    d.max(least).min(most)
}

/// What a line of an app's sends for its words: themselves, or the number they say, none while they say none.
fn typed(ui: &Ui, words: &str) -> Option<Element> {
    let Ui::Input { number, min, max, .. } = ui else { return None };
    if !number {
        return Some(Element::string(words));
    }
    let d = kotlin::to_double_or_null(kotlin::trim(words))?;
    Some(num(within(d, min.unwrap_or(f64::NEG_INFINITY), max.unwrap_or(f64::INFINITY))))
}

/// `snap(v)`: an amount within its slider's ends, on its nearest step (`Amount`).
fn snapped(ui: &Ui, v: f32, by: f32) -> f32 {
    let Ui::Slider { min, max, .. } = ui else { return v };
    let (least, most) = (*min as f32, *max as f32);
    let (steps, step) = steps(ui);
    let at = (v + by * step).max(least).min(most);
    if steps == 0 { at } else { least + ((at - least) / step).round_ties_even() * step }
}

/// How many stops a slider has between its ends, and how far each is from the next: a hundredth of it where it has none.
fn steps(ui: &Ui) -> (i64, f32) {
    let Ui::Slider { min, max, step, .. } = ui else { return (0, 0.0) };
    let stops = if *step > 0.0 { ((max - min) / step).trunc().clamp(0.0, 1e9) as i64 - 1 } else { 0 }.max(0);
    let span = *max as f32 - *min as f32;
    (stops, if stops > 0 { span / (stops + 1) as f32 } else { span / 100.0 })
}

/// `showCode`: the app's code in the Editor, at the line where a call failed.
fn show_code(app: &mut App, w: &mut Worlds, slug: &str, line: Option<i32>) {
    w.save_editor(app);
    w.show_file(Some(app_codec::code_path(slug)));
    w.desk.open(&BuiltInApp::Editor.app());
    if let Some(line) = line {
        app.note(format!("The error is at line {line}"));
    }
}

/// An address an app offered, opened by a press in the tab in view. Only the app's own `world://` ones are.
fn open(w: &mut Worlds, address: &str) {
    if allowed(address) {
        w.browse_there(address);
    }
}

fn change(app: &mut App, w: &mut Worlds, slug: &str, id: &str, value: Element) {
    w.send_app(app, slug, (id, CHANGE, value), YOU);
}

/// A widget's choices as a menu's rows: each its value and its words, the one in force said so.
fn choices(slug: &str, id: &str, value: Option<&str>, none: &str, of: &[(String, String)]) -> Vec<Row> {
    let known = of.iter().any(|(v, _)| Some(v.as_str()) == value);
    let first = Row::new("none", none, |_: &mut App| {}).chosen(!known);
    let one = |(i, (v, words)): (usize, &(String, String))| {
        let (slug, id, to) = (slug.to_string(), id.to_string(), v.clone());
        let send = move |app: &mut App| {
            on_worlds(app, |w, app| {
                if !to.is_empty() {
                    change(app, w, &slug, &id, Element::string(to.clone()));
                }
            });
        };
        Row::new(format!("{i}"), words.clone(), send).chosen(Some(v.as_str()) == value)
    };
    std::iter::once(first).chain(of.iter().enumerate().map(one)).collect()
}

/// `appMenu`: the app's code, its earlier versions, a fresh start, and Delete, which asks first.
fn menu(w: &Worlds, slug: &str, at: (f32, f32)) -> Vec<Row> {
    let current = w.desk.apps.iter().find(|a| a.slug == slug).map_or(0, |a| a.version);
    let of = |does: fn(&mut App, &mut Worlds, &str)| {
        let slug = slug.to_string();
        move |app: &mut App| on_worlds(app, |w, app| does(app, w, &slug))
    };
    let mut rows = vec![
        Row::new("code", "Show code", of(|app, w, slug| show_code(app, w, slug, None)))
            .hint("In the Editor; a save is a new version"),
    ];
    for v in w.app_versions(slug).into_iter().filter(|v| *v < current) {
        let slug = slug.to_string();
        let back = move |app: &mut App| {
            on_worlds(app, |w, app| {
                let said = match w.app_back(app, &slug, v, YOU) {
                    Ok(m) => format!("Back to v{v}, now v{}", m.version),
                    Err(why) => why,
                };
                app.notes.say(Note::new(said));
            });
        };
        rows.push(
            Row::new(format!("v{v}"), format!("Back to v{v}"), back)
                .hint(format!("Its code as v{}; the state kept", current + 1)),
        );
    }
    rows.push(
        Row::new("fresh", "Start fresh", of(|app, w, slug| w.start_app_fresh(app, slug)))
            .hint("The state kept aside as state.prev.json")
            .apart(true),
    );
    let (slug, name) = (slug.to_string(), w.desk.title(&AppRef::Made(slug.to_string()).key()));
    let asks = move |app: &mut App| {
        let slug = slug.clone();
        let delete = move |app: &mut App| {
            on_worlds(app, |w, app| {
                let said = w.delete_app(app, &slug, YOU).map_or_else(|why| why, |_| "Deleted".to_string());
                app.notes.say(Note::new(said));
            });
        };
        let rows = vec![
            Row::new("delete", format!("Delete \u{201c}{name}\u{201d} and its state"), delete)
                .hint("This cannot be undone"),
            Row::new("keep", "Keep it", |_: &mut App| {}),
        ];
        app.menu = Some(Menu::new("app", at, rows));
    };
    rows.push(Row::new("delete", "Delete\u{2026}", asks).apart(true));
    rows
}

/// A card to pick, pressed on its art, is opened large as well.
fn opens_large(app: &mut App, name: &str) {
    if let Some(card) = super::boards::named(app, name).map(|card| card.id) {
        app.desk.viewing = Some(card);
    }
}

impl World {
    /// Something in an app's window was pressed.
    pub(super) fn pressed_made(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>, name: &str) {
        let Some((slug, at, part, id)) = read(name) else { return };
        w.desk.touched();
        match part {
            Part::Code => {
                let line = w.apps.live(slug).and_then(|h| h.failure.as_ref()).and_then(|f| f.line);
                return show_code(app, w, slug, line);
            }
            Part::Fresh => return w.start_app_fresh(app, slug),
            Part::Dismiss => {
                if let Some(host) = w.apps.live_mut(slug) {
                    host.note = None;
                }
                return;
            }
            Part::More => {
                let at = drawn.below(name);
                app.menu = Some(Menu::new("app", at, menu(w, slug, at)));
                return;
            }
            _ => {}
        }
        let Some(ui) = widget(w, slug, at, id) else { return };
        match part {
            Part::Press | Part::Art => {
                if let (Part::Art, Ui::Card { card, .. }) = (part, &ui) {
                    opens_large(app, card);
                }
                Self::pressed_widget(app, w, (slug, id), &ui);
            }
            Part::Option(i) => self.pressed_option(app, w, (slug, at, id), i, &ui),
            Part::Menu => {
                if matches!(ui, Ui::DeckPicker { .. }) {
                    self.held.read_decks(app);
                }
                let rows = match &ui {
                    Ui::Select { value, options, .. } => {
                        let of: Vec<_> = options.iter().map(|o| (o.value.clone(), o.label.clone())).collect();
                        let mut rows = choices(slug, id, value.as_deref(), "Choose", &of);
                        if value.is_some() {
                            rows.remove(0);
                        }
                        rows
                    }
                    Ui::DeckPicker { value, .. } => {
                        choices(slug, id, value.as_deref(), "Choose a deck", &self.held.decks)
                    }
                    _ => return,
                };
                app.menu = Some(Menu::new("choices", drawn.under_choice(name), rows));
            }
            Part::Lower | Part::Raise => {
                let by = if part == Part::Raise { 1.0 } else { -1.0 };
                match &ui {
                    Ui::Stepper { value, min, max, .. } => {
                        change(app, w, slug, id, num(within(value.trunc() + by, *min, *max)));
                    }
                    Ui::Slider { value, .. } => {
                        let name = name_of(slug, at, Part::Slide, id);
                        let to = snapped(&ui, self.held.amount(&name, *value), by as f32);
                        self.slide(app, w, &name, &ui, to);
                        self.slid(app, w, &name);
                    }
                    _ => {}
                }
            }
            Part::Back | Part::Next => {
                let Ui::Table { rows, .. } = &ui else { return };
                let kept = self.held.keep(&name_of(slug, at, Part::Next, id), &rows.len().to_string());
                let last = rows.len().div_ceil(PAGE).max(1) - 1;
                kept.page = if part == Part::Next { (kept.page + 1).min(last) } else { kept.page.saturating_sub(1) };
            }
            _ => {}
        }
    }

    fn pressed_widget(app: &mut App, w: &mut Worlds, (slug, id): (&str, &str), ui: &Ui) {
        match ui {
            Ui::Button { copy, open: to, .. } => {
                // Done by the desktop on the person's press, never by the app's code.
                if let Some(text) = copy {
                    app.asked.push(Ask::Copy { text: text.clone(), said: "Copied".into() });
                }
                if let Some(to) = to {
                    open(w, to);
                }
                if !id.is_empty() {
                    w.send_app(app, slug, (id, PRESS, Element::literal("true")), YOU);
                }
            }
            Ui::Toggle { value, .. } => change(app, w, slug, id, Element::literal((!value).to_string())),
            Ui::Card { card, .. } => {
                let id = if id.is_empty() { "card" } else { id };
                w.send_app(app, slug, (id, PICK, Element::string(card.clone())), YOU);
            }
            _ => {}
        }
    }

    fn pressed_option(&mut self, app: &mut App, w: &mut Worlds, of: (&str, usize, &str), i: usize, ui: &Ui) {
        let (slug, at, id) = of;
        match ui {
            Ui::Segmented { value, options, .. } => {
                let chosen = options.iter().position(|o| Some(&o.value) == value.as_ref()).unwrap_or(0);
                if let Some(o) = options.get(i).filter(|_| i != chosen) {
                    change(app, w, slug, id, Element::string(o.value.clone()));
                }
            }
            Ui::Checks { options, values, .. } => {
                let Some(o) = options.get(i) else { return };
                let mut next: Vec<&String> = values.iter().filter(|v| **v != o.value).collect();
                if next.len() == values.len() {
                    next.push(&o.value);
                }
                let mut once: Vec<&String> = Vec::new();
                for v in next {
                    if !once.contains(&v) {
                        once.push(v);
                    }
                }
                let next = once.into_iter().map(|v| Element::string(v.clone())).collect();
                change(app, w, slug, id, Element::Array(next));
            }
            Ui::CardPicker { value, .. } => {
                let (name, was) = (name_of(slug, at, Part::Field, id), picked(*value));
                let query = self.held.text(&name, &was).unwrap_or_default().to_string();
                self.pick(app, w, (slug, id), (&name, &was), &query, i);
            }
            Ui::Table { rows, pickable, open: to, .. } => {
                if let Some(Some(address)) = to.get(i) {
                    open(w, address);
                }
                if *pickable && i < rows.len() {
                    let id = if id.is_empty() { "table" } else { id };
                    w.send_app(app, slug, (id, PICK, Element::literal(i.to_string())), YOU);
                }
            }
            Ui::Cards { cards, pickable, .. } => {
                let Some(card) = cards.get(i).filter(|_| *pickable) else { return };
                opens_large(app, card);
                let id = if id.is_empty() { "cards" } else { id };
                w.send_app(app, slug, (id, PICK, Element::string(card.clone())), YOU);
            }
            Ui::Markdown { text } => {
                if let Some(address) = links(text).get(i) {
                    open(w, address);
                }
            }
            _ => {}
        }
    }

    /// One of the cards a picker offers for `query`, chosen: its app is sent its passcode.
    fn pick(
        &mut self,
        app: &mut App,
        w: &mut Worlds,
        (slug, id): (&str, &str),
        of: (&str, &str),
        query: &str,
        i: usize,
    ) {
        let Some((code, name)) = nearest(app, query).get(i).map(|card| (card.id.0, card.name.clone())) else { return };
        let kept = self.held.keep(of.0, of.1);
        (kept.text, kept.open) = (name.clone(), false);
        if let Some(writing) = self.writing.as_mut().filter(|writing| writing.name == of.0) {
            writing.field = Field::new(name);
        }
        change(app, w, slug, id, Element::literal(code.to_string()));
    }

    /// An amount moved to `to`: a live one tells its app.
    fn slide(&mut self, app: &mut App, w: &mut Worlds, name: &str, ui: &Ui, to: f32) {
        let Ui::Slider { id, value, live, .. } = ui else { return };
        self.held.keep(name, &value.to_string()).amount = to;
        if let Some((slug, ..)) = read(name).filter(|_| *live) {
            w.send_app_live(app, slug, (id, num(f64::from(to))), false);
        }
    }

    /// The hand let go of an amount: its app is told where it stands.
    pub(super) fn slid(&mut self, app: &mut App, w: &mut Worlds, name: &str) {
        self.held.slides = None;
        let Some((slug, at, _, id)) = read(name) else { return };
        if let Some(Ui::Slider { value, .. }) = widget(w, slug, at, id) {
            let now = self.held.amount(name, value);
            w.send_app_live(app, slug, (id, num(f64::from(now))), true);
        }
    }

    /// The hand on an amount has come `by` pixels across from where it went down.
    pub(super) fn slides(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>, name: &str, by: f32) {
        let Some((slug, at, _, id)) = read(name) else { return };
        let Some(ui) = widget(w, slug, at, id) else { return };
        let (Ui::Slider { value, min, max, .. }, Some(r)) = (&ui, drawn.placed.press_at(name)) else { return };
        let now = self.held.amount(name, *value);
        if self.held.slides.as_ref().is_none_or(|(of, _)| of != name) {
            self.held.slides = Some((name.to_string(), now));
        }
        let from = self.held.slides.as_ref().map_or(now, |(_, from)| *from);
        let wide = (r[2] - r[0]).max(1.0);
        let to = snapped(&ui, from + by / wide * (*max as f32 - *min as f32), 0.0);
        self.slide(app, w, name, &ui, to);
    }

    /// The keys put in a line of an app's: what it says now, and none of it for a widget that has gone.
    pub(super) fn begin_made(&self, app: &App, w: &Worlds, name: &str) -> Option<Writing> {
        let (slug, at, _, id) = read(name)?;
        let (was, said) = line_of(app, &widget(w, slug, at, id)?)?;
        Some(Writing::new(name, self.held.text(name, &was).unwrap_or(&said), false))
    }

    /// The words of an app's line are others.
    pub(super) fn wrote_made(&mut self, app: &mut App, w: &mut Worlds, name: &str) {
        let Some((slug, at, _, id)) = read(name) else { return };
        let Some(ui) = widget(w, slug, at, id) else { return };
        let (Some((was, _)), Some(writing)) = (line_of(app, &ui), &self.writing) else { return };
        let text = writing.field.text().to_string();
        let kept = self.held.keep(name, &was);
        (kept.text, kept.open, kept.from) = (text.clone(), matches!(ui, Ui::CardPicker { .. }), None);
        if let Some(value) = matches!(ui, Ui::Input { live: true, .. }).then(|| typed(&ui, &text)).flatten() {
            w.send_app_live(app, slug, (id, value), false);
        }
    }

    /// Enter in an app's line: its words sent, or the nearest card chosen.
    pub(super) fn done_made(&mut self, app: &mut App, w: &mut Worlds, name: &str) {
        let Some((slug, at, _, id)) = read(name) else { return };
        if let Some(Ui::CardPicker { value, .. }) = widget(w, slug, at, id) {
            let was = picked(value);
            if self.held.is_open(name, &was) {
                let query = self.held.text(name, &was).unwrap_or_default().to_string();
                self.pick(app, w, (slug, id), (name, &was), &query, 0);
            }
        } else {
            self.commit_made(app, w, name);
        }
    }

    /// A line of an app's sent, if it says something else than the app has: with Enter, or as the keys leave it.
    pub(super) fn commit_made(&mut self, app: &mut App, w: &mut Worlds, name: &str) {
        let Some((slug, at, _, id)) = read(name) else { return };
        let Some(ui @ Ui::Input { .. }) = widget(w, slug, at, id) else { return };
        let Ui::Input { value, .. } = &ui else { return };
        let text = self.held.text(name, value).unwrap_or(value);
        if let Some(sent) = Some(text).filter(|text| *text != value).and_then(|text| typed(&ui, text)) {
            change(app, w, slug, id, sent);
        }
    }

    /// The line being written follows its app, which may have made something else of it. Whether it did.
    pub(super) fn follow_made(&mut self, app: &App, w: &Worlds) -> bool {
        self.held.follows(w);
        let Some(writing) = self.writing.as_ref().filter(|w| is_field(&w.name)) else { return false };
        let Some(next) = self.begin_made(app, w, &writing.name) else { return false };
        let follows = next.field.text() != writing.field.text();
        if follows {
            self.writing = Some(next);
        }
        follows
    }
}

/// A picker's value as what is held of it is known by.
fn picked(value: Option<i32>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

/// The value of a widget that is written on, and what it says.
fn line_of(app: &App, ui: &Ui) -> Option<(String, String)> {
    match ui {
        Ui::Input { value, .. } => Some((value.clone(), value.clone())),
        Ui::CardPicker { value, .. } => {
            let card = value.and_then(|code| app.builder.cards.by_id(neue_core::model::card::CardId(code)));
            Some((picked(*value), card.map(|card| card.name.clone()).unwrap_or_default()))
        }
        _ => None,
    }
}
