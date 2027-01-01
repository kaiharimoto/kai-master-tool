//! The Legality drawer (`Drawers.kt`): what the deck is checked against (`RulesPicker`: the Forbidden & Limited list as of a
//! day, or Genesys under a points cap), then what fails it and what is worth a look, each with the way to the card.

use neue_core::deck::deck_validator::{DeckIssue, IssueSeverity};
use neue_core::deck::legality;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;
use neue_core::prep::dates::parse_day;
use neue_core::stored::generated::{NeueTheme, PrepDoc};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::text::Caret;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::{BuilderState, Form, Selection, section_word};
use crate::desk::Input;
use crate::menus::Ask;
use crate::parts::{self, Writing, Wrote, figures};
use crate::phone::PoolStop;
use crate::prep::Prep;
use crate::shell::{After, App, Dialog, Field, Stands};

/// What Show is called: `show:<section>:<card>`.
const SHOW: &str = "show:";

/// Which of the two it is checked against: `rules:list`, `rules:genesys`.
const LIST: &str = "rules:list";
const GENESYS: &str = "rules:genesys";
/// The points cap's field, and the day's.
pub(crate) const CAP: &str = "rules:cap";
const DAY: &str = "rules:day";
/// Android's calendar asked for.
const PICK: &str = "rules:pick";
/// The day it is read on: `rules:on:today`, `rules:on:day`, `rules:on:event`.
const ON: &str = "rules:on:";

/// The points a cap may be (`NeuePreferences.MIN_GENESYS_CAP`, `MAX_GENESYS_CAP`).
const CAPS: std::ops::RangeInclusive<i32> = 10..=1000;
/// The dearest cards of a deck, how many of them are named (`GenesysPoints`).
const DEAREST: usize = 5;

/// The drawer.
pub(crate) struct Legality {
    /// The day of the event Prep is preparing for, when it has one.
    event: Option<String>,
    /// The cap as it is typed.
    cap: String,
    /// The day as it is typed.
    day: String,
    /// Whether a day is being chosen, before there is one.
    picking: bool,
    /// The field with the keys.
    writing: Option<Writing>,
}

/// `DayMode`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Today,
    Day,
    Event,
}

/// The event a day is most likely wanted for (`eventForRules`): the one being prepared for, else the next one, when its date
/// is a day.
fn event(doc: &PrepDoc, today: &str) -> Option<String> {
    let active = doc.active.as_ref().and_then(|id| doc.events.iter().find(|e| e.id == *id));
    let ahead = doc.events.iter().filter(|e| kotlin::compare(&e.date, today).is_ge());
    let next = || ahead.reduce(|a, b| if kotlin::compare(&b.date, &a.date).is_lt() { b } else { a });
    active.or_else(next).map(|e| e.date.clone()).filter(|date| legality::is_date(date))
}

impl Legality {
    /// The drawer over what the settings say now.
    pub fn new(app: &App) -> Self {
        let doc = app.held::<Prep>().map(Prep::doc);
        let event = doc.and_then(|doc| event(doc, &app.builder.today));
        let settings = app.settings();
        let mut drawer = Legality {
            event,
            cap: settings.genesys_cap.to_string(),
            day: String::new(),
            picking: false,
            writing: None,
        };
        if drawer.mode(app) == Mode::Day {
            drawer.day.clone_from(&app.settings().legal_as_of);
        }
        drawer
    }

    /// Opened over the page.
    pub fn open(app: &mut App) {
        let drawer = Legality::new(app);
        app.open_dialog(drawer);
    }

    fn mode(&self, app: &App) -> Mode {
        let kept = &app.settings().legal_as_of;
        if kotlin::is_blank(kept) {
            if self.picking { Mode::Day } else { Mode::Today }
        } else if !self.picking && self.event.as_ref() == Some(kept) {
            Mode::Event
        } else {
            Mode::Day
        }
    }

