package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.frameStates
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookSlides
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.Face
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.mastertool.core.ai.report.book.Pen
import com.kaiharimoto.mastertool.core.ai.report.book.RecordingInk
import com.kaiharimoto.mastertool.core.ai.report.book.Shape
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * Frame A's rules (FORMAT.md §2–§7, §10, §12), held on a recording of the sample book as the phone PDF and the slides draw
 * it: three sizes on the lines, every word starting on a column, nothing drawn but cards, marks and the engine's edges, no
 * character the family and its fallback cannot draw, and the Set fade's stops.
 */
class BookFrameATest {
    private val type = GuideTestType.type
    private val faces = GuideTestType.faces
    // The sample with the textbook's chapters (TEXTBOOK.md): every rule below holds for its charts, formulas, worked
    // examples, the Cannons table and its stepper too, drawn with the made-up Extra Deck they are worked out from.
    private val book = BookSample.textbook
    private val marks = BookMarks(card = { n -> n.takeIf { it in book.cards() } }, stats = BookSample.cannonsStats)

    private val phone by lazy { BookPdf.recorded(book, type, marks = marks, extra = BookSample.cannonsExtra, deck = BookSample.textbookMain) }
    private val slides by lazy { BookSlides.recorded(book, type, marks, extra = BookSample.cannonsExtra, deck = BookSample.textbookMain) }

    @Test
    fun theCustomTaglineFitsTheCoverOfBothPrintEditions() {
        val caption = "Chance to open Droll or Squeeze, or summon No More Bets on the opponent's first turn when going second."
        val sample = GuideBook("Custom cover", keyTagline = KeyTagline(KeyTagline.CUSTOM, text = caption, value = "50.0%"))
        listOf(
            BookGrid.PHONE to BookPdf.recorded(sample, type).first(),
            BookGrid.SLIDES to BookSlides.recorded(sample, type).first(),
        ).forEach { (grid, cover) ->
            val text = cover.flat().filterIsInstance<Drawing.Text>()
            val words = text.joinToString(" ") { it.text }
            assertTrue("Key tagline" in words && "50.0%" in words && caption in words, words)
            assertTrue("Computed" !in words)
            text.forEach { t ->
                val right = t.x + faces.byWeight.getValue(t.weight).width(t.text, t.size, t.tracking)
                assertTrue(t.x >= 0f && right <= grid.width && t.baseline in 0f..grid.height, t.text)
            }
        }
        File("build/report-samples").apply { mkdirs() }.resolve("custom-key-tagline.pdf")
            .writeBytes(BookPdf.render(sample, type, { null }, null))
    }

    /**
     * Every word a page sets: outside any group, and inside a chart's or a formula's (`figure`, `math`), which are set by
     * their own rules for where a word starts but hold to the three sizes and the grid's hang like any other.
     */
    private fun allTexts(page: Drawing): List<Drawing.Text> = loose(page.ops).flatMap { o ->
        when {
            o is Drawing.Text -> listOf(o)
            o is Drawing.Group && o.kind in SET_BY_THEIR_OWN -> Drawing(0f, 0f, o.ops).flat().filterIsInstance<Drawing.Text>()
            else -> emptyList()
        }
    }

    /** The ops a page draws outside any group, with the groups themselves. */
    private fun loose(ops: List<Drawing.Op>): List<Drawing.Op> = ops.flatMap { o ->
        when (o) {
            is Drawing.Clip -> loose(o.ops)
            is Drawing.Faded -> loose(o.ops)
            else -> listOf(o)
        }
    }

    private fun texts(page: Drawing) = loose(page.ops).filterIsInstance<Drawing.Text>()

