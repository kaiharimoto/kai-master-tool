//! The builder page (`01 Builder`) as the Kotlin app lays it out on the desk: the window's bar with the deck's name and
//! its actions (`Shell.kt`'s `TitleBar`, `BuilderBar`), the pool at the left (`PoolPane.kt`), the deck between
//! (`DeckColumn.kt`) and the side column at the right (`Inspector.kt`'s `CardPart`), shared out by `PaneBudget`.
//!
//! [`page`] is a pure function of a [`BuilderState`], which holds no toolkit, and the card pictures ([`Faces`]). The
//! panes' widths come from `PaneBudget`, the deck's card size from `DeckLabels` and `DeckFitter`, and the pool's order
//! from `CardIndex`: ported, held to Kotlin by their lanes, and never written here.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use neue_core::ai::chessy::chessy_crew::{GROUPS as GROUPS_SPOT, INSPECTOR};
use neue_core::ai::meta::strategy_ratios::StrategyRatios;
use neue_core::data::pool_sync;
use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::deck::deck_validator::{DeckIssue, IssueSeverity};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::Object;
use neue_core::layout::deck_box;
use neue_core::layout::deck_fit::{SectionFit, SectionFitRequest};
use neue_core::layout::deck_labels;
use neue_core::layout::deck_zoom;
use neue_core::layout::form_factor;
use neue_core::layout::group_bands::BandLayout;
use neue_core::layout::group_pieces::{self, PieceLayout};
use neue_core::layout::pane_budget::{self, Choices, Holds, Panes};
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::search::card_filter::CardFilter;
use neue_core::search::card_index::CardIndex;
use neue_core::search::search_query::SearchScope;
use neue_core::stored::documents;
use neue_core::stored::generated::NeuePreferences;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Over, kotlin_round, measure};
use neue_kit::press::Press;
use neue_kit::text::Caret;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::carry::Carry;
use crate::chessy::crew;
use crate::edits::History;
use crate::faces::{self, Faces, Shown, Slot};
use crate::filters::{Filling, Panel};
use crate::finder::{Answer, Facets, Finder, Question};
use crate::groups::{Bands, Keying, Placer, main_bands, roles};
use crate::lean::{self, Lean};
use crate::lists::{Likeness, Lists};
use crate::markers::{self, Outlines};
use crate::own_art::Artwork;
use crate::phone::{self, PhoneCardSize, PoolStop};
use crate::questions::Counted;
use crate::rules::Checks;
use crate::shell::{Field, Waker, keys};
use crate::{inspector, lists, panel, questions, sets};

/// How the groups stand when they are out (`GroupArrangement`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrangement {
    /// The deck's own order, in pieces.
    AsIs,
    /// Bands of group blocks.
    Fitted,
    /// Each group on rows of its own.
    Separate,
}

impl Arrangement {
    /// Every arrangement, in the switch's order.
    pub const ALL: [Arrangement; 3] = [Arrangement::AsIs, Arrangement::Fitted, Arrangement::Separate];

    /// What it is called where it is pressed.
    pub fn key(self) -> &'static str {
        match self {
            Arrangement::AsIs => "as-is",
            Arrangement::Fitted => "fitted",
            Arrangement::Separate => "separate",
        }
    }

    /// Its words on the switch (`arrangementWords`).
    pub fn words(self) -> &'static str {
        match self {
            Arrangement::AsIs => "As is",
            Arrangement::Fitted => "Fitted",
            Arrangement::Separate => "Separate",
        }
    }
}

/// The preferences the builder page reads (`NeuePreferences`), each with Kotlin's default.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // Kotlin's preferences, each read alone.
pub struct Preferences {
    /// The Extra Deck on show.
    pub extra_visible: bool,
    /// The Side Deck on show.
    pub side_visible: bool,
    /// Every change saved a moment after it is made.
    pub auto_save: bool,
    /// The pool's search also reads the cards' text.
    pub search_effects: bool,
    /// The pool adds to the Side Deck.
    pub pool_to_side: bool,
    /// The foil on every face.
    pub foil: bool,
    /// The foil's light follows the phone's tilt.
    pub foil_tilt: bool,
    /// How the screen may turn, by its stored word; none is the form's own way (`ScreenOrientation`).
    pub orientation: Option<String>,
    /// The index kept out beside the page.
    pub rail_pinned: bool,
    /// The pool beside the deck.
    pub pool_visible: bool,
    /// The pool's filters out under its search.
    pub filters_open: bool,
    /// The side column beside the deck.
    pub inspector_visible: bool,
    /// How the groups stand when they are out.
    pub arrangement: Arrangement,
    /// The wheel's size of the deck, 1 for the size that fills the column.
    pub deck_zoom: f32,
    /// The pool's columns; 0 for as many as cards the deck's size fill.
    pub pool_columns: i32,
    /// The palette the groups' colours are read through (`GroupMarkers.palettes`).
    pub group_palette: String,
    /// The gap between the groups' pieces, in gaps (the Shift-wheel's).
    pub group_gap: f32,
    /// Where an upright phone's pool dock stops (`phoneDockStop`).
    pub dock: PoolStop,
    /// The folds of the side column's card that are shut (`inspectorFolded`).
    pub folded: Vec<String>,
}

impl Preferences {
    /// What the page reads of the stored settings (`neue.ui`, the ported `NeuePreferences`), and of the classic row
    /// whether search reads the cards' text.
    pub fn of(stored: &NeuePreferences, search_effects: bool) -> Self {
        Preferences {
            extra_visible: stored.extra_visible,
            side_visible: stored.side_visible,
            auto_save: stored.auto_save_on,
            search_effects,
            pool_to_side: stored.pool_to_side,
            foil: stored.foil != "off",
            foil_tilt: stored.foil_tilt,
            orientation: stored.orientation.clone(),
            rail_pinned: stored.rail_pinned,
            pool_visible: stored.pool_visible,
            filters_open: stored.filters_open,
            inspector_visible: stored.inspector_visible,
            arrangement: match stored.group_arrangement.as_str() {
                "AS_IS" => Arrangement::AsIs,
                "SEPARATE" => Arrangement::Separate,
                _ => Arrangement::Fitted,
            },
            deck_zoom: stored.deck_zoom,
            pool_columns: stored.pool_columns,
            group_palette: stored.group_palette.clone(),
            group_gap: stored.group_gap,
            dock: phone::stop_of(&stored.phone_dock_stop),
            folded: stored.inspector_folded.clone(),
        }
    }

    /// These put into the stored settings, each only where it says something else than what is stored, so a word of
    /// another build's stays as it came.
    pub fn write(&self, stored: &mut NeuePreferences) {
        let was = Preferences::of(stored, self.search_effects);
        stored.extra_visible = self.extra_visible;
        stored.side_visible = self.side_visible;
        stored.auto_save_on = self.auto_save;
        stored.pool_to_side = self.pool_to_side;
        if self.foil != was.foil {
            // `toggleFoil`: off, and on again as Holo.
            stored.foil = if self.foil { "holo" } else { "off" }.to_string();
        }
        stored.foil_tilt = self.foil_tilt;
        stored.orientation.clone_from(&self.orientation);
        stored.rail_pinned = self.rail_pinned;
        stored.pool_visible = self.pool_visible;
        stored.filters_open = self.filters_open;
        stored.inspector_visible = self.inspector_visible;
        if self.arrangement != was.arrangement {
            stored.group_arrangement = match self.arrangement {
                Arrangement::AsIs => "AS_IS",
                Arrangement::Fitted => "FITTED",
                Arrangement::Separate => "SEPARATE",
            }
            .to_string();
        }
        stored.deck_zoom = self.deck_zoom;
        stored.pool_columns = self.pool_columns;
        stored.group_palette.clone_from(&self.group_palette);
        stored.group_gap = self.group_gap;
        stored.inspector_folded.clone_from(&self.folded);
        if self.dock != was.dock {
            stored.phone_dock_stop = self.dock.name().to_string();
        }
    }
}

impl Default for Preferences {
    /// Kotlin's defaults: `NeuePreferences.DEFAULT`, and search reading the cards' text (`UiPreferences`).
    fn default() -> Self {
        Preferences::of(&documents::default_preferences(), true)
    }
}

/// What the builder is laid out for (`FormFactor` with `Posture`): the desk, with a mouse; a tablet; or a phone, upright
/// (`tall`) or lying down. A phone is a touch screen whose smallest width is under 600 dp, whichever way it is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Form {
    /// A mouse and a keyboard: the desktop preview, and what every studio shot is of.
    #[default]
    Desk,
    /// A touch screen at least 600 dp across its smallest width.
    Tablet,
    /// A touch screen under 600 dp across its smallest width, upright when `tall`.
    Phone {
        /// Taller than it is wide (`Posture.TALL`).
        tall: bool,
    },
}

impl Form {
    /// The form of a window `width_dp` × `height_dp` (`FormFactor.of`, `Posture.of`).
    pub fn of(width_dp: f32, height_dp: f32, touch: bool) -> Self {
        match form_factor::FormFactor::of(width_dp, height_dp, touch) {
            form_factor::FormFactor::Desk => Form::Desk,
            form_factor::FormFactor::Tablet => Form::Tablet,
            form_factor::FormFactor::Phone => Form::Phone { tall: height_dp > width_dp },
        }
    }

    /// Whether a finger is what it is used with.
    pub fn touch(self) -> bool {
        self != Form::Desk
    }

    /// Whether it is a phone (`LocalPhone`).
    pub fn phone(self) -> bool {
        matches!(self, Form::Phone { .. })
    }

    /// Its name, as a log says it.
    pub fn name(self) -> &'static str {
        match self {
            Form::Desk => "desk",
            Form::Tablet => "tablet",
            Form::Phone { tall: true } => "phone upright",
            Form::Phone { tall: false } => "phone lying down",
        }
    }
}

/// The card the person has picked out (`Selection`): one copy in the deck, by its section and position, or a card of the
/// pool, by its passcode and its row in the results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// A card of the deck (`Selection.InDeck`): the card picked out, and its section and position. The position is
    /// what is raised; the card is what the side column reads, as Kotlin keeps both, so the two part when the deck is
    /// reordered under them.
    InDeck(CardId, DeckSection, usize),
    /// A card of the pool (`Selection.InPool`): the card, and the row it was picked out at.
    InPool(CardId, usize),
}

/// A line the builder says in a passing note (`Toast`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    /// What it says.
    pub words: String,
    /// Which of the builder's notes it is.
    pub(crate) id: u64,
    /// The edit its Undo takes back ([`BuilderState::edits`] just after it was made); none for a note with no Undo.
    pub(crate) undoes: Option<u64>,
}

impl Toast {
    /// Whether it offers Undo.
    pub fn undo(&self) -> bool {
        self.undoes.is_some()
    }
}

