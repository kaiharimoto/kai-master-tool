package com.kaiharimoto.neue.builder

import kotlin.test.Test
import kotlin.test.assertEquals

/** A deck of one card has one card (B922: "Opening hand in 1 cards"). */
class OpeningHandWordsTest {
    @Test
    fun theDeckIsCountedInWordsThatFitIt() {
        assertEquals("Opening hand in 1 card · 100% going first · 100% going second", openingHandWords(1, "100%", "100%"))
        assertEquals("Opening hand in 40 cards · 34% going first · 39% going second", openingHandWords(40, "34%", "39%"))
    }
}
