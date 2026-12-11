package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideReadingHtmlTest {
    private fun book(vararg blocks: Block): GuideBook = GuideBook(
        title = "Sample",
        chapters = listOf(GuideBook.Chapter(
            title = "An opener", summary = "Summary",
            sections = listOf(GuideBook.Section(title = "The plan", blocks = blocks.toList())),
        )),
    )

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