/// Everything the builder page is drawn from: the pool, the deck and its groups, and what the person has chosen. No
/// toolkit: a test or the window builds it, and [`page`] lays it out.
#[allow(clippy::struct_excessive_bools)] // `DeckBuilderState`'s own flags, each read alone.
pub struct BuilderState {
    /// Which artwork each card is drawn with, for those not drawn as printed ([`crate::own_art`]).
    pub artworks: HashMap<i32, Artwork>,
    /// The strategy of the field last read that the deck is most like, held against it ([`crate::field`]).
    pub(crate) like: Option<StrategyRatios>,
    /// Shootout's results of the deck, while its page last read them, and whom they are against.
    pub(crate) judged: Option<crate::shootout::Judged>,
    /// The card pool, which a search on a thread of its own reads too.
    pub cards: Arc<CardIndex>,
    /// How many pools were read after the first.
    pub loads: u64,
    /// The deck.
    pub deck: Deck,
    /// Its name.
    pub name: String,
    /// Its groups, lens and sets, as the `.ydkx` payload stores them.
    pub groups: StoredGroups,
    /// Whether the groups are out (the Groups switch, the Roles lens).
    pub groups_on: bool,
    /// The pool's search.
    pub query: String,
    /// What the pool is narrowed to besides (`filter`), the list it shows among it.
    pub filter: Facets,
    /// What is being typed in the pool's filters.
    pub filling: Filling,
    /// The lists of cards, and the one the pool shows.
    pub lists: Lists,
    /// The cards most like one, shown in the pool until they are put away.
    pub likeness: Option<Likeness>,
    /// The preferences the page reads.
    pub prefs: Preferences,
    /// The rules the deck is checked against.
    pub format: Format,
    /// What else it is checked against: a day's list, or Genesys ([`BuilderState::rules`]).
    pub(crate) checks: Checks,
    /// Today, `yyyy-MM-dd`, for the cards' release dates.
    pub today: String,
    /// Changed since it was saved.
    pub dirty: bool,
    /// The deck's id in the library, once it has been saved.
    pub deck_id: Option<String>,
    /// The deck's `.ydkx` payload as it was read, every key the builder does not own kept as it came.
    pub extended: Option<Object>,
    /// What undo and redo take back and put back (`DeckBuilderState`'s two stacks).
    pub history: History,
    /// The card picked out, which the side column reads while no other is pointed at.
    pub selection: Option<Selection>,
    /// The card under the pointer (`NeueState.hovered`), which the side column reads first.
    pub hovered: Option<CardId>,
    /// The cell under the pointer, by its name on the page ([`TARGET`]): ringed (`NeueCard`'s own hover).
    pub pointed: Option<String>,
    /// The pool's search field has the keyboard.
    pub search_focused: bool,
    /// That field while it is written in: where its caret stands, what is chosen of it and its own steps back. What it says is
    /// `query`, and one set by anything else has its caret at the end ([`BuilderState::search`]).
    writing: Field,
    /// The keyboard's place in the pool's results (`NeueState.poolCursor`).
    pub pool_cursor: usize,
    /// How far down the pool's results are scrolled (`rememberLazyGridState`).
    pub pool_scroll: PoolScroll,
    /// A card being carried, from the pool or the deck.
    pub carry: Option<Carry>,
    /// How the deck leans and the card in the air tilts this instant, read as the page is painted.
    pub(crate) lean: Rc<Lean>,
    /// Whether the person asked for no motion: the cards lie still.
    pub(crate) still: bool,
    /// The last thing the builder said in a passing note (`DeckBuilderState.toast`): why an edit was refused, or what
    /// was done.
    pub toast: Option<Toast>,
    /// How many notes the builder has said, so that the same words said twice are two notes (`Toast.id`).
    pub(crate) told: u64,
    /// Counts every edit, and every undo and redo (`editSerial`): a note's Undo takes back its own edit and no later one.
    pub(crate) edits: u64,
    /// What the builder is laid out for: the desk unless a window says otherwise.
    pub form: Form,
    /// Whether the window is the page and nothing else (`NeueState.immersive`): a strip of paper stands over the page
    /// ([`IMMERSIVE_TOP`]), the deck in the middle under it, and the index comes out over it.
    pub immersive: bool,
    /// The part of the search that an input method is still composing, as byte offsets into it: drawn underlined.
    pub composing: Option<(usize, usize)>,
    /// How far down the page's own boxes are scrolled, which the window keeps and the page is drawn from.
    pub(crate) scrolled: Cell<Scrolled>,
    /// How tall the pool's header was last laid out on an upright phone, in dp: what the dock's Split keeps room for
    /// (`TallBuilder`'s `header`).
    pub pool_header: Cell<f32>,
    /// Where the page's panes and the deck's cards stood when it was last drawn.
    frame: RefCell<Option<Rc<Frame>>>,
    /// What wakes the window when a search is done: with it the pool is searched on a thread of its own, without it (a
    /// scene, a test) at once.
    pub away: Option<Waker>,
    /// The deck's questions as they were last counted.
    pub(crate) counted: RefCell<Counted>,
    /// The last search and what it found, kept until the next is (`DeckBuilderState.runSearch`).
    found: RefCell<Finder>,
}

/// What of the builder is one window's own, and not the deck's: what is chosen and pointed at, how far its boxes are scrolled,
/// and the card its hand carries.
#[derive(Default)]
pub(crate) struct Own {
    pub form: Form,
    immersive: bool,
    selection: Option<Selection>,
    hovered: Option<CardId>,
    pointed: Option<String>,
    search_focused: bool,
    writing: Field,
    composing: Option<(usize, usize)>,
    filling: Filling,
    pool_cursor: usize,
    pool_scroll: PoolScroll,
    carry: Option<Carry>,
    lean: Rc<Lean>,
    scrolled: Cell<Scrolled>,
    pool_header: Cell<f32>,
    frame: RefCell<Option<Rc<Frame>>>,
}

impl BuilderState {
    /// What is this window's own put away in `other`, and the other window's in its place.
    pub(crate) fn swap_own(&mut self, other: &mut Own) {
        use std::mem::swap;
        swap(&mut self.form, &mut other.form);
        swap(&mut self.immersive, &mut other.immersive);
        swap(&mut self.selection, &mut other.selection);
        swap(&mut self.hovered, &mut other.hovered);
        swap(&mut self.pointed, &mut other.pointed);
        swap(&mut self.search_focused, &mut other.search_focused);
        swap(&mut self.writing, &mut other.writing);
        swap(&mut self.composing, &mut other.composing);
        swap(&mut self.filling, &mut other.filling);
        swap(&mut self.pool_cursor, &mut other.pool_cursor);
        swap(&mut self.pool_scroll, &mut other.pool_scroll);
        swap(&mut self.carry, &mut other.carry);
        swap(&mut self.lean, &mut other.lean);
        self.scrolled.swap(&other.scrolled);
        self.pool_header.swap(&other.pool_header);
        self.frame.swap(&other.frame);
        // The filter is both windows', and what its fields say each one's own.
        self.filling.follow(&self.filter);
    }

    /// The builder as it opens on `deck` from `cards` on `today` (`yyyy-MM-dd`), every preference at its default.
    pub fn new(cards: Vec<Card>, deck: Deck, name: &str, groups: StoredGroups, today: &str) -> Self {
        BuilderState {
            artworks: HashMap::new(),
            like: None,
            judged: None,
            cards: Arc::new(CardIndex::build(cards)),
            loads: 0,
            deck,
            name: name.to_string(),
            groups,
            groups_on: false,
            query: String::new(),
            filter: Facets::default(),
            filling: Filling::default(),
            lists: Lists::default(),
            likeness: None,
            away: None,
            prefs: Preferences::default(),
            format: Format::Tcg,
            checks: Checks::default(),
            today: today.to_string(),
            dirty: false,
            deck_id: None,
            extended: None,
            history: History::default(),
            selection: None,
            hovered: None,
            pointed: None,
            search_focused: false,
            writing: Field::default(),
            pool_cursor: 0,
            pool_scroll: PoolScroll::default(),
            carry: None,
            lean: Rc::default(),
            still: false,
            toast: None,
            told: 0,
            edits: 0,
            form: Form::Desk,
            immersive: false,
            composing: None,
            scrolled: Cell::default(),
            pool_header: Cell::new(0.0),
            frame: RefCell::new(None),
            counted: RefCell::default(),
            found: RefCell::new(Finder::default()),
        }
    }

    /// Where the page's panes and the deck's cards stood when it was last drawn; none before it is.
    pub fn frame(&self) -> Option<Rc<Frame>> {
        self.frame.borrow().clone()
    }

    /// The search's field, saying what is searched for.
    pub(crate) fn search(&mut self) -> &mut Field {
        if self.writing.text() != self.query {
            self.writing = Field::new(self.query.clone());
        }
        &mut self.writing
    }

    /// Where the search's caret stands, while it has the keys.
    fn search_caret(&self) -> Option<Caret> {
        let end = Caret { at: self.query.len(), from: self.query.len() };
        let caret = if self.writing.text() == self.query { self.writing.caret() } else { end };
        self.search_focused.then_some(caret)
    }

    /// The search lets go of the keys (`clearFocus`), and an upright phone's dock comes down from the whole screen, never
    /// below Split (`PoolDock.afterTyping`).
    pub fn let_go_of_search(&mut self) {
        if self.search_focused {
            self.search_focused = false;
            self.composing = None;
            self.prefs.dock = phone::after_typing(self.prefs.dock);
        }
    }

    /// The pool replaced by `cards`, a pool brought up to date: it is searched again.
    pub fn renew_pool(&mut self, cards: impl Into<Arc<CardIndex>>) {
        self.cards = cards.into();
        self.loads += 1;
    }

    /// The card the side column reads (`NeueState.inspected`): the one under the pointer, else the selected one.
    pub fn inspected(&self) -> Option<&Card> {
        if let Some(card) = self.hovered.and_then(|id| self.cards.by_id(id)) {
            return Some(card);
        }
        match self.selection? {
            Selection::InDeck(id, ..) | Selection::InPool(id, _) => self.cards.by_id(id),
        }
    }

    /// What the pool is asked now.
    fn question(&self) -> Question {
        self.asks(&self.query, &self.filter, RESULT_LIMIT)
    }

    /// `query` asked of the pool, narrowed to `facets`, the first `limit` cards wanted.
    pub(crate) fn asks(&self, query: &str, facets: &Facets, limit: usize) -> Question {
        Question {
            query: query.to_string(),
            scope: self.scope(),
            facets: Arc::clone(facets),
            rules: self.rules(),
            today: self.today.clone(),
            pool: Arc::clone(&self.cards),
            limit,
        }
    }

    /// Where a search reads: the cards' names, and their text too while the person has it so.
    pub(crate) fn scope(&self) -> SearchScope {
        if self.prefs.search_effects { SearchScope::All } else { SearchScope::Names }
    }

    /// What the pool's search found last. Searched away from the frame it is of the question before until the next is
    /// answered; the first of all is answered at once, for there is nothing to show meanwhile.
    fn answer(&self) -> Answer {
        let mut found = self.found.borrow_mut();
        if self.away.is_none() || found.answer().is_none() {
            found.here(self.question());
        }
        found.answer().cloned().unwrap_or_default()
    }

    /// The pool's cards for the search, ranked, at most `RESULT_LIMIT` (`DeckBuilderState.results`), and how many
    /// matched.
    pub fn results(&self) -> (Vec<&Card>, usize) {
        let answer = self.answer();
        (answer.ids.iter().filter_map(|id| self.cards.by_id(*id)).collect(), answer.matched)
    }

    /// Sees to it that what is asked of the pool now is being looked for (`runSearch`), a letter typed a moment after it was.
    /// Whether what was found is new since this was last asked.
    pub(crate) fn seek(&mut self) -> bool {
        let Some(waker) = &self.away else { return false };
        let found = &mut *self.found.borrow_mut();
        let heard = found.hear();
        if found.answer().is_some() {
            found.away(self.question(), SEARCH_PAUSE, waker);
        }
        heard
    }

    /// What is asked of the pool now answered now, for a key that acts on what was found: Enter adds the first card of what
    /// is typed, however fast it was typed. Whether the answer is new.
    pub(crate) fn catch_up(&mut self) -> bool {
        let question = self.question();
        let found = self.found.get_mut();
        if self.away.is_none() || found.answer().is_none() || found.answers(&question) {
            return false;
        }
        found.here(question);
        true
    }

    /// The pool narrowed to `filter` (`onFilterChange`).
    pub fn set_filter(&mut self, filter: CardFilter<'static>) {
        self.filter = Arc::new(filter);
        // A range cleared from elsewhere clears its fields.
        self.filling.follow(&self.filter);
    }

    /// A section keyed by the lens in use (`DeckBuilderState.keying`): the Roles lens with the groups out, else none.
    pub fn keying(&self, section: DeckSection) -> Keying {
        let ids = self.deck.section(section);
        if self.groups_on { roles(ids, &self.groups.groups) } else { Keying::none(ids.len()) }
    }

    /// Copies of `card` in the deck, counted by card (`copiesInDeck`).
    pub fn copies_in_deck(&self, card: &Card) -> usize {
        card_identity::copies_of(&self.deck, card.id, |id| self.cards.by_id(id))
    }

    /// Copies of `card` in `section`, every printing counted (`copiesIn`).
    pub fn copies_in(&self, card: &Card, section: DeckSection) -> usize {
        let find = |id| self.cards.by_id(id);
        let canonical = card_identity::canonical(card.id, find);
        self.deck.section(section).iter().filter(|id| card_identity::canonical(**id, find) == canonical).count()
    }

