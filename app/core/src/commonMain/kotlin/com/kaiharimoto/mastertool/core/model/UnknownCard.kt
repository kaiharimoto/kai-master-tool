package com.kaiharimoto.mastertool.core.model

/**
 * A number in a deck that the card list does not know: a card newer than the list, or a wrong number in the file the deck came
 * from. It stands where a card would and is handled as one, so it can be read, moved, given a group and taken out (B923); all
 * that is known of it is its number.
 */
object UnknownCard {
    /** What it is, where a card says its type. */
    const val TYPE = "Not in the card list"

    /** What it says of itself, where a card has its text. */
    const val WORDS = "Neue does not know this number yet. It may be a new card that a newer card list has, or a wrong number in the file the deck came from."

    /** The frames it is given: no card's, and the second one of the Extra Deck, as `Card.isExtraDeck` reads it. */
    private const val FRAME = "unknown"
    private const val EXTRA_FRAME = "unknown link"

    /** The number [id] as a card of [section]: at home in the Extra Deck when it stands there, else in the Main Deck. */
    fun of(id: CardId, section: DeckSection): Card =
        Card(id = id, name = id.value.toString(), type = TYPE, frameType = if (section == DeckSection.EXTRA) EXTRA_FRAME else FRAME, description = WORDS)

    /** Whether [card] stands for a number nobody knows. */
    fun holds(card: Card): Boolean = card.type == TYPE
}
