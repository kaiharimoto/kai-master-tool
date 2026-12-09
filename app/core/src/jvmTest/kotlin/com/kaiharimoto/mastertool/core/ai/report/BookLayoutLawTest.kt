package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookSlides
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.Shape
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The guide's law of space (FORMAT.md §2, kai, 4 Dec: "I even caught a formatting error"): on every grid — the phone, the
 * desk's scroll and the slides' words — no two runs of words in one drawing overlap, and nothing a drawing holds reaches
 * outside its piece: never shrink, never clip. Held on the sample book and on a book written to break it: long line names,
 * long chapter titles, long matchup names, long card names in the engine, a table too wide for the phone.
 */
class BookLayoutLawTest {
    private val faces = GuideTestType.faces

    /** A layout: its grid, the slides' aside, and the scroll's spacing (kai's board B) or none for a page. */
    private data class Lay(val g: BookGrid, val aside: Boolean = false, val scroll: BookFlow.Scroll? = null, val name: String = g.name)

    private val grids = listOf(
        Lay(BookGrid.PHONE), Lay(BookGrid.DESK), Lay(BookSlides.WORDS, aside = true),
        Lay(BookGrid.PHONE, scroll = BookFlow.Scroll.PHONE, name = "phone scroll"),
        Lay(BookGrid.DESK, scroll = BookFlow.Scroll.DESK, name = "desk scroll"),
        Lay(BookGrid.DESK, scroll = BookFlow.Scroll.WIDE, name = "wide desk"),
    )

    @Test
    fun theSampleKeepsItsSpace() = grids.forEach { check(BookSample.labrynth, it, "sample") }

    @Test
    fun aBookWrittenToBreakItKeepsItsSpace() = grids.forEach { check(stress, it, "stress") }

    @Test
    fun theTextbooksBlocksKeepTheirSpace() = grids.forEach { check(BookSample.textbook, it, "textbook") }

    @Test
    fun theSampleHasALineWhoseNameWraps() {
        // The case kai caught, kept in the sample so the studio and the HTML show it.
        val flow = BookFlow.of(faces, BookSample.labrynth)
        val names = BookSample.labrynth.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Line>().map { it.line.name }
        assertTrue(names.any { flow.pen.lineCount(it, BookGrid.PHONE.span(5), BookGrid.PHONE.type.big) > 1 }, "$names")
    }

    @Test
    fun theDeckListIsEveryCopyAsPrintedCardsWithTheExtraAndSideDecks() {
        val book = BookSample.labrynth
        val extra = listOf("Gruesome Grave Squirmer", "Gruesome Grave Squirmer", "Muckraker From the Underworld")
        val side = listOf("Dimension Shifter", "Rescue-ACE Impulse", "Dimension Shifter")
        grids.filter { it.scroll == null }.forEach { (g, aside) ->
            val flow = BookFlow.of(faces, book, grid = g, aside = aside, extra = extra, side = side)
            val cells = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Cells>().single()
            val items = flow.block(cells)
            assertTrue(items.size == book.roles.size + 2, "${g.name}: a role a list, then the Extra and Side Decks")
            val cards = items.flatMap { i -> i.pieces.flatMap { it.drawing.flat().filterIsInstance<Drawing.Card>() } }
            val copies = book.roles.sumOf { r -> r.cards.sumOf { maxOf(1, it.copies) } } + extra.size + side.size
            assertTrue(cards.size == copies, "${g.name}: every copy, ${cards.size} of $copies")
            cards.forEach { assertTrue(it.w == g.column, "${g.name}: printed a column wide") }
            // Copies of a card stand together: the side's two Shifters beside each other.
            val sideCards = items.last().pieces.flatMap { it.drawing.flat().filterIsInstance<Drawing.Card>() }.map { it.name }
            assertTrue(sideCards == listOf("Dimension Shifter", "Dimension Shifter", "Rescue-ACE Impulse"), "$sideCards")
            // A row a piece, so a page breaks between rows: never more than the grid's columns in one.
            items.forEach { i -> i.pieces.forEach { p -> assertTrue(p.drawing.flat().count { it is Drawing.Card } <= g.columns) } }
        }
    }

