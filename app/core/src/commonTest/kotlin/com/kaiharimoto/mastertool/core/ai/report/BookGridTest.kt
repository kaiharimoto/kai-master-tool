package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The guide's one grid (2026-12, `docs/guide/FORMAT.md` §2): every leading on the unit, the columns adding up, kai's numbers. */
class BookGridTest {
    private fun near(a: Float, b: Float) = abs(a - b) < 0.01f

    @Test
    fun everyLeadingSitsOnTheUnitAndHoldsItsSize() {
        BookGrid.ALL.forEach { g ->
            g.type.all.forEach { (name, t) ->
                assertEquals(0f, t.lead % g.unit, "${g.name} $name: ${t.size}/${t.lead} is off the ${g.unit} unit")
                assertEquals(t.size, t.size.toInt().toFloat(), "${g.name} $name: a whole size")
                assertTrue(t.lead >= t.size, "${g.name} $name: ${t.size}/${t.lead} sets tighter than solid")
                assertTrue(t.size >= 11f, "${g.name} $name: nothing under 11")
            }
            assertEquals(0f, g.gutter % g.unit, "${g.name}: its gutter on the unit")
            assertEquals(0f, g.margin % g.unit, "${g.name}: its margins on the unit")
            assertEquals(0f, g.marginTop % g.unit, "${g.name}: its top margin on the unit")
            // The sizes climb: micro, caption, body, head, chapter, display.
            val climb = listOf(g.type.micro, g.type.caption, g.type.body, g.type.head, g.type.chapter, g.type.display).map { it.size }
            assertEquals(climb.sorted(), climb, "${g.name}: one scale, in order")
        }
    }

    @Test
    fun threeCaptionLinesAreTwoBodyLinesOnTheScreens() {
        listOf(BookGrid.PHONE, BookGrid.DESK).forEach { g -> assertEquals(3 * g.type.caption.lead, 2 * g.type.body.lead, g.name) }
    }

    @Test
    fun kaisNumbers() {
        val p = BookGrid.PHONE
        assertEquals(400f to 866f, p.width to p.height, "the phone PDF keeps today's page")
        assertEquals(6, p.columns)
        assertEquals(8f, p.gutter)
        assertEquals(16f, p.margin)
        assertEquals(16f to 24f, p.type.body.size to p.type.body.lead)
        val d = BookGrid.DESK
        assertEquals(12, d.columns)
        assertEquals(16f to 32f, d.gutter to d.margin)
        val s = BookGrid.SLIDES
        assertEquals(1280f to 720f, s.width to s.height)
        assertEquals(16f / 9f, s.width / s.height, 0.001f)
        assertEquals(48f to 40f, s.margin to s.marginTop)
        assertEquals(24f to 32f, s.type.body.size to s.type.body.lead)
        assertEquals(72f to 72f, s.type.display.size to s.type.display.lead)
    }

    @Test
    fun theColumnsFillTheContentExactly() {
        BookGrid.ALL.forEach { g ->
            assertTrue(near(g.span(g.columns), g.content), "${g.name}: all the columns are the content")
            assertTrue(near(g.x(1), g.margin))
            assertTrue(near(g.x(g.columns) + g.column, g.width - g.margin), "${g.name}: the last column ends at the margin")
            // A board row of five zones and the step's column: six columns' worth of spans, each a column and a gutter on.
            (1 until g.columns).forEach { n -> assertTrue(near(g.span(n + 1) - g.span(n), g.column + g.gutter)) }
        }
    }

    @Test
    fun snappingLandsOnTheNextLine() {
        val g = BookGrid.PHONE
        assertEquals(16f, g.snap(16f))
        assertEquals(24f, g.snap(16.5f))
        assertEquals(0f, g.snap(0f))
        listOf(0.3f, 7.9f, 101f, 333.33f).forEach { assertEquals(0f, g.snap(it) % g.unit) }
    }
}