    /// The words of the field with the keys taken in: a cap once it is a number in range, a day once it is a whole one, so
    /// typing never checks a half-written one.
    fn wrote(&mut self, app: &mut App, wrote: Wrote) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed if writing.name == CAP => {
                self.cap = cap_typed(app, writing);
            }
            Wrote::Changed => {
                writing.kept(writing.field.text().chars().take(10).collect());
                self.day = writing.field.text().to_string();
                if let Some(day) = parse_day(&self.day) {
                    app.update_settings(|s| s.legal_as_of = day);
                }
            }
        }
        true
    }

    /// `RulesPicker`.
    fn picker(&self, kit: &Kit, app: &App) -> Node {
        let genesys = app.settings().genesys;
        let px = |dp: f32| kit.px(dp);
        let one = |words: &str, name: &str, on: bool| kit.chosen_word(words, on, on).pressing(Press::new(name));
        let against = vec![one("Forbidden & Limited", LIST, !genesys), one("Genesys", GENESYS, genesys)];
        let mut parts = vec![kit.section("Check against"), Node::flow(0, Along::Start, 0, against)];
        if genesys {
            parts.push(cap_head(kit).outside(vec![Modifier::Padding(0, px(8.0), 0, 0)]));
            let (said, caret) = parts::written(self.writing.as_ref(), CAP, &self.cap);
            parts.push(cap_field(kit, said, caret));
            parts.extend(points(kit, &app.builder));
        }
        self.day_picker(kit, app, &mut parts);
        let (across, down) = (px(24.0), px(16.0));
        Node::column(px(10.0), Bias::START, parts)
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(across, down, across, down))
    }

    /// "Lists and cards as of" (`DayPicker`): Today, A day, or the event's; the field only for A day, with the day it read in
    /// words under it.
    fn day_picker(&self, kit: &Kit, app: &App, parts: &mut Vec<Node>) {
        let mode = self.mode(app);
        let over = Modifier::Padding(0, kit.px(8.0), 0, 0);
        parts.push(kit.section("Lists and cards as of").outside(vec![over]));
        let mut modes = vec![(Mode::Today, "today", "Today".to_string()), (Mode::Day, "day", "A day".to_string())];
        if let Some(day) = &self.event {
            modes.push((Mode::Event, "event", format!("Event \u{b7} {}", legality::readable(day))));
        }
        let modes = modes.into_iter().map(|(m, name, words)| {
            let on = m == mode;
            kit.chosen_word(&words, on, on).pressing(Press::new(format!("{ON}{name}")))
        });
        parts.push(kit.across(0, modes.collect()));
        if mode == Mode::Day && app.android {
            parts.push(picked_day(kit, &app.settings().legal_as_of));
        } else if mode == Mode::Day {
            let (said, caret) = parts::written(self.writing.as_ref(), DAY, &self.day);
            parts.push(field(kit, DAY, (said, caret), "yyyy-mm-dd", 160.0));
            let read = parse_day(&self.day);
            let words = match &read {
                Some(day) => legality::readable(day),
                None if kotlin::is_blank(&self.day) => "Type a day: 2025-05-01, or 20250501.".to_string(),
                None => "Not a day yet: 2025-05-01, or 20250501.".to_string(),
            };
            parts.push(kit.words(&words, false, read.is_none()));
        }
        let rules = app.builder.rules();
        let words = if rules.genesys_cap.is_some() {
            "No Forbidden & Limited list; TCG cards released by then; no Link or Pendulum monsters.".to_string()
        } else if let Some(name) = &rules.list_name {
            format!("The {name}, from Yugipedia (CC BY-SA), and the cards released by then.")
        } else if rules.as_of.is_some() {
            "The cards released by then.".to_string()
        } else {
            "The current Forbidden & Limited List, and the cards released so far.".to_string()
        };
        parts.push(kit.words(&words, false, true));
    }
}

/// The day in words, and Android's own calendar to change it: never a field of dashes on a phone's keyboard.
fn picked_day(kit: &Kit, kept: &str) -> Node {
    let read = parse_day(kept);
    let words = read.as_deref().map_or_else(|| "No day chosen yet.".to_string(), legality::readable);
    let change = kit.action(if read.is_some() { "Change" } else { "Choose a day" }, ActionStyle::default());
    let row = vec![kit.words(&words, false, read.is_none()), change.pressing(Press::new(PICK))];
    Node::row(kit.px(12.0), Bias::CENTER, row)
}

/// `pickDay()`: Android's calendar asked for, on the day the rules are read on; a desk has a field.
fn pick_day(app: &mut App) {
    if app.android {
        let settings = app.settings();
        let (opens_on, ink) = (settings.legal_as_of.clone(), settings.theme == NeueTheme::Ink);
        app.asked.push(Ask::PickDay { opens_on, ink });
    }
}

