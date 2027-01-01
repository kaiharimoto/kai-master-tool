//! The Duel Companion (`docs/PHONE.md`, `DuelCompanion.kt` and its neighbours): the match board with its round clock, both
//! totals and their changes; its dialogs; the notes; a deck's cards and any card's face and words; and Standby. It covers
//! the whole window while it is open, and the builder under it is never changed.
//!
//! [`Companion`] holds what the person has done and [`page`] lays it out, a pure function as the builder's page is. The
//! match itself is [`neue_core::companion::session`], held to Kotlin's own tests. What a finger does is [`hands`]; what
//! only a window can do (keep the match, read the saved decks, pin the shortcut, listen to the sensors) is left as an
//! [`Ask`] or read off the state: [`Companion::unsaved`], [`Companion::wants_tilt`].
//!
//! - [`board`]: the match board, the notes and Standby.
//! - [`dialogs`]: More, Time, a total's pad, the history and the two questions; the deck chooser.
//! - [`gallery`]: the Cards page, a card's face and its words.
//! - [`hands`]: a finger and the keyboard on it, and Back.
//! - [`script`]: the studio's scripts played through those hands, for the tests and the pictures.

pub mod board;
pub mod dialogs;
pub mod gallery;
pub mod hands;
pub mod script;

use std::cell::Cell;

use neue_core::companion::cards::{self, Gallery};
use neue_core::companion::session::{CompanionSession, LifeChange, Player, RoundInstant};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::motion::lean_pose::LeanPose;
use neue_core::search::card_index::CardIndex;
use neue_kit::grounds::Ground;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::reader::{Is, What};
use neue_kit::tokens::Look;
use skia_safe::textlayout::TextAlign;

use crate::builder::BuilderState;
use crate::faces::Faces;

/// What a finger's tap presses, by its name on the page: `c:start`, `c:card:<passcode>`. The one painted last under the
/// finger is the one pressed, so a dialog's veil keeps the page under it from being pressed through it.
pub const TAP: &str = "c:";

/// What a finger scrolls, by its name on the page.
pub const SCROLL: &str = "s:";

/// How long the search waits for the typing to stop (`delay(120)`), in milliseconds.
pub const SEARCH_WAIT: i64 = 120;

/// The match's round clock as Prep's day shows it beside the round, once it was begun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundLeft {
    /// The seconds left, below zero once the round is over.
    pub seconds: i64,
    /// Whether it runs, and is not paused.
    pub running: bool,
}

/// Which of the companion's pages is on show (`CompanionPage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// The match board.
    #[default]
    Match,
    /// The deck's cards, and any card.
    Cards,
    /// The match's notes.
    Notes,
    /// The totals alone, dark and still.
    Standby,
}

impl Page {
    /// Its name, as a log says it.
    pub fn name(self) -> &'static str {
        match self {
            Page::Match => "match",
            Page::Cards => "cards",
            Page::Notes => "notes",
            Page::Standby => "standby",
        }
    }
}

/// The board's dialog open over it (`MatchPanel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// More: the look, the timer, a new match and the shortcut.
    Options,
    /// The round's length.
    Timer,
    /// Every change of the match.
    History,
    /// Whether the next game begins.
    NextGame,
    /// Whether a new match begins.
    NewMatch,
    /// A total's pad.
    Life(Player),
}

/// A field a finger gave the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Time's minutes.
    Minutes,
    /// A total's amount.
    Amount,
    /// The match's notes.
    Notes,
    /// Cards' search of the whole pool.
    Search,
    /// The chooser's search of the saved decks.
    FindDeck,
}

impl Field {
    /// Its name on the page, as a tap finds it.
    pub fn name(self) -> &'static str {
        match self {
            Field::Minutes => "c:field:minutes",
            Field::Amount => "c:field:amount",
            Field::Notes => "c:field:notes",
            Field::Search => "c:field:search",
            Field::FindDeck => "c:field:find",
        }
    }
}

/// The saved decks, as the window last read them (`produceState`'s `Result`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Decks {
    /// Not read yet.
    #[default]
    Opening,
    /// They could not be read.
    Failed,
    /// Every saved deck no web holds, the last saved first.
    Open(Vec<DeckEntry>),
}

impl Decks {
    /// The decks read, or none.
    pub fn entries(&self) -> &[DeckEntry] {
        if let Decks::Open(entries) = self { entries } else { &[] }
    }
}

/// What the companion asks of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// The shortcut pinned to the launcher (`pinCompanion`).
    Pin,
    /// The saved decks read again.
    Decks,
    /// The card pool fetched again (`refreshCardPool`).
    Pool,
}

/// Where the card grid is scrolled to: its first row in view, and how far into it, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Place {
    /// The first row in view.
    pub row: usize,
    /// How far of it is above the top.
    pub offset: i32,
}

