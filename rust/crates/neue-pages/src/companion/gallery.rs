//! `CompanionCards.kt`, `CompanionDeck.kt` and `CompanionCardsFace.kt`: the deck chosen, its cards once each and a search
//! of every card, and one card alone, its face with its foil or its English words, for the other player to read.

use neue_core::companion::cards;
use neue_core::companion::session::CompanionSession;
use neue_core::deck::untitled::UNTITLED;
use neue_core::kotlin;
use neue_core::model::card::Card;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::text::Caret;
use skia_safe::textlayout::TextAlign;

use super::{Companion, Decks, Field, Place, at_least, dialogs, line, over, says, span};
use crate::builder::{BuilderState, CARD_RATIO};
use crate::faces::{self, Faces, Shown, Slot};
use crate::foil;

const PLAIN: ActionStyle = ActionStyle { primary: false, toggled: None, opens: false, goes: false, disabled: false };

/// A card's tap in the grid: this and its passcode.
pub const CARD: &str = "c:card:";

/// The narrowest a grid's card is, in dp (`GridCells.Adaptive(96.dp)`).
const LEAST: f32 = 96.0;

/// How much of the room a foiled face takes, so it may turn inside it.
const FOILED: f32 = 0.94;

/// The Cards page: the deck's bar and what is wrong with it, then the gallery, or the card being read alone.
pub(super) fn cards_page(
    kit: &Kit,
    companion: &Companion,
    session: &CompanionSession,
    builder: &BuilderState,
    faces: &Faces,
    (width, height): (i32, i32),
) -> Node {
    let room = (width, (height - companion.ime).max(0));
    let reading = companion.reading.and_then(|id| builder.cards.by_id(id));
    let mut parts = Vec::new();
    if reading.is_none() {
        parts.push(bar(kit, companion, session, builder));
        let trouble = match &companion.decks {
            Decks::Failed => Some("Could not open saved decks."),
            Decks::Open(_) if companion.deck(builder).is_none() => {
                Some("This deck is no longer saved. Choose a deck or search all cards.")
            }
            _ => None,
        };
        if let Some(trouble) = trouble {
            let margin = kit.px(margin(builder));
            parts.push(kit.words(trouble, false, true).outside(vec![Modifier::Padding(margin, 0, margin, 0)]));
        }
    }
    // The whole catalogue never flashes while a saved deck is still being read.
    if session.saved_deck_id.is_none() || companion.decks != Decks::Opening || reading.is_some() {
        let taken: i32 = parts.iter().map(|part| measure(part, Constraints::up_to(room.0, room.1)).bounds.height).sum();
        let left = (room.0, (room.1 - taken).max(0));
        parts.push(match reading {
            Some(card) => face(kit, companion, card, faces, left),
            None => gallery(kit, companion, builder, faces, left).weighted(1.0, true),
        });
    }
    let under = Node::column(0, Bias::START, parts)
        .with(Modifier::FillMaxSize)
        .outside(vec![Modifier::FillMaxSize, Modifier::Padding(0, 0, 0, companion.ime)]);
    let choosing = companion.choosing && reading.is_none();
    over(under, choosing.then(|| dialogs::chooser(kit, companion, session, builder, (width, height))))
}

/// The margins either side: a phone's or a tablet's, in dp.
fn margin(builder: &BuilderState) -> f32 {
    if builder.form.phone() { 16.0 } else { 24.0 }
}

/// Back, the deck on show and the chooser.
fn bar(kit: &Kit, companion: &Companion, session: &CompanionSession, builder: &BuilderState) -> Node {
    let or = |name: &str, other: &str| if kotlin::is_blank(name) { other.to_string() } else { name.to_string() };
    let name = match session.saved_deck_id.as_deref() {
        None => or(&builder.name, "Builder"),
        Some(id) => match companion.decks.entries().iter().find(|entry| entry.id == id) {
            Some(entry) => or(&entry.name, UNTITLED),
            None if companion.decks == Decks::Opening => "Opening deck\u{2026}".to_string(),
            None => "All cards".to_string(),
        },
    };
    let edge = kit.px(margin(builder));
    Node::row(
        0,
        Bias::CENTER,
        vec![
            kit.action("Back", PLAIN).named("c:home").outside(vec![kit.flush_start()]),
            line(kit, &name, true, false, TextAlign::Left).weighted(1.0, true),
            kit.action("Deck", ActionStyle { opens: true, ..PLAIN }).named("c:deck"),
        ],
    )
    .outside(vec![Modifier::FillMaxWidth, at_least(kit.px(48.0)), Modifier::Padding(edge, 0, edge, 0)])
}

