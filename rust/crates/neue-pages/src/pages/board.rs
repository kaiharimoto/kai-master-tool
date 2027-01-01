//! The deck to side from (`SidingBoard.kt`), laid out as the builder lays it out: every copy its own card, in the deck's own
//! order or in its groups. A card of the Main or Extra Deck sides out with a press, a card of the Side Deck comes in, and the
//! copy marked is the copy pressed; a press on a marked copy, or a right-click on any copy of a moved card, takes one back.
//!
//! On the desk the whole of it is fitted to the room it has, the Side Deck beside the Main Deck; on a phone the sections
//! stack, sized by the width. Where a picture is not to be had there, a card is too small to say its name, and the sections
//! stand by name ([`Drawing::names`]).
//!
//! The Siding page sides on it, and a siding drill on Prep's: what a press comes to is a plan ([`pressed`], [`taken_back`]),
//! which each keeps where it keeps its own.

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::layout::group_bands::GroupArrangement;
use neue_core::layout::group_pieces::PieceLayout;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::siding::board_fit::{self, Board, Fit};
use neue_core::siding::deck_siding::{SidePlan, Turn, can_in, can_out, marks, ordinals};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::CARD_RATIO;
use crate::faces::{self, Corner, Shown, Slot};
use crate::groups;
use crate::markers::{self, Outlines};
use crate::shell::App;

/// A copy on the board: `siding:card:<section>:<place>`.
pub(super) const CARD: &str = "siding:card:";
/// The way to the deck, where its Side Deck is empty.
pub(super) const BUILDER: &str = "siding:builder";
const GROUPS: &str = "siding:groups";
const ARRANGED: &str = "siding:arranged:";
const EXTRA: &str = "siding:extra";

/// Sizes in dp: between two cards, between two sections, a section's heading, between two pieces, the line round one, the
/// widest a card is on the desk and on a page that scrolls.
const GAP: f32 = 4.0;
const SECTION_GAP: f32 = 16.0;
const HEADER: f32 = 28.0;
/// The board's width, in dp, under which it is a phone's, its sections one under another.
const NARROW: f32 = 600.0;
/// The width, in dp, under which the switches of a board with its Side Deck beside it have a line of their own.
const SWITCHES: f32 = 720.0;
/// What "Side Deck" and a count of two figures take, in dp at the letters' own size.
const SIDE_HEADING: f32 = 84.0;
const PIECE_GAP: f32 = 20.0;
const FRAME: f32 = 3.0;
const MOST: f32 = 150.0;
const STACKED_MOST: f32 = 112.0;
/// The least height of a row of the board by name, in dp: that of what takes a copy back, so that no row moves under
/// the finger that sides one.
const ROW: f32 = 48.0;
/// What stands over the board by name, for why it does.
const BY_NAME: &str = "Some pictures are not here and could not be fetched, so the cards stand by name.";

const SECTIONS: [(DeckSection, &str); 3] =
    [(DeckSection::Main, "main"), (DeckSection::Extra, "extra"), (DeckSection::Side, "side")];

/// A deck being sided, as the board needs it.
pub(super) struct Siding<'a> {
    /// What it is drawn with.
    pub kit: &'a Kit,
    /// The app.
    pub app: &'a App,
    /// The deck.
    pub deck: &'a Deck,
    /// The plan of the turn it is sided for.
    pub plan: SidePlan,
    /// That turn.
    pub turn: Turn,
    /// Its groups; empty where the board offers none.
    pub groups: DeckGroups,
    /// The copy the pointer is on, by its press.
    pub hovered: Option<&'a str>,
    /// What is known of a card in this matchup, by its passcode (`LocalCopyNote`).
    pub known: std::collections::HashMap<CardId, String>,
    /// Whether a Side Deck with nothing in it has the way to its deck.
    pub to_builder: bool,
}