    @Test
    fun aWordTooWideBreaksWithAHyphen() {
        val fits: (String) -> Boolean = { it.length <= 9 }
        listOf("Destructive" to "Destruc-", "Simultaneous" to "Simulta-").forEach { (word, head) ->
            val k = BookFlow.hyphenAt(word, fits)!!
            assertTrue(word.substring(0, k) + "-" == head, "$word: ${word.substring(0, k)}-")
        }
    }

    /**
     * Every piece the flow lays out for [book] on [lay]: the cover's, each chapter's opener and sections (and what stands in
     * the wide desk's margin beside them), every board after a step.
     */
    private fun pieces(book: GuideBook, lay: Lay): List<Pair<String, BookFlow.Piece>> {
        val g = lay.g
        // The Extra Deck the textbook's Cannons table and stepper are worked out from, with the cards' stats; the main deck its
        // Small World table is (every copy of the book's roles).
        val main = book.roles.flatMap { r -> r.cards.flatMap { c -> List(c.copies) { c.card } } }.ifEmpty { null }
        val flow = BookFlow.of(
            faces, book, main, grid = g, aside = lay.aside, marks = BookMarks(card = { it }, stats = BookSample.cannonsStats),
            extra = listOf("Muckraker From the Underworld") + BookSample.cannonsExtra, side = listOf("Dimension Shifter"), scroll = lay.scroll,
        )
        val out = mutableListOf<Pair<String, BookFlow.Piece>>()
        out += "cover head" to flow.coverHead()
        out += "cover" to flow.coverTop(BookPdf.hero(book))
        flow.coverFigure()?.let { out += "cover figure" to it }
        out += "contents" to flow.contents(book.chapters) { "12" }
        out += "running head" to flow.runningHead(1, book.chapters.first().title, "3 / 9")
        flow.chapters().forEach { ch ->
            ch.opener.forEach { i -> i.pieces.forEach { out += "${ch.title}: opener" to it } }
            ch.sections.forEach { s ->
                s.items.forEach { i ->
                    i.pieces.forEach { out += "${s.title}: ${i.block?.let { it::class.simpleName }}" to it }
                    i.side?.pieces?.forEach { out += "${s.title}: beside ${i.block?.let { it::class.simpleName }}" to it }
                }
            }
        }
        flow.glossary().forEach { i -> i.pieces.forEach { out += "glossary" to it } }
        book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Line>().filter { flow.hasBoard(it) }.forEach { b ->
            b.line.steps.indices.forEach { k -> flow.lineBoard(b, k).pieces.forEach { out += "${b.line.name}: board after ${k + 1}" to it } }
        }
        return out
    }

    private class Box(val what: String, val l: Float, val t: Float, val r: Float, val b: Float)

    private fun check(book: GuideBook, lay: Lay, name: String) {
        val g = lay.g
        val all = pieces(book, lay)
        assertTrue(all.size > 10)
        all.forEach { (where, p) ->
            val d = p.drawing
            val at = "$name on ${lay.name}, $where"
            val words = d.flat().filterIsInstance<Drawing.Text>().map { t ->
                val face = faces.byWeight.getValue(t.weight)
                // The run's ink: from a little over its capital's top to its descender (Instrument Sans: 250 of 1000).
                Box("“${t.text}”", t.x, t.baseline - face.capHeight(t.size) - 0.1f * t.size, t.x + face.width(t.text, t.size, t.tracking), t.baseline + 0.25f * t.size)
            }
            words.forEachIndexed { i, a ->
                words.drop(i + 1).forEach { b ->
                    val across = minOf(a.r, b.r) - maxOf(a.l, b.l)
                    val down = minOf(a.b, b.b) - maxOf(a.t, b.t)
                    assertTrue(across <= 0.5f || down <= 1f, "$at: ${a.what} and ${b.what} overlap (${across} across, ${down} down)")
                }
            }
            (words + drawn(d)).forEach { b ->
                assertTrue(b.b <= d.height + 0.01f, "$at: ${b.what} reaches ${b.b}, under the piece's ${d.height}")
                assertTrue(b.r <= d.width + 0.5f && b.l >= -0.01f, "$at: ${b.what} runs from ${b.l} to ${b.r}, outside the piece's ${d.width}")
            }
            // Nor above its top (2026-12-08): a formula's numerator drawn there would be lost under whatever stands above. A
            // word by its capital's top (frame A hangs capitals from the line), anything drawn by its own edge.
            d.flat().filterIsInstance<Drawing.Text>().forEach { t ->
                val top = t.baseline - faces.byWeight.getValue(t.weight).capHeight(t.size)
                assertTrue(top >= -0.5f, "$at: “${t.text}” starts at $top, above the piece's top")
            }
            // A name's mark and its art stand a little over the capital by design (BookMarks.draw), into the gap above; a
            // figure's marks and a formula's bars and brackets (the "figure" and "math" groups) never do.
            fun groups(ops: List<Drawing.Op>): List<Drawing.Op> = ops.flatMap { o ->
                when {
                    o is Drawing.Group && (o.kind == "figure" || o.kind == "math") -> o.ops
                    o is Drawing.Group -> groups(o.ops)
                    o is Drawing.Clip -> groups(o.ops)
                    o is Drawing.Faded -> groups(o.ops)
                    else -> emptyList()
                }
            }
            drawn(Drawing(d.width, d.height, groups(d.ops))).forEach { b -> assertTrue(b.t >= -0.5f, "$at: ${b.what} starts at ${b.t}, above the piece's top") }
            assertTrue(d.flat().none { it is Drawing.Text && it.text.endsWith("…") }, "$at: a word cut with …")
        }
    }