/// The day chosen in Android's calendar, `yyyy-MM-dd`: what the deck is checked against from now on. Anything else is none.
pub fn day_picked(app: &mut App, day: &str) {
    if let Some(day) = parse_day(day) {
        app.update_settings(|s| s.legal_as_of = day);
    }
}

/// The deck's Genesys points against the cap, in words, and the five cards that cost the most (`GenesysPoints`).
fn points(kit: &Kit, state: &BuilderState) -> Option<Node> {
    let r = state.rules().points(&state.deck, |id| state.cards.by_id(id))?;
    let over = r.over();
    let left = if over > 0 { format!("{over} over") } else { format!("{} left", r.cap - r.points) };
    let words = format!("{} / {} \u{b7} {left}", r.points, r.cap);
    let role = if over > 0 { Role::TextMedium } else { Role::Text };
    let said = kit.nu_text(&words, role, kit.colors.ink, None, TextAlign::Left);
    // With large letters the label stood small and against the figure: it is over it there.
    let line = if kit.large() {
        Node::column(0, Bias::START, vec![kit.label("Points", false), said])
    } else {
        Node::row(0, Bias::CENTER, vec![kit.label("Points", false).weighted(1.0, true), said])
    };
    let mut parts = vec![line.with(Modifier::FillMaxWidth)];
    if !r.unknown.is_empty() {
        let n = r.unknown.len();
        let words = format!("{n} card{} with no points known, counted as 0.", if n == 1 { "" } else { "s" });
        parts.push(kit.words(&words, false, true));
    }
    if !r.costs.is_empty() {
        let over = Modifier::Padding(0, kit.px(6.0), 0, 0);
        parts.push(kit.label("Costliest", true).outside(vec![over]));
    }
    for cost in r.costs.iter().take(DEAREST) {
        let total = cost.total();
        let words = match cost.copies {
            n if n > 1 => format!("{n} \u{d7} {} = {total}", cost.each),
            _ => total.to_string(),
        };
        let mut row = vec![kit.words(&cost.name, false, false).weighted(1.0, true), kit.words(&words, false, false)];
        row.push(show(kit, first_with(state, cost.id).map(|section| (section, cost.id))));
        parts.push(Node::row(kit.px(12.0), Bias::CENTER, row).with(Modifier::FillMaxWidth));
    }
    let column = Node::column(kit.px(8.0), Bias::START, parts).with(Modifier::FillMaxWidth);
    Some(column.outside(vec![Modifier::Padding(0, kit.px(6.0), 0, 0)]))
}

/// Its title, which is how it is known to be open.
pub(crate) const TITLE: &str = "Legality";

impl Dialog for Legality {
    fn title(&self, _: &App) -> String {
        TITLE.to_string()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some("What the deck is checked against, and what fails it.".to_string())
    }