impl Siding<'_> {
    fn is_extra(&self, id: CardId) -> bool {
        self.app.builder.cards.by_id(id).is_some_and(Card::is_extra_deck)
    }
}

/// How the board's groups stand, by the settings.
pub(super) fn arrangement(app: &App) -> GroupArrangement {
    let kept = &app.settings().siding_arrangement;
    GroupArrangement::ENTRIES.iter().copied().find(|a| a.name() == kept).unwrap_or(GroupArrangement::Fitted)
}

/// What stands in a card's corner by the list the builder checks against (`NeueCard(limits = state.limits)`): a day's own, and
/// none in Genesys. The deck sided may be another than the builder's, so neither its faults nor points are said (B83).
pub(super) fn corner(app: &App, id: CardId) -> Option<Corner> {
    app.builder.limited(app.builder.cards.by_id(id)?)
}

/// A card this device cannot draw, kept to its place with its passcode.
pub(super) fn unknown(kit: &Kit, id: CardId, (width, height): (i32, i32)) -> Node {
    Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.label(&format!("#{}", id.0), true)])
        .with(Modifier::Width(width))
        .with(Modifier::Height(height))
}

fn arranged_words(a: GroupArrangement) -> &'static str {
    match a {
        GroupArrangement::AsIs => "As is",
        GroupArrangement::Fitted => "Fitted",
        GroupArrangement::Separate => "Separate",
    }
}

// ---- what a press does -----------------------------------------------------------------------------------------------

/// A press on the board's own. Whether it was one.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    if name == GROUPS {
        app.update_settings(|s| s.siding_groups = !s.siding_groups);
    } else if name == EXTRA {
        app.update_settings(|s| s.siding_extra = !s.siding_extra);
    } else if let Some(at) = name.strip_prefix(ARRANGED).and_then(|at| at.parse::<usize>().ok()) {
        let Some(chosen) = GroupArrangement::ENTRIES.get(at) else { return false };
        // Chosen with the groups off, an arrangement brings them out, as the builder's does.
        app.update_settings(|s| {
            s.siding_arrangement = chosen.name().to_string();
            s.siding_groups = true;
        });
    } else {
        return false;
    }
    true
}

/// What a right-click on a copy makes of `plan`: one of its card taken back, this one when it is marked; none when nothing of
/// it is moved.
pub(super) fn taken_back(deck: &Deck, plan: &SidePlan, name: &str) -> Option<SidePlan> {
    let copy = copy(deck, plan, name).filter(|copy| copy.moved)?;
    let at = copy.marked.then_some(copy.ordinal);
    let plan = plan.clone();
    Some(if copy.into { plan.minus_in(copy.card, at) } else { plan.minus_out(copy.card, at) })
}

/// A copy pressed on the board.
#[allow(clippy::struct_excessive_bools)] // What is known of it, each read alone.
struct Copy {
    card: CardId,
    /// Its place among its card's copies in its section.
    ordinal: i32,
    /// Whether it is the Side Deck's, which comes in.
    into: bool,
    /// Whether the plan moves this copy, and whether it moves any of its card.
    marked: bool,
    moved: bool,
    /// Whether the plan may move one more.
    may: bool,
}

fn copy(deck: &Deck, plan: &SidePlan, name: &str) -> Option<Copy> {
    let (section, place) = name.strip_prefix(CARD)?.split_once(':')?;
    let (section, _) = SECTIONS.into_iter().find(|(_, word)| *word == section)?;
    let place: usize = place.parse().ok()?;
    let cards = deck.section(section);
    let card = *cards.get(place)?;
    let into = section == DeckSection::Side;
    let (moved, picked) = if into { (&plan.into, &plan.in_copies) } else { (&plan.out, &plan.out_copies) };
    Some(Copy {
        card,
        ordinal: i32::try_from(ordinals(cards)[place]).ok()?,
        into,
        marked: marks(cards, moved, picked)[place],
        moved: moved.contains(&card),
        may: if into { can_in(deck, plan, card) } else { can_out(deck, plan, card) },
    })
}

