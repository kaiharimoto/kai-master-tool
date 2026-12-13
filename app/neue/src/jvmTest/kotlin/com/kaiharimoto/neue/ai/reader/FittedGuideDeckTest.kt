package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.neue.builder.BandCache
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class FittedGuideDeckTest {
    private val a = CardId(11)
    private val b = CardId(12)
    private val c = CardId(13)
    private val deck = Deck(listOf(a, c, b, a, b, c), listOf(c, c), listOf(a))
    private val groups = DeckGroups(
        listOf(DeckGroup("starters", "Starters", 1, 0), DeckGroup("answers", "Answers", 2, 1)),
        mapOf(a to "starters", b to "starters", c to "answers"),
        fitted = listOf(b, a, c),
    )

    @Test fun eachCopyIsVisibleAndOpensTheRightCardAtPhoneAndDesktopWidths() {
        val view = FittedGuideDeck(deck, groups) { "Card ${it.value}" }
        for (width in listOf(352f, 704f, 1184f)) {
            val grids = view.grids(width)
            assertEquals(DeckSection.entries.toList(), grids.map { it.section })
            for (grid in grids) {
                val cards = grid.drawing.cards()
                assertEquals(deck[grid.section].map { "Card ${it.value}" }, cards.map { it.name })
                assertEquals(cards.map { "card:${it.name}" }, grid.drawing.tags().map { it.tag })
                assertEquals(cards.size, cards.map { it.x to it.top }.distinct().size)
                assertTrue(cards.all { it.x >= 0 && it.x + it.w <= width + 0.01f && it.top + it.h <= grid.drawing.height + 0.01f })
            }
            val main = grids.first()
            assertEquals("Starters", main.keys.keyById(main.keys.keyAt(0))?.label)
            val arranged = main.drawing.cards().sortedWith(compareBy({ it.top }, { it.x }))
            assertTrue(arranged.indexOfFirst { it.name == "Card 12" } < arranged.indexOfFirst { it.name == "Card 11" })
        }
    }

    @Test fun onlyAnExactMatchReusesTheBuildersFittedCells() {
        val cache = BandCache()
        fun solve(separate: Boolean) = cache.layout(
            "demo", deck.main.map { it.value }, deck.main.map(groups::groupOf), groups.ordered().map { it.id },
            960f to 640f, 2, 12f to 24f, groups.fitted.map { it.value }, separate, columns = 4,
        )
        val layout = assertNotNull(solve(false))
        val shown = cache.fittedFor("demo", deck.main, groups)
        assertEquals(layout, shown)
        assertEquals(layout.pieces(), FittedGuideDeck(deck, groups, shown) { it.value.toString() }.grids(704f).first().pieces)
        assertNull(cache.fittedFor("other", deck.main, groups))
        assertNull(cache.fittedFor("demo", deck.main.reversed(), groups))
        assertNull(cache.fittedFor("demo", deck.main, groups.copy(fitted = emptyList())))
        assertNull(cache.fittedFor("demo", deck.main, groups.assign(c, "starters")))
        solve(true)
        assertNull(cache.fittedFor("demo", deck.main, groups))
    }

    @Test fun ungroupedDeckKeepsItsOwnOrderAndOmitsEmptySections() {
        val view = FittedGuideDeck(Deck(deck.main), DeckGroups.EMPTY) { it.value.toString() }
        val main = view.grids(352f).single()
        assertEquals(deck.main.map { it.value.toString() }, main.drawing.cards().sortedBy { it.x }.map { it.name })
    }
}
