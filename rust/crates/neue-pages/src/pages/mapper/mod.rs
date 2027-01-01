//! `10 Mapper` (`MapperPage.kt`, M.md §6 and §6½): the end boards the open deck can make, measured and never ranked in advance.
//! The page leads with what the moment needs: the two runs before any board, the count once before any share, the library after.
//! Everything it shows is [`crate::mapper`]'s, whose runs are on a thread of their own; what is here draws it and says what was
//! pressed.

mod board;
mod charts;
mod compare;
mod dialogs;
mod library;
mod puzzles;
pub(crate) mod ratios;
mod starters;
mod stress;
mod training;

use neue_core::duel::effects::goldfish::words::count;
use neue_core::duel::mapper::board_query::BoardPreset;
use neue_core::duel::mapper::board_read::HEADS;
use neue_core::duel::mapper::compare::deck_coverage::DeckCoverage;
use neue_core::duel::mapper::compare::version_compare::DeckChange;
use neue_core::duel::mapper::mapper_view::{self, Moment, Order};
use neue_core::duel::mapper::mapper_words;
use neue_core::duel::mapper::starter_table::Row as StarterRow;
use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::input::tap_burst::{TapBurst, TapKind};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};

use crate::desk::{Input, Outcome};
use crate::effects::{self, Effects, coverage};
use crate::library::now;
use crate::mapper::puzzles::Puzzles;
use crate::mapper::runs::{Ask, DESK_HANDS, PHONE_HANDS};
use crate::mapper::series::Asked;
use crate::mapper::{Mappers, Only, Show, Tab};
use crate::pages::sheet::{GOES, OPENS, PLAIN, PRIMARY, tall};
use crate::parts::{self, Writing, Wrote, figures, is_figure};
use crate::shell::{App, Bar, Claim, Command, Drawn, Field, Menu, Page, PageId, Room, Row};

pub(super) use compare::{series_chose, series_shown};
pub use puzzles::save as save_puzzle;

/// "Compare with…" as a scene opens it: on the answer there is, or on the series called `run`.
pub fn show_compare(app: &mut App, run: Option<&str>) {
    match run {
        Some(run) => compare::show(app, None, true, Some(run.to_string())),
        None => compare::open(app, None, false),
    }
}

/// `compareChange(change)`: "Compare with…" opened on `change`, ready to run, once the page is on show.
pub fn compare_change(app: &mut App, change: DeckChange) {
    app.with(|m: &mut Mappers, _| (m.comparing, m.change) = (true, Some(change)));
    app.go(PageId::Mapper, None);
}

/// "Search the ratios" as a scene opens it, with `swaps` of them searched here and now when there are any to.
pub fn show_ratios(app: &mut App, searched: Option<(usize, i32, i32)>) {
    if let Some((swaps, hands, budget)) = searched {
        ratios::searched(app, swaps, hands, budget);
    }
    ratios::open(app);
}

/// A starter's line, open over a phone's list.
pub fn show_line(app: &mut App) {
    stress::show_line(app);
}

/// What every part of the page is drawn with.
type Sheet<'a> = crate::pages::sheet::Sheet<'a, Mappers>;

const TAB: &str = "mapper:tab:";
const SIDE: &str = "mapper:side:";
const STOP: &str = "mapper:stop";
const SETTINGS: &str = "mapper:settings";
const RUN: &str = "mapper:run";
const RUN_STARTERS: &str = "mapper:starters";
const DISMISS: &str = "mapper:dismiss";
const REROLL: &str = "mapper:reroll";
const SAVE: &str = "mapper:save-deck";
const ASK: &str = "mapper:ask:";
const OWN: &str = "mapper:own";
const TUNE: &str = "mapper:tune";
const ONLY: &str = "mapper:only";
const OFF: &str = "mapper:off:";
const ORDER: &str = "mapper:order:";
const SHOW: &str = "mapper:show:";
const PRESET: &str = "mapper:preset";
const NAME: &str = "mapper:name";
const NAME_SAVE: &str = "mapper:name:save";
const NAME_CANCEL: &str = "mapper:name:cancel";
const DELETE: &str = "mapper:delete";
const WEIGH: &str = "mapper:weigh:";
const BOUND: &str = "mapper:bound:";
const STALE: &str = "mapper:stale";
const CHECK: &str = "mapper:check";
const BOARD: &str = "mapper:board:";
const AT_LEAST: &str = "mapper:atleast:";
const CARD: &str = "mapper:card:";
const CLOSE: &str = "mapper:close";
const PLAY: &str = "mapper:play:";
const TEACH: &str = "mapper:teach:";
const PLOT: &str = "mapper:plot:";
const PLOT_X: &str = "mapper:across";
const PLOT_Y: &str = "mapper:up";
const STARTER: &str = "mapper:starter:";
const BEST: &str = "mapper:best:";
const BOARDS: &str = "mapper:boards";
const MEASURE: &str = "mapper:measure";
const COMPARE: &str = "mapper:compare";
const RATIOS: &str = "mapper:ratios";
/// The fields: the hands and the seed of a run, and a preset's name.
const FIELD: &str = "mapper:in:";
const HANDS_FIELD: &str = "mapper:in:hands";
const SEED_FIELD: &str = "mapper:in:seed";
const NAME_FIELD: &str = "mapper:in:name";
/// The scrolling boxes: the library's or the starters', the weights', and the one beside them.
const BODY: &str = "scroll:mapper";
/// The box all of the page scrolls in, where its head leaves its tab no room.
const WHOLE: &str = "scroll:mapper:whole";
/// The least height a tab can be used in, dp.
const LEAST_TAB: f32 = 300.0;
const LARGE_TAB: f32 = 460.0;
const QUERY_BODY: &str = "scroll:mapper:query";
const SUITE_BODY: &str = "scroll:mapper:suite";
const SIDE_BODY: &str = "scroll:mapper:beside";

/// `askOf(n, query)`: what a comparison is put: at least so many interruptions, or at none the filters on show.
fn ask_of(n: i32, query: &BoardPreset) -> Ask {
    if n == 0 && !query.filters.is_empty() {
        let name = "the boards your filters ask for".to_string();
        Ask::Preset(BoardPreset { name, ..query.clone() })
    } else {
        Ask::Interruptions(n.max(1))
    }
}

/// The page: what is being written on it, the taps on its boards, and what its lists were last drawn from.
pub(super) struct Mapper {
    writing: Option<Writing>,
    burst: TapBurst,
    /// What the burst's first tap was on.
    first: Option<String>,
    kept: library::Kept,
    /// What the list's scroll belongs to: the tab, the side and how the library is shown.
    on: Option<(Tab, bool, Option<Show>)>,
    /// The board last brought into sight.
    brought: Option<String>,
}