/// The name of the copy that `name` was in `was`, in the deck as it is `now`: a card may stand elsewhere since it was drawn.
pub(super) fn again(was: &Deck, now: &Deck, name: &str) -> Option<String> {
    let (section, place) = name.strip_prefix(CARD)?.split_once(':')?;
    let (of, _) = SECTIONS.into_iter().find(|(_, word)| *word == section)?;
    let place: usize = place.parse().ok()?;
    let (then, cards) = (was.section(of), now.section(of));
    let card = *then.get(place)?;
    let before = then[..place].iter().filter(|c| **c == card).count();
    let at = cards.iter().enumerate().filter(|(_, c)| **c == card).nth(before)?.0;
    Some(format!("{CARD}{section}:{at}"))
}

/// What a press on a copy makes of `plan`; none for a press on none, or on one that may not be moved.
pub(super) fn pressed(deck: &Deck, plan: &SidePlan, name: &str) -> Option<SidePlan> {
    let copy = copy(deck, plan, name).filter(|copy| copy.marked || copy.may)?;
    let (card, at, plan) = (copy.card, Some(copy.ordinal), plan.clone());
    Some(match (copy.into, copy.marked) {
        (false, false) => plan.plus_out(card, at),
        (false, true) => plan.minus_out(card, at),
        (true, false) => plan.plus_in(card, at),
        (true, true) => plan.minus_in(card, at),
    })
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

/// A section as it is drawn: which, its name, its cards, and which the plan moves.
struct Section<'a> {
    word: &'static str,
    of: DeckSection,
    cards: &'a [CardId],
    marked: Vec<bool>,
}

/// The board, and what of it is on show.
struct Drawing<'a> {
    on: &'a Siding<'a>,
    /// The deck's groups, while they are out.
    groups: Option<DeckGroups>,
    main: Section<'a>,
    extra: Section<'a>,
    side: Section<'a>,
    /// Whether the deck has groups to show, and whether an Extra Deck card could be sided.
    offers: bool,
    sides_extra: bool,
    shows_extra: bool,
}

impl<'a> Drawing<'a> {
    fn of(on: &'a Siding<'a>) -> Self {
        let (deck, plan, groups) = (on.deck, &on.plan, on.groups.clone());
        let offers = !groups.groups.is_empty();
        let section = |section: DeckSection| {
            let cards = deck.section(section);
            let into = section == DeckSection::Side;
            let marked = if into {
                marks(cards, &plan.into, &plan.in_copies)
            } else {
                marks(cards, &plan.out, &plan.out_copies)
            };
            let word = SECTIONS.iter().find(|(s, _)| *s == section).map_or("", |(_, word)| word);
            Section { word, of: section, cards, marked }
        };
        // Only an Extra Deck card from the Side Deck can replace one sided out of the Extra Deck.
        let sides_extra = !deck.extra.is_empty() && deck.side.iter().any(|id| on.is_extra(*id));
        let settings = on.app.settings();
        Drawing {
            on,
            groups: (offers && settings.siding_groups).then_some(groups),
            main: section(DeckSection::Main),
            extra: section(DeckSection::Extra),
            side: section(DeckSection::Side),
            offers,
            sides_extra,
            shows_extra: sides_extra && settings.siding_extra,
        }
    }

    fn px(&self, dp: f32) -> i32 {
        self.on.kit.px(dp)
    }

    fn piece_gap(&self) -> f32 {
        if self.groups.is_some() { PIECE_GAP } else { 0.0 }
    }

    /// The Main Deck's layout, solved for a pane of so many dp, to eight of them.
    fn layout(&self, pane: (f32, f32)) -> PieceLayout {
        let eights = |dp: f32| (dp / 8.0).trunc() * 8.0;
        let none = DeckGroups::default();
        let (groups, how) = match &self.groups {
            Some(groups) => (groups, Some(arrangement(self.on.app))),
            None => (&none, None),
        };
        let pane = (eights(pane.0), eights(pane.1));
        let cards = self.main.cards;
        board_fit::main(cards, groups, how, pane, 1.0 / CARD_RATIO, self.piece_gap())
            .unwrap_or_else(|_| board_fit::plain(cards.len()))
    }

