package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.Pen
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The guide's grid (frame A, `docs/guide/FORMAT.md` §2–§3): kai's numbers, three sizes, columns that add up, fields. */
class BookGridTest {
    private fun near(a: Float, b: Float) = abs(a - b) < 0.01f

    @Test
    fun threeSizesOneFamily() {
        BookGrid.ALL.forEach { g ->
            val t = g.type
            assertEquals(listOf(12f to 24f, 16f to 24f, 24f to 32f), listOf(t.label, t.body, t.big).map { it.size to it.lead }, g.name)
            assertEquals(16f, t.label.wrapLead, "${g.name}: a label that wraps sets 16 apart")
            assertEquals(Weight.MEDIUM, t.label.weight, "${g.name}: 12 is always Medium")
            assertEquals(Weight.REGULAR, t.body.weight)
            assertEquals(Weight.REGULAR, t.big.weight)
            // Every leading on the half line, so a second line of any size sits on the grid's eights.
            t.all.forEach { (name, type) -> assertEquals(0f, type.lead % 8f, "${g.name} $name") }
        }
    }

    @Test
    fun kaisNumbers() {
        val p = BookGrid.PHONE
        assertEquals(400f to 866f, p.width to p.height)
        assertEquals(listOf(6f, 52f, 8f, 24f), listOf(p.columns.toFloat(), p.column, p.gutter, p.margin))
        assertEquals(72f, p.lineY(1))
        assertEquals(768f, p.lineY(p.lines) + BookGrid.LINE, "29 lines of 24 from 72 to 768")
        assertEquals(24f, p.headLine)
        val s = BookGrid.SLIDES
        assertEquals(1280f to 720f, s.width to s.height)
        assertEquals(listOf(10f, 104f, 16f, 48f), listOf(s.columns.toFloat(), s.column, s.gutter, s.margin))
        assertEquals(96f, s.lineY(1))
        assertEquals(648f, s.lineY(s.lines) + BookGrid.LINE, "23 lines of 24 from 96 to 648")
        assertEquals(48f to 672f, s.headLine to s.folioLine)
    }

    @Test
    fun fieldsStartWhereKaiDrewThem() {
        assertEquals(listOf(1, 6, 11, 16, 21, 26), (1..26).map { BookGrid.PHONE.nextField(it) }.distinct())
        assertEquals(listOf(1, 9, 17), (1..17).map { BookGrid.SLIDES.nextField(it) }.distinct())
        assertEquals(6, BookGrid.PHONE.nextField(2))
        assertEquals(6, BookGrid.PHONE.nextField(6))
        assertEquals(11, BookGrid.PHONE.nextField(7))
    }

    @Test
    fun theColumnsFillTheContentExactly() {
        BookGrid.ALL.forEach { g ->
            assertTrue(near(g.span(g.columns), g.content), "${g.name}: all the columns are the content")
            assertTrue(near(g.x(1), g.margin))
            assertTrue(near(g.x(g.columns) + g.column, g.width - g.margin), "${g.name}: the last column ends at the margin")
        }
        // The square art's three sizes on the phone (§6c): 112, 232, 352 — each ending a gutter above a line.
        assertEquals(listOf(112f, 232f, 352f), listOf(2, 4, 6).map { BookGrid.PHONE.span(it) })
        listOf(2, 4, 6).forEach { n -> assertEquals(0f, (BookGrid.PHONE.span(n) + BookGrid.PHONE.gutter) % BookGrid.LINE, "a $n-column square and its gap are whole lines") }
    }

    @Test
    fun theSetFadeHasKaisStops() {
        val stops = listOf(0.40f to 0f, 0.4875f to 0.15625f, 0.575f to 0.5f, 0.6625f to 0.84375f, 0.75f to 1f)
        stops.forEach { (t, a) -> assertTrue(abs(Pen.fade(t) - a) < 0.001f, "at $t: ${Pen.fade(t)}, not $a") }
        assertEquals(0f, Pen.fade(0.1f))
        assertEquals(1f, Pen.fade(0.95f))
    }

    @Test
    fun linesAreCountedUp() {
        val g = BookGrid.PHONE
        assertEquals(0, g.linesOf(0f))
        assertEquals(1, g.linesOf(24f))
        assertEquals(2, g.linesOf(24.5f))
        assertEquals(5, g.linesOf(112f))
    }
}