impl Default for Mapper {
    fn default() -> Self {
        Mapper {
            writing: None,
            burst: TapBurst::new(false),
            first: None,
            kept: library::Kept::default(),
            on: None,
            brought: None,
        }
    }
}

fn holder(app: &App) -> Option<&Mappers> {
    app.held::<Mappers>()
}

/// Whether the network is trained on this device (`MapperTrainer.possible`): where the app has a trainer to hand.
fn trains(app: &App) -> bool {
    crate::mapper::training::possible(app)
}

/// `MapperView.moment`: what the page leads with.
fn moment(app: &App, m: &Mappers) -> Moment {
    let boards = i32::try_from(m.side().library.boards.len()).unwrap_or(i32::MAX);
    let unreadable = !m.side().unreadable.is_empty();
    mapper_view::moment(app.builder.deck_id.is_some(), m.loaded(), unreadable, boards, m.counted().is_some())
}

/// What is open of the page stands over the list where it has no room beside it, and beside it where it has: a tablet turned
/// keeps it either way. Whether anything went from one to the other.
fn over_the_list(app: &mut App) -> bool {
    let phone = narrow(app);
    let Some(m) = holder(app) else { return false };
    if !phone {
        let open = app.dialog_is::<dialogs::Tune>()
            || app.dialog_is::<dialogs::Again>()
            || app.dialog_is::<dialogs::Inspect>()
            || stress::line_is_open(app);
        if open {
            app.shut::<dialogs::Tune>();
            app.shut::<dialogs::Again>();
            app.shut::<dialogs::Inspect>();
            stress::shut_line(app);
            app.with(|m: &mut Mappers, _| m.inspecting = false);
        }
        return open;
    }
    let listed = matches!(moment(app, m), Moment::Uncounted | Moment::Ready);
    let boards = !matches!(m.tab, Tab::Puzzles | Tab::Training);
    let tune = m.tab == Tab::Library && m.tuning && listed && !app.dialog_is::<dialogs::Tune>();
    let again = boards && m.run_settings && listed && !app.dialog_is::<dialogs::Again>();
    let line = m.tab == Tab::Stress && stress::has_line(m) && listed && !stress::line_is_open(app);
    if tune {
        app.open_dialog(dialogs::Tune::default());
    }
    if again {
        app.open_dialog(dialogs::Again::default());
    }
    if line {
        stress::show_line(app);
    }
    tune || again || line && stress::line_is_open(app)
}

/// `refusal(h)`: why a run cannot start now.
fn refusal(app: &App, m: &Mappers) -> Option<String> {
    let reading = || Some("Reading the written effects".to_string());
    let Some(effects) = app.held::<Effects>() else { return reading() };
    if !effects.loaded {
        let died = effects.problem.as_ref().map(|why| format!("The library could not be read: {why}"));
        return died.or_else(reading);
    }
    m.refusal(&effects.today(app).deck, &effects.kit(app), m.first)
}

/// The deck's hands dealt and mapped, `runHands`.
fn run_hands(app: &mut App) {
    if !app.held::<Effects>().is_some_and(|e| e.loaded) {
        return;
    }
    let hands = if app.builder.form.phone() { PHONE_HANDS } else { DESK_HANDS };
    let deck = effects::goldfish_deck(app);
    app.with(|m: &mut Mappers, app| {
        if !m.busy() {
            m.start_hands(app, &deck, m.hands(hands), m.first);
        }
    });
}

/// Its starter table mapped, `runStarters`.
fn run_starters(app: &mut App) {
    if !app.held::<Effects>().is_some_and(|e| e.loaded) {
        return;
    }
    let deck = effects::goldfish_deck(app);
    app.with(|m: &mut Mappers, app| {
        if !m.busy() {
            m.start_starters(app, &deck, m.first);
        }
    });
}

/// The other side's library: the board and the starter chosen belong to one side.
fn to_side(m: &mut Mappers, first: bool) {
    if m.first != first {
        m.first = first;
        (m.selected, m.starter, m.only) = (None, None, None);
    }
}

fn chosen_row(m: &Mappers) -> Option<StarterRow> {
    let cards = m.starter.as_ref()?;
    m.starter_rows().iter().find(|row| row.cards == *cards).cloned()
}

/// `showBoards(row)`: a starter's boards, only, in the library.
fn show_boards(app: &mut App) {
    let Some(row) = holder(app).and_then(chosen_row) else { return };
    let names: Vec<String> = row.cards.iter().map(|id| crate::mapper::runs::name(app, *id)).collect();
    app.with(|m: &mut Mappers, _| {
        m.only = Some(Only { words: format!("Only {}", names.join(" + ")), keys: row.ends });
        m.tab = Tab::Library;
        m.inspecting = false;
    });
}

/// The line at `at` of the board chosen, on the duel's page.
fn play(app: &mut App, at: usize) {
    let deck = effects::goldfish_deck(app);
    app.with(|m: &mut Mappers, app| {
        let entry = m.selected.as_deref().and_then(|key| m.side().library.by_key(key));
        if let Some(line) = entry.and_then(|e| e.lines.get(at)).cloned() {
            m.replay(app, &line, &deck);
        }
    });
}

/// The same taught to Ai.
fn teach(app: &mut App, at: usize) {
    let deck = effects::goldfish_deck(app);
    app.with(|m: &mut Mappers, app| {
        let entry = m.selected.as_deref().and_then(|key| m.side().library.by_key(key)).cloned();
        if let Some((entry, line)) = entry.and_then(|e| e.lines.get(at).cloned().map(|line| (e, line))) {
            m.teach(app, &entry, &line, &deck);
        }
    });
}

/// `choose(key)`: a board read, beside the list or over it.
fn choose(app: &mut App, key: &str) {
    let phone = narrow(app);
    app.with(|m: &mut Mappers, _| {
        m.selected = Some(key.to_string());
        m.inspecting |= phone;
    });
    if phone && !app.dialog_is::<dialogs::Inspect>() {
        app.open_dialog(dialogs::Inspect);
    }
}

/// What the field called `name` says.
fn kept(app: &App, name: &str) -> Option<String> {
    let m = holder(app)?;
    match name {
        HANDS_FIELD => Some(m.hands_text.clone().unwrap_or_else(|| default_hands(app).to_string())),
        SEED_FIELD => Some(m.seed_text.clone()),
        NAME_FIELD => m.naming.clone(),
        stress::CARD_FIELD => Some(m.adding.clone()),
        training::PYTHON_FIELD => Some(training::path(app)),
        puzzles::TITLE_FIELD => app.held::<Puzzles>()?.renaming.as_ref().map(|(_, title)| title.clone()),
        _ => None,
    }
}