    /// The room over the Main Deck for its groups' names: a Label's line, in dp.
    fn tab(&self, layout: &PieceLayout) -> f32 {
        let line = self.on.kit.letters(tokens().types.label.line_height as f32);
        if self.groups.is_some() && layout.pieces() > 1 { line.max(15.0) } else { 0.0 }
    }

    /// The board's three switches: the groups, how they stand, and the Extra Deck.
    fn controls(&self) -> Node {
        let kit = self.on.kit;
        let mut items = Vec::new();
        if self.offers {
            let on = self.groups.is_some();
            let (tip, caption) = if on {
                ("Hide the groups: the plain deck", "Turn off")
            } else {
                ("The deck in its groups, as the builder shows it", "Turn on")
            };
            let press = Press::new(GROUPS).caption(caption).tip(tip, None);
            items.push(kit.toggle(on, "Groups", true).pressing(press));
            let now = on.then(|| arrangement(self.on.app));
            let tip = "As is keeps your order; Fitted fits the groups together as blocks; Separate gives each group \
                       its own rows";
            let words = GroupArrangement::ENTRIES.iter().enumerate().map(|(i, a)| {
                let chosen = now == Some(*a);
                let press = Press::new(format!("{ARRANGED}{i}")).tip(tip, None);
                kit.chosen_word(arranged_words(*a), chosen, chosen).pressing(press)
            });
            items.push(Node::row(0, Bias::CENTER, words.collect()));
        }
        if self.sides_extra {
            let on = self.shows_extra;
            let press = Press::new(EXTRA).caption(if on { "Turn off" } else { "Turn on" });
            let name = format!("Extra Deck {}", self.extra.cards.len());
            items.push(kit.toggle(on, &name, true).pressing(press));
        }
        let gap = self.px(8.0);
        Node::flow(gap, Along::Start, gap, items)
    }

    fn header(&self, title: &str, hint: &str, count: usize, after: Option<Node>) -> Node {
        self.headed(title, hint, count, 10.0, after)
    }

    fn headed(&self, title: &str, hint: &str, count: usize, gap: f32, after: Option<Node>) -> Node {
        let kit = self.on.kit;
        let hint = kit.words_line(&self.how(hint), true, TextAlign::Left);
        let mut row = vec![kit.label(title, false), kit.label(&count.to_string(), true), hint.weighted(1.0, false)];
        row.extend(after);
        Node::row(self.px(gap), Bias::CENTER, row)
    }

    /// The heading of a section `width` pixels wide on a page that scrolls: large letters have no room for the hint beside the
    /// title, where it lost its last words, so it stands under it.
    fn over(&self, title: &str, hint: &str, count: usize, width: i32) -> Node {
        let kit = self.on.kit;
        let line = kit.words_line(&self.how(hint), true, TextAlign::Left);
        let row = vec![kit.label(title, false), kit.label(&count.to_string(), true), line];
        let whole =
            measure(&Node::row(self.px(10.0), Bias::CENTER, row), Constraints::up_to(INFINITY, INFINITY)).bounds.width;
        if kit.text_scale <= 1.0 || whole <= width {
            return self.header(title, hint, count, None);
        }
        let row = vec![kit.label(title, false), kit.label(&count.to_string(), true)];
        let row = Node::row(self.px(10.0), Bias::CENTER, row);
        Node::column(0, Bias::START, vec![row, kit.words(&self.how(hint), false, true)])
    }

    /// What a press on a card does, in words: a finger's or a mouse's.
    fn how(&self, hint: &str) -> String {
        format!("{} {hint}", if self.on.app.builder.form.touch() { "tap" } else { "click" })
    }