/// The search over the grid of cards, in `room` pixels (`CompanionCards`).
fn gallery(kit: &Kit, companion: &Companion, builder: &BuilderState, faces: &Faces, room: (i32, i32)) -> Node {
    let px = |dp: f32| kit.px(dp);
    let edge = px(margin(builder));
    let typing = companion.field == Some(Field::Search);
    let search = kit
        .field_typed(
            &companion.query,
            None,
            "Search all cards by name or number",
            typing.then(|| Caret::at(companion.caret)),
            companion.composing.filter(|_| typing),
        )
        .named(Field::Search.name())
        .weighted(1.0, true);
    let mut row = vec![search];
    if !companion.query.is_empty() {
        row.push(kit.action("Clear", PLAIN).named("c:clear-search"));
    }
    let mut parts = vec![Node::row(0, Bias::CENTER, row).with(Modifier::FillMaxWidth)];
    let update = || kit.action("Update cards", PLAIN).named("c:update-cards");
    let page = |parts: Vec<Node>| {
        Node::column(0, Bias::START, parts).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::FillMaxHeight,
            Modifier::Padding(edge, 0, edge, 0),
        ])
    };
    if builder.cards.size() == 0 {
        parts.push(kit.words("Loading the English card catalog.", false, false).outside(vec![Modifier::Padding(
            0,
            px(24.0),
            0,
            0,
        )]));
        parts.push(update());
        return page(parts);
    }
    let (cards, missing) = companion.shown(builder);
    let searching = !companion.needle().is_empty();
    let source = if !searching && companion.deck(builder).is_some() { "In this deck" } else { "All cards" };
    let label = match &cards {
        None => "Searching all cards\u{2026}".to_string(),
        Some(cards) if searching && cards.is_empty() => "No cards found".to_string(),
        Some(cards) => format!("{source} \u{b7} {}", cards.len()),
    };
    parts.push(kit.label(&label, false).outside(vec![Modifier::Padding(0, px(8.0), 0, px(16.0))]));
    if !searching && missing > 0 {
        parts.push(kit.words(
            &if missing == 1 {
                "One card is missing from this catalog.".to_string()
            } else {
                format!("{missing} cards are missing from this catalog.")
            },
            false,
            false,
        ));
        parts.push(update());
    }
    let Some(cards) = cards.filter(|cards| !cards.is_empty()) else {
        if companion.found.is_some() && searching && companion.search_at.is_none() {
            parts.push(kit.words("Try part of the English name or the card number.", false, false));
        }
        if !searching && missing == 0 {
            parts.push(kit.words("This deck is empty. Search all cards above.", false, false));
        }
        return page(parts);
    };
    let wide = (room.0 - 2 * edge).max(0);
    let taken: i32 = parts.iter().map(|part| measure(part, Constraints::up_to(wide, room.1)).bounds.height).sum();
    let gap = px(if builder.form.phone() { 8.0 } else { 16.0 });
    let left = (wide, (room.1 - taken).max(0));
    parts.push(grid(kit, companion, faces, &cards, left, gap).weighted(1.0, true));
    page(parts)
}

/// How wide each of a row's cells is: as many as fit at the least width, the pixels over given to the first
/// (`GridCells.Adaptive`).
fn cells(width: i32, least: i32, gap: i32) -> Vec<i32> {
    let across = ((width + gap) / (least + gap).max(1)).max(1);
    let free = (width - gap * (across - 1)).max(0);
    (0..across).map(|i| free / across + i32::from(i < free % across)).collect()
}

