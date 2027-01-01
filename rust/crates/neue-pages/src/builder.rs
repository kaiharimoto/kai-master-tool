//! The builder page (`01 Builder`) as the Kotlin app lays it out on the desk: the window's bar with the deck's name and
//! its actions (`Shell.kt`'s `TitleBar`, `BuilderBar`), the pool at the left (`PoolPane.kt`), the deck between
//! (`DeckColumn.kt`) and the side column at the right (`Inspector.kt`'s `CardPart`), shared out by `PaneBudget`.
//!
//! [`page`] is a pure function of a [`BuilderState`], which holds no toolkit, and the card pictures ([`Faces`]). The
//! panes' widths come from `PaneBudget`, the deck's card size from `DeckLabels` and `DeckFitter`, and the pool's order
//! from `CardIndex`: ported, held to Kotlin by their lanes, and never written here.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use neue_core::ai::chessy::chessy_crew::{GROUPS as GROUPS_SPOT, INSPECTOR};
use neue_core::ai::meta::strategy_ratios::StrategyRatios;
use neue_core::ai::web::one_line;
use neue_core::data::pool_sync;
use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::deck::deck_validator::{DeckIssue, IssueSeverity};
use neue_core::deck::group_drafts::GroupDraft;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_words;
use neue_core::json::Object;
use neue_core::layout::deck_box;
use neue_core::layout::deck_fit::{self, SectionFit, SectionFitRequest};
use neue_core::layout::deck_labels;
use neue_core::layout::deck_zoom;
use neue_core::layout::form_factor;
use neue_core::layout::group_bands::BandLayout;
use neue_core::layout::group_pieces::{self, PieceLayout};
use neue_core::layout::pane_budget::{self, Choices, Holds};
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::model::unknown_card;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::card_index::CardIndex;
use neue_core::search::search_query::SearchScope;
use neue_core::stored::documents;
use neue_core::stored::generated::NeuePreferences;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Over, kotlin_round, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::text::Caret;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::carry::Carry;
use crate::chessy::crew;
use crate::dock::{self, Sliding};
use crate::drafting::Swatches;
use crate::edits::{Hand, History};
use crate::faces::{self, Corner, Faces, Shown, Slot};
use crate::filters::{Filling, Panel};
use crate::finder::{Answer, Facets, Finder, Question};
use crate::groups::{BandCache, Bands, Keying, Placer, main_bands, roles};
use crate::lean::{self, Lean};
use crate::lists::{Likeness, Lists};
use crate::markers::{self, Floating, Outlines};
use crate::opening::{self, Opening};
use crate::own_art::Artwork;
use crate::phone::{self, DockMetrics, PhoneCardSize, PoolStop};
use crate::questions::Counted;
use crate::rules::Checks;
use crate::shell::{Field, Waker, keys};
use crate::sizing::Sizing;
use crate::zen::{self, Garden, Hewn, Stone, ZenLayer};
use crate::{inspector, lists, panel, panes, questions, sets};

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
    /// How large a phone draws the deck's cards and the pool's (`phoneCardSize`).
    pub cards: PhoneCardSize,
    /// The parts of the card read that are folded, by their keys (`inspectorFolded`).
    pub folded: Vec<String>,
    /// The size of the whole interface, which grows what is in the panes and never the panes.
    pub scale: f32,
    /// Ai's panel open, which stands in the side column's place but on a phone (`aiDocked`). Not the page's to change.
    pub ai_open: bool,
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
            cards: phone::size_of(stored.phone_overview, &stored.phone_card_size),
            folded: stored.inspector_folded.clone(),
            scale: stored.scale,
            ai_open: stored.ai.enabled && stored.ai.panel_open && stored.ai.connection().is_some(),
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
        if self.cards != was.cards {
            stored.phone_overview = self.cards == PhoneCardSize::Overview;
            if !stored.phone_overview {
                stored.phone_card_size = self.cards.name().to_string();
            }
        }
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

    /// What Ai is told that it is (`AiState`'s `where`).
    pub fn word(self) -> &'static str {
        match self {
            Form::Desk => "desktop",
            Form::Tablet => "tablet",
            Form::Phone { .. } => "phone",
        }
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
    /// A card of the deck (`Selection.InDeck`): the card picked out, which the side column reads, and its section and
    /// position, which is what is raised. The deck changed under it, it is followed ([`BuilderState::follow_selection`]).
    InDeck(CardId, DeckSection, usize),
    /// A card of the pool (`Selection.InPool`): the card, and the row it was picked out at.
    InPool(CardId, usize),
}

/// The parts of a phone's pool (`DockPane`): its cards, the groups while they are out, and the card read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockPane {
    /// The pool.
    #[default]
    Cards,
    /// The Groups panel.
    Groups,
    /// The card read, the last one kept.
    Details,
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
    /// The cards whose pictures are being asked for again by the person's own press; none where nothing could ask.
    pub(crate) asks_again: Option<Vec<i32>>,
    /// The strategy of the field last read that the deck is most like, held against it ([`crate::field`]).
    pub(crate) like: Option<StrategyRatios>,
    /// Shootout's results of the deck, while its page last read them, and whom they are against.
    pub(crate) judged: Option<crate::shootout::Judged>,
    /// The library of written effects, for the card read beside the deck, while Ai is on.
    pub(crate) effect: Option<crate::effects::card::Written>,
    /// What words of the window are chosen, for the card read beside the deck.
    pub(crate) chosen: Option<crate::shell::choosing::Choice>,
    /// The card pool, shared with the threads that read it.
    pub cards: Arc<CardIndex>,
    /// Whether the pool is being fetched (`isSyncing`), as the page was last made ready to be laid out.
    pub(crate) fetching: bool,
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
    /// The covers that came with a scanned deck, which are kept by its id: chosen once it is first saved (`afterFirstSave`).
    pub(crate) owes: Vec<i32>,
    /// The deck's `.ydkx` payload as it was read, every key the builder does not own kept as it came.
    pub extended: Option<Object>,
    /// What undo and redo take back and put back (`DeckBuilderState`'s two stacks).
    pub history: History,
    /// Whose the edits made now are.
    pub(crate) hand: Hand,
    /// The card picked out, which the side column reads while no other is pointed at.
    pub selection: Option<Selection>,
    /// The card under the pointer (`NeueState.hovered`), which the side column reads first.
    pub hovered: Option<CardId>,
    /// The cell under the pointer, by its name on the page ([`TARGET`]): ringed (`NeueCard`'s own hover).
    pub pointed: Option<String>,
    /// The pool's search field has the keyboard.
    pub search_focused: bool,
    /// How often the search was asked for: each time it is brought into sight (`focusSearchTick`).
    pub search_asked: u32,
    /// That field while it is written in: where its caret stands, what is chosen of it and its own steps back. What it says is
    /// `query`, and one set by anything else has its caret at the end ([`BuilderState::search`]).
    writing: Field,
    /// The pool, which the width made a layer, out over the deck (`poolOut`).
    pub pool_out: bool,
    /// The side column, the same (`columnOut`).
    pub column_out: bool,
    /// Whether Ai stood in the side column, and the width made that a layer, when that was last looked at.
    pub(crate) ai_layer: (bool, bool),
    /// The keyboard's place in the pool's results (`NeueState.poolCursor`).
    pub pool_cursor: usize,
    /// How far down the pool's results are scrolled (`rememberLazyGridState`).
    pub pool_scroll: PoolScroll,
    /// How far a phone lying down has drawn the pool's cards up over the pool's own lines, in pixels, and the most it may.
    pub pool_lift: f32,
    pool_rises: Cell<f32>,
    /// How far over the page's top the pool stands on a phone lying down while it is searched: over the bar, whose height it is.
    pub(crate) over_bar: Cell<i32>,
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
    /// The card a finger just put or left somewhere, by its section and place there, ringed for a moment, for the finger itself
    /// covers it (`rememberRing`).
    pub ringed: Option<(DeckSection, usize)>,
    /// How many times another deck took the builder's place: what waited on the one before it is over.
    pub(crate) arrived: u64,
    /// How many times it was another deck that stood there: one brought in again is the same.
    pub(crate) moved: u64,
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
    /// How high each section's words on how it is filled are on a phone, at their own size and at the letters', in dp.
    pub hints: Cell<[Hint; 3]>,
    /// How much of the page's foot the soft keyboard covers while something of the page is typed, in pixels.
    pub(crate) covered: Cell<i32>,
    /// The part of a phone's pool on show (`PhonePool`'s `tab`).
    pub dock_pane: DockPane,
    /// The group being drawn up, while one is (`groupDraft`): a click on a card of the deck puts it in or takes it out.
    pub draft: Option<GroupDraft>,
    /// The one group seen alone, by its id (`isolatedKey`).
    pub alone: Option<String>,
    /// Whose colours are out.
    pub(crate) swatches: Swatches,
    /// The field of the page's own that is being written, its words and its caret, as the page was last drawn.
    pub(crate) typing: RefCell<Option<(String, String, Caret)>>,
    /// Every palette of the groups' colours out (`groupPalettesOpen`).
    pub palettes_open: bool,
    /// The last card read, which a phone's Details keeps when nothing is (`lastRead`).
    pub last_read: Option<CardId>,
    /// An upright phone's dock on its way.
    pub(crate) dock: Sliding,
    /// The deck on its way to the size the wheel gave it.
    pub(crate) sizing: Sizing,
    /// The gaps between the groups on their way open or shut.
    pub(crate) opening: RefCell<Opening>,
    /// How far down a deck too tall for its room is scrolled, in pixels.
    pub deck_scroll: f32,
    /// An enlarged deck as it was last laid out, and its row: what keeps its reading row when the size changes.
    pub(crate) deck_was: Option<(i32, deck_fit::DeckFit)>,
    /// Zen over it ([`crate::zen`]): what the page's painters read while the deck floats.
    pub zen: Rc<ZenLayer>,
    /// How large its words were last drawn, which a name's tab is as tall as.
    text_scale: Cell<f32>,
    /// Where the page's panes and the deck's cards stood when it was last drawn.
    frame: RefCell<Option<Rc<Frame>>>,
    /// The Main Deck's bands as they were last laid out.
    bands: RefCell<BandCache>,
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
#[allow(clippy::struct_excessive_bools)] // The window's own switches, each read alone.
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
    pool_lift: f32,
    carry: Option<Carry>,
    lean: Rc<Lean>,
    scrolled: Cell<Scrolled>,
    pool_header: Cell<f32>,
    hints: Cell<[Hint; 3]>,
    out: (bool, bool),
    dock_pane: DockPane,
    swatches: Swatches,
    palettes_open: bool,
    last_read: Option<CardId>,
    dock: Sliding,
    sizing: Sizing,
    opening: RefCell<Opening>,
    deck_scroll: f32,
    deck_was: Option<(i32, deck_fit::DeckFit)>,
    zen: Rc<ZenLayer>,
    text_scale: Cell<f32>,
    frame: RefCell<Option<Rc<Frame>>>,
    /// The Main Deck's bands as they were last laid out.
    bands: RefCell<BandCache>,
}

impl Own {
    /// The layer this window's deck floats in.
    pub(crate) fn zen(&self) -> Rc<ZenLayer> {
        self.zen.clone()
    }
}

