//! What can be done to one card, row by row (`CardActions.kt`): every word, what else does it, why a row is off and which is
//! in use; and what a row does that the other tests do not press.

use neue_pages_common as common;

use common::window::Window;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckSection;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::CardList;
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::Input;
use neue_pages::own_art;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1400), 1.0);

fn over((form, size, density): (Form, (i32, i32), f32)) -> Window {
    let mut w = Window::bare(form, size, density);
    // Its first card has a second printing's picture.
    let mut pool = w.hands.app.builder.cards.cards().to_vec();
    pool[0].alternate_ids = vec![CardId(900_000_901)];
    w.hands.app.builder.renew_pool(CardIndex::build(pool));
    w.settled();
    w
}

/// The menu of the card numbered `n` among the pop-out's results.
fn pool_menu(w: &mut Window, n: i32) -> Vec<String> {
    if w.has("studio:done") {
        w.click("studio:done");
    }
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    // It opens with its own last search.
    if !w.has("studio:row:0") || w.has("studio:row:1") {
        let name = card(w, n).name;
        w.click(neue_pages::studio::QUERY);
        w.typed(name.rsplit(' ').next().expect("a word"));
        w.settled();
    }
    w.right_click("studio:row:0");
    w.menu()
}

fn card(w: &Window, n: i32) -> Card {
    w.hands.app.builder.cards.by_id(CardId(900_000_000 + n)).expect("the card").clone()
}

fn list(id: &str, name: &str, ids: &[i32]) -> CardList {
    CardList { id: id.into(), name: name.into(), ids: ids.to_vec() }
}

#[test]
fn a_card_of_the_pool_says_where_it_goes_and_what_else_does_it() {
    let mut w = over(DESK);
    let state = &mut w.hands.app.builder;
    state.deck.side.truncate(9);
    state.deck.main.retain(|id| id.0 != 900_000_001);
    assert_eq!(
        pool_menu(&mut w, 1),
        [
            "Add to main deck | Right-click",
            "Add to side deck | Shift right-click",
            "Next artwork \u{b7} 1 of 2 | A",
            "Copy name",
            "Put on a new list | L",
        ]
    );
    // A finger's words on Android, where a finger has a way.
    w.key("escape");
    w.hands.app.android = true;
    let said = pool_menu(&mut w, 1);
    assert_eq!(said[..2], ["Add to main deck | Double-tap", "Add to side deck"]);
}

#[test]
fn what_cannot_be_done_says_why_and_a_picture_of_the_person_s_own_can_be_taken_off() {
    let mut w = over(DESK);
    let first = card(&w, 1);
    let state = &mut w.hands.app.builder;
    state.deck.main.retain(|id| *id != first.id);
    state.deck.main.extend([first.id; 3]);
    w.hands.app.update_settings(|s| {
        s.card_lists = vec![list("list-1", "Considering", &[1]), list("list-2", "Tech", &[900_000_001])];
        s.active_list = Some("list-2".into());
    });
    assert_eq!(
        pool_menu(&mut w, 1),
        [
            "[Add to main deck | Right-click]",
            "[Add to side deck | Shift right-click]",
            "Next artwork \u{b7} 1 of 2 | A",
            "Copy name",
            "Take off Tech | L",
            "Put on Considering",
        ]
    );
    let reasons = |w: &Window| -> Vec<Option<String>> {
        w.hands.app.menu.as_ref().expect("the menu").rows.iter().map(|row| row.reason.clone()).collect()
    };
    assert_eq!(reasons(&w)[..2], [Some("No copies left".to_string()), Some("No copies left".to_string())]);
    // The scene's Side Deck is full: a card with copies left says that instead.
    w.key("escape");
    w.hands.app.builder.deck.main.retain(|id| *id != first.id);
    let said = pool_menu(&mut w, 1);
    assert_eq!(said[..2], ["Add to main deck | Right-click", "[Add to side deck | Shift right-click]"]);
    assert_eq!(reasons(&w)[1].as_deref(), Some("Side deck is full"));
    // A list's own row, chosen by its place.
    let at = w.hands.app.menu.as_ref().expect("the menu").rows.iter().position(|r| r.key == "list-1").expect("a row");
    let does = w.hands.app.menu.as_ref().and_then(|m| m.rows[at].does.clone()).expect("a deed");
    does(&mut w.hands.app);
    assert_eq!(w.hands.app.settings().card_lists[0].ids, [1, 900_000_001]);
    let mut art = over(DESK);
    let png = {
        let mut surface = skia_safe::surfaces::raster_n32_premul((40, 58)).expect("a surface");
        surface.canvas().clear(skia_safe::Color::RED);
        let png = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None).expect("a PNG");
        png.as_bytes().to_vec()
    };
    let first = card(&art, 2);
    let picture = own_art::keep(&mut art.hands.app, first.id.0, &png, 5).expect("kept");
    own_art::choose(&mut art.hands.app, &first, picture);
    art.settled();
    let said = pool_menu(&mut art, 2);
    assert_eq!(said[2..4], ["Next artwork \u{b7} 2 of 2 | A", "Remove your picture"], "{said:?}");
}