/// The grid of cards in `room` pixels, as much of it as is in view (`LazyVerticalGrid`): each card over its name.
fn grid(kit: &Kit, companion: &Companion, faces: &Faces, cards: &[&Card], room: (i32, i32), gap: i32) -> Node {
    let px = |dp: f32| kit.px(dp);
    let cells = cells(room.0, px(LEAST), gap);
    let (between, end) = (px(24.0), px(24.0));
    let rows = cards.len().div_ceil(cells.len());
    let name =
        |card: &Card| {
            kit.nu_text(&card.name, Role::Label, kit.colors.ink, Some(2), TextAlign::Left)
                .outside(vec![Modifier::Padding(0, px(8.0), 0, 0)])
        };
    let face_height = |width: i32| kotlin_round(width as f32 / CARD_RATIO);
    let row_of = |row: usize| cards.iter().skip(row * cells.len()).zip(&cells);
    let tall = |row: usize| {
        row_of(row)
            .map(|(card, w)| face_height(*w) + measure(&name(card), Constraints::up_to(*w, INFINITY)).bounds.height)
            .max()
            .unwrap_or(0)
    };
    let place = settled(companion.place, rows, (room.1, between, end), tall);
    companion.settled.set(place);
    let (mut at, mut placed) = (Vec::new(), Vec::new());
    let mut top = -place.offset;
    for row in place.row..rows {
        if top >= room.1 {
            break;
        }
        let mut left = 0;
        for (card, w) in row_of(row) {
            let h = face_height(*w);
            let picture = faces::face(kit, faces, Slot::Gallery(card.id.0), card, *w, h, Shown::default());
            let cell = Node::column(0, Bias::START, vec![picture, name(card)]).with(Modifier::Width(*w));
            placed.push(says(cell, format!("{CARD}{}", card.id.0), card.name.clone()));
            at.push((left, top));
            left += w + gap;
        }
        top += tall(row) + between;
    }
    Node::place(at, placed).outside(vec![
        Modifier::Named("s:grid".to_string()),
        Modifier::FillMaxWidth,
        Modifier::FillMaxHeight,
        Modifier::ScrollClip(px(30.0)),
    ])
}

/// `place` brought onto the grid: its offset inside its row, no further up than the top, and no further down than the end
/// leaves the view full. Only the rows near it are measured, however long the grid.
fn settled(place: Place, rows: usize, (view, between, end): (i32, i32, i32), tall: impl Fn(usize) -> i32) -> Place {
    let mut row = place.row.min(rows.saturating_sub(1));
    let mut offset = place.offset;
    while offset < 0 && row > 0 {
        row -= 1;
        offset += tall(row) + between;
    }
    offset = offset.max(0);
    while row + 1 < rows && offset >= tall(row) + between {
        offset -= tall(row) + between;
        row += 1;
    }
    // What is left from here to the end; less than the view, and the grid comes back down by what is wanting.
    let mut left = end - offset;
    for i in row..rows {
        left += tall(i) + if i + 1 < rows { between } else { 0 };
        if left >= view {
            return Place { row, offset };
        }
    }
    offset -= view - left;
    while offset < 0 && row > 0 {
        row -= 1;
        offset += tall(row) + between;
    }
    Place { row, offset: offset.max(0) }
}

/// One card alone (`CompanionCardFace`), in `room` pixels: its face as large as it fits, or its words, and both where the
/// room is wide enough; a tap anywhere on them goes back.
fn face(kit: &Kit, companion: &Companion, card: &Card, faces: &Faces, room: (i32, i32)) -> Node {
    let px = |dp: f32| kit.px(dp);
    let mut actions = vec![kit.action("Cards", PLAIN).named("c:gallery")];
    if !companion.words {
        actions.push(kit.toggle(companion.foil, "Foil", true).named("c:foil"));
    }
    let turn = if companion.unavailable {
        "Retry image"
    } else if companion.words {
        "Card"
    } else {
        "English text"
    };
    actions.push(kit.action(turn, PLAIN).named("c:words"));
    actions.push(kit.action("Done", ActionStyle { primary: true, ..PLAIN }).named("c:done"));
    let bar = Node::flow(0, Along::Between, 0, actions)
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(px(8.0), 0, px(8.0), 0)]);
    let taken = measure(&bar, Constraints::up_to(room.0, room.1)).bounds.height;
    let left = (room.0, (room.1 - taken).max(0));
    let back = |node: Node| says(node, "c:gallery:face", card.name.clone());
    let by = companion.scrolls.words;
    if companion.words {
        let words = back(english(kit, card, companion.unavailable, by).outside(vec![Modifier::FillMaxSize]));
        return Node::column(0, Bias::START, vec![bar, words]);
    }
    let dp = |pixels: i32| pixels as f32 / kit.density;
    let (wide, tall) = (dp(left.0), dp(left.1));
    let face_width = tall * CARD_RATIO;
    let beside = wide >= face_width + 344.0;
    let width = wide.min(face_width);
    let fit = width * if companion.foil { FOILED } else { 1.0 };
    let size = (px(fit), px(fit / CARD_RATIO));
    let pose = companion.foil.then_some(companion.pose);
    let picture = foil::face(kit, faces, card, size, pose);
    let area = if beside { Modifier::Width(px(width)) } else { Modifier::FillMaxWidth };
    let picture = Node::stack((Bias::CENTER, Bias::CENTER), vec![picture]).outside(vec![area, Modifier::FillMaxHeight]);
    let mut row = vec![back(picture)];
    if beside {
        row.push(back(
            english(kit, card, false, by).outside(vec![Modifier::WidthIn(0, px(span(5))), Modifier::FillMaxSize]),
        ));
    }
    let row = Node::row_along(0, Along::At(Bias::CENTER), Bias::START, row).with(Modifier::FillMaxSize);
    Node::column(0, Bias::START, vec![bar, row])
}

