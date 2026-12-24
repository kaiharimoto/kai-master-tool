//! The Effects app (`EffectsApp.kt`, `Alt 8`), a window of Ai World's: the library of written effects, what of the open deck to
//! have written, and the goldfish on it. The desktop draws the window; what is in it and what a press on it does is here.
//!
//! Having an effect written is the person's own ask and Ai's work, which is not in this version (R7.8): every press that asks
//! for it says that, and changes nothing.

mod deck;
mod goldfish;
mod library;
mod target;

use neue_core::duel::effects::goldfish::goldfish_browse::HandPick;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node};
use neue_kit::tokens::tokens;

use crate::desk::Input;
use crate::effects::goldfish::GoldfishRuns;
use crate::effects::{Effects, Tab, coverage};
use crate::parts::{Writing, Wrote};
use crate::shell::{App, Drawn, PageId};
use crate::world::on_worlds;

/// What every part of the page is drawn with.
type Sheet<'a> = crate::pages::sheet::Sheet<'a, Effects>;

/// What each of its own presses begins with, but the goldfish's and the coverage's.
const OWN: &str = "effects:";
const TAB: &str = "effects:tab:";
const SCOPE: &str = "effects:scope";
const CARD: &str = "effects:card:";
const OUT: &str = "effects:out:";
const BACK: &str = "effects:back";
const WRITE: &str = "effects:write";
const REPAIR: &str = "effects:repair:";
const ABOUT: &str = "effects:about:";
const ACCEPT: &str = "effects:accept:";
const ACCEPTED: &str = "effects:accepted:";
const CANCEL: &str = "effects:cancel:";
const WITHDRAW: &str = "effects:withdraw:";
/// The fields: why a warning is right as it is.
const FIELD: &str = "effects:in:";
const WHY: &str = "effects:in:why:";
/// How far in from the window's sides the app stands, in dp.
const INSIDE: f32 = 16.0;
/// The scrolling box.
pub(super) const BODY: &str = "scroll:effects";

/// `effectsSummary(h)`.
pub(super) fn summary(app: &App) -> String {
    match app.held::<Effects>().map_or(0, |e| e.shelf().entries().len()) {
        0 => "No effects written yet".to_string(),
        n => format!("{n} card{} written as code", if n == 1 { "" } else { "s" }),
    }
}

/// `EffectsApp`: the window's body, `width` pixels wide, its long lists as far as they are in view.
fn body(kit: &Kit, app: &App, writing: Option<&Writing>, width: i32) -> Node {
    let Some(sheet) = Sheet::of(kit, app, writing) else { return Node::space() };
    let e = sheet.m;
    let at = usize::from(e.pane.tab == Tab::Goldfish);
    let mut parts = vec![sheet.flush(sheet.choice_row(Some(at), &["Library", "Goldfish"], TAB))];
    match e.pane.tab {
        Tab::Goldfish => parts.push(sheet.goldfish(width)),
        Tab::Library => {
            if !app.settings().ai.enabled {
                parts.push(sheet.words("Ai is off: the library below is read, and nothing new can be asked for."));
            }
            if let Some(why) = &e.problem {
                parts.push(sheet.words(&format!("The library could not be read: {why}")));
            } else if !e.loaded {
                parts.push(kit.working("Reading the library", None));
            }
            let b = &app.builder.deck;
            if b.main.len() + b.extra.len() + b.side.len() > 0 {
                parts.push(sheet.deck_section(width - 2 * kit.px(INSIDE)));
                // Two lines between the deck and the library, where a rule stood.
                parts.push(sheet.gap(tokens().grid.line as f32));
            }
            parts.push(sheet.library_section(width - 2 * kit.px(INSIDE)));
        }
    }
    let pad = kit.px(INSIDE);
    let column = sheet.column(16.0, parts).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(pad, pad, pad, pad)]);
    sheet.scrolled(column, BODY).outside(vec![Modifier::FillMaxWidth])
}

/// The program: what is being written in its window.
#[derive(Default)]
pub(super) struct Program {
    /// The field that has the keys.
    pub writing: Option<Writing>,
    /// The last result put on show and the hands last listed, brought into sight as each came.
    brought: (u32, Option<HandPick>),
}