/// The Duel Companion while it is open.
#[allow(clippy::struct_excessive_bools)] // `DuelCompanion`'s remembered flags, each read alone.
pub struct Companion {
    /// The match; none while it is being read.
    pub session: Option<CompanionSession>,
    /// The match changed since the window last kept it.
    pub unsaved: bool,
    /// The match put away for this one, which Undo brings back until something is done in the new one.
    pub before: Option<CompanionSession>,
    /// The round was logged on Prep while its clock still had time left: the match may be over.
    pub logged: bool,
    /// Why the match may not last, said over the board and the notes.
    pub problem: Option<String>,
    /// The page on show.
    pub page: Page,
    /// The board's dialog.
    pub panel: Option<Panel>,
    /// The device's clocks as last read: what the round clock shows.
    pub now: RoundInstant,
    /// Time's field.
    pub minutes: String,
    /// The pad's operation and its amount.
    pub operation: LifeChange,
    /// The amount typed.
    pub digits: String,
    /// Whether the launcher can pin the shortcut (`canPinCompanion`), and what became of asking it.
    pub pinnable: bool,
    /// What came of asking the launcher.
    pub pinned: Option<bool>,
    /// The notes' question open: whether to clear them.
    pub clearing: bool,
    /// The saved decks.
    pub decks: Decks,
    /// The deck chooser open, and what it is searched for.
    pub choosing: bool,
    /// The saved decks' search.
    pub find: String,
    /// The search of the pool.
    pub query: String,
    /// What the last search found, for the words it was of (`needle`).
    pub found: Option<(String, Vec<CardId>)>,
    /// When the search is made, on the hands' clock: a moment after the typing stops.
    pub search_at: Option<i64>,
    /// Where the card grid is scrolled to.
    pub place: Place,
    /// The card being read, alone.
    pub reading: Option<CardId>,
    /// Its words and not its picture.
    pub words: bool,
    /// Its picture could not be had.
    pub unavailable: bool,
    /// The foil on its face.
    pub foil: bool,
    /// The foil as the settings have it (`prefs.foil != OFF && prefs.foilTilt`), which each visit to Cards begins with.
    pub foils: bool,
    /// How its face leans with the phone.
    pub pose: LeanPose,
    /// How far the board, the dialog, the words and the notes are scrolled, in pixels.
    pub scrolls: Scrolls,
    /// The field with the keys, the caret in it and the part an input method is still composing, as byte offsets.
    pub field: Option<Field>,
    /// The caret, as a byte offset into the field's text.
    pub caret: usize,
    /// The composing span.
    pub composing: Option<(usize, usize)>,
    /// The soft keyboard's height over the page's own bottom edge, in pixels (`imePadding`).
    pub ime: i32,
    /// What is asked of the window.
    pub asked: Vec<Ask>,
    /// The companion is to close.
    pub closed: bool,
    /// How many milliseconds a zone is ahead of UTC at a moment: the window's, for the saved decks' times.
    pub zone: fn(i64) -> i64,
    /// Where the grid stood when it was last laid out: on its rows and within its ends, for a finger to scroll it from.
    pub(crate) settled: Cell<Place>,
    pub(crate) hand: hands::Hand,
}

/// How far each scrolling box is scrolled, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Scrolls {
    /// The match board.
    pub board: i32,
    /// The dialog on show.
    pub dialog: i32,
    /// A card's words.
    pub words: i32,
    /// The notes.
    pub notes: i32,
}

impl Companion {
    /// The companion as it opens, on the match board: `foil` as the settings have it for a card's face
    /// (`prefs.foil != OFF && prefs.foilTilt`).
    pub fn new(session: Option<CompanionSession>, now: RoundInstant, foil: bool) -> Self {
        Companion {
            session,
            unsaved: false,
            before: None,
            logged: false,
            problem: None,
            page: Page::Match,
            panel: None,
            now,
            minutes: String::new(),
            operation: LifeChange::Subtract,
            digits: String::new(),
            pinnable: false,
            pinned: None,
            clearing: false,
            decks: Decks::default(),
            choosing: false,
            find: String::new(),
            query: String::new(),
            found: None,
            search_at: None,
            place: Place::default(),
            reading: None,
            words: false,
            unavailable: false,
            foil,
            foils: foil,
            pose: LeanPose::REST,
            scrolls: Scrolls::default(),
            field: None,
            caret: 0,
            composing: None,
            ime: 0,
            asked: Vec::new(),
            closed: false,
            zone: |_| 0,
            settled: Cell::default(),
            hand: hands::Hand::default(),
        }
    }

    /// The match changed by `change` (`MatchState.edit`): kept by the window when it did.
    pub fn edit(&mut self, change: impl FnOnce(&CompanionSession) -> CompanionSession) {
        if let Some(session) = &self.session {
            let after = change(session);
            if after != *session {
                self.session = Some(after);
                self.unsaved = true;
            }
        }
    }

