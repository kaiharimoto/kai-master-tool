//! Settings (`pages/SettingsPage.kt`, `pages/SettingsNavigator.kt`): the topics down the left in their families, one topic's
//! settings on the right, and a search that finds a setting by its name or by what a person wants done.
//!
//! What is chosen here is changed the moment it is chosen, where the rest of the app changes it. A setting whose part is not
//! in this version yet keeps its place and says so, with nothing to press.
//!
//! - [`rows`]: every topic's settings, and what choosing one does; [`sync`] is Device sync's, [`site`]
//!   Your site's;
//! - [`swarm`]: Heavy Swarm's;
//! - [`lab`]: the harness lab's;
//! - [`seminar`]: the seminars';
//! - [`remote`]: the phone remote's.
//! - [`forms`]: what is written in them.

mod forms;
mod lab;
mod lounge;
mod operator;
mod remote;
mod rows;
mod running;
mod seminar;
mod site;
mod swarm;
mod sync;
mod weak;
mod world;

use forms::{Forms, Line, PLAIN};
pub(crate) use lounge::LoungeStep;

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::kotlin;
use neue_core::settings::settings_catalog::{self as catalog, SettingsFamily, SettingsMatch, SettingsTopic};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::ai::usage;
use crate::cursor;
use crate::desk::{Button, Input, Outcome};
use crate::parts::{self, Writing, Wrote};
use crate::shell::{App, Bar, Claim, Drawn, Field, Page, PageId, Room, bring};

/// The search's field; what is done from the navigator; and what its results and its topics are called, by their place.
const FIND: &str = "settings:find";
const TOPICS: &str = "settings:topics";
const CLEAR: &str = "settings:clear";
const BACK: &str = "settings:back";
const RESULT: &str = "settings:result:";
const FAMILY: &str = "settings:family:";
const TOPIC: &str = "settings:topic:";
/// The boxes that scroll: the topics, the settings, and what was found.
const INDEX: &str = "scroll:settings:index";
const DETAIL: &str = "scroll:settings:detail";
const RESULTS: &str = "scroll:settings:results";
/// What a setting's row is called, by its label.
const ROW: &str = "settings:row:";

/// Under this many dp a page is a phone's (`compact`), from the next its numerals have a module of their own (`wide`), and
/// from the last the settings start on the page's second half.
const COMPACT: f32 = 800.0;
/// The least room, in dp, the search has beside *Topics*.
const SEARCHED: f32 = 140.0;
const WIDE: f32 = 1200.0;
const HALVES: f32 = 1680.0;

/// The page.
pub struct Settings {
    /// The topic open, and the family whose topics are listed.
    topic: SettingsTopic,
    family: SettingsFamily,
    /// What is searched for.
    query: String,
    /// The setting found that is open over the search (`openedResult`).
    opened: Option<SettingsMatch>,
    /// Whether a phone lists its topics in the settings' place (`pickingTopic`).
    picking: bool,
    /// The search's field, while it has the keys.
    writing: Option<Writing>,
    /// What is written in the topic's own fields.
    forms: Forms,
    /// The result the keys are on (`focusResultAt`), and whether it is to be brought into view.
    at: Option<usize>,
    /// What is to be brought into view once it is laid out: the setting asked for, or the result the keys are on.
    bring: Option<String>,
    /// The field that is typed in and held beside the page, by a part of its own: it too is brought out from under the soft keyboard.
    beside: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            topic: SettingsTopic::Display,
            family: SettingsFamily::Appearance,
            query: String::new(),
            opened: None,
            picking: false,
            writing: None,
            forms: Forms::default(),
            at: None,
            bring: None,
            beside: None,
        }
    }
}

/// Where the page's parts stand (`SettingsNavigator`'s own measures), in dp.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Measures {
    compact: bool,
    wide: bool,
    margin: f32,
    /// How wide the topics are, beside the settings.
    index: f32,
    /// How far in a topic's settings stand from its numeral.
    inset: f32,
}