fn default_hands(app: &App) -> i32 {
    if app.builder.form.phone() { PHONE_HANDS } else { DESK_HANDS }
}

/// What the cards the Mapper plays as inert are, where they are asked to be written.
fn inert(app: &App) -> String {
    let name = &app.builder.name;
    format!("the cards the Mapper plays as blanks in {}", if kotlin::is_blank(name) { "the deck" } else { name })
}

/// `said` put in the field called `name`, cut to what it takes.
fn write(app: &mut App, name: &str, said: &str) {
    if name == puzzles::TITLE_FIELD {
        app.with(|z: &mut Puzzles, _| {
            if let Some((_, title)) = &mut z.renaming {
                *title = said.to_string();
            }
        });
        return;
    }
    if name == training::PYTHON_FIELD {
        training::type_path(app, said);
        return;
    }
    let digit = |c: &char| is_figure(*c);
    app.with(|m: &mut Mappers, _| match name {
        HANDS_FIELD => m.hands_text = Some(figures(said, 5)),
        SEED_FIELD => m.seed_text = said.chars().filter(|c| digit(c) || *c == '-').take(18).collect(),
        stress::CARD_FIELD => m.adding = said.to_string(),
        NAME_FIELD if m.naming.is_some() => m.naming = Some(first(said, 60)),
        _ => {}
    });
}

/// `take(n)`: the first of `words`, `n` of Kotlin's characters at most.
fn first(words: &str, n: usize) -> String {
    let mut long = 0;
    let fits = words.chars().take_while(|c| {
        long += c.len_utf16();
        long <= n
    });
    fits.collect()
}

/// Enter in the field called `name`.
fn submit(app: &mut App, name: &str) {
    match name {
        NAME_FIELD => save_preset(app),
        stress::CARD_FIELD => stress::alone(app),
        training::PYTHON_FIELD => training::find(app),
        puzzles::TITLE_FIELD => puzzles::renamed(app, true),
        _ => {}
    }
}

fn save_preset(app: &mut App) {
    app.with(|m: &mut Mappers, _| {
        if let Some(name) = m.naming.take() {
            m.save_preset(&name);
        }
    });
}