impl BuilderState {
    /// The deck's name as it goes into Ai's words: one line, whatever was typed or a file brought.
    #[must_use]
    pub fn named(&self) -> String {
        one_line::joined(&self.name)
    }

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
        swap(&mut self.pool_lift, &mut other.pool_lift);
        swap(&mut self.carry, &mut other.carry);
        swap(&mut self.lean, &mut other.lean);
        self.scrolled.swap(&other.scrolled);
        self.pool_header.swap(&other.pool_header);
        self.hints.swap(&other.hints);
        swap(&mut self.pool_out, &mut other.out.0);
        swap(&mut self.column_out, &mut other.out.1);
        swap(&mut self.dock_pane, &mut other.dock_pane);
        swap(&mut self.swatches, &mut other.swatches);
        swap(&mut self.palettes_open, &mut other.palettes_open);
        swap(&mut self.last_read, &mut other.last_read);
        swap(&mut self.dock, &mut other.dock);
        swap(&mut self.sizing, &mut other.sizing);
        self.opening.swap(&other.opening);
        swap(&mut self.deck_scroll, &mut other.deck_scroll);
        swap(&mut self.deck_was, &mut other.deck_was);
        swap(&mut self.zen, &mut other.zen);
        self.text_scale.swap(&other.text_scale);
        self.frame.swap(&other.frame);
        self.bands.swap(&other.bands);
        // The filter is both windows', and what its fields say each one's own.
        self.filling.follow(&self.filter);
    }

    /// Whether the deck here holds anything that is not saved (`unkept`). One never saved has nothing to lose until it has a
    /// card, or a name somebody gave it (B983).
    pub fn unkept(&self) -> bool {
        let named = !neue_core::kotlin::is_blank(&self.name) && self.name != crate::library::UNTITLED;
        self.dirty && (self.deck_id.is_some() || self.deck.total_cards() > 0 || named)
    }

    /// Which deck stands here and every change to it: the same twice is a deck nothing was done to between (`stands`).
    pub fn stamp(&self) -> (Option<&str>, u64, &str) {
        (self.deck_id.as_deref(), self.edits, &self.name)
    }

    /// The builder as it opens on `deck` from `cards` on `today` (`yyyy-MM-dd`), every preference at its default.
    pub fn new(cards: Vec<Card>, deck: Deck, name: &str, groups: StoredGroups, today: &str) -> Self {
        BuilderState {
            artworks: HashMap::new(),
            asks_again: None,
            like: None,
            judged: None,
            effect: None,
            fetching: false,
            covered: Cell::new(0),
            chosen: None,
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
            owes: Vec::new(),
            extended: None,
            history: History::default(),
            hand: Hand::Person,
            selection: None,
            hovered: None,
            pointed: None,
            search_focused: false,
            search_asked: 0,
            writing: Field::default(),
            pool_out: false,
            column_out: false,
            ai_layer: (false, false),
            pool_cursor: 0,
            pool_scroll: PoolScroll::default(),
            pool_lift: 0.0,
            pool_rises: Cell::new(0.0),
            over_bar: Cell::new(0),
            carry: None,
            lean: Rc::default(),
            still: false,
            toast: None,
            told: 0,
            edits: 0,
            ringed: None,
            arrived: 0,
            moved: 0,
            form: Form::Desk,
            immersive: false,
            composing: None,
            scrolled: Cell::default(),
            pool_header: Cell::new(0.0),
            hints: Cell::default(),
            dock_pane: DockPane::Cards,
            draft: None,
            alone: None,
            swatches: Swatches::default(),
            typing: RefCell::new(None),
            palettes_open: false,
            last_read: None,
            dock: Sliding::default(),
            sizing: Sizing::default(),
            opening: RefCell::default(),
            deck_scroll: 0.0,
            deck_was: None,
            zen: ZenLayer::new(),
            text_scale: Cell::new(1.0),
            frame: RefCell::new(None),
            bands: RefCell::default(),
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

    /// The pool's results run `pixels` down `grid`. On a phone lying down its cards rise over the pool's own lines first, and those come
    /// back once the first row is there again. Whether anything moved.
    pub(crate) fn run_pool(&mut self, grid: &PoolGrid, pixels: f32) -> bool {
        let (before, lift) = (grid.pixels(&self.pool_scroll), self.pool_lift.clamp(0.0, self.pool_rises.get()));
        // No further than there are cards to be seen for it.
        let rises = (self.pool_rises.get() - lift).min((grid.most() - before) as f32).clamp(0.0, pixels.max(0.0));
        self.pool_scroll = grid.scrolled(&self.pool_scroll, pixels - rises);
        let after = grid.pixels(&self.pool_scroll);
        let falls = if after == 0 { (pixels + before as f32).min(0.0) } else { 0.0 };
        self.pool_lift = (lift + rises + falls).max(0.0);
        after != before || self.pool_lift.to_bits() != lift.to_bits()
    }

    /// The pool replaced by `cards`, a pool brought up to date: it is searched again.
    pub fn renew_pool(&mut self, cards: impl Into<Arc<CardIndex>>) {
        self.cards = cards.into();
        self.loads += 1;
        self.spread_groups();
    }

    /// The card the side column reads (`NeueState.inspected`): the one under the pointer, else the selected one.
    pub fn inspected(&self) -> Option<Cow<'_, Card>> {
        self.hovered.and_then(|id| self.card_of(id)).or_else(|| match self.selection? {
            Selection::InDeck(id, ..) | Selection::InPool(id, _) => self.card_of(id),
        })
    }

    /// `cardOf(id)`: the card `id` is; where the card list does not know it and the deck holds it, what stands for its number
    /// (B923).
    pub fn card_of(&self, id: CardId) -> Option<Cow<'_, Card>> {
        self.cards.by_id(id).map(Cow::Borrowed).or_else(|| {
            let held = [DeckSection::Extra, DeckSection::Main, DeckSection::Side];
            let section = held.into_iter().find(|section| self.deck.section(*section).contains(&id))?;
            Some(Cow::Owned(unknown_card::of(id, section)))
        })
    }

    /// `Selection.InDeck.followed(deck)`: the card picked out where the deck has it now, after a drag, an Undo or a sort: its own
    /// place while it stands there, else the nearest copy in its section, else the first in another; let go of where it is gone.
    /// Its place kept alone, another card was raised for it, and Delete took that one out (B15).
    pub(crate) fn follow_selection(&mut self) {
        let Some(Selection::InDeck(card, section, at)) = self.selection else { return };
        let pictures = self.cards.by_id(card).map_or_else(|| vec![card], Card::passcodes);
        let mine = |id: &CardId| pictures.contains(id);
        if self.deck.section(section).get(at).is_some_and(mine) {
            return;
        }
        let others = [DeckSection::Main, DeckSection::Extra, DeckSection::Side].into_iter().filter(|s| *s != section);
        self.selection = std::iter::once(section).chain(others).find_map(|s| {
            let near = if s == section { at } else { 0 };
            let cards = self.deck.section(s).iter().enumerate().filter(|(_, id)| mine(id));
            cards.map(|(i, _)| i).min_by_key(|i| i.abs_diff(near)).map(|i| Selection::InDeck(card, s, i))
        });
    }

    /// The part of a phone's pool on show: never the groups' while they are in.
    pub fn dock_pane(&self) -> DockPane {
        if self.dock_pane == DockPane::Groups && !self.groups_on { DockPane::Cards } else { self.dock_pane }
    }

    /// The card a phone's Details reads: the one read, else the last that was.
    pub fn read(&self) -> Option<Cow<'_, Card>> {
        let last = self.last_read.filter(|_| self.form.phone()).and_then(|id| self.card_of(id));
        self.inspected().or(last)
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
            let question = self.question();
            // Only a letter waits for the next one (`runSearch(immediate)`): a facet, the scope and the rules are asked at once.
            let typed = found.asked().is_some_and(|asked| asked.query != question.query);
            found.away(question, if typed { SEARCH_PAUSE } else { Duration::ZERO }, waker);
        }
        heard
    }

    /// Whether what was found is of what is asked of the pool now, and not of the question before.
    pub(crate) fn has_found(&self) -> bool {
        self.away.is_none() || self.found.borrow().answers(&self.question())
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
        if self.groups_on { roles(ids, &self.shown_groups()) } else { Keying::none(ids.len()) }
    }

    /// The Main Deck's bands in a room of `pane`, `gaps` apart across and down (`mainBands`); none to lay it out as it reads: the
    /// groups in, As is, or one being drawn up. In rows of `columns` where a phone fixes them.
    pub(crate) fn main_bands(
        &self,
        cache: &mut BandCache,
        keying: &Keying,
        (width, height): (f32, f32),
        gaps: (f32, f32),
        columns: Option<i32>,
    ) -> Option<BandLayout> {
        let how = match self.prefs.arrangement {
            _ if !self.groups_on || self.draft.is_some() => return None,
            Arrangement::AsIs => return None,
            Arrangement::Fitted => Bands::Fitted,
            Arrangement::Separate => Bands::Separate,
        };
        let ids: Vec<i32> = self.deck.main.iter().map(|id| id.0).collect();
        let others = i32::from(self.prefs.extra_visible) + i32::from(self.prefs.side_visible);
        let fitted: Vec<i32> = self.groups.groups.fitted.iter().map(|id| id.0).collect();
        // An enlarged row is fixed, so only the width holds its scrolling rows: the plain deck's own height there.
        let height = columns.map_or(height, |columns| {
            let rows = (ids.len() as i32 + columns - 1) / columns;
            width * ((rows + others) as f32 * CARD_TALL / columns as f32) + gaps.1 * 2.0
        });
        let kept = (cache, self.deck_id.as_deref());
        main_bands(kept, (ids, fitted), keying, (width, height), others, gaps, (how, columns))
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

    /// Why the deck cannot be judged yet, in words; none once it can (`unjudged`). With no pool every card of a good deck
    /// fails as one nobody knows, which says nothing of the deck. A card a pool that is there does not have is an issue.
    pub fn unjudged(&self) -> Option<&'static str> {
        self.unjudged_of(&self.deck)
    }

    /// The same of any `deck`.
    pub fn unjudged_of(&self, deck: &Deck) -> Option<&'static str> {
        let waits = self.cards.size() == 0 && deck.total_cards() > 0;
        waits.then_some(if self.fetching { "Fetching the card pool" } else { "No card pool yet" })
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
        self.standing_of(self.failing())
    }

    /// The same, where it was asked already what is [`failing`](Self::failing): that reads every rule for every card.
    pub(crate) fn standing_of(&self, failing: (usize, usize)) -> (String, Option<String>) {
        if let Some(waits) = self.unjudged() {
            return (waits.to_string(), None);
        }
        let (rules, points) = (self.rules(), self.points());
        let words = match failing {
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

/// `CARD_TALL`: a card's height over its width.
const CARD_TALL: f32 = 86.0 / 59.0;

/// The pool's cell when the deck's card width is not yet known.
const POOL_TARGET: f32 = 96.0;

/// Paper over and under a section's grid (`padTop`, `padBottom`): air between two sections, less of it on a `phone`.
fn air(phone: bool) -> f32 {
    if phone { 5.0 } else { deck_box::SECTION_GAP / 2.0 }
}

fn pad_top(section: DeckSection, phone: bool) -> f32 {
    if section == DeckSection::Main { 0.0 } else { air(phone) }
}

/// How high a section's words on how it is filled are, in dp.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hint {
    /// At their own size.
    pub least: f32,
    /// At the size the letters are set.
    pub own: f32,
}

/// What an empty `section` says: how a card gets there.
fn hint_of(state: &BuilderState, section: DeckSection) -> &'static str {
    desk_words::empty_section(state.form.touch(), (section == DeckSection::Side) == state.prefs.pool_to_side)
}