impl Measures {
    fn of(phone: bool, width: f32) -> Self {
        let grid = tokens().grid;
        let span = |n: i32| (n * grid.module + (n - 1) * grid.gutter) as f32;
        let compact = phone || width < COMPACT;
        let wide = !compact && width >= WIDE;
        let margin = if compact { grid.phone_margin } else { grid.margin } as f32;
        Measures {
            compact,
            wide,
            margin,
            index: match () {
                () if width >= HALVES => span(8) - (grid.pane * 2) as f32,
                () if width >= WIDE => span(4) - grid.gutter as f32,
                () => span(2),
            },
            inset: match () {
                () if wide => (grid.module + grid.gutter) as f32,
                () if compact => (width - margin * 2.0 + (grid.unit * 2) as f32) / 6.0,
                () => grid.pane as f32,
            },
        }
    }
}

/// A topic's numeral, its family's place among the families.
fn numeral(family: SettingsFamily) -> String {
    format!("{:02}", family.ordinal() + 1)
}

impl Settings {
    /// Whether something is being searched for and nothing found is open (`searching`).
    fn searching(&self) -> bool {
        !kotlin::is_blank(&self.query) && self.opened.is_none()
    }

    /// What the search finds of what this device has.
    fn results(&self, app: &App) -> Vec<SettingsMatch> {
        let found = catalog::search(&self.query, |topic| rows::has(app, topic));
        found.into_iter().filter(|found| found.row.is_none_or(|row| rows::shows(app, found.topic, row))).collect()
    }

    /// The topic open; the first there is when it is one this device no longer has.
    fn topic(&self, app: &App) -> SettingsTopic {
        if rows::has(app, self.topic) { self.topic } else { SettingsTopic::Display }
    }

    /// Something else searched for (`changeQuery`): the results from their top, and nothing open over them.
    fn search(&mut self, app: &mut App, query: &str) {
        app.scrolls.remove(RESULTS);
        self.query = query.to_string();
        (self.opened, self.picking, self.at, self.bring) = (None, false, None, None);
    }

    /// The keys put in the search, on what it says.
    fn write(&mut self, app: &mut App) {
        self.forms.let_go(app);
        let said = if self.opened.is_some() { "" } else { &self.query };
        self.writing = Some(Writing::new(FIND, said, false));
        self.at = None;
    }

    /// `topic` opened from the index (`selectTopic`), and the search put away.
    fn turn(&mut self, app: &mut App, topic: SettingsTopic) {
        self.search(app, "");
        self.writing = None;
        if self.topic != topic {
            app.scrolls.remove(DETAIL);
            // What was written goes with its topic.
            self.forms.let_go(app);
            self.forms = Forms::default();
        }
        (self.topic, self.family) = (topic, topic.family());
        rows::turned(app);
    }

    /// The setting `found` opened over the search (`selectResult`), brought into view.
    fn open(&mut self, app: &mut App, found: SettingsMatch) {
        app.scrolls.remove(DETAIL);
        if self.topic != found.topic {
            self.forms.let_go(app);
            self.forms = Forms::default();
        }
        usage::forget(app);
        (self.topic, self.family) = (found.topic, found.topic.family());
        (self.opened, self.picking, self.at, self.writing) = (Some(found), false, None, None);
        self.bring = found.row.map(|row| format!("{ROW}{row}"));
        rows::turned(app);
        // The page turned under the keys, which are on nothing of it yet.
        app.says(&format!("{}. {}", found.topic.title(), found.label));
    }

    /// Whichever field has the keys lets go of them, and what is kept as it is left is kept (`onFocusChange`). Whether one had.
    fn lets_go(&mut self, app: &mut App) -> bool {
        self.writing.take().is_some()
            | self.forms.let_go(app)
            | lab::lets_go(app)
            | lounge::lets_go(app)
            | running::lets_go(app)
    }

    /// Whether there is anything of the navigator's to put away (`hasBack`).
    fn has_back(&self) -> bool {
        self.picking || self.opened.is_some() || self.searching()
    }

    /// One thing of the navigator's put away (`back`): the topics, what was opened over the search, or the search.
    fn back(&mut self, app: &mut App) {
        if self.picking {
            self.picking = false;
        } else if let Some(opened) = self.opened.take() {
            let topic = self.topic(app);
            let same =
                |found: &SettingsMatch| found.topic == topic && found.label == opened.label && found.row == opened.row;
            self.at = self.results(app).iter().position(same);
            self.bring = self.at.map(|at| format!("{RESULT}{at}"));
        } else {
            self.search(app, "");
            self.writing = None;
        }
    }