    /// Copies of `card` the deck may still take (`DeckEditor.remainingCopies`).
    pub fn remaining(&self, card: &Card) -> usize {
        let limit = self.rules().copy_limit(card);
        limit.saturating_sub(card_identity::copies_of_card(&self.deck, card))
    }

    /// What fails the deck, and what is worth a look (`validation`).
    pub fn issues(&self) -> Vec<DeckIssue> {
        self.rules().validate(&self.deck, |id: CardId| self.cards.by_id(id), &self.today).issues
    }

    /// How many issues stop the deck, and how many are notes.
    pub fn failing(&self) -> (usize, usize) {
        let issues = self.issues();
        let stops = issues.iter().filter(|i| i.severity == IssueSeverity::Error).count();
        (stops, issues.len() - stops)
    }

    /// The deck's Genesys points, while Genesys is played.
    pub fn points(&self) -> Option<i32> {
        self.rules().points(&self.deck, |id: CardId| self.cards.by_id(id)).map(|result| result.points)
    }

    /// Whether the deck may be played, in the bar's words, and what it is checked against where that is a choice made
    /// (`Standing`, compact).
    pub fn standing(&self) -> (String, Option<String>) {
        let (rules, points) = (self.rules(), self.points());
        let words = match self.failing() {
            (0, 0) => return (format!("Legal in {}", rules.short(points)), None),
            (1, _) => "1 issue".to_string(),
            (0, 1) => "Legal \u{b7} 1 note".to_string(),
            (0, n) => format!("Legal \u{b7} {n} notes"),
            (n, _) => format!("{n} issues"),
        };
        (words, rules.tag(points).map(|tag| format!("\u{b7} {tag}")))
    }
}

/// `SEARCH_DEBOUNCE_MS`: a search waits this long for the next letter, so typing fast searches the pool once.
const SEARCH_PAUSE: Duration = Duration::from_millis(130);

/// `DeckBuilderState.RESULT_LIMIT`: the most cards the pool lists.
pub const RESULT_LIMIT: usize = 150;

/// `IMMERSIVE_TOP`'s sibling: the deck's row over it on the desk (`PaneBudget.ROW`).
const LENS_ROW: i32 = pane_budget::ROW;

/// `BOTTOM_SAFE`: paper kept under the last section.
const BOTTOM_SAFE: i32 = pane_budget::FOOT / 2;

/// `lensRow`: the deck's row over it, a touch row and a gap where a finger is used (`PaneBudget.TOUCH_ROW`).
fn row_dp(state: &BuilderState) -> i32 {
    if state.form.touch() { pane_budget::TOUCH_ROW } else { LENS_ROW }
}

/// `bottomSafe`: none on a phone, whose dock or edge is under the deck.
fn bottom_safe(state: &BuilderState) -> i32 {
    if state.form.phone() { 0 } else { BOTTOM_SAFE }
}

/// `LABEL_GUTTER` and `LABEL_ROW`: room for a section's name beside the deck, or over it.
const LABEL_GUTTER: f32 = 104.0;
const LABEL_ROW: f32 = 24.0;

/// `ROW_LEAST`: the narrowest the main deck's row is drawn.
const ROW_LEAST: f32 = 720.0;

/// `RAIL_GUTTER`: paper between the window's edge and the pool, where the rail comes out.
const RAIL_GUTTER: f32 = 32.0;

/// `IMMERSIVE_TOP`: the paper over the page in immersive mode, where the bar comes out: the deck's first row is not the
/// window's edge.
pub(crate) const IMMERSIVE_TOP: f32 = 32.0;

/// `SEARCH_FIELD_MIN`: the least the pool's search field keeps on one line with its words.
const SEARCH_FIELD_MIN: f32 = 120.0;

/// `MaxSupportedElevation`: how far either side of a scrolling container its clip reaches, in dp.
pub const SCROLL_REACH: f32 = 30.0;

/// `CARD_RATIO`: a card's width over its height, 59 by 86.
pub const CARD_RATIO: f32 = 59.0 / 86.0;

/// The pool's cell when the deck's card width is not yet known.
const POOL_TARGET: f32 = 96.0;

/// Paper over and under a section's grid (`padTop`, `padBottom`): air between two sections.
fn air() -> f32 {
    deck_box::SECTION_GAP / 2.0
}

fn pad_top(section: DeckSection) -> f32 {
    if section == DeckSection::Main { 0.0 } else { air() }
}

/// `chromeOf`: what a section spends on other than its cards.
fn chrome_of(section: DeckSection) -> f32 {
    pad_top(section) + air()
}

/// The deck's sections on show, the Main Deck always.
fn sections(state: &BuilderState) -> Vec<DeckSection> {
    let mut out = vec![DeckSection::Main];
    if state.prefs.extra_visible {
        out.push(DeckSection::Extra);
    }
    if state.prefs.side_visible {
        out.push(DeckSection::Side);
    }
    out
}

/// `columnsOf`: a decklist's row widths, ten and fifteen.
fn columns_of(section: DeckSection) -> i32 {
    if section == DeckSection::Main { deck_box::MAIN_COLUMNS } else { deck_box::OTHER_COLUMNS }
}

/// `PIECE_GAP`: the gap between two pieces with the groups out, before the Shift-wheel's share of it.
const PIECE_GAP: f32 = deck_box::BAND_GAP;

/// `nameTab()`: the tab a group's name is written on, the Label's line and a little air, at least `NAME_LINE`.
fn name_tab() -> f32 {
    deck_box::NAME_LINE.max(tokens().types.label.line_height + 4.0)
}

/// `GAP_SHARE`: the most of a section's width its pieces' gaps may take before they give way.
const GAP_SHARE: f32 = 0.25;

/// One section of the deck as it is drawn: its groups, its pieces and the gaps between them, in pixels.
pub struct Section {
    /// Which section.
    pub section: DeckSection,
    /// Each position's group, by the Roles lens with the groups out, else none.
    pub keying: Keying,
    /// Its pieces: the Main Deck's bands when they are on, else `GroupPieces` over its rows.
    pub pieces: PieceLayout,
    /// The gap between two pieces across, after any squeeze.
    pub gap_x: f32,
    /// And down.
    pub gap_y: f32,
}

/// The deck's pieces as `DeckBody` works them out before it fits: each section's groups and pieces, the Main Deck's bands
/// when Fitted or Separate stand, how far apart the pieces are, and the room for a name tab, in pixels.
pub struct Pieces {
    /// The sections on show, in order.
    pub sections: Vec<Section>,
    /// The Main Deck's bands, when they are on.
    pub bands: Option<BandLayout>,
    /// 1 with the groups out, 0 with the deck plain.
    pub crack: f32,
    /// A name tab's height.
    pub tab: f32,
}

impl Pieces {
    /// `deck_width` × `under` pixels (the deck's column under the bar) at `density`.
    fn of(state: &BuilderState, deck_width: f32, under: f32, density: f32) -> Self {
        let crack = if state.groups_on { 1.0 } else { 0.0 };
        let gap = PIECE_GAP * density * state.prefs.group_gap;
        let shown = sections(state);
        // `deckHeight - chrome`: the column less its row, the paper under it, each section's paper and one name tab, in dp.
        let chrome = shown.iter().fold(0.0, |sum, s| sum + chrome_of(*s)) + name_tab();
        let deck_height = under / density - row_dp(state) as f32 - bottom_safe(state) as f32;
        let keyings: Vec<Keying> = shown.iter().map(|s| state.keying(*s)).collect();
        let bands = match state.prefs.arrangement {
            Arrangement::AsIs => None,
            _ if !state.groups_on => None,
            how => {
                let ids: Vec<i32> = state.deck.main.iter().map(|id| id.0).collect();
                let others = i32::from(state.prefs.extra_visible) + i32::from(state.prefs.side_visible);
                let fitted: Vec<i32> = state.groups.groups.fitted.iter().map(|id| id.0).collect();
                let how = if how == Arrangement::Separate { Bands::Separate } else { Bands::Fitted };
                main_bands(
                    &ids,
                    &keyings[0],
                    (deck_width, (deck_height - chrome) * density),
                    others,
                    (gap, gap),
                    &fitted,
                    how,
                )
            }
        };
        let sections = shown
            .into_iter()
            .zip(keyings)
            .map(|(section, keying)| {
                let pieces = match (&bands, section) {
                    (Some(bands), DeckSection::Main) => bands.pieces(),
                    _ => group_pieces::of(&keying.of_cell, columns_of(section)),
                };
                Section { section, keying, pieces, gap_x: gap, gap_y: gap }
            })
            .collect();
        Pieces { sections, bands, crack, tab: name_tab() * density }
    }

    /// `cols`: a section's row width, the bands' for the Main Deck in bands.
    fn columns(&self, section: DeckSection) -> i32 {
        match (&self.bands, section) {
            (Some(bands), DeckSection::Main) => bands.columns,
            _ => columns_of(section),
        }
    }

    /// `nameLines`: one over each band of the Main Deck, one over a plain deck's pieces, none over one piece.
    fn name_lines(&self, section: &Section) -> i32 {
        if section.pieces.pieces() <= 1 {
            return 0;
        }
        match (&self.bands, section.section) {
            (Some(bands), DeckSection::Main) => {
                let mut seen: Vec<i32> = Vec::new();
                for block in &bands.blocks {
                    if !seen.contains(&block.band) {
                        seen.push(block.band);
                    }
                }
                seen.len().max(1) as i32
            }
            _ => 1,
        }
    }

    /// The room over a section's grid for the name tabs of its top row (`labelRoom`).
    pub fn label_room(&self, section: &Section) -> f32 {
        if section.pieces.pieces() > 1 { self.tab } else { 0.0 }
    }

    /// `fitAt(z)`: the deck fitted to its column at the wheel's `zoom`, `width` × `deck_height` pixels, at `density`.
    fn fit(
        &self,
        state: &BuilderState,
        width: f32,
        deck_height: f32,
        zoom: f32,
        density: f32,
    ) -> deck_labels::LabeledFit {
        let requests: Vec<SectionFitRequest> = self
            .sections
            .iter()
            .map(|s| {
                let section = s.section;
                // Bands are a grid of their own: every cell of it, filled or not, is room.
                let cells = match (&self.bands, section) {
                    (Some(bands), DeckSection::Main) => Some(bands.columns * bands.rows),
                    _ => None,
                };
                let count = cells.unwrap_or(state.deck.section(section).len() as i32);
                let baseline =
                    cells.unwrap_or(
                        if section == DeckSection::Main { section.min_size() } else { section.max_size() } as i32
                    );
                SectionFitRequest {
                    chrome_height: chrome_of(section) * density,
                    extra_width: s.pieces.span_x() as f32 * s.gap_x * self.crack,
                    extra_height: s.pieces.span_y() as f32 * s.gap_y * self.crack
                        + self.name_lines(s) as f32 * self.tab * self.crack,
                    ..SectionFitRequest::new(count, self.columns(section), baseline, 0.0)
                }
            })
            .collect();
        let labelled = vec![false; requests.len()];
        deck_labels::place(
            (width * zoom, deck_height * zoom),
            CARD_RATIO,
            LABEL_GUTTER * density,
            LABEL_ROW * density,
            &requests,
            &labelled,
        )
    }

    /// The deck fitted at the wheel's size and at the size that fills its column, the gaps of the Extra and Side Decks
    /// given way first where they would take more than a quarter of the deck's width.
    fn fitted(
        &mut self,
        state: &BuilderState,
        width: f32,
        deck_height: f32,
        density: f32,
    ) -> (deck_labels::LabeledFit, deck_labels::LabeledFit) {
        let zoom = state.prefs.deck_zoom;
        let loose = self.fit(state, width, deck_height, zoom, density);
        let mut squeezed = false;
        for s in &mut self.sections {
            let spent = s.pieces.span_x() as f32 * s.gap_x * self.crack;
            let room = loose.fit.content_width * GAP_SHARE;
            if s.section != DeckSection::Main && spent > room {
                let squeeze = room / spent;
                s.gap_x *= squeeze;
                s.gap_y *= squeeze;
                squeezed = true;
            }
        }
        let placed = if squeezed { self.fit(state, width, deck_height, zoom, density) } else { loose };
        let full = if zoom < 0.999 { self.fit(state, width, deck_height, 1.0, density) } else { placed.clone() };
        (placed, full)
    }
}

