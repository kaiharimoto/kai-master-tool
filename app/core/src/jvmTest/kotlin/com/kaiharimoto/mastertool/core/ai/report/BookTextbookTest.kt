package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookMath
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.Lookups
import com.kaiharimoto.mastertool.core.ai.report.book.Pen
import com.kaiharimoto.mastertool.core.ai.report.book.RecordingInk
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The textbook's blocks (docs/guide/TEXTBOOK.md): charts, formulas and worked examples, laid out and drawn in every painter. */
class BookTextbookTest {
    private val type = GuideTestType.type
    private val faces = GuideTestType.faces
    private val book = BookSample.textbook
    private val pictures = book.cards().filter { BookGlossary.find(it) == null }.associateWith { name -> PdfImage(4, 6, ByteArray(4 * 6 * 3) { (name.length * 7).toByte() }) }

    private fun blocks() = book.chapters.flatMap { it.sections }.flatMap { it.blocks }

    @Test
    fun theSampleTextbookDrawsAsAPdfAndAPage() {
        val marks = BookMarks(card = { n -> n.takeIf { pictures[it] != null } }, stats = BookSample.cannonsStats)
        val pdf = BookPdf.render(book, type, { pictures[it] }, null, "8 December 2026", deck = BookSample.textbookMain, marks = marks, extra = BookSample.cannonsExtra)
        File("build/report-samples").apply { mkdirs() }.resolve("textbook.pdf").writeBytes(pdf)
        assertTrue(String(pdf, Charsets.ISO_8859_1).startsWith("%PDF-"))
        val slides = com.kaiharimoto.mastertool.core.ai.report.book.BookSlides.render(book, type, { pictures[it] }, null, "8 December 2026", deck = BookSample.textbookMain, marks = marks, extra = BookSample.cannonsExtra)
        File("build/report-samples").resolve("textbook-slides.pdf").writeBytes(slides)
        val html = BookHtml.render(book, GuideTestType.raw, faces, { null }, "8 December 2026", deck = BookSample.textbookMain, marks = marks, fallback = GuideTestType.fallback, extra = BookSample.cannonsExtra)
        File("build/report-samples").resolve("textbook.html").writeText(html)
        File("build/report-samples").resolve("textbook.json").writeText(GuideBook.write(book.withIds()))
        assertTrue("class=\"figure\"" in html && "class=\"math\"" in html, "the charts' marks and the formulas' bars are groups of their own")
    }

    @Test
    fun aComputedChartDrawsTheAppsNumbers() {
        val flow = BookFlow.of(faces, book, marks = BookMarks(card = { it }))
        val chart = blocks().filterIsInstance<Block.Chart>().first { it.kind == "copies" }
        val d = flow.block(chart).single().pieces.single().drawing
        val words = d.flat().filterIsInstance<Drawing.Text>().map { it.text }
        // Mulcharmy Fuwalos, three in forty: one copy to three — a deck runs at most three of a card — five cards and six.
        val categories = d.flat().filterIsInstance<Drawing.Text>().filter { it.size == 12f }.map { it.text }
        assertTrue("4" !in categories && "3" in categories, "the chart stops at three copies: $categories")
        val expect = (1..3).map { com.kaiharimoto.mastertool.core.ai.report.book.BookCharts.whole(com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts.atLeast(1, it, 40, 5).p) }
        expect.forEach { assertTrue(it in words, "$it in $words") }
        assertTrue("Now" in words && "Computed" in words)
        // The bars are the only shapes, inside the figure.
        val loose = d.ops.filter { it !is Drawing.Text && it !is Drawing.Group }
        assertTrue(loose.isEmpty(), "$loose")
        assertTrue(d.ops.filterIsInstance<Drawing.Group>().all { it.kind == "figure" })
    }

    @Test
    fun aWorkedExampleShowsWholeHandsAndItsResult() {
        val flow = BookFlow.of(faces, book)
        val worked = blocks().filterIsInstance<Block.Worked>().first { it.compute == "at-least-one" }
        val items = flow.block(worked)
        val words = items.flatMap { i -> i.pieces.flatMap { p -> p.drawing.flat().filterIsInstance<Drawing.Text>().map { it.text } } }.joinToString(" ")
        // Fourteen starters in forty: C(40,5) = 658,008 hands, C(26,5) = 65,780 with none.
        assertTrue("658,008" in words && "65,780" in words, words)
        assertTrue("90%" in words, words)
        assertEquals(BookFlow.Gap.FIELD, items.last().gap, "the result stands apart by space, on the next field")
    }