    @Test
    fun everySizeIsOneOfThreeAndEveryLineHangsFromTheGrid() {
        listOf(BookGrid.PHONE to phone, BookGrid.SLIDES to slides).forEach { (grid, pages) ->
            assertTrue(pages.size > 3, grid.name)
            pages.forEachIndexed { i, page ->
                allTexts(page).forEach { t ->
                    val where = "${grid.name} page ${i + 1}: “${t.text}” ${t.size} ${t.weight}"
                    when (t.size) {
                        12f -> assertEquals(Weight.MEDIUM, t.weight, "$where: 12 is always Medium")
                        16f -> assertTrue(t.weight == Weight.REGULAR || t.weight == Weight.MEDIUM, where)
                        24f -> assertEquals(Weight.REGULAR, t.weight, where)
                        else -> fail("$where: not one of 12, 16, 24")
                    }
                    if (t.size == 24f) assertEquals(-0.24f, t.tracking, 0.001f, "$where: −0.01 em") else assertEquals(0f, t.tracking, where)
                    // The capital's top on a line of the grid, or 16 or 32 under one (a wrapped label, a second big line).
                    val cap = faces.byWeight.getValue(t.weight).capHeight(t.size)
                    val lineTop = t.baseline - cap
                    val off = ((lineTop - grid.top) % 8f + 8f) % 8f
                    assertTrue(off < 0.01f || off > 7.99f, "$where: its capital hangs ${lineTop - grid.top} below the first line")
                }
            }
        }
    }

    @Test
    fun everyWordStartsOnAColumn() {
        listOf(BookGrid.PHONE to phone, BookGrid.SLIDES to slides).forEach { (grid, pages) ->
            val lefts = (1..grid.columns).map { grid.x(it) }
            val rights = (1..grid.columns).map { grid.x(it) + grid.column }
            pages.forEachIndexed { i, page ->
                val ts = texts(page)
                val boxes = groups(page.ops).map { (kind, ops) -> kind to bounds(ops) }
                ts.forEach { t ->
                    val face = faces.byWeight.getValue(t.weight)
                    val end = t.x + face.width(t.text, t.size, t.tracking)
                    val onColumn = lefts.any { abs(it - t.x) < 0.01f }
                    val flushRight = rights.any { abs(it - end) < 0.05f }
                    val continues = ts.any { o -> o !== t && abs(o.baseline - t.baseline) < 0.01f && o.x < t.x }
                    val cap = face.capHeight(t.size)
                    val afterMark = boxes.any { (kind, b) -> kind == "mark" && b[1] <= t.baseline && b[3] >= t.baseline - cap && b[0] < t.x }
                    val underCard = boxes.any { (kind, b) -> kind == "card" && abs(b[0] - t.x) < 0.01f }
                    assertTrue(onColumn || flushRight || continues || afterMark || underCard, "${grid.name} page ${i + 1}: “${t.text}” starts at ${t.x}")
                }
            }
        }
    }