/// A card's words (`EnglishText`): its name and its effect in Title for a reader across the table, and between them what
/// it is.
fn english(kit: &Kit, card: &Card, unavailable: bool, by: i32) -> Node {
    let px = |dp: f32| kit.px(dp);
    let title = |text: &str| kit.nu_text(text, Role::Title, kit.colors.ink, None, TextAlign::Left);
    let under = |node: Node, top: f32| node.outside(vec![Modifier::Padding(0, px(top), 0, 0)]);
    let mut parts = Vec::new();
    if unavailable {
        parts.push(kit.label("Card image unavailable", true).outside(vec![Modifier::Padding(0, 0, 0, px(16.0))]));
    }
    parts.push(title(&card.name));
    parts.push(under(kit.words(&cards::kind(card), true, false), 16.0));
    let stats = cards::stats(card);
    if !stats.is_empty() {
        parts.push(under(kit.words(&stats, false, false), 8.0));
    }
    if !card.link_markers.is_empty() {
        parts.push(under(kit.words(&card.link_markers.join(", "), false, false), 8.0));
    }
    let text = if kotlin::is_blank(&card.description) { "No card text." } else { &card.description };
    parts.push(under(title(text), 24.0));
    parts.push(under(kit.label(&cards::passcode(card), true), 24.0));
    let column = Node::column(0, Bias::START, parts).outside(vec![
        Modifier::WidthIn(0, px(span(5))),
        Modifier::FillMaxSize,
        Modifier::Named("s:words".to_string()),
        Modifier::VerticalScrolled(px(30.0), by),
        Modifier::Padding(px(16.0), px(24.0), px(16.0), px(24.0)),
    ]);
    Node::stack((Bias::CENTER, Bias::START), vec![column])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_holds_as_many_cards_as_fit_and_the_first_take_the_pixels_over() {
        // A phone at 2.625 pixels a dp: 996 pixels, cards at least 252 and 21 apart.
        assert_eq!(cells(996, 252, 21), [318, 318, 318]);
        assert_eq!(cells(1000, 252, 21), [320, 319, 319]);
        assert_eq!(cells(200, 252, 21), [200]);
    }

    #[test]
    fn a_grid_stops_at_its_top_and_at_its_end_and_keeps_its_place_between() {
        // Ten rows of 100 and 24 between, 24 under the last, in a view of 300.
        let at = |row, offset| settled(Place { row, offset }, 10, (300, 24, 24), |_| 100);
        assert_eq!(at(0, -50), Place { row: 0, offset: 0 });
        assert_eq!(at(0, 130), Place { row: 1, offset: 6 });
        assert_eq!(at(3, -10), Place { row: 2, offset: 114 });
        // The whole is 1,240 high, so its end is seen from 940: seven rows and their gaps, and 72 more.
        assert_eq!(at(7, 72), Place { row: 7, offset: 72 });
        assert_eq!(at(7, 73), Place { row: 7, offset: 72 });
        assert_eq!(at(9, 5_000), Place { row: 7, offset: 72 });
        // A grid shorter than its view stays at its top.
        assert_eq!(settled(Place { row: 0, offset: 40 }, 2, (300, 24, 24), |_| 100), Place::default());
        assert_eq!(settled(Place { row: 4, offset: 4 }, 0, (300, 24, 24), |_| 100), Place::default());
    }
}
