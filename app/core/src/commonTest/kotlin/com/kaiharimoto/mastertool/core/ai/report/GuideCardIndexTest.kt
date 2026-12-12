package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.*
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import kotlin.test.*

class GuideCardIndexTest {
    private val name = "Big Star's Light"
    private val sample = GuideBook(
        "Star",
        cardAliases = mapOf("Star's Light" to name, "Flash" to name, "SL" to name, "Constellations" to "Star"),
        archetypes = mapOf("Star" to "This family returns a card to hand."),
        chapters = listOf(
            GuideBook.Chapter("c", "Star choices", sections = listOf(
                GuideBook.Section("s", "Open with Flash", listOf(
                    Block.Text("Use [[Big Star's Light]]. This is SL.", id = "b"),
                    Block.Table(listOf("Opening"), listOf(listOf("Star’s Light")), id = "t"),
                    Block.Callout("Star cards.", "note", name, "a"),
                )),
            )),
            GuideBook.Chapter("swarm-progress", "Not for export", sections = listOf(
                GuideBook.Section("p", "Private", listOf(Block.Text("Private [[Moon]].", id = "hidden"))),
            )),
        ),
    )
    private val index = GuideCardIndex.build(GuideBook.forExport(sample)) { if (it == name) 41 else null }

    @Test fun longestKnownNamesWinAndUnrelatedWordsStayPlain() {
        val words = "Star, Big Star’s Light, FLASH, Flashing, starlight, Star's Light, SL. Constellations!"
        val matches = index.matches(words)
        assertEquals(listOf("Star", "Big Star’s Light", "FLASH", "Star's Light", "SL", "Constellations"),
            matches.map { words.substring(it.start, it.end) })
        assertEquals(listOf(-1, 41, 41, 41, 41, -1), matches.map { it.cardId })
        assertEquals("Star", index.archetypes[-1])
        assertTrue(index.matches("Flashback and SLY [[#Flash]] [[^Star]] [[Other Star]]").isEmpty())
        assertEquals(41, index.id("star’S light"))
        val ambiguous = GuideCardIndex.build(sample.copy(cardAliases = mapOf("X" to name, "x" to "Moon"))) {
            when (it) { name -> 41; "Moon" -> 42; else -> null }
        }
        assertNull(ambiguous.id("X"))
    }

    @Test fun nativePassagesIncludeHeadingsAndTableCells() {
        assertEquals(listOf("", "b", "b", "t", "a"), index.mentions.filter { it.cardId == 41 }.map { it.blockId })
        assertTrue(index.mentions.all { it.chapterId == "c" && it.excerpt.isNotBlank() })
    }

    @Test fun publicCatalogIsEscapedAndContainsOnlyRenderedCardsAndFamilies() {
        val book = GuideBook.forExport(sample)
        val cards = listOf(
            Card(CardId(41), name, "Xyz Monster", "xyz", "Do this. </script><img onerror=\"run()\">", level = 7, atk = 0),
            Card(CardId(42), "Moon", "Trap Card", "trap", "Private details"),
        ).associateBy { it.name }
        val links = GuideCardLinks(book, listOf("Moon"), cards::get)
        val page = GuideReadingHtml.render(book, null, links = links)
        assertEquals(5, page.split("data-card-id=\"41\"").size - 1)
        assertEquals(2, page.split("data-card-id=\"-1\"").size - 1)
        assertTrue("Rank 7" in page && "ATK 0" in page && "family returns" in page)
        assertFalse("Private details" in page || "Private [[" in page || "<img onerror" in page)
        assertEquals(1, page.split("</script>").size - 1)
        assertEquals(1, page.split("Do this.").size - 1)
        assertTrue(">Star’s Light</span>" in page)
    }
}
