package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookMark
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.RecordingInk
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The guide's terms and their symbols (2026-12, `docs/guide/FORMAT.md` §3): ink only, found by name, cards first. */
class BookGlossaryTest {
    @Test
    fun theGlossaryIsKaisSixteenAsDrawn() {
        // FORMAT.md §3, approved 3 Dec 2026: no symbol kai has not seen.
        assertEquals(
            listOf(
                "main-phase", "battle-phase", "end-phase", "hand", "deck", "graveyard", "normal-summon", "special-summon", "set",
                "search", "activate", "negate", "starter", "extender", "hand-trap", "brick",
            ),
            BookGlossary.terms.map { it.id },
        )
        assertNull(BookGlossary.find("Standby Phase"), "a term kai has not approved is words")
        assertNull(BookGlossary.find("banished"))
    }

    @Test
    fun everyNameIsOneTermAndEveryIdOne() {
        val names = BookGlossary.terms.flatMap { t -> t.names.map { it.lowercase() } }
        assertEquals(names.size, names.toSet().size, "a name is one term: ${names.groupBy { it }.filter { it.value.size > 1 }.keys}")
        val ids = BookGlossary.terms.map { it.id }
        assertEquals(ids.size, ids.toSet().size)
        BookGlossary.Kind.entries.forEach { k -> assertTrue(BookGlossary.terms.any { it.kind == k }, "a $k at least") }
    }

    @Test
    fun aTermIsFoundByAnyOfItsNamesCaseAndPluralAside() {
        assertEquals("hand-trap", BookGlossary.find("Hand Trap")?.id)
        assertEquals("hand-trap", BookGlossary.find("hand traps")?.id)
        assertEquals("starter", BookGlossary.find("Starters")?.id)
        assertEquals("graveyard", BookGlossary.find("GY")?.id)
        assertEquals("special-summon", BookGlossary.find("special  summon")?.id)
        assertEquals("main-phase", BookGlossary.find("Main Phase 1")?.id)
        assertEquals("negate", BookGlossary.find("negates")?.id)
        assertNull(BookGlossary.find("Arianna the Labrynth Servant"))
        assertNull(BookGlossary.find(""))
    }

    @Test
    fun everySymbolIsInkOnlyAndInsideItsSquare() {
        BookGlossary.terms.forEach { t ->
            val ink = RecordingInk()
            t.draw(ink, 10f, 20f, 14f)
            val d = ink.drawing(40f, 40f)
            assertTrue(d.ops.isNotEmpty(), "${t.id} draws something")
            fun walk(ops: List<Drawing.Op>): List<Drawing.Op> = ops.flatMap { o ->
                when (o) {
                    // What is clipped is held by its clip: the clip itself must be inside the square.
                    is Drawing.Clip -> listOf(Drawing.StrokeRect(o.x, o.top, o.w, o.h, 0f, 1f, null)) + walk(o.ops).filter { it is Drawing.Card || it is Drawing.Artwork || it is Drawing.Text }
                    is Drawing.Faded -> walk(o.ops)
                    else -> listOf(o)
                }
            }
            val all = walk(d.ops)
            // Card art is the guide's only colour: a symbol has none, and no words (none under 11, none at all) — but Set, whose
            // symbol is the Duel table's card back (kai's own art).
            assertTrue(all.none { it is Drawing.Card || it is Drawing.Artwork || it is Drawing.Text }, "${t.id}: ink only")
            assertEquals(t.id == "set", all.any { it is Drawing.Back }, "${t.id}: the card back is Set's alone")
            all.forEach { o ->
                val box = when (o) {
                    is Drawing.FillRect -> listOf(o.x, o.top, o.x + o.w, o.top + o.h)
                    is Drawing.StrokeRect -> listOf(o.x, o.top, o.x + o.w, o.top + o.h)
                    is Drawing.Line -> listOf(minOf(o.x1, o.x2), minOf(o.top1, o.top2), maxOf(o.x1, o.x2), maxOf(o.top1, o.top2))
                    else -> null
                } ?: return@forEach
                assertTrue(box[0] >= 9.5f && box[1] >= 19.5f && box[2] <= 24.5f + 3f && box[3] <= 34.5f + 3f, "${t.id}: $o outside its square")
            }
        }
    }

    @Test
    fun aNameIsACardFirstThenADeckThenATerm() {
        val marks = BookMarks(
            card = { n -> if (n.equals("ash blossom", true)) "Ash Blossom & Joyous Spring" else if (n == "Set") "Set (a card named so)" else null },
            deck = { n -> if (n == "Snake-Eye") "Snake-Eye Ash" else null },
        )
        assertEquals(BookMark.Card("ash blossom", "Ash Blossom & Joyous Spring"), marks.resolve("ash blossom"))
        assertEquals(BookMark.Deck("Snake-Eye", "Snake-Eye Ash"), marks.resolve("Snake-Eye"))
        assertEquals("hand-trap", (marks.resolve("hand trap") as BookMark.Term).term.id)
        // A card named like a term is a card.
        assertTrue(marks.resolve("Set") is BookMark.Card)
        assertNull(marks.resolve("Nothing at all"))
        assertNull(BookMarks.NONE.resolve("hand trap"), "no marks: words as they were")
        assertNotNull(BookMarks.TERMS.resolve("hand trap"))
    }

    @Test
    fun aThumbnailIsTwelveByAPrintedCardsShapeAndADeckNeverReadsAsACard() {
        fun arts(d: Drawing) = d.flat().filterIsInstance<Drawing.Artwork>()
        val card = BookMarks.drawing(BookMark.Card("A", "A", "effect"))
        assertEquals(12f, card.width)
        assertEquals(17.5f, card.height, 0.01f)
        assertEquals(1, arts(card).size, "the square art between two bands")
        assertEquals(2, card.flat().filterIsInstance<Drawing.FillRgb>().size, "a band above, a deeper one below, nothing at the sides")
        assertTrue(card.ops.all { it is Drawing.Group && it.kind == "mark" }, "a mark is drawn as a mark")
        val deck = BookMarks.drawing(BookMark.Deck("Labrynth", "Lady Labrynth of the Silver Castle"))
        assertEquals(2, arts(deck).size, "a deck's cover twice, as a stack")
        // kai's mockup: 16 × 19 on a 24 line.
        assertEquals(16f, deck.width, 0.1f)
        assertEquals(19f, deck.height, 0.01f)
        assertTrue(arts(deck).all { it.x >= -0.01f && it.top >= -0.01f && it.x + it.w <= deck.width + 0.01f && it.top + it.h <= deck.height + 0.01f }, "the stack inside its box")
    }
}
