//! `FittedGuideDeck.kt`: the live deck as the builder lays it out, its groups in pieces with their outlines and tabs. The
//! guide owns neither the list nor its order, and nothing here is kept in it.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::report::book::ink::{Area, Drawing, Op};
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::group_marks;
use neue_core::layout::group_bands::{self, BandInput, BandLayout};
use neue_core::layout::group_pieces::{self, PieceLayout};
use neue_core::layout::group_rows::{self, RowInput};
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckSection};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::tokens::tokens;

use super::drawing::{self, Look, Pictures};
use crate::builder::CARD_RATIO;
use crate::groups::{self, Keying};
use crate::markers::{self, Outlines};
use crate::pages::board;

/// How tall the three sections of an overview stand at the most, in dp.
const LIMIT: f32 = 460.0;

/// A deck and its groups, as they are now.
#[derive(Clone)]
pub struct FittedDeck {
    /// The deck.
    pub deck: Deck,
    /// Its groups.
    pub groups: DeckGroups,
    /// The Main Deck's bands as the builder shows them, when it shows these.
    pub shown: Option<BandLayout>,
    /// Those worked out, by whether they are a phone's: a width changes how large the cards are and not where they stand.
    pub solved: RefCell<Vec<(bool, Option<BandLayout>)>>,
}

/// A section laid out: its cards, and what its outlines are drawn from.
#[derive(Debug)]
pub struct Grid {
    section: DeckSection,
    keying: Keying,
    pieces: PieceLayout,
    drawing: Rc<Drawing>,
    /// What of its height is no card's.
    fixed: f32,
    at: Vec<(f32, f32)>,
    card: (f32, f32),
}

/// How many cards the builder lays across a section (`columnsOf`).
fn columns_of(section: DeckSection) -> i32 {
    if section == DeckSection::Main { 10 } else { 15 }
}

impl FittedDeck {
    /// Whether a card of the deck is in a group: names left behind by cards that have gone change nothing.
    pub fn has_groups(&self) -> bool {
        let all = DeckSection::ENTRIES.iter().flat_map(|s| self.deck.section(*s));
        all.into_iter().any(|id| self.groups.group_of(*id).is_some())
    }

    /// The sections in `width` dp. In an overview the three are made smaller together, rather than laid in other rows.
    pub fn grids(&self, width: f32, overview: bool, name: &dyn Fn(CardId) -> Option<String>) -> Vec<Grid> {
        if !overview {
            return self.arrange(width, false, name);
        }
        let available = width.min(560.0);
        let grids = self.arrange(available, true, name);
        let height: f32 = grids.iter().map(|g| g.drawing.height).sum();
        if height <= LIMIT {
            return grids;
        }
        let fixed: f32 = grids.iter().map(|g| g.fixed).sum();
        let fit = available * (LIMIT - fixed) / (height - fixed);
        self.arrange(fit.clamp(available.min(200.0), available), true, name)
    }

    fn bands(&self, ids: &[i32], keying: &Keying, phone: bool, columns: i32) -> Option<BandLayout> {
        if let Some(shown) = self.shown.as_ref().filter(|s| !phone || s.columns <= columns) {
            return Some(shown.clone());
        }
        // The Main Deck's alone, which has one number of columns on a phone and one on a desk.
        if let Some((_, solved)) = self.solved.borrow().iter().find(|(of, _)| *of == phone) {
            return solved.clone();
        }
        let solved = self.solve(ids, keying, phone, columns);
        self.solved.borrow_mut().push((phone, solved.clone()));
        solved
    }

    fn solve(&self, ids: &[i32], keying: &Keying, phone: bool, columns: i32) -> Option<BandLayout> {
        let order = keying.order();
        let pane = if phone { (360.0, 640.0) } else { (1600.0, 900.0) };
        let others = [&self.deck.extra, &self.deck.side].iter().filter(|s| !s.is_empty()).count() as i32;
        let sets: Vec<i32> = self.groups.fitted.iter().map(|id| id.0).collect();
        let widths = phone.then_some(columns..=columns);
        let input = BandInput {
            other_rows: others,
            widths: widths.clone(),
            gap_x: 12.0,
            gap_y: 24.0,
            set_order: &sets,
            ..BandInput::new(ids, &keying.of_cell, &order, pane)
        };
        group_bands::layout(&input, None).or_else(|| {
            let input = RowInput {
                other_rows: others,
                widths,
                gap_y: 24.0,
                set_order: &sets,
                ..RowInput::new(ids, &keying.of_cell, &order, pane)
            };
            (phone || !sets.is_empty()).then(|| group_rows::layout(&input).ok().flatten()).flatten()
        })
    }

    fn arrange(&self, width: f32, overview: bool, name: &dyn Fn(CardId) -> Option<String>) -> Vec<Grid> {
        let sections = DeckSection::ENTRIES.iter().filter(|s| !self.deck.section(**s).is_empty());
        sections.map(|section| self.section(*section, width, overview, name)).collect()
    }

