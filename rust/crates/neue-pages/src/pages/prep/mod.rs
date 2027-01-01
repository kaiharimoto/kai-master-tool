//! `05 Prep` (`PrepPage.kt`): an event prepared for, in the order it is: the event itself and whether the deck is ready for
//! it, the games practised against its field, the siding plans drilled until they are known, the decklist to hand in, and the
//! day. Every number is read from [`crate::prep`], which Format's event reads too.

mod day;
mod decklist;
mod drills;
mod ledger;
mod plan;
mod practice;

pub use decklist::is_alone as list_is_alone;
pub(super) use plan::{call_words, cut_words, games_words, practise};

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::kotlin;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::{DeckWeb, PrepEvent, TestGame};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use crate::desk::{Input, Outcome};
use crate::parts::{self, Writing, Wrote, figures};
use crate::prep::{self, Prep as Kept, Tab};
use crate::shell::{App, Bar, Claim, Drawn, Field, Page, PageId, Room};
use crate::webs::Webs;

const NEW: &str = "prep:new";
/// An event in the list, by its id; a tab, by its place.
const EVENT: &str = "prep:event:";
const TAB: &str = "prep:tab:";
/// What every field of the page is called, before what it is of.
const FIELD: &str = "prep:in:";
/// The page's scrolling box, the list of events' and the tabs' where they run off a phone.
const BODY: &str = "scroll:prep";
const EVENTS: &str = "scroll:prep:events";
const TABS: &str = "scroll:across:prep:tabs";
/// The least a page is wide, in dp at letters of their own size, for the bar to hold the five tabs beside its name and actions.
const TABS_IN_BAR: f32 = 1060.0;

/// Sizes in dp: the page's edges on the desk and on a phone, between its parts, and where two columns stand side by side.
const ACROSS: f32 = 24.0;
const PHONE_ACROSS: f32 = 16.0;
const APART: f32 = 16.0;
const WIDE: f32 = 900.0;

/// The page. What is chosen on a tab is let go when another is turned to, as Kotlin's composition lets it go.
#[derive(Default)]
pub(super) struct Prep {
    writing: Option<Writing>,
    /// What the tabs' own choices were made for: the tab, the event and its deck.
    on: Option<(Tab, Option<String>, Option<String>)>,
    log: practice::Log,
    drill: drills::Drills,
    /// The round being mended, by its game's id: who and how, chosen below, are of that round while there is one.
    mending: Option<String>,
    /// Who the next round was against when that began, given back as it ends.
    waits: String,
    /// The deck expected in the field, as it is typed.
    expected: String,
}

impl Page for Prep {
    fn id(&self) -> PageId {
        PageId::Prep
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let Some(sheet) = Sheet::of(kit, app, self) else {
            let new = kit.action("New event", PRIMARY).pressing(Press::new(NEW)).outside(vec![kit.flush_start()]);
            let line = "Add the event you are preparing for: its date, its size and the field you expect. Then practise \
                        against the field, drill your siding plans and print your decklist here.";
            return parts::empty_scrolls(kit, app, parts::empty(kit, "No event yet.", line, Some(new)));
        };
        sheet.draw(room)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        let Some(sheet) = Sheet::of(kit, app, self) else { return Bar::Claim(Claim::default()) };
        Bar::Claim(Claim {
            subject: Some(untitled(&sheet.event.name).to_string()),
            after: if sheet.tabs_in_bar(room) { vec![sheet.tabs()] } else { Vec::new() },
            actions: vec![sheet.new_event()],
            ..Claim::default()
        })
    }

    fn open(&mut self, app: &mut App, _about: Option<&str>) {
        *self = Prep::default();
        app.with(|webs: &mut Webs, app| webs.reread(app));
        app.with(|prep: &mut Kept, _| prep.look_again());
        self.follow(app);
    }

    fn close(&mut self, _app: &mut App) {
        *self = Prep::default();
    }