    fn stands(&self) -> Stands {
        Stands::Right
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let state = &app.builder;
        let waits = state.unjudged();
        // Nothing is said of a deck whose cards nobody knows yet.
        let issues = if waits.is_some() { Vec::new() } else { state.issues() };
        let mut body = vec![self.picker(kit, app)];
        if let Some(waits) = waits {
            body.push(empty(kit, &format!("{waits}."), "The deck is checked once its cards are here."));
        } else if issues.is_empty() {
            let line = format!("In {}.", state.rules().words());
            body.push(empty(kit, "Legal.", &line));
        }
        let kinds = [(IssueSeverity::Error, "Not legal"), (IssueSeverity::Warning, "Worth a look")];
        let parts = kinds.into_iter().flat_map(|(severity, heading)| {
            let rows: Vec<&DeckIssue> = issues.iter().filter(|issue| issue.severity == severity).collect();
            if rows.is_empty() { Vec::new() } else { listed(kit, state, &rows, heading) }
        });
        body.extend(parts);
        Some(Node::column(0, Bias::START, body))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            LIST | GENESYS => {
                app.update_settings(|s| s.genesys = name == GENESYS);
                return After::Stays;
            }
            CAP => {
                self.writing = Some(Writing::new(CAP, &self.cap, false));
                return After::Stays;
            }
            DAY => {
                self.writing = Some(Writing::new(DAY, &self.day, false));
                return After::Stays;
            }
            PICK => {
                self.picking = true;
                pick_day(app);
                return After::Stays;
            }
            _ => {}
        }
        if let Some(on) = name.strip_prefix(ON) {
            let was = self.mode(app);
            match on {
                "today" if was != Mode::Today => {
                    self.picking = false;
                    app.update_settings(|s| s.legal_as_of = String::new());
                }
                "day" if was != Mode::Day => {
                    self.picking = true;
                    self.day.clone_from(&app.settings().legal_as_of);
                    pick_day(app);
                }
                "event" if was != Mode::Event => {
                    self.picking = false;
                    let day = self.event.clone().unwrap_or_default();
                    app.update_settings(|s| s.legal_as_of = day);
                }
                _ => {}
            }
            return After::Stays;
        }
        let Some((section, id)) = name.strip_prefix(SHOW).and_then(|rest| rest.split_once(':')) else {
            return After::Stays;
        };
        let section = SECTIONS.into_iter().find(|s| section_word(*s) == section);
        if let (Some(section), Ok(id)) = (section, id.parse::<i32>()) {
            let at = app.builder.deck.section(section).iter().position(|card| card.0 == id);
            // Chosen as the card it is, whatever picture it is in.
            let card = app.builder.card_of(CardId(id)).map(|card| card.id);
            if let (Some(at), Some(card)) = (at, card) {
                app.builder.selection = Some(Selection::InDeck(card, section, at));
            }
        }
        // On an upright phone whose pool covers the deck, the card shown would be under it (B1246).
        if app.builder.form == (Form::Phone { tall: true }) && app.builder.prefs.dock == PoolStop::Full {
            app.builder.dock_to(PoolStop::Half);
        }
        After::Closes
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}

impl Legality {
    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input));
        self.wrote(app, wrote)
    }
}

/// A field of the drawer's, `width` dp wide.
fn field(kit: &Kit, name: &str, (said, caret): (&str, Option<Caret>), placeholder: &str, width: f32) -> Node {
    let field = kit.field_typed(said, None, placeholder, caret, None);
    field.outside(vec![Modifier::Width(kit.px(width)), Modifier::Press(Press::field(name))]).named(name)
}

/// What stands over the points cap's field (`GenesysCapField`), here and in the setup.
pub(crate) fn cap_head(kit: &Kit) -> Node {
    let (name, hint) = (kit.label("Points cap", false), kit.label("100 unless the event sets another", true));
    // Beside the hint with large letters the name of the field had no width at all.
    let head = if kit.large() {
        Node::column(0, Bias::START, vec![name, hint])
    } else {
        Node::row(0, Bias::CENTER, vec![name.weighted(1.0, true), hint])
    };
    head.with(Modifier::FillMaxWidth)
}

/// The cap's field, called [`CAP`].
pub(crate) fn cap_field(kit: &Kit, said: &str, caret: Option<Caret>) -> Node {
    field(kit, CAP, (said, caret), "100", 120.0)
}

/// A cap being typed: its digits, four at most, which are what it says, and the cap itself once they are in range.
pub(crate) fn cap_typed(app: &mut App, writing: &mut Writing) -> String {
    writing.kept(figures(writing.field.text(), 4));
    let said = writing.field.text().to_string();
    if let Some(cap) = kotlin::to_int_or_null(&said).filter(|cap| CAPS.contains(cap)) {
        app.update_settings(|s| s.genesys_cap = cap);
    }
    said
}

const SECTIONS: [DeckSection; 3] = [DeckSection::Main, DeckSection::Extra, DeckSection::Side];

/// Nothing to list (`EmptyState`): the verdict, and a line under it.
fn empty(kit: &Kit, title: &str, line: &str) -> Node {
    let grid = tokens().grid;
    let title = kit
        .nu_text(title, Role::Title, kit.colors.ink, Some(3), TextAlign::Left)
        .is(Is::a(What::Heading))
        .outside(vec![Modifier::WidthIn(0, kit.px(672.0))]);
    let line = kit.words(line, false, false).outside(vec![Modifier::WidthIn(0, kit.px(448.0))]);
    let (across, down) = (kit.px(grid.margin as f32), kit.px((grid.line * 2) as f32));
    Node::column(kit.px((grid.unit * 2) as f32), Bias::START, vec![title, line])
        .with(Modifier::Padding(across, down, across, down))
}