/// An input for what is being written, on the page or a dialog of it. Whether it took it.
fn wrote(app: &mut App, writing: &mut Option<Writing>, input: &Input<'_>) -> bool {
    let Some(w) = writing else { return false };
    match w.takes(input) {
        Wrote::Nothing => return false,
        Wrote::Moved => {}
        Wrote::Done => {
            let name = w.name.clone();
            *writing = None;
            submit(app, &name);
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

/// `subtitle(h)`.
fn subtitle(app: &App, m: &Mappers) -> String {
    if m.tab == Tab::Puzzles {
        let n = app.held::<Puzzles>().map_or(0, |z| z.all().len());
        return format!("{n} puzzle{}", if n == 1 { "" } else { "s" });
    }
    if m.tab == Tab::Training {
        return training::subtitle(app);
    }
    let deck = Some(app.builder.name.as_str()).filter(|name| !kotlin::is_blank(name)).unwrap_or("No deck");
    let mut parts = vec![deck.to_string(), going(m.first).to_string()];
    if m.loaded() {
        let library = &m.side().library;
        let live = library.live().len();
        let n = |n: usize| count(i32::try_from(n).unwrap_or(i32::MAX));
        parts.push(format!("{} boards", n(live)));
        if library.boards.len() > live {
            parts.push(format!("{} stale", library.boards.len() - live));
        }
        parts.extend(m.counted().map(|run| format!("{} hands counted", count(run.hands))));
    }
    parts.join(" · ")
}

fn going(first: bool) -> &'static str {
    if first { "Going first" } else { "Going second" }
}

/// A run's hands and seed, and the runs themselves, wherever they stand.
impl Sheet<'_> {
    /// `HeaderActions`: the tabs, and going first or second.
    fn head_actions(&self) -> Vec<Node> {
        let m = self.m;
        let tabs = Tab::shown(trains(self.app));
        let words: Vec<&str> = tabs.iter().map(|tab| tab.words()).collect();
        let at = tabs.iter().position(|tab| *tab == m.tab);
        let mut keys = vec![
            DeskAction::MapperLibrary,
            DeskAction::MapperStarters,
            DeskAction::MapperStress,
            DeskAction::MapperPuzzles,
        ];
        if trains(self.app) {
            keys.push(DeskAction::MapperTraining);
        }
        let mut row = vec![self.choice_row(at, &words, TAB)];
        row.extend(self.cap(&keys));
        let mut out = vec![self.row(6.0, row)];
        if !matches!(m.tab, Tab::Puzzles | Tab::Training) {
            let mut row = vec![self.choice_row(Some(usize::from(!m.first)), &[going(true), going(false)], SIDE)];
            row.extend(self.cap(&[DeskAction::MapperSide]));
            out.push(self.row(6.0, row));
        }
        out
    }

    /// `RunLine`: how far a run is and its Stop, or what the library was counted from and the runs beside it; under it what
    /// the last run said.
    fn run_line(&self, moment: Moment) -> Option<Node> {
        let m = self.m;
        let before = matches!(moment, Moment::NoDeck | Moment::Loading | Moment::Unreadable | Moment::FirstRun);
        let quiet = m.running().is_none() && before;
        if quiet && m.said.is_none() {
            return None;
        }
        let mut lines = Vec::new();
        if let Some(running) = m.running() {
            let mut words = running.kind.words().to_string();
            if !running.first {
                words.push_str(" going second");
            }
            let n = |n: usize| count(i32::try_from(n).unwrap_or(i32::MAX));
            if let Some(p) = m.progress() {
                if p.total > 0 {
                    words.push_str(&format!(": {} of {}", n(p.done), n(p.total)));
                }
                if p.ms >= 1000 {
                    words.push_str(&format!(" · {} s", p.ms / 1000));
                }
            }
            let stop = self.unless("Stop", PLAIN, STOP, m.stopping().then_some("Stopping"));
            let mut row = vec![self.lines(&words, false, 2).weighted(1.0, true), stop];
            row.extend(self.cap(&[DeskAction::MapperStop]));
            lines.push(self.line(12.0, row));
        } else if !quiet {
            let why = refusal(self.app, m);
            // A phone's one line of it ended before its seed, and with large letters in its second word; two keep the first board in sight.
            let most = match (self.phone, self.kit.large()) {
                (true, true) => 6,
                (true, false) => 2,
                (false, _) => 1,
            };
            let mut row = vec![self.lines(&self.counted_from(), false, most).weighted(1.0, true)];
            if self.phone {
                let again = self.act("Map again", OPENS, SETTINGS);
                if self.kit.large() {
                    lines.push(self.line(0.0, std::mem::take(&mut row)));
                }
                row.push(again);
            } else {
                let fold = if m.run_settings { "Hide hands and seed" } else { "Hands and seed" };
                row.push(self.act(fold, PLAIN, SETTINGS));
                row.push(self.unless("Map hands", PLAIN, RUN, why.as_deref()));
                row.extend(self.cap(&[DeskAction::MapperRun]));
                row.push(self.unless("Map the starters", PLAIN, RUN_STARTERS, why.as_deref()));
                row.extend(self.cap(&[DeskAction::MapperRunStarters]));
            }
            lines.push(self.line(10.0, row));
            if !self.phone && m.run_settings {
                lines.push(self.run_settings());
            }
        }
        if let Some(said) = &m.said {
            let said = self.lines(said, false, 3).weighted(1.0, false);
            lines.push(self.line(12.0, vec![said, self.act("Dismiss", PLAIN, DISMISS)]));
        }
        let lines = self.padded(self.column(6.0, lines), if self.phone { 16.0 } else { 32.0 }, 8.0);
        Some(Node::column(0, Bias::START, vec![lines, self.gap(12.0)]).with(Modifier::FillMaxWidth))
    }

    /// `countedFrom(h)`.
    fn counted_from(&self) -> String {
        let m = self.m;
        let Some(run) = m.counted() else {
            let live = i32::try_from(m.side().library.live().len()).unwrap_or(i32::MAX);
            return format!("{} boards found by the starter table and earlier runs", count(live));
        };
        let mut said = format!("Counted from {} hands dealt with seed {}", count(run.hands), run.seed);
        if run.incomplete() > 0 {
            said.push_str(&format!(
                " · {} not searched to the end, so each share is at least what it says",
                count(run.incomplete())
            ));
        }
        said
    }

    /// `RunSettings`: how many hands, the seed, and another one.
    pub fn run_settings(&self) -> Node {
        let field = |name: &str, label: &str, width: f32| {
            let kept = kept(self.app, name).unwrap_or_default();
            self.field(name, &kept, Some(label), "", Modifier::Width(self.px(width)))
        };
        let row = vec![
            field(HANDS_FIELD, "Hands", 72.0),
            field(SEED_FIELD, "Seed", if self.phone { 88.0 } else { 120.0 }),
            self.act("Re-roll", PLAIN, REROLL),
        ];
        Node::row(self.px(neue_kit::tokens::tokens().grid.gutter as f32), Bias::END, row)
    }

    /// `FirstRun`: before any board, the page is the two runs, each with what it answers.
    fn first_run(&self) -> Node {
        let m = self.m;
        let why = refusal(self.app, m);
        let off = why.clone().or_else(|| m.busy().then(|| "A run is going".to_string()));
        let side = if m.first { "going first" } else { "going second" };
        let (across, down) = if self.phone { (16.0, 20.0) } else { (32.0, 40.0) };
        let held = |node: Node, most: f32| node.outside(vec![Modifier::WidthIn(0, self.px(most))]);
        let mut starters = vec![self.unless("Map the starters", PRIMARY, RUN_STARTERS, off.as_deref())];
        starters.extend(self.cap(&[DeskAction::MapperRunStarters]));
        let mut hands = vec![self.unless("Map hands", PLAIN, RUN, off.as_deref())];
        hands.extend(self.cap(&[DeskAction::MapperRun]));
        if !self.phone {
            hands.push(self.run_settings());
        }
        let mut steps = vec![
            self.step_box(
                1,
                "Map the starters",
                "Every engine card alone, then every pair: the boards each makes, and what two make that neither makes \
                 alone. Quick, and the first boards in the library.",
                starters,
            ),
            self.step_box(
                2,
                "Map dealt hands",
                "Deal hands and map each one: how often the deck reaches each kind of board, the share every board is \
                 shown with.",
                hands,
            ),
        ];
        if self.phone {
            steps.push(self.run_settings());
        }
        let mut page = vec![
            held(self.title(&format!("What can this deck make {side}?"), 3), 720.0),
            held(
                self.words(
                    "Two runs answer it, and both are kept with the deck. Only cards with written effects play: the \
                     Effects app on the World page writes them.",
                ),
                640.0,
            ),
            held(self.column(12.0, steps), 720.0),
        ];
        page.extend(why.map(|why| self.quiet(&why)));
        let page = self.padded(self.column(20.0, page), across, down);
        let reach = Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(BODY));
        page.outside(vec![Modifier::FillMaxSize, reach]).named(BODY)
    }

    /// `StepBox`: a numbered step, what it is, what it answers, and its buttons.
    fn step_box(&self, n: usize, title: &str, line: &str, actions: Vec<Node>) -> Node {
        let said = vec![self.label(title), self.words(line), self.flow((8.0, 8.0), actions)];
        let row = vec![self.faint(&format!("{n:02}")), self.column(8.0, said).weighted(1.0, true)];
        self.padded(Node::row(self.px(16.0), Bias::START, row), 16.0, 16.0)
    }

    /// `DepthStrip`: how often a hand ends on so many interruptions, and what the engine can play of the deck.
    fn depth_strip(&self) -> Node {
        let m = self.m;
        let ratios = m.busy() && m.ratios().is_none();
        let actions = vec![
            self.unless("Search the ratios", OPENS, RATIOS, ratios.then_some("A run is going")),
            self.unless("Compare with…", PLAIN, COMPARE, m.busy().then_some("A run is going")),
        ];
        let title = self.label(&format!("Board depth {}", if m.first { "going first" } else { "going second" }));
        let mut parts = Vec::new();
        if self.phone {
            parts.extend([title, self.row(12.0, actions)]);
        } else {
            parts.push(self.line(12.0, std::iter::once(title.weighted(1.0, true)).chain(actions).collect()));
        }
        if let Some(run) = m.counted() {
            let cell = |n: i32| {
                let share = run.share(&|t| t.interruptions >= n);
                let words =
                    if n == 1 { "At least 1 interruption".into() } else { format!("At least {n} interruptions") };
                let range = neue_core::duel::effects::goldfish::words::interval(share.hits, share.of);
                self.column(
                    2.0,
                    vec![
                        self.label(&words),
                        self.title(&neue_core::duel::effects::goldfish::words::pct(share.share()), 1),
                        self.quiet(&format!("95 %: {range} · {} hands", count(share.of))),
                    ],
                )
            };
            parts.push(self.flow_top((if self.phone { 16.0 } else { 32.0 }, 8.0), (1..=3).map(cell).collect()));
        } else {
            parts.push(self.words("Map hands to count how often a hand ends on one, two or three interruptions."));
        }
        parts.extend(coverage_of(self.app).map(|of| coverage::strip(self.kit, self.app, &of, &inert(self.app))));
        let strip = self.padded(self.column(10.0, parts), if self.phone { 16.0 } else { 24.0 }, 12.0);
        Node::column(0, Bias::START, vec![strip, self.gap(12.0)]).with(Modifier::FillMaxWidth)
    }
}