    fn typing(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.name.as_str())
    }

    fn many_lines(&self) -> bool {
        self.writing.as_ref().is_some_and(Writing::many_lines)
    }

    fn edits(&mut self, _app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn unwinds(&self, _app: &App, flags: &mut BackFlags) {
        flags.focus = self.writing.is_some();
    }

    fn unwind(&mut self, _app: &mut App, what: Unwind) {
        if what == Unwind::Focus {
            self.writing = None;
        }
    }

    fn prepare(&mut self, app: &mut App) {
        self.follow(app);
    }

    fn settle(&mut self, app: &mut App, _drawn: &Drawn<'_>) -> bool {
        self.follow(app)
    }

    fn wakes(&self, _app: &App) -> Option<i64> {
        self.drill.wakes()
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        match input {
            Input::Tick => return Outcome { redraw: self.drill.tick(time), ..Outcome::default() },
            Input::Moved(x, y) => return self.drill.hover(drawn.placed.hit(super::board::CARD, x, y)),
            Input::Left => return self.drill.hover(None),
            Input::Pressed(..) if self.writing.take().is_some() => return Outcome::done(),
            _ => {}
        }
        let Some(writing) = &mut self.writing else { return Outcome::default() };
        match writing.takes(&input) {
            Wrote::Nothing => return Outcome::default(),
            Wrote::Moved => {}
            Wrote::Done => {
                let name = self.writing.take().map(|w| w.name.clone()).unwrap_or_default();
                if name == plan::FOE {
                    self.expect(app);
                } else if plan::is_share(&name) {
                    // On to the next deck: a name, its share, a name, its share.
                    self.writing = Some(Writing::new(plan::FOE, &self.expected, false));
                }
            }
            Wrote::Changed => {
                let (name, said) = (writing.name.clone(), writing.field.text().to_string());
                self.wrote(app, &name, &said);
                let kept = self.kept(app, &name);
                if let (Some(writing), Some(kept)) = (&mut self.writing, kept) {
                    writing.kept(kept);
                }
            }
        }
        Outcome::done()
    }

    fn menu(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str, _at: (f32, f32)) -> Outcome {
        self.writing = None;
        if self.drill.take_back(app, name) { Outcome::done() } else { Outcome::default() }
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        let was = self.writing.take();
        let of = |prefix: &str| name.strip_prefix(prefix);
        if name.starts_with(FIELD) {
            let kept = self.kept(app, name).unwrap_or_default();
            // The name an event is given for want of one is written over, never written after.
            let kept = if name == plan::NAME && kept == prep::NEW_EVENT { String::new() } else { kept };
            let mut writing = Writing::new(name, &kept, name == plan::NOTES);
            // So is a day: one is chosen whole as its box is opened, and what is typed stands in its place.
            if name == plan::DATE && was.is_none_or(|was| was.name != name) {
                writing.field.open_whole();
            }
            self.writing = Some(writing);
        } else if plan::adds(name) {
            self.expect(app);
        } else if name == NEW {
            app.with(|prep: &mut Kept, app| prep.new_event(app));
        } else if let Some(id) = of(EVENT) {
            app.with(|prep: &mut Kept, app| prep.select(app, id));
        } else if let Some(tab) = of(TAB).and_then(|at| at.parse::<usize>().ok()).and_then(|at| Tab::ALL.get(at)) {
            app.with(|prep: &mut Kept, _| prep.tab = *tab);
        } else {
            let done = plan::chose(app, drawn, name)
                || self.log.chose(app, name)
                || self.drill.chose(app, name)
                || decklist::chose(app, name)
                || day::chose(self, app, name);
            if !done {
                return Outcome::default();
            }
        }
        self.follow(app);
        Outcome::done()
    }
}

/// A word on its own, the one to press, and one that opens or goes.
const PLAIN: ActionStyle = ActionStyle { primary: false, toggled: None, opens: false, goes: false, disabled: false };
const PRIMARY: ActionStyle = ActionStyle { primary: true, ..PLAIN };
const OPENS: ActionStyle = ActionStyle { opens: true, ..PLAIN };
const GOES: ActionStyle = ActionStyle { goes: true, ..PLAIN };