    fn section(
        &self,
        section: DeckSection,
        width: f32,
        overview: bool,
        name: &dyn Fn(CardId) -> Option<String>,
    ) -> Grid {
        let ids = self.deck.section(section);
        let keying = groups::roles(ids, &self.groups);
        let grouped = !keying.is_empty();
        // The builder's phone overview keeps a desk's columns; only its larger grid scrolls.
        let phone = !overview && width < 480.0;
        let columns = if phone { 6 } else { columns_of(section) };
        let codes: Vec<i32> = ids.iter().map(|id| id.0).collect();
        let fitted =
            (section == DeckSection::Main && grouped).then(|| self.bands(&codes, &keying, phone, columns)).flatten();
        let pieces = fitted.map_or_else(|| group_pieces::of(&keying.of_cell, columns), |bands| bands.pieces());
        // A tab stands over each group, and the outside edges stay inside the column.
        let (pad, top) = if grouped { (4.0, 24.0) } else { (0.0, 0.0) };
        let gap = (width / columns as f32 * 0.24).min(width * 0.4 / pieces.span_x().max(1) as f32);
        let wide = (width - 2.0 * pad - gap * pieces.span_x() as f32) / pieces.columns as f32;
        let high = wide / CARD_RATIO;
        let fixed = top + pieces.span_y() as f32 * 24.0 + pad;
        let height = fixed + pieces.row_count() as f32 * high;
        let (mut ops, mut at) = (Vec::new(), Vec::new());
        for (i, id) in ids.iter().enumerate() {
            let place = i as i32;
            let x = pad + pieces.col(place) as f32 * wide + pieces.shift_x[i] as f32 * gap;
            let y = top + pieces.row(place) as f32 * high + pieces.shift_y[i] as f32 * 24.0;
            let area = Area::new(x, y, wide, high);
            let card = name(*id);
            ops.push(Op::Card { name: card.clone().unwrap_or_else(|| format!("#{}", id.0)), area });
            ops.extend(card.map(|card| Op::Tag { tag: format!("card:{card}"), area }));
            at.push((x, y));
        }
        let drawing = Rc::new(Drawing { width, height, ops });
        Grid { section, keying, pieces, drawing, fixed, at, card: (wide, high) }
    }

    /// The deck in words where its cards cannot be read: a line for each group of a section, and one for what is in none.
    pub fn in_words(&self, grids: &[Grid], look: Look<'_>) -> Vec<String> {
        if grids.iter().filter(|grid| !drawing::nameless(look, &grid.drawing, 1.0).is_empty()).count() == 0 {
            return Vec::new();
        }
        let mut lines = vec![board::BY_NAME.to_string()];
        for grid in grids {
            let names = grid.drawing.ops.iter().filter_map(|op| match op {
                Op::Card { name, .. } => Some(name),
                _ => None,
            });
            let cards: Vec<(Option<&str>, &String)> =
                self.deck.section(grid.section).iter().map(|id| self.groups.group_of(*id)).zip(names).collect();
            let groups = self.groups.ordered().into_iter().map(|group| (Some(group.id.as_str()), group.name.as_str()));
            for (id, called) in groups.chain([(None, "")]) {
                let mut held: Vec<(String, usize)> = Vec::new();
                for (_, name) in cards.iter().filter(|(of, _)| *of == id) {
                    match held.iter_mut().find(|(other, _)| other == *name) {
                        Some((_, n)) => *n += 1,
                        None => held.push(((*name).clone(), 1)),
                    }
                }
                if !held.is_empty() {
                    let of = if called.is_empty() { String::new() } else { format!(" \u{b7} {called}") };
                    let held = drawing::in_words(&held);
                    lines.push(format!("{} Deck{of}: {held}", grid.section.display_name()));
                }
            }
        }
        lines
    }

    /// The groups' names on their tabs: in an overview one over a single card is its mark.
    fn named(&self, grid: &Grid, overview: bool) -> Keying {
        let mut keying = grid.keying.clone();
        if !overview {
            return keying;
        }
        let ordered: Vec<_> = self.groups.ordered().into_iter().cloned().collect();
        let marks = group_marks::marks(&ordered);
        for key in keying.keys.iter_mut().filter(|key| key.label.encode_utf16().count() > 3) {
            let edge = grid.pieces.label_edge(&grid.keying.of_cell, &key.id, f32::MAX);
            let mark = marks.iter().find(|(id, _)| *id == key.id).map(|(_, mark)| mark);
            if let Some(mark) = mark.filter(|m| edge.is_some_and(|e| e.cells == 1) && !m.is_empty()) {
                key.label.clone_from(mark);
            }
        }
        keying
    }
}

fn gaps(overview: bool) -> (f32, f32) {
    if overview { (8.0, 4.0) } else { (24.0, 8.0) }
}

