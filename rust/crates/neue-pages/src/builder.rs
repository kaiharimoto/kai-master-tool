//! The builder page (`01 Builder`) as the Kotlin app lays it out on the desk: the window's bar with the deck's name and
//! its actions (`Shell.kt`'s `TitleBar`, `BuilderBar`), the pool at the left (`PoolPane.kt`), the deck between
//! (`DeckColumn.kt`) and the side column at the right (`Inspector.kt`'s `CardPart`), shared out by `PaneBudget`.
//!
//! [`page`] is a pure function of a [`BuilderState`], which holds no toolkit, and the card pictures ([`Faces`]). The
//! panes' widths come from `PaneBudget`, the deck's card size from `DeckLabels` and `DeckFitter`, and the pool's order
//! from `CardIndex`: ported, held to Kotlin by their lanes, and never written here.

use neue_core::data::pool_sync;
use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::deck::deck_rules::DeckRules;
use neue_core::deck::deck_validator::{self, IssueSeverity};
use neue_core::input::desk_words;
use neue_core::layout::deck_box;
use neue_core::layout::deck_fit::{SectionFit, SectionFitRequest};
use neue_core::layout::deck_labels;
use neue_core::layout::pane_budget::{self, Choices, Holds};
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::search::card_filter::CardFilter;
use neue_core::search::card_index::CardIndex;
use neue_core::search::search_query::SearchScope;
use neue_core::stored::documents;
use neue_core::stored::generated::NeuePreferences;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::faces::{self, Faces, Shown};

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
    /// The pool beside the deck.
    pub pool_visible: bool,
    /// The side column beside the deck.
    pub inspector_visible: bool,
    /// How the groups stand when they are out.
    pub arrangement: Arrangement,
    /// The wheel's size of the deck, 1 for the size that fills the column.
    pub deck_zoom: f32,
    /// The pool's columns; 0 for as many as cards the deck's size fill.
    pub pool_columns: i32,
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
            pool_visible: stored.pool_visible,
            inspector_visible: stored.inspector_visible,
            arrangement: match stored.group_arrangement.as_str() {
                "AS_IS" => Arrangement::AsIs,
                "SEPARATE" => Arrangement::Separate,
                _ => Arrangement::Fitted,
            },
            deck_zoom: stored.deck_zoom,
            pool_columns: stored.pool_columns,
        }
    }
}

impl Default for Preferences {
    /// Kotlin's defaults: `NeuePreferences.DEFAULT`, and search reading the cards' text (`UiPreferences`).
    fn default() -> Self {
        Preferences::of(&documents::default_preferences(), true)
    }
}

/// Everything the builder page is drawn from: the pool, the deck and its groups, and what the person has chosen. No
/// toolkit: a test or the window builds it, and [`page`] lays it out.
#[allow(clippy::struct_excessive_bools)] // `DeckBuilderState`'s own flags, each read alone.
pub struct BuilderState {
    /// The card pool.
    pub cards: CardIndex,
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
    /// The preferences the page reads.
    pub prefs: Preferences,
    /// The rules the deck is checked against.
    pub format: Format,
    /// Today, `yyyy-MM-dd`, for the cards' release dates.
    pub today: String,
    /// Changed since it was saved.
    pub dirty: bool,
    /// Something to undo.
    pub can_undo: bool,
    /// Something to redo.
    pub can_redo: bool,
}

impl BuilderState {
    /// The builder as it opens on `deck` from `cards` on `today` (`yyyy-MM-dd`), every preference at its default.
    pub fn new(cards: Vec<Card>, deck: Deck, name: &str, groups: StoredGroups, today: &str) -> Self {
        BuilderState {
            cards: CardIndex::build(cards),
            deck,
            name: name.to_string(),
            groups,
            groups_on: false,
            query: String::new(),
            prefs: Preferences::default(),
            format: Format::Tcg,
            today: today.to_string(),
            dirty: false,
            can_undo: false,
            can_redo: false,
        }
    }