/// Where the page stands, worked out once as the Kotlin layout reaches it: `PaneBudget`'s panes in dp, then the deck's
/// column, its pieces and its fit in pixels.
pub struct Frame {
    /// What `PaneBudget` shared out, in dp.
    pub budget: pane_budget::Panes,
    /// Pixels a dp.
    pub density: f32,
    /// The deck column's left edge and width, in pixels.
    pub deck_left: i32,
    /// The deck column's width, in pixels.
    pub deck_width: i32,
    /// The page's height under the bar, in pixels.
    pub height: i32,
    /// The deck's sections, their groups and pieces.
    pub pieces: Pieces,
    /// The deck fitted at the wheel's size.
    pub fit: deck_labels::LabeledFit,
    /// And at the size that fills its column.
    pub full: deck_labels::LabeledFit,
    /// How far in the deck's row stands, in pixels (`rowInset`).
    pub inset: i32,
    /// What it is laid out for.
    pub form: Form,
    /// An upright phone's pool dock under the deck.
    pub dock: Option<Dock>,
}

/// An upright phone's pool dock (`TallBuilder`): the stop it is at, and its height in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dock {
    /// The stop: Pool while the search has the keys.
    pub stop: PoolStop,
    /// Its height, in pixels.
    pub height: i32,
}

impl Dock {
    /// The dock for an upright phone `width` × `under` pixels (the window under its bar) at `density`.
    fn of(state: &BuilderState, width: i32, under: i32, density: f32) -> Self {
        let available = (width as f32 / density - (phone::MARGIN_DP * 2) as f32).max(1.0);
        let columns = PhoneCardSize::Overview.pool_columns(available, state.prefs.pool_columns);
        let card = available / columns as f32 * (86.0 / 59.0);
        let metrics = phone::dock(under as f32 / density, state.pool_header.get(), card, true);
        let stop = if state.search_focused { phone::while_typing() } else { state.prefs.dock };
        Dock { stop, height: kotlin_round(phone::height(stop, &metrics) * density) }
    }
}

impl Frame {
    /// The page `width` × `window` pixels at `density` (the window under its bar), laid out for the builder's form.
    pub fn of(state: &BuilderState, width: i32, window: i32, density: f32) -> Self {
        let under = window - strip(state, density);
        let px = |dp: i32| kotlin_round(dp as f32 * density);
        let form = state.form;
        let nothing = pane_budget::Panes {
            pool: 0,
            pool_layer: false,
            column: 0,
            column_layer: false,
            holds: Holds::None,
            deck: 0,
            deck_height: 0,
            step: 0,
        };
        let (budget, deck_left, deck_width, room, dock) = match form {
            Form::Desk | Form::Tablet => {
                let budget = pane_budget::solve(
                    (width as f32 / density) as i32,
                    // The panes' heights are asked of the whole page, its strip of paper with it.
                    (window as f32 / density) as i32,
                    Choices {
                        touch: form.touch(),
                        groups_on: state.groups_on,
                        ai_docked: false,
                        pool_hidden: !state.prefs.pool_visible,
                        column_hidden: !state.prefs.inspector_visible,
                    },
                );
                let pool = if budget.pool > 0 { px(budget.pool) + px(pane_budget::PANE_GAP) } else { 0 };
                let column = if budget.column > 0 { px(budget.column) + px(pane_budget::PANE_GAP) } else { 0 };
                let deck_left = px(pane_budget::MARGIN) + pool;
                (budget, deck_left, width - 2 * px(pane_budget::MARGIN) - pool - column, under, None)
            }
            // A phone lying down (`PaneBudget.phone`): the pool at two fifths of the width, a rule, and the deck; no
            // column, a tap opening the card large.
            Form::Phone { tall: false } => {
                let panes = pane_budget::phone(width as f32 / density, false, state.prefs.pool_visible);
                let pool = kotlin_round(panes.pool * density);
                let rule = if pool > 0 { kotlin_round(pane_budget::RULE * density) } else { 0 };
                let budget = pane_budget::Panes { pool: panes.pool as i32, ..nothing };
                (budget, pool + rule, width - pool - rule, under, None)
            }
            // A phone upright (`TallBuilder`): the deck over the pool's dock, the phone's margins either side.
            Form::Phone { tall: true } => {
                let dock = Dock::of(state, width, under, density);
                let margin = px(phone::MARGIN_DP);
                (nothing, margin, width - 2 * margin, under - dock.height, Some(dock))
            }
        };
        let mut pieces = Pieces::of(state, deck_width as f32, room as f32, density);
        // `deckHeight.toPx()`: the column less its row and the paper under it, each a dp length.
        let deck_height = (room as f32 / density - row_dp(state) as f32 - bottom_safe(state) as f32) * density;
        let (fit, full) = pieces.fitted(state, deck_width as f32, deck_height, density);
        // In dp, as Kotlin works it out, then a padding's whole pixels.
        let room_dp = deck_width as f32 / density;
        let full_width = full.fit.content_width / density;
        let inset = ((room_dp - full_width) / 2.0).max(0.0).min(((room_dp - ROW_LEAST) / 2.0).max(0.0));
        Frame {
            budget,
            density,
            deck_left,
            deck_width,
            height: room,
            pieces,
            fit,
            full,
            inset: kotlin_round(inset * density),
            form,
            dock,
        }
    }

    /// A length of pixels Kotlin turned into dp and back (`toDp()`, then a size's `roundToPx()`).
    fn round_trip(&self, px: f32) -> i32 {
        kotlin_round(px / self.density * self.density)
    }

    /// The size the pool's cells are about: the deck's card at the size that fills its column (`deckCardWidth`), 0
    /// before the deck is fitted.
    pub fn pool_card(&self) -> i32 {
        self.full.fit.sections.first().map_or(0, |s| self.round_trip(s.card_width))
    }
}

/// The page under its bar (`BuilderPage`), `width` × `height` pixels. What stands where in it is kept for the hands and for
/// the bar ([`BuilderState::frame`]).
pub(crate) fn body(kit: &Kit, state: &BuilderState, faces: &Faces, (width, height): (i32, i32)) -> Node {
    // An upright phone's dock keeps room for the pool's header as it was last laid out (`TallBuilder`'s `header`): it
    // is measured first, so the frame here and the one the window hits against are the same.
    if state.form == (Form::Phone { tall: true }) {
        let header = pool_header(kit, state, width, true);
        let tall = measure(&header, Constraints::up_to(width, INFINITY)).bounds.height;
        state.pool_header.set(tall as f32 / kit.density);
    }
    let frame = Rc::new(Frame::of(state, width, height, kit.density));
    *state.frame.borrow_mut() = Some(Rc::clone(&frame));
    let page = match state.form {
        Form::Desk | Form::Tablet => panes(kit, state, faces, &frame),
        Form::Phone { tall: true } => upright(kit, state, faces, &frame),
        Form::Phone { tall: false } => lying(kit, state, faces, &frame),
    };
    match strip(state, kit.density) {
        0 => page,
        strip => Node::stack((Bias::START, Bias::START), vec![page])
            .outside(vec![Modifier::FillMaxSize, Modifier::Padding(0, strip, 0, 0)]),
    }
}

/// The paper over the page in immersive mode ([`IMMERSIVE_TOP`]), in pixels.
fn strip(state: &BuilderState, density: f32) -> i32 {
    if state.immersive { kotlin_round(IMMERSIVE_TOP * density) } else { 0 }
}

/// The card in the air (`CarriedCard`), over everything, a finger's above the finger where a drop lands
/// (`CarryOffset.carried`): lifted and tilted as it goes, faint while the place it would take shows under it, and dimmed with
/// the words where it may not land.
pub(crate) fn carried(kit: &Kit, state: &BuilderState, faces: &Faces) -> Option<Node> {
    let carry = state.carry.as_ref()?;
    let card = state.cards.by_id(carry.card)?;
    let drawn = carry.drawn(carry.pointer, kit.density);
    let (width, height) = (kotlin_round(drawn.width), kotlin_round(drawn.height));
    let refused = carry.hover.is_some_and(|landing| !landing.accepted);
    let shown = Shown { corner: state.corner(&state.marks(), card, None), dimmed: refused, ..Shown::default() };
    let mut face = faces::face(kit, faces, Slot::Carried, card, width, height, shown);
    if carry.mark.is_some() && !refused {
        face = face.outside(vec![Modifier::Alpha(CARRIED_OVER)]);
    }
    let face = lean::carried(face, &state.lean);
    let at = (kotlin_round(drawn.left), kotlin_round(drawn.top));
    let mut parts = vec![face];
    if refused {
        parts.push(faces::count_mark(kit, "Not here", true));
    }
    let held = Node::stack((Bias::CENTER, Bias::CENTER), parts);
    Some(Node::place(vec![at], vec![held]).with(Modifier::FillMaxSize))
}

/// How much of a carried card is seen while the place it would take is marked under it.
const CARRIED_OVER: f32 = 0.55;

/// The desk's page: the pool, the deck and the side column, a pane's gap apart.
fn panes(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame) -> Node {
    let px = |dp: i32| kit.px(dp as f32);
    let budget = frame.budget;
    let mut row = Vec::new();
    if budget.pool > 0 {
        // The pool's cells are the deck's card at the size that fills its column (`deckCardWidth`).
        let card = frame.pool_card();
        row.push(
            pool(kit, state, faces, frame, card, px(budget.pool), frame.height)
                .with(Modifier::FillMaxHeight)
                .outside(vec![Modifier::Named(POOL.into()), Modifier::Width(px(budget.pool))]),
        );
        row.push(Node::space().with(Modifier::Width(px(pane_budget::PANE_GAP))));
    }
    row.push(deck(kit, state, faces, frame).with(Modifier::FillMaxHeight).named(DECK_WHEEL).weighted(1.0, true));
    if budget.column == 0 || !matches!(budget.holds, Holds::GroupsAndCard | Holds::Groups) {
        state.questions_away();
    }
    if budget.column > 0 {
        row.push(Node::space().with(Modifier::Width(px(pane_budget::PANE_GAP))));
        let column = match budget.holds {
            // The Groups part on top, the twelve lines and a blank of `GROUPS_PART`, and the card under it.
            Holds::GroupsAndCard => Node::column(
                0,
                Bias::START,
                vec![
                    Node::stack((Bias::START, Bias::START), vec![panel::groups(kit, state, true)])
                        .named(crew::spot(GROUPS_SPOT))
                        .with(Modifier::FillMaxWidth)
                        .with(Modifier::Height(kit.px(GROUPS_PART))),
                    inspector::card_part(kit, state, faces, px(budget.column), false)
                        .outside(vec![Modifier::Named(crew::spot(INSPECTOR)), Modifier::FillMaxWidth])
                        .weighted(1.0, true),
                ],
            )
            .with(Modifier::FillMaxSize),
            Holds::Groups => panel::groups(kit, state, true).named(crew::spot(GROUPS_SPOT)),
            Holds::Card => {
                inspector::card_part(kit, state, faces, px(budget.column), true).named(crew::spot(INSPECTOR))
            }
            Holds::Ai | Holds::None => Node::space(),
        };
        row.push(column.with(Modifier::FillMaxHeight).outside(vec![Modifier::Width(px(budget.column))]));
    }
    Node::row(0, Bias::START, row).with(Modifier::FillMaxSize).with(Modifier::Padding(
        px(pane_budget::MARGIN),
        0,
        px(pane_budget::MARGIN),
        0,
    ))
}

/// A row of tabs a finger's height (`DockTab`), each sharing the row: the one in use in Medium ink, the others quiet,
/// no rule under them. Each named `prefix` and its key, when it has one.
fn tabs(kit: &Kit, prefix: &str, tabs: &[(&str, Option<&str>, bool)], side: i32) -> Node {
    let cells = tabs
        .iter()
        .map(|(words, key, active)| {
            let cell = Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.words(words, *active, !*active)])
                .with(Modifier::FillMaxHeight)
                .weighted(1.0, true);
            match key {
                Some(key) => cell.named(format!("{prefix}{key}")),
                None => cell,
            }
        })
        .collect();
    Node::row(kit.px(8.0), Bias::CENTER, cells)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Height(kit.px(phone::ROW_DP as f32)))
        .with(Modifier::Padding(side, 0, side, 0))
}

