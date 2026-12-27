//! What a card can be asked to do (`CardActions.poolMenu`, `deckMenu`), written once, whatever opens it: the card opened
//! large, and the search pop-out's rows.

use neue_core::input::desk_mouse::{self, MouseAction, MouseTarget};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_touch;
use neue_core::library::deck_library::deck_covers;
use neue_core::model::card::Card;
use neue_core::model::deck::DeckSection;
use neue_core::model::unknown_card;

use crate::builder::BuilderState;
use crate::menus::Ask;
use crate::shell::{App, Row, keys};
use crate::{library, lists, own_art};

/// The gesture that does the same: a finger's on Android where there is one, else the mouse's.
fn gesture(app: &App, target: MouseTarget, action: MouseAction) -> Option<&'static str> {
    if app.android {
        let row = desk_touch::ALL.iter().find(|row| row.target == target && row.action == action);
        return row.map(|row| row.gesture.label());
    }
    desk_mouse::gesture_for(target, action).map(desk_mouse::MouseGesture::label)
}

fn hinted(row: Row, hint: Option<&str>) -> Row {
    match hint {
        Some(hint) => row.hint(hint),
        None => row,
    }
}

/// A card added to its own section, or to the Side Deck (`CardActions.add`).
pub(crate) fn add(state: &mut BuilderState, card: &Card, side: bool) -> bool {
    let section = if side { DeckSection::Side } else { card.required_section() };
    state.add_card(card, section)
}

/// Why a copy of `card` cannot be added to `section` now; none when it can.
pub(crate) fn no_room(state: &BuilderState, card: &Card, section: DeckSection) -> Option<String> {
    if state.remaining(card) == 0 {
        return Some("No copies left".into());
    }
    (!state.can_drop(card, None, section)).then(|| format!("{} deck is full", section.display_name()))
}

/// The next of its artworks, for a card with more than one, and the person's own picture off it.
fn art(app: &App, card: &Card) -> Vec<Row> {
    let all = own_art::choices(app, card);
    let chosen = own_art::chosen(app, card, &all);
    let (next, off) = (card.clone(), card.clone());
    let mut rows = Vec::new();
    if all.len() > 1 {
        let at = all.iter().position(|art| *art == chosen).unwrap_or(0) + 1;
        let label = format!("Next artwork \u{b7} {at} of {}", all.len());
        let row = Row::new("art", label, move |app: &mut App| own_art::step(app, &next, 1));
        rows.push(row.hint(keys(DeskAction::NextArt).unwrap_or_default()).apart(true));
    }
    if chosen < 0 {
        rows.push(Row::new("art-off", "Remove your picture", move |app: &mut App| own_art::ask_remove(app, &off)));
    }
    rows
}

fn copy_name(card: &Card) -> Row {
    let name = card.name.clone();
    let words = if unknown_card::holds(card) { "Copy number" } else { "Copy name" };
    Row::new("copy-name", words, move |app: &mut App| {
        app.asked.push(Ask::Copy { text: name.clone(), said: String::new() });
    })
    .apart(true)
}

/// A card of the pool (`poolMenu`).
pub(crate) fn of_the_pool(app: &App, card: &Card) -> Vec<Row> {
    let state = &app.builder;
    let home = card.required_section();
    let put = |side: bool| {
        let card = card.clone();
        move |app: &mut App| {
            add(&mut app.builder, &card, side);
        }
    };
    let row = |row: Row, why: Option<String>| row.unless(why.is_some(), why.as_deref().unwrap_or_default());
    let label = format!("Add to {} deck", home.display_name().to_lowercase());
    let own = hinted(Row::new("add", label, put(false)), gesture(app, MouseTarget::Pool, MouseAction::Add));
    let to_side = gesture(app, MouseTarget::Pool, MouseAction::AddToSide);
    let side = hinted(Row::new("add-side", "Add to side deck", put(true)), to_side);
    let mut rows = vec![row(own, no_room(state, card, home)), row(side, no_room(state, card, DeckSection::Side))];
    rows.extend(art(app, card));
    rows.push(copy_name(card));
    rows.extend(lists::entries(app, card));
    rows
}