    /** What a drawing paints that is not words: cards, art, marks, the engine's edges. */
    private fun drawn(d: Drawing): List<Box> = d.flat().mapNotNull { o ->
        when (o) {
            is Drawing.Card -> Box("card ${o.name}", o.x, o.top, o.x + o.w, o.top + o.h)
            is Drawing.Artwork -> Box("art ${o.name}", o.x, o.top, o.x + o.w, o.top + o.h)
            is Drawing.FillRgb -> Box("a mark", o.x, o.top, o.x + o.w, o.top + o.h)
            // A designer's visual's boxes (DESIGNER.md §4): never under a word, never past the piece.
            is Drawing.Paint -> Box("a visual's box", o.x, o.top, o.x + o.w, o.top + o.h)
            // A chart's bars and whiskers, a formula's bar (TEXTBOOK.md): inside the piece like everything else.
            is Drawing.FillRect -> Box("a box", o.x, o.top, o.x + o.w, o.top + o.h)
            is Drawing.StrokeRect -> Box("a box", o.x, o.top, o.x + o.w, o.top + o.h)
            is Drawing.Line -> Box("a line", minOf(o.x1, o.x2), minOf(o.top1, o.top2), maxOf(o.x1, o.x2), maxOf(o.top1, o.top2))
            is Drawing.Fill -> shape("a shape", o.shape)
            is Drawing.Stroke -> shape("an edge", o.shape)
            else -> null
        }
    }

    private fun shape(what: String, s: Shape): Box? {
        val pts = s.segs.mapNotNull { g -> when (g) { is Shape.Move -> g.x to g.y; is Shape.To -> g.x to g.y; is Shape.Curve -> g.x to g.y; else -> null } }
        if (pts.isEmpty()) return null
        return Box(what, pts.minOf { it.first }, pts.minOf { it.second }, pts.maxOf { it.first }, pts.maxOf { it.second })
    }