    /// The pool's cards for the search, ranked, at most `RESULT_LIMIT` (`DeckBuilderState.results`), and how many
    /// matched.
    pub fn results(&self) -> (Vec<&Card>, usize) {
        let scope = if self.prefs.search_effects { SearchScope::All } else { SearchScope::Names };
        let outcome = self.cards.search(&self.query, &CardFilter::default(), scope, RESULT_LIMIT, || false);
        (outcome.cards, outcome.match_count)
    }

    /// Copies of `card` in the deck, counted by card (`copiesInDeck`).
    pub fn copies_in_deck(&self, card: &Card) -> usize {
        card_identity::copies_of(&self.deck, card.id, |id| self.cards.by_id(id))
    }

    /// Copies of `card` the deck may still take (`DeckEditor.remainingCopies`).
    pub fn remaining(&self, card: &Card) -> usize {
        let limit = deck_validator::copy_limit(card, self.format, None);
        limit.saturating_sub(card_identity::copies_of_card(&self.deck, card))
    }

    /// Whether the deck may be played, in the bar's words (`Standing`, compact).
    pub fn standing(&self) -> String {
        let rules = DeckRules { format: self.format, ..DeckRules::default() };
        let validation = rules.validate(&self.deck, |id: CardId| self.cards.by_id(id), &self.today);
        let issues = validation.issues.iter().filter(|i| i.severity == IssueSeverity::Error).count();
        let notes = validation.issues.len() - issues;
        let short = rules.short(None);
        match (issues, notes) {
            (1, _) => "1 issue".to_string(),
            (0, 0) => format!("Legal in {short}"),
            (0, 1) => "Legal \u{b7} 1 note".to_string(),
            (0, n) => format!("Legal \u{b7} {n} notes"),
            (n, _) => format!("{n} issues"),
        }
    }
}

/// `DeckBuilderState.RESULT_LIMIT`: the most cards the pool lists.
pub const RESULT_LIMIT: usize = 150;

/// `IMMERSIVE_TOP`'s sibling: the deck's row over it on the desk (`PaneBudget.ROW`).
const LENS_ROW: i32 = pane_budget::ROW;

/// `BOTTOM_SAFE`: paper kept under the last section.
const BOTTOM_SAFE: i32 = pane_budget::FOOT / 2;

/// `LABEL_GUTTER` and `LABEL_ROW`: room for a section's name beside the deck, or over it.
const LABEL_GUTTER: f32 = 104.0;
const LABEL_ROW: f32 = 24.0;

/// `ROW_LEAST`: the narrowest the main deck's row is drawn.
const ROW_LEAST: f32 = 720.0;

/// `RAIL_GUTTER`: paper between the window's edge and the pool, where the rail comes out.
const RAIL_GUTTER: f32 = 32.0;

/// `SEARCH_FIELD_MIN`: the least the pool's search field keeps on one line with its words.
const SEARCH_FIELD_MIN: f32 = 120.0;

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

/// The deck fitted to its column, `width` × `height` pixels (`DeckBody`'s `fitAt`, which works in pixels): plain, the
/// groups closed, at `density` pixels a dp.
fn fit_deck(state: &BuilderState, width: f32, height: f32, zoom: f32, density: f32) -> deck_labels::LabeledFit {
    let requests: Vec<SectionFitRequest> = sections(state)
        .into_iter()
        .map(|section| {
            let count = state.deck.section(section).len() as i32;
            let baseline = if section == DeckSection::Main { section.min_size() } else { section.max_size() } as i32;
            SectionFitRequest {
                chrome_height: chrome_of(section) * density,
                ..SectionFitRequest::new(count, columns_of(section), baseline, 0.0)
            }
        })
        .collect();
    let labelled = vec![false; requests.len()];
    // `deckHeight.toPx()`: the column less its row and the paper under it, each a dp length.
    let deck_height = (height / density - LENS_ROW as f32 - BOTTOM_SAFE as f32) * density;
    deck_labels::place(
        (width * zoom, deck_height * zoom),
        CARD_RATIO,
        LABEL_GUTTER * density,
        LABEL_ROW * density,
        &requests,
        &labelled,
    )
}