    @Test
    fun everySplitOfATargetIsTheCardsArithmeticAndTheDeckSaysWhichItPays() {
        val c = com.kaiharimoto.mastertool.core.ai.report.book.Lookups.Cannons.of(BookSample.cannonsExtra, BookSample.cannonsStats)
        // kai's Level 8: every total from 8 (two Rank 0 Xyz and a Level 8 Fusion) to 15 (two Rank 7 and a Level 1).
        val eight = c.splits(8)
        assertEquals((8..15).toList(), eight.map { it.n })
        assertEquals(listOf(0 to 8, 1 to 7, 2 to 6, 3 to 5, 4 to 4, 5 to 3, 6 to 2, 7 to 1), eight.map { it.rank to it.level })
        // kai's examples: at 13 cards 5 + 5 + 3 (and 5 + 3); at 12, 4 + 4 + 4 (and 4 + 4).
        assertEquals(5 to 3, eight.first { it.n == 13 }.let { it.rank to it.level })
        assertEquals(4 to 4, eight.first { it.n == 12 }.let { it.rank to it.level })
        for (t in 1..13) for (s in c.splits(t)) {
            assertEquals(s.n, 2 * s.rank + s.level, "the total: two Xyz and the Fusion")
            assertEquals(t, s.rank + s.level, "the target: one Xyz and the Fusion")
            assertEquals(s.paid, c.solve(s.n, t) != null, "paid exactly where the deck's own solve finds it")
            assertEquals(s.paid, s.needs == null)
        }
        // The sample pays 11 with Rank 3 and Level 5; it lacks the rest, and says what.
        assertEquals(listOf(11), eight.filter { it.paid }.map { it.n })
        assertEquals(
            listOf(
                "needs two Rank 0 Xyz and a Level 8 Fusion", "needs two Rank 1 Xyz", "needs a Level 6 Fusion", null,
                "needs a Level 4 Fusion", "needs two Rank 5 Xyz", "needs two Rank 6 Xyz and a Level 2 Fusion", "needs two Rank 7 Xyz",
            ),
            eight.map { it.needs },
        )
        // A Rank the deck holds one Xyz of asks for a second.
        val one = com.kaiharimoto.mastertool.core.ai.report.book.Lookups.Cannons.of(BookSample.cannonsExtra - "Two-Star Sentry", BookSample.cannonsStats)
        assertEquals("needs a second Rank 2 Xyz", one.splits(7).first { it.rank == 2 }.needs)
        // No Fusion has Level 0, so a target of 13 starts at Rank 1; a Level 1 target is one split, two Rank 0 Xyz.
        assertEquals((14..25).toList(), c.splits(13).map { it.n })
        assertEquals(listOf(1), c.splits(1).map { it.n })
    }

    @Test
    fun theCannonsTableIsWorkedOutFromTheExtraDeck() {
        val c = com.kaiharimoto.mastertool.core.ai.report.book.Lookups.Cannons.of(BookSample.cannonsExtra, BookSample.cannonsStats)
        assertEquals(setOf(2, 3, 4), c.ranks.keys, "two Xyz of each Rank")
        assertEquals(setOf(1, 3, 5, 7), c.levels.keys)
        assertEquals(5..15, c.totals)
        // Eleven cards: Rank 2 with Level 7, Rank 3 with Level 5, Rank 4 with Level 3 — F + 2R = 11 each.
        assertEquals(listOf(2 to 7, 3 to 5, 4 to 3), c.pairs(11))
        // Their monster at 7: R = 11 − 7 = 4, F = 2 × 7 − 11 = 3, and both add as the card asks.
        assertEquals(4 to 3, c.solve(11, 7))
        assertNull(c.solve(11, 6), "R = 5: no Rank 5 pair")
        // Every pair the table offers obeys F + 2R = N, and clears F + R.
        val t = com.kaiharimoto.mastertool.core.ai.report.book.Lookups.cannons(c)!!
        t.rowHeads.forEachIndexed { r, n ->
            t.cells[r].forEachIndexed { j, cell ->
                if (cell.main.isEmpty()) return@forEachIndexed
                val rank = t.colHeads[j].removePrefix("Rank ").toInt()
                assertEquals(n.toInt(), cell.main.toInt() + 2 * rank)
                assertEquals("clears ${cell.main.toInt() + rank}", cell.under)
            }
        }
    }