    /// The keys, where the page has a use for them; the search's field has the rest while it is being written in.
    fn keys(&mut self, app: &mut App, input: &Input<'_>) -> Outcome {
        let (Input::Key(key, ctrl, shift, alt) | Input::Again(key, ctrl, shift, alt)) = *input else {
            return self.typed(app, input);
        };
        if lab::typing(app) || running::typing(app) {
            return self.typed(app, input);
        }
        let typing = self.writing.is_some();
        // Down goes to what was found from the search alone.
        let searching = self.writing.as_ref().is_some_and(|writing| writing.name == FIND);
        // A slash is a letter of whatever is being written: a repository, a server's address.
        let written = typing || self.forms.field().is_some();
        let find = !alt && !shift && ((key == "f" && ctrl) || (key == "slash" && !ctrl && !written));
        if find {
            if !typing {
                self.write(app);
            }
            return Outcome::done();
        }
        if self.forms.field().is_some() {
            return self.forms.takes(app, input, &lines(app, self.topic, &self.forms));
        }
        let plain = !ctrl && !shift && !alt;
        let results = if self.searching() && !self.picking { self.results(app) } else { Vec::new() };
        match (key, self.at) {
            ("down", _) if searching && plain && !results.is_empty() => self.stand(0),
            // The results' own keys, once one of them has them: Tab goes on and back, and Enter opens the one they are on.
            ("tab", Some(at)) if !ctrl && !alt => {
                let to = if shift { at.checked_sub(1) } else { Some(at + 1).filter(|at| *at < results.len()) };
                match to {
                    Some(to) => self.stand(to),
                    None => return Outcome::taken(),
                }
            }
            ("enter", Some(at)) if plain && !typing => match results.get(at) {
                Some(found) => self.open(app, *found),
                None => return Outcome::default(),
            },
            _ => return self.typed(app, input),
        }
        Outcome::done()
    }

    /// The keys on the result `at`, brought into view.
    fn stand(&mut self, at: usize) {
        (self.at, self.writing) = (Some(at), None);
        self.bring = Some(format!("{RESULT}{at}"));
    }

    /// What is typed in the search.
    fn typed(&mut self, app: &mut App, input: &Input<'_>) -> Outcome {
        if lab::typing(app) {
            return lab::takes(app, input);
        }
        if running::typing(app) {
            return running::takes(app, input);
        }
        let Some(writing) = &mut self.writing else {
            return self.forms.takes(app, input, &lines(app, self.topic, &self.forms));
        };
        match writing.takes(input) {
            Wrote::Nothing => return Outcome::default(),
            Wrote::Moved => {}
            Wrote::Changed => {
                let said = writing.field.text().to_string();
                self.search(app, &said);
            }
            // Enter opens the first of what was found (`onSubmit`).
            Wrote::Done => match self.results(app).first().filter(|_| self.searching()) {
                Some(first) => self.open(app, *first),
                None => return Outcome::taken(),
            },
        }
        Outcome::done()
    }
}

impl Page for Settings {
    fn stands(&self, _app: &App) -> Option<String> {
        self.at.filter(|_| self.searching() && !self.picking).map(|at| format!("{RESULT}{at}"))
    }