/// Where the page stands, worked out once as the Kotlin layout reaches it: `PaneBudget`'s panes in dp, then the deck's
/// column and its fit in pixels.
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
    /// The deck fitted at the wheel's size.
    pub fit: deck_labels::LabeledFit,
    /// And at the size that fills its column.
    pub full: deck_labels::LabeledFit,
    /// How far in the deck's row stands, in pixels (`rowInset`).
    pub inset: i32,
}

impl Frame {
    /// The page `width` × `height` pixels at `density`.
    pub fn of(state: &BuilderState, width: i32, height: i32, density: f32) -> Self {
        let px = |dp: i32| kotlin_round(dp as f32 * density);
        let grid = tokens().grid;
        let under = height - px(grid.bar);
        let budget = pane_budget::solve(
            (width as f32 / density) as i32,
            (under as f32 / density) as i32,
            Choices {
                touch: false,
                groups_on: state.groups_on,
                ai_docked: false,
                pool_hidden: !state.prefs.pool_visible,
                column_hidden: !state.prefs.inspector_visible,
            },
        );
        let pool = if budget.pool > 0 { px(budget.pool) + px(pane_budget::PANE_GAP) } else { 0 };
        let column = if budget.column > 0 { px(budget.column) + px(pane_budget::PANE_GAP) } else { 0 };
        let deck_left = px(pane_budget::MARGIN) + pool;
        let deck_width = width - 2 * px(pane_budget::MARGIN) - pool - column;
        let fit = fit_deck(state, deck_width as f32, under as f32, state.prefs.deck_zoom, density);
        let full = fit_deck(state, deck_width as f32, under as f32, 1.0, density);
        // In dp, as Kotlin works it out, then a padding's whole pixels.
        let room = deck_width as f32 / density;
        let full_width = full.fit.content_width / density;
        let inset = ((room - full_width) / 2.0).max(0.0).min(((room - ROW_LEAST) / 2.0).max(0.0));
        Frame { budget, density, deck_left, deck_width, height: under, fit, full, inset: kotlin_round(inset * density) }
    }

    /// A length of pixels Kotlin turned into dp and back (`toDp()`, then a size's `roundToPx()`).
    fn round_trip(&self, px: f32) -> i32 {
        kotlin_round(px / self.density * self.density)
    }
}

/// The whole page for a window `width` × `height` pixels at the kit's density.
pub fn page(kit: &Kit, state: &BuilderState, faces: &Faces, width: i32, height: i32) -> Node {
    let frame = Frame::of(state, width, height, kit.density);
    let body = body(kit, state, faces, &frame);
    Node::column(0, Bias::START, vec![bar(kit, state, &frame, width), body.weighted(1.0, true)])
        .with(Modifier::FillMaxSize)
}

/// The window's one bar with the builder's items (`TitleBar` with `BuilderBar`): where you are, the deck's name on the
/// deck's edge and whether it may be played, the deck's actions in groups, and Full screen.
fn bar(kit: &Kit, state: &BuilderState, frame: &Frame, width: i32) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    // Where you are (`Place`): the page's numeral and name, which open the index.
    let place = Node::row(
        px(grid.unit * 3),
        Bias::CENTER,
        vec![kit.label("01", false), kit.words_line("Builder", false, TextAlign::Left)],
    )
    .with(Modifier::Describes("Builder: Open the index".into()));
    // `toEdge`: widened so the deck's name starts on the deck's edge (the deck's row, in pixels), capped to keep the
    // actions in view.
    let edge = frame.deck_left + frame.inset;
    let window = width as f32 / kit.density;
    let limit = kit.px((window / 3.0).min(window - 1136.0));
    let want = (edge - px(grid.margin) - px(grid.gutter)).min(limit);
    let place = Node::stack((Bias::START, Bias::START), vec![place]).with(Modifier::WidthIn(want, INFINITY));
    let room = width - 2 * px(grid.margin) - want.max(0) - 3 * px(grid.gutter) - px(grid.line);
    let builder = builder_bar(kit, state, room as f32 / kit.density);
    let full_screen = kit.glyph("\u{2197}", false, false).with(Modifier::Describes("Full screen".into()));
    Node::row(px(grid.gutter), Bias::CENTER, vec![place, builder.weighted(1.0, true), Node::space(), full_screen])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Height(px(grid.bar)))
        .with(Modifier::Padding(px(grid.margin), 0, px(grid.margin), 0))
}

