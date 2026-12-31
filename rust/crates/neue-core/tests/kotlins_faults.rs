//! What the port copied from Kotlin on purpose and answers otherwise now (improvements 89 and 91): Kotlin's own answers stay in the lanes.

use neue_core::deck::deck_editor::{self, DeckEdit};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::search::card_likeness;
use neue_core::search::effect_kinds::{self, EffectKind};

fn summons(text: &str) -> bool {
    let card = Card { type_name: "Effect Monster".into(), description: text.into(), ..Card::default() };
    effect_kinds::of(&card).contains(&EffectKind::SpecialSummon)
}

/// A card that keeps players from Special Summoning does not Special Summon.
#[test]
fn a_lock_on_special_summons_is_none() {
    for text in [
        "You cannot Special Summon monsters, except LIGHT monsters, the turn you activate this card.",
        "Cannot be Normal or Special Summoned.",
        "Cannot be Normal Summoned/Set or Special Summoned while a Lantern is on the field.",
        "Neither player can Special Summon monsters.",
        "Your opponent cannot Normal Summon or Special Summon monsters.",
        "You can only Special Summon \"Lantern Keeper(s)\" once per turn.",
        "Cannot be Special Summoned.",
    ] {
        assert!(!summons(text), "{text}");
    }
    for text in [
        "You can Special Summon this card from your hand. You cannot Special Summon monsters this turn, except LIGHT monsters.",
        "Cannot be Normal Summoned/Set. When a Lantern is sent to the GY: Special Summon this card.",
        "You cannot Normal Summon this turn, also Special Summon 1 Lantern from your Deck.",
        "Special Summon 1 Lantern, but it cannot be Tributed.",
    ] {
        assert!(summons(text), "{text}");
    }
}

/// "Cards like this" knows an archetype in a card's name that has it as its owner, and in the quotation marks of an older text.
#[test]
fn an_archetype_is_known_in_the_possessive_and_between_two_apostrophes() {
    let of = Card { archetype: Some("Reed Loom".into()), ..Card::default() };
    let like = |text: &str| {
        let other = Card { description: text.into(), type_name: "Spell Card".into(), ..Card::default() };
        let (a, b) = (card_likeness::profile(&of), card_likeness::profile(&other));
        card_likeness::score(&a, &b)
            - card_likeness::score(&a, &card_likeness::Profile { quoted: Vec::new(), ..b.clone() })
            > 0.05
    };
    for text in ["Add 1 \"Reed Loom\" card.", "Add 1 \"Reed Loom's Keeper\".", "Add 1 ''Reed Loom'' card."] {
        assert!(like(text), "{text}");
    }
    for text in ["Add 1 \"Reed Looms\" card.", "A Reed Loom's word."] {
        assert!(!like(text), "{text}");
    }
}

/// A card that is not in the section it is to be moved within is not there, and nothing says that it was moved.
#[test]
fn a_card_that_is_not_there_is_not_moved_within_its_section() {
    let card = Card { id: CardId(900_000_001), alternate_ids: vec![CardId(900_000_002)], ..Card::default() };
    let within = |deck: &Deck| deck_editor::move_copy(deck, &card, DeckSection::Main, DeckSection::Main);
    assert!(!matches!(within(&Deck::default()), DeckEdit::Applied(_)));
    let held = Deck::default().with(DeckSection::Main, vec![CardId(900_000_002)]);
    assert!(matches!(within(&held), DeckEdit::Applied(deck) if deck == held), "as another printing it is");
}