/// The card as one of the deck's covers in the library, or off them, by the passcode in the deck (`coverEntry`).
fn cover(app: &App, section: DeckSection, at: usize) -> Row {
    let state = &app.builder;
    let id = state.deck_id.clone();
    let raw = state.deck.section(section).get(at).map(|id| id.0);
    let covers = id.as_deref().map(|id| library::covers(app, id).to_vec()).unwrap_or_default();
    let on = raw.is_some_and(|raw| covers.contains(&raw));
    let words = if on { "Take off the deck's cover" } else { "Put on the deck's cover" };
    let off = id.is_none() || raw.is_none();
    let hint = format!("{} of {}", covers.len(), deck_covers::MAX);
    Row::new("cover", words, move |app: &mut App| {
        if let (Some(id), Some(raw)) = (&id, raw) {
            let next = deck_covers::toggle(library::covers(app, id), raw);
            library::set_covers(app, id, Some(next));
        }
    })
    .hint(hint)
    .apart(true)
    .unless(off, "Save the deck first")
}

/// A card at its place in the deck (`deckMenu`).
pub(crate) fn of_the_deck(app: &App, card: &Card, section: DeckSection, at: usize) -> Vec<Row> {
    let state = &app.builder;
    let other = if section == DeckSection::Side { card.required_section() } else { DeckSection::Side };
    let place = i32::try_from(at).unwrap_or(i32::MAX);
    let does = |change: fn(&mut BuilderState, &Card, DeckSection, i32)| {
        let card = card.clone();
        move |app: &mut App| change(&mut app.builder, &card, section, place)
    };
    let copy = does(|state, card, section, at| {
        state.add_card_at(card, section, at + 1);
    });
    let copy = hinted(Row::new("copy", "Add a copy", copy), gesture(app, MouseTarget::Deck, MouseAction::AddCopy));
    let carried = card.clone();
    let across = move |app: &mut App| {
        let end = i32::try_from(app.builder.deck.section(other).len()).unwrap_or(i32::MAX);
        app.builder.move_card_to(&carried, section, place, other, end);
    };
    let name = other.display_name();
    let mut rows = vec![
        copy.unless(state.remaining(card) == 0, "No copies left"),
        Row::new("move", format!("Move to {} deck", name.to_lowercase()), across)
            .unless(!state.can_drop(card, Some(section), other), &format!("{name} deck is full")),
        Row::head("Group").apart(true),
    ];
    let groups = &state.groups.groups;
    let current = groups.group_of(card.id);
    let put = |key: String, label: &str, group: Option<String>| {
        let id = card.id;
        Row::new(key, label, move |app: &mut App| app.builder.assign_card_to_group(id, group.as_deref()))
    };
    rows.extend(groups.ordered().into_iter().map(|group| {
        let on = Some(group.id.as_str()) == current;
        put(format!("group-{}", group.id), &group.name, Some(group.id.clone())).chosen(on)
    }));
    if current.is_some() {
        rows.push(put("group-none".into(), "No group", None));
    }
    let seed = card.id;
    let from = move |app: &mut App| app.builder.start_draft(Some(seed));
    rows.push(Row::new("group-new", "New group from this card", from));
    if let Some(group) = current.and_then(|id| groups.by_id(id)) {
        let id = group.id.clone();
        let edit = move |app: &mut App| app.builder.edit_group(&id);
        rows.push(Row::new("group-edit", format!("Edit \u{201c}{}\u{201d}", group.name), edit));
    }
    rows.push(
        Row::new("groups", "Manage groups", |app: &mut App| app.builder.set_groups(true))
            .hint(keys(DeskAction::Groups).unwrap_or_default()),
    );
    rows.extend(art(app, card));
    // A number has no picture for a cover, and no list can show it.
    if !unknown_card::holds(card) {
        rows.push(cover(app, section, at));
        rows.extend(lists::entries(app, card));
    }
    rows.push(copy_name(card));
    let gone = does(|state, card, section, at| {
        state.remove_at(card, section, at);
    });
    let gone = Row::new("remove", "Remove this copy", gone).apart(true);
    rows.push(hinted(gone, gesture(app, MouseTarget::Deck, MouseAction::Remove)));
    if state.copies_in(card, section) > 1 {
        let every = does(|state, card, section, _| state.remove_all_copies(card, section));
        rows.push(Row::new("remove-all", "Remove all copies", every));
    }
    rows
}