    /// Whether the match may be over: its time is up, a player is at nothing, or the round was logged. Then the next is one press away.
    pub fn may_be_over(&self) -> bool {
        let done = |s: &CompanionSession| {
            let totals = s.totals();
            s.timer.seconds_at(self.now) < 0 || totals.you == 0 || totals.opponent == 0
        };
        self.logged || self.session.as_ref().is_some_and(done)
    }

    /// Whether Undo brings the match before this one back: nothing was done in this one yet.
    pub fn goes_back(&self) -> bool {
        let untouched = |s: &CompanionSession| s.history.is_empty() && s.timer.fresh();
        self.before.is_some() && self.session.as_ref().is_some_and(untouched)
    }

    /// The match put away and a new one begun, with its notes, deck and look.
    fn next_match(&mut self) {
        self.before.clone_from(&self.session);
        self.logged = false;
        self.edit(CompanionSession::new_match);
    }

    /// The last change taken back, or the match that was put away brought back.
    fn undo(&mut self) {
        if self.goes_back() {
            let before = self.before.take();
            // What was written and chosen since stays: only the clock and the totals were put away.
            self.edit(|s| {
                before
                    .map_or_else(|| s.clone(), |b| CompanionSession { timer: b.timer, history: b.history, ..s.clone() })
            });
        } else {
            self.edit(CompanionSession::undo);
        }
    }

    /// The look on show: Dark in Standby, else the companion's own, else the app's.
    pub fn look(&self, app: Look) -> Look {
        if self.page == Page::Standby {
            return Look::Dark;
        }
        match self.session.as_ref().and_then(|s| s.look.as_deref()) {
            None => app,
            Some("dark") => Look::Dark,
            Some("material") => Look::Material,
            Some(_) => Look::Light,
        }
    }

    /// Whether the round clock is on show and running, so another second is another frame.
    pub fn ticks(&self) -> bool {
        self.page == Page::Match && self.session.as_ref().is_some_and(|s| s.timer.running())
    }

    /// Whether a face that turns with the phone is on show (`rememberCompanionTilt`): the only time the sensors run.
    pub fn wants_tilt(&self) -> bool {
        self.page == Page::Cards && self.reading.is_some() && self.foil && !self.words
    }

    /// The words the field with the keys holds.
    pub fn text(&self) -> &str {
        match self.field {
            Some(Field::Minutes) => &self.minutes,
            Some(Field::Amount) => &self.digits,
            Some(Field::Notes) => self.session.as_ref().map_or("", |s| s.notes.as_str()),
            Some(Field::Search) => &self.query,
            Some(Field::FindDeck) => &self.find,
            None => "",
        }
    }

    /// The deck Cards shows: the builder's, or the saved one chosen; none when that one is gone.
    pub fn deck<'a>(&'a self, builder: &'a BuilderState) -> Option<&'a Deck> {
        let saved = self.session.as_ref().and_then(|s| s.saved_deck_id.as_deref());
        cards::deck(&builder.deck, self.decks.entries(), saved)
    }

    /// The search, trimmed as the pool is asked for it (`needle`).
    pub fn needle(&self) -> &str {
        kotlin::trim(&self.query)
    }

    /// The cards the grid shows (the deck's, or what the search found), and how many of the deck the pool does not know;
    /// none while a search is still to be made.
    pub fn shown<'a>(&'a self, builder: &'a BuilderState) -> (Option<Vec<&'a Card>>, usize) {
        let index: &CardIndex = &builder.cards;
        if self.needle().is_empty() {
            let Gallery { cards, missing } = cards::gallery(index, self.deck(builder));
            return (Some(cards), missing);
        }
        let found = self.found.as_ref().filter(|(of, _)| of == self.needle());
        (found.map(|(_, ids)| ids.iter().filter_map(|id| index.by_id(*id)).collect()), 0)
    }

    /// The search made, if it is due at `time` on the hands' clock: whether it was.
    pub fn search(&mut self, index: &CardIndex, time: i64) -> bool {
        if self.search_at.is_none_or(|at| time < at) {
            return false;
        }
        self.search_at = None;
        let needle = self.needle().to_string();
        let ids = cards::search(index, &needle, || false).iter().map(|card| card.id).collect();
        self.found = Some((needle, ids));
        true
    }

    /// The card on show whose picture failed: its words instead, until Retry.
    pub fn picture_failed(&mut self, faces: &Faces) -> bool {
        let gone = |id: CardId| faces.failed(id.0) && !faces.has_whole(id.0);
        let failed = !self.words && self.page == Page::Cards && self.reading.is_some_and(gone);
        if failed {
            self.unavailable = true;
            self.words = true;
        }
        failed
    }
}

