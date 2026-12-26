//! A number the card list does not know, as `core/model/UnknownCard.kt` has it, whose lines `neue-lanes/tests/builder_pins.rs` holds.

use neue_core::deck::deck_validator::section_accepts;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckSection;
use neue_core::model::unknown_card;

#[test]
fn a_number_is_at_home_where_it_stands_and_may_go_anywhere() {
    let homes = DeckSection::ENTRIES.map(|section| unknown_card::of(CardId(12), section).required_section());
    assert_eq!(homes, [DeckSection::Main, DeckSection::Extra, DeckSection::Main]);
    for section in DeckSection::ENTRIES {
        let number = unknown_card::of(CardId(12), section);
        assert_eq!((number.id, &*number.name, number.is_playable()), (CardId(12), "12", true));
        assert_eq!((&*number.type_name, &*number.description), (unknown_card::TYPE, unknown_card::WORDS));
        assert!(unknown_card::holds(&number) && DeckSection::ENTRIES.iter().all(|to| section_accepts(&number, *to)));
    }
    let known = Card { frame_type: "normal".into(), ..Card::default() };
    assert!(!unknown_card::holds(&known) && !section_accepts(&known, DeckSection::Extra));
}