/// The box called `name` brought into sight as little as shows it (`BringIntoViewRequester`). Whether the page moved.
fn bring(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    let (Some(at), Some(view)) = (drawn.placed.whole(name), drawn.placed.whole(BODY)) else { return false };
    let Some((scroll, most)) = drawn.placed.scroll(BODY) else { return false };
    let (above, below) = (at[1] - view[1], at[3] - view[3]);
    // All of it in sight, or it is taller than the page and fills it.
    let by = match (above >= 0.0, below <= 0.0) {
        (true, true) | (false, false) => return false,
        _ if above.abs() < below.abs() => above,
        _ => below,
    };
    app.scrolls.insert(BODY.to_string(), (scroll as f32 + by).clamp(0.0, most as f32));
    true
}

/// A card and a key after what a press is called.
fn of(name: &str) -> Option<(i32, &str)> {
    let (card, key) = name.split_once(':')?;
    Some((card.parse().ok()?, key))
}

/// `why` put in the box of a warning, or the box put away.
fn set_why(app: &mut App, card: i32, key: &str, why: Option<&str>) {
    app.with(|e: &mut Effects, _| {
        let whys = &mut e.pane.whys;
        whys.retain(|((c, k), _)| (*c, k.as_str()) != (card, key));
        whys.extend(why.map(|why| ((card, key.to_string()), why.to_string())));
    });
}

/// A warning accepted for the reason in its box, when there is one.
fn accept(app: &mut App, card: i32, key: &str) {
    let took = app.with(|e: &mut Effects, app| {
        let why = e.why(card, key).unwrap_or_default().to_string();
        e.accept(app, card, key, &why)
    });
    if took {
        set_why(app, card, key, None);
    }
}

/// What a press on the page does. Whether it was one of its.
fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    if name.starts_with(goldfish::FISH) {
        return goldfish::chose(app, name);
    }
    if coverage::chose(app, name, goldfish::coverage_of) {
        return true;
    }
    let code = |prefix: &str| name.strip_prefix(prefix).and_then(|code| code.parse::<i32>().ok());
    if let Some(at) = name.strip_prefix(TAB) {
        app.with(|e: &mut Effects, _| e.pane.tab = if at == "1" { Tab::Goldfish } else { Tab::Library });
    } else if name == SCOPE {
        app.menu = deck::scope_menu(app, drawn.under_choice(SCOPE));
    } else if let Some(code) = code(CARD) {
        app.desk.viewing = app.builder.cards.by_id(CardId(code)).map(|card| card.id);
    } else if let Some(code) = code(OUT) {
        app.with(|e: &mut Effects, _| {
            let left = &mut e.pane.left;
            if left.contains(&code) { left.retain(|c| *c != code) } else { left.push(code) }
        });
    } else if name == BACK {
        app.with(|e: &mut Effects, _| e.pane.left = Vec::new());
    } else if name == WRITE || name.starts_with(REPAIR) {
        coverage::not_written(app);
    } else if name.starts_with(ABOUT) {
        app.missing("Asking Ai about an effect");
    } else if let Some((card, key)) = name.strip_prefix(ACCEPT).and_then(of) {
        set_why(app, card, key, Some(""));
    } else if let Some((card, key)) = name.strip_prefix(CANCEL).and_then(of) {
        set_why(app, card, key, None);
    } else if let Some((card, key)) = name.strip_prefix(ACCEPTED).and_then(of) {
        accept(app, card, key);
    } else if let Some((card, key)) = name.strip_prefix(WITHDRAW).and_then(of) {
        app.with(|e: &mut Effects, app| e.withdraw(app, card, key));
    } else {
        return false;
    }
    true
}

/// What the field called `name` says.
fn kept(app: &App, name: &str) -> Option<String> {
    let runs = app.held::<GoldfishRuns>();
    match name {
        goldfish::SEED_FIELD => return runs.map(|g| g.seed_text.clone()),
        target::NAME_FIELD => return Some(runs?.editing.as_ref()?.draft.name.clone()),
        _ => {}
    }
    let (card, key) = of(name.strip_prefix(WHY)?)?;
    app.held::<Effects>()?.why(card, key).map(String::from)
}