    /// The heading of a Side Deck read down, `width` dp wide: a column of cards may be narrower than its heading, which then
    /// lost its count (B958).
    fn side_header(&self, width: f32) -> Node {
        let short = width < SIDE_HEADING * self.on.kit.text_scale;
        let (title, gap) = if short { ("Side", GAP) } else { ("Side Deck", 10.0) };
        self.headed(title, "to bring in", self.side.cards.len(), gap, None)
    }

    fn when(&self) -> &'static str {
        self.on.turn.words()
    }

    /// One copy, `width` pixels wide: marked where the plan moves it, and in its group's colour where it stands outside its
    /// pieces.
    fn copy(&self, section: &Section<'_>, place: usize, width: i32, grouped: bool) -> Node {
        let (kit, app) = (self.on.kit, self.on.app);
        let id = section.cards[place];
        let (into, marked) = (section.of == DeckSection::Side, section.marked[place]);
        let height = kotlin_round(width as f32 / CARD_RATIO);
        let name = format!("{CARD}{}:{place}", section.word);
        let colour = self.groups.as_ref().filter(|_| grouped).and_then(|groups| {
            let own = groups.group_of(id)?;
            let group = groups.groups.iter().find(|g| g.id == own)?;
            Some(markers::hue(markers::palette(&app.builder.prefs.group_palette), group.color))
        });
        let shown = Shown {
            dimmed: marked && !into,
            hovered: self.on.hovered == Some(&*name),
            corner: corner(app, id),
            marker: colour,
            ..Shown::default()
        };
        let mut over = vec![match app.builder.cards.by_id(id) {
            Some(card) => {
                let slot = Slot::Board(section.of, id.0, place);
                faces::face(kit, &app.faces, slot, card, width, height, shown)
            }
            None => unknown(kit, id, (width, height)),
        }];
        if let Some(known) = self.on.known.get(&id).filter(|_| !marked) {
            over.push(faces::noted(kit, known));
        }
        if marked {
            over.push(faces::footed(kit, if into { "In" } else { "Out" }, into, width));
        }
        let caption = match (marked, into) {
            (true, _) => "Take back",
            (false, true) => "Bring in",
            (false, false) => "Side out",
        };
        let mut chain = vec![Modifier::Width(width), Modifier::AspectRatio(CARD_RATIO)];
        if marked && into {
            chain.push(faces::lined(kit));
        }
        chain.push(Modifier::Named(name.clone()));
        chain.push(Modifier::Press(Press::new(name).caption(caption).with_menu()));
        Node::stack((Bias::START, Bias::START), over).outside(chain)
    }

    /// The Main Deck: each copy at its cell, whole gaps between its pieces, and the pieces outlined and named, `card` dp a
    /// card.
    fn main_grid(&self, layout: &PieceLayout, card: f32, tab: f32) -> Node {
        let kit = self.on.kit;
        let d = kit.density;
        let height = card / CARD_RATIO;
        let gap = self.piece_gap();
        let at = |p: usize| {
            let place = i32::try_from(p).unwrap_or(0);
            let (col, row) = (layout.col(place) as f32, layout.row(place) as f32);
            let x = (card + GAP) * col + gap * layout.shift_x[p] as f32;
            let y = tab + (height + GAP) * row + gap * layout.shift_y[p] as f32;
            (x * d, y * d)
        };
        let places: Vec<(f32, f32)> = (0..self.main.cards.len()).map(at).collect();
        let whole = |cells: i32, size: f32, span: i32| ((size + GAP) * cells as f32 - GAP + gap * span as f32).max(0.0);
        let size =
            (whole(layout.columns, card, layout.span_x()), tab + whole(layout.row_count(), height, layout.span_y()));
        let width = kit.px(card);
        let cells = (0..places.len()).map(|p| self.copy(&self.main, p, width, false)).collect();
        let corners = places.iter().map(|(x, y)| (kotlin_round(*x), kotlin_round(*y))).collect();
        let grid = Node::place(corners, cells)
            .with(Modifier::Width(kit.px(size.0)))
            .with(Modifier::Height(kit.px(size.1.max(0.0))));
        let Some(groups) = &self.groups else { return grid };
        let keying = groups::roles(self.main.cards, groups);
        let outlines = Outlines {
            keying: &keying,
            pieces: layout,
            at: &places,
            card_width: card * d,
            card_height: height * d,
            palette: markers::palette(&self.on.app.builder.prefs.group_palette),
            tab: Some(tab * d),
            frame: FRAME * d,
            role: &tokens().types.label,
            alone: None,
            seen: 1.0,
        };
        match markers::outlines(kit, &outlines) {
            Some(painter) => grid.with(Modifier::Draw(painter)),
            None => grid,
        }
    }

    /// A section's copies in order, `across` to a row, `width` pixels each.
    fn rows(&self, section: &Section<'_>, across: usize, width: i32) -> Node {
        let gap = self.px(GAP);
        let places: Vec<usize> = (0..section.cards.len()).collect();
        let row = |places: &[usize]| {
            Node::row(gap, Bias::START, places.iter().map(|p| self.copy(section, *p, width, true)).collect())
        };
        Node::column(gap, Bias::START, places.chunks(across.max(1)).map(row).collect())
    }

    /// Whether a card of a section on show, `width` dp wide, would stand as a square with neither a picture nor a name
    /// (B1888): each is asked, so that all their pictures are wanted.
    fn nameless(&self, main: f32, small: f32) -> bool {
        let extra = self.shows_extra.then_some((&self.extra, small));
        let mut found = false;
        for (section, width) in [Some((&self.main, main)), extra, Some((&self.side, small))].into_iter().flatten() {
            for (place, id) in section.cards.iter().enumerate() {
                let Some(card) = self.on.app.builder.cards.by_id(*id) else { continue };
                found |= self.on.app.faces.nameless(Slot::Board(section.of, id.0, place), card, width);
            }
        }
        found
    }

    /// A section by name, a row a card in the order it is first met: a press moves one more copy of it, and what is moved
    /// is said and can be taken back.
    fn names(&self, section: &Section<'_>) -> Node {
        let mut cards: Vec<(CardId, Vec<usize>)> = Vec::new();
        for (place, id) in section.cards.iter().enumerate() {
            match cards.iter_mut().find(|(card, _)| card == id) {
                Some((_, places)) => places.push(place),
                None => cards.push((*id, vec![place])),
            }
        }
        Node::column(0, Bias::START, cards.iter().map(|(id, places)| self.named(section, *id, places)).collect())
    }

    fn named(&self, section: &Section<'_>, id: CardId, places: &[usize]) -> Node {
        let (kit, into) = (self.on.kit, section.of == DeckSection::Side);
        let name = self.on.app.builder.cards.by_id(id).map_or_else(|| format!("#{}", id.0), |c| c.name.clone());
        let press =
            |place: usize, caption: &str| Press::new(format!("{CARD}{}:{place}", section.word)).caption(caption);
        let moved: Vec<usize> = places.iter().copied().filter(|p| section.marked[*p]).collect();
        let next = places.iter().copied().find(|p| !section.marked[*p]);
        let mut words = vec![kit.nu_text(&name, Role::Text, kit.colors.ink, None, TextAlign::Left)];
        words.extend(self.on.known.get(&id).filter(|_| moved.is_empty()).map(|known| kit.label(known, true)));
        let gap = self.px(8.0);
        let mut counts = vec![kit.label(&format!("\u{d7}{}", places.len()), true)];
        if !moved.is_empty() {
            counts.push(kit.label(&format!("{} {}", moved.len(), if into { "in" } else { "out" }), false));
        }
        let back = moved
            .last()
            .map(|at| kit.action("Take back", ActionStyle::default()).pressing(press(*at, "Take back").with_menu()));
        // Large letters have no room for them beside a long name, so they stand under it.
        let under = kit.text_scale > 1.0 && back.is_some();
        let mut row = vec![Node::column(0, Bias::START, words).weighted(1.0, true)];
        if !under {
            row.append(&mut counts);
        }
        let mut chain = vec![Modifier::HeightIn(self.px(ROW), INFINITY)];
        if let Some(next) = next {
            chain.push(Modifier::Press(press(next, if into { "Bring in" } else { "Side out" }).with_menu()));
        }
        chain.push(Modifier::Padding(0, self.px(GAP), 0, self.px(GAP)));
        let row = Node::row(gap, Bias::CENTER, row);
        if under {
            counts.extend(back);
            let row = row.outside(chain).with(Modifier::FillMaxWidth);
            return Node::column(0, Bias::START, vec![row, Node::row(gap, Bias::CENTER, counts)]);
        }
        let row = row.outside(chain).weighted(1.0, true);
        Node::row(gap, Bias::CENTER, std::iter::once(row).chain(back).collect()).with(Modifier::FillMaxWidth)
    }

    /// The Side Deck read down, column by column, beside the Main Deck.
    fn side_columns(&self, down: usize, width: i32) -> Node {
        let gap = self.px(GAP);
        let places: Vec<usize> = (0..self.side.cards.len()).collect();
        let column = |places: &[usize]| {
            Node::column(gap, Bias::START, places.iter().map(|p| self.copy(&self.side, *p, width, true)).collect())
        };
        Node::row(gap, Bias::START, places.chunks(down.max(1)).map(column).collect())
    }
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// The board fitted whole to `room` pixels, the Side Deck beside the Main Deck.
pub(super) fn fitted(on: &Siding<'_>, room: (i32, i32)) -> Node {
    let b = Drawing::of(on);
    // A tablet's heading has no room for the switches, which wrapped out of its one line: they stand over the board.
    if (room.0 as f32) < on.kit.density * SWITCHES * on.kit.text_scale {
        let controls = b.controls();
        let taken = measure(&controls, Constraints::up_to(room.0, INFINITY)).bounds.height;
        let under = beside(on, &b, (room.0, (room.1 - taken).max(0)), None);
        return Node::column(0, Bias::START, vec![controls, under]);
    }
    beside(on, &b, room, Some(b.controls()))
}