    fn id(&self) -> PageId {
        PageId::Settings
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let mut parts = Vec::new();
        // Lying down a phone's bar says it, and there is no height to say it twice.
        if parts::headed(kit, app, room) && !parts::lying(app) {
            parts.push(parts::head(kit, "Settings", Some(&stored(app)), Vec::new()));
        }
        parts.push(Sheet { kit, app, page: self }.navigator(room).weighted(1.0, true));
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxSize)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        if parts::headed(kit, app, room) {
            return Bar::Claim(Claim::default());
        }
        Bar::Claim(Claim { subject: Some("Settings".into()), detail: Some(stored(app)), ..Claim::default() })
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
        if name != FIND {
            self.writing = None;
        }
        lab::lets_go(app);
        lounge::lets_go(app);
        running::lets_go(app);
        if let Some(line) = lines(app, self.topic, &self.forms).into_iter().find(|line| line.name == name) {
            self.at = None;
            self.forms.write(app, line);
            return Outcome::done();
        }
        self.forms.let_go(app);
        if let Some(found) = at(RESULT).and_then(|at| self.results(app).get(at).copied()) {
            self.open(app, found);
        } else if let Some(family) = at(FAMILY).and_then(|at| SettingsFamily::ENTRIES.get(at)) {
            self.family = *family;
        } else if let Some(topic) = at(TOPIC).and_then(|at| SettingsTopic::ENTRIES.get(at)) {
            self.turn(app, *topic);
        } else {
            match name {
                FIND => self.write(app),
                TOPICS => self.picking = !self.picking,
                CLEAR => {
                    self.search(app, "");
                    self.write(app);
                }
                BACK => self.back(app),
                name => return rows::chose(app, &mut self.forms, drawn, name),
            }
        }
        Outcome::done()
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        match input {
            Input::Key(..) | Input::Again(..) | Input::Typed(_) | Input::Query(_) if lounge::takes(app, &input) => {
                Outcome::done()
            }
            Input::Tick => Outcome { redraw: crate::remote::tick(app, time), ..Outcome::default() },
            Input::Key(..) | Input::Again(..) | Input::Typed(_) | Input::Query(_) => {
                let outcome = self.keys(app, &input);
                // A result that is laid out already is brought into view at once; one that is not, once it is.
                if let Some(name) = self.bring.as_ref().filter(|name| name.starts_with(RESULT)) {
                    bring(app, drawn, RESULTS, name);
                }
                outcome
            }
            // A press on the page itself lets go of the field with the keys.
            Input::Pressed(_, _, Button::Primary, _) => Outcome { redraw: self.lets_go(app), ..Outcome::default() },
            _ => Outcome::default(),
        }
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        // A window made wide lists its topics beside the settings again.
        let wide =
            !app.builder.form.phone() && drawn.placed.scroll(INDEX).is_some() && drawn.placed.scroll(DETAIL).is_some();
        if wide {
            self.picking = false;
        }
        // What the runs used is read once it is on show, and only then.
        let used =
            !self.searching() && self.topic(app) == SettingsTopic::Runs && (usage::settle(app) | world::settle(app));
        let runs = !self.searching() && running::settle(app, self.topic(app));
        let typed = lab::written_in(app).or_else(|| lounge::written_in(app)).or_else(|| running::written_in(app));
        let another = self.beside.as_deref() != typed;
        if another {
            self.beside = typed.map(str::to_string);
        }
        let answered = sync::settle(app, &mut self.forms) | used | runs | another;
        let Some(name) = self.bring.as_deref() else { return answered };
        let list = if name.starts_with(RESULT) { RESULTS } else { DETAIL };
        // Sent here from another page, it is that one that is laid out still.
        if drawn.placed.scroll(list).is_none() {
            return answered;
        }
        let Some(name) = self.bring.take() else { return answered };
        bring(app, drawn, list, &name) | answered
    }

    fn typing(&self) -> Option<&str> {
        let own = self.writing.as_ref().map(|w| w.name.as_str()).or_else(|| self.forms.typing());
        own.or(self.beside.as_deref())
    }

    fn many_lines(&self) -> bool {
        self.writing.as_ref().is_some_and(Writing::many_lines)
    }

    fn edits(&mut self, app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        lab::edits(app, change)
            || lounge::edits(app, change)
            || running::edits(app, change)
            || parts::edits(&mut self.writing, change)
            || self.forms.edits(change)
    }

    fn wakes(&self, app: &App) -> Option<i64> {
        crate::remote::next(app)
    }

    fn field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        let written = || self.writing.as_ref().map(|writing| writing.field.text()).or_else(|| self.forms.field());
        lab::field(app).or_else(|| lounge::field(app)).or_else(|| running::field(app)).or_else(written)
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        flags.settings_navigation = self.has_back();
        flags.focus = self.field(app).is_some();
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        match what {
            Unwind::SettingsNavigation => self.back(app),
            Unwind::Focus => _ = self.lets_go(app),
            _ => {}
        }
    }

    fn close(&mut self, app: &mut App) {
        crate::remote::left(app);
        self.lets_go(app);
        self.forms = Forms::default();
    }

    fn open(&mut self, app: &mut App, about: Option<&str>) {
        // Every visit begins at the first topic: nothing of the last is kept (`NeueApp.kt`'s page is made again). Or at the one
        // somebody was sent to, by its name, and a row of it under that.
        *self = Settings::default();
        let (place, row) = about.map_or((None, None), |about| {
            about.split_once('\n').map_or((Some(about), None), |(place, row)| (Some(place), Some(row)))
        });
        let sent = place.and_then(|place| SettingsTopic::ENTRIES.into_iter().find(|topic| topic.name() == place));
        if let Some(topic) = sent {
            (self.topic, self.family) = (topic, topic.family());
            self.bring = row.map(|row| format!("{ROW}{row}"));
        }
        for list in [INDEX, DETAIL, RESULTS] {
            app.scrolls.remove(list);
        }
        rows::opened(app);
        usage::forget(app);
    }
}

