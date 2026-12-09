package com.kaiharimoto.mastertool.core.deck

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class DeckCountsTest {
    @Test
    fun kaisLineInKaisOrder() {
        assertEquals("Main 40 · Extra 15 · Side 15", DeckCounts.forms(40, 15, 15).first())
        assertEquals("Main 40, Extra 15, Side 15", DeckCounts.spoken(40, 15, 15))
    }

    @Test
    fun aZeroIsZeroAndNoRangeIsSaid() {
        val forms = DeckCounts.forms(Deck())
        assertEquals(listOf("Main 0 · Extra 0 · Side 0", "Main 0 · Ex 0 · Si 0", "0 · 0 · 0"), forms)
        assertEquals("Main 0, Extra 0, Side 0", DeckCounts.spoken(Deck()))
        // Never the 40–60 of old, a limit or a target, whatever the count.
        listOf(DeckCounts.forms(61, 16, 0), DeckCounts.forms(39, 0, 2)).flatten().forEach { line ->
            assertTrue("–" !in line && "60" !in line && "range" !in line, line)
        }
    }

    @Test
    fun theFormsGetShorterAndTheCountsAreLive() {
        val deck = Deck(main = List(43) { CardId(1) }, extra = List(7) { CardId(2) }, side = List(12) { CardId(3) })
        val forms = DeckCounts.forms(deck)
        assertEquals("Main 43 · Extra 7 · Side 12", forms[0])
        assertEquals("43 · 7 · 12", forms.last())
        forms.zipWithNext().forEach { (a, b) -> assertTrue(b.length < a.length, "$b is no shorter than $a") }
    }
}
