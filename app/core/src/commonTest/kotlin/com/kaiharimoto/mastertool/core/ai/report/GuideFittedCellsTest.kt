package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml
import com.kaiharimoto.mastertool.core.ai.report.book.guideGroupColumns
import com.kaiharimoto.mastertool.core.ai.report.book.guideOverviewColumns
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideFittedCellsTest {
    private fun guide(layout: String, overview: Boolean = false, captions: Map<String, String> = emptyMap()) = GuideBook(
        title = "Guide",
        roles = listOf(ReaderGuide.Role("Starters", listOf(ReaderGuide.RoleCard("Original Card", copies = 2)))),
        chapters = listOf(GuideBook.Chapter("deck", "The deck", sections = listOf(
            GuideBook.Section("list", "List", blocks = listOf(Block.Cells("cards", layout, overview, captions))),
        ))),
    )

    @Test fun fittedIsAnOptionalHintOnTheExistingCellsBlock() {
        val original = guide("")
        assertFalse("\"layout\"" in GuideBook.write(original))
        assertFalse("\"captions\"" in GuideBook.write(original))
        assertFalse("\"overview\"" in GuideBook.write(original))
        assertEquals(original, GuideBook.read(GuideBook.write(original)))
        val fitted = guide("fitted")
        assertEquals(fitted, GuideBook.read(GuideBook.write(fitted)))
        assertEquals(GuideReadingHtml.render(original, null), GuideReadingHtml.render(fitted, null))
    }

    @Test fun overviewUsesRealCopiesAndCaptionsFollowTheRightGroups() {
        val book = guide("fitted", true, mapOf(
            "Starters" to "Find [[Third Card]] <script>.",
            "Extra Deck" to "Extra caption.",
            "Unused" to "Do not show.",
        ))
        assertEquals(book, GuideBook.read(GuideBook.write(book)))
        val operator = GuidePages.text(book.chapters.single()).text
        assertTrue("layout=fitted · overview=true" in operator && "Extra Deck — Extra caption." in operator)
        val page = GuideReadingHtml.render(book, List(3) { "Original Card" },
            extra = listOf("Fusion"), side = listOf("Side Card"))
        val overview = page.substringAfter("cg-deck-overview").substringBefore("cg-deck-row")
        assertTrue("Main Deck (3)" in overview && "Extra Deck (1)" in overview && "Side Deck (1)" in overview)
        assertEquals(3, Regex(">Original Card</span>").findAll(overview).count())
        val first = page.substringAfter("cg-deck-row").substringBefore("cg-deck-row")
        assertTrue("data-packed" in first && "Starters<span>3</span>" in first)
        assertTrue(first.indexOf("cg-deck-caption") > first.indexOf("cg-strip"))
        assertTrue("&lt;script&gt;" in first && "<script>" !in first)
        assertTrue(page.indexOf("Extra caption.") > page.indexOf("Extra Deck<span>"))
        assertFalse("Do not show." in page)
        val index = GuideCardIndex.build(book) { if (it == "Third Card") 1 else null }
        assertEquals("cards", index.mentions.single().blockId)
        val stale = GuideCardIndex.build(book, listOf("Replacement"), null, null) { if (it == "Third Card") 1 else null }
        assertTrue(stale.mentions.isEmpty())
    }

    @Test fun overviewOmitsEmptyZonesAndStaleRoleCaptions() {
        val book = guide("fitted", true, mapOf("Starters" to "Obsolete.", "Side Deck" to "Keep this."))
        val page = GuideReadingHtml.render(book, listOf("New Card"), extra = emptyList(), side = listOf("Side Card"))
        assertFalse("Extra Deck" in page || "Original Card" in page || "Obsolete." in page)
        assertTrue("Main Deck (1)" in page && "Side Deck (1)" in page && "Keep this." in page)
        assertFalse("cg-deck-overview" in GuideReadingHtml.render(book, emptyList()))
        assertTrue("Main Deck (2)" in GuideReadingHtml.render(book, null))
        assertEquals(10, guideOverviewColumns(40))
        assertEquals(12, guideOverviewColumns(60))
        assertEquals(listOf(6, 4, 5), listOf(12, 8, 15).map { guideGroupColumns(it, compact = true) })
        assertEquals(8, guideGroupColumns(1, compact = false))
    }

    @Test fun staleRolesDoNotHideNewCardsOrIndexRemovedCardsInAFittedList() {
        val deck = listOf("New Card", "New Card", "Spare Card")
        val fitted = guide("fitted")
        val html = GuideReadingHtml.render(fitted, deck)
        assertTrue("Main Deck<span>3</span>" in html)
        assertFalse("Original Card" in html)
        assertTrue("Starters<span>2</span>" in GuideReadingHtml.render(guide(""), deck))
        val ids = mapOf("Original Card" to 1, "New Card" to 2, "Spare Card" to 3)
        val index = GuideCardIndex.build(fitted, deck) { ids[it] }
        assertEquals(setOf(2, 3), index.mentions.filter { it.blockId == "cards" }.map { it.cardId }.toSet())
    }
}