    @Test
    fun theStepperWalksOneBoardToTheAnswer() {
        val flow = BookFlow.of(faces, book, marks = BookMarks(stats = BookSample.cannonsStats), extra = BookSample.cannonsExtra)
        val st = blocks().filterIsInstance<Block.Stepper>().single()
        val frames = flow.stepperFrames(st)
        assertEquals(6, frames.size, frames.joinToString("\n") { it.words })
        assertTrue(frames[1].math.endsWith("= 11"), frames[1].math)
        // The step that reads the table states the form first and names the equation it rests on, so it stands on its own.
        assertTrue(frames[2].math.startsWith("F + 2R = N") && "[[#eq-cannons]]" in frames[2].words, frames[2].words)
        assertTrue("R = N - T = 11 - 7 = 4" in frames[3].math && "F = 2T - N = 14 - 11 = 3" in frames[3].math, frames[3].math)
        assertEquals(listOf("Four-Star Archer", "Four-Star Archer", "Three-Star Chimera"), frames[4].cards)
        assertTrue(frames.last().them!!.field == 0, "their field banished")
        val items = flow.block(st)
        assertEquals(st.id, items.first().id)
        assertEquals("${st.id}/frame/2", items[1].id, "a note on a frame keeps to it")
        // Without the deck, one line says how to see it.
        val bare = BookFlow.of(faces, book).block(st).single().pieces.single().drawing.flat().filterIsInstance<Drawing.Text>().joinToString(" ") { it.text }
        assertTrue("open the guide with its deck" in bare, bare)
    }

    @Test
    fun theFormulaLanguageReadsAndRefusesWithWhere() {
        assertNull(BookMath.check("P = 1 - frac(binom(28, 5), binom(40, 5))"))
        assertNull(BookMath.check("frac(98,280, 658,008) = 0.1494"))
        val n = BookMath.parse("frac(98,280, 658,008)")
        assertEquals(BookMath.Frac(BookMath.Words("98,280"), BookMath.Words("658,008")), n)
        assertNotNull(BookMath.check("frac(1, 2"))
        assertTrue(BookMath.check("binom(1, 2, 3)")!!.contains("takes 2 parts"))
        assertEquals("P = 1 − C(28, 5)/C(40, 5)", BookMath.plain("P = 1 - frac(binom(28, 5), binom(40, 5))"))
        assertEquals("a × b ≥ c", BookMath.symbols("a * b >= c"))
    }

    @Test
    fun aFormulaOfAnyDepthIsReadOrRefusedAndNeverEndsTheApp() {
        fun nested(n: Int) = "(".repeat(n) + "x" + ")".repeat(n)
        assertNull(BookMath.check(nested(299)))
        assertEquals("The formula nests past 300 at column 301.", BookMath.check(nested(300)))
        assertEquals("The formula nests past 300 at column 301.", BookMath.check("(".repeat(200_000)))
        // As deep as one a guide would hold.
        assertNull(BookMath.check("P = 1 - ((1 - frac(binom(28, 5), binom(40, 5))) * (1 - frac(sum(j = 1, 3, (binom(3, j) * binom(37, 5 - j))), binom(40, 5))))"))
        // Beside one another, any number of them.
        assertNull(BookMath.check("(x)".repeat(1_000)))
    }