/// What the engine can play of the open deck.
fn coverage_of(app: &App) -> Option<DeckCoverage> {
    app.held::<Effects>().map(|e| e.today(app).coverage.clone())
}

/// `BAR_ROOM`: the page's width, in dp, under which its tabs and its turns stand on the page and not in the bar.
const BAR_ROOM: f32 = 1080.0;
/// `PANES_ROOM`: the page's width, in dp, under which its panes are not one beside another.
const PANES_ROOM: f32 = 840.0;

/// Whether the page is a phone's, or a window's or an upright tablet's with no room for one pane beside another: what is
/// chosen then opens over the list.
fn narrow(app: &App) -> bool {
    app.builder.form.phone() || app.held::<Mappers>().is_some_and(|m| m.narrow.get())
}

impl Page for Mapper {
    fn id(&self) -> PageId {
        PageId::Mapper
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let Some(sheet) = Sheet::of(kit, app, self.writing.as_ref()) else { return Node::space() };
        let m = sheet.m;
        // Letters a little larger fit in the panes, whose words wrap; twice their size they do not.
        let large = if kit.large() { kit.text_scale } else { 1.0 };
        m.narrow.set((room.width as f32 / kit.density) < PANES_ROOM * large);
        let sheet = Sheet { phone: narrow(app), ..sheet };
        let moment = moment(app, m);
        let mut above = Vec::new();
        if parts::headed_under(kit, app, room, BAR_ROOM) {
            above.push(parts::head(kit, &subtitle(app, m), None, sheet.head_actions()));
        }
        // Puzzles are positions, not the deck's boards: no deck's runs over them.
        if !matches!(m.tab, Tab::Puzzles | Tab::Training) {
            above.extend(sheet.run_line(moment));
        }
        let taken: i32 = above.iter().map(|node| tall(node, room.width)).sum();
        let least = kit.px(if large > 1.0 { LARGE_TAB * large } else { LEAST_TAB });
        // On a phone lying down the page's own lines and a tab's took all of its height, and no board or starter had a row
        // (B1261): the page scrolls there, and what a tab lists under them is as high as the page.
        let lying = sheet.lying();
        let lists = match m.tab {
            Tab::Library => !matches!(moment, Moment::NoDeck | Moment::Loading | Moment::Unreadable | Moment::FirstRun),
            Tab::Starters => {
                m.side().starters.is_some() && !matches!(moment, Moment::NoDeck | Moment::Loading | Moment::Unreadable)
            }
            _ => false,
        };
        // A phone's head may leave its tab no room standing up as well, with large letters: all of the page scrolls then.
        let short = !lying && sheet.phone && room.height - taken < if large > 1.0 { least } else { least / 2 };
        let whole = room;
        let high = match () {
            () if lying && large > 1.0 && !lists => room.height.max(least),
            () if lying => room.height,
            () if short => least,
            () => (room.height - taken).max(0),
        };
        let room = Room { height: high, ..room };
        let body = match (m.tab, moment) {
            (Tab::Puzzles, _) => sheet.puzzles_tab(),
            (Tab::Training, _) => sheet.training_tab(),
            (_, Moment::NoDeck) => parts::empty(
                kit,
                "Nothing to map yet.",
                "Save the deck first: its boards are kept with it.",
                Some(sheet.flush(sheet.act("Save the deck", ActionStyle { primary: true, ..GOES }, SAVE))),
            ),
            (_, Moment::Loading) => {
                let pad = kit.px(32.0);
                let words = kit.working("Reading the deck's boards", None);
                words.outside(vec![Modifier::Padding(pad, pad, pad, pad)])
            }
            (_, Moment::Unreadable) => parts::empty(
                kit,
                "This deck's boards could not be read.",
                &format!(
                    "{} was written by a newer version: update the app to read it. Nothing is written over it.",
                    m.side().unreadable.join(", ")
                ),
                None,
            ),
            (Tab::Starters, Moment::FirstRun) if m.side().starters.is_some() => sheet.starters_tab(room),
            (_, Moment::FirstRun) => sheet.first_run(),
            (Tab::Library, _) => sheet.library_tab(&self.kept, room, moment),
            (Tab::Starters, _) => sheet.starters_tab(room),
            (Tab::Stress, _) => sheet.stress_tab(),
        };
        if short || lying {
            let mut size = vec![Modifier::FillMaxWidth];
            size.extend((short || !lists).then_some(Modifier::Height(high)));
            above.push(body.outside(size));
            let scrolled = Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(WHOLE));
            return Node::column(0, Bias::START, above)
                .with(Modifier::Width(whole.width))
                .outside(vec![Modifier::FillMaxSize, scrolled])
                .named(WHOLE);
        }
        above.push(body.outside(vec![Modifier::FillMaxWidth]).weighted(1.0, true));
        Node::column(0, Bias::START, above).with(Modifier::FillMaxSize)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        let sheet =
            Sheet::of(kit, app, self.writing.as_ref()).filter(|_| !parts::headed_under(kit, app, room, BAR_ROOM));
        let Some(sheet) = sheet else { return Bar::Claim(Claim::default()) };
        let subject = Some(subtitle(app, sheet.m));
        Bar::Claim(Claim { subject, actions: sheet.head_actions(), ..Claim::default() })
    }

    fn commands(&self, app: &App, _here: bool) -> Vec<Command> {
        commands(app)
    }

    fn open(&mut self, app: &mut App, _about: Option<&str>) {
        *self = Mapper::default();
        app.scrolls.remove(BODY);
        app.scrolls.remove(WHOLE);
        app.with(|_: &mut Effects, _| ());
        app.with(|z: &mut Puzzles, _| z.load());
        read_deck(app);
    }

    fn close(&mut self, _app: &mut App) {
        self.writing = None;
    }

    fn typing<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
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

    fn scope(&self, _app: &App, context: &mut DeskContext) {
        context.on_mapper = true;
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        flags.focus = self.writing.is_some();
        flags.siding = !flags.focus && back(app).is_some();
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        match what {
            Unwind::Focus => self.writing = None,
            Unwind::Siding => match back(app) {
                Some(Step::Puzzle) => app.with(|z: &mut Puzzles, _| z.selected = None),
                Some(Step::Network) => training::turn(app),
                Some(step) => app.with(|m: &mut Mappers, _| match step {
                    Step::Only => m.only = None,
                    Step::Board => m.selected = None,
                    Step::Starter => m.starter = None,
                    Step::Stressed => m.stress_starter = None,
                    _ => m.tuning = false,
                }),
                None => {}
            },
            _ => {}
        }
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let mut changed = read_deck(app);
        if holder(app).is_some_and(|m| m.tab == Tab::Stress) {
            let read = |app: &App| app.held::<crate::field::Field>().is_some_and(|field| field.read().is_some());
            let was = read(app);
            crate::field::load(app);
            changed |= read(app) != was;
        }
        if app.with(|m: &mut Mappers, _| std::mem::take(&mut m.comparing)) {
            let (matches, change) = app.with(|m: &mut Mappers, _| (m.matches.take(), m.change.take()));
            match matches {
                None => compare::open(app, change, false),
                Some(Asked::Change(change)) => compare::open(app, Some(change), true),
                Some(Asked::Deck(id)) => compare::against(app, id),
            }
            changed = true;
        }
        if holder(app).is_some_and(|m| m.tab == Tab::Training) {
            changed |= training::follow(app, self.on.is_none_or(|(tab, ..)| tab != Tab::Training));
        }
        changed |= over_the_list(app);
        let Some(m) = holder(app) else { return changed };
        let on = (m.tab, m.first, m.chosen_show);
        let selected = m.selected.clone();
        if self.on != Some(on) {
            if self.on.replace(on).is_some() {
                changed |= app.scrolls.remove(BODY).is_some();
            }
            self.brought = None;
        }
        if self.brought != selected {
            changed |= selected.as_ref().is_some_and(|key| self.bring(app, drawn, key));
            self.brought = selected;
        }
        changed
    }

    fn input(&mut self, app: &mut App, _drawn: &Drawn<'_>, input: Input<'_>, _time: i64) -> Outcome {
        match input {
            Input::Pressed(..) if self.writing.take().is_some() => Outcome::done(),
            _ if wrote(app, &mut self.writing, &input) => Outcome::done(),
            _ => Outcome::default(),
        }
    }

    fn menu(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        app.menu = card_menu(app, name, at);
        Outcome { redraw: app.menu.is_some(), ..Outcome::default() }
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        self.writing = None;
        if name.starts_with(FIELD) {
            self.writing = Some(Writing::new(name, &kept(app, name).unwrap_or_default(), false));
        } else if name.starts_with(BOARD) || name.starts_with(STARTER) {
            self.tapped(app, drawn, name);
        } else if !chose(app, Some(drawn), name) {
            return Outcome::default();
        }
        if name == NAME {
            // The field it opened has the keys at once.
            self.writing = Some(Writing::new(NAME_FIELD, &kept(app, NAME_FIELD).unwrap_or_default(), false));
        }
        if puzzles::names(name) {
            let title = kept(app, puzzles::TITLE_FIELD).unwrap_or_default();
            self.writing = Some(Writing::new(puzzles::TITLE_FIELD, &title, false));
        }
        Outcome::done()
    }

    fn run(&mut self, app: &mut App, _drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        if keyed(app, action) { Outcome::done() } else { Outcome::default() }
    }
}