/// The builder's part of the bar (`BuilderBar`), `room` dp wide: everything at 900 and up, the least below 540.
fn builder_bar(kit: &Kit, state: &BuilderState, room: f32) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let full = room >= 900.0;
    let minimal = room < 540.0;
    // The deck's name: the page's title, editable where it stands, as wide as the name and room for the caret.
    let hugged = (kit.width_of(if state.name.is_empty() { " " } else { &state.name }, Role::Title) + px(4))
        .clamp(px(48), px(560));
    let name = Node::stack((Bias::START, Bias::START), vec![kit.title(&state.name, false).with(Modifier::Silent)])
        .with(Modifier::Width(hugged))
        .with(Modifier::Editable(state.name.clone()))
        .weighted(1.0, false);
    let mut named = vec![name];
    if !minimal {
        // `Mark`: the standing in Label beside the name, quiet while the deck is legal.
        let words = state.standing();
        let stops = !words.starts_with("Legal");
        named.push(Node::row(px(grid.unit), Bias::CENTER, vec![kit.label(&words, !stops)]));
    }
    let mut items = vec![Node::row(px(grid.gutter), Bias::CENTER, named).weighted(1.0, true)];
    items.push(kit.action("Guide", ActionStyle::default()));
    if !minimal {
        let mut history = vec![
            kit.action("Undo", ActionStyle { disabled: !state.can_undo, ..ActionStyle::default() }),
            kit.action("Redo", ActionStyle { disabled: !state.can_redo, ..ActionStyle::default() }),
        ];
        if full {
            history.push(kit.action("History", ActionStyle::default()));
        }
        items.push(Node::row(0, Bias::CENTER, history));
        items.push(
            kit.choice_menu(state.format.name())
                .outside(vec![Modifier::WidthIn(px(48), INFINITY), Modifier::Describes("format".into())]),
        );
    }
    if full {
        let tools = ["Import", "Export", "Picture"].map(|tool| kit.action(tool, ActionStyle::default()));
        items.push(Node::row(0, Bias::CENTER, tools.into()));
    }
    if !minimal {
        let mut saving = Vec::new();
        if full {
            saving.push(kit.toggle(state.prefs.auto_save, "Auto save", true));
        }
        let saved = state.prefs.auto_save && !state.dirty;
        saving.push(kit.action(
            if saved { "Saved" } else { "Save" },
            ActionStyle {
                primary: state.dirty,
                disabled: !state.dirty && state.prefs.auto_save,
                ..ActionStyle::default()
            },
        ));
        items.push(Node::row(0, Bias::CENTER, saving));
    }
    if !full {
        items.push(kit.action("More", ActionStyle { opens: true, ..ActionStyle::default() }));
    }
    Node::row(px(grid.gutter), Bias::CENTER, items).with(Modifier::FillMaxWidth)
}

