package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.phoneCardRows
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class PhoneTableCardsTest {
    private val reader = BookFlow.Scroll(body = 1, hang = false, reading = BookFlow.Scroll.Reading(54f, 32f))
    private val table = Block.Table(
        header = listOf("Pair", "Opening five", "Opening six"),
        rows = listOf(
            listOf("Starter and payoff", "20%", "26%"),
            listOf("Other", "10%", "14%"),
            listOf("Single", "33%", "39%"),
        ),
        mobileCards = mapOf(
            "Starter and payoff" to listOf("One", "One", "", "Two", "Three", "Four", "Five", "Six"),
            "Single" to listOf("Three"),
        ),
    )

    @Test fun exactRowsKeepOnePrintPerNameBesideFourTextColumns() {
        for (width in listOf(280f, 352f, 612f)) {
            val grid = BookGrid.PHONE.copy(width = width, margin = 0f, column = (width - 40f) / 6f)
            val rows = assertNotNull(table.phoneCardRows(grid, reader, 3))
            assertEquals(listOf("One", "Two", "Three", "Four", "Five"), rows[0].map { it.name })
            assertTrue(rows[1].isEmpty())
            assertEquals("Three", rows[2].single().name)
            for (cards in rows.filter { it.isNotEmpty() }) {
                assertEquals(width, cards.maxOf { it.x + it.w }, .01f)
                for (card in cards) {
                    assertTrue(card.x >= grid.span(4) + grid.gutter - .01f)
                    assertEquals(BookGrid.cardHeight(card.w), card.h, .01f)
                    assertTrue(card.w in 40f..48f)
                }
                val lines = cards.chunked(2)
                lines.filter { it.size == 2 }.forEach { (a, b) ->
                    assertEquals(a.top, b.top)
                    assertEquals(a.x + a.w, b.x, .01f)
                }
                lines.zipWithNext().forEach { (a, b) ->
                    assertEquals(a.first().top + a.first().h, b.first().top, .01f)
                }
            }
        }
    }

    @Test fun desktopPrintFixedAndUnconfiguredTablesKeepTheirOriginalLayout() {
        assertNull(table.phoneCardRows(BookGrid.DESK, reader, 3))
        assertNull(table.phoneCardRows(BookGrid.PHONE, null, 3))
        assertNull(table.phoneCardRows(BookGrid.PHONE, BookFlow.Scroll.PHONE, 3))
        assertNull(table.phoneCardRows(BookGrid.PHONE, reader, 2))
        assertNull(table.copy(mobileCards = emptyMap()).phoneCardRows(BookGrid.PHONE, reader, 3))
        assertNull(table.copy(mobileCards = mapOf("single" to listOf("One"))).phoneCardRows(BookGrid.PHONE, reader, 3))
    }
}