    @Test
    fun aFormulaHangsEveryCapitalOnTheEightPointGrid() {
        val rec = RecordingInk()
        val pen = Pen(faces, rec, "", BookGrid.PHONE)
        val h = BookMath.set(pen, "P = 1 - frac(binom(28, 5), binom(40, 5)) + sum(j = 1, 3, sub(x, j))", 0f, 0f, BookGrid.PHONE.span(5))
        assertNotNull(h)
        assertEquals(0f, h % BookGrid.LINE)
        val texts = rec.drawing(352f, h).flat().filterIsInstance<Drawing.Text>()
        assertTrue(texts.size >= 8)
        texts.forEach { t ->
            val cap = faces.byWeight.getValue(t.weight).capHeight(t.size)
            val off = ((t.baseline - cap) % 8f + 8f) % 8f
            assertTrue(off < 0.01f || off > 7.99f, "“${t.text}” at ${t.size}: its capital ${t.baseline - cap}")
            assertTrue(t.size in setOf(12f, 16f, 24f))
        }
        // Too wide for a phone in one row: broken at its "=", each row inside the room.
        val long = "P(at least one) = 1 - frac(binom(26, 5), binom(40, 5)) = 1 - frac(65,780, 658,008) = 1 - 0.1000 = 0.9000"
        val rows = BookMath.rows(pen, long, BookGrid.PHONE.span(5))
        assertNotNull(rows)
        assertTrue(rows.size > 1)
        rows.forEach { (b, x) -> assertTrue(x + b.w <= BookGrid.PHONE.span(5) + 0.01f) }
    }

    @Test
    fun theBookKeepsTheNewKindsAndAnOlderReadsThemAsUnknown() {
        val text = GuideBook.write(book)
        val again = assertNotNull(GuideBook.read(text))
        assertEquals(book, again)
        assertTrue(again.chapters.flatMap { it.sections }.flatMap { it.blocks }.any { it is Block.Chart })
    }

    @Test
    fun theApparatusIsNumberedByOrderAndReadInTheWords() {
        val flow = BookFlow.of(faces, book)
        val refs = flow.refs
        val maths = book.chapters.indexOfFirst { it.title == "The mathematics of the deck" } + 1
        assertEquals("Figure $maths.1", refs.labels["fig-starters"])
        assertEquals("Figure $maths.2", refs.labels["fig-copies"])
        assertEquals("($maths.1)", refs.labels["eq-none"])
        // Only equations the words refer to are numbered: "P(at least one)" has no ref, and "P(both)" none either.
        val numbered = book.chapters.first { it.title == "The mathematics of the deck" }.sections.flatMap { it.blocks }.filterIsInstance<Block.Formula>().count { it.id in refs.equations }
        assertEquals(1, numbered)
        val unreferenced = book.copy(chapters = book.chapters.map { c -> c.copy(sections = c.sections.map { s -> s.copy(blocks = s.blocks.map { b -> if (b is Block.Formula && b.ref == "eq-none") b.copy(ref = "eq-unused") else b }) }) })
        assertTrue(BookFlow.of(faces, unreferenced).refs.equations.values.none { it.startsWith("($maths.") }, "a ref nothing refers to is not numbered")
        assertEquals("Chapter ${book.chapters.indexOfFirst { it.id == "choices" } + 1}", refs.labels["choices"])
        // A reference reads as its number wherever it is written, and a note as its number set small.
        assertEquals("Read Figure $maths.2 now", refs.resolve("Read [[#fig-copies]] now"))
        assertEquals("three copies.¹", refs.resolve("three copies.[[^field]]"))
        // Moved, it renumbers: the references follow the book's order, never a stored number.
        val moved = book.copy(chapters = book.chapters.filter { it.title != "The mathematics of the deck" }.let { it.take(1) + book.chapters.first { c -> c.title == "The mathematics of the deck" } + it.drop(1) })
        assertEquals("Figure 2.2", BookFlow.of(faces, moved).refs.labels["fig-copies"])
    }