fn untitled(name: &str) -> &str {
    if kotlin::is_blank(name) { "Untitled event" } else { name }
}

/// A number typed; none for one that is none.
fn number(said: &str, most: usize) -> Option<i32> {
    kotlin::to_int_or_null(&figures(said, most))
}

/// A game with nothing said of it yet.
fn game() -> TestGame {
    neue_core::kotlinx::constant(
        r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#,
    )
}

impl Prep {
    /// The deck named put in the event's field, and its share asked for.
    fn expect(&mut self, app: &mut App) {
        let Some(deck) = plan::expect(app, &self.expected) else { return };
        self.expected = String::new();
        let share = plan::share_field(&deck);
        self.writing = Some(Writing::new(&share, &plan::share_kept(app, &share).unwrap_or_default(), false));
    }

    /// What was chosen for another tab, event or deck let go; and what the tab on show needs asked for. Whether that changes
    /// what is drawn.
    fn follow(&mut self, app: &mut App) -> bool {
        let Some(on) = app.held::<Kept>().map(|prep| {
            let event = prep.active();
            (prep.tab, event.map(|e| e.id.clone()), event.and_then(|e| e.deck_id.clone()))
        }) else {
            return false;
        };
        let was = self.on.replace(on.clone());
        let changed = was.as_ref() != Some(&on);
        let (tab, event, deck) = was.map_or((true, true, true), |w| (w.0 != on.0, w.1 != on.1, w.2 != on.2));
        if tab {
            self.log = practice::Log::default();
            self.drill = drills::Drills::default();
        }
        if tab || event {
            self.expected = String::new();
            self.mended(app);
        }
        // One taken out of the log is no longer there to mend.
        let gone = |id: &String| app.held::<Kept>().is_none_or(|prep| !prep.doc().games.iter().any(|g| g.id == *id));
        if self.mending.as_ref().is_some_and(gone) {
            self.mended(app);
        }
        self.log.moved(event, deck);
        let drills = on.0 == Tab::Drills && self.drill.follow(app, deck);
        if matches!(on.0, Tab::Plan | Tab::Decklist) {
            plan::ask(app);
        }
        changed || drills
    }

    /// No round is being mended, and what was written of it goes.
    fn mended(&mut self, app: &mut App) {
        if self.mending.take().is_some() {
            let waits = std::mem::take(&mut self.waits);
            app.with(|prep: &mut Kept, _| prep.set_against(&waits));
        }
    }

    /// What the field called `name` says when nothing is being typed in it.
    fn kept(&self, app: &App, name: &str) -> Option<String> {
        let prep = app.held::<Kept>()?;
        if name == plan::FOE {
            return Some(self.expected.clone());
        }
        if plan::is_share(name) {
            return plan::share_kept(app, name);
        }
        let log = self.log.kept(name).or_else(|| (name == day::AGAINST).then(|| prep.against().to_string()));
        log.or_else(|| decklist::kept(prep.doc(), name)).or_else(|| plan::kept(prep.active()?, name))
    }

    fn wrote(&mut self, app: &mut App, name: &str, said: &str) {
        if name == day::AGAINST {
            app.with(|prep: &mut Kept, _| prep.set_against(said));
        } else if name == plan::FOE {
            self.expected = said.to_string();
        } else if !self.log.wrote(name, said) && !decklist::wrote(app, name, said) {
            plan::wrote(app, name, said);
        }
    }
}

/// The page being drawn, on the event being prepared for.
struct Sheet<'a> {
    kit: &'a Kit,
    app: &'a App,
    prep: &'a Kept,
    webs: &'a Webs,
    page: &'a Prep,
    event: &'a PrepEvent,
    /// The web that is its field, and the deck played.
    web: Option<&'a DeckWeb>,
    mine: Option<&'a StoredDeck>,
    phone: bool,
    today: String,
}

/// An opponent to log against: a web's deck by its id, or a name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Foe {
    key: String,
    name: String,
    share: Option<i32>,
}