/// How high `words` are in `width` pixels with the letters at `scale`.
fn hint_height(kit: &Kit, words: &str, width: i32, scale: f32) -> i32 {
    let said = kit.clone().with_text(scale).words(words, false, true);
    measure(&said, Constraints::up_to(width, INFINITY)).bounds.height
}

/// What each empty section of a phone's deck asks for its words, `width` pixels across.
fn hints(kit: &Kit, state: &BuilderState, width: i32) -> [Hint; 3] {
    let mut hints = [Hint::default(); 3];
    for section in sections(state).into_iter().filter(|s| state.deck.section(*s).is_empty()) {
        let high = |scale: f32| hint_height(kit, hint_of(state, section), width, scale) as f32 / kit.density;
        hints[section as usize] = Hint { least: high(kit.text_scale.min(1.0)), own: high(kit.text_scale) };
    }
    hints
}

/// `chromeOf`: what a section spends on other than its cards.
fn chrome_of(section: DeckSection, phone: bool) -> f32 {
    pad_top(section, phone) + air(phone)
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
pub(crate) fn columns_of(section: DeckSection) -> i32 {
    if section == DeckSection::Main { deck_box::MAIN_COLUMNS } else { deck_box::OTHER_COLUMNS }
}

/// `PIECE_GAP`: the gap between two pieces with the groups out, before the Shift-wheel's share of it.
const PIECE_GAP: f32 = deck_box::BAND_GAP;

/// `nameTab()`: the tab a group's name is written on, the Label's line and a little air, at least `NAME_LINE`.
fn name_tab(text_scale: f32) -> f32 {
    deck_box::NAME_LINE.max(tokens().types.label.line_height * text_scale + 4.0)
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
    /// 1 with the groups out, 0 with the deck plain, and how far between the two on the way ([`Opening`]).
    pub crack: f32,
    /// A name tab's height; none where a phone fits every section, whose pieces are told by their colour alone.
    pub tab: f32,
    /// The deck's row on a phone whose cards are enlarged, which scrolls.
    pub enlarged: Option<i32>,
}

impl Pieces {
    /// `deck_width` × `under` pixels (the deck's column under the bar) at `density`.
    fn of(state: &BuilderState, deck_width: f32, under: f32, density: f32) -> Self {
        let mut opening = state.opening.borrow_mut();
        let crack = opening.aim(state.groups_on, state.still);
        let phone = state.form.phone();
        let overview = phone && state.prefs.cards == PhoneCardSize::Overview;
        let enlarged = (phone && !overview).then(|| state.prefs.cards.columns(deck_width / density));
        let asked = PIECE_GAP * density * state.prefs.group_gap;
        let gap = if overview { asked.min(5.0 * density) } else { asked };
        let name_tab = if overview { 0.0 } else { name_tab(state.text_scale.get()) };
        let shown = sections(state);
        // `deckHeight - chrome`: the column less its row, the paper under it, each section's paper and one name tab, in dp.
        let chrome = shown.iter().fold(0.0, |sum, s| sum + chrome_of(*s, phone)) + name_tab;
        let deck_height = under / density - row_dp(state) as f32 - bottom_safe(state) as f32;
        let keyings: Vec<Keying> = shown.iter().map(|s| state.keying(*s)).collect();
        let pane = (deck_width, (deck_height - chrome) * density);
        let bands = state.main_bands(&mut state.bands.borrow_mut(), &keyings[0], pane, (gap, gap), enlarged);
        let bands = opening.bands(bands, state.deck.main.len());
        let sections = shown
            .into_iter()
            .zip(keyings)
            .map(|(section, keying)| {
                let pieces = if let (Some(bands), DeckSection::Main) = (&bands, section) {
                    bands.pieces()
                } else {
                    let live = group_pieces::of(&keying.of_cell, enlarged.unwrap_or_else(|| columns_of(section)));
                    opening.pieces(section, live)
                };
                Section { section, keying, pieces, gap_x: gap, gap_y: gap }
            })
            .collect();
        Pieces { sections, bands, crack, tab: name_tab * density, enlarged }
    }

    /// `cols`: a section's row width, the bands' for the Main Deck in bands.
    fn columns(&self, section: DeckSection) -> i32 {
        match (&self.bands, section) {
            (Some(bands), DeckSection::Main) => bands.columns,
            _ => self.enlarged.unwrap_or_else(|| columns_of(section)),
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
        let phone = state.form.phone();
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
                let least = match section {
                    _ if phone => phone::BASELINE,
                    DeckSection::Main => section.min_size() as i32,
                    _ => section.max_size() as i32,
                };
                let baseline = cells.unwrap_or(least);
                SectionFitRequest {
                    chrome_height: chrome_of(section, phone) * density,
                    extra_width: s.pieces.span_x() as f32 * s.gap_x * self.crack,
                    extra_height: s.pieces.span_y() as f32 * s.gap_y * self.crack
                        + self.name_lines(s) as f32 * self.tab * self.crack,
                    ..SectionFitRequest::new(count, self.columns(section), baseline, 0.0)
                }
            })
            .collect();
        let labelled = vec![false; requests.len()];
        if self.enlarged.is_some() {
            let room = (width * zoom, deck_height);
            let stacked = |r: &[_]| deck_labels::stack(room, CARD_RATIO, LABEL_ROW * density, r, &labelled).fit;
            // It scrolls, so there is room for every line.
            let fit = self.hinted(state, requests, density, f32::INFINITY, stacked);
            return deck_labels::LabeledFit { place: deck_labels::LabelPlace::Rows, fit };
        }
        if phone {
            // Every section fitted over the dock, less a pixel each.
            let tall = deck_height - requests.len() as f32;
            let planned = |r: &[_]| deck_fit::plan(r, width, tall, CARD_RATIO, 0.0);
            let fit = self.hinted(state, requests, density, tall, planned);
            return deck_labels::LabeledFit { place: deck_labels::LabelPlace::Rows, fit };
        }
        deck_labels::place(
            (width * zoom, deck_height * zoom),
            CARD_RATIO,
            LABEL_GUTTER * density,
            LABEL_ROW * density,
            &requests,
            &labelled,
        )
    }

    /// A phone's deck fitted, an empty section as high as its words on how it is filled: a row of cards fifteen across is lower
    /// than one line of them (B1739). It grows into the room the deck leaves; where there is none the cards give it the lines at
    /// the words' own size, and never less.
    fn hinted(
        &self,
        state: &BuilderState,
        mut requests: Vec<SectionFitRequest>,
        density: f32,
        room: f32,
        fitted: impl Fn(&[SectionFitRequest]) -> deck_fit::DeckFit,
    ) -> deck_fit::DeckFit {
        let fit = fitted(&requests);
        let empty = |i: &usize| state.deck.section(self.sections[*i].section).is_empty();
        let asked = |i: usize| (state.hints.get()[self.sections[i].section as usize], fit.sections[i].grid_height);
        // Every one of them has its lines at their own size before any has larger ones.
        let least = |i: usize| (asked(i).0.least * density - asked(i).1).max(0.0);
        let all: Vec<usize> = (0..self.sections.len()).filter(empty).collect();
        let mut spare = (room - fit.total_height - all.iter().map(|i| least(*i)).sum::<f32>()).max(0.0);
        let more = |i: usize| {
            let more = (asked(i).0.own * density - asked(i).1 - least(i)).clamp(0.0, spare);
            spare -= more;
            least(i) + more
        };
        let grown: Vec<f32> = all.iter().copied().map(more).collect();
        if grown.iter().all(|more| *more <= 0.0) {
            return fit;
        }
        // The others keep their rows as they stand, which the cards drawn smaller for one would take under their words.
        let held: Vec<(usize, f32)> = all.iter().zip(&grown).map(|(i, more)| (*i, asked(*i).1 + more)).collect();
        for (i, high) in &held {
            // Its height stands beside its paper's, and no row of cards has a part in it.
            requests[*i].baseline_count = 0;
            requests[*i].extra_height = 0.0;
            requests[*i].chrome_height += high;
        }
        let mut fit = fitted(&requests);
        for (i, high) in held {
            (fit.sections[i].rows, fit.sections[i].grid_height) = (1, high);
        }
        fit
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
        // The wheel's size is the desk's and a tablet's.
        let phone = state.form.phone();
        let zoom = if phone { 1.0 } else { state.sizing.share(state.prefs.deck_zoom) };
        let loose = self.fit(state, width, deck_height, zoom, density);
        let mut squeezed = false;
        for s in &mut self.sections {
            let spent = s.pieces.span_x() as f32 * s.gap_x * self.crack;
            let room = match self.enlarged {
                Some(row) => {
                    let columns =
                        self.bands.as_ref().filter(|_| s.section == DeckSection::Main).map_or(row, |b| b.columns);
                    phone::gap_room(loose.fit.content_width, columns, phone::ROW_DP as f32 * density)
                }
                None => loose.fit.content_width * GAP_SHARE,
            };
            if (phone || s.section != DeckSection::Main) && spent > room {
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
    /// How large a phone draws its cards.
    pub cards: PhoneCardSize,
}

/// An upright phone's pool dock (`TallBuilder`): the stop it is at, and its height in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dock {
    /// The stop: Pool while the search has the keys.
    pub stop: PoolStop,
    /// Its height at that stop, in pixels: what the deck above it is laid out for.
    pub height: i32,
    /// How tall the deck over it is, in pixels, rounded by itself, so the two may share a pixel.
    pub deck: i32,
    /// Its height as it is drawn, dragged or on its way.
    pub shown: i32,
    /// What its stops are worked out from, in pixels.
    pub metrics: DockMetrics,
}

impl Dock {
    /// The dock for an upright phone `width` × `under` pixels (the window under its bar) at `density`.
    fn of(state: &BuilderState, width: i32, under: i32, density: f32) -> Self {
        let available = (width as f32 / density - (phone::MARGIN_DP * 2) as f32).max(1.0);
        let columns = state.prefs.cards.pool_columns(available, state.prefs.pool_columns);
        let card = available / columns as f32 * CARD_TALL;
        let overview = state.prefs.cards == PhoneCardSize::Overview;
        let metrics = phone::dock(under as f32 / density, state.pool_header.get(), card, overview);
        let stop = if state.search_focused { phone::while_typing() } else { state.prefs.dock };
        // Worked in pixels, as `TallBuilder` turns the shape's dp into them.
        let metrics = DockMetrics {
            window_height: under as f32,
            chrome: metrics.chrome * density,
            min_deck: metrics.min_deck * density,
            half_results: metrics.half_results * density,
            deck: None,
        };
        let height = kotlin_round(phone::height(stop, &metrics));
        // Under a dock at Pool the deck has no room of its own: in zen it is laid out as at Split, while nobody can see it there.
        let fitted = if stop == PoolStop::Full && state.zen.floats() { PoolStop::Half } else { stop };
        let deck = kotlin_round(phone::deck_height(fitted, &metrics));
        Dock { stop, height, deck, shown: state.dock.height(height), metrics }
    }
}

/// `physical(w).roundToPx()`: a pane's length, the same whatever size the interface is drawn at.
fn physical(dp: i32, density: f32, scale: f32) -> i32 {
    kotlin_round(dp as f32 / scale * density)
}

impl Frame {
    /// The page `width` × `window` pixels at `density` (the window under its bar), laid out for the builder's form.
    pub fn of(state: &BuilderState, width: i32, window: i32, density: f32) -> Self {
        let under = window - strip(state, density);
        // The panes' widths are the window's own (`physical`): the interface's size grows what is in them, never them.
        let scale = state.prefs.scale;
        let px = |dp: i32| physical(dp, density, scale);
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
                    (width as f32 / density * scale) as i32,
                    // The panes' heights are asked of the whole page, its strip of paper with it.
                    (window as f32 / density * scale) as i32,
                    Choices {
                        touch: form.touch(),
                        groups_on: state.groups_on,
                        ai_docked: state.prefs.ai_open,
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
                let panes = pane_budget::phone(width as f32 / density * scale, false, state.prefs.pool_visible);
                let pool = kotlin_round(panes.pool / scale * density);
                let rule = if pool > 0 { kotlin_round(pane_budget::RULE * density) } else { 0 };
                let budget = pane_budget::Panes { pool: panes.pool as i32, ..nothing };
                let margin = kotlin_round(phone::MARGIN_DP as f32 * density);
                (budget, pool + rule + margin, width - pool - rule - 2 * margin, under, None)
            }
            // A phone upright (`TallBuilder`): the deck over the pool's dock, the phone's margins either side.
            Form::Phone { tall: true } => {
                let dock = Dock::of(state, width, under, density);
                let margin = kotlin_round(phone::MARGIN_DP as f32 * density);
                (nothing, margin, width - 2 * margin, dock.deck, Some(dock))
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
            cards: state.prefs.cards,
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
/// `docked` draws Ai's panel at the size the side column is, while it stands there.
pub(crate) fn body(
    kit: &Kit,
    state: &BuilderState,
    faces: &Faces,
    (width, height): (i32, i32),
    docked: &dyn Fn((i32, i32)) -> Node,
) -> Node {
    // An upright phone's dock keeps room for the pool's header as it was last laid out (`TallBuilder`'s `header`): it
    // is measured first, so the frame here and the one the window hits against are the same.
    if state.form == (Form::Phone { tall: true }) {
        let header = pool_header(kit, state, width, true);
        let tall = measure(&header, Constraints::up_to(width, INFINITY)).bounds.height;
        state.pool_header.set(tall as f32 / kit.density);
    }
    state.text_scale.set(kit.text_scale);
    let mut frame = Frame::of(state, width, height, kit.density);
    if state.form.phone() {
        // An empty section is as high as its words, which are as wide as the deck's column.
        let hints = hints(kit, state, frame.deck_width);
        if state.hints.replace(hints) != hints {
            frame = Frame::of(state, width, height, kit.density);
        }
    }
    let frame = Rc::new(frame);
    *state.frame.borrow_mut() = Some(Rc::clone(&frame));
    let page = match state.form {
        Form::Desk | Form::Tablet => panes(kit, state, faces, &frame, docked),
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
    let card = &*state.card_of(carry.card)?;
    let drawn = carry.drawn(carry.pointer, kit.density);
    let (width, height) = (kotlin_round(drawn.width), kotlin_round(drawn.height));
    let refused = carry.hover.is_some_and(|landing| !landing.accepted);
    let shown =
        Shown { corner: state.corner(&state.marks(), card, None), dimmed: refused, shines: true, ..Shown::default() };
    let mut face = faces::face(kit, faces, Slot::Carried, card, width, height, shown);
    if unknown_card::holds(card) {
        // A number has no face of its own: paper under it, or what it is carried over is read through it.
        face = face.outside(vec![Modifier::Ground(Ground::Paper(kit.colors.paper))]);
    }
    if carry.mark.is_some() && !refused {
        face = face.outside(vec![Modifier::Alpha(CARRIED_OVER)]);
    }
    let face = lean::carried(face, &state.lean, faces.shared_lights());
    let at = (kotlin_round(drawn.left), kotlin_round(drawn.top));
    let mut parts = vec![face];
    if refused {
        parts.push(faces::count_mark(kit, "Not here", true));
    }
    let held = Node::stack((Bias::CENTER, Bias::CENTER), parts);
    Some(Node::place(vec![at], vec![held]).with(Modifier::FillMaxSize))
}

/// How much is seen of a card whose group is not the one seen alone.
const COVERED: f32 = 0.3;

/// How much of a carried card is seen while the place it would take is marked under it.
const CARRIED_OVER: f32 = 0.55;

/// The desk's page: the pool, the deck and the side column, a pane's gap apart.
fn panes(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame, docked: &dyn Fn((i32, i32)) -> Node) -> Node {
    let px = |dp: i32| physical(dp, frame.density, state.prefs.scale);
    let budget = frame.budget;
    let mut row = Vec::new();
    // What the soft keyboard leaves of the panes' height; the deck keeps its own.
    let clear = (frame.height - state.covered.get()).max(0);
    if budget.pool > 0 {
        // The pool's cells are the deck's card at the size that fills its column (`deckCardWidth`).
        let card = frame.pool_card();
        row.push(
            pool(kit, state, faces, frame, card, px(budget.pool), clear)
                .with(Modifier::Height(clear))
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
        let tall = if budget.holds == Holds::Ai { frame.height } else { clear };
        let column = side_column(kit, state, faces, budget.holds, (px(budget.column), tall), docked);
        // Its height goes round what scrolls in it: inside, what the card says would be cut at it, with nothing to scroll.
        let size = vec![Modifier::Width(px(budget.column)), Modifier::Height(tall)];
        row.push(column.with(Modifier::FillMaxHeight).outside(size));
    }
    let margin = px(pane_budget::MARGIN);
    let page = Node::row(0, Bias::START, row).with(Modifier::FillMaxSize).with(Modifier::Padding(margin, 0, margin, 0));
    let mut layers = vec![page];
    // The panes the width hid, out over the deck when asked for: the deck is not fitted again, so no card jumps.
    if state.pool_out && budget.pool_layer {
        let width = px(budget.pool_layer_width());
        let cards = pool(kit, state, faces, frame, frame.pool_card(), width, clear).named(POOL);
        let cards = cards.outside(vec![Modifier::Height(clear)]);
        layers.extend(panes::layer(kit, cards, (0, width, frame.height), margin));
    }
    if state.column_out && budget.column_layer {
        let width = px(budget.column_layer_width());
        let tall = if budget.holds == Holds::Ai { frame.height } else { clear };
        let column = side_column(kit, state, faces, budget.holds, (width, tall), docked);
        let column = column.outside(vec![Modifier::Height(tall)]);
        let left = frame.deck_left + frame.deck_width + margin - width - 2 * margin;
        layers.extend(panes::layer(kit, column, (left, width, frame.height), margin));
    }
    if layers.len() == 1 {
        return layers.remove(0);
    }
    Node::stack((Bias::START, Bias::START), layers).with(Modifier::FillMaxSize)
}

/// The side column (`SideColumn`), `width` pixels wide: what the width let it hold.
fn side_column(
    kit: &Kit,
    state: &BuilderState,
    faces: &Faces,
    holds: Holds,
    (width, height): (i32, i32),
    docked: &dyn Fn((i32, i32)) -> Node,
) -> Node {
    match holds {
        Holds::GroupsAndCard => groups_and_card(kit, state, faces, (width, height), true),
        Holds::Groups => {
            panel::groups(kit, state, true).outside(vec![state.zen.quiet()]).named(crew::spot(GROUPS_SPOT))
        }
        Holds::Card => inspector::card_part(kit, state, faces, width, true).named(crew::spot(INSPECTOR)),
        Holds::Ai => docked((width, height)),
        Holds::None => Node::space(),
    }
}

/// The Groups part on top and the card under it (`BuilderGroupsAndCard`), in the side column, where a word hides it, and in
/// Ai's open chat on the builder, where none does.
pub(crate) fn groups_and_card(
    kit: &Kit,
    state: &BuilderState,
    faces: &Faces,
    (width, height): (i32, i32),
    hide: bool,
) -> Node {
    let groups = panel::groups(kit, state, hide).outside(vec![state.zen.quiet()]).named(crew::spot(GROUPS_SPOT));
    // Twelve lines and a blank of `GROUPS_PART`.
    let part = kit.px(GROUPS_PART);
    let mut parts = if state.form.touch() {
        // A finger's rows need more room, as far as the card and its name leave it, and a line under them.
        let most = part.max(height - kit.px(CARD_PART_LEAST));
        let line = Node::space().with(Modifier::Height(kit.px(tokens().grid.line as f32)));
        vec![groups.outside(vec![Modifier::HeightIn(0, most)]), line]
    } else {
        vec![
            Node::stack((Bias::START, Bias::START), vec![groups])
                .with(Modifier::FillMaxWidth)
                .with(Modifier::Height(part)),
        ]
    };
    let card = inspector::card_part(kit, state, faces, width, false).named(crew::spot(INSPECTOR));
    parts.push(card.outside(vec![Modifier::FillMaxWidth]).weighted(1.0, true));
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxSize)
}

/// A row of tabs a finger's height (`DockTab`), `gap` apart and sharing the row: the one in use in Medium ink, the others
/// quiet, no rule under them. Each is its name, its words, its count when it has one, and whether it is in use.
///
/// Where the largest letters do not fit even shares, each has the room its own words take, and all are set in the size that does.
fn tabs(kit: &Kit, tabs: Vec<(String, &str, Option<usize>, bool)>, side: i32, gap: i32, width: i32) -> Node {
    let between = i32::try_from(tabs.len()).map_or(0, |n| gap * (n - 1));
    let room = width - 2 * side - between;
    let wide = |kit: &Kit, words: &str, count: Option<usize>| {
        let said = count.map_or_else(|| words.to_string(), |count| format!("{words} {count}"));
        kit.width_of(&said, Role::TextMedium) + kit.px(TABS_APART)
    };
    let all = |kit: &Kit| tabs.iter().map(|(_, words, count, _)| wide(kit, words, *count)).collect::<Vec<i32>>();
    let even = all(kit).into_iter().all(|wide| wide * tabs.len() as i32 <= room);
    let asked: i32 = all(kit).iter().sum();
    let kit = &if even || asked <= room {
        kit.clone()
    } else {
        kit.clone().with_text((kit.text_scale * room as f32 / asked as f32).clamp(1.0, kit.text_scale.max(1.0)))
    };
    let share = (room - all(kit).iter().sum::<i32>()).max(0) as f32 / tabs.len().max(1) as f32;
    let weigh = |words: &str, count| if even { 1.0 } else { wide(kit, words, count) as f32 + share };
    let cell = |(name, words, count, active): (String, &str, Option<usize>, bool)| {
        let weight = weigh(words, count);
        let mut said = vec![kit.words(words, active, !active)];
        said.extend(count.map(|count| kit.words(&format!(" {count}"), active, !active)));
        let words = if said.len() == 1 { said.remove(0) } else { Node::row(0, Bias::CENTER, said) };
        Node::stack((Bias::CENTER, Bias::CENTER), vec![words])
            .with(Modifier::FillMaxHeight)
            .is(Is::a(What::Choice).on(active))
            .pressing(Press::new(name.clone()))
            .named(name)
            .weighted(weight, true)
    };
    Node::row(gap, Bias::CENTER, tabs.into_iter().map(cell).collect())
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Height(kit.px(phone::ROW_DP as f32)))
        .with(Modifier::Padding(side, 0, side, 0))
}

/// A phone's pool (`PhonePool`): its tabs (Cards, Groups while the groups are out, Details), and the one in use, `width` ×
/// `height` pixels.
fn phone_pool(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame, width: i32, height: i32) -> Node {
    let on = state.dock_pane();
    let tab = |name: &str| format!("{}{name}", panes::DOCK_PANE);
    let mut shown = vec![(tab("cards"), "Cards", None, on == DockPane::Cards)];
    if state.groups_on {
        shown.push((tab("groups"), "Groups", Some(state.groups.groups.groups.len()), on == DockPane::Groups));
    }
    shown.push((tab("details"), "Details", None, on == DockPane::Details));
    let row = tabs(kit, shown, kit.px(12.0), kit.px(8.0), width).outside(vec![state.zen.quiet()]);
    let under = height - kit.px(phone::ROW_DP as f32);
    // Over a soft keyboard that leaves less than a field under them, the tabs give their room to what is typed (B1342).
    // Searched on a phone lying down they always do: what is found has little enough.
    let gives = state.covered.get() > 0 && under < kit.px(HEAD_LEAST) || state.over_bar.get() > 0;
    let tall = if gives { height } else { under };
    let pane = match on {
        DockPane::Cards => pool(kit, state, faces, frame, frame.pool_card(), width, tall).named(POOL),
        DockPane::Groups => panel::groups_tab(kit, state, width, tall).outside(vec![state.zen.quiet()]),
        DockPane::Details => {
            let (across, down) = (kit.px(16.0), kit.px(8.0));
            inspector::card_part(kit, state, faces, width - 2 * across, false)
                .outside(vec![Modifier::FillMaxSize, Modifier::Padding(across, down, across, down)])
        }
    };
    let row = (!gives).then_some(row);
    Node::column(0, Bias::START, row.into_iter().chain([pane.weighted(1.0, true)]).collect())
        .with(Modifier::Width(width))
        .with(Modifier::FillMaxHeight)
}

/// A phone lying down (`BuilderPage`'s phone branch): the pool at its share of the width, a rule's paper, and the deck.
fn lying(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame) -> Node {
    let mut row = Vec::new();
    let margin = kit.px(phone::MARGIN_DP as f32);
    let pool = frame.deck_left - margin - if frame.budget.pool > 0 { kit.px(pane_budget::RULE) } else { 0 };
    if pool > 0 {
        let up = state.over_bar.get();
        let clear = (frame.height - state.covered.get()).max(0) + up;
        let cards = phone_pool(kit, state, faces, frame, pool, clear).outside(vec![Modifier::Height(clear)]);
        row.push(if up > 0 {
            // Over the bar while it is searched, and the deck stays where it is.
            let cards = cards.outside(vec![Modifier::Ground(Ground::Paper(kit.colors.paper))]);
            Node::place(vec![(0, -up)], vec![cards]).outside(vec![Modifier::Width(pool), Modifier::FillMaxHeight])
        } else {
            cards
        });
        row.push(Node::space().with(Modifier::Width(kit.px(pane_budget::RULE))));
    }
    let deck = deck(kit, state, faces, frame).outside(vec![Modifier::Padding(margin, 0, margin, 0)]);
    row.push(deck.with(Modifier::FillMaxHeight).named(DECK_WHEEL).weighted(1.0, true));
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
    // Zen floats the deck over the whole window, so it stands over the dock then (B1187), and until it is back at its place, or
    // its foot goes under the dock's paper on the way (B1058).
    let height = i64::from(state.zen.floats());
    let Some(dock) = &frame.dock else { return top };
    let stops = PoolStop::ENTRIES
        .iter()
        .map(|stop| (format!("{DOCK}{}", stop.name()), phone::stop_words(*stop), None, *stop == dock.stop))
        .collect();
    let width = frame.deck_width + 2 * margin;
    // The soft keyboard lifts it, and it is no taller than what that leaves.
    let covered = state.covered.get();
    let shown = dock.shown.min(dock.metrics.window_height as i32 - covered).max(0);
    let below = shown - kit.px(phone::ROW_DP as f32);
    let mut parts = vec![tabs(kit, stops, margin, 0, width).named(dock::GRAB).outside(vec![state.zen.quiet()])];
    if below > 0 {
        parts.push(phone_pool(kit, state, faces, frame, width, below).weighted(1.0, true));
    }
    // Only what the dock's height holds is laid out: at Deck, its stops alone. Its paper stands over the deck, as
    // `TallBuilder`'s dock is held (`.hold()`), so a raised card at the deck's foot goes under it.
    let docked = Node::column(0, Bias::START, parts)
        .with(Modifier::Width(width))
        .with(Modifier::Height(shown))
        .with(Modifier::Ground(Ground::Paper(kit.colors.paper)))
        .with(Modifier::Clip);
    let over = dock.metrics.window_height as i32 - covered - shown;
    let mut stands = vec![Modifier::Above(height), Modifier::Width(width)];
    if dock.stop == PoolStop::Full {
        stands.push(state.zen.homeless());
    }
    let top = top.outside(stands);
    Node::place(vec![(0, 0), (0, over)], vec![top, docked]).with(Modifier::FillMaxSize)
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
    let lying = frame.form == (Form::Phone { tall: false });
    if lying {
        state.pool_header.set(header_height as f32 / kit.density);
    }
    state.pool_rises.set(0.0);
    // A phone's filters have a share of what is under the header, so a line of results stays; and none has more than there is,
    // as a soft keyboard may leave little.
    let most = |header: i32| {
        let left = height - header;
        px(FILTERS_MOST).min(if phone { (left as f32 * PHONE_FILTER_SHARE) as i32 } else { left })
    };
    let advanced = (state.prefs.filters_open && frame.form == Form::Tablet).then(|| advanced(kit));
    let advanced_height =
        advanced.as_ref().map_or(0, |node| measure(node, Constraints::up_to(width - gutter, INFINITY)).bounds.height);
    // Where that is not a line, the filters scroll with the header as one: none could be reached, or was typed in unseen
    // (B1342). Lying down they always do.
    let one = lying || state.prefs.filters_open && most(header_height + advanced_height) < px(HEAD_LEAST);
    // With the largest letters on a small phone held upright it took all there is, and no card was in sight.
    let header = if phone && !one && kit.large() && height - header_height < px(LEAST_CARDS) {
        header_height = header_height.min((height - px(LEAST_CARDS)).max(height / 2));
        header
            .outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Height(header_height),
                Modifier::VerticalScrolled(px(SCROLL_REACH), state.scrolled.get().header),
            ])
            .named(HEADER_SCROLL)
    } else {
        header
    };
    let mut parts = vec![header];
    if state.prefs.filters_open {
        parts.extend(advanced);
        header_height += advanced_height;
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
        let filters = panel.draw().with(Modifier::Padding(pad, pad, pad, pad));
        let filters = if one {
            filters.outside(vec![Modifier::FillMaxWidth])
        } else {
            filters.outside(vec![
                Modifier::Named(FILTERS_SCROLL.into()),
                Modifier::FillMaxWidth,
                Modifier::HeightIn(0, most(header_height).max(0)),
                Modifier::VerticalScrolled(px(SCROLL_REACH), state.scrolled.get().filters),
            ])
        };
        header_height += measure(&filters, Constraints::up_to(width - gutter, INFINITY)).bounds.height;
        parts.push(filters);
    }
    if one {
        // Lying down its lines are most of a phone's height, and all of it with larger letters: a row of cards stays, and
        // they scroll over it, the filters with them (B1059).
        // While it is searched over the bar, the search alone stands over what is found.
        let most = if state.over_bar.get() > 0 { 0 } else { height - px(ROW_STAYS) };
        header_height = header_height.min(most.max(px(HEAD_LEAST))).min(height);
        let head;
        (header_height, head) = folds(kit, state, header_height, lying && !results.is_empty());
        parts = vec![Node::column(0, Bias::START, parts).outside(vec![
            Modifier::Named(HEAD_SCROLL.into()),
            Modifier::FillMaxWidth,
            Modifier::HeightIn(0, header_height),
            Modifier::VerticalScrolled(px(SCROLL_REACH), head),
        ])];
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
    let cards = if state.cards.size() == 0 {
        let pad = px(16.0);
        let said = if state.fetching {
            kit.working("Fetching the card pool", None)
        } else {
            kit.words("No card pool yet", false, false)
        };
        Node::column(0, Bias::START, vec![said]).with(Modifier::Padding(pad, pad, pad, pad)).with(Modifier::FillMaxSize)
    } else if results.is_empty() {
        nothing_found(kit, state, width - gutter)
    } else {
        pool_grid(kit, state, faces, &results, &grid)
    };
    let mut parts: Vec<Node> = parts.into_iter().map(|node| node.outside(vec![state.zen.quiet()])).collect();
    parts.push(cards.weighted(1.0, true));
    Node::column(0, Bias::START, parts)
        .with(Modifier::FillMaxSize)
        .with(Modifier::Padding(gutter, 0, 0, 0))
        .outside(vec![state.zen.away()])
}

/// The pool's own lines on a phone lying down, `height` pixels high, as a finger that draws the cards up has folded them away under
/// the search, which stays; and how far down they are scrolled then. Nothing `folds` where no card is found.
fn folds(kit: &Kit, state: &BuilderState, height: i32, folds: bool) -> (i32, i32) {
    let most = if folds { (height - kit.px(HEAD_LEAST)).max(0) as f32 } else { 0.0 };
    state.pool_rises.set(most);
    let up = state.pool_lift.clamp(0.0, most);
    let left = if most > 0.0 { 1.0 - up / most } else { 1.0 };
    (height - kotlin_round(up), kotlin_round(state.scrolled.get().head as f32 * left))
}

/// A tablet's way to the search pop-out, with every filter and the card read large.
fn advanced(kit: &Kit) -> Node {
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    let action = kit.clone().for_touch(true).action("Advanced", opens);
    action.pressing(Press::new(ADVANCED).caption("Advanced search")).outside(vec![Modifier::Padding(
        kit.px(16.0),
        0,
        0,
        0,
    )])
}

/// The least of a phone's pool its cards have, in dp.
const LEAST_CARDS: f32 = 72.0;
/// The most of the pool's height its filters take (`FILTERS_MOST`), and the most of a phone's (`PHONE_FILTER_SHARE`).
const FILTERS_MOST: f32 = 380.0;
const PHONE_FILTER_SHARE: f32 = 0.45;
/// The least of a row of cards that stays under the pool's own lines on a phone lying down, with the paper over it
/// (`ROW_STAYS`), and the least of the lines: the search, or a field (`HEAD_LEAST`).
const ROW_STAYS: f32 = 64.0;
const HEAD_LEAST: f32 = 56.0;
/// The least between two tabs' words where they do not share their row evenly, in dp.
const TABS_APART: f32 = 8.0;
/// How far down the boxes that scroll on the builder's page are, in whole pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Scrolled {
    /// The pool's own lines, on a phone lying down.
    pub head: i32,
    /// The pool's filters.
    pub filters: i32,
    /// What stands over the pool's cards, on a phone whose letters leave them no room under it.
    pub header: i32,
    /// The side column's card.
    pub card: i32,
    /// The groups over it.
    pub groups: i32,
    /// The deck's switches, where a narrow row runs them on.
    pub row: i32,
}

/// The side column's two.
pub(crate) const CARD_SCROLL: &str = "scroll:column-card";
/// The groups'.
pub(crate) const GROUPS_SCROLL: &str = "scroll:column-groups";
/// The box the pool's own lines scroll in, on a phone lying down.
pub(crate) const HEAD_SCROLL: &str = "scroll:pool-head";
/// The box what stands over the pool's cards scrolls in.
pub(crate) const HEADER_SCROLL: &str = "scroll:pool-header";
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
        let key = keys(DeskAction::TogglePool).filter(|_| !state.form.touch());
        let hide = Press::new(HIDE).caption("Hide the pool").tip("Hide the pool", key.as_deref());
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let hide = kit.action("Hide", ActionStyle::default()).pressing(hide);
        let filters = kit.action(&filters_words, filters).pressing(Press::new(FILTERS).caption(filters_does));
        let advanced = kit.action("Advanced", opens).pressing(advanced);
        // A phone's pool is put away by its dock; a tablet's Hide is first, and its Advanced under Filters.
        let slash = kit.has_keys().then(|| kit.keys("/"));
        let (first, then) = match state.form {
            Form::Desk => (None, vec![filters, advanced, hide]),
            Form::Tablet => (Some(hide), vec![filters]),
            Form::Phone { .. } => (None, vec![filters, advanced]),
        };
        let said = first.into_iter().chain(slash).chain(then).collect();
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
    // only with a keyboard attached (`NEUE.md` §1b, 1.3.4), and then as an outline, never a second selection.
    let cursor =
        (state.search_focused && kit.has_keys()).then(|| state.pool_cursor.min(results.len().saturating_sub(1)));
    let mut raised = None;
    let adds = if state.prefs.pool_to_side { "Add to the side deck" } else { "Add to the deck" };
    let marks = state.marks();
    for (line, y) in grid.shown(grid.pixels(&state.pool_scroll)) {
        let mut x = grid.start;
        for (col, card) in results.iter().enumerate().skip(line * count).take(count).map(|(i, c)| (i % count, c)) {
            let i = line * count + col;
            let selected = matches!(state.selection, Some(Selection::InPool(id, _)) if id == card.id)
                || (cursor == Some(i) && !kit.touch);
            // A pool card in the air is dimmed where it was picked up from.
            let held = state.carry.as_ref().is_some_and(|c| c.from.is_none() && c.card == card.id);
            let name = format!("{TARGET}pool:{i}");
            let shown = Shown {
                copies: state.copies_in_deck(card),
                dimmed: state.remaining(card) == 0 || held,
                selected,
                hovered: state.pointed.as_deref() == Some(name.as_str()) || cursor == Some(i),
                corner: state.offered(&marks, card),
                shines: true,
                ..Shown::default()
            };
            if selected {
                raised = Some(cells.len());
            }
            let width = grid.widths[col];
            let face = faces::face(kit, faces, Slot::Pool(card.id.0), card, width, aspect_height(width), shown);
            let face = lean::leaning(
                face,
                &state.lean,
                (faces.shared_lights(), Slot::Pool(card.id.0)),
                &name,
                (false, selected),
            );
            let mut said = copies_said(&card.name, shown.copies);
            if shown.corner == Some(Corner::Fails) {
                said.push_str(", not legal");
            }
            let is = Is::a(What::Item).called(said).on(selected);
            let is = is.place(i, results.len()).hands(name.clone(), adds);
            cells.push(faces::targeted(face, name).is(is));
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
    Node::place(at, cells)
        .outside(vec![
            Modifier::FillMaxSize,
            Modifier::Padding(0, 0, px(12.0), 0),
            Modifier::Named(POOL_WHEEL.into()),
            Modifier::ScrollClip(px(SCROLL_REACH)),
            Modifier::FillMaxSize,
        ])
        .is(Is {
            scrolled: Some((POOL_WHEEL.into(), grid.pixels(&state.pool_scroll), grid.most())),
            ..Is::a(What::List).called("Card pool")
        })
}

/// A pool card's name to a screen reader, with how many copies of it the deck holds, which a chip says on it.
pub(crate) fn copies_said(name: &str, copies: usize) -> String {
    if copies == 0 { name.to_string() } else { format!("{name}, {copies} in the deck") }
}

/// How many cards, in words.
fn counted(cards: usize) -> String {
    if cards == 1 { "1 card".to_string() } else { format!("{cards} cards") }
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
            frame.cards.pool_columns(available, columns)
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

    /// The item whose cell is at `x` and `y` pixels from the grid's corner, scrolled as `scroll` says.
    pub fn item_at(&self, scroll: &PoolScroll, (x, y): (f32, f32)) -> Option<usize> {
        let down = y + self.pixels(scroll) as f32 - self.top as f32;
        let line =
            (0..self.lines()).find(|line| down < ((line + 1) as i32 * self.line) as f32).filter(|_| down >= 0.0)?;
        let mut left = self.start as f32;
        let column = self.widths.iter().position(|width| {
            let from = left;
            left += *width as f32;
            x >= from && x < left
        })?;
        // A narrower column's cell is a little shorter than its line.
        let own = down - (line as i32 * self.line) as f32;
        let item = line * self.columns() + column;
        (own < aspect_height(self.widths[column]) as f32 && item < self.count).then_some(item)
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
    // While a card is in the air the row says where it would land.
    let row = match &state.carry {
        Some(carry) => {
            let words = carry.destination(state, frame.pieces.bands.is_some());
            let words = kit.nu_text(&words, Role::TextMedium, kit.colors.ink, Some(1), TextAlign::Left);
            Node::row(0, Bias::CENTER, vec![words]).with(Modifier::FillMaxSize).outside(row_place(
                kit,
                state,
                frame.inset,
            ))
        }
        None => lens_row(kit, state, frame),
    }
    .outside(vec![state.zen.quiet()]);
    let content_width = frame.round_trip(fit.content_width);
    let phone = state.form.phone();
    let mut panes_of = Vec::new();
    // Where each section's grid stands down the column, and the pieces it floats in.
    let mut grids = Vec::new();
    let mut tall = 0;
    let floats = floating(state, frame);
    for (of, (section, section_fit)) in frame.pieces.sections.iter().zip(&fit.sections).enumerate() {
        let size = (content_width, frame.round_trip(section_fit.grid_height));
        grids.push((tall + kit.px(pad_top(section.section, phone)), size));
        tall += kit.px(pad_top(section.section, phone)) + size.1 + kit.px(air(phone));
        panes_of.push(section_pane(kit, state, faces, frame, (section, section_fit, size), (of, &floats[of])));
    }
    let (above, below) = (kit.px(row_dp(state) as f32), kit.px(bottom_safe(state) as f32));
    let share = if state.immersive { 0.5 } else { deck_zoom::centring(state.sizing.share(state.prefs.deck_zoom)) };
    let down = standing(share, frame.height - above - below, tall);
    let scrolled = if fit.fits { down } else { -kotlin_round(state.deck_scroll) };
    let left = Bias::CENTER.place(content_width, frame.deck_width);
    let at: Vec<_> = grids.into_iter().map(|(y, size)| ((left, above + scrolled + y), size)).collect();
    state.zen.lay(garden(state, frame, &floats, &at));
    let column = Node::column(0, Bias::START, panes_of);
    let sections = if fit.fits {
        column.outside(vec![Modifier::Padding(0, above + down, 0, below), Modifier::FillMaxSize])
    } else if state.zen.floats() {
        // Afloat it is whole, where it had scrolled to: no cut at its own top and bottom (B1187).
        let (by, under) = (kotlin_round(state.deck_scroll), frame.height - above - below);
        let column = column.with(Modifier::Width(frame.deck_width));
        Node::place(vec![(0, -by)], vec![column]).outside(vec![
            Modifier::Padding(0, above, 0, below),
            Modifier::FillMaxSize,
            state.zen.uncut((tall - under).max(0)),
        ])
    } else {
        // A deck that does not fit scrolls.
        column.outside(vec![
            Modifier::Padding(0, above, 0, below),
            Modifier::FillMaxSize,
            Modifier::Named(DECK_SCROLL.into()),
            Modifier::VerticalScrolled(kit.px(SCROLL_REACH), kotlin_round(state.deck_scroll)),
        ])
    };
    let sections = sections.outside(vec![state.zen.deck_layer()]);
    Node::stack((Bias::START, Bias::START), vec![row, sections]).with(Modifier::FillMaxSize)
}

/// Where a section's grid stands in the deck's column, and its size, in pixels.
type Grid = ((i32, i32), (i32, i32));

/// Each section's groups as zen takes it apart, always the ones the person draws (`rolePieces`): its keying, and its pieces,
/// the bands' for a Main Deck in bands.
fn floating(state: &BuilderState, frame: &Frame) -> Vec<(Keying, PieceLayout)> {
    let pieces = &frame.pieces;
    let one = |section: &Section| {
        let keying = roles(state.deck.section(section.section), &state.shown_groups());
        let layout = match (&pieces.bands, section.section) {
            (Some(bands), DeckSection::Main) => bands.pieces(),
            _ => group_pieces::of(&keying.of_cell, pieces.columns(section.section)),
        };
        (keying, layout)
    };
    pieces.sections.iter().map(one).collect()
}

/// The deck as zen floats it: each section's grid `at` its place in the deck's column, and that much larger as its pieces
/// come apart.
fn garden(state: &BuilderState, frame: &Frame, floats: &[(Keying, PieceLayout)], at: &[Grid]) -> Garden {
    let zen_gap = PIECE_GAP * frame.density;
    let mut above = 0.0;
    let mut wide = 0.0f32;
    let mut stones = Vec::new();
    for (i, (section, fit)) in frame.pieces.sections.iter().zip(&frame.fit.fit.sections).enumerate() {
        let (keying, pieces) = &floats[i];
        let ((left, top), (width, _)) = at[i];
        let count = state.deck.section(section.section).len();
        let own = &section.keying.of_cell;
        stones.push(Stone::of(&Hewn {
            section: section.section,
            at: (left as f32, top as f32),
            size: (width as f32, fit.grid_height),
            placer: &placer(frame, section, fit),
            pieces,
            roles: &keying.of_cell,
            keys: &own[..count.min(own.len())],
            zen_gap,
            above,
        }));
        above += pieces.span_y() as f32 * zen_gap;
        wide = wide.max(pieces.span_x() as f32 * zen_gap);
    }
    Garden { stones, growth: (wide, above) }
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
/// The deck's switches, where a narrow row runs them on.
pub(crate) const ACROSS: &str = "scroll:across:deck";
/// How the groups stand; each of the three is this and its words, `deck:arrange:as-is`.
pub const ARRANGE: &str = "deck:arrange";

/// The words the groups' arrangement is chosen by, over the deck, or the one button of a `tight` row.
fn arranging(kit: &Kit, state: &BuilderState, tight: bool) -> Vec<Node> {
    // On a row too tight for the three words, one button and the three in its menu (`ArrangementMenu`).
    if tight {
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        vec![kit.action(state.prefs.arrangement.words(), opens).pressing(Press::new(ARRANGE).caption("Arrange"))]
    } else {
        // Off, every one is quiet: none is in force until the groups are.
        let tip =
            "As is keeps your order; Fitted fits the groups together as blocks; Separate gives each group its own rows";
        let options = Arrangement::ALL.into_iter().map(|a| {
            let chosen = state.groups_on && a == state.prefs.arrangement;
            let press = Press::new(format!("{ARRANGE}:{}", a.key()));
            kit.chosen_word(a.words(), chosen, chosen)
                .pressing(press.tip(tip, keys(DeskAction::GroupArrangement).as_deref()))
        });
        vec![Node::row(0, Bias::CENTER, options.collect())]
    }
}

/// What a switch of the deck's row is pressed by, said whole however short it is written.
fn turns(name: &str, shown: bool, words: &str, (tip, key): (&str, Option<&str>)) -> Press {
    let press = Press::new(name).caption(if shown { "Turn off" } else { "Turn on" }).tip(tip, key);
    match words {
        "Ex" => press.told("Extra"),
        "Si" => press.told("Side"),
        _ => press,
    }
}

/// The deck's row (`LensRow`): Groups and its set, Foil, Extra and Side, the counts in the room left, and the
/// arrangement.
fn lens_row(kit: &Kit, state: &BuilderState, frame: &Frame) -> Node {
    let (budget, width, inset) = (&frame.budget, frame.deck_width, frame.inset);
    let px = |dp: f32| kit.px(dp);
    let deck = &state.deck;
    let on = state.groups_on;
    // A narrow deck gives up the set's long name first, then the long words, and never a word (`narrow`, `tight`).
    let row = (width - 2 * inset) as f32 / kit.density;
    let (narrow, tight) = (row < 860.0 * kit.text_scale, row < 720.0 * kit.text_scale);
    let gap = px(if tight { 8.0 } else { 12.0 });
    let set_width = if tight {
        72.0
    } else if narrow {
        120.0
    } else {
        180.0
    };
    let toggle = |name: &str, shown: bool, words: &str, tip: &str, key: Option<&str>| {
        kit.toggle(shown, words, true).pressing(turns(name, shown, words, (tip, key)))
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
    // A card a finger put into a section put away turns that section's word over for the moment it would be ringed.
    let turned = |section: DeckSection, shown: bool| shown || state.ringed.is_some_and(|(at, _)| at == section);
    // A pane hidden, or a layer, is brought out by a word on this row: the pool's at its start, the column's at its end.
    let phone = state.form.phone();
    let beside = !phone;
    let plain = |words: &str, name: &str, caption: &str, key| {
        let press = Press::new(name).caption(caption).tip(caption, keys(key).as_deref());
        kit.action(words, ActionStyle::default()).pressing(press)
    };
    let cards = (beside && (budget.pool_layer || !state.prefs.pool_visible))
        .then(|| plain("Show cards", SHOW_POOL, "The pool", DeskAction::TogglePool));
    let column = budget.column_layer || (budget.holds == Holds::None && !state.prefs.inspector_visible);
    let column = (beside && column).then(|| {
        let shows = if on { "Show groups" } else { "Show card" };
        plain(shows, SHOW_COLUMN, "The card's details, or the groups", DeskAction::ToggleInspector)
    });
    let mut before = Vec::from_iter(cards);
    let from = before.len();
    before.push(toggle(GROUPS, on, "Groups", groups, keys(DeskAction::ToggleKeys).as_deref()));
    if phone {
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        before.push(kit.action("View", opens).pressing(Press::new(panes::VIEW).caption("Card size and sections")));
    } else {
        before.extend([
            sets::button(kit, state, set_width),
            toggle(FOIL, state.prefs.foil, "Foil", foil, None),
            toggle(EXTRA, turned(DeckSection::Extra, extra), extra_words, &shows(extra, "extra"), None),
            toggle(SIDE, turned(DeckSection::Side, side), side_words, &shows(side, "side"), None),
        ]);
    }
    let after = arranging(kit, state, tight || phone);
    // The deck's first question, the one number that moves as it is edited.
    let asked = if tight || phone { None } else { questions::headline(state) }.map(|words| {
        let tip = "Your first question: going first \u{b7} going second. Edit it over the groups";
        // Kotlin's hangs a tip on words that are no control.
        kit.label(&words, true).pressing(Press::new(ASKED).caption("").tip(tip, None))
    });
    let after: Vec<Node> = asked.into_iter().chain(after).chain(column).collect();
    // The counts have the room the rest of the row leaves (`CountLine`'s weight).
    let taken: i32 =
        before.iter().chain(&after).map(|n| measure(n, Constraints::up_to(INFINITY, INFINITY)).bounds.width).sum();
    let room = width - 2 * inset - taken - gap * (before.len() + after.len()) as i32;
    // A phone's row is as wide as it is: its letters give way before a word is cut, all three alike.
    if phone && room < 0 && kit.text_scale > 1.0 {
        let gaps = gap * (before.len() + after.len()) as i32;
        let scale = kit.text_scale * (width - 2 * inset - gaps) as f32 / taken.max(1) as f32;
        let scale = scale.min(kit.text_scale - 0.01).max(1.0);
        return lens_row(&kit.clone().with_text(scale), state, frame);
    }
    let mut items = before;
    let counts = Counts::of(deck);
    let told;
    let foot = width - inset - after.iter().map(whole_width).sum::<i32>() - gap * after.len() as i32;
    let cut = |room: i32| counts.cut(kit, room, foot, &covered(kit, state, frame));
    if phone || room >= counts.least(kit) {
        let stands = room >= counts.least(kit) && !cut(room);
        items.push(if stands { counts.line(kit, room) } else { Node::space() }.weighted(1.0, true));
        told = (!stands).then(|| counts.told());
    } else {
        let counted = switches_run(kit, state, &counts, (gap, room, cut(counts.least(kit))), items.split_off(from));
        told = counted.told;
        items.extend(counted.parts);
    }
    items.extend(after);
    let row = Node::row(gap, Bias::CENTER, items).with(Modifier::FillMaxSize);
    let row = match told {
        Some(told) => Node::stack((Bias::START, Bias::START), vec![told, row]).with(Modifier::FillMaxSize),
        None => row,
    };
    row.outside(row_place(kit, state, inset))
}

/// The switches and the counts of a row too narrow for them all, and the counts' words where they have no room.
struct SwitchesRun {
    parts: Vec<Node>,
    told: Option<Node>,
}

/// Too narrow for them all: what brings the pool and the side column back stands, and the switches run on between; the
/// counts are the deck's own word, and stand too while the switches have a little room to run in (B1406).
fn switches_run(
    kit: &Kit,
    state: &BuilderState,
    counts: &Counts,
    (gap, room, cut): (i32, i32, bool),
    switches: Vec<Node>,
) -> SwitchesRun {
    let least = counts.least(kit);
    let whole = |n: &Node| measure(n, Constraints::up_to(INFINITY, INFINITY)).bounds.width + gap;
    let left = room + switches.iter().map(whole).sum::<i32>() - least - gap;
    let runs =
        vec![Modifier::Clip, Modifier::Named(ACROSS.into()), Modifier::HorizontalScrolled(state.scrolled.get().row)];
    let mut parts = vec![Node::row(gap, Bias::CENTER, switches).outside(runs).weighted(1.0, true)];
    // At the letters' own size a window this narrow keeps its switches whole while they fit: somebody may make it wider.
    let runs_on = room < 0 || kit.text_scale > 1.0;
    let stands = runs_on && left >= kit.px(LEAST_RUN);
    if stands {
        let place = vec![Modifier::Width(least)];
        parts.push(if cut { Node::space().outside(place) } else { counts.line(kit, least) });
    }
    SwitchesRun { parts, told: (!stands || cut).then(|| counts.told()) }
}

/// Where the deck's row stands: over the deck, on its edges.
fn row_place(kit: &Kit, state: &BuilderState, inset: i32) -> Vec<Modifier> {
    let tall = Modifier::Height(kit.px(row_dp(state) as f32));
    vec![Modifier::FillMaxWidth, tall, Modifier::Padding(inset, 0, inset, 0)]
}

/// How wide `node` stands by itself.
fn whole_width(node: &Node) -> i32 {
    measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width
}

/// Where along the deck's row a pane that is out over the deck begins or ends, in pixels from the row's start.
fn covered(kit: &Kit, state: &BuilderState, frame: &Frame) -> Vec<i32> {
    let px = |dp: i32| kit.px(dp as f32);
    let (budget, margin) = (&frame.budget, px(pane_budget::MARGIN));
    let pool =
        (state.pool_out && budget.pool_layer).then(|| px(budget.pool_layer_width()) + 2 * margin - frame.deck_left);
    let column =
        (state.column_out && budget.column_layer).then(|| frame.deck_width - margin - px(budget.column_layer_width()));
    pool.into_iter().chain(column).collect()
}

/// The least of the deck's switches in sight beside the counts, where the row is too narrow for both.
const LEAST_RUN: f32 = 96.0;

/// The deck's counts (`CountLine`, `DeckCounts`), in Label quiet: read as words whatever is drawn.
struct Counts {
    /// The longest first.
    forms: [String; 3],
    spoken: String,
}

impl Counts {
    fn of(deck: &Deck) -> Self {
        let (main, extra, side) = (deck.main.len(), deck.extra.len(), deck.side.len());
        let dot = " \u{b7} ";
        Counts {
            forms: [
                format!("Main {main}{dot}Extra {extra}{dot}Side {side}"),
                format!("Main {main}{dot}Ex {extra}{dot}Si {side}"),
                format!("{main}{dot}{extra}{dot}{side}"),
            ],
            spoken: format!("Main {main}, Extra {extra}, Side {side}"),
        }
    }

    /// What the shortest of them asks for.
    fn least(&self, kit: &Kit) -> i32 {
        self.forms.last().map_or(0, |form| kit.width_of(form, Role::Label))
    }

    /// The longest of its forms whose words fit `room`, at its end.
    fn line(&self, kit: &Kit, room: i32) -> Node {
        let shown = self.forms.iter().find(|form| kit.width_of(form, Role::Label) <= room);
        let label = shown.map(|form| kit.label(form, true).with(Modifier::Says(self.spoken.clone())));
        Node::stack((Bias::END, Bias::CENTER), label.into_iter().collect())
    }

    /// Whether the line [`Counts::line`] sets in `room`, whose end is `foot` pixels along the row, stands across one of `edges`.
    fn cut(&self, kit: &Kit, room: i32, foot: i32, edges: &[i32]) -> bool {
        let wide =
            self.forms.iter().map(|form| kit.width_of(form, Role::Label)).find(|wide| *wide <= room).unwrap_or(0);
        edges.iter().any(|edge| foot - wide < *edge && *edge < foot)
    }

    /// Where there is no room for any: told to whoever hears the screen all the same.
    fn told(&self) -> Node {
        let edge = Node::space().with(Modifier::Width(1)).with(Modifier::FillMaxHeight);
        edge.with(Modifier::Says(self.spoken.clone()))
    }
}

/// The bar at the edge a card let go would stand at (`DropBar`): before or `after` the card `by` of a section whose cards rest
/// at `rest`, or past its last; and where it goes in the grid.
fn landing(
    kit: &Kit,
    frame: &Frame,
    fit: &SectionFit,
    rest: &[(f32, f32)],
    (by, after): (i32, bool),
) -> ((i32, i32), Node) {
    let beside = usize::try_from(by).ok().and_then(|by| rest.get(by)).map(|(x, y)| (*x, *y, after));
    let (x, y, past) = beside.or(rest.last().map(|(x, y)| (*x, *y, true))).unwrap_or_default();
    let x = x + if past { fit.card_width } else { 0.0 } - 3.0 * kit.density;
    let bar = Node::space()
        .with(Modifier::Width(kit.px(6.0)))
        .with(Modifier::Height(frame.round_trip(fit.card_height)))
        .with(Modifier::Draw(markers::drop_bar(kit)));
    ((kotlin_round(x), kotlin_round(y)), bar)
}

/// What is drawn under a section's cards: in zen, on the table, their shadows, the light round the groups and the names of
/// those; and the builder's own outlines and name tabs round its pieces, which give way to zen's light.
fn under_the_cards(
    kit: &Kit,
    state: &BuilderState,
    frame: &Frame,
    (section, fit, rest): (&Section, &SectionFit, &[(f32, f32)]),
    (of, (keying, float)): (usize, &(Keying, PieceLayout)),
) -> Vec<Node> {
    let (zen, pieces) = (&state.zen, &frame.pieces);
    let phone = state.form.phone();
    let palette = markers::palette(&state.prefs.group_palette);
    let afloat = Floating {
        zen: zen.clone(),
        of,
        keying: keying.clone(),
        pieces: float.clone(),
        palette,
        tab: name_tab(state.text_scale.get()) * kit.density,
        frame: markers::FRAME * kit.density,
        between: (air(phone) + pad_top(section.section, phone)) * kit.density,
        first: of == 0,
        gap: PIECE_GAP * kit.density,
    };
    let mark = |painter| Node::space().with(Modifier::Draw(painter)).with(Modifier::FillMaxSize);
    let mut under = vec![mark(markers::afloat(kit, afloat))];
    if !section.keying.is_empty() && pieces.crack > opening::SHUT {
        let outlines = Outlines {
            keying: &section.keying,
            pieces: &section.pieces,
            at: rest,
            card_width: fit.card_width,
            card_height: fit.card_height,
            palette,
            tab: (pieces.tab > 0.0).then_some(pieces.tab),
            frame: kit.density * if pieces.tab > 0.0 { markers::FRAME } else { 2.0 },
            role: &tokens().types.label,
            alone: state.alone.as_deref(),
            seen: pieces.crack,
        };
        let marks = markers::outlines(kit, &outlines);
        under.extend(marks.map(|painter| mark(painter).outside(vec![zen.outlines()])));
    }
    under
}

/// `face` with the selected card's line round it, for a moment, where a finger left it.
fn ringed(kit: &Kit, face: Node) -> Node {
    face.outside(vec![faces::lined(kit)])
}

/// How many of `id` were `seen` before it, which it is counted among from now on.
fn nth(seen: &mut Vec<(CardId, usize)>, id: CardId) -> usize {
    if let Some(of) = seen.iter_mut().find(|(own, _)| *own == id) {
        of.1 += 1;
        return of.1;
    }
    seen.push((id, 0));
    0
}

/// How the cell at place `p` of the section `of` is laid over the others: in deep zen it floats, and while one group is seen
/// alone, the cards of the others are faint.
fn cell_layers(
    state: &BuilderState,
    faces: &Faces,
    section: &Section,
    (slot, of, p): (Slot, usize, usize),
) -> Vec<Modifier> {
    let zen = &state.zen;
    let layer = zen.layer_of(zen::key(section.section, p));
    let mut layers = Vec::new();
    if layer > 0 {
        layers.push(Modifier::Above(layer));
    }
    layers.push(zen.card_layer(faces.shared_lights(), slot, (of, p)));
    if state.alone.is_some() && section.keying.of_cell.get(p).and_then(Option::as_ref) != state.alone.as_ref() {
        layers.push(Modifier::Alpha(COVERED));
    }
    layers
}

/// A section of the deck (`DeckSectionPane`): its paper over and under, its pieces' outlines and name tabs behind its
/// cards, and its cards each in its own cell, placed as `PiecePlacer` places them at rest and rounded as `DeckCardSlot`
/// rounds them.
fn section_pane(
    kit: &Kit,
    state: &BuilderState,
    faces: &Faces,
    frame: &Frame,
    (section, fit, (width, height)): (&Section, &SectionFit, (i32, i32)),
    (of, floats): (usize, &(Keying, PieceLayout)),
) -> Node {
    let zen = &state.zen;
    let ids = state.deck.section(section.section);
    let rest = rests(frame, section, fit, ids.len());
    let word = section_word(section.section);
    let mut at = Vec::new();
    let mut cells = Vec::new();
    let mut copies: Vec<(CardId, usize)> = Vec::new();
    let mut raised = None;
    let mut highest = 0;
    let marks = state.marks();
    for (p, (id, (left, top))) in ids.iter().zip(&rest).enumerate() {
        // Which copy of its card the cell holds: with the passcode, its key in the section.
        let copy = nth(&mut copies, *id);
        // `round(left).toInt()`: Kotlin's `round` takes a half to the even.
        let x = left.round_ties_even() as i32;
        let y = top.round_ties_even() as i32;
        let right = (left + fit.card_width).round_ties_even() as i32;
        let bottom = (top + fit.card_height).round_ties_even() as i32;
        let slot = Slot::Deck(section.section, id.0, copy);
        let own = zen::key(section.section, p);
        highest = highest.max(zen.layer_of(own));
        let layers = cell_layers(state, faces, section, (slot, of, p));
        // A number the card list does not know keeps its place, quiet (B872), and answers as a card does (B923).
        let known = state.cards.by_id(*id);
        let card = &*known.map_or_else(|| Cow::Owned(unknown_card::of(*id, section.section)), Cow::Borrowed);
        let selected = matches!(state.selection, Some(Selection::InDeck(_, s, at)) if s == section.section && at == p);
        if selected {
            raised = Some(cells.len());
        }
        let name = format!("{TARGET}{word}:{p}");
        // In deep zen, the cards picked out to move together.
        let selected = if zen.asleep() { zen.is_selected(own) } else { selected || zen.is_selected(own) };
        let shown = Shown {
            selected,
            hovered: state.pointed.as_deref() == Some(name.as_str()),
            corner: state.corner(&marks, card, Some(section.section)),
            shines: true,
            ..Shown::default()
        };
        let face = faces::face(kit, faces, slot, card, right - x, bottom - y, shown);
        let lit = (faces.shared_lights(), slot);
        let face = if known.is_some() { lean::leaning(face, &state.lean, lit, &name, (true, selected)) } else { face };
        let face = if state.ringed == Some((section.section, p)) { ringed(kit, face) } else { face };
        let is = Is::a(What::Item).called(&card.name).on(selected).place(p, ids.len());
        let is = is.hands(name.clone(), "Remove from the deck");
        cells.push(faces::targeted(face, name).is(is).outside(layers));
        at.push((x, y));
    }
    // The selected card over its neighbours (`zIndex` 2), so its frame is seen whole.
    if let Some(i) = raised {
        let cell = cells.remove(i);
        cells.push(cell);
        let place = at.remove(i);
        at.push(place);
    }
    // How many of the last stay over the card the bump lifts.
    let mut stays = usize::from(raised.is_some());
    // Where a card let go would land in the section, on the edge it would stand at.
    let landed =
        state.carry.as_ref().filter(|c| c.hover.is_some_and(|h| h.accepted && h.section == Some(section.section)));
    if let Some(mark) = landed.and_then(|carry| carry.mark) {
        let (place, bar) = landing(kit, frame, fit, &rest, mark);
        at.push(place);
        cells.push(bar);
        stays += 1;
    }
    let phone = state.form.phone();
    let empty = ids.is_empty().then(|| {
        let words = hint_of(state, section.section);
        // A phone's deck may leave no more than the words' own size: large letters give way there, down to it.
        let whole = |scale: &f32| hint_height(kit, words, frame.deck_width, *scale) <= height;
        let own = kit.text_scale;
        let scale = if phone && own > 1.0 {
            (0..=8).map(|step| own - (own - 1.0) * step as f32 / 8.0).find(whole).unwrap_or(1.0)
        } else {
            own
        };
        kit.clone().with_text(scale).words(words, false, true).outside(vec![zen.quiet()])
    });
    // The card the bump is over is drawn above its neighbours, so its lift is never tucked under the next one along.
    let over = Over(lean::under_the_bump(&state.lean), stays);
    let grid = Node::place(at, cells)
        .with(Modifier::Over(over))
        .with(Modifier::Width(width))
        .with(Modifier::Height(height))
        .named(format!("{GRID}{word}"));
    let mut under = under_the_cards(kit, state, frame, (section, fit, &rest), (of, floats));
    under.push(grid);
    let mut grid =
        Node::stack((Bias::START, Bias::START), under).with(Modifier::Width(width)).with(Modifier::Height(height));
    if let Some(words) = empty {
        // On a phone they are as wide as its column, and not as a deck that had to be drawn smaller.
        let across = if phone { Modifier::FillMaxWidth } else { Modifier::Width(width) };
        grid = Node::stack((Bias::CENTER, Bias::CENTER), vec![grid, words]).with(across).with(Modifier::Height(height));
    }
    let aimed = section.section == DeckSection::Side && state.form.touch() && state.prefs.pool_to_side;
    if landed.is_some() || aimed {
        grid = grid.outside(vec![Modifier::Draw(markers::landing_ring(kit, landed.is_some()))]);
    }
    let (over, under) = (kit.px(pad_top(section.section, phone)), kit.px(air(phone)));
    Node::stack((Bias::CENTER, Bias::START), vec![grid])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(0, over, 0, under))
        .named(format!("{PANE}{word}"))
        .is(Is::a(What::List).called(format!("{} deck, {}", section.section.display_name(), counted(ids.len()))))
        // A card carried out of its section, or put down beyond it, is over the ones under it.
        .outside(if highest > 0 { vec![Modifier::Above(highest)] } else { Vec::new() })
}

/// What a pointer can be over on the page, by the names its boxes are given: a card, by `card:pool:<row>` or
/// `card:<section>:<position>`.
pub const TARGET: &str = "card:";

/// A deck too tall for its room, which scrolls.
pub const DECK_SCROLL: &str = "deck:scroll";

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
    let placer = placer(frame, section, fit);
    (0..count as i32).map(|p| (placer.x(p), placer.y(p))).collect()
}

/// How a section's cards are placed (`PiecePlacer`).
fn placer<'a>(frame: &Frame, section: &'a Section, fit: &SectionFit) -> Placer<'a> {
    Placer {
        columns: fit.columns,
        card_width: fit.card_width,
        card_height: fit.card_height,
        gap: section.gap_x,
        gap_y: section.gap_y,
        pieces: &section.pieces,
        crack: frame.pieces.crack,
        label_room: frame.pieces.label_room(section),
    }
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

/// `CARD_PART_LEAST`: the least a finger's card part keeps under it, the card and its name.
const CARD_PART_LEAST: f32 = 240.0;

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
        // Kotlin's test keeps Advanced among a tablet's words, and breaks at 256 with it; the app has it under Filters.
        assert_eq!((tall(Form::Tablet, 240), tall(Form::Tablet, 256)), (48 + 8 + 48, 48));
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