    /** A book written to break the layout: every name as long as a real one gets. */
    private val stress: GuideBook by lazy {
        val trick = "Trap Trick"
        val long = ReaderGuide.Line(
            "Trap Trick → Bright Lights → No More Bets! The long way round",
            "When the opponent opens a hand trap first and you still have the trap that sets the next one.",
            steps = listOf(
                ReaderGuide.Step(trick, "Set [[Squeeze, the Bright Lights]] from the Deck.", "Your Main Phase 1", stoppedBy = listOf("Ash Blossom & Joyous Spring"), ifStopped = "Pass with the rest."),
                ReaderGuide.Step("Squeeze, the Bright Lights", "Special Summon [[Cielo, the Bright Lights]].", "Their Main Phase 1"),
            ),
            endBoard = listOf("Cielo, the Bright Lights", "Lady Labrynth of the Silver Castle"),
            endSet = listOf("Destructive Daruma Karma Cannon", "No More Bets!"),
        )
        val sides = listOf(
            ReaderGuide.Side("Angelechy, going second against the full engine and its hand traps", listOf("Dimension Shifter"), listOf(trick),
                plan = "Stop the first search, then the second; let the rest resolve and keep a trap in hand for their last play of the turn, because they always have one more."),
            ReaderGuide.Side("Maliss", listOf("Rescue-ACE Impulse"), listOf(trick), plan = "Short."),
        )
        val engine = listOf(
            ReaderGuide.Edge("Labrynth Chandraglier", "Destructive Daruma Karma Cannon", "sets"),
            ReaderGuide.Edge("Labrynth Chandraglier", "Squeeze, the Bright Lights", "finds"),
            ReaderGuide.Edge("Labrynth Chandraglier", "Cielo, the Bright Lights", "finds"),
            ReaderGuide.Edge("Labrynth Chandraglier", "Supercalifragilisticexpialidocious Overdragon", "finds"),
            ReaderGuide.Edge("Labrynth Chandraglier", "Lady Labrynth of the Silver Castle", "summons"),
            ReaderGuide.Edge("Labrynth Chandraglier", "Arias the Labrynth Butler", "summons"),
            ReaderGuide.Edge("Labrynth Chandraglier", "Welcome Labrynth", "sets"),
            ReaderGuide.Edge("Squeeze, the Bright Lights", "Mulcharmy Fuwalos of the Very Long Name Indeed", "finds"),
        )
        GuideBook(
            title = "Labrynth, the long and winding guide to a deck that plays on the other turn",
            subtitle = "Somebody With A Long Name · A Regional Somewhere Far Away, Top 8",
            bigIdea = "Set traps, pass, and answer their turn one play at a time, for as long as it takes.",
            roles = ReaderGuideSample.labrynth.roles,
            chapters = listOf(
                GuideBook.Chapter(
                    title = "The deck on one page, and everything you might want to know before a regional",
                    summary = "What it does, how often it starts, what it is made of, and what to check before you pass.",
                    sections = listOf(
                        GuideBook.Section(title = "The deck", blocks = listOf(Block.Cells(), Block.Text("A paragraph.", label = "Why"))),
                        // A fraction whose numerator is a binomial with an expression on top, and one nested deeper (the
                        // orchestrator, 2026-12-08: the phone's reader seemed to lose the first's numerator).
                        GuideBook.Section(title = "Formulas stacked high", blocks = listOf(
                            Block.Formula("P(at least one) = 1 - frac(binom(D - c, h), binom(D, h))", "Every hand that is not a hand with none."),
                            Block.Formula("P(both) = 1 - frac(binom(D - a, h) + binom(D - b, h) - binom(D - a - b, h), binom(D, h))", "Inclusion and exclusion."),
                        )),
                        GuideBook.Section(title = "A table too wide", blocks = listOf(Block.Table(
                            listOf("Choice", "When you have it", "When you do not", "Why it matters", "Odds"),
                            listOf(
                                listOf("Keep Big Welcome Labrynth for their turn", "Always, unless they show Harpie's Feather Duster", "Set it anyway and hope", "It is the trap that makes the next one", "74%"),
                                listOf("Lead with furniture", "When Ash Blossom is likely", "Lead with Arianna", "Ash has a worse target", "61%"),
                            ),
                        ))),
                    ),
                ),
                GuideBook.Chapter(
                    title = "Matchups against the decks you will meet on the day, from the top table down",
                    summary = "Each deck in the field.",
                    sections = sides.map { GuideBook.Section(title = "vs ${it.matchup}", blocks = listOf(Block.Ledger(it))) },
                ),
                GuideBook.Chapter(
                    title = "How it works",
                    sections = listOf(
                        GuideBook.Section(title = "Every line runs through Chandraglier", blocks = listOf(Block.Engine(engine))),
                        GuideBook.Section(title = long.name, blocks = listOf(Block.Line(long))),
                        GuideBook.Section(title = "A turn", blocks = listOf(Block.Lanes(long))),
                    ),
                ),
            ),
        ).withIds()
    }
}