    @Test
    fun anAbstractOpensItsChapterAndTermsGoToTheGlossary() {
        val flow = BookFlow.of(faces, book)
        val ci = book.chapters.indexOfFirst { it.id == "argument" }
        val ch = flow.chapter(ci, book.chapters[ci])
        val opener = ch.opener.flatMap { i -> i.pieces.flatMap { p -> p.drawing.flat().filterIsInstance<Drawing.Text>().map { it.text } } }
        assertTrue("In this chapter" in opener, "$opener")
        // Not drawn twice: the first section starts after it.
        assertTrue(ch.sections.first().items.none { it.block is Block.Abstract })
        // The glossary at the back: the book's own term and the sixteen's it uses, in the alphabet's order.
        val glossary = flow.glossary().flatMap { i -> i.pieces.flatMap { p -> p.drawing.flat().filterIsInstance<Drawing.Text>().map { it.text } } }
        assertTrue("Glossary" in glossary && "Grind" in glossary, "$glossary")
        assertTrue(glossary.any { it.startsWith("starter") || it == "starter" }, "a symbol's term the words use: $glossary")
        // The term's first use in a later paragraph of its chapter is set in Medium, and links to its entry in the glossary.
        val text = book.chapters[ci].sections[1].blocks.filterIsInstance<Block.Text>().single()
        assertTrue("**[[#=grind|grind]]**" in flow.refs.text(text), flow.refs.text(text))
        val drawn = flow.block(text).single().pieces.first().drawing
        assertEquals("link:glossary/grind", drawn.tags().single { it.tag.startsWith("link:") }.tag)
        val grind = drawn.flat().filterIsInstance<Drawing.Text>().single { it.text.startsWith("grind") }
        assertEquals(com.kaiharimoto.mastertool.core.ai.report.book.Weight.MEDIUM, grind.weight)
        assertTrue(flow.glossary().any { it.id == "glossary/grind" }, "the entry it goes to")
        // A book that defines nothing has no glossary, so a book written before prints as it did.
        assertTrue(BookFlow.of(faces, BookSample.labrynth).glossary().isEmpty())
    }

    @Test
    fun aChoiceCarriesTheAppsOddsForOneCopyMoreOrFewer() {
        val flow = BookFlow.of(faces, book)
        val choice = blocks().filterIsInstance<Block.Choice>().single()
        val words = flow.block(choice).flatMap { i -> i.pieces.flatMap { p -> p.drawing.flat().filterIsInstance<Drawing.Text>().map { it.text } } }.joinToString(" ")
        val three = com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts.percent(com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts.atLeast(1, 3, 40, 5).p)
        assertTrue("with 3, $three" in words && "Why three" in words && "Computed" in words, words)
    }

    @Test
    fun aFractionsNumeratorIsDrawnAboveItsBarOnEveryGrid() {
        // The orchestrator, 2026-12-08: in the phone's reader the numerator of P(at least one) seemed missing. It is drawn —
        // the reader's running head stood over it — and this holds it: on the phone and the desk, D − c above the bar.
        listOf(BookGrid.PHONE, BookGrid.DESK).forEach { g ->
            val flow = BookFlow.of(faces, book, grid = g)
            val d = flow.block(Block.Formula("P(at least one) = 1 - frac(binom(D - c, h), binom(D, h))", "Every hand.", id = "f"))
                .first().pieces.first().drawing
            val words = d.flat().filterIsInstance<Drawing.Text>()
            val bar = d.flat().filterIsInstance<Drawing.Line>().map { minOf(it.top1, it.top2) } + d.flat().filterIsInstance<Drawing.FillRect>().map { it.top }
            val c = words.filter { it.text.trim() == "c" || it.text.contains("c") && it.text.contains("D") }
            assertTrue(c.isNotEmpty(), "${g.name}: the numerator's D − c is drawn: ${words.joinToString { it.text }}")
            assertTrue(bar.isNotEmpty(), "${g.name}: the fraction has its bar")
            val barTop = bar.max()
            assertTrue(c.all { it.baseline < barTop && it.baseline > 0f }, "${g.name}: D − c stands above the bar (${c.map { it.baseline }} against $barTop)")
        }
    }

    @Test
    fun theContentsShowEveryTitleWholeAndRunOverPagesByMeasure() {
        val flow = BookFlow.of(faces, book)
        val piece = flow.contents(book.chapters, flow.back { "" }) { "9" }
        val words = piece.drawing.flat().filterIsInstance<Drawing.Text>().joinToString(" ") { it.text }
        // A long title wraps; nothing of it is cut (the reader's rail read "Why it is good, and where it is", 2026-12-08).
        assertTrue("weak" in words && "zero" in words, words)
        assertTrue(piece.lines > book.chapters.size, "a wrapped title takes its lines: ${piece.lines}")
        // Each entry is a link as tall as its title, and the entries follow one another without overlapping.
        val tags = piece.drawing.tags().filter { it.tag.startsWith("chapter:") }
        tags.zipWithNext().forEach { (a, b) -> assertTrue(b.top >= a.top + a.h - 0.5f, "${a.tag} then ${b.tag}") }
        // Split by measure: each part within its room, every chapter once, in order.
        val (parts, _) = flow.contentsParts(book.chapters, emptyList(), 6)
        assertEquals(book.chapters, parts.flatten())
        parts.forEach { part -> assertTrue(flow.contents(part) { "" }.lines <= 6 || part.size == 1, part.joinToString { it.title }) }
    }