/// `said` put in the field called `name`.
fn write(app: &mut App, name: &str, said: &str) {
    if name == goldfish::SEED_FIELD {
        let takes = |c: &char| *c == '-' || u16::try_from(u32::from(*c)).is_ok_and(kotlin::is_digit);
        app.with(|g: &mut GoldfishRuns, _| g.seed_text = said.chars().filter(takes).take(18).collect());
    } else if name == target::NAME_FIELD {
        target::call(app, said);
    }
    if let Some((card, key)) = name.strip_prefix(WHY).and_then(of) {
        set_why(app, card, key, Some(said));
    }
}

/// Enter in the field called `name`.
fn submit(app: &mut App, name: &str) {
    if let Some((card, key)) = name.strip_prefix(WHY).and_then(of) {
        accept(app, card, key);
    }
}

/// An input for what is being written. Whether it took it.
fn wrote(app: &mut App, writing: &mut Option<Writing>, input: &Input<'_>) -> bool {
    let Some(w) = writing else { return false };
    match w.takes(input) {
        Wrote::Nothing => return false,
        Wrote::Moved => {}
        Wrote::Done => {
            let name = w.name.clone();
            submit(app, &name);
            // A reason that was refused is still there to be put right.
            if !name.starts_with(WHY) || kept(app, &name).is_none() {
                *writing = None;
            }
        }
        Wrote::Changed => {
            let (name, said) = (w.name.clone(), w.field.text().to_string());
            write(app, &name, &said);
            if let Some(kept) = kept(app, &name) {
                w.kept(kept);
            }
        }
    }
    true
}

/// The app on `tab`, from wherever it was asked for (`Effects.show`).
pub(super) fn show(app: &mut App, tab: Tab) {
    app.go(PageId::World, None);
    on_worlds(app, |w, _| w.desk.open(&BuiltInApp::Effects.app()));
    app.with(|e: &mut Effects, _| e.pane.tab = tab);
}

/// Whether the press called `name` is of this window.
pub(super) fn owns(name: &str) -> bool {
    [OWN, goldfish::FISH, coverage::COVERAGE].iter().any(|own| name.starts_with(own))
}

impl Program {
    /// The window's body, `size` pixels.
    pub fn body(&self, kit: &Kit, app: &App, size: (i32, i32)) -> Node {
        let make = || body(kit, app, self.writing.as_ref(), size.0);
        app.held::<Effects>().map_or_else(make, |e| e.rows.page(size, make))
    }

    /// Its window opened: nothing is being written in it, and only what comes from now on is brought into sight.
    pub fn open(&mut self, app: &mut App) {
        self.writing = None;
        app.with(|e: &mut Effects, _| e.pane.whys = Vec::new());
        self.brought = app.with(|g: &mut GoldfishRuns, _| (g.reveal, g.picked));
    }

    /// The deck it reads and what it brings into sight, once drawn. Whether that changed what is drawn.
    pub fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let mut changed = app.with(|e: &mut Effects, app| e.read_deck(app));
        changed |= app.with(|g: &mut GoldfishRuns, app| g.read_deck(app));
        if app.held::<Effects>().is_none_or(|e| e.pane.tab != Tab::Goldfish) {
            return changed;
        }
        let Some(g) = app.held::<GoldfishRuns>() else { return changed };
        let now = (g.reveal, g.picked);
        if now != self.brought {
            let name = if now.0 == self.brought.0 { goldfish::LISTED } else { goldfish::RESULT };
            self.brought = now;
            changed |= bring(app, drawn, name);
        }
        changed
    }

    /// Typing, and the editing keys, for its field. Whether they were its.
    pub fn typed(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        wrote(app, &mut self.writing, input)
    }

    /// A press of its own.
    pub fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) {
        self.writing = None;
        if name.starts_with(FIELD) {
            self.writing = Some(Writing::new(name, &kept(app, name).unwrap_or_default(), false));
        } else {
            chose(app, drawn, name);
        }
    }
}