impl Mapper {
    /// `surfaceTaps`: a tap reads at once, and a second soon after it, near it, is the first one's double-tap.
    fn tapped(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) {
        let tap = app.tapped;
        self.burst.press(tap.down, tap.at.0 / drawn.density, tap.at.1 / drawn.density, 0);
        let kind = self.burst.release(tap.up).kind;
        let on = if kind == TapKind::Tap { name.to_string() } else { self.first.clone().unwrap_or_default() };
        if kind == TapKind::Tap {
            self.first = Some(on.clone());
        }
        if let Some(key) = on.strip_prefix(BOARD) {
            choose(app, key);
            if kind != TapKind::Tap {
                play(app, 0);
            }
        } else if let Some(cards) = on.strip_prefix(STARTER) {
            let cards: Vec<i32> = cards.split(',').filter_map(|c| c.parse().ok()).collect();
            let phone = narrow(app);
            app.with(|m: &mut Mappers, _| {
                m.starter = Some(cards);
                m.inspecting |= phone && kind == TapKind::Tap;
            });
            if kind != TapKind::Tap {
                show_boards(app);
            } else if phone {
                app.open_dialog(dialogs::Inspect);
            }
        }
    }

    /// The board called `key` brought into sight when it is not. Whether the list moved.
    fn bring(&self, app: &mut App, drawn: &Drawn<'_>, key: &str) -> bool {
        let Some((top, foot)) = self.kept.stands(key) else { return false };
        let Some((scroll, _)) = drawn.placed.scroll(BODY) else { return false };
        let view = drawn.placed.whole(BODY).map_or(0.0, |r| r[3] - r[1]);
        if foot > scroll && (top as f32) < scroll as f32 + view {
            return false;
        }
        app.scrolls.insert(BODY.to_string(), top as f32);
        true
    }
}

/// What the builder's deck is, read when it is another. Whether the page is of another deck now.
fn read_deck(app: &mut App) -> bool {
    let id = app.builder.deck_id.clone();
    app.with(|m: &mut Mappers, app| {
        let was = m.deck_id().map(String::from);
        m.open(app, id.as_deref());
        m.deck_id() != was.as_deref()
    })
}

/// A step Esc and Back take on this page, before the chain's own (`dismissMapper`).
enum Step {
    Only,
    Board,
    Starter,
    Stressed,
    Puzzle,
    Network,
    Tuning,
}

fn back(app: &App) -> Option<Step> {
    let m = holder(app)?;
    if m.only.is_some() {
        Some(Step::Only)
    } else if m.selected.is_some() && m.tab == Tab::Library {
        Some(Step::Board)
    } else if m.starter.is_some() && m.tab == Tab::Starters {
        Some(Step::Starter)
    } else if m.stress_starter.is_some() && m.tab == Tab::Stress {
        Some(Step::Stressed)
    } else if m.tab == Tab::Puzzles && app.held::<Puzzles>().is_some_and(|z| z.selected.is_some()) {
        Some(Step::Puzzle)
    } else if m.tab == Tab::Training && training::chosen(app) {
        Some(Step::Network)
    } else if m.tuning && m.tab == Tab::Library {
        Some(Step::Tuning)
    } else {
        None
    }
}

/// The weights and filters unfolded beside the library, or over it on a phone.
fn tune(app: &mut App, on: Option<bool>) {
    let phone = narrow(app);
    let open = app.with(|m: &mut Mappers, _| {
        m.tuning = on.unwrap_or(!m.tuning);
        m.tuning
    });
    if open && phone && !app.dialog_is::<dialogs::Tune>() {
        app.open_dialog(dialogs::Tune::default());
    }
}