    @Test
    fun nothingIsDrawnButCardsMarksAndTheEnginesEdges() {
        // §5: no rule, box, bar, frame, fill or tint. Outside a group only words; the groups are the three things drawn.
        (phone + slides).forEachIndexed { i, page ->
            loose(page.ops).forEach { o ->
                when (o) {
                    is Drawing.Text, is Drawing.Tag -> Unit
                    is Drawing.Group -> {
                        assertTrue(o.kind in setOf("card", "mark", "edges") + SET_BY_THEIR_OWN, "page ${i + 1}: a ${o.kind}")
                        // A chart's and a formula's marks are ink: lines, boxes and shapes of ink, words — never art or grey.
                        if (o.kind in SET_BY_THEIR_OWN) Drawing(0f, 0f, o.ops).flat().forEach { m ->
                            if (o.kind == "visual") assertTrue(m is Drawing.Text || m is Drawing.Paint, "page ${i + 1}: ${m::class.simpleName} in a visual: boxes in a role and words only")
                            when (m) {
                                is Drawing.Text -> assertEquals(0f, m.gray, "page ${i + 1}: grey words in a ${o.kind}")
                                is Drawing.FillRect -> assertEquals(0f, m.gray, "page ${i + 1}: a grey fill in a ${o.kind}")
                                is Drawing.StrokeRect -> assertEquals(0f, m.gray)
                                is Drawing.Line -> assertEquals(0f, m.gray)
                                is Drawing.Stroke -> assertEquals(0f, m.gray)
                                is Drawing.Fill -> assertTrue(m.gray == 0f || m.gray == 1f, "page ${i + 1}: ink or paper only")
                                // A visual's only marks are boxes in a palette role (DESIGNER.md §4); nothing else is.
                                is Drawing.Paint -> assertEquals("visual", o.kind, "page ${i + 1}: a role painted in a ${o.kind}")
                                else -> fail("page ${i + 1}: ${m::class.simpleName} inside a ${o.kind}")
                            }
                        }
                    }
                    else -> fail("page ${i + 1}: ${o::class.simpleName} drawn outside a card, a mark or the engine's edges: $o")
                }
            }
            // And nothing grey: the words are ink.
            texts(page).forEach { assertEquals(0f, it.gray, "page ${i + 1}: “${it.text}” in grey") }
        }
        // The sample has an engine, and its edges are drawn: the one exception is in use.
        assertTrue(phone.any { p -> loose(p.ops).any { it is Drawing.Group && it.kind == "edges" } }, "the engine's edges")
        assertTrue(phone.any { p -> loose(p.ops).any { it is Drawing.Group && it.kind == "mark" } }, "marks in the words")
        // The textbook's: a chart's marks and a formula's bar are drawn, each in its own group.
        SET_BY_THEIR_OWN.forEach { kind -> assertTrue(phone.any { p -> loose(p.ops).any { it is Drawing.Group && it.kind == kind } }, kind) }
    }

    @Test
    fun noCharacterMapsToNotdef() {
        // §10: the family, and Inter character by character for what it lacks.
        fun check(face: Face, text: String, where: String) {
            Face.normal(text).codePoints().forEach { cp ->
                if (Character.isWhitespace(cp)) return@forEach
                assertTrue(face.has(cp) || (face.fallback?.glyph(cp) ?: 0) != 0, "$where: U+${cp.toString(16).uppercase()} in “$text”")
            }
        }
        (phone + slides).forEach { page -> allTexts(page).forEach { t -> check(faces.byWeight.getValue(t.weight), t.text, "drawn") } }
        // The names the fixtures carry, and the hard ones §10 names.
        val names = book.cards() + ReaderGuideSample.labrynth.roles.flatMap { r -> r.cards.map { it.card } } + listOf(
            "Evil★Twin Ki-sikil", "Live☆Twin Lil-la", "Ω", "α", "● Once per turn", "≥ ≤ ½", "Mekk・Knight Crusadia Avramax",
            "Lady Labrynth of the Silver Castle", "Ash Blossom & Joyous Spring", "Maliss <P> Dormouse",
        )
        names.forEach { n -> listOf(faces.regular, faces.medium).forEach { f -> check(f, n, "fixture") } }
        // The family really lacks a bullet: the fallback is in use, not a no-op. (The stars of card names are the family's
        // own since Neue UI's slice 2, borrowed from Inter into the cuts, NEUE-UI §3.4.)
        assertTrue(!faces.regular.has('●'.code) && faces.regular.runs("Once●per").size == 3)
        assertTrue(faces.regular.has('★'.code) && faces.regular.runs("Evil★Twin").size == 1)
        assertEquals("Mekk·Knight", Face.normal("Mekk・Knight"))
    }