/// A phone's pool (`PhonePool`): its tabs (Cards, Groups while the groups are out, Details), then the pool, `width`
/// pixels wide. Only Cards opens yet.
fn phone_pool(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame, width: i32, height: i32) -> Node {
    let count = state.groups.groups.groups.len().to_string();
    let mut shown: Vec<(&str, Option<&str>, bool)> = vec![("Cards", None, true)];
    if state.groups_on {
        shown.push(("Groups", None, false));
    }
    shown.push(("Details", None, false));
    let mut named: Vec<String> = shown.iter().map(|(w, ..)| (*w).to_string()).collect();
    if state.groups_on {
        named[1] = format!("Groups {count}");
    }
    let shown: Vec<(&str, Option<&str>, bool)> =
        named.iter().zip(&shown).map(|(w, (_, key, active))| (w.as_str(), *key, *active)).collect();
    let row = tabs(kit, "", &shown, kit.px(12.0));
    let card = frame.pool_card();
    let tall = height - kit.px(phone::ROW_DP as f32);
    Node::column(
        0,
        Bias::START,
        vec![row, pool(kit, state, faces, frame, card, width, tall).named(POOL).weighted(1.0, true)],
    )
    .with(Modifier::Width(width))
    .with(Modifier::FillMaxHeight)
}

/// A phone lying down (`BuilderPage`'s phone branch): the pool at its share of the width, a rule's paper, and the deck.
fn lying(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame) -> Node {
    let mut row = Vec::new();
    let pool = frame.deck_left - if frame.budget.pool > 0 { kit.px(pane_budget::RULE) } else { 0 };
    if pool > 0 {
        row.push(phone_pool(kit, state, faces, frame, pool, frame.height));
        row.push(Node::space().with(Modifier::Width(kit.px(pane_budget::RULE))));
    }
    row.push(deck(kit, state, faces, frame).with(Modifier::FillMaxHeight).named(DECK_WHEEL).weighted(1.0, true));
    Node::row(0, Bias::START, row).with(Modifier::FillMaxSize)
}

/// A phone upright (`TallBuilder`): the deck on top, between the phone's margins, and the pool's dock under it: the
/// dock's stops (Deck, Split, Pool), then the pool with its tabs.
fn upright(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame) -> Node {
    let margin = kit.px(phone::MARGIN_DP as f32);
    // Under a dock at Pool the deck has no room, and Kotlin's dock covers it whole with its paper: nothing of it is
    // laid out, so nothing of it is drawn under the dock or touched through it.
    let top = if frame.height > kit.px(row_dp(state) as f32) {
        deck(kit, state, faces, frame).outside(vec![Modifier::Height(frame.height)]).named(DECK_WHEEL)
    } else {
        Node::space().with(Modifier::Height(frame.height.max(0)))
    }
    .outside(vec![Modifier::Padding(margin, 0, margin, 0), Modifier::FillMaxWidth]);
    let Some(dock) = frame.dock else { return top };
    let stops: Vec<(&str, Option<&str>, bool)> = PoolStop::ENTRIES
        .iter()
        .map(|stop| (phone::stop_words(*stop), Some(stop.name()), *stop == dock.stop))
        .collect();
    let width = frame.deck_width + 2 * margin;
    let below = dock.height - kit.px(phone::ROW_DP as f32);
    let mut parts = vec![tabs(kit, DOCK, &stops, margin)];
    if below > 0 {
        parts.push(phone_pool(kit, state, faces, frame, width, below).weighted(1.0, true));
    }
    // Only what the dock's height holds is laid out: at Deck, its stops alone. Its paper stands over the deck, as
    // `TallBuilder`'s dock is held (`.hold()`), so a raised card at the deck's foot goes under it.
    let docked = Node::column(0, Bias::START, parts)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Height(dock.height))
        .with(Modifier::Ground(Ground::Paper(kit.colors.paper)))
        .with(Modifier::Clip);
    Node::column(0, Bias::START, vec![top, docked]).with(Modifier::FillMaxSize)
}

/// The pool (`PoolPane`), `width` × `height` pixels: its search, its lists and switches, its count, and its cards in
/// a grid of `deck_card` pixels' cells (0 for not yet known).
fn pool(
    kit: &Kit,
    state: &BuilderState,
    faces: &Faces,
    frame: &Frame,
    deck_card: i32,
    width: i32,
    height: i32,
) -> Node {
    let px = |dp: f32| kit.px(dp);
    let (results, _) = state.results();
    let phone = frame.form.phone();
    // Paper for the rail to come out over, where it does not stand beside the page; a phone has a little less paper round
    // its pool too (`PoolPane`'s `gutter`, its padding).
    let gutter = px(gutter(state, frame.form));
    let header = pool_header(kit, state, width - gutter, phone);
    // The grid has what the header and the filters leave: its rows are composed against that height.
    let mut header_height = measure(&header, Constraints::up_to(width - gutter, INFINITY)).bounds.height;
    let mut parts = vec![header];
    if state.prefs.filters_open {
        if frame.form == Form::Tablet {
            // The search pop-out, with every filter and the card read large.
            let opens = ActionStyle { opens: true, ..ActionStyle::default() };
            let action = kit.clone().for_touch(true).action("Advanced", opens);
            let advanced = action
                .pressing(Press::new(ADVANCED).caption("Advanced search"))
                .outside(vec![Modifier::Padding(px(16.0), 0, 0, 0)]);
            header_height += measure(&advanced, Constraints::up_to(width - gutter, INFINITY)).bounds.height;
            parts.push(advanced);
        }
        let rules = state.rules();
        let panel = Panel {
            kit,
            index: &state.cards,
            filter: &state.filter,
            rules: &rules,
            today: &state.today,
            filling: &state.filling,
            prefix: FILTER,
        };
        let pad = px(16.0);
        // On a phone at most a share of what is under the header, so a line of results stays.
        let most = if phone {
            px(FILTERS_MOST).min(((height - header_height) as f32 * PHONE_FILTER_SHARE) as i32)
        } else {
            px(FILTERS_MOST)
        };
        let filters = panel.draw().with(Modifier::Padding(pad, pad, pad, pad)).outside(vec![
            Modifier::Named(FILTERS_SCROLL.into()),
            Modifier::FillMaxWidth,
            Modifier::HeightIn(0, most.max(0)),
            Modifier::VerticalScrolled(px(SCROLL_REACH), state.scrolled.get().filters),
        ]);
        header_height += measure(&filters, Constraints::up_to(width - gutter, INFINITY)).bounds.height;
        parts.push(filters);
    }
    let grid_width = width - gutter - px(12.0);
    let grid = PoolGrid::for_frame(
        frame,
        results.len(),
        state.prefs.pool_columns,
        deck_card,
        grid_width,
        height - header_height,
    );
    let cards = if results.is_empty() && state.cards.size() > 0 {
        nothing_found(kit, state, width - gutter)
    } else {
        pool_grid(kit, state, faces, &results, &grid)
    };
    parts.push(cards.weighted(1.0, true));
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxSize).with(Modifier::Padding(gutter, 0, 0, 0))
}

/// The most of the pool's height its filters take (`FILTERS_MOST`), and the most of a phone's (`PHONE_FILTER_SHARE`).
const FILTERS_MOST: f32 = 380.0;
const PHONE_FILTER_SHARE: f32 = 0.45;
/// How far down the boxes that scroll on the builder's page are, in whole pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Scrolled {
    /// The pool's filters.
    pub filters: i32,
    /// The side column's card.
    pub card: i32,
    /// The groups over it.
    pub groups: i32,
}

/// The side column's two.
pub(crate) const CARD_SCROLL: &str = "scroll:column-card";
/// The groups'.
pub(crate) const GROUPS_SCROLL: &str = "scroll:column-groups";
/// The box the pool's filters scroll in.
pub(crate) const FILTERS_SCROLL: &str = "scroll:pool-filters";

/// What the pool says where it has no card to show: a list with nothing on it yet, or a search that found nothing.
fn nothing_found(kit: &Kit, state: &BuilderState, width: i32) -> Node {
    let pad = kit.px(24.0);
    let empty = state.lists.showing().filter(|list| list.ids.is_empty() && state.likeness.is_none());
    let title = |words: &str| kit.nu_text(words, Role::Title, kit.colors.ink, Some(2), TextAlign::Left);
    let said = match empty {
        Some(list) => {
            let line = format!(
                "Press L on any card, or use its menu, to put it on {}. Or search for cards to add.",
                list.name
            );
            let add = kit.action("Add cards", ActionStyle::default()).pressing(Press::new(lists::ADD));
            vec![title("Nothing on it yet."), kit.words(&line, false, false), add.outside(vec![kit.flush_start()])]
        }
        None => vec![title("No matches."), kit.words("Try fewer words, or turn off a filter.", false, false)],
    };
    Node::column(kit.px(8.0), Bias::START, said)
        .with(Modifier::Padding(pad, pad, pad, pad))
        .outside(vec![Modifier::WidthIn(0, width)])
}

/// The paper before the pool, in dp ([`RAIL_GUTTER`]): none where the index stands beside the page.
fn gutter(state: &BuilderState, form: Form) -> f32 {
    let stands = (state.prefs.rail_pinned || form.touch()) && !state.immersive;
    if form.phone() || stands { 0.0 } else { RAIL_GUTTER }
}

/// The pool's header (`PoolPane`), `width` pixels wide: its search, its lists and switches, and its count.
///
/// A finger's is drawn at a finger's lines (`PoolSearchTargetTest`), and a tablet's, 224 dp across, keeps no inset at its
/// end and says its count beside Text and Side.
fn pool_header(kit: &Kit, state: &BuilderState, width: i32, phone: bool) -> Node {
    let touch = state.form.touch();
    let tablet = touch && !phone;
    let kit = &kit.clone().for_touch(touch);
    let grid = tokens().grid;
    let px = |dp: f32| kit.px(dp);
    let answer = state.answer();
    let (shown, matched) = (answer.ids.len(), answer.matched);
    let size = state.cards.size();
    let placeholder =
        if size > 0 { format!("Search {} cards", pool_sync::grouped(size as i64)) } else { "Search cards".into() };
    let mut meta = if shown < matched {
        format!("{shown}{}{}", if tablet { " / " } else { " of " }, pool_sync::grouped(matched as i64))
    } else {
        pool_sync::grouped(matched as i64)
    };
    if state.prefs.search_effects && answer.by_text > 0 {
        meta.push_str(&format!(" \u{b7} {} by text", answer.by_text));
    }
    let (effects, to_side) = (state.prefs.search_effects, state.prefs.pool_to_side);
    if touch && to_side {
        meta.push_str(" \u{b7} double-tap adds to side");
    }
    let (across, top) = if phone { (12.0, 4.0) } else { (16.0, 12.0) };
    let end = if tablet { 0.0 } else { across };
    let switch = |name: &str, on: bool, words: &str, tip: &str| {
        let press = Press::new(name).caption(if on { "Turn off" } else { "Turn on" }).tip(tip, None);
        kit.toggle(on, words, true).pressing(press)
    };
    let text = "Also match the words printed on the card. Prefix name: or text: to choose one";
    let aside = if to_side {
        "Adding to the side deck. Shift adds to the main"
    } else {
        "Add to the side deck with right-click and Enter. Shift adds to the main"
    };
    let named = if touch && to_side { "To side" } else { "Side" };
    // The header's room: the pool less its own padding either side.
    let room = width - px(across) - px(end);
    // A deck card held over the pool leaves the deck if it is let go.
    let over = state.carry.as_ref().is_some_and(|c| c.from.is_some() && c.hover.is_some_and(|h| h.section.is_none()));
    let count = if over { kit.label("Let go to remove", false) } else { kit.label(&meta, true) };
    let mut lists = vec![
        lists::row(kit, state, room),
        Node::row(
            px((grid.unit * 2) as f32),
            Bias::CENTER,
            vec![switch(TEXT, effects, "Text", text), switch(TO_SIDE, to_side, named, aside)],
        ),
    ];
    let under = if tablet {
        lists.push(count);
        None
    } else {
        Some(count)
    };
    let mut lines = vec![search_line(kit, state, &placeholder, room), flow(px((grid.unit * 2) as f32), room, lists)];
    lines.extend(under);
    Node::column(px(grid.unit as f32), Bias::START, lines).with(Modifier::Padding(
        px(across),
        px(top),
        px(end),
        px((grid.unit * 3) as f32),
    ))
}