/// What a press on the page or on a dialog of it does. Whether it was one of theirs.
fn chose(app: &mut App, drawn: Option<&Drawn<'_>>, name: &str) -> bool {
    let under = |name: &str| drawn.map(|drawn| drawn.under_choice(name)).unwrap_or_default();
    if coverage::chose(app, name, coverage_of)
        || (name.starts_with(stress::STRESS) && stress::chose(app, name))
        || (name.starts_with(puzzles::PUZZLE) && puzzles::chose(app, name))
        || (name.starts_with(training::TRAINING) && training::chose(app, name))
    {
        return true;
    }
    match name {
        STOP => app.with(|m: &mut Mappers, _| m.stop()),
        SETTINGS => {
            let open = app.with(|m: &mut Mappers, _| {
                m.run_settings = !m.run_settings;
                m.run_settings
            });
            if open && narrow(app) {
                app.open_dialog(dialogs::Again::default());
            }
        }
        RUN => run_hands(app),
        RUN_STARTERS => run_starters(app),
        DISMISS => app.with(|m: &mut Mappers, _| m.said = None),
        REROLL => app.with(|m: &mut Mappers, _| m.reroll(now().wrapping_mul(1_000_003))),
        SAVE => app.run(DeskAction::Save),
        OWN => tune(app, Some(true)),
        TUNE => tune(app, None),
        ONLY => app.with(|m: &mut Mappers, _| m.only = None),
        ORDER => app.menu = order_menu(app, under(ORDER)),
        PRESET => app.menu = preset_menu(app, under(PRESET)),
        PLOT_X | PLOT_Y => app.menu = plot_menu(app, name == PLOT_X, under(name)),
        NAME => app.with(|m: &mut Mappers, _| {
            let q = m.query();
            let chosen = m.presets().all().into_iter().find(|p| p.id == q.id && !q.id.is_empty());
            m.naming = Some(chosen.map_or_else(String::new, |p| p.name));
        }),
        NAME_SAVE => save_preset(app),
        NAME_CANCEL => app.with(|m: &mut Mappers, _| m.naming = None),
        DELETE => app.with(|m: &mut Mappers, _| {
            let id = m.query().id.clone();
            m.delete_preset(&id);
        }),
        STALE => app.with(|m: &mut Mappers, _| {
            let q = m.query().clone();
            m.set_query(BoardPreset { id: String::new(), name: String::new(), stale: !q.stale, ..q });
        }),
        CHECK => {
            let deck = effects::goldfish_deck(app);
            app.with(|m: &mut Mappers, app| m.start_check(app, &deck, m.first));
        }
        CLOSE => app.with(|m: &mut Mappers, _| m.selected = None),
        BOARDS => show_boards(app),
        MEASURE => {
            let deck = effects::goldfish_deck(app);
            app.with(|m: &mut Mappers, app| {
                let ask = ask_of(1, m.query());
                m.start_without(app, &deck, &ask);
            });
        }
        COMPARE => compare::open(app, None, false),
        RATIOS => ratios::open(app),
        _ => return chose_one(app, name),
    }
    true
}

/// The same for a press that says which of several it is, after what it is.
fn chose_one(app: &mut App, name: &str) -> bool {
    let at = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
    if let Some(i) = at(TAB) {
        if let Some(tab) = Tab::shown(trains(app)).get(i).copied() {
            app.with(|m: &mut Mappers, _| m.tab = tab);
        }
    } else if let Some(i) = at(SIDE) {
        app.with(|m: &mut Mappers, _| to_side(m, i == 0));
    } else if let Some(i) = at(ASK) {
        if let Some(ask) = mapper_view::asks().get(i) {
            app.with(|m: &mut Mappers, _| m.ask(ask));
        }
    } else if let Some(i) = at(OFF) {
        app.with(|m: &mut Mappers, _| m.set_query(library::narrowed(m.query(), i)));
    } else if let Some(i) = at(ORDER) {
        app.with(|m: &mut Mappers, _| m.order = Order::ENTRIES[i.min(2)]);
    } else if let Some(i) = at(SHOW) {
        app.with(|m: &mut Mappers, _| m.chosen_show = Show::ALL.get(i).copied());
    } else if let Some(i) = at(PLAY) {
        play(app, i);
    } else if let Some(i) = at(TEACH) {
        teach(app, i);
    } else if let Some((head, sign)) = name.strip_prefix(WEIGH).and_then(|of| of.rsplit_once(':')) {
        app.with(|m: &mut Mappers, _| {
            let step = if sign == "+" { 0.5 } else { -0.5 };
            m.weigh(head, (library::weight(m.query(), head) + step).clamp(-2.0, 2.0));
        });
    } else if let Some((head, sign)) = name.strip_prefix(BOUND).and_then(|of| of.rsplit_once(':')) {
        app.with(|m: &mut Mappers, _| {
            m.bound(head, library::least(m.query(), head) + if sign == "+" { 1 } else { -1 });
        });
    } else if let Some(key) = name.strip_prefix(AT_LEAST) {
        app.with(|m: &mut Mappers, _| {
            if let Some(e) = m.side().library.by_key(key).cloned() {
                m.at_least(&e);
            }
        });
    } else if let Some(key) = name.strip_prefix(BEST) {
        app.with(|m: &mut Mappers, _| {
            m.selected = Some(key.to_string());
            m.tab = Tab::Library;
        });
    } else if let Some((x, y)) = name.strip_prefix(PLOT).and_then(|of| of.split_once(':')) {
        let (Ok(x), Ok(y)) = (x.parse(), y.parse()) else { return false };
        let key = holder(app).and_then(|m| library::nearest(&m.ordered(), &m.plot, (x, y)));
        if let Some(key) = key {
            choose(app, &key);
        }
    } else {
        return name.starts_with(CARD);
    }
    true
}