    @Test
    fun aSetCardFadesIntoTheBackOnKaisStops() {
        val rec = RecordingInk()
        val pen = Pen(faces, rec, "", BookGrid.PHONE)
        pen.printed("Welcome Labrynth", 0f, 0f, 100f, set = true)
        val h = 100f * Pen.CARD
        val group = rec.drawing(100f, h).ops.filterIsInstance<Drawing.Group>().single { it.kind == "card" }
        val bands = group.ops.filterIsInstance<Drawing.Clip>()
        assertTrue(bands.isNotEmpty())
        // Each band's opacity is the fade at its middle; none above 40 %, the back whole from 75 %.
        bands.forEach { c ->
            val mid = (c.top + c.h / 2) / h
            val faded = c.ops.filterIsInstance<Drawing.Faded>().singleOrNull()
            if (faded != null) {
                assertTrue(mid > 0.40f && mid < 0.75f, "a faded band at $mid")
                assertEquals(Pen.fade(mid), faded.alpha, 0.001f)
                assertTrue(faded.ops.single() is Drawing.Back)
            } else {
                assertTrue(c.top >= h * 0.75f - 0.01f && c.ops.single() is Drawing.Back, "the back whole below 75 %")
            }
        }
        listOf(0.4875f to 0.156f, 0.575f to 0.5f, 0.6625f to 0.844f).forEach { (t, a) ->
            val near = bands.mapNotNull { c -> c.ops.filterIsInstance<Drawing.Faded>().singleOrNull()?.let { (c.top + c.h / 2) / h to it.alpha } }.minBy { abs(it.first - t) }
            assertEquals(a, near.second, 0.02f, "at $t")
        }
        assertTrue(group.ops.any { it is Drawing.Card }, "the printed card under it")
        // Not set: the printed card alone.
        val plain = RecordingInk().also { Pen(faces, it, "", BookGrid.PHONE).printed("Arianna", 0f, 0f, 52f) }.drawing(52f, 76f)
        assertTrue(plain.flat().none { it is Drawing.Back })
    }

    @Test
    fun theFieldsCardsArePrintedAndEverythingElseIsArt() {
        // §6: a board and a hand hold printed cards one column wide; a matchup, a lesson and the cover hold square art.
        val cards = phone.flatMap { it.flat().filterIsInstance<Drawing.Card>() }
        assertTrue(cards.isNotEmpty())
        cards.forEach { assertEquals(BookGrid.PHONE.column, it.w, 0.01f, "a printed card is a column wide: ${it.name}") }
        val squares = phone.flatMap { p -> groups(p.ops).filter { it.first == "card" }.flatMap { it.second }.filterIsInstance<Drawing.Artwork>() }
        assertTrue(squares.isNotEmpty())
        squares.forEach { a -> assertTrue(a.w == a.h && a.w in setOf(52f, 112f, 232f, 352f), "square art at 1, 2, 4 or 6 columns: ${a.name} ${a.w}×${a.h}") }
    }

    @Test
    fun theGlossarysPhasesAndActionsAreMarkedInBodyWordsOnly() {
        val flow = BookFlow.of(faces, book, marks = marks)
        val line = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Line>().first { it.line.name == "Arianna, one card" }
        // Step 1 draws △ before "Normal Summon"; a lesson's maxim draws no symbol.
        val step = flow.step(0, line.line.steps[0], BookGrid.PHONE.span(5)).drawing
        val terms = step.flat().filterIsInstance<Drawing.Group>().filter { it.kind == "mark" }
        assertTrue(terms.size >= 2, "the card's thumbnail and the term's symbol: $terms")
        assertTrue(BookGlossary.marked("Normal Summon. Add [[Big Welcome Labrynth]].").startsWith("[[Normal Summon]]"))
        assertEquals("a set of searches", BookGlossary.marked("a set of searches"), "lower case stays words")
        assertEquals("from the Deck", BookGlossary.marked("from the Deck"), "a zone stays words")
        assertEquals("[[Set Rotation]]", BookGlossary.marked("[[Set Rotation]]"), "never inside a name")
        val lesson = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Lesson>().first()
        val maxim = flow.block(lesson).first().pieces.first().drawing
        assertTrue(maxim.flat().none { it is Drawing.Group && it.kind == "mark" }, "no symbol in a maxim")
    }