    @Test
    fun aRunningHeadIsCutWhereItStillReadsWhole() {
        fun cut(name: String, room: Int) = BookFlow.whole(name) { it.length <= room }
        assertEquals("Simultaneous Equation Cannons", cut("Simultaneous Equation Cannons, from zero", 36))
        assertEquals("Why it is good", cut("Why it is good, and where it is weak", 30))
        assertEquals("The mathematics of the deck", cut("The mathematics of the deck when going second", 30))
        assertEquals("The mathematics", cut("The mathematics of the deck when going second", 18))
        assertEquals("Lessons", cut("Lessons", 3))
        // Drawn: the sample's Cannons chapter, on the phone's running head, ends on a word that ends a phrase.
        val flow = BookFlow.of(faces, book)
        val words = flow.runningHead(12, "Simultaneous Equation Cannons, from zero", "61").drawing.flat().filterIsInstance<Drawing.Text>().map { it.text }
        assertTrue(words.none { it.endsWith("from") || it.endsWith(",") }, words.toString())
        assertTrue(words.any { it.startsWith("Simultaneous") }, words.toString())
    }

    @Test
    fun anExtraDeckWithNoPairSaysSoNotOpenTheDeck() {
        fun words(extra: List<String>?) = BookFlow.of(faces, book, marks = BookMarks(stats = BookSample.cannonsStats), extra = extra)
            .block(Block.Lookup(Lookups.CANNONS, id = "t")).flatMap { i -> i.pieces.flatMap { p -> p.drawing.flat().filterIsInstance<Drawing.Text>().map { it.text } } }
            .joinToString(" ")
        assertTrue("open the guide with its deck" in words(null), words(null))
        val none = words(listOf("Two-Star Sentry", "Five-Star Hydra"))
        assertTrue("cannot resolve from it" in none && "open the guide" !in none, none)
    }

    @Test
    fun theCannonsTableSaysWhatItsSmallFigureIsOnceAboveIt() {
        val flow = BookFlow.of(faces, book, marks = BookMarks(stats = BookSample.cannonsStats), extra = BookSample.cannonsExtra)
        val items = flow.block(Block.Lookup(Lookups.CANNONS, id = "t"))
        val head = items.first().pieces.first().drawing.flat().filterIsInstance<Drawing.Text>().joinToString(" ") { it.text }
        assertTrue("clears" in head && "face-up monster" in head, head)
        val all = items.flatMap { i -> i.pieces.flatMap { p -> p.drawing.flat().filterIsInstance<Drawing.Text>().map { it.text } } }.joinToString(" ")
        assertEquals(1, Regex("must have for that pair").findAll(all).count())
    }

    @Test
    fun theSamplesSmallWorldTableIsTheDecksOwn() {
        // The sample deck as printed: every monster a DARK Fiend but Fuwalos, which shares only its Level with Arianna.
        val main = BookSample.textbookMain
        val lady = "Lady Labrynth of the Silver Castle"
        val arianna = "Arianna the Labrynth Servant"
        val fuwalos = "Mulcharmy Fuwalos"
        val paths = Lookups.smallWorld(main, BookSample.cannonsStats, listOf(lady, arianna, fuwalos)).targets.toMap()
        assertEquals(emptyList(), paths[lady], "two DARK Fiends share two things: no bridge reaches Lady")
        assertEquals(listOf(Lookups.Route(arianna, fuwalos)), paths[arianna])
        assertEquals(listOf(Lookups.Route(fuwalos, arianna)), paths[fuwalos])
    }

