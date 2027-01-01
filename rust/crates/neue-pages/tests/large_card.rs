//! A card opened large on a phone: from its top however the one before was closed, with no keyboard over it and its name and
//! figures whole; and a menu that names no key where there are none (B1274 to B1277).

use neue_pages_common as common;

use common::window::Window;
use neue_core::model::card::{Card, CardCategory, CardId};
use neue_kit::kit::Role;
use neue_pages::builder::Form;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;

const TALL: (Form, (i32, i32)) = (Form::Phone { tall: true }, (360, 800));
const LYING: (Form, (i32, i32)) = (Form::Phone { tall: false }, (800, 360));

fn phone((form, size): (Form, (i32, i32)), letters: f32) -> Window {
    let mut w = Window::bare(form, size, 1.0);
    w.hands.app.font_scale = letters;
    w.settled();
    w
}

/// The pool's cards that are monsters: two of them.
fn monsters(w: &Window) -> Vec<Card> {
    let all = w.hands.app.builder.cards.cards().iter();
    all.filter(|c| c.category() == CardCategory::Monster && c.link_value.is_none()).cloned().collect()
}

fn opens(w: &mut Window, card: CardId) {
    w.hands.app.desk.viewing = Some(card);
    w.settled();
}

#[test]
fn a_card_opened_large_is_seen_from_its_top_however_the_last_was_closed() {
    let mut w = phone(TALL, 1.0);
    let ids: Vec<CardId> = monsters(&w).iter().map(|c| c.id).take(2).collect();
    for way in ["back", "esc", "cross"] {
        opens(&mut w, ids[0]);
        w.hands.app.scrolls.insert("scroll:viewer".into(), 200.0);
        w.settled();
        match way {
            "back" => assert!(w.hands.shell.back(&mut w.hands.app)),
            "esc" => w.key("escape"),
            _ => w.tap("viewer:close"),
        }
        w.settled();
        assert_eq!(w.hands.app.desk.viewing, None, "{way}");
        opens(&mut w, ids[1]);
        assert!(w.hands.app.scrolls.get("scroll:viewer").is_none_or(|at| *at < 1.0), "{way}");
        opens(&mut w, ids[0]);
        assert!(w.hands.shell.back(&mut w.hands.app));
        w.settled();
    }
}

#[test]
fn the_soft_keyboard_is_away_while_a_card_covers_the_search_and_comes_back_with_it() {
    let mut w = phone(TALL, 1.0);
    w.tap("field:search");
    w.typed("made");
    let asks = |w: &Window| w.hands.shell.field_in_sight(&w.hands.app).map(str::to_string);
    assert_eq!(asks(&w).as_deref(), Some("made"));
    let card = monsters(&w)[0].id;
    opens(&mut w, card);
    assert_eq!(asks(&w), None);
    assert!(w.hands.app.builder.search_focused, "the search keeps the keys");
    assert!(w.hands.shell.back(&mut w.hands.app));
    w.settled();
    assert_eq!(asks(&w).as_deref(), Some("made"));
}

#[test]
fn a_card_s_name_and_figures_are_whole_at_twice_the_letters() {
    for (at, letters) in [(TALL, 1.0), (TALL, 2.0), (LYING, 1.0), (LYING, 2.0)] {
        let mut w = phone(at, letters);
        let mut cards = monsters(&w);
        cards.truncate(6);
        for card in cards {
            w.hands.app.scrolls.clear();
            opens(&mut w, card.id);
            let kit = w.hands.kit.clone().with_text(w.hands.app.text_scale());
            let mut readings = w.hands.page.readings();
            // What is under its foot, drawn up.
            w.hands.app.scrolls.insert("scroll:viewer".into(), 130.0);
            w.settled();
            readings.extend(w.hands.page.readings());
            let wide = |said: &str| {
                readings.iter().filter(|r| r.value == said).map(|r| r.exact[2] - r.exact[0]).fold(0.0, f32::max)
            };
            let word = card.name.split(' ').map(|word| kit.width_of(word, Role::Title)).max().expect("a word");
            assert!(
                wide(&card.name) >= word as f32 - 1.0,
                "{at:?} {letters}: {:?} is {} wide",
                card.name,
                wide(&card.name)
            );
            for (label, value) in [("ATK", card.atk), ("DEF", card.def)] {
                let value = value.map_or("?".to_string(), |v| v.to_string());
                assert!(
                    wide(label) >= kit.width_of(label, Role::Label) as f32 - 1.0,
                    "{at:?} {letters}: {label}, {:?}",
                    card.name
                );
                assert!(
                    wide(&value) >= kit.width_of(&value, Role::Text) as f32 - 1.0,
                    "{at:?} {letters}: {value}, {:?}",
                    card.name
                );
            }
        }
    }
}

#[test]
fn a_phone_with_no_keyboard_is_told_of_no_key() {
    for keyboard in [false, true] {
        let mut w = phone(TALL, 1.0);
        w.hands.app.keyboard = keyboard;
        w.go(PageId::Duel);
        w.tap("duel:bar:new");
        w.settled();
        w.tap("duel:setup:who:1");
        w.settled();
        assert_eq!((w.mentions("Tab sits you"), w.mentions("Sit at the other seat")), (keyboard, !keyboard));
        w.tap("duel:setup:deal");
        w.settled();
        assert!(w.hands.app.held::<Duels>().is_some_and(|d| d.game.is_some()));
        w.tap("duel:bar:table");
        w.settled();
        assert_eq!(w.said().iter().any(|s| s == "Tab"), keyboard, "{:?}", w.said());
        assert!(w.mentions("Read it large"), "what is no key stays");
    }
}

/// A tap where the deck's name had stood opened its guide: the name kept no room beside it. Three letters of it and the dots
/// are read beside the guide, however large the letters are, or the guide is not there; and at 320 dp with an update it is.
#[test]
fn the_deck_s_name_keeps_its_room_in_the_bar_before_its_guide() {
    let (mut there, mut away) = (0, 0);
    for wide in (320..=430).step_by(10) {
        for letters in [1.0, 1.3, 1.6, 2.0] {
            for offered in [false, true] {
                let mut w = phone((TALL.0, (wide, 800)), letters);
                w.hands.app.builder.name = "Untitled deck".into();
                w.hands.app.update = offered.then(|| "9.9.9".to_string());
                w.go(PageId::Builder);
                let r = w.hands.page.press_at("action:deck-name").expect("the deck's name");
                let at = format!("{wide} dp, letters {letters}, an update {offered}: {r:?}");
                let kit = w.hands.kit.clone().with_text(w.hands.app.text_scale());
                let Some(guide) = w.hands.page.press_at("action:guide") else {
                    away += 1;
                    assert!(letters > 1.0, "{at}");
                    continue;
                };
                there += 1;
                assert!(r[2] - r[0] >= kit.width_of("Unt\u{2026}", Role::TextMedium) as f32 - 1.0, "{at}");
                assert!(guide[0] >= r[2] - 1.0, "{at}: {guide:?}");
            }
        }
    }
    assert!(there > 0 && away > 0);
}