/// `runMapper`: the page's keys, and the same from the palette and the menus.
fn keyed(app: &mut App, action: DeskAction) -> bool {
    let here = |app: &mut App, tab: Tab| {
        app.go(PageId::Mapper, None);
        app.with(|m: &mut Mappers, _| m.tab = tab);
    };
    let tab = |app: &mut App| app.with(|m: &mut Mappers, _| m.tab);
    match action {
        DeskAction::MapperLibrary => here(app, Tab::Library),
        DeskAction::MapperStarters => here(app, Tab::Starters),
        DeskAction::MapperStress => here(app, Tab::Stress),
        DeskAction::MapperPuzzles => here(app, Tab::Puzzles),
        DeskAction::MapperTraining if trains(app) => here(app, Tab::Training),
        DeskAction::MapperTraining => app.note("The network is trained on a computer: this device runs no Python."),
        DeskAction::MapperSide => app.with(|m: &mut Mappers, _| to_side(m, !m.first)),
        DeskAction::MapperPrev | DeskAction::MapperNext => {
            let by = if action == DeskAction::MapperNext { 1 } else { -1 };
            match tab(app) {
                Tab::Puzzles => puzzles::step(app, by),
                Tab::Training => training::step(app, by),
                _ => app.with(|m: &mut Mappers, _| m.step(by)),
            }
        }
        DeskAction::MapperReplay => match tab(app) {
            Tab::Library => play(app, 0),
            Tab::Starters => show_boards(app),
            Tab::Stress => stress::run(app),
            Tab::Puzzles => puzzles::open(app),
            Tab::Training => training::turn(app),
        },
        DeskAction::MapperRun if tab(app) == Tab::Puzzles => puzzles::solve(app),
        DeskAction::MapperRun => {
            app.go(PageId::Mapper, None);
            read_deck(app);
            run_hands(app);
        }
        DeskAction::MapperRunStarters => {
            app.go(PageId::Mapper, None);
            read_deck(app);
            run_starters(app);
        }
        DeskAction::MapperStop if tab(app) == Tab::Puzzles => app.with(|z: &mut Puzzles, _| z.stop()),
        DeskAction::MapperStop if tab(app) == Tab::Training && training::pause(app) => {}
        DeskAction::MapperStop => app.with(|m: &mut Mappers, _| m.stop()),
        DeskAction::MapperDenser | DeskAction::MapperLooser => {
            let phone = narrow(app);
            app.with(|m: &mut Mappers, _| {
                if m.tab == Tab::Library {
                    let boards = m.ordered().len();
                    m.step_density(action == DeskAction::MapperDenser, boards, phone);
                }
            });
        }
        DeskAction::MapperOrder => app.with(|m: &mut Mappers, _| {
            let at = Order::ENTRIES.iter().position(|order| *order == m.order).unwrap_or(0);
            m.order = Order::ENTRIES[(at + 1) % Order::ENTRIES.len()];
        }),
        DeskAction::MapperTune => {
            app.with(|m: &mut Mappers, _| m.tab = Tab::Library);
            tune(app, None);
        }
        DeskAction::MapperCompare => {
            // Going to a page closes what is open over it, so the dialog waits for the page.
            app.go(PageId::Mapper, None);
            app.with(|m: &mut Mappers, _| m.comparing = true);
        }
        _ => return false,
    }
    true
}

/// A card of a board's own menu: only the boards with it, or without it.
fn card_menu(app: &App, name: &str, at: (f32, f32)) -> Option<Menu> {
    let id: i32 = name.strip_prefix(CARD)?.parse().ok()?;
    let card = app.builder.cards.by_id(neue_core::model::card::CardId(id))?;
    let row = |key: &str, words: String, uses: bool| {
        Row::new(key, words, move |app: &mut App| app.with(|m: &mut Mappers, _| m.card(id, uses)))
    };
    let with = row("with", format!("Only boards with {}", card.name), true);
    Some(Menu::new("mappercard", at, vec![with, row("without", "Only boards without it".into(), false)]))
}

fn order_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let now = holder(app)?.order;
    let row = |order: Order| {
        let does = move |app: &mut App| app.with(|m: &mut Mappers, _| m.order = order);
        Row::new(order.words(), order.words(), does).chosen(order == now)
    };
    Some(Menu::new("mapperorder", at, Order::ENTRIES.map(row).into()))
}

fn preset_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let m = holder(app)?;
    let (all, q) = (m.presets().all(), m.query());
    let chosen = all.iter().any(|p| p.id == q.id && !q.id.is_empty());
    // "Your own" is what the weights are once they are moved: choosing it changes nothing.
    let mut rows = vec![Row::new("own", "Your own", |_: &mut App| ()).chosen(!chosen)];
    rows.extend(all.iter().map(|p| {
        let id = p.id.clone();
        let does = move |app: &mut App| app.with(|m: &mut Mappers, _| m.choose_preset(&id));
        Row::new(&p.id, library::preset_words(p, app.assistant()), does).chosen(p.id == q.id)
    }));
    Some(Menu::new("mapperpreset", at, rows))
}

fn plot_menu(app: &App, across: bool, at: (f32, f32)) -> Option<Menu> {
    let plot = &holder(app)?.plot;
    let now = if across { &plot.0 } else { &plot.1 };
    let row = |head: &str| {
        let own = head.to_string();
        let does = move |app: &mut App| {
            app.with(|m: &mut Mappers, _| (if across { &mut m.plot.0 } else { &mut m.plot.1 }).clone_from(&own));
        };
        Row::new(head, mapper_words::head(head, None), does).chosen(head == now)
    };
    Some(Menu::new("mapperplot", at, HEADS.iter().map(|head| row(head)).collect()))
}

/// What the palette offers of the page (`NeuePalette.kt`).
fn commands(app: &App) -> Vec<Command> {
    let act = |label: &str, action: DeskAction| Command::action("Mapper", label, action);
    let mut rows = vec![
        act("Deal hands and map them", DeskAction::MapperRun).also(&["end boards", "combos"]),
        act("Map the starter table", DeskAction::MapperRunStarters).also(&["starters", "extenders"]),
        act("The library of end boards", DeskAction::MapperLibrary),
        act("The starter table", DeskAction::MapperStarters),
        act("Stress tests", DeskAction::MapperStress).also(&[
            "stress",
            "hand traps",
            "interruptions",
            "ash",
            "play through",
        ]),
        act("Puzzles", DeskAction::MapperPuzzles).also(&["puzzle", "position", "lethal", "solve", "goal"]),
    ];
    if trains(app) {
        rows.push(
            act("Training: the network that orders the search", DeskAction::MapperTraining)
                .also(&["train", "network", "gpu", "onnx", "ladder", "gate"]),
        );
    }
    rows.extend([
        act("Going first, or going second", DeskAction::MapperSide),
        act("More boards to a screen", DeskAction::MapperDenser).also(&["density", "compact", "overview"]),
        act("Fewer boards, each drawn larger", DeskAction::MapperLooser).also(&["density", "comfortable", "cards"]),
        act("Order the boards", DeskAction::MapperOrder).also(&["sort", "most often", "shortest"]),
        act("The weights and filters", DeskAction::MapperTune).also(&["weights", "filters", "fine-tune"]),
        act("Compare with a change or another deck", DeskAction::MapperCompare)
            .also(&["compare", "versions", "better", "swap", "without"]),
    ]);
    if holder(app).is_some_and(Mappers::busy) {
        rows.push(act("Stop the run, what it mapped kept", DeskAction::MapperStop));
    }
    rows
}