    @Test
    fun smallWorldsRoutesShareExactlyOnePropertyEachStep() {
        // A made-up deck, worked by hand: A and B share only their Type; B and C only their Attribute; D shares four with A.
        val stats = mapOf(
            "A" to com.kaiharimoto.mastertool.core.ai.report.book.CardStats("effect", 4, "Fiend", "DARK", 1800, 1000),
            "B" to com.kaiharimoto.mastertool.core.ai.report.book.CardStats("effect", 3, "Fiend", "LIGHT", 1200, 0),
            "C" to com.kaiharimoto.mastertool.core.ai.report.book.CardStats("effect", 8, "Dragon", "LIGHT", 3000, 2500),
            "D" to com.kaiharimoto.mastertool.core.ai.report.book.CardStats("effect", 4, "Dragon", "DARK", 1800, 1000),
            "S" to com.kaiharimoto.mastertool.core.ai.report.book.CardStats("spell"),
        )
        val sw = com.kaiharimoto.mastertool.core.ai.report.book.Lookups
        val one = sw.smallWorld(listOf("A", "B", "C", "D", "S"), stats::get, listOf("C")).targets.single().second
        assertEquals(listOf(Lookups.Route("A", "B")), one, "only A, through B")
        // With a second C, C itself can be revealed: through B (only the Attribute shared) or D (only the Type), to the other copy.
        val two = sw.smallWorld(listOf("A", "B", "C", "C", "D"), stats::get, listOf("C")).targets.single().second
        assertEquals(setOf(Lookups.Route("A", "B"), Lookups.Route("C", "B"), Lookups.Route("C", "D")), two.toSet())
        // Drawn: a route a line under "To find", every word inside its piece, on the phone and the desk.
        listOf(BookGrid.PHONE, BookGrid.DESK).forEach { g ->
            val flow = BookFlow.of(faces, book, deck = listOf("A", "B", "C", "C", "D"), marks = BookMarks(card = { it }, stats = stats::get), grid = g)
            val items = flow.block(Block.Lookup("small-world", cards = listOf("C"), id = "sw"))
            val d = items.single().pieces.single().drawing
            val words = d.flat().filterIsInstance<Drawing.Text>()
            assertTrue(words.any { it.text == "To find" } && words.count { it.text.startsWith("Reveal") } == 3, words.joinToString { it.text })
            words.forEach { t -> assertTrue(t.baseline <= d.height && t.x >= 0f && t.x + faces.byWeight.getValue(t.weight).width(t.text, t.size) <= d.width + 0.5f, "${g.name}: ${t.text}") }
        }
    }

    @Test
    fun aReferenceIsALinkToWhatItNames() {
        val flow = BookFlow.of(faces, book)
        val chart = blocks().filterIsInstance<Block.Chart>().first { it.kind == "copies" }
        val text = blocks().filterIsInstance<Block.Text>().first { "[[#fig-copies]]" in it.text }
        val d = flow.block(text).single().pieces.first().drawing
        val tag = d.tags().single { it.tag.startsWith("link:") }
        assertEquals("link:${chart.id}", tag.tag, "a figure's reference goes to the figure, not its caption")
        assertTrue(d.flat().filterIsInstance<Drawing.Text>().any { it.text.startsWith("Figure") })
        // A note's number links to its section's notes, and sticks to the word before it.
        val evidence = blocks().filterIsInstance<Block.Claim>().first { it.kind == "weakness" }
        val ev = flow.block(evidence).flatMap { i -> i.pieces.flatMap { it.drawing.tags() } }.single { it.tag.startsWith("link:") }
        assertTrue(ev.tag.endsWith("/notes"), ev.tag)
        // The page links it to the block's own place; the PDF too.
        val html = BookHtml.render(book, GuideTestType.raw, faces, { null }, fallback = GuideTestType.fallback)
        assertTrue("href=\"#${chart.id}\"" in html && "id=\"${chart.id}\"" in html)
        val pdf = String(BookPdf.render(book, type, { pictures[it] }, null), Charsets.ISO_8859_1)
        val chapters = book.chapters.count { GuideBook.kept(it) }
        assertTrue(Regex("/Subtype /Link").findAll(pdf).count() > chapters + 1, "the contents' links and the references'")
    }