/// The decks of the event's web but the person's own (`foes`).
fn foes(webs: &Webs, web: Option<&DeckWeb>, mine: Option<&str>) -> Vec<Foe> {
    let entries = web.map(|w| w.entries.as_slice()).unwrap_or_default();
    let one = |id: &str, share| webs.deck(id).map(|d| Foe { key: id.to_string(), name: d.entry.name.clone(), share });
    entries.iter().filter(|e| Some(&*e.deck_id) != mine).filter_map(|e| one(&e.deck_id, e.share)).collect()
}

/// What the event being prepared for is on: its field, and the deck played while it is still kept.
fn stands<'a>(prep: &'a Kept, webs: &'a Webs) -> Option<(&'a PrepEvent, Option<&'a DeckWeb>, Option<&'a StoredDeck>)> {
    let event = prep.active()?;
    let mine = event.deck_id.as_deref().and_then(|id| webs.deck(id));
    Some((event, webs.library().by_id(event.web_id.as_deref()), mine))
}

impl<'a> Sheet<'a> {
    fn of(kit: &'a Kit, app: &'a App, page: &'a Prep) -> Option<Self> {
        let (prep, webs) = (app.held::<Kept>()?, app.held::<Webs>()?);
        let (event, web, mine) = stands(prep, webs)?;
        let phone = app.builder.form.phone();
        Some(Sheet { kit, app, prep, webs, page, event, web, mine, phone, today: prep.today() })
    }

    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    fn unit(&self, n: i32) -> i32 {
        self.px((tokens().grid.unit * n) as f32)
    }

    /// Parts one under another, `gap` dp apart, as wide as there is room for.
    fn column(&self, gap: f32, parts: Vec<Node>) -> Node {
        Node::column(self.px(gap), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// Words that wrap, the first of them at the edge (`FlowRow(Modifier.flushStart())`), `gaps` dp apart.
    fn flow(&self, gaps: (f32, f32), parts: Vec<Node>) -> Node {
        Node::flow(self.px(gaps.0), Along::Start, self.px(gaps.1), parts).outside(vec![self.kit.flush_start()])
    }

    /// A row that scrolls sideways where it does not fit, called `name`.
    fn sideways(&self, name: &str, row: Node) -> Node {
        row.outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Named(name.to_string()),
            Modifier::HorizontalScrolled(self.app.scrolled(name)),
        ])
    }

    /// `Choice.row`: every option in its place, each called `prefix` and its place.
    fn choice(&self, chosen: Option<usize>, options: &[&str], prefix: &str) -> Node {
        let one = |(i, words): (usize, &&str)| self.one_of(chosen == Some(i), words, &format!("{prefix}{i}"));
        self.kit.across(0, options.iter().enumerate().map(one).collect())
    }

    /// One of them.
    fn one_of(&self, on: bool, words: &str, name: &str) -> Node {
        self.kit.chosen_word(words, on, on).pressing(Press::new(name))
    }

    /// `Pick`: a word that is chosen or not, and its count.
    fn pick(&self, (words, count): (&str, Option<&str>), on: bool, press: Press) -> Node {
        let style = ActionStyle { toggled: Some(on), ..PLAIN };
        let mut row = vec![self.kit.action(words, style).pressing(press)];
        row.extend(count.map(|n| self.kit.label(n, true)));
        Node::row(0, Bias::CENTER, row)
    }

    /// `Head`: a field's name, and what it wants beside it.
    fn head(&self, words: &str, hint: Option<&str>) -> Node {
        let kit = self.kit;
        let hint = hint.map_or_else(Node::space, |hint| {
            kit.nu_text(hint, Role::Label, kit.colors.quiet, Some(3), TextAlign::Right)
        });
        let gutter = self.px(tokens().grid.gutter as f32);
        Node::row(gutter, Bias::START, vec![kit.label(words, false), hint.weighted(1.0, true)])
            .with(Modifier::FillMaxWidth)
    }

