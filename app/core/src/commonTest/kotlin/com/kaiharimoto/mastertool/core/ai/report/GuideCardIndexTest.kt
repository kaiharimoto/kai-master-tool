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

    @Test fun methodologyIsPlainTextAndRegistersNoCards() {
        val book = GuideBook.forExport(sample.copy(methodology = "Checked [[Moon]] and [[Star]] with a reviewer."))
        val publicIndex = GuideCardIndex.build(book) { if (it == "Moon") 42 else null }
        assertNull(publicIndex.id("Moon"))
        assertTrue(publicIndex.mentions.none { it.cardId == 42 })
    }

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

    @Test fun representativePrintAddsOnlyAnOtherwiseMissingCardInItsOwnParagraph() {
        val art = Block.Text("Hold the trap.", id = "art", representativeCard = "  $name  ")
        val blocks = listOf(
            art.copy(id = "prose", text = "Flash, then [[$name]], then SL."),
            art.copy(id = "label", label = "When to use SL"),
            art.copy(id = "link", links = listOf(GuideLink("Watch Flash", "https://example.org/Flash"))),
            art,
            art.copy(id = "alias", representativeCard = "Flash"),
            art.copy(id = "photo", imageAsset = "portrait.webp"),
            art.copy(id = "unknown", representativeCard = "Unknown Flash"),
            art.copy(id = "family", representativeCard = "Star"),
        )
        val book = sample.copy(chapters = listOf(GuideBook.Chapter("c", "Plan", sections = listOf(
            GuideBook.Section("s", "Choices", blocks),
        ))))
        val mentions = GuideCardIndex.build(book) { if (it == name) 41 else null }.mentions
        assertEquals(listOf("prose", "prose", "prose", "label", "link", "art", "alias"), mentions.map { it.blockId })
        assertTrue(mentions.all { it.cardId == 41 && it.name == name })
        assertEquals("When to use SL", mentions.first { it.blockId == "label" }.excerpt)
        assertEquals("Watch Flash", mentions.first { it.blockId == "link" }.excerpt)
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