    @Test
    fun aTotalTheExtraDeckCannotMakeIsSaidInWords() {
        val flow = BookFlow.of(faces, book, marks = BookMarks(stats = BookSample.cannonsStats), extra = BookSample.cannonsExtra)
        // The made-up Extra Deck's Fusions are all odd Levels, so every even total has no pair.
        val table = flow.block(Block.Lookup("cannons", id = "t")).flatMap { i -> i.pieces.flatMap { p -> p.drawing.flat().filterIsInstance<Drawing.Text>().map { it.text } } }
        assertEquals((6..14 step 2).count(), table.count { it == "No pair makes it." }, "$table")
        // A board of sixteen: the stepper says the Cannons cannot resolve at it.
        val st = Block.Stepper(of = "cannons", position = Block.Stepper.Position(Block.Stepper.Side(hand = 6, spells = listOf("Welcome Labrynth")), Block.Stepper.Side(hand = 9)), id = "s")
        val words = flow.block(st).flatMap { i -> i.pieces.flatMap { p -> p.drawing.flat().filterIsInstance<Drawing.Text>().map { it.text } } }.joinToString(" ")
        assertTrue("no pair that makes 16" in words && "cannot resolve here" in words, words)
    }

    @Test
    fun theTextbooksChaptersAreWrittenThroughTheWritersOwnPath() {
        // The sample's textbook chapters as Ai would send them: JSON through BookWriter.writeChapter, every check run.
        val main = book.roles.flatMap { r -> r.cards.flatMap { c -> List(c.copies) { c.card } } }
        val ctx = com.kaiharimoto.mastertool.core.ai.report.book.BookWriter.Context(
            { it.trim() }, main, 3000L, extra = BookSample.cannonsExtra, stats = BookSample.cannonsStats,
        )
        var written = GuideBook(book.title, roles = book.roles)
        val log = StringBuilder()
        // In the order a writer would: a chapter that refers to another's figure after that one is written.
        listOf("The mathematics of the deck", "Simultaneous Equation Cannons, from zero", "The card choices", "Why it is good, and where it is weak").forEach { title ->
            val c = book.chapters.first { it.title == title }
            val json = GuideBook.json.encodeToJsonElement(GuideBook.Chapter.serializer(), c.copy(id = "", deckPrint = "", notesHash = ""))
            val r = com.kaiharimoto.mastertool.core.ai.report.book.BookWriter.writeChapter(written, json, ctx)
            assertTrue(r.ok, "$title: ${r.message}")
            written = r.book
            log.appendLine("== write_chapter \"$title\" → ${r.message}")
        }
        val argument = written.chapters.first { it.title.startsWith("Why it is good") }
        log.appendLine().appendLine(GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), argument))
        File("build/report-samples").apply { mkdirs() }.resolve("written-chapters.txt").writeText(log.toString())
        // What a chapter kept through the writer draws: the same blocks the sample has.
        assertEquals(book.chapters.first { it.id == "argument" }.sections.flatMap { s -> s.blocks.map { it::class } }, argument.sections.flatMap { s -> s.blocks.map { it::class } })
    }

    @Test
    fun aLimitedCardsChartStopsAtItsLimitAndARolesDoesNot() {
        val limited = com.kaiharimoto.mastertool.core.ai.report.book.CardStats("effect", limit = 1)
        val flow = BookFlow.of(faces, book, marks = BookMarks(stats = { n -> if (n == "Mulcharmy Fuwalos") limited else null }))
        val one = flow.block(Block.Chart(kind = "copies", cards = listOf("Mulcharmy Fuwalos"), id = "c")).single().pieces.single().drawing
        val categories = one.flat().filterIsInstance<Drawing.Text>().filter { it.size == 12f && it.text.all { c -> c.isDigit() } && it.text.length == 1 }.map { it.text }
        assertTrue("2" !in categories && "1" in categories, "a card limited to one charts one copy: $categories")
        // A role is a group: it charts past three, and says so in its title.
        val role = BookFlow.of(faces, book).block(Block.Chart(kind = "copies", role = "Starters", id = "r")).single().pieces.single().drawing
        val words = role.flat().filterIsInstance<Drawing.Text>().map { it.text }
        assertTrue(words.any { it.startsWith("At least one of the starters") } && "16" in words, "$words")
    }
}