/// `FittedDeckView`: each section under its name and count, its cards over their groups' outlines. A card's place to touch
/// is `row`'s.
pub fn view(
    (deck, grids): (&FittedDeck, &[Grid]),
    look: Look<'_>,
    pictures: &Pictures,
    row: &str,
    (palette, overview): (&str, bool),
) -> Node {
    let kit = look.kit;
    let (between, under) = gaps(overview);
    let mut column = Vec::new();
    for grid in grids {
        let head = vec![
            kit.label(&format!("{} Deck", grid.section.display_name()), false),
            kit.label(&grid.at.len().to_string(), false),
        ];
        let head = Node::row_along(0, Along::Between, Bias::START, head).with(Modifier::FillMaxWidth);
        let mut cards = vec![pictures.view(look, &grid.drawing, 1.0, Some(row), None)];
        let keying = deck.named(grid, overview);
        let at: Vec<(f32, f32)> = grid.at.iter().map(|(x, y)| (x * kit.density, y * kit.density)).collect();
        let wide = grid.card.0 * kit.density;
        let outlines = Outlines {
            keying: &keying,
            pieces: &grid.pieces,
            at: &at,
            card_width: wide,
            card_height: grid.card.1 * kit.density,
            palette: markers::palette(palette),
            tab: Some(18.0 * kit.density),
            frame: wide * 0.035,
            role: &tokens().types.label,
            alone: None,
            seen: 1.0,
        };
        if let Some(painter) = markers::outlines(kit, &outlines) {
            let size = [Modifier::Width(kit.px(grid.drawing.width)), Modifier::Height(kit.px(grid.drawing.height))];
            cards.insert(0, Node::space().outside(size.into_iter().chain([Modifier::Draw(painter)]).collect()));
        }
        let cards = Node::stack((Bias::START, Bias::START), cards);
        column.push(Node::column(kit.px(under), Bias::START, vec![head, cards]));
    }
    let wide = grids.first().map_or(0.0, |g| g.drawing.width);
    Node::column(kit.px(between), Bias::START, column).outside(vec![Modifier::Width(kit.px(wide))])
}

#[cfg(test)]
mod tests {
    use neue_core::deck::deck_groups::DeckGroup;

    use super::*;

    /// A Main Deck of groups of `sizes`, three copies of a card at the most, and what is left in none.
    fn deck(sizes: &[(&str, i32)], loose: i32) -> FittedDeck {
        let (mut main, mut groups, mut assignments) = (Vec::new(), Vec::new(), Vec::new());
        let mut next = 900_000_001;
        let mut fill = |count: i32, id: Option<&str>, main: &mut Vec<CardId>| {
            for i in 0..count {
                if i % 3 == 0 {
                    next += 1;
                    assignments.extend(id.map(|id| (CardId(next), id.to_string())));
                }
                main.push(CardId(next));
            }
        };
        for (order, (name, count)) in sizes.iter().enumerate() {
            fill(*count, Some(name), &mut main);
            let order = i32::try_from(order).expect("few");
            groups.push(DeckGroup { id: (*name).into(), name: format!("{name} cards"), color: order, order });
        }
        fill(loose, None, &mut main);
        let deck = Deck { main, ..Deck::default() };
        FittedDeck {
            deck,
            groups: DeckGroups { groups, assignments, fitted: Vec::new() },
            shown: None,
            solved: RefCell::default(),
        }
    }

    fn laid(deck: &FittedDeck, width: f32) -> Grid {
        deck.grids(width, false, &|id| Some(format!("Made-up {}", id.0))).remove(0)
    }

    /// A group too large for a band stands on a phone in rows of its own.
    #[test]
    fn a_deck_no_bands_fit_is_laid_in_rows_of_its_groups_on_a_phone() {
        let deck = deck(&[("Openers", 43), ("Closers", 9)], 0);
        let pieces = laid(&deck, 400.0).pieces;
        assert_eq!((pieces.columns, pieces.col(42), pieces.col(43)), (6, 0, 0));
    }

    /// What is worked out for a phone's width is not taken for a desk's, nor a desk's for a phone's.
    #[test]
    fn a_deck_laid_at_one_width_after_another_stands_as_it_does_at_each_alone() {
        let made = || deck(&[("Openers", 14), ("Closers", 9), ("Middles", 7)], 10);
        let pieces = |deck: &FittedDeck, width: f32| format!("{:?}", laid(deck, width).pieces);
        let alone = [400.0, 900.0].map(|width| pieces(&made(), width));
        assert_ne!(alone[0], alone[1]);
        for order in [[0, 1], [1, 0]] {
            let one = made();
            for at in order {
                assert_eq!(pieces(&one, [400.0, 900.0][at]), alone[at]);
            }
        }
    }

    /// In an overview a group's name stands whole over two cards, and as its mark over one.
    #[test]
    fn only_a_tab_over_one_card_is_a_mark() {
        let deck = deck(&[("Openers", 6), ("Closers", 1)], 12);
        let names = |overview: bool| {
            let grid = deck.grids(520.0, overview, &|id| Some(format!("Made-up {}", id.0))).remove(0);
            deck.named(&grid, overview).keys.into_iter().map(|key| key.label).collect::<Vec<_>>()
        };
        assert_eq!(names(false), ["Openers cards", "Closers cards"]);
        let short = names(true);
        assert_eq!(short[0], "Openers cards");
        assert!(short[1].encode_utf16().count() <= 3 && !short[1].is_empty(), "{short:?}");
    }
}