/// The pool's search line (`PoolSearchLine`, `SearchLine`): the field with `/`, `Filters…`, `Advanced…` and `Hide` on
/// one line while the field keeps its least width, else the field on a line of its own and the words under it.
fn search_line(kit: &Kit, state: &BuilderState, placeholder: &str, width: i32) -> Node {
    let px = |dp: f32| kit.px(dp);
    let gap = px(8.0);
    let facets = state.filter.active_facet_count();
    let open = state.prefs.filters_open;
    let filters = ActionStyle { opens: true, toggled: Some(open || facets > 0), ..ActionStyle::default() };
    let filters_words = if facets > 0 { format!("Filters {facets}") } else { "Filters".to_string() };
    let filters_does = if open { "Fold the filters" } else { "Every filter, under the search" };
    let words = || {
        let advanced = Press::new(ADVANCED)
            .caption("Advanced search")
            .tip("Advanced search: every filter, and the card read large", keys(DeskAction::AdvancedSearch).as_deref());
        let hide =
            Press::new(HIDE).caption("Hide the pool").tip("Hide the pool", keys(DeskAction::TogglePool).as_deref());
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let hide = kit.action("Hide", ActionStyle::default()).pressing(hide);
        let filters = kit.action(&filters_words, filters).pressing(Press::new(FILTERS).caption(filters_does));
        let mut said = vec![kit.keys("/"), filters];
        // A tablet's Hide is the first of the words and its Advanced is under Filters; a phone's dock is put away by its
        // grabber, not hidden.
        match state.form {
            Form::Tablet => said.insert(0, hide),
            Form::Phone { .. } => said.push(kit.action("Advanced", opens).pressing(advanced)),
            Form::Desk => said.extend([kit.action("Advanced", opens).pressing(advanced), hide]),
        }
        flow(gap, width, said)
    };
    // An input method's composing span is drawn underlined.
    let field = kit.field_typed(&state.query, None, placeholder, state.search_caret(), state.composing);
    let field = field.outside(vec![Modifier::Press(Press::field(SEARCH))]).named(SEARCH);
    // The words are measured first, as `SearchLine` measures them before it gives the field its room.
    let words_width = measure(&words(), Constraints::up_to(width, INFINITY)).bounds.width;
    let room = width - words_width - gap;
    if room >= px(SEARCH_FIELD_MIN) {
        Node::row(gap, Bias::CENTER, vec![field.with(Modifier::Width(room)), words()])
    } else {
        Node::column(gap, Bias::START, vec![field.with(Modifier::Width(width)), words()])
    }
}

/// A `FlowRow` of `children`, `gap` apart either way, each line's items centred down it: as many to a line as fit
/// `width`.
pub(crate) fn flow(gap: i32, width: i32, children: Vec<Node>) -> Node {
    let widths: Vec<i32> =
        children.iter().map(|c| measure(c, Constraints::up_to(INFINITY, INFINITY)).bounds.width).collect();
    let mut lines: Vec<Vec<Node>> = Vec::new();
    let mut used = 0;
    for (child, size) in children.into_iter().zip(widths) {
        match lines.last_mut() {
            Some(line) if used + gap + size <= width => {
                line.push(child);
                used += gap + size;
            }
            _ => {
                lines.push(vec![child]);
                used = size;
            }
        }
    }
    let mut rows: Vec<Node> = lines.into_iter().map(|line| Node::row(gap, Bias::CENTER, line)).collect();
    if rows.len() == 1 { rows.remove(0) } else { Node::column(gap, Bias::START, rows) }
}

/// The pool's cards (`LazyVerticalGrid` with `DeckSized`): as many columns as cards of the deck's size fill, rounded
/// to the nearest, each cell at a card's ratio, scrolled as far as [`BuilderState::pool_scroll`] says, and only the
/// lines that reach into its height composed.
fn pool_grid(kit: &Kit, state: &BuilderState, faces: &Faces, results: &[&Card], grid: &PoolGrid) -> Node {
    let px = |dp: f32| kit.px(dp);
    let count = grid.columns();
    let mut at = Vec::new();
    let mut cells = Vec::new();
    // The keyboard's place in the results, while the search has the keys, is drawn as the selection; on a touch screen
    // only with a keyboard attached (`NEUE.md` §1b, 1.3.4), which the preview does not tell yet, so never there.
    let cursor =
        (state.search_focused && !state.form.touch()).then(|| state.pool_cursor.min(results.len().saturating_sub(1)));
    let mut raised = None;
    let marks = state.marks();
    for (line, y) in grid.shown(grid.pixels(&state.pool_scroll)) {
        let mut x = grid.start;
        for (col, card) in results.iter().enumerate().skip(line * count).take(count).map(|(i, c)| (i % count, c)) {
            let i = line * count + col;
            let selected =
                matches!(state.selection, Some(Selection::InPool(id, _)) if id == card.id) || cursor == Some(i);
            // A pool card in the air is dimmed where it was picked up from.
            let held = state.carry.as_ref().is_some_and(|c| c.from.is_none() && c.card == card.id);
            let name = format!("{TARGET}pool:{i}");
            let shown = Shown {
                copies: state.copies_in_deck(card),
                dimmed: state.remaining(card) == 0 || held,
                selected,
                hovered: state.pointed.as_deref() == Some(name.as_str()),
                corner: state.corner(&marks, card, None),
                ..Shown::default()
            };
            if selected {
                raised = Some(cells.len());
            }
            let width = grid.widths[col];
            let face = faces::face(kit, faces, Slot::Pool(card.id.0), card, width, aspect_height(width), shown);
            let face = lean::leaning(face, &state.lean, &name, (false, selected));
            cells.push(faces::targeted(face, name));
            at.push((x, y));
            x += width;
        }
    }
    // The selected card over its neighbours (`zIndex` 1), so its frame is seen whole.
    if let Some(i) = raised {
        let cell = cells.remove(i);
        cells.push(cell);
        let place = at.remove(i);
        at.push(place);
    }
    // The grid clips as a lazy grid does, only top and bottom: a selected card's frame is seen whole at its side. What
    // the wheel scrolls is the grid inside its end padding (`Modifier.padding(end = 12.dp)` before the grid's own).
    Node::place(at, cells).outside(vec![
        Modifier::FillMaxSize,
        Modifier::Padding(0, 0, px(12.0), 0),
        Modifier::Named(POOL_WHEEL.into()),
        Modifier::ScrollClip(px(SCROLL_REACH)),
        Modifier::FillMaxSize,
    ])
}

/// How far down the pool's results are scrolled, as `LazyGridState` keeps it: the first item of the first line laid out
/// (a line in the padding over the first is laid out too), how many pixels of the list are above that line's top, and
/// the fraction of a pixel a scroll asked for and the grid did not move yet (`scrollToBeConsumed`). By the item, not the
/// pixel, so a pool whose rows change width stays on the same cards, as Compose's does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PoolScroll {
    /// The first item of the first line laid out (`firstVisibleItemIndex`).
    pub first: usize,
    /// How far the list is scrolled past that line's top, in pixels (`firstVisibleItemScrollOffset`).
    pub offset: i32,
    /// A scroll's fraction of a pixel, kept for the next.
    pub rest: f32,
}

/// The pool's grid (`LazyVerticalGrid` with `DeckSized` and its content padding), `width` × `viewport` pixels inside
/// its end padding: each column's width, a line's height, the padding round the cells and how many cells there are.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolGrid {
    /// Each column's width, the wider first.
    pub widths: Vec<i32>,
    /// A line's height: its widest cell's at a card's ratio.
    pub line: i32,
    /// Paper before the first column, over the first line and under the last (`contentPadding`).
    pub start: i32,
    /// Over the first line.
    pub top: i32,
    /// Under the last line.
    pub bottom: i32,
    /// The grid's height, what it shows of its lines.
    pub viewport: i32,
    /// How many cells it holds.
    pub count: usize,
}

impl PoolGrid {
    /// The grid for `count` results at `density`, its cells about `deck_card` pixels wide (0 for not yet known),
    /// `width` × `viewport` pixels, `columns` of them when the preferences ask for a number (0 for the deck's size).
    pub fn of(count: usize, columns: i32, density: f32, deck_card: i32, width: i32, viewport: i32) -> Self {
        let px = |dp: f32| kotlin_round(dp * density);
        let (start, top, end, bottom) = (px(16.0), px(12.0), px(4.0), px(16.0));
        let available = width - start - end;
        let want = if deck_card > 0 { deck_card } else { px(POOL_TARGET) }.max(1);
        let count_of = if columns > 0 {
            columns
        } else {
            ((available as f32 / want as f32).round_ties_even() as i32).clamp(2, 12)
        };
        let cell = available / count_of;
        let extra = available % count_of;
        let widths: Vec<i32> = (0..count_of).map(|i| if i < extra { cell + 1 } else { cell }).collect();
        PoolGrid { line: aspect_height(widths[0]), widths, start, top, bottom, viewport, count }
    }

    /// The grid as `frame`'s form lays it out: a phone's as many across as its card size allows a finger
    /// (`DeckSized` with `PhoneCardSize.poolColumns`), every other as [`PoolGrid::of`].
    pub fn for_frame(frame: &Frame, count: usize, columns: i32, deck_card: i32, width: i32, viewport: i32) -> Self {
        let density = frame.density;
        let columns = if frame.form.phone() {
            // `availableSize`: the grid inside its content padding, in dp.
            let available = (width - kotlin_round(16.0 * density) - kotlin_round(4.0 * density)) as f32 / density;
            PhoneCardSize::Overview.pool_columns(available, columns)
        } else {
            columns
        };
        PoolGrid::of(count, columns, density, deck_card, width, viewport)
    }

    /// How many cells a line holds.
    pub fn columns(&self) -> usize {
        self.widths.len()
    }

    /// How many lines the cells fill.
    pub fn lines(&self) -> usize {
        self.count.div_ceil(self.columns())
    }

    /// The most it scrolls: its last line's bottom and the padding under it at the viewport's bottom.
    pub fn most(&self) -> i32 {
        let content = self.top + self.lines() as i32 * self.line + self.bottom;
        (content - self.viewport).max(0)
    }

    /// How many pixels of the list are above the viewport's top for `scroll`, held within what the grid can scroll (the
    /// measure's scroll back when the lines no longer reach the bottom).
    pub fn pixels(&self, scroll: &PoolScroll) -> i32 {
        let line = (scroll.first / self.columns().max(1)) as i32;
        (line * self.line + scroll.offset).clamp(0, self.most())
    }

    /// The scroll `pixels` down, as the measure leaves it: its first line the first whose bottom is below the grid's top
    /// (a line in the padding over the first is laid out), never past the last.
    pub fn position(&self, pixels: i32, rest: f32) -> PoolScroll {
        let line = if pixels > self.top && self.line > 0 { (pixels - self.top) / self.line } else { 0 };
        let line = line.min(self.lines().saturating_sub(1) as i32).max(0);
        PoolScroll { first: line as usize * self.columns(), offset: pixels - line * self.line, rest }
    }

    /// The lines laid out at `pixels` down, and where each stands from the grid's top: every line with any of it below
    /// the grid's top and its top above the grid's bottom.
    pub fn shown(&self, pixels: i32) -> Vec<(usize, i32)> {
        (0..self.lines())
            .map(|line| (line, self.top + line as i32 * self.line - pixels))
            .filter(|(_, y)| y + self.line > 0)
            .take_while(|(_, y)| *y < self.viewport)
            .collect()
    }