/// One severity's issues under its name and their count: a failure said in ink, a note in quiet (`IssueRows`).
fn listed(kit: &Kit, state: &BuilderState, issues: &[&DeckIssue], heading: &str) -> Vec<Node> {
    let grid = tokens().grid;
    let (across, down) = (kit.px(grid.margin as f32), kit.px((grid.unit * 2) as f32));
    let line = |row: Node| row.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, across, down)]);
    let count = kit.label(&issues.len().to_string(), true);
    let mut out = vec![line(Node::row(0, Bias::CENTER, vec![kit.label(heading, false).weighted(1.0, true), count]))];
    for issue in issues {
        let failed = issue.severity == IssueSeverity::Error;
        let said = kit
            .label(if failed { "Failed" } else { "Note" }, !failed)
            .outside(vec![Modifier::Width(kit.px((grid.module / 2) as f32)), Modifier::Padding(0, kit.px(2.0), 0, 0)]);
        let words = |lines| kit.nu_text(&issue.message, Role::Text, kit.colors.ink, Some(lines), TextAlign::Left);
        let way = held(state, issue).map(|at| show(kit, Some(at)));
        if kit.large() {
            // Between the two there was a word's room for it: why a card fails is under them, whole.
            let over = std::iter::once(said).chain(way).collect();
            let over = Node::row(kit.px(grid.gutter as f32), Bias::CENTER, over);
            out.push(line(Node::column(0, Bias::START, vec![over, words(9)])));
            continue;
        }
        let row = [said, words(3).weighted(1.0, true)].into_iter().chain(way).collect();
        out.push(line(Node::row(kit.px(grid.gutter as f32), Bias::START, row)));
    }
    out
}

/// The way to a card the deck holds.
fn show(kit: &Kit, at: Option<(DeckSection, CardId)>) -> Node {
    let (section, id) = at.map_or(("", 0), |(section, id)| (section_word(section), id.0));
    let words = kit.action("Show", ActionStyle { goes: true, ..ActionStyle::default() });
    words.outside(vec![Modifier::Press(Press::new(format!("{SHOW}{section}:{id}")))])
}

fn first_with(state: &BuilderState, id: CardId) -> Option<DeckSection> {
    SECTIONS.into_iter().find(|s| state.deck.section(*s).contains(&id))
}

/// Where the deck holds the card an issue is of: the section it names, else the first that has it (`showInDeck`).
fn held(state: &BuilderState, issue: &DeckIssue) -> Option<(DeckSection, CardId)> {
    let id = issue.card?;
    issue.section.or_else(|| first_with(state, id)).map(|section| (section, id))
}

/// The standing's words in the bar, and what a pointer hears of them (`Standing`, compact).
pub(crate) fn standing(kit: &Kit, state: &BuilderState, keys: Option<&str>) -> Node {
    let rules = state.rules();
    let words = rules.words();
    let waits = state.unjudged().is_some();
    let (issues, notes) = if waits { (0, 0) } else { state.failing() };
    let tip = match (issues, notes) {
        _ if waits => {
            "The deck is checked once the card pool is here. Click to choose what it is checked against".to_string()
        }
        (0, 0) => format!("Legal in {words}. Click to choose what it is checked against"),
        (0, 1) => format!("Legal in {words}, with a note. Click to read"),
        (0, notes) => format!("Legal in {words}, with {notes} notes. Click to read"),
        (1, _) => format!("An issue stops this deck being played in {words}. Click to read them"),
        (issues, _) => format!("{issues} issues stop this deck being played in {words}. Click to read them"),
    };
    let (words, tag) = state.standing_of((issues, notes));
    let marks = [Some(words), tag].into_iter().flatten().map(|words| kit.label(&words, issues == 0));
    let press = Press::new(STANDING).caption("Legality").tip(&tip, keys);
    Node::row(kit.px(tokens().grid.unit as f32), Bias::CENTER, marks.collect()).pressing(press)
}

/// What the standing in the bar is called.
pub(crate) const STANDING: &str = "action:legality";