/// The Main Deck and the Side Deck beside it, `switches` in the heading.
fn beside(on: &Siding<'_>, b: &Drawing<'_>, room: (i32, i32), switches: Option<Node>) -> Node {
    let kit = on.kit;
    let room = (room.0 as f32 / kit.density, room.1 as f32 / kit.density);
    let extra = if b.shows_extra { count(b.extra.cards.len()) } else { 0 };
    let plain = Board {
        room,
        columns: board_fit::MAIN_COLUMNS,
        main_rows: board_fit::rows_of(count(b.main.cards.len()), board_fit::MAIN_COLUMNS).max(1),
        extra,
        side: count(b.side.cards.len()),
        gap: GAP,
        section_gap: SECTION_GAP,
        header: HEADER,
        ratio: CARD_RATIO,
        max_card: MOST,
        span: (0, 0),
        piece_gap: 0.0,
        tab: 0.0,
    };
    // The pane the Main Deck has, from the plain board's fit: what a Fitted layout is solved for.
    let beside = board_fit::fit(&plain);
    let pane = (
        (room.0 - SECTION_GAP - beside.side_columns as f32 * (beside.card + GAP)).max(1.0),
        (room.1 - HEADER).max(1.0),
    );
    let layout = b.layout(pane);
    let tab = b.tab(&layout);
    let fit: Fit = board_fit::fit(&Board {
        columns: layout.columns,
        main_rows: layout.row_count(),
        span: (layout.span_x(), layout.span_y()),
        piece_gap: b.piece_gap(),
        tab,
        ..plain
    });
    // A heading takes what the Side Deck beside it leaves, or on an upright tablet it pushes the Side Deck out.
    let side_wide = (fit.card + GAP) * fit.side_columns as f32 - GAP;
    let headed = |header: Node, under: Node, most: i32| {
        let header = header.outside(vec![Modifier::WidthIn(0, most), Modifier::Height(kit.px(HEADER))]);
        Node::column(0, Bias::START, vec![header, under])
    };
    let most = kit.px((room.0 - SECTION_GAP - side_wide).max(0.0));
    let hint = format!("to side out, {}", b.when());
    let main = b.header("Main Deck", &hint, b.main.cards.len(), switches);
    let mut left = vec![headed(main, b.main_grid(&layout, fit.card, tab), most)];
    let card = kit.px(fit.card);
    if b.shows_extra {
        let extra = b.header("Extra Deck", "to side out", b.extra.cards.len(), None);
        let under = b.rows(&b.extra, usize::try_from(layout.columns).unwrap_or(1), card);
        left.push(headed(extra, under, most));
    }
    let side = b.side_header(side_wide);
    let under = if b.side.cards.is_empty() {
        kit.words("Empty", false, true)
    } else {
        b.side_columns(usize::try_from(fit.rows()).unwrap_or(1), card)
    };
    let gap = kit.px(SECTION_GAP);
    Node::row(gap, Bias::START, vec![Node::column(gap, Bias::START, left), headed(side, under, INFINITY)])
}