    @Test
    fun newIsTheChangedCardTheStepNames() {
        val flow = BookFlow.of(faces, book, marks = marks)
        val line = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Line>().first { it.line.name == "Arianna, one card" }
        val states = frameStates(line.line, flow.kind)
        val last = line.line.steps.lastIndex
        assertEquals(setOf("Destructive Daruma Karma Cannon"), flow.newAfter(line.line.steps[last], states[last]))
        val board = flow.lineBoard(line, last).pieces.first().drawing
        assertEquals(1, board.flat().filterIsInstance<Drawing.Text>().count { it.text == "New" })
    }

    @Test
    fun theEngineFitsASlideAndALineHasOneHead() {
        val flow = BookFlow.of(faces, book, marks = marks, grid = BookSlides.WORDS, aside = true)
        val engine = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Engine>().first()
        flow.block(engine).first().pieces.forEach { p -> assertTrue(p.lines <= BookGrid.SLIDES.lines - 2, "a piece of ${p.lines} lines") }
        // A head slide and then the strip saying it again was the fault: never two slides running with the line's name.
        val named = slides.map { sl -> sl.flat().filterIsInstance<Drawing.Text>().any { it.size == 24f && it.text == "Arianna, one card" } }
        assertTrue(named.any { it })
        named.zipWithNext().forEachIndexed { i, (a, b) -> assertTrue(!(a && b), "slides ${i + 1} and ${i + 2} both name the line") }
    }

    private fun groups(ops: List<Drawing.Op>): List<Pair<String, List<Drawing.Op>>> = ops.flatMap { o ->
        when (o) {
            is Drawing.Group -> listOf(o.kind to o.ops)
            is Drawing.Clip -> groups(o.ops)
            is Drawing.Faded -> groups(o.ops)
            else -> emptyList()
        }
    }

    /** Left, top, right, bottom of what [ops] draw. */
    private fun bounds(ops: List<Drawing.Op>): FloatArray {
        val b = floatArrayOf(Float.MAX_VALUE, Float.MAX_VALUE, -Float.MAX_VALUE, -Float.MAX_VALUE)
        fun add(x: Float, y: Float, w: Float, h: Float) {
            b[0] = minOf(b[0], x); b[1] = minOf(b[1], y); b[2] = maxOf(b[2], x + w); b[3] = maxOf(b[3], y + h)
        }
        fun shape(s: Shape) = s.segs.forEach { g ->
            when (g) {
                is Shape.Move -> add(g.x, g.y, 0f, 0f)
                is Shape.To -> add(g.x, g.y, 0f, 0f)
                is Shape.Curve -> add(g.x, g.y, 0f, 0f)
                else -> Unit
            }
        }
        Drawing(0f, 0f, ops).flat().forEach { o ->
            when (o) {
                is Drawing.FillRgb -> add(o.x, o.top, o.w, o.h)
                is Drawing.Artwork -> add(o.x, o.top, o.w, o.h)
                is Drawing.Card -> add(o.x, o.top, o.w, o.h)
                is Drawing.Back -> add(o.x, o.top, o.w, o.h)
                is Drawing.FillRect -> add(o.x, o.top, o.w, o.h)
                is Drawing.StrokeRect -> add(o.x, o.top, o.w, o.h)
                is Drawing.Line -> { add(o.x1, o.top1, 0f, 0f); add(o.x2, o.top2, 0f, 0f) }
                is Drawing.Fill -> shape(o.shape)
                is Drawing.Stroke -> shape(o.shape)
                else -> Unit
            }
        }
        return b
    }

    private companion object {
        /**
         * The groups whose words are placed by their own rules: a chart's (`figure`), a formula's (`math`), TEXTBOOK.md §1,
         * and a designer's visual (`visual`, DESIGNER.md §2).
         */
        val SET_BY_THEIR_OWN = setOf("figure", "math", "visual")
    }
}