    /// The scroll after the wheel asks for `pixels` more down the list (negative for up), as `LazyGridState.onScroll`
    /// takes it: whole pixels moved, the fraction kept for the next, and nothing kept at an end.
    pub fn scrolled(&self, scroll: &PoolScroll, pixels: f32) -> PoolScroll {
        let now = self.pixels(scroll);
        let wanted = scroll.rest + pixels;
        if wanted.abs() <= 0.5 {
            return PoolScroll { rest: wanted, ..self.position(now, 0.0) };
        }
        let step = kotlin_round(wanted);
        let next = now.saturating_add(step).clamp(0, self.most());
        let rest = if next - now == step { wanted - step as f32 } else { 0.0 };
        self.position(next, rest)
    }

    /// The scroll with `item`'s line at the grid's top (`scrollToItem`), as far as the grid can scroll.
    pub fn to_item(&self, item: usize) -> PoolScroll {
        let line = (item / self.columns().max(1)) as i32;
        self.position((line * self.line).clamp(0, self.most()), 0.0)
    }
}

/// `Modifier.aspectRatio(CARD_RATIO)`: the height that goes with `width`.
pub(crate) fn aspect_height(width: i32) -> i32 {
    kotlin_round(width as f32 / CARD_RATIO)
}

/// The deck (`DeckColumn`, `DeckBody`): its row over it, then each section on show, fitted to the column, and a deck
/// the wheel has made smaller standing down the room it leaves (`standing(DeckZoom.centring(zoom))`), any in immersive
/// mode in the middle of it.
fn deck(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame) -> Node {
    let fit = &frame.fit.fit;
    let row = lens_row(kit, state, &frame.budget, frame.deck_width, frame.inset);
    let content_width = frame.round_trip(fit.content_width);
    let mut panes_of = Vec::new();
    let mut tall = 0;
    for (section, section_fit) in frame.pieces.sections.iter().zip(&fit.sections) {
        let grid_height = frame.round_trip(section_fit.grid_height);
        tall += kit.px(pad_top(section.section)) + grid_height + kit.px(air());
        panes_of.push(section_pane(kit, state, faces, frame, section, section_fit, (content_width, grid_height)));
    }
    let (above, below) = (kit.px(row_dp(state) as f32), kit.px(bottom_safe(state) as f32));
    let share = if state.immersive { 0.5 } else { deck_zoom::centring(state.prefs.deck_zoom) };
    let down = standing(share, frame.height - above - below, tall);
    let sections = Node::column(0, Bias::START, panes_of)
        .outside(vec![Modifier::Padding(0, above + down, 0, below), Modifier::FillMaxSize]);
    Node::stack((Bias::START, Bias::START), vec![row, sections]).with(Modifier::FillMaxSize)
}

/// `standing(fraction)`: where the first of a column's children, `tall` pixels of them together, starts down `room`
/// pixels: at the top, in the middle as `Arrangement.Center` rounds it, or that fraction of the room they leave. A deck
/// taller than its room scrolls in Kotlin and so stands at the top.
fn standing(fraction: f32, room: i32, tall: i32) -> i32 {
    if fraction == 0.0 {
        0
    } else if (fraction - 0.5).abs() < f32::EPSILON {
        kotlin_round((room - tall).max(0) as f32 / 2.0)
    } else {
        kotlin_round((room - tall).max(0) as f32 * fraction)
    }
}

/// The deck's own words to press: its groups out or in, the foil, the Extra and the Side Deck, and how the groups stand.
pub const GROUPS: &str = "deck:groups";
/// The foil on every face.
pub const FOIL: &str = "deck:foil";
/// The Extra Deck.
pub const EXTRA: &str = "deck:extra";
/// The Side Deck.
pub const SIDE: &str = "deck:side";
/// The pool brought back, and the side column.
pub const SHOW_POOL: &str = "deck:show-cards";
/// The side column.
pub const SHOW_COLUMN: &str = "deck:show-column";
/// How the groups stand; each of the three is this and its words, `deck:arrange:as-is`.
pub const ARRANGE: &str = "deck:arrange";

/// The deck's row (`LensRow`): Groups and its set, Foil, Extra and Side, the counts in the room left, and the
/// arrangement.
fn lens_row(kit: &Kit, state: &BuilderState, budget: &Panes, width: i32, inset: i32) -> Node {
    let px = |dp: f32| kit.px(dp);
    let deck = &state.deck;
    let on = state.groups_on;
    // A narrow deck gives up the set's long name first, then the long words, and never a word (`narrow`, `tight`).
    let row = (width - 2 * inset) as f32 / kit.density;
    let (narrow, tight) = (row < 860.0, row < 720.0);
    let gap = px(if tight { 8.0 } else { 12.0 });
    let set_width = if tight {
        72.0
    } else if narrow {
        120.0
    } else {
        180.0
    };
    let toggle = |name: &str, shown: bool, words: &str, tip: &str, key: Option<&str>| {
        let press = Press::new(name).caption(if shown { "Turn off" } else { "Turn on" }).tip(tip, key);
        kit.toggle(shown, words, true).pressing(press)
    };
    let groups = if on {
        "Hide the groups: the plain deck"
    } else {
        "Your groups: the deck in pieces, and each group to edit beside it"
    };
    let foil =
        if state.prefs.foil { "Foil off: plain card faces" } else { "Foil on: the holographic border on every card" };
    let (extra, side) = (state.prefs.extra_visible, state.prefs.side_visible);
    let shows = |shown: bool, what: &str| format!("{} the {what} deck", if shown { "Hide" } else { "Show" });
    let (extra_words, side_words) = if tight { ("Ex", "Si") } else { ("Extra", "Side") };
    // A pane hidden, or a layer, is brought out by a word on this row: the pool's at its start, the column's at its end.
    let beside = !state.form.phone();
    let plain = |words: &str, name: &str, caption: &str, key| {
        let press = Press::new(name).caption(caption).tip(caption, keys(key).as_deref());
        kit.action(words, ActionStyle::default()).pressing(press)
    };
    let cards = (beside && (budget.pool_layer || !state.prefs.pool_visible))
        .then(|| plain("Show cards", SHOW_POOL, "The pool", DeskAction::TogglePool));
    let column = budget.column_layer || (budget.holds == Holds::None && !state.prefs.inspector_visible);
    let column = (beside && column).then(|| {
        plain(if on { "Show groups" } else { "Show card" }, SHOW_COLUMN, "The side column", DeskAction::ToggleInspector)
    });
    let mut before = Vec::from_iter(cards);
    before.extend([
        toggle(GROUPS, on, "Groups", groups, keys(DeskAction::ToggleKeys).as_deref()),
        sets::button(kit, state, set_width),
        toggle(FOIL, state.prefs.foil, "Foil", foil, None),
        toggle(EXTRA, extra, extra_words, &shows(extra, "extra"), None),
        toggle(SIDE, side, side_words, &shows(side, "side"), None),
    ]);
    // On a row too tight for the three words, one button and the three in its menu (`ArrangementMenu`).
    let after = if tight {
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        vec![kit.action(state.prefs.arrangement.words(), opens).pressing(Press::new(ARRANGE).caption("Arrange"))]
    } else {
        // Off, every one is quiet: none is in force until the groups are.
        let tip =
            "As is keeps your order; Fitted fits the groups together as blocks; Separate gives each group its own rows";
        let options = Arrangement::ALL.into_iter().map(|a| {
            let chosen = on && a == state.prefs.arrangement;
            let press = Press::new(format!("{ARRANGE}:{}", a.key()));
            kit.chosen_word(a.words(), chosen, chosen)
                .pressing(press.tip(tip, keys(DeskAction::GroupArrangement).as_deref()))
        });
        vec![Node::row(0, Bias::CENTER, options.collect())]
    };
    // The deck's first question, the one number that moves as it is edited.
    let asked = if tight || state.form.phone() { None } else { questions::headline(state) }.map(|words| {
        let tip = "Your first question: going first \u{b7} going second. Edit it over the groups";
        // Kotlin's hangs a tip on words that are no control.
        kit.label(&words, true).pressing(Press::new(ASKED).caption("").tip(tip, None))
    });
    let after: Vec<Node> = asked.into_iter().chain(after).chain(column).collect();
    // The counts have the room the rest of the row leaves (`CountLine`'s weight).
    let taken: i32 =
        before.iter().chain(&after).map(|n| measure(n, Constraints::up_to(INFINITY, INFINITY)).bounds.width).sum();
    let room = width - 2 * inset - taken - gap * (before.len() + after.len()) as i32;
    let mut items = before;
    items.push(count_line(kit, deck, room).weighted(1.0, true));
    items.extend(after);
    Node::row(gap, Bias::CENTER, items).with(Modifier::FillMaxSize).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Height(kit.px(row_dp(state) as f32)),
        Modifier::Padding(inset, 0, inset, 0),
    ])
}

/// The deck's counts (`CountLine`, `DeckCounts`): the longest of its forms whose words fit `room`, at its end, in Label
/// quiet, or nothing where none does; read as words whatever is drawn.
fn count_line(kit: &Kit, deck: &Deck, room: i32) -> Node {
    let (main, extra, side) = (deck.main.len(), deck.extra.len(), deck.side.len());
    let dot = " \u{b7} ";
    let forms = [
        format!("Main {main}{dot}Extra {extra}{dot}Side {side}"),
        format!("Main {main}{dot}Ex {extra}{dot}Si {side}"),
        format!("{main}{dot}{extra}{dot}{side}"),
    ];
    let spoken = format!("Main {main}, Extra {extra}, Side {side}");
    let shown = forms.iter().find(|form| kit.width_of(form, Role::Label) <= room);
    let label = shown.map(|form| kit.label(form, true).with(Modifier::Says(spoken)));
    Node::stack((Bias::END, Bias::CENTER), label.into_iter().collect())
}

/// A section of the deck (`DeckSectionPane`): its paper over and under, its pieces' outlines and name tabs behind its
/// cards, and its cards each in its own cell, placed as `PiecePlacer` places them at rest and rounded as `DeckCardSlot`
/// rounds them.
fn section_pane(
    kit: &Kit,
    state: &BuilderState,
    faces: &Faces,
    frame: &Frame,
    section: &Section,
    fit: &SectionFit,
    (width, height): (i32, i32),
) -> Node {
    let pieces = &frame.pieces;
    let ids = state.deck.section(section.section);
    let rest = rests(frame, section, fit, ids.len());
    let word = section_word(section.section);
    let mut at = Vec::new();
    let mut cells = Vec::new();
    let mut copies: Vec<(CardId, usize)> = Vec::new();
    let mut raised = None;
    let marks = state.marks();
    for (p, (id, (left, top))) in ids.iter().zip(&rest).enumerate() {
        // Which copy of its card the cell holds: with the passcode, its key in the section.
        let copy = if let Some(seen) = copies.iter_mut().find(|(c, _)| c == id) {
            seen.1 += 1;
            seen.1
        } else {
            copies.push((*id, 0));
            0
        };
        // `round(left).toInt()`: Kotlin's `round` takes a half to the even.
        let x = left.round_ties_even() as i32;
        let y = top.round_ties_even() as i32;
        let right = (left + fit.card_width).round_ties_even() as i32;
        let bottom = (top + fit.card_height).round_ties_even() as i32;
        let Some(card) = state.cards.by_id(*id) else { continue };
        let slot = Slot::Deck(section.section, id.0, copy);
        let selected = matches!(state.selection, Some(Selection::InDeck(_, s, at)) if s == section.section && at == p);
        if selected {
            raised = Some(cells.len());
        }
        let name = format!("{TARGET}{word}:{p}");
        let shown = Shown {
            selected,
            hovered: state.pointed.as_deref() == Some(name.as_str()),
            corner: state.corner(&marks, card, Some(section.section)),
            ..Shown::default()
        };
        let face = faces::face(kit, faces, slot, card, right - x, bottom - y, shown);
        let face = lean::leaning(face, &state.lean, &name, (true, selected));
        cells.push(faces::targeted(face, name));
        at.push((x, y));
    }
    // The selected card over its neighbours (`zIndex` 2), so its frame is seen whole.
    if let Some(i) = raised {
        let cell = cells.remove(i);
        cells.push(cell);
        let place = at.remove(i);
        at.push(place);
    }
    // The card the bump is over is drawn above its neighbours, so its lift is never tucked under the next one along.
    let over = Over(lean::under_the_bump(&state.lean), usize::from(raised.is_some()));
    let mut grid = Node::place(at, cells)
        .with(Modifier::Width(width))
        .with(Modifier::Height(height))
        .named(format!("{GRID}{word}"));
    if !section.keying.is_empty() && pieces.crack > 0.01 {
        let outlines = Outlines {
            keying: &section.keying,
            pieces: &section.pieces,
            at: &rest,
            card_width: fit.card_width,
            card_height: fit.card_height,
            palette: markers::palette(&state.prefs.group_palette),
            tab: Some(pieces.tab),
            frame: kit.density * markers::FRAME,
            role: &tokens().types.label,
        };
        if let Some(painter) = markers::outlines(kit, &outlines) {
            grid = grid.with(Modifier::Draw(painter));
        }
    }
    let grid = grid.with(Modifier::Over(over));
    Node::stack((Bias::CENTER, Bias::START), vec![grid])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(0, kit.px(pad_top(section.section)), 0, kit.px(air())))
        .named(format!("{PANE}{word}"))
}

