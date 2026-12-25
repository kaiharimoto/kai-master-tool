package com.kaiharimoto.mastertool.core.model

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class DeckTest {
    @Test
    fun whatHoldsFarMoreThanADeckIsNoDeckToOpen() {
        fun of(n: Int) = Deck(main = List(n) { CardId(it + 1) }, side = listOf(CardId(1)))
        assertNull(of(Deck.MOST - 1).tooMany())
        assertEquals("That holds 1001 cards, far more than a deck can. It was not opened.", of(Deck.MOST).tooMany())
    }
}