    /// A field called `name`, on a line of its own; `called` the words that stand over it, which are its name to a reader.
    fn field(&self, name: &str, called: &str, placeholder: &str) -> Node {
        let kept = self.page.kept(self.app, name).unwrap_or_default();
        let (said, caret) = parts::written(self.page.writing.as_ref(), name, &kept);
        let field = self.kit.field_typed(said, None, placeholder, caret, None);
        let is = Modifier::Is(Box::new(Is::a(What::Field).called(called)));
        field.outside(vec![Modifier::FillMaxWidth, is, Modifier::Press(Press::field(name))]).named(name)
    }

    /// The same for a few figures, 96 dp wide on a control's line.
    fn dense(&self, name: &str, called: &str, placeholder: &str) -> Node {
        let kept = self.page.kept(self.app, name).unwrap_or_default();
        let (said, caret) = parts::written(self.page.writing.as_ref(), name, &kept);
        let field = self.kit.dense_typed(said, placeholder, caret);
        let is = Modifier::Is(Box::new(Is::a(What::Field).called(called)));
        field.outside(vec![Modifier::Width(self.px(96.0)), is, Modifier::Press(Press::field(name))]).named(name)
    }

    /// The same, no wider than a deck's name wants.
    fn named_deck(&self, name: &str, placeholder: &str) -> Node {
        self.field(name, placeholder, placeholder).outside(vec![Modifier::WidthIn(0, self.px(360.0))])
    }

    fn quiet(&self, words: &str) -> Node {
        self.kit.words(words, false, true)
    }

    fn words(&self, words: &str) -> Node {
        self.kit.words(words, false, false)
    }

    fn act(&self, words: &str, style: ActionStyle, name: &str) -> Node {
        self.kit.action(words, style).pressing(Press::new(name))
    }

    fn new_event(&self) -> Node {
        let press = Press::new(NEW).caption("A new event, a fortnight out");
        self.kit.action("New event", OPENS).pressing(press)
    }

    fn tabs(&self) -> Node {
        let at = Tab::ALL.iter().position(|tab| *tab == self.prep.tab);
        self.choice(at, &Tab::ALL.map(Tab::title), TAB)
    }

    /// Whether the bar has room for the tabs beside the event's name; on the page they scroll sideways.
    fn tabs_in_bar(&self, room: Room) -> bool {
        !self.phone && room.width >= self.px(TABS_IN_BAR * self.kit.text_scale)
    }