/// What a pointer can be over on the page, by the names its boxes are given: a card, by `card:pool:<row>` or
/// `card:<section>:<position>`.
pub const TARGET: &str = "card:";

/// The deck's first question on its row, which says what it is and does nothing.
const ASKED: &str = "deck:asked";

/// The pool's own words to press: its filters out or in, the search pop-out, the pool put away, its search reading the
/// cards' text, and what is added going to the Side Deck.
pub const FILTERS: &str = "pool:filters";
/// The search pop-out.
pub const ADVANCED: &str = "pool:advanced";
/// The pool put away.
pub const HIDE: &str = "pool:hide";
/// The search reads the cards' text too.
pub const TEXT: &str = "pool:text";
/// What is added goes to the Side Deck.
pub const TO_SIDE: &str = "pool:side";
/// What each value of the pool's filters begins with.
pub const FILTER: &str = "pool:filter:";

/// The pool's search field.
pub const SEARCH: &str = "field:search";

/// An upright phone's dock's stops (`dock:PEEK`, `dock:HALF`, `dock:FULL`): a finger's tap moves the dock there.
pub const DOCK: &str = "dock:";

/// A deck section's grid of cards (`grid:<section>`), where its cards are placed from.
pub const GRID: &str = "grid:";

/// A deck section's whole pane, its paper over and under included (`pane:<section>`): where a card let go lands in it.
pub const PANE: &str = "pane:";

/// The pool's whole pane (`pool`): a deck card let go over it leaves the deck.
pub const POOL: &str = "pool";

/// What the wheel turns, by the names of their boxes: the pool's grid, which it scrolls (`wheel:pool`), and the deck,
/// which it sizes (`wheel:deck`, `DeckBody`).
pub const WHEEL: &str = "wheel:";

/// The pool's grid inside its end padding: the wheel scrolls it.
pub const POOL_WHEEL: &str = "wheel:pool";

/// The deck's column, its row included: the wheel sizes the deck, and with Shift and the groups out sets their gap.
pub const DECK_WHEEL: &str = "wheel:deck";

/// A section's word in the names of its boxes.
pub fn section_word(section: DeckSection) -> &'static str {
    match section {
        DeckSection::Main => "main",
        DeckSection::Extra => "extra",
        DeckSection::Side => "side",
    }
}

/// Where each of a section's `count` cards rests from its grid's top left, in pixels (`PiecePlacer.rest`).
fn rests(frame: &Frame, section: &Section, fit: &SectionFit, count: usize) -> Vec<(f32, f32)> {
    let placer = Placer {
        columns: fit.columns,
        card_width: fit.card_width,
        card_height: fit.card_height,
        gap: section.gap_x,
        gap_y: section.gap_y,
        pieces: &section.pieces,
        crack: frame.pieces.crack,
        label_room: frame.pieces.label_room(section),
    };
    (0..count as i32).map(|p| (placer.x(p), placer.y(p))).collect()
}

/// A section's cards as a drop reads them (`GridGeometry`, less where the grid stands, which is the page's): each card's
/// size and resting place, each position's passcode, and in bands each position's group and the Fitted order as drawn.
pub struct Places {
    /// Which section.
    pub section: DeckSection,
    /// A card's width, in pixels.
    pub card_width: f32,
    /// And its height.
    pub card_height: f32,
    /// Where each card rests from the grid's top left.
    pub rests: Vec<(f32, f32)>,
    /// Each position's passcode.
    pub ids: Vec<i32>,
    /// In bands, each position's group.
    pub band_keys: Option<Vec<Option<String>>>,
    /// In bands, the Fitted order as drawn (`BandLayout.setOrder`).
    pub band_sets: Option<Vec<i32>>,
}

impl Frame {
    /// Every section on show as a drop reads it.
    pub fn places(&self, state: &BuilderState) -> Vec<Places> {
        self.pieces
            .sections
            .iter()
            .zip(&self.fit.fit.sections)
            .map(|(section, fit)| {
                let ids: Vec<i32> = state.deck.section(section.section).iter().map(|id| id.0).collect();
                let bands = self.pieces.bands.as_ref().filter(|_| section.section == DeckSection::Main);
                Places {
                    section: section.section,
                    card_width: fit.card_width,
                    card_height: fit.card_height,
                    rests: rests(self, section, fit, ids.len()),
                    band_keys: bands.map(|_| section.keying.of_cell.clone()),
                    band_sets: bands.and_then(|b| b.set_order(&ids).ok()),
                    ids,
                }
            })
            .collect()
    }
}

/// `GROUPS_PART`: how tall the side column's Groups part is, so the card part starts 360 down.
const GROUPS_PART: f32 = 360.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> BuilderState {
        let main = (0..40).map(CardId).collect();
        let deck = Deck { main, extra: (0..15).map(CardId).collect(), side: (0..15).map(CardId).collect() };
        BuilderState::new(Vec::new(), deck, "deck", StoredGroups::default(), "2026-12-15")
    }

    #[test]
    fn the_panes_and_the_deck_stand_where_kotlin_s_do_in_a_1920_by_1080_window() {
        let state = scene();
        let frame = Frame::of(&state, 1920, 1080 - 48, 1.0);
        assert_eq!((frame.budget.pool, frame.budget.deck, frame.budget.column), (344, 1120, 344));
        assert_eq!((frame.deck_left, frame.deck_width, frame.height, frame.inset), (400, 1120, 1032, 0));
        let main = frame.fit.fit.sections[0];
        assert!((main.card_width - 112.0).abs() < 1e-3, "{main:?}");
        assert_eq!(frame.round_trip(main.grid_height), 653);
        assert_eq!(frame.round_trip(frame.fit.fit.sections[1].grid_height), 109);
    }

    /// `PoolSearchTargetTest` at its own widths: the desk's search keeps its line, and a narrow tablet's field has its own.
    #[test]
    fn the_search_line_breaks_where_the_field_would_have_no_room() {
        let fonts = neue_kit::fonts::Fonts::new().expect("the fonts");
        let kit = Kit::new(fonts, *tokens().colors(neue_kit::tokens::Look::Light, false), 1.0);
        let mut state = scene();
        let mut tall = |form: Form, width: i32| {
            state.form = form;
            let line = search_line(&kit.clone().for_touch(form.touch()), &state, "Search 14,711 cards", width);
            measure(&line, Constraints::up_to(width, INFINITY)).bounds.height
        };
        assert_eq!(tall(Form::Desk, 372), 28);
        assert_eq!((tall(Form::Tablet, 240), tall(Form::Tablet, 256)), (48 + 8 + 48, 48 + 8 + 48));
        assert!(tall(Form::Phone { tall: true }, 336) >= 48);
    }

    #[test]
    fn the_preferences_are_kotlin_s_defaults() {
        let prefs = Preferences::default();
        assert_eq!(prefs.arrangement, Arrangement::Fitted);
        assert!(prefs.extra_visible && prefs.side_visible && prefs.auto_save && prefs.foil && prefs.search_effects);
        assert!(prefs.pool_visible && prefs.inspector_visible && !prefs.pool_to_side);
        assert_eq!((prefs.deck_zoom, prefs.pool_columns), (1.0, 0));
    }

    #[test]
    fn the_pool_scrolls_as_a_lazy_grid_measures_it() {
        // Sixty cards in two columns of 140, lines 204 high, 12 over and 16 under, in a grid 900 high.
        let grid = PoolGrid::of(60, 0, 1.0, 112, 300, 900);
        assert_eq!((grid.columns(), grid.line, grid.lines()), (2, 204, 30));
        assert_eq!(grid.most(), 12 + 30 * 204 + 16 - 900);
        // A line whose bottom is in the padding over the first is still laid out; one whose bottom is at the top is not.
        assert_eq!(grid.position(420, 0.0), PoolScroll { first: 4, offset: 12, rest: 0.0 });
        assert_eq!(grid.position(419, 0.0), PoolScroll { first: 2, offset: 215, rest: 0.0 });
        assert_eq!(grid.shown(420).first(), Some(&(2, 0)));
        assert_eq!(grid.shown(420).last(), Some(&(6, 816)));
        // Whole pixels move, the fraction waits for the next turn, and nothing is kept at an end.
        let once = grid.scrolled(&PoolScroll::default(), 30.4);
        assert_eq!((grid.pixels(&once), once.rest), (30, 30.4 - 30.0));
        let twice = grid.scrolled(&once, 30.4);
        assert_eq!(grid.pixels(&twice), 61);
        assert_eq!(grid.scrolled(&PoolScroll::default(), -45.0), PoolScroll::default());
        assert_eq!(grid.pixels(&grid.scrolled(&PoolScroll::default(), 9_000.0)), grid.most());
        // By the item: the same first card on rows a card narrower, held back from the end once they are shorter.
        let narrower = PoolGrid::of(60, 0, 1.0, 94, 300, 900);
        assert_eq!(narrower.columns(), 3);
        assert_eq!(narrower.pixels(&PoolScroll { first: 4, offset: 12, rest: 0.0 }), 137 + 12);
        assert_eq!(narrower.pixels(&PoolScroll { first: 50, offset: 148, rest: 0.0 }), narrower.most());
        // `scrollToItem`: the item's line at the top, as far as the grid scrolls.
        assert_eq!(grid.pixels(&grid.to_item(10)), 5 * 204);
        assert_eq!(grid.pixels(&grid.to_item(59)), grid.most());
    }

    #[test]
    fn a_search_is_kept_until_the_search_or_the_pool_changes() {
        let card = |id: i32, name: &str| Card { id: CardId(id), name: name.into(), ..Card::default() };
        let mut state = BuilderState::new(
            vec![card(1, "Made-up Abacus"), card(2, "Made-up Anchor")],
            Deck::default(),
            "deck",
            StoredGroups::default(),
            "2026-12-15",
        );
        let names = |state: &BuilderState| state.results().0.iter().map(|c| c.id.0).collect::<Vec<_>>();
        assert_eq!(names(&state), [1, 2]);
        state.query = "anchor".into();
        assert_eq!(names(&state), [2], "a new search is searched");
        assert_eq!(names(&state), [2]);
        state.renew_pool(CardIndex::build(vec![card(3, "Made-up Anchorage")]));
        assert_eq!(names(&state), [3], "a renewed pool is searched");
        state.prefs.search_effects = false;
        assert_eq!(names(&state), [3]);
    }

    #[test]
    fn a_deck_the_wheel_made_smaller_stands_down_the_room_it_leaves() {
        assert_eq!(standing(0.0, 900, 600), 0);
        assert_eq!(standing(0.5, 900, 601), 150);
        assert_eq!(standing(0.25, 900, 600), 75);
        // Taller than its room, it stands at the top.
        assert_eq!(standing(0.5, 600, 900), 0);
        assert_eq!(standing(0.25, 600, 900), 0);
    }

    #[test]
    fn at_twice_the_density_the_deck_is_fitted_in_pixels() {
        let state = scene();
        let frame = Frame::of(&state, 3840, 2160 - 96, 2.0);
        assert_eq!((frame.budget.pool, frame.budget.deck, frame.budget.column), (344, 1120, 344));
        assert_eq!((frame.deck_left, frame.deck_width, frame.height, frame.inset), (800, 2240, 2064, 0));
        let main = frame.fit.fit.sections[0];
        assert!((main.card_width - 224.0).abs() < 1e-3, "{main:?}");
    }
}