/// `Stored on this computer · v1.2`: where the settings are, and the version that keeps them.
fn stored(app: &App) -> String {
    let form = app.builder.form;
    let device = match () {
        () if form.phone() => "phone",
        () if form.touch() => "tablet",
        () => "computer",
    };
    format!("Stored on this {device} \u{b7} v{}", app.version)
}

/// Device sync's settings as the setup shows them, with what is written in them.
#[derive(Default)]
pub(crate) struct SyncStep(Forms);

impl SyncStep {
    /// The settings, `width` pixels wide.
    pub fn draw(&self, kit: &Kit, app: &App, width: i32) -> Node {
        rows::sync_step(kit, app, &self.0, width)
    }

    /// What pressing `name` does. Whether it was theirs.
    pub fn chose(&mut self, app: &mut App, name: &str) -> bool {
        sync::settle(app, &mut self.0);
        if let Some(line) = sync::lines(app, &self.0).into_iter().find(|line| line.name == name) {
            self.0.write(app, line);
            return true;
        }
        self.0.let_go(app);
        if let Some(turn) = name.strip_prefix(sync::AUTO.name) {
            (sync::AUTO.write)(app, turn == "on");
            return true;
        }
        sync::chose(app, &mut self.0, name).is_some()
    }

    /// The keys, while a field of theirs has them. Whether it took them.
    pub fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        sync::settle(app, &mut self.0);
        let lines = sync::lines(app, &self.0);
        self.0.takes(app, input, &lines).handled
    }

    /// The field with the keys handed to `change`. Whether one has them.
    pub fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        self.0.edits(change)
    }

    /// What the field with the keys says.
    pub fn field(&self) -> Option<&str> {
        self.0.field()
    }
}

/// The fields of the topic open, down the page.
fn lines(app: &App, topic: SettingsTopic, forms: &Forms) -> Vec<&'static Line> {
    match topic {
        SettingsTopic::Sync => sync::lines(app, forms),
        SettingsTopic::Site => site::lines(),
        SettingsTopic::Operator => vec![&operator::HOSTNAME],
        SettingsTopic::Teaching => vec![&rows::assistant::NAME],
        SettingsTopic::Runs => world::lines(app),
        _ => Vec::new(),
    }
}

/// The page being drawn.
struct Sheet<'a> {
    kit: &'a Kit,
    app: &'a App,
    page: &'a Settings,
}

