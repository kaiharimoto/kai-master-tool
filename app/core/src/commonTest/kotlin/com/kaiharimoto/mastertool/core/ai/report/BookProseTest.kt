package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookProse
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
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
}
