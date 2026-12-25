package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookType
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.pdf.TrueType
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class ReaderLayoutTest {
    private val faces by lazy {
        fun font(path: String) = TrueType(File("../table/src/commonMain/composeResources", path).readBytes())
        Faces.of(BookType(font(BookType.REGULAR_FILE), font(BookType.MEDIUM_FILE)))
    }

    @Test fun layoutBCentresBothColumnsWithinTheReadingArea() {
        val desktop = ReaderLayout(1920f)
        assertEquals(384f, desktop.rail)
        assertEquals(38.4f, desktop.gutter, 0.01f)
        assertEquals(612f, desktop.words)
        assertEquals(345.6f, desktop.side, 0.01f)
        assertEquals(673.2f, (1920f - desktop.column) / 2 + desktop.shift, 0.01f)
        assertEquals(54f, desktop.gap(2))
        for (w in listOf(320f, 390f, 840f, 841f, 1024f, 1366f, 1600f, 1920f, 2560f)) {
            val l = ReaderLayout(w)
            val start = (w - l.column) / 2 + l.shift
            assertTrue(start + 0.01f >= l.edge + l.rail + l.gutter, "Rail overlaps at $w")
            assertTrue(start + l.column <= w - l.edge + 0.01f, "Margin overflows at $w")
            assertEquals(l.words, l.grid.span(6), 0.01f)
            assertEquals(17f, l.grid.type.body.size)
            assertEquals(26.35f, l.grid.line, 0.01f)
            if (l.desktop) {
                val left = (w - l.column) / 2f + l.previewShift
                assertTrue(left + 0.01f >= l.edge && left + l.words <= w - l.previewWidth - l.edge + 0.01f)
                assertTrue(l.previewWidth in 320f..680f)
            } else assertEquals(w, l.previewWidth)
            if (w <= 840f) {
                assertNull(l.scroll.wide)
                assertEquals(0f, l.side)
                assertEquals(0f, l.shift)
            } else assertEquals(l.column, assertNotNull(l.scroll.wide).span(10), 0.01f)
        }
    }

    @Test fun previewBranchesKeepTheirScrollAndOnlyContinueChangesTheReturnPoint() {
        val trail = GuideTrail()
        val source = GuideTrail.Place("intro/paragraph-2", 119, "Introduction")
        trail.open("deck")
        val first = assertNotNull(trail.current)
        first.list.requestScrollToItem(2, 41)
        trail.open("deck/sequencing")
        assertTrue(trail.nested)
        assertTrue(trail.back())
        assertTrue(first === trail.current)
        assertEquals(2, first.list.firstVisibleItemIndex)
        assertEquals(41, first.list.firstVisibleItemScrollOffset)
        trail.open("cards")
        trail.open("deck")
        assertTrue(first === trail.current)
        assertTrue(!trail.nested)
        trail.close()
        assertNull(trail.current)
        assertNull(trail.previous)
        trail.open("deck")
        trail.follow(source)
        assertNull(trail.current)
        trail.open("cards")
        assertTrue(trail.back())
        assertEquals(source, trail.takePrevious())
        assertNull(trail.previous)
    }

    @Test fun typeAndCardTargetsReflowWithoutChangingThePrintedPage() {
        val book = GuideBook("Guide")
        val note = Block.Callout("An example.", "note", "Sample Card", "sample")
        val words = Block.Text("First\nSecond")
        for (width in listOf(390f, 1024f, 1920f)) {
            val l = ReaderLayout(width)
            val f = BookFlow.of(faces, book, grid = l.grid, scroll = l.scroll)
            val text = f.block(words).single().pieces.single().drawing.flat().filterIsInstance<Drawing.Text>()
            assertEquals(26.35f, text.last().baseline - text.first().baseline, 0.01f)
            val draw = (f.annotation(note) ?: f.block(note).single()).pieces.single().drawing
            assertEquals(if (l.desktop) l.side else l.words, draw.width, 0.01f)
            assertTrue(draw.cards().single().w <= draw.width)
            assertEquals("card:Sample Card", draw.tags().single().tag)
            assertEquals(l.desktop, f.margin != null)
        }
        val paper = BookFlow.of(faces, book)
        assertNull(paper.annotation(note))
        assertEquals(BookGrid.PHONE, paper.grid)
        assertEquals(24f, paper.grid.line)
        assertEquals(16f, paper.grid.type.body.size)
    }

    /** The same answers the Rust port's bar is measured by, word by word, in its own test (B898). */
    @Test fun theBarGivesUpItsQuieterWordsAsTheLettersGrow() {
        fun bar(width: Float, letters: Float, stale: Boolean = false, followed: Boolean = false, authoring: Boolean = false) =
            guideBar(width, letters, stale, followed, authoring)
        // At their own size nothing is as it was not before: 350, 410 and 620 dp.
        for (width in 320..900) {
            val b = bar(width.toFloat(), 1f)
            assertEquals(listOf(width < 620, width < 410, width >= 350), listOf(b.compact, b.short, b.count), "$width")
            assertTrue(b.update && b.contents && b.back)
        }
        assertTrue(bar(360f, 1.3f).count)
        assertEquals(listOf(false, true), bar(360f, 1.5f).let { listOf(it.count, it.update) })
        assertEquals(listOf(false, true), bar(360f, 2f).let { listOf(it.update, it.contents) })
        assertEquals(listOf(false, false), bar(360f, 2f, followed = true).let { listOf(it.update, it.back) })
        assertEquals(listOf(false, false), bar(360f, 2f, authoring = true).let { listOf(it.update, it.contents) })
        assertTrue(bar(600f, 1f).compact && !bar(700f, 1.3f).compact && bar(690f, 1.3f).compact)
    }
}
