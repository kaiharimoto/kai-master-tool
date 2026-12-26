//! `core/model/UnknownCard.kt`: a number in a deck that the card list does not know, for a card newer than the list or a wrong
//! number in the file the deck came from. It stands where a card would and is handled as one, so it can be read, moved, given
//! a group and taken out (B923); all that is known of it is its number.

use super::card::{Card, CardId};
use super::deck::DeckSection;

/// `TYPE`: what it is, where a card says its type.
pub const TYPE: &str = "Not in the card list";

/// `WORDS`: what it says of itself, where a card has its text.
pub const WORDS: &str = "Neue does not know this number yet. It may be a new card that a newer card list has, or a wrong number \
                         in the file the deck came from.";

/// `FRAME`, `EXTRA_FRAME`: the frames it is given, no card's, and the second one of the Extra Deck, as
/// [`Card::is_extra_deck`] reads it.
const FRAME: &str = "unknown";
const EXTRA_FRAME: &str = "unknown link";

/// `of`: the number `id` as a card of `section`: at home in the Extra Deck when it stands there, else in the Main Deck.
#[must_use]
pub fn of(id: CardId, section: DeckSection) -> Card {
    Card {
        id,
        name: id.0.to_string(),
        type_name: TYPE.to_string(),
        frame_type: if section == DeckSection::Extra { EXTRA_FRAME } else { FRAME }.to_string(),
        description: WORDS.to_string(),
        ..Card::default()
    }
}

/// `holds`: whether `card` stands for a number nobody knows.
#[must_use]
pub fn holds(card: &Card) -> bool {
    card.type_name == TYPE
}