/// The words over the deck's first card opened large, those of its rows.
fn opened(w: &mut Window) {
    let id = w.hands.app.builder.deck.main[0];
    w.hands.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, 0));
    w.key("space");
    w.settled();
    assert!(w.has("viewer:do:remove"));
}

#[test]
fn a_card_of_the_deck_says_its_group_its_cover_and_every_way_off_the_deck() {
    let mut w = over(DESK);
    w.keep("a", "Kept", &[1, 2, 3], None);
    neue_pages::library::load(&mut w.hands.app, "a");
    let first = w.hands.app.builder.deck.main[0];
    w.settled();
    opened(&mut w);
    for words in ["Add a copy", "Move to side deck", "Group", "New group from this card", "Manage groups", "Copy name"]
    {
        assert!(w.says(words), "{words}: {:?}", w.said());
    }
    for words in ["Put on the deck's cover", "0 of 3", "Remove this copy", "Put on a new list"] {
        assert!(w.says(words), "{words}: {:?}", w.said());
    }
    assert!(!w.says("Remove all copies") && !w.says("No group"), "one copy, in no group");
    let covers = |w: &Window| neue_pages::library::covers(&w.hands.app, "a").to_vec();
    let row = |w: &Window, key: &str| w.has(&format!("viewer:do:{key}"));
    assert!(row(&w, "cover"));
    w.click("viewer:do:cover");
    assert_eq!(covers(&w), [first.0]);
    opened(&mut w);
    assert!(w.says("Take off the deck's cover") && w.says("1 of 3"), "{:?}", w.said());
    w.click("viewer:do:cover");
    assert!(covers(&w).is_empty());
}

#[test]
fn a_copy_added_stands_beside_the_one_it_was_added_from() {
    let mut w = over(DESK);
    let ids = [1, 2, 3].map(|n| CardId(900_000_000 + n));
    w.hands.app.builder.deck.main = ids.to_vec();
    w.hands.app.builder.deck.side.clear();
    opened(&mut w);
    w.click("viewer:do:copy");
    assert_eq!(w.hands.app.builder.deck.main, [ids[0], ids[0], ids[1], ids[2]]);
}

#[test]
fn a_side_deck_card_moves_home_and_begins_a_group() {
    let mut w = over(DESK);
    let id = w.hands.app.builder.deck.main[0];
    w.hands.app.builder.deck.side = vec![id];
    w.hands.app.builder.deck.main.truncate(39);
    w.hands.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Side, 0));
    w.key("space");
    w.settled();
    assert!(w.says("Move to main deck"), "{:?}", w.said());
    let before = w.hands.app.builder.deck.main.len();
    w.click("viewer:do:move");
    let deck = &w.hands.app.builder.deck;
    assert_eq!((deck.main.len(), deck.side.len(), deck.main.last()), (before + 1, 0, Some(&id)));
    opened(&mut w);
    let groups = w.hands.app.builder.groups.clone();
    w.click("viewer:do:group-new");
    let draft = w.hands.app.builder.draft.as_ref().expect("a group begun");
    assert_eq!((draft.selection.len(), draft.editing.is_none()), (1, true));
    assert_eq!(w.hands.app.builder.groups, groups, "nothing is kept until it is saved");
}