/// The companion laid out over the whole window, `width` × `height` pixels inside the system bars. `kit` is in the
/// companion's look and for a finger where one is used.
pub fn page(kit: &Kit, companion: &Companion, builder: &BuilderState, faces: &Faces, width: i32, height: i32) -> Node {
    let Some(session) = &companion.session else {
        // The match is still being read (`Opening match…`).
        return Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.words("Opening match\u{2026}", false, false)])
            .with(Modifier::FillMaxSize);
    };
    match companion.page {
        Page::Match => board::board(kit, companion, session, (width, height)),
        Page::Cards => gallery::cards_page(kit, companion, session, builder, faces, (width, height)),
        Page::Notes => board::notes(kit, companion, session, (width, height)),
        Page::Standby => board::standby(kit, session),
    }
}

/// `NuGrid.span(n)`: `n` modules and the gutters between them, in dp.
pub(crate) fn span(n: i32) -> f32 {
    (104 * n + 16 * (n - 1).max(0)) as f32
}

/// Words on one line, in medium when they are the ones: `Words(…, maxLines = 1)`.
pub(crate) fn line(kit: &Kit, text: &str, medium: bool, quiet: bool, align: TextAlign) -> Node {
    let role = if medium { Role::TextMedium } else { Role::Text };
    kit.nu_text(text, role, if quiet { kit.colors.quiet } else { kit.colors.ink }, Some(1), align)
}

/// A box a finger presses: `name` for the tap, and what a screen reader says of it.
pub(crate) fn says(node: Node, name: impl Into<String>, words: impl Into<String>) -> Node {
    node.outside(vec![Modifier::Named(name.into()), Modifier::Describes(words.into())])
}

/// A dialog's words, actions and body (`NuDialog`'s parameters).
pub(crate) struct Dialog<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    /// How wide its words are, in dp: five modules unless it says otherwise.
    pub width: f32,
    pub body: Vec<Node>,
    pub footer: Vec<Node>,
}

/// The veil's own press: outside a dialog, which closes it.
pub(crate) const VEIL: &str = "c:veil";

/// `NuDialog`: words on a paper field over the veil, never wider than the page less a margin each side nor taller than it,
/// its body scrolling between its title and its actions. The page under it is pressed through neither.
pub(crate) fn dialog(kit: &Kit, companion: &Companion, dialog: Dialog<'_>, page: (i32, i32)) -> Node {
    let px = |dp: f32| kit.px(dp);
    let wide = page.0 as f32 / kit.density;
    let margin = if wide < 600.0 { 16.0 } else { 24.0 };
    let fitted = dialog.width.min(wide - margin * 2.0);
    let tall = ((page.1 - companion.ime).max(0) as f32 / kit.density).max(120.0);
    let mut words = Vec::new();
    if let Some(description) = dialog.description {
        words.push(
            kit.nu_text(description, Role::Text, kit.colors.ink, Some(6), TextAlign::Left)
                .outside(vec![Modifier::Padding(0, px(8.0), 0, 0)]),
        );
    }
    words.push(Node::column(0, Bias::START, dialog.body).with(Modifier::Padding(0, px(24.0), 0, 0)));
    let body = Node::column(0, Bias::START, words)
        .with(Modifier::VerticalScrolled(px(30.0), companion.scrolls.dialog))
        .named("s:dialog")
        .weighted(1.0, false);
    let footer = Node::flow(px(8.0), Along::At(Bias::END), px(8.0), dialog.footer)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(0, px(24.0), 0, 0));
    let title = kit.nu_text(dialog.title, Role::Title, kit.colors.ink, Some(2), TextAlign::Left);
    let edge = px(margin);
    let field = Node::column(0, Bias::START, vec![title, body, footer]).outside(vec![
        Modifier::Width(px(fitted + margin * 2.0)),
        Modifier::HeightIn(0, px(tall)),
        Modifier::Named("c:dialog".to_string()),
        Modifier::Is(Box::new(Is::a(What::Dialog).called(dialog.title))),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Padding(edge, edge, edge, edge),
    ]);
    Node::stack((Bias::CENTER, Bias::CENTER), vec![field]).outside(vec![
        Modifier::FillMaxSize,
        Modifier::Named(VEIL.to_string()),
        Modifier::Ground(Ground::Veil(kit.colors.veil)),
        Modifier::Padding(0, 0, 0, companion.ime),
    ])
}

/// The page and what stands over it, each over the whole window.
pub(crate) fn over(under: Node, over: Option<Node>) -> Node {
    Node::stack((Bias::START, Bias::START), std::iter::once(under).chain(over).collect()).with(Modifier::FillMaxSize)
}

/// At least this high, and no most.
pub(crate) fn at_least(height: i32) -> Modifier {
    Modifier::HeightIn(height, INFINITY)
}
