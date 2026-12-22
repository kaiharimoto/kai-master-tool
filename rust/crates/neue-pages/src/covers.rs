//! Picking a deck's covers (`DecksPage.kt`'s `CoverPicker`): every card in the deck once, the Main Deck's first; a press puts
//! one on the cover or takes it off, numbered in the order it will stand. A fourth lets go of the first.

use neue_core::library::deck_library::deck_covers;
use neue_core::model::card::CardId;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_store::decks::StoredDeck;

use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::library;
use crate::shell::{After, App, Dialog};

/// The grid's scrolling box, a card in it by its passcode, and the two actions.
const GRID: &str = "scroll:dialog:covers";
const PICK: &str = "covers:pick:";
const CLEAR: &str = "covers:clear";
const DONE: &str = "covers:done";

/// The grid's height, the least a card is wide, what stands between them and what is left at its end, in dp.
const TALL: f32 = 460.0;
const LEAST: f32 = 96.0;
const BETWEEN: f32 = 8.0;
const END: f32 = 12.0;

/// The dialog, on one deck.
pub struct Covers {
    id: String,
    name: String,
    /// Every card of the deck, once.
    cards: Vec<CardId>,
}

impl Covers {
    /// The covers of `stored`.
    pub fn of(stored: &StoredDeck) -> Self {
        let deck = &stored.entry.deck;
        let mut cards: Vec<CardId> = Vec::new();
        for id in deck.main.iter().chain(&deck.extra).chain(&deck.side) {
            if !cards.contains(id) {
                cards.push(*id);
            }
        }
        Covers { id: stored.entry.id.clone(), name: stored.entry.name.clone(), cards }
    }

    fn cell(&self, kit: &Kit, app: &App, id: CardId, (wide, high): (i32, i32)) -> Node {
        let order = library::covers(app, &self.id).iter().position(|c| *c == id.0);
        let press = Press::new(format!("{PICK}{}", id.0));
        let press = press.caption(if order.is_some() { "Take off" } else { "Cover" });
        let shown = Shown { selected: order.is_some(), copies: order.map_or(0, |at| at + 1), ..Shown::default() };
        let face = app.builder.cards.by_id(id);
        let face = face.map(|card| faces::face(kit, &app.faces, Slot::Picker(id.0), card, wide, high, shown));
        Node::stack((Bias::START, Bias::START), face.into_iter().collect()).outside(vec![
            Modifier::Width(wide),
            Modifier::Height(high),
            Modifier::Press(press),
        ])
    }
}

/// How wide each column of `room` pixels is: as many as fit at their least, the pixels left over to the first of them
/// (`GridCells.Adaptive`).
fn columns(room: i32, least: i32, between: i32) -> Vec<i32> {
    let n = ((room + between) / (least + between)).max(1);
    let cells = room - between * (n - 1);
    (0..n).map(|i| cells / n + i32::from(i < cells % n)).collect()
}

impl Dialog for Covers {
    fn title(&self, _: &App) -> String {
        format!("Covers for \u{201c}{}\u{201d}", self.name)
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "Pick up to three, in the order they should stand. With none, the deck shows its most-played card.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        880.0
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let between = kit.px(BETWEEN);
        let wide = columns(room - kit.px(END), kit.px(LEAST), between);
        let row = |cards: &[CardId]| {
            let cells = cards
                .iter()
                .zip(&wide)
                .map(|(id, w)| self.cell(kit, app, *id, (*w, kotlin_round(*w as f32 / CARD_RATIO))));
            Node::row(between, Bias::START, cells.collect())
        };
        let rows = self.cards.chunks(wide.len()).map(row).collect();
        let grid = Node::column(between, Bias::START, rows).with(Modifier::FillMaxWidth);
        let grid = grid.outside(vec![
            Modifier::HeightIn(0, kit.px(TALL)),
            Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(GRID)),
        ]);
        let held = Node::stack((Bias::START, Bias::START), vec![grid.named(GRID)]);
        Some(held.with(Modifier::FillMaxWidth).with(Modifier::Height(kit.px(TALL))))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let none = library::covers(app, &self.id).is_empty();
        let clear = Press::new(CLEAR).unless(none, Some("No covers picked"));
        let done = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Clear", ActionStyle { disabled: none, ..ActionStyle::default() }).pressing(clear),
            kit.action("Done", done).pressing(Press::new(DONE)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name.strip_prefix(PICK).and_then(|id| id.parse().ok()) {
            Some(id) => {
                let next = deck_covers::toggle(library::covers(app, &self.id), id);
                library::set_covers(app, &self.id, Some(next));
            }
            None if name == CLEAR => library::set_covers(app, &self.id, None),
            None if name == DONE => {
                app.scrolls.remove(GRID);
                return After::Closes;
            }
            None => {}
        }
        After::Stays
    }
}

#[cfg(test)]
mod tests {
    use super::columns;

    #[test]
    fn as_many_columns_as_fit_and_the_pixels_left_over_to_the_first() {
        assert_eq!(columns(868, 96, 8), [102, 102, 102, 102, 101, 101, 101, 101]);
        assert_eq!(columns(95, 96, 8), [95], "never none");
        assert_eq!(columns(200, 96, 8), [96, 96]);
        assert_eq!(columns(199, 96, 8), [199]);
    }
}
