package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideFittedCellsTest {
    private fun guide(layout: String) = GuideBook(
        title = "Guide",
        roles = listOf(ReaderGuide.Role("Starters", listOf(ReaderGuide.RoleCard("Original Card", copies = 2)))),
        chapters = listOf(GuideBook.Chapter("deck", "The deck", sections = listOf(
            GuideBook.Section("list", "List", blocks = listOf(Block.Cells("cards", layout))),
        ))),
    )

    @Test fun fittedIsAnOptionalHintOnTheExistingCellsBlock() {
        val original = guide("")
        assertFalse("\"layout\"" in GuideBook.write(original))
        assertEquals(original, GuideBook.read(GuideBook.write(original)))
        val fitted = guide("fitted")
        assertEquals(fitted, GuideBook.read(GuideBook.write(fitted)))
        assertEquals(GuideReadingHtml.render(original, null), GuideReadingHtml.render(fitted, null))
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