/// The board's sections one under another, `width` pixels wide, as tall as they come.
pub(super) fn stacked(on: &Siding<'_>, width: i32) -> Node {
    let mut b = Drawing::of(on);
    let kit = on.kit;
    let room = width as f32 / kit.density;
    // A pane of the screen's shape for a Fitted layout to be solved for; the width is what binds.
    let layout = b.layout((room, room * 0.62));
    let tab = b.tab(&layout);
    let columns = layout.columns as f32;
    let main = (room - GAP * (columns - 1.0) - b.piece_gap() * layout.span_x() as f32) / columns;
    let main = main.min(STACKED_MOST);
    // Fifteen across is the desk's; on a phone that is a card no finger can press.
    let narrow = room < NARROW;
    let across = if narrow { 10 } else { 15 };
    let small = kit.px(((room - GAP * (across - 1) as f32) / across as f32).min(main));
    let by_name = b.nameless(main, small as f32 / kit.density);
    // Rows of names have no groups to stand in.
    b.offers &= !by_name;
    let rows = |section: &Section<'_>| if by_name { b.names(section) } else { b.rows(section, across, small) };
    let hint = format!("to side out, {}", b.when());
    let mut parts: Vec<Node> = by_name.then(|| kit.words(BY_NAME, false, true)).into_iter().collect();
    if narrow {
        parts.push(b.over("Main Deck", &hint, b.main.cards.len(), width));
        parts.push(b.controls());
    } else {
        parts.push(b.header("Main Deck", &hint, b.main.cards.len(), Some(b.controls())));
    }
    parts.push(if by_name { b.names(&b.main) } else { b.main_grid(&layout, main, tab) });
    if b.shows_extra {
        parts.push(b.over("Extra Deck", "to side out", b.extra.cards.len(), width));
        parts.push(rows(&b.extra));
    }
    parts.push(b.over("Side Deck", &format!("to bring in, {}", b.when()), b.side.cards.len(), width));
    if b.side.cards.is_empty() {
        parts.push(kit.words("The Side Deck is empty.", false, true));
        if on.to_builder {
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            let way = kit.action("Open in the builder", goes).pressing(Press::new(BUILDER));
            parts.push(way.outside(vec![kit.flush_start()]));
        }
    }
    parts.push(rows(&b.side));
    Node::column(kit.px(10.0), Bias::START, parts).with(Modifier::FillMaxWidth)
}
