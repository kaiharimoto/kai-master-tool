package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.ai.AiDocs
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideDeckLayoutTest {
    private val cells = Block.Cells(
        id = "deck", layout = "fitted", overview = true,
        captions = mapOf("Starters" to "Access the engine.", "Side Deck" to "Answer the matchup."),
    )
    private val cards = List(4) { ReaderGuide.RoleCard("Starter $it", copies = 3) }
    private val main = cards.flatMap { c -> List(c.copies) { c.card } }
    private val extra = List(15) { "Extra $it" }
    private val side = List(15) { "Side $it" }
    private val book = GuideBook(
        title = "Guide", roles = listOf(ReaderGuide.Role("Starters", cards)),
        chapters = listOf(GuideBook.Chapter("list", "Deck", sections = listOf(
            GuideBook.Section("groups", "Groups", listOf(cells)),
        ))),
    )

    @Test fun phoneArtDoesNotChangeSearchExcerpts() {
        val table = Block.Table(listOf("Pair", "Five", "Six"), listOf(listOf("Live pair", "9%", "12%")))
        fun excerpt(block: Block.Table): String {
            val chapter = book.chapters.single()
            val section = chapter.sections.single().copy(blocks = listOf(block))
            val guide = book.copy(chapters = listOf(chapter.copy(sections = listOf(section))))
            return GuideSearch(guide).sections.single().single().text
        }
        assertEquals(excerpt(table), excerpt(table.copy(mobileCards = mapOf("Live pair" to listOf("First", "Second")))))
    }

    @Test fun singleOverviewAndPackedGroupsHaveIndependentCardTargets() = runBlocking {
        val faces = Faces.of(AiDocs.bookType())
        for (viewport in listOf(320f, 390f, 1440f)) {
            val lay = ReaderLayout(viewport)
            val flow = BookFlow.of(faces, book, main, grid = lay.grid, extra = extra, side = side, scroll = lay.scroll)
            val items = flow.block(cells)
            assertEquals(listOf("deck", "", "", ""), items.map { it.id })
            assertEquals(listOf(true, false, false, false),
                items.mapIndexed { part, item -> item.block.usesBuilderGrid(hasGroups = true, part = part) })
            assertTrue(items.none { it.block.usesBuilderGrid(hasGroups = false) })
            val drawings = items.map { it.pieces.single().drawing }
            assertEquals(main + extra + side, drawings.first().cards().map { it.name })
            assertEquals(main + extra + side, drawings.drop(1).flatMap { it.cards() }.map { it.name })
            for (drawing in drawings) {
                val prints = drawing.cards()
                assertEquals(prints.map { "card:${it.name}" }, drawing.tags().map { it.tag })
                assertTrue(prints.all { it.x >= 0 && it.x + it.w <= drawing.width + .01f && it.top + it.h <= drawing.height + .01f })
                prints.groupBy { it.top }.values.forEach { row ->
                    row.zipWithNext().forEach { (left, right) -> assertEquals(left.x + left.w, right.x, .01f) }
                }
            }
            val group = drawings[1]
            val lines = group.cards().groupBy { it.top }
            assertEquals(if (lay.desktop) 1 else 2, lines.size)
            lines.values.zipWithNext().forEach { (a, b) -> assertEquals(a.first().top + a.first().h, b.first().top, .01f) }
            val caption = group.flat().filterIsInstance<Drawing.Text>().first { "Access" in it.text }
            assertTrue(caption.baseline > group.cards().maxOf { it.top + it.h })
        }
    }

    @Test fun staleRolesDropTheirCaptionsAndLargeFallbacksFitThePage() = runBlocking {
        val changed = List(60) { "Current $it" }
        val flow = BookFlow.of(Faces.of(AiDocs.bookType()), book, changed, grid = BookGrid.PHONE, side = side)
        val parts = flow.block(cells).map { it.pieces.single() }
        assertEquals(3, parts.size)
        assertEquals(changed + side, parts.first().drawing.cards().map { it.name })
        assertTrue(parts.all { it.lines <= BookGrid.PHONE.lines - 2 })
        assertTrue(cells.copy(overview = false, captions = emptyMap()).usesBuilderGrid())
        assertFalse(cells.usesBuilderGrid())
        assertFalse(cells.copy(overview = false).usesBuilderGrid())
        fun matches(cards: List<String>, word: String) = guideTitles(book, false, 0, word, GuideSearch(book, cards, side = side))
        assertEquals("groups", matches(main, "engine").last().id)
        assertTrue(matches(changed, "engine").isEmpty())
        assertEquals("groups", matches(changed, "matchup").last().id)
    }
}
