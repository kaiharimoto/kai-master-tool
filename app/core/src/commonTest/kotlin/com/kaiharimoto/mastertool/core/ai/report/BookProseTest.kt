package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookProse
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookStyle
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.JsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The prose pass (DECISIONS 2026-12-08): a chapter's words rewritten for how they read, and code holding every number, card
 * name, reference, quote, id and non-prose field as it was. Short or long is the writer's; what changes is the app's to judge.
 */
class BookProseTest {
    private val book = BookSample.textbook
    private val ctx = BookWriter.Context({ it }, null, 2000L)
    private val chapter = book.chapters.first { it.id == "argument" }

    private fun json(c: GuideBook.Chapter): JsonObject = GuideBook.json.encodeToJsonElement(GuideBook.Chapter.serializer(), c) as JsonObject

    /** [chapter] with its first claim's mechanism replaced by [mechanism]. */
    private fun withMechanism(mechanism: String): GuideBook.Chapter = chapter.copy(
        sections = chapter.sections.mapIndexed { i, s ->
            if (i != 0) s else s.copy(blocks = s.blocks.map { b -> if (b is Block.Claim) b.copy(mechanism = mechanism) else b })
        },
    )

    private val claim = chapter.sections[0].blocks.filterIsInstance<Block.Claim>().first()

    @Test
    fun aRewriteThatKeepsEveryFactIsKeptWithItsIdsAndStamps() {
        val reworded = withMechanism(
            "Each trap that resolves brings the next: [[Lady Labrynth of the Silver Castle]] sets one from the Deck whenever a Normal Trap leaves the field.",
        ).copy(summary = "The case for the deck, claim by claim: how each one works, what shows it, and what it means at the table.")
        assertEquals(emptyList(), BookProse.check(chapter, reworded))
        val r = BookWriter.reviseProse(book, json(reworded), ctx)
        assertTrue(r.ok, r.message)
        val kept = r.book.chapters.first { it.id == "argument" }
        assertEquals(chapter.sections.flatMap { s -> s.blocks.map { it.id } }, kept.sections.flatMap { s -> s.blocks.map { it.id } }, "the person's notes keep to their blocks")
        assertEquals(chapter.deckPrint, kept.deckPrint)
        assertTrue("whenever a Normal Trap" in (kept.sections[0].blocks.first { it is Block.Claim } as Block.Claim).mechanism)
    }

    /** B22: a better title was dropped, and the pass said it had kept every word. */
    @Test
    fun aBetterChapterTitleIsKeptAndOneThatChangesAFactIsRefused() {
        val r = BookWriter.reviseProse(book, json(chapter.copy(title = "What makes the deck work")), ctx)
        assertTrue(r.ok, r.message)
        val kept = r.book.chapters.first { it.id == "argument" }
        assertEquals("What makes the deck work", kept.title)
        assertTrue("1 of its blocks and titles" in r.message && "What makes the deck work" in r.message, r.message)
        // One left out is no title taken away.
        assertEquals(chapter.title, BookProse.kept(chapter, chapter.copy(title = "")).title)
        assertEquals(emptyList(), BookProse.check(chapter, chapter.copy(title = " ")))
        val numbered = chapter.copy(title = "Three reasons, 74% of hands")
        assertTrue(BookProse.check(numbered, numbered.copy(title = "Three reasons, 75% of hands")).any { "title" in it && "74" in it })
        // Nor another chapter's: a chapter is found by its title too.
        val other = book.chapters.first { it.id != "argument" }.title
        val taken = BookWriter.reviseProse(book, json(chapter.copy(title = other)), ctx)
        assertFalse(taken.ok)
        assertTrue(other in taken.message, taken.message)
    }

    @Test
    fun aNumberACardAReferenceOrAQuoteChangedIsRefused() {
        // A card gone.
        assertTrue(BookProse.check(chapter, withMechanism("Every trap that resolves sets the next one from the Deck.")).any { "Lady Labrynth" in it })
        // A number in the words changed (the evidence's "ten" is a word and free; a digit is a fact).
        val evidence = chapter.copy(sections = chapter.sections.mapIndexed { i, s ->
            if (i != 0) s else s.copy(blocks = s.blocks.map { b -> if (b is Block.Claim) b.copy(evidence = b.evidence.replace("[[#fig-starters]]", "the figure")) else b })
        })
        assertTrue(BookProse.check(chapter, evidence).any { "#fig-starters" in it }, "a reference is a fact of the chapter")
        assertEquals(listOf("74", "658,008", "0.1494"), BookProse.numbers("74% of 658,008 hands, or 0.1494."))
        assertTrue(BookProse.prose("x", "Three copies: 34% of hands.", "Three copies: 35% of hands.")!!.contains("“34”"))
        assertTrue(BookProse.prose("x", "It says \"banish all cards they control\".", "It banishes their board.")!!.contains("quote"))
        assertTrue(BookProse.prose("x", "A guess (estimate): about half.", "About half.")!!.contains("estimate"))
        // A number inside a card's name is the name's, not a number.
        assertEquals(emptyList(), BookProse.numbers("[[Number 39: Utopia]] attacks."))
    }