impl Sheet<'_> {
    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    fn navigator(&self, room: Room) -> Node {
        let (kit, page) = (self.kit, self.page);
        let grid = tokens().grid;
        let width = room.width as f32 / kit.density;
        let at = Measures::of(self.app.builder.form.phone(), width);
        let (across, down) = (self.px(at.margin), self.px(grid.gutter as f32));
        let inside = |node: Node| node.with(Modifier::Padding(across, down, across, down)).with(Modifier::FillMaxSize);
        if at.compact {
            let words = if page.picking { "Done" } else { "Topics" };
            let topics = kit.action(words, ActionStyle { opens: !page.picking, ..PLAIN }).pressing(Press::new(TOPICS));
            // The search has a line of its own where the topics would leave it no room to be read in.
            let beside =
                measure(&topics, Constraints::up_to(INFINITY, INFINITY)).bounds.width + self.px(grid.gutter as f32);
            let top = if crate::parts::under(kit, room.width - 2 * across - beside, SEARCHED) {
                Node::column(0, Bias::START, vec![self.search(), self.flush(topics)])
            } else {
                Node::row(self.px(grid.gutter as f32), Bias::CENTER, vec![self.search().weighted(1.0, true), topics])
            };
            let rest = if page.picking {
                self.scrolled(INDEX, self.index(at)).with(Modifier::FillMaxWidth)
            } else {
                self.body(at, room.width - 2 * across)
            };
            let gap = self.px((grid.unit * 2) as f32);
            return inside(Node::column(gap, Bias::START, vec![top, rest.weighted(1.0, true)]));
        }
        let start = if at.wide { self.px(at.inset) } else { 0 };
        let two = (2 * grid.module + grid.gutter) as f32;
        let search = self
            .search()
            .outside(vec![Modifier::WidthIn(0, self.px(two))])
            .outside(vec![Modifier::Padding(start, 0, 0, 0)]);
        // The topics' own box is as wide as they are.
        let index = self.scrolled(INDEX, self.index(at));
        let line = self.px(grid.line as f32);
        let (wide, gap) = (self.px(at.index), self.px(grid.pane as f32));
        let topics = Node::column(line, Bias::START, vec![search, index.weighted(1.0, true)])
            .outside(vec![Modifier::Width(wide), Modifier::FillMaxHeight]);
        let left = room.width - 2 * across - wide - gap;
        inside(Node::row(gap, Bias::START, vec![topics, self.body(at, left).weighted(1.0, true)]))
    }

    /// The box called `name`, scrolled down as far as the hands left it.
    fn scrolled(&self, name: &str, node: Node) -> Node {
        node.outside(vec![
            Modifier::Named(name.to_string()),
            Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(name)),
        ])
    }

    /// The search.
    fn search(&self) -> Node {
        let kept = if self.page.opened.is_some() { "" } else { &self.page.query };
        let (said, caret) = parts::written(self.page.writing.as_ref(), FIND, kept);
        let field = self.kit.field_typed(said, Some("Find a setting"), "Name or task", caret, None);
        field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(FIND))]).named(FIND)
    }

    /// The families, the open one over its topics (`SettingsIndex`).
    fn index(&self, at: Measures) -> Node {
        let (kit, grid) = (self.kit, tokens().grid);
        let (topic, searching) = (self.page.topic(self.app), self.page.searching());
        let gutter = grid.gutter as f32;
        let mut lines = Vec::new();
        for (place, family) in SettingsFamily::ENTRIES.into_iter().enumerate() {
            let topics = SettingsTopic::ENTRIES.into_iter().enumerate();
            let children: Vec<(usize, SettingsTopic)> =
                topics.filter(|(_, t)| t.family() == family && rows::has(self.app, *t)).collect();
            if children.is_empty() {
                continue;
            }
            let chosen = self.page.family == family;
            let wide = if at.wide { grid.module as f32 } else { gutter };
            let number = kit.label(&numeral(family), !chosen).outside(vec![Modifier::Width(self.px(wide))]);
            let style = ActionStyle { toggled: Some(chosen), ..PLAIN };
            let name = self.flush(kit.action(family.title(), style).pressing(Press::new(format!("{FAMILY}{place}"))));
            lines.push(Node::row(self.px(gutter), Bias::CENTER, vec![number, name]));
            if !chosen {
                continue;
            }
            let listed = children.into_iter().map(|(place, next)| {
                let style = ActionStyle { toggled: Some(!searching && next == topic), goes: next != topic, ..PLAIN };
                self.flush(kit.action(next.title(), style).pressing(Press::new(format!("{TOPIC}{place}"))))
            });
            let start = if at.wide { grid.module + grid.gutter } else { grid.pane };
            lines.push(Node::column(0, Bias::START, listed.collect()).with(Modifier::Padding(
                self.px(start as f32),
                0,
                0,
                self.px(gutter),
            )));
        }
        Node::column(0, Bias::START, lines)
    }

    /// An action that starts where the words over and under it do.
    fn flush(&self, node: Node) -> Node {
        node.outside(vec![self.kit.flush_start()])
    }

    /// What is on the right, `width` pixels wide: what was found, or a topic's settings.
    fn body(&self, at: Measures, width: i32) -> Node {
        if self.page.searching() { self.found() } else { self.detail(at, width) }
    }

    fn found(&self) -> Node {
        let (kit, grid, query) = (self.kit, tokens().grid, &self.page.query);
        let results = self.page.results(self.app);
        let clear = kit.action("Clear", PLAIN).pressing(Press::new(CLEAR));
        let title = kit
            .nu_text("Search results", Role::Title, kit.colors.ink, Some(1), TextAlign::Left)
            .is(Is::a(What::Heading));
        let head = Node::row(0, Bias::CENTER, vec![title.weighted(1.0, true), clear]).with(Modifier::FillMaxWidth);
        let count = match results.len() {
            0 => format!("No settings match \u{201c}{query}\u{201d}."),
            1 => "1 matching setting".to_string(),
            n => format!("{n} matching settings"),
        };
        // Said as it comes: the keys are in the search.
        let count = kit.nu_text(&count, Role::Label, kit.colors.ink, Some(3), TextAlign::Left);
        let mut lines = vec![head, count.is(Is::a(What::Note).known("settings:found"))];
        if results.is_empty() {
            lines.push(kit.words("Try a setting name or a task such as \u{201c}restore\u{201d}.", false, true));
        }
        let least = self.px(if kit.touch { 48.0 } else { grid.line as f32 });
        let row = |(place, found): (usize, &SettingsMatch)| {
            let (family, topic) = (found.topic.family().title(), found.topic.title());
            let of = format!("{family} \u{b7} {topic}");
            let press = Press::new(format!("{RESULT}{place}")).caption(format!("Open {}", found.label));
            let words = Node::column(
                0,
                Bias::START,
                vec![
                    kit.words(found.label, false, false),
                    kit.nu_text(&of, Role::Label, kit.colors.quiet, Some(2), TextAlign::Left),
                ],
            );
            // The keys' mark is drawn over the words, so it is only there while it is.
            let words = if self.page.at == Some(place) {
                Node::stack((Bias::START, Bias::START), vec![words, cursor::focus_mark(kit, true)])
            } else {
                words
            };
            let name = format!("{RESULT}{place}");
            let sized = vec![Modifier::FillMaxWidth, Modifier::HeightIn(least, INFINITY), Modifier::Press(press)];
            words.outside(sized).named(name)
        };
        let listed = results.iter().enumerate().map(row).collect();
        let list = Node::column(self.px((grid.unit * 2) as f32), Bias::START, listed).with(Modifier::FillMaxWidth);
        lines.push(self.scrolled(RESULTS, list).with(Modifier::FillMaxWidth).weighted(1.0, true));
        Node::column(self.px(grid.gutter as f32), Bias::START, lines).with(Modifier::FillMaxSize)
    }

    /// A topic's settings, under its family's name and its own (`SettingsDetail`).
    fn detail(&self, at: Measures, width: i32) -> Node {
        let (kit, grid, page) = (self.kit, tokens().grid, self.page);
        let topic = page.topic(self.app);
        let inset = self.px(at.inset);
        let start = if at.wide { inset } else { 0 };
        let listed =
            rows::listed(kit, self.app, &page.forms, topic, width - start, page.opened.and_then(|found| found.row));
        let mut said = vec![
            kit.label(topic.family().title(), false),
            kit.nu_text(topic.title(), Role::Title, kit.colors.ink, Some(2), TextAlign::Left).is(Is::a(What::Heading)),
        ];
        if let Some(found) = page.opened.filter(|_| listed.missing) {
            let words = format!("\u{201c}{}\u{201d} is unavailable with the current setup.", found.label);
            said.push(kit.words(&words, false, true).is(Is::a(What::Note).known("settings:missing")));
        }
        let number = kit.label(&numeral(topic.family()), true).outside(vec![Modifier::Width(inset)]);
        let head = Node::row(0, Bias::START, vec![number, Node::column(0, Bias::START, said).weighted(1.0, false)]);
        let settings = Node::column(0, Bias::START, listed.rows).with(Modifier::FillMaxWidth).with(Modifier::Padding(
            start,
            self.px(grid.line as f32),
            0,
            0,
        ));
        let sheet = Node::column(0, Bias::START, vec![head, settings]).with(Modifier::Padding(
            0,
            0,
            0,
            self.px((grid.line * 2) as f32),
        ));
        let sheet = self.scrolled(DETAIL, sheet).with(Modifier::FillMaxWidth).weighted(1.0, true);
        let mut lines = Vec::new();
        if page.opened.is_some() {
            let press = Press::new(BACK).caption(format!("Return to results for {}", page.query));
            lines.push(self.flush(kit.action("Back to results", PLAIN).pressing(press)));
        }
        lines.push(sheet);
        Node::column(0, Bias::START, lines).with(Modifier::FillMaxSize)
    }
}