/// The page under the bar (`BuilderPage`): the pool, the deck and the side column, a pane's gap apart.
fn body(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame) -> Node {
    let px = |dp: i32| kit.px(dp as f32);
    let budget = frame.budget;
    let mut row = Vec::new();
    if budget.pool > 0 {
        // The pool's cells are the deck's card at the size that fills its column (`deckCardWidth`).
        let card = frame.full.fit.sections.first().map_or(0, |s| frame.round_trip(s.card_width));
        row.push(
            pool(kit, state, faces, card, px(budget.pool), frame.height)
                .with(Modifier::FillMaxHeight)
                .outside(vec![Modifier::Width(px(budget.pool))]),
        );
        row.push(Node::space().with(Modifier::Width(px(pane_budget::PANE_GAP))));
    }
    row.push(deck(kit, state, faces, frame).with(Modifier::FillMaxHeight).weighted(1.0, true));
    if budget.column > 0 {
        row.push(Node::space().with(Modifier::Width(px(pane_budget::PANE_GAP))));
        let column = match budget.holds {
            Holds::Card | Holds::GroupsAndCard | Holds::Groups => card_part(kit),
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

/// The pool (`PoolPane`), `width` × `height` pixels: its search, its lists and switches, its count, and its cards in
/// a grid of `deck_card` pixels' cells (0 for not yet known).
fn pool(kit: &Kit, state: &BuilderState, faces: &Faces, deck_card: i32, width: i32, height: i32) -> Node {
    let grid = tokens().grid;
    let px = |dp: f32| kit.px(dp);
    let (results, matched) = state.results();
    let size = state.cards.size();
    let placeholder =
        if size > 0 { format!("Search {} cards", pool_sync::grouped(size as i64)) } else { "Search cards".into() };
    let shown = results.len();
    let meta = if shown < matched {
        format!("{shown} of {}", pool_sync::grouped(matched as i64))
    } else {
        pool_sync::grouped(matched as i64)
    };
    // The header's room: the pool less the rail's gutter and its own padding either side.
    let room = width - px(RAIL_GUTTER) - 2 * px(16.0);
    let header = Node::column(
        px(grid.unit as f32),
        Bias::START,
        vec![
            search_line(kit, state, &placeholder, room),
            flow(
                px((grid.unit * 2) as f32),
                room,
                vec![
                    flow(
                        px(4.0),
                        room,
                        vec![
                            kit.tag("All cards", true, None).with(Modifier::Height(px(24.0))),
                            kit.action("New list", ActionStyle::default()),
                        ],
                    ),
                    Node::row(
                        px((grid.unit * 2) as f32),
                        Bias::CENTER,
                        vec![
                            kit.toggle(state.prefs.search_effects, "Text", true),
                            kit.toggle(state.prefs.pool_to_side, "Side", true),
                        ],
                    ),
                ],
            ),
            kit.label(&meta, true),
        ],
    )
    .with(Modifier::Padding(px(16.0), px(12.0), px(16.0), px((grid.unit * 3) as f32)));
    // The grid has what the header leaves: its rows are composed against that height.
    let header_height = measure(&header, Constraints::up_to(width - px(RAIL_GUTTER), INFINITY)).bounds.height;
    let grid_width = width - px(RAIL_GUTTER) - px(12.0);
    let cards = pool_grid(kit, state, faces, &results, deck_card, grid_width, height - header_height);
    Node::column(0, Bias::START, vec![header, cards.weighted(1.0, true)])
        .with(Modifier::FillMaxSize)
        .with(Modifier::Padding(px(RAIL_GUTTER), 0, 0, 0))
}

/// The pool's search line (`PoolSearchLine`, `SearchLine`): the field with `/`, `Filters…`, `Advanced…` and `Hide` on
/// one line while the field keeps its least width, else the field on a line of its own and the words under it.
fn search_line(kit: &Kit, state: &BuilderState, placeholder: &str, width: i32) -> Node {
    let px = |dp: f32| kit.px(dp);
    let gap = px(8.0);
    let quiet_toggle = ActionStyle { opens: true, toggled: Some(false), ..ActionStyle::default() };
    let words = || {
        flow(
            gap,
            width,
            vec![
                kit.keys("/"),
                kit.action("Filters", quiet_toggle),
                kit.action("Advanced", ActionStyle { opens: true, ..ActionStyle::default() }),
                kit.action("Hide", ActionStyle::default()),
            ],
        )
    };
    let field = kit.field(&state.query, None, placeholder);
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
fn flow(gap: i32, width: i32, children: Vec<Node>) -> Node {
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
/// to the nearest, each cell at a card's ratio, and only the rows that reach into its height composed.
fn pool_grid(
    kit: &Kit,
    state: &BuilderState,
    faces: &Faces,
    results: &[&Card],
    deck_card: i32,
    width: i32,
    viewport: i32,
) -> Node {
    let px = |dp: f32| kit.px(dp);
    let (start, top, end) = (px(16.0), px(12.0), px(4.0));
    let available = width - start - end;
    let want = if deck_card > 0 { deck_card } else { px(POOL_TARGET) }.max(1);
    let count = if state.prefs.pool_columns > 0 {
        state.prefs.pool_columns
    } else {
        ((available as f32 / want as f32).round_ties_even() as i32).clamp(2, 12)
    };
    let cell = available / count;
    let extra = available % count;
    let widths: Vec<i32> = (0..count).map(|i| if i < extra { cell + 1 } else { cell }).collect();
    let mut at = Vec::new();
    let mut cells = Vec::new();
    for (row, chunk) in results.chunks(count as usize).enumerate() {
        let height = aspect_height(widths[0]);
        let y = top + row as i32 * height;
        if y >= viewport {
            break;
        }
        let mut x = start;
        for (col, card) in chunk.iter().enumerate() {
            let shown = Shown { copies: state.copies_in_deck(card), dimmed: state.remaining(card) == 0 };
            let width = widths[col];
            cells.push(faces::face(kit, faces, card, width, aspect_height(width), shown));
            at.push((x, y));
            x += width;
        }
    }
    Node::place(at, cells).outside(vec![
        Modifier::FillMaxSize,
        Modifier::Padding(0, 0, px(12.0), 0),
        Modifier::Clip,
        Modifier::FillMaxSize,
    ])
}

/// `Modifier.aspectRatio(CARD_RATIO)`: the height that goes with `width`.
fn aspect_height(width: i32) -> i32 {
    kotlin_round(width as f32 / CARD_RATIO)
}

/// The deck (`DeckColumn`, `DeckBody`): its row over it, then each section on show, fitted to the column.
fn deck(kit: &Kit, state: &BuilderState, faces: &Faces, frame: &Frame) -> Node {
    let fit = &frame.fit.fit;
    let row = lens_row(kit, state, frame.deck_width, frame.inset);
    let content_width = frame.round_trip(fit.content_width);
    let mut panes_of = Vec::new();
    for (section, section_fit) in sections(state).into_iter().zip(&fit.sections) {
        let grid_height = frame.round_trip(section_fit.grid_height);
        panes_of.push(section_pane(kit, state, faces, section, section_fit, (content_width, grid_height)));
    }
    let sections = Node::column(0, Bias::START, panes_of).outside(vec![
        Modifier::Padding(0, kit.px(LENS_ROW as f32), 0, kit.px(BOTTOM_SAFE as f32)),
        Modifier::FillMaxSize,
    ]);
    Node::stack((Bias::START, Bias::START), vec![row, sections]).with(Modifier::FillMaxSize)
}

/// The deck's row (`LensRow`): Groups and its set, Foil, Extra and Side, the counts in the room left, and the
/// arrangement.
fn lens_row(kit: &Kit, state: &BuilderState, width: i32, inset: i32) -> Node {
    let px = |dp: f32| kit.px(dp);
    let deck = &state.deck;
    let set = state.groups.sets.current().name.clone();
    let on = state.groups_on;
    let set_style = ActionStyle { opens: true, toggled: if on { None } else { Some(false) }, ..ActionStyle::default() };
    let chosen = if on { Arrangement::ALL.iter().position(|a| *a == state.prefs.arrangement) } else { None };
    let words: Vec<&str> = Arrangement::ALL.iter().map(|a| a.words()).collect();
    let gap = px(12.0);
    let before = vec![
        kit.toggle(on, "Groups", true),
        Node::stack((Bias::START, Bias::START), vec![kit.action(&set, set_style)])
            .with(Modifier::WidthIn(0, px(180.0 + 16.0))),
        kit.toggle(state.prefs.foil, "Foil", true),
        kit.toggle(state.prefs.extra_visible, "Extra", true),
        kit.toggle(state.prefs.side_visible, "Side", true),
    ];
    let after = vec![kit.choice_row(chosen.unwrap_or(usize::MAX), &words)];
    // The counts have the room the rest of the row leaves (`CountLine`'s weight).
    let taken: i32 =
        before.iter().chain(&after).map(|n| measure(n, Constraints::up_to(INFINITY, INFINITY)).bounds.width).sum();
    let room = width - 2 * inset - taken - gap * (before.len() + after.len()) as i32;
    let mut items = before;
    items.push(count_line(kit, deck, room).weighted(1.0, true));
    items.extend(after);
    Node::row(gap, Bias::CENTER, items).with(Modifier::FillMaxSize).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Height(kit.px(LENS_ROW as f32)),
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

/// A section of the deck (`DeckSectionPane`): its paper over and under, and its cards each in its own cell, placed as
/// `PiecePlacer` places them at rest and rounded as `DeckCardSlot` rounds them.
fn section_pane(
    kit: &Kit,
    state: &BuilderState,
    faces: &Faces,
    section: DeckSection,
    fit: &SectionFit,
    (width, height): (i32, i32),
) -> Node {
    let ids = state.deck.section(section);
    let mut at = Vec::new();
    let mut cells = Vec::new();
    for (p, id) in ids.iter().enumerate() {
        let position = p as i32;
        let left = (position % fit.columns) as f32 * fit.card_width;
        let top = (position / fit.columns) as f32 * fit.card_height;
        // `round(left).toInt()`: Kotlin's `round` takes a half to the even.
        let x = left.round_ties_even() as i32;
        let y = top.round_ties_even() as i32;
        let right = (left + fit.card_width).round_ties_even() as i32;
        let bottom = (top + fit.card_height).round_ties_even() as i32;
        let Some(card) = state.cards.by_id(*id) else { continue };
        cells.push(faces::face(kit, faces, card, right - x, bottom - y, Shown::default()));
        at.push((x, y));
    }
    let grid = Node::place(at, cells).with(Modifier::Width(width)).with(Modifier::Height(height));
    Node::stack((Bias::CENTER, Bias::START), vec![grid]).with(Modifier::FillMaxWidth).with(Modifier::Padding(
        0,
        kit.px(pad_top(section)),
        0,
        kit.px(air()),
    ))
}

/// The side column with no card read (`CardPart`): Hide at its end, then what it is for, in words.
fn card_part(kit: &Kit) -> Node {
    let grid = tokens().grid;
    let hide =
        Node::row(0, Bias::CENTER, vec![Node::space().weighted(1.0, true), kit.action("Hide", ActionStyle::default())])
            .with(Modifier::FillMaxWidth);
    Node::column(
        kit.px((grid.unit * 2) as f32),
        Bias::START,
        vec![hide, kit.title("Nothing here.", false), kit.words(desk_words::inspector_empty(false), false, true)],
    )
    .with(Modifier::FillMaxSize)
    .with(Modifier::Clip)
}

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
        let frame = Frame::of(&state, 1920, 1080, 1.0);
        assert_eq!((frame.budget.pool, frame.budget.deck, frame.budget.column), (344, 1120, 344));
        assert_eq!((frame.deck_left, frame.deck_width, frame.height, frame.inset), (400, 1120, 1032, 0));
        let main = frame.fit.fit.sections[0];
        assert!((main.card_width - 112.0).abs() < 1e-3, "{main:?}");
        assert_eq!(frame.round_trip(main.grid_height), 653);
        assert_eq!(frame.round_trip(frame.fit.fit.sections[1].grid_height), 109);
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
    fn at_twice_the_density_the_deck_is_fitted_in_pixels() {
        let state = scene();
        let frame = Frame::of(&state, 3840, 2160, 2.0);
        assert_eq!((frame.budget.pool, frame.budget.deck, frame.budget.column), (344, 1120, 344));
        assert_eq!((frame.deck_left, frame.deck_width, frame.height, frame.inset), (800, 2240, 2064, 0));
        let main = frame.fit.fit.sections[0];
        assert!((main.card_width - 224.0).abs() < 1e-3, "{main:?}");
    }
}