    @Test
    fun anythingButWordsChangedIsRefused() {
        val ids = chapter.copy(sections = chapter.sections.mapIndexed { i, s -> if (i != 0) s else s.copy(blocks = s.blocks.map { b -> if (b is Block.Claim) b.copy(id = "new") else b }) })
        assertTrue(BookProse.check(chapter, ids).any { "id changed" in it })
        val kind = chapter.copy(sections = chapter.sections.mapIndexed { i, s -> if (i != 0) s else s.copy(blocks = s.blocks.map { b -> if (b is Block.Claim) b.copy(kind = "weakness") else b }) })
        assertTrue(BookProse.check(chapter, kind).any { "only its words may change" in it }, "a claim's kind is not prose")
        val fewer = chapter.copy(sections = chapter.sections.mapIndexed { i, s -> if (i != 0) s else s.copy(blocks = s.blocks.dropLast(1)) })
        assertTrue(BookProse.check(chapter, fewer).any { "keeps every block" in it })
        // A chart's data, a formula and a line's steps are not prose.
        val maths = book.chapters.first { it.title == "The mathematics of the deck" }
        val formula = maths.copy(sections = maths.sections.map { s -> s.copy(blocks = s.blocks.map { b -> if (b is Block.Formula) b.copy(math = b.math.replace("D - c", "D - c + 1")) else b }) })
        assertTrue(BookProse.check(maths, formula).isNotEmpty())
        assertFalse(BookWriter.reviseProse(book, json(formula), ctx).ok)
        // And only a chapter already written can be reworded.
        assertFalse(BookWriter.reviseProse(GuideBook("x", chapters = listOf(GuideBook.Chapter(title = "Planned"))), json(GuideBook.Chapter(title = "Planned")), ctx).ok)
        assertTrue(claim.claim.isNotBlank())
    }

    @Test
    fun aPassReadsTheOneStyleAndReportsItsMeasuresNeverGatesOnThem() {
        // The pass's read: the chapter, then what to do, then the shared writing style.
        val read = BookWriter.readChapter(book, chapter.id, forProse = true)
        assertTrue(read.ok && read.message.startsWith("{") && "revise_prose" in read.message, read.message)
        assertEquals(BookWriter.readChapter(book, chapter.id).message, read.message.substringBefore("\n\nRewrite"))
        assertTrue(BookStyle.full().isNotBlank() && BookStyle.full() in read.message)
        assertTrue(BookStyle.EDITORIAL in read.message)
        assertTrue(BookStyle.EDITORIAL in com.kaiharimoto.mastertool.core.ai.skills.DeckSkills.WRITE_GUIDE)
        assertTrue("sentence case" in BookStyle.EDITORIAL && "printed card names" in BookStyle.EDITORIAL)

        // Paragraphs are prose only: the claim's words, never a card count or a chart's data.
        val paragraphs = BookProse.paragraphs(chapter)
        assertTrue(claim.claim in paragraphs && claim.mechanism in paragraphs, paragraphs.toString())
        assertTrue(paragraphs.none { it.startsWith("{") })

        // A kept pass reports its measures.
        val reworded = withMechanism("Each trap that resolves brings the next: [[Lady Labrynth of the Silver Castle]] sets one from the Deck whenever a Normal Trap leaves the field.")
        val r = BookWriter.reviseProse(book, json(reworded), ctx)
        assertTrue(r.ok, r.message)
        assertTrue("Style measures" in r.message, r.message)
        assertTrue("style v${BookStyle.version}" in r.message, r.message)
    }

    @Test
    fun throughTheToolAPassNamesTheBaseItsReadGave() {
        // REDTEAM S3 on main: a whole chapter is rewritten only from a read to its end. The prose pass rewrites a whole
        // chapter's words, so it names the base too.
        val reworded = withMechanism("Each trap that resolves brings the next: [[Lady Labrynth of the Silver Castle]] sets one from the Deck whenever a Normal Trap leaves the field.")
        fun call(base: String?) = ReaderGuideTool.run(
            book,
            JsonObject(buildMap {
                put("action", JsonPrimitive("revise_prose"))
                put("chapter", json(reworded))
                if (base != null) put("base", JsonPrimitive(base))
            }),
            ctx,
        )
        val none = call(null)
        assertFalse(none.ok)
        assertTrue("base" in none.message, none.message)
        assertFalse(call("0000000000000000").ok)
        val kept = call(GuidePages.stamp(chapter))
        assertTrue(kept.ok, kept.message)
    }

    @Test
    fun aChapterOfThousandsOfNumbersIsReadToItsEnd() {
        val many = List(20_000) { "1" }.joinToString(",")
        assertEquals(listOf(many, "0.1494", "658,008", "3"), BookProse.numbers("$many, then 0.1494 of 658,008. And 3."))
        // And what a guide says of itself every day, as it was read before.
        val said = "Open it in 74.5% of 1,000,000 hands (0.1494 of 658,008), on turn 2. With 3 copies, 1.5, 2.5 or 3.5 a game; see 1.2.3, 5..6, 7,,8 and 9, 10."
        assertEquals(listOf("74.5", "1,000,000", "0.1494", "658,008", "2", "3", "1.5", "2.5", "3.5", "1.2.3", "5", "6", "7", "8", "9", "10"), BookProse.numbers(said))
    }
}