    fn draw(&self, room: Room) -> Node {
        let list = if self.phone { 0 } else { self.px(2.0 * 104.0 + 16.0) + self.px(24.0) };
        let across = self.px(if self.phone { PHONE_ACROSS } else { ACROSS });
        let width = room.width - list - 2 * across;
        let mut lines = Vec::new();
        if self.phone {
            let mut events: Vec<Node> = self
                .prep
                .doc()
                .events
                .iter()
                .map(|e| {
                    let press = Press::new(format!("{EVENT}{}", e.id)).caption("Open");
                    let style = ActionStyle { toggled: Some(e.id == self.event.id), ..PLAIN };
                    self.kit.action(untitled(&e.name), style).pressing(press)
                })
                .collect();
            events.push(self.new_event());
            lines.push(self.flow((0.0, 0.0), events));
        }
        lines.push(self.about());
        if !self.tabs_in_bar(room) {
            // Five tabs run off a narrow phone.
            lines.push(self.sideways(TABS, self.tabs()));
        }
        lines.push(match self.prep.tab {
            Tab::Plan => plan::tab(self, width),
            Tab::Practice => practice::tab(self, width),
            Tab::Drills => drills::tab(self, width),
            Tab::Decklist => decklist::tab(self, width),
            Tab::Day => day::tab(self, width),
        });
        let down = self.px(APART);
        let page = self
            .column(APART, lines)
            .with(Modifier::Padding(across, down, across, down))
            .outside(vec![Modifier::FillMaxSize, Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(BODY))])
            .named(BODY);
        if self.phone {
            return page;
        }
        Node::row(0, Bias::START, vec![self.events(list), page.weighted(1.0, true)]).with(Modifier::FillMaxSize)
    }

    /// The event in a line; and its name over it where no bar has it.
    fn about(&self) -> Node {
        let kit = self.kit;
        let e = self.event;
        let days = prep_plan::days_between(Some(&self.today), Some(&e.date));
        let said = [
            Some(e.date.clone()).filter(|date| !kotlin::is_blank(date)),
            days.map(prep_plan::days_words),
            Some(format!("Tier {}", e.tier)),
            (e.attendance > 0).then(|| format!("{} players", e.attendance)),
            self.web.map(|w| format!("field: {}", w.name)),
            self.mine.map(|d| format!("deck: {}", d.entry.name)),
        ];
        let said: Vec<String> = said.into_iter().flatten().collect();
        let mut lines = Vec::new();
        if self.phone {
            lines.push(
                kit.nu_text(untitled(&e.name), Role::Title, kit.colors.ink, Some(2), TextAlign::Left)
                    .is(Is::a(What::Heading)),
            );
        }
        lines.push(kit.nu_text(&said.join(" \u{b7} "), Role::Label, kit.colors.ink, Some(2), TextAlign::Left));
        Node::column(self.unit(1), Bias::START, lines)
    }

    /// The events down the left, how far off each is.
    fn events(&self, width: i32) -> Node {
        let kit = self.kit;
        let mut lines = vec![kit.section("Events")];
        for e in &self.prep.doc().events {
            let open = e.id == self.event.id;
            let mut row = vec![
                kit.nu_text(
                    untitled(&e.name),
                    Role::Text,
                    if open { kit.colors.ink } else { kit.colors.quiet },
                    Some(1),
                    TextAlign::Left,
                )
                .weighted(1.0, true),
            ];
            row.extend(prep_plan::days_between(Some(&self.today), Some(&e.date)).map(|days| {
                let words = match days {
                    1 => "1 day".to_string(),
                    0.. => format!("{days} days"),
                    _ => "past".to_string(),
                };
                kit.label(&words, !open)
            }));
            let press = Press::labelled(format!("{EVENT}{}", e.id), untitled(&e.name));
            lines.push(Node::row(self.unit(2), Bias::CENTER, row).outside(vec![
                Modifier::Is(Box::new(Is::a(What::Choice).on(open).called(untitled(&e.name)))),
                Modifier::FillMaxWidth,
                Modifier::HeightIn(self.px(tokens().grid.line as f32), neue_kit::layout::INFINITY),
                Modifier::Press(if open { press } else { press.caption("Open") }),
            ]));
        }
        let margin = self.px(tokens().grid.margin as f32);
        Node::column(0, Bias::START, lines)
            .with(Modifier::Padding(margin, margin, 0, 0))
            .outside(vec![
                Modifier::Width(width),
                Modifier::FillMaxHeight,
                Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(EVENTS)),
            ])
            .named(EVENTS)
    }

    /// Whether two columns stand side by side in `width` pixels.
    fn beside(&self, width: i32) -> bool {
        width as f32 / self.kit.density >= WIDE
    }

    /// Two parts side by side on a wide page, one under the other on another.
    fn two(&self, width: i32, first: Node, second: Node) -> Node {
        let gap = self.px(24.0);
        if self.beside(width) {
            Node::row(gap, Bias::START, vec![first.weighted(1.0, true), second.weighted(1.0, true)])
                .with(Modifier::FillMaxWidth)
        } else {
            Node::column(gap, Bias::START, vec![first, second]).with(Modifier::FillMaxWidth)
        }
    }
}

/// Goes to the Siding page on the event's deck, `against` a deck of its field where one is given.
fn side(app: &mut App, against: Option<&str>) {
    let Some(id) = app.held::<Kept>().and_then(|prep| prep.active()?.deck_id.clone()) else { return };
    app.with(|webs: &mut Webs, app| webs.side(app, &id, against));
}

/// A game kept, and the deck's print as it was played.
fn played(app: &App, mine: Option<&StoredDeck>) -> Option<String> {
    prep::print_of(app, crate::webs::deck_of(app, mine?))
}
