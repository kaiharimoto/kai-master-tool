package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideMethodologyHtml
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideReadingHtmlTest {
    @Test fun disclosureNeverTakesAChapterAddress() {
        val draft = GuideBook(
            title = "Example",
            chapters = listOf(GuideBook.Chapter(title = "Guide methodology")),
            methodology = "The author's account.",
        ).withIds()
        val link = GuideMethodologyHtml.link(draft)
        assertTrue("""href="#guide-methodology-note"""" in link)
        assertTrue("""id="guide-methodology-note"""" in GuideReadingHtml.render(draft, null))
    }

    @Test fun methodologyIsOptionalPlainTextWithReaderInitiatedHttpsLinks() {
        val book = book(Block.Text("A line."))
        assertEquals(GuideReadingHtml.render(book, null), GuideReadingHtml.render(book.copy(methodology = "\n "), null))
        val words = """
            <img src=x onerror=alert(1)> & [[A card]]
            </section><script>bad()</script>

            https://example.org/proof?a=1&b=2
            javascript:alert(1)
            https://fake.example@other.example/
            https://bad.example/"onclick="oops
            file:///tmp/file
        """.trimIndent()
        val html = GuideReadingHtml.render(book.copy(methodology = words), null)
        val disclosure = html.substringAfter("""id="guide-methodology"""").substringBefore("</section>")
        assertTrue("&lt;img src=x onerror=alert(1)&gt; &amp; [[A card]]" in disclosure)
        assertTrue("&lt;/section&gt;&lt;script&gt;bad()&lt;/script&gt;" in disclosure)
        assertFalse("<script>" in html || "<img src=x" in html)
        assertEquals(1, Regex("href=").findAll(disclosure).count())
        assertTrue("""href="https://example.org/proof?a=1&amp;b=2"""" in disclosure)
        assertTrue("""rel="noopener noreferrer"""" in disclosure)
        assertTrue("javascript:alert(1)" in disclosure && "file:///tmp/file" in disclosure)
    }

    private fun book(vararg blocks: Block): GuideBook = GuideBook(
        title = "Sample",
        chapters = listOf(GuideBook.Chapter(
            title = "An opener", summary = "Summary",
            sections = listOf(GuideBook.Section(title = "The plan", blocks = blocks.toList())),
        )),
    )

    @Test fun representativePrintUsesTheCardLibraryWithoutRequiringTheNameInProse() {
        val plain = Block.Text("What matters in this matchup.")
        assertFalse("representativeCard" in GuideBook.write(book(plain)))
        val illustrated = plain.copy(representativeCard = "  Alpha  ")
        val guide = book(illustrated)
        assertEquals(guide, GuideBook.read(GuideBook.write(guide)))
        assertEquals(listOf("Alpha"), guide.cards())
        val html = GuideReadingHtml.render(guide, null, art = { if (it == "Alpha") "data:image/png;base64,AAAA" else null })
        assertEquals(1, Regex("cg-representative").findAll(html).count())
        assertTrue("""role="img" aria-label="Alpha"""" in html && plain.text in html)
        assertFalse("cg-representative" in GuideReadingHtml.render(guide, null))
        assertTrue(illustrated.copy(imageAsset = "portrait.webp").cards().isEmpty())
        assertTrue(plain.copy(representativeCard = " ").cards().isEmpty())
    }

    @Test fun comparisonLayoutsRoundTripAndOnlyMarkTheChosenBlocks() {
        val table = Block.Table(listOf("First", "Second"), listOf(listOf("One", "Two"), listOf("Keep", "Pass")))
        val cards = Block.CardNotes(listOf(ReaderGuide.RoleCard("Alpha", "One"), ReaderGuide.RoleCard("Beta", "Two")))
        val plain = book(table, cards)
        val saved = GuideBook.write(plain)
        assertFalse("\"comparison\"" in saved)
        assertEquals(plain, GuideBook.read(saved))
        assertFalse("data-comparison" in GuideReadingHtml.render(plain, null))

        val selected = book(table, table.copy(comparison = true), cards.copy(comparison = true), cards)
        val restored = GuideBook.read(GuideBook.write(selected))
        assertEquals(selected, restored)
        val html = GuideReadingHtml.render(requireNotNull(restored), null, art = { "data:image/png;base64,AAAA" })
        assertEquals(1, Regex("data-comparison=\"table\"><div class=\"cg-table-wrap\"").findAll(html).count())
        assertEquals(1, Regex("data-comparison=\"cards\"><dl class=\"cg-cards\"").findAll(html).count())
        assertEquals(plain.cards(), selected.cards())
        assertEquals(4, Regex("cg-art cg-tile").findAll(html).count())
        val fallback = GuideReadingHtml.render(selected, null)
        assertTrue("<dt>Alpha</dt><dd><p>One</p></dd>" in fallback)
        assertTrue("<td data-label=\"Second\">Pass</td>" in fallback)
    }

    @Test fun comparisonsRevertToOrdinaryLayoutWhenTheShapeChanges() {
        val table = Block.Table(listOf("Pair", "Value"), listOf(listOf("A", "B", "C")), comparison = true)
        val single = Block.CardNotes(listOf(ReaderGuide.RoleCard("A")), comparison = true)
        val changed = book(
            table, table.copy(header = listOf("First", "Second", "Last"), rows = listOf(listOf("A", "B"))),
            table.copy(header = listOf("Only"), rows = listOf(listOf("A"))),
            single, single.copy(cards = single.cards + listOf(ReaderGuide.RoleCard("B"), ReaderGuide.RoleCard("C"))),
        )
        val html = GuideReadingHtml.render(changed, null)
        assertFalse("data-comparison" in html)
        assertTrue("<dt>C</dt>" in html && "<th scope=\"col\">Last</th>" in html)
    }

    @Test fun mobileArtFollowsItsRowAndCanBeRemovedWithoutLeavingEmptySpace() {
        val rows = listOf(listOf("Pair A", "1", "2"), listOf("Pair B", "3", "4"))
        val plain = Block.Table(listOf("Pair", "Count", "Odds"), rows)
        assertFalse("mobileCards" in GuideBook.write(book(plain)))
        val withArt = plain.copy(mobileCards = mapOf("Pair A" to listOf("Alpha", "Alpha", "Beta"), "Old" to listOf("Lost")))
        assertEquals(listOf("Alpha", "Beta"), withArt.cards())
        assertEquals(book(withArt), GuideBook.read(GuideBook.write(book(withArt))))
        val reversed = withArt.copy(rows = rows.reversed())
        val body = GuideReadingHtml.render(book(reversed), null, art = { "data:image/png;base64,AAAA" })
        assertTrue(body.indexOf("Pair B") < body.indexOf("Pair A"))
        assertTrue(body.indexOf("Pair A") < body.indexOf("cg-table-art"))
        assertEquals(2, Regex("cg-print").findAll(body).count())
        assertFalse("Lost" in body)
        assertFalse("cg-table-art" in GuideReadingHtml.render(book(withArt), null))
        assertFalse("cg-table-art" in GuideReadingHtml.render(book(withArt.copy(rows = rows.drop(1))), null,
            art = { "data:image/png;base64,AAAA" }))
    }

    @Test fun sectionLinksResolveByStableIdAndShowTheCurrentTitle() {
        val sample = book(Block.Text("Read [[#an-opener]] and [[#an-opener/the-plan]].")).withIds()
        val chapter = sample.chapters.single()
        val changed = sample.copy(chapters = listOf(chapter.copy(sections = listOf(
            chapter.sections.single().copy(title = "Play through a response"),
        ))))
        val body = GuideReadingHtml.render(changed, null)
        assertTrue("""href="#d-an-opener">An opener</a>""" in body)
        assertTrue("""href="#d-an-opener/the-plan">Play through a response</a>""" in body)
        assertTrue("""<h3 id="d-an-opener/the-plan">Play through a response</h3>""" in body)
    }

    @Test fun semanticHierarchyAndNamedBlocksMatchTheReadingLayout() {
        val sample = book(
            Block.Text("**Their plan:** draw [[A]].\n\n1. Gather\n2. Count\n\n- First\n- Second"),
            Block.Callout("Keep this in mind.", "ruling", "The card"),
            Block.Line(ReaderGuide.Line("An example", steps = listOf(ReaderGuide.Step(
                "First card", "Activate.", "Your Main Phase 1", listOf("Second card"), "Wait.",
            )), endBoard = listOf("A"))),
            Block.Table(listOf("Key", "Other key", "Explanation"), listOf(listOf("5", "2", "A + B"))),
            Block.Table(listOf("First", "Second", "Remarks"), listOf(listOf("Word", "2", "Text"))),
        )
        val body = GuideReadingHtml.render(sample, null)
        assertTrue(body.startsWith("<div class=\"cg-reader new b\"><article class=\"cg-chapter\" id=\"chapter-1\""))
        assertTrue("<h2 id=\"d-an-opener\">An opener</h2>" in body)
        assertTrue("<h3 id=\"d-an-opener/the-plan\">The plan</h3>" in body)
        assertTrue("<strong class=\"cue\">Their plan:</strong><span class=\"explanation\"> draw <span class=\"cg-card\">A</span>.</span>" in body)
        assertTrue("<ol><li>Gather</li><li>Count</li></ol><ul><li>First</li><li>Second</li></ul>" in body)
        assertTrue("<span class=\"subject\">The card</span>" in body)
        assertTrue("<span class=\"phase\">Your Main Phase 1</span>" in body)
        assertTrue("<strong>Stopped by</strong> Second card" in body)
        assertTrue("<strong>End board</strong> A" in body)
        assertEquals(1, Regex("cg-table-wrap numeric").findAll(body).count())
        assertTrue("<td data-label=\"Explanation\">A + B</td>" in body)
    }

    @Test fun readsLiveCountsAndPreservesHandwrittenNotes() {
        val sample = book(
            Block.Odds(listOf(Block.Odds.Row("Role", role = "openers"), Block.Odds.Row("Cards", listOf("A", "A"))), hand = 1),
            Block.Checklist(listOf("Count"), id = "todo"),
        ).copy(roles = listOf(ReaderGuide.Role("Openers", listOf(ReaderGuide.RoleCard("A", copies = 3)))))
        val notes = BookNotes().highlight("todo", true, 1).tick("todo", 0, true, 2).note("todo", "My <note>", 3)
        val first = GuideReadingHtml.render(sample, listOf("A", "B"), notes)
        assertEquals(2, Regex("<dd>50%</dd>").findAll(first).count())
        assertTrue("Highlighted" in first && "Done" in first && "My &lt;note&gt;" in first)
        val next = GuideReadingHtml.render(sample, listOf("A", "B", "C", "D"))
        assertEquals(2, Regex("<dd>25%</dd>").findAll(next).count())
        assertFalse("My &lt;note&gt;" in next)
    }

    @Test fun aMarginNoteSharesItsPassageWithoutMovingOrDuplicatingReferences() {
        val sample = book(
            Block.Text("First paragraph."),
            Block.Callout("First note.", card = "Card A"),
            Block.Text("Next paragraph."),
            Block.Callout("Second note.", card = "Card B"),
            Block.Note("Endnote."),
        )
        val body = GuideReadingHtml.render(sample, null)
        assertEquals(1, Regex("data-margin").findAll(body).count())
        assertTrue("""style="--note-rows:3" data-margin""" in body)
        assertTrue(body.indexOf("First paragraph.") < body.indexOf("First note."))
        assertTrue(body.indexOf("First note.") < body.indexOf("Next paragraph."))
        assertEquals(1, Regex("First note[.]").findAll(body).count())
        for (standalone in listOf(book(Block.Callout("A ruling.")), book(Block.Cells(), Block.Callout("A list.")))) {
            assertFalse("data-margin" in GuideReadingHtml.render(standalone, null))
        }
    }

    @Test fun renderedLabelsAreNotStorageCodesOrManualTitleCase() {
        val labels = mapOf("note" to "Note", "tip" to "Tip", "ruling" to "Ruling", "misplay" to "Common misplay",
            "choke" to "Choke point", "warning" to "Warning", "warn" to "Not ready", "TCG FAQ" to "TCG FAQ")
        for ((code, heading) in labels) {
            val body = GuideReadingHtml.render(book(
                Block.Callout("Body", code), Block.Callout("Second", code, "aBC & X/Y"),
                Block.Callout("Card only", "", "aBC & X/Y"),
            ), null)
            assertTrue("<h4>$heading</h4>" in body && "<h4>$heading<span" in body, code)
            assertEquals(2, Regex(">aBC &amp; X/Y</span>").findAll(body).count())
            assertEquals(1, Regex("class=\"dot\"").findAll(body).count())
        }
        val claims = GuideReadingHtml.render(book(Block.Claim("Read the card."), Block.Claim("Check.", "weakness")), null)
        assertTrue("<h4>Strength</h4>" in claims && "<h4>Weakness</h4>" in claims)
    }

    @Test fun proseCalloutsAndCardNotesShareArtWithoutAFieldOrStepper() {
        val card = "A & B"
        val uri = "data:image/png;base64,AQ=="
        val sample = book(
            Block.Text("Play [[A & B]]."),
            Block.Callout("See [[A & B]].", "note", card),
            Block.CardNotes(listOf(ReaderGuide.RoleCard(card, "Keep.", 2), ReaderGuide.RoleCard("Missing", "Read."))),
            Block.Odds(listOf(Block.Odds.Row("First", listOf(card)))),
        )
        val body = GuideReadingHtml.render(sample, listOf(card), art = { if (it == card) uri else null })
        assertEquals(1, body.split(uri).size - 1)
        assertEquals(5, Regex("<use href=\"#p1\"").findAll(body).count())
        assertEquals(2, Regex("cg-art cg-tile").findAll(body).count())
        assertEquals(2, Regex("cg-art cg-inline").findAll(body).count())
        assertTrue("data-card=\"A &amp; B\"" in body && "<dt>Missing</dt>" in body)
        assertTrue("<image id=\"p1\"" in body && "</svg>Note" in body)
        val noArt = GuideReadingHtml.render(sample, null)
        assertFalse("<use " in noArt || "<image " in noArt)
        assertTrue("A &amp; B × 2" in noArt)
    }

    @Test fun onlyTheFirstSetActionInBodyWordsGetsABack() {
        val sample = book(Block.Text("[[Set Rotation]] **Set** it. Set another.\n\nA set of cards.", label = "Set"))
        val back = "data:image/jpeg;base64,Ag=="
        val body = GuideReadingHtml.render(sample, null, marks = BookMarks.TERMS, back = back)
        assertEquals(1, body.split("cg-art cg-set").size - 1)
        assertTrue("</svg>Set</strong>" in body && "<h4>Set</h4>" in body)
        assertFalse("cg-set" in GuideReadingHtml.render(sample, null, back = back))
    }

    @Test fun printedDeckAndLineRetainCopiesSetCardsAndMissingNames() {
        val sample = book(Block.Cells(), Block.Line(ReaderGuide.Line("Resolve", steps =
            listOf(ReaderGuide.Step("Trap", "Put it down.", stoppedBy = listOf("Response"))),
            endBoard = listOf("One"), endSet = listOf("Trap")))).copy(
                roles = listOf(ReaderGuide.Role("Start", listOf(ReaderGuide.RoleCard("One", copies = 1)))),
            )
        val body = GuideReadingHtml.render(sample, listOf("One", "One"),
            art = { if (it == "Unavailable") null else "data:image/jpeg;base64,Ag==" },
            extra = listOf("Extra"), side = listOf("Unavailable"), back = "data:image/png;base64,AQ==",
            kind = { if (it == "Trap") 'T' else 'M' })
        assertEquals(3, Regex("class=\"cg-deck-row\"").findAll(body).count())
        assertEquals(3, Regex("data-card=\"One\"").findAll(body).count())
        assertTrue("Extra Deck" in body && "Side Deck" in body && "Unavailable" in body)
        assertTrue("data-card=\"Response\"" in body && "data:image/png;base64,AQ==" in body)
    }

    @Test fun guideCopyAndAttributesStayDataAndImagesStayOffline() {
        val sample = book(
            Block.Text("**<b>** [[<img>]] <script>alert(1)</script> [[#=broken]]", id = "x\" onload=\"go"),
            Block.Table(listOf("<header>\""), listOf(listOf("<cell>"))),
            Block.Board(up = listOf("A", "B")),
        ).copy(sources = listOf("</footer><script>bad</script>"))
        val body = GuideReadingHtml.render(sample, null, art = {
            if (it == "A") "https://example.invalid/a.png" else "data:image/png;base64,AQ=="
        })
        assertFalse("<script>" in body || " onload=\"" in body || "example.invalid" in body)
        assertTrue("&lt;script&gt;" in body)
        assertTrue("&lt;header&gt;&quot;" in body)
        assertTrue("<strong>&lt;b&gt;</strong>" in body)
        assertTrue("data:image/png;base64,AQ==" in body)
    }

    @Test fun textbookKeepsBlockAnchorsNotesGlossaryAndComputedDeckData() {
        val sample = BookSample.textbook.withIds()
        val body = GuideReadingHtml.render(
            sample, BookSample.textbookMain, extra = BookSample.cannonsExtra,
            marks = BookMarks(stats = BookSample.cannonsStats),
        )
        assertEquals(sample.chapters.size, Regex("<article ").findAll(body).count())
        for (block in sample.chapters.flatMap { it.sections }.flatMap { it.blocks }) {
            assertTrue("id=\"d-${block.id}\"" in body, block.id)
        }
        assertTrue("One-Star Wisp" in body && "Seven-Star Dragon" in body)
        assertTrue("Worked example" in body && "55%–69%" in body)
        assertTrue("Glossary" in body && "href=\"#d-glossary/grind\"" in body)
        assertTrue("/notes\"" in body)
        val anchors = Regex(""" id="([^"]+)"""").findAll(body).map { it.groupValues[1] }.toSet()
        for (link in Regex("""href="#([^"]+)"""").findAll(body)) assertTrue(link.groupValues[1] in anchors, link.value)
    }
}
