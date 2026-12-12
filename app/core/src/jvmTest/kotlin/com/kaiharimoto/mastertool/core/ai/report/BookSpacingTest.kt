package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.Shape
import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * The scroll's spacing, kai's board B (2026-12-08, `docs/guide/FORMAT.md` §2): A's density by block type, the small labels in
 * the margin. On the phone the body is one column; at a desk a label over words hangs in column 1 beside them; on the wide
 * desk callouts and a formula's words stand in the margin, and card entries, the deck and a too-wide table lie across ten
 * columns. A page (the PDF, the slides) keeps its own spacing.
 */
class BookSpacingTest {
    private val faces = GuideTestType.faces
    private val book = BookSample.textbook
    private val marks = BookMarks(card = { it }, stats = BookSample.cannonsStats)

    private fun flow(grid: BookGrid, scroll: BookFlow.Scroll?) = BookFlow.of(
        faces, book, BookSample.textbookMain, grid = grid, marks = marks, extra = BookSample.cannonsExtra, scroll = scroll,
    )

    private val phone by lazy { flow(BookGrid.PHONE, BookFlow.Scroll.PHONE) }
    private val desk by lazy { flow(BookGrid.DESK, BookFlow.Scroll.DESK) }
    private val wide by lazy { flow(BookGrid.DESK, BookFlow.Scroll.WIDE) }

    private fun items(f: BookFlow): List<BookFlow.Item> = f.chapters().flatMap { c -> c.opener + c.sections.flatMap { it.items } }

    private fun texts(d: Drawing) = d.flat().filterIsInstance<Drawing.Text>()

    @Test
    fun customHomeKeepsTheCardAndItsLabelAcrossReadingWidths() {
        val sample = book.copy(home = book.home.copy(enabled = true))
        val note = Block.Callout("Wait.", "note", "HERO of the Long Journey")
        val entry = Block.CardNotes(listOf(ReaderGuide.RoleCard(note.card, "One copy.")))
        for ((grid, layout) in listOf(
            BookGrid.PHONE to BookFlow.Scroll.PHONE,
            BookGrid.DESK to BookFlow.Scroll.DESK,
            BookGrid.DESK to BookFlow.Scroll.WIDE,
        )) {
            val f = BookFlow.of(faces, sample, grid = grid, scroll = layout)
            fun draw(b: Block) = f.block(b).single().pieces.single().drawing
            val d = draw(note)
            val art = d.flat().filterIsInstance<Drawing.Artwork>().single()
            assertEquals(Drawing.Artwork(note.card, 0f, 0f, grid.column, grid.column), art)
            assertTrue(d.flat().any { it is Drawing.Tag && it.tag == "card:" + note.card && it.x == art.x && it.top == art.top })
            val labels = texts(d).filter { it.size == 12f }
            val label = labels.joinToString(" ") { it.text }
            assertTrue(label.startsWith("Note") && note.card in label, label)
            val words = texts(d).first { it.text == note.text }
            assertEquals(f.bodyX, words.x)
            if (layout.hang) {
                assertTrue(labels.all { it.x == 0f && it.baseline >= art.h })
            } else {
                assertTrue(labels.all { it.x > art.w })
                assertTrue(words.baseline > maxOf(art.h, labels.last().baseline))
            }
            assertTrue(texts(d).all { it.baseline < d.height })
            assertEquals(note.card, draw(entry).flat().filterIsInstance<Drawing.Artwork>().single().name)
            val cardOnly = texts(draw(note.copy(kind = ""))).filter { it.size == 12f }.joinToString(" ") { it.text }
            assertEquals(note.card, cardOnly)
            val noCard = draw(note.copy(card = ""))
            assertTrue(noCard.flat().none { it is Drawing.Artwork })
            assertTrue(texts(noCard).any { it.text == "Note" })
        }
    }

    /** The labelled paragraph of the sample's "Where it breaks": "In the lines" over its words. */
    private fun labelled(f: BookFlow): BookFlow.Item = items(f).first { (it.block as? Block.Text)?.label == "In the lines" }

    @Test
    fun onThePhoneTheBodyIsOneColumn() {
        val d = labelled(phone).pieces.first().drawing
        val label = texts(d).first { it.text == "In the lines" }
        assertEquals(0f, label.x, 0.01f, "the label over the words, at the column's edge")
        val words = texts(d).filter { it.size == 16f }
        assertTrue(words.isNotEmpty() && words.minOf { it.x } < BookGrid.PHONE.col(2) - 1f, "the words from column 1, not column 2")
        assertTrue(words.minOf { it.baseline } > label.baseline, "under their label")
        // A section's title from column 1 too; a chapter's number still hangs in column 1, its title from column 2.
        val opener = phone.chapters().first().opener.first().pieces.first().drawing
        assertTrue(texts(opener).any { abs(it.x - BookGrid.PHONE.col(2)) < 0.01f && it.size == 24f }, "the chapter's title beside its number")
    }

    @Test
    fun atADeskTheSmallLabelsHangInTheMargin() {
        val d = labelled(desk).pieces.first().drawing
        val label = texts(d).first { it.text == "In the lines" }
        assertEquals(BookGrid.DESK.col(1), label.x, 0.01f, "in column 1")
        val first = texts(d).filter { it.size == 16f }.minBy { it.baseline }
        assertEquals(BookGrid.DESK.col(2), texts(d).filter { abs(it.baseline - first.baseline) < 0.01f }.minOf { it.x }, 0.01f, "the words from column 2")
        // Level: the label's capital and the words' first capital on one line.
        val cap = { t: Drawing.Text -> t.baseline - faces.byWeight.getValue(t.weight).capHeight(t.size) }
        assertEquals(cap(label), cap(first), 0.01f, "beside the words' first line, not over it")
    }

    @Test
    fun onTheWideDeskCalloutsAndAFormulasWordsStandInTheMargin() {
        val all = items(wide)
        val beside = all.filter { it.side?.block is Block.Callout }
        assertTrue(beside.isNotEmpty(), "a callout beside the block after it")
        // "Where it breaks": each choke point beside the paragraph after it; one with nothing as tall beside it (a section of
        // its title and the callout alone) stays in the words' column rather than leave a hole there.
        wide.chapters().first { it.title == "Where it breaks" }.sections.forEach { s ->
            val callouts = s.items.count { it.block is Block.Callout }
            val text = s.items.any { it.block is Block.Text }
            if (text) assertTrue(callouts == 0 && s.items.any { it.side?.block is Block.Callout }, "${s.title}: beside its paragraph")
            else assertTrue(s.items.none { it.side != null }, "${s.title}: nothing to stand beside")
        }
        assertTrue(all.count { it.block is Block.Callout } < items(desk).count { it.block is Block.Callout }, "fewer callouts in the words' column than at the desk")
        beside.forEach { i ->
            val d = i.side!!.pieces.first().drawing
            assertEquals(BookGrid.MARGIN.content, d.width, 0.01f, "laid out in the margin's four columns")
            assertTrue(i.side!!.id == i.side!!.block!!.id, "the callout keeps its id, so a link and a note land on it")
        }
        val formulas = all.filter { it.block is Block.Formula && (it.block as Block.Formula).words.isNotBlank() }
        assertTrue(formulas.isNotEmpty() && formulas.all { it.side != null }, "every formula's words beside it")
        formulas.forEach { f -> assertTrue(texts(f.pieces.first().drawing).none { it.size == 16f && it.text.length > 20 }, "its words are not under it as well") }
        // On the desk under 1600 px the same callouts are in the flow.
        assertTrue(items(desk).any { it.block is Block.Callout } && items(desk).none { it.side != null })
    }

    @Test
    fun cardEntriesGoTwoAcrossAtADeskAndOneAcrossOnThePhone() {
        fun rows(f: BookFlow) = items(f).filter { it.block is Block.CardNotes }
        val notes = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.CardNotes>()
        val count = notes.sumOf { it.cards.size }
        assertEquals(count, rows(phone).size, "one entry a row on the phone")
        assertEquals(notes.sumOf { (it.cards.size + 1) / 2 }, rows(desk).size, "two a row at a desk")
        assertTrue(rows(wide).all { it.wide } && rows(desk).none { it.wide }, "across ten columns only on the wide desk")
        // Each entry's art a column's square, its name from the next column.
        rows(wide).first().pieces.first().drawing.flat().filterIsInstance<Drawing.Artwork>().let { arts ->
            assertEquals(2, arts.size)
            arts.forEach { assertTrue(it.w == BookGrid.WIDE.column && it.h == it.w, "a column's square: ${it.w}×${it.h}") }
            assertEquals(listOf(BookGrid.WIDE.col(1), BookGrid.WIDE.col(6)), arts.map { it.x })
        }
    }

    @Test
    fun aLookupsKeyStandsSideBySideAtADesk() {
        fun keyRows(f: BookFlow) = items(f).filter { i -> i.block == null && texts(i.pieces.first().drawing).any { it.text.startsWith("Rank ") || it.text.startsWith("Level ") } }
        val heads = BookSample.cannonsExtra.size
        assertTrue(keyRows(phone).size > keyRows(desk).size, "one head an item on the phone, ${keyRows(phone).size}; side by side at a desk, ${keyRows(desk).size}")
        keyRows(desk).forEach { r -> assertTrue(texts(r.pieces.first().drawing).count { it.size == 12f && (it.text.startsWith("Rank ") || it.text.startsWith("Level ")) } <= BookGrid.DESK.columns / BookFlow.KEY_SPAN) }
        assertTrue(heads > 0)
    }

    @Test
    fun theScrollSpacesByLinesAndAPageByFields() {
        assertEquals(2, desk.gapLines(BookFlow.Gap.FIELD, 7), "a break in a section: two lines")
        assertEquals(2, desk.gapLines(BookFlow.Gap.KICKER, 7))
        assertEquals(1, desk.gapLines(BookFlow.Gap.LINE, 7))
        val page = flow(BookGrid.DESK, null)
        assertEquals(BookGrid.DESK.nextField(8) - 7, page.gapLines(BookFlow.Gap.FIELD, 7), "a page keeps its fields")
        listOf(desk, page).forEach { assertEquals(0, it.gapLines(BookFlow.Gap.FIELD, 1), "nothing above a section's first item") }
    }

    @Test
    fun everyWordOnTheScrollStartsOnAColumn() {
        listOf("phone" to phone, "desk" to desk, "wide" to wide).forEach { (name, f) ->
            items(f).forEach { i ->
                val grid = if (i.wide) BookGrid.WIDE else f.grid
                i.pieces.forEach { p -> onColumns("$name ${i.block?.let { it::class.simpleName }}", p.drawing, grid) }
                i.side?.pieces?.forEach { p -> onColumns("$name beside ${i.block?.let { it::class.simpleName }}", p.drawing, BookGrid.MARGIN) }
            }
        }
    }

    /** Frame A's rule (FORMAT.md §2, BookFrameATest) on a scroll's piece: every word outside a group starts on [grid]'s column. */
    private fun onColumns(where: String, d: Drawing, grid: BookGrid) {
        val lefts = (1..grid.columns).map { grid.col(it) }
        val rights = (1..grid.columns).map { grid.col(it) + grid.column }
        val ts = loose(d.ops).filterIsInstance<Drawing.Text>()
        val boxes = groups(d.ops).map { (kind, ops) -> kind to bounds(ops) }
        ts.forEach { t ->
            val face = faces.byWeight.getValue(t.weight)
            val end = t.x + face.width(t.text, t.size, t.tracking)
            val cap = face.capHeight(t.size)
            val ok = lefts.any { abs(it - t.x) < 0.01f } || rights.any { abs(it - end) < 0.05f } ||
                ts.any { o -> o !== t && abs(o.baseline - t.baseline) < 0.01f && o.x < t.x } ||
                boxes.any { (kind, b) -> kind == "mark" && b[1] <= t.baseline && b[3] >= t.baseline - cap && b[0] < t.x } ||
                boxes.any { (kind, b) -> kind == "card" && abs(b[0] - t.x) < 0.01f }
            assertTrue(ok, "$where: “${t.text}” starts at ${t.x}")
        }
    }

    private fun loose(ops: List<Drawing.Op>): List<Drawing.Op> = ops.flatMap { o ->
        when (o) {
            is Drawing.Clip -> loose(o.ops)
            is Drawing.Faded -> loose(o.ops)
            else -> listOf(o)
        }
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
        Drawing(0f, 0f, ops).flat().forEach { o ->
            when (o) {
                is Drawing.FillRgb -> add(o.x, o.top, o.w, o.h)
                is Drawing.Artwork -> add(o.x, o.top, o.w, o.h)
                is Drawing.Card -> add(o.x, o.top, o.w, o.h)
                is Drawing.Back -> add(o.x, o.top, o.w, o.h)
                is Drawing.FillRect -> add(o.x, o.top, o.w, o.h)
                is Drawing.StrokeRect -> add(o.x, o.top, o.w, o.h)
                is Drawing.Fill -> shape(o.shape, ::add)
                is Drawing.Stroke -> shape(o.shape, ::add)
                else -> Unit
            }
        }
        return b
    }

    private fun shape(s: Shape, add: (Float, Float, Float, Float) -> Unit) = s.segs.forEach { g ->
        when (g) {
            is Shape.Move -> add(g.x, g.y, 0f, 0f)
            is Shape.To -> add(g.x, g.y, 0f, 0f)
            is Shape.Curve -> add(g.x, g.y, 0f, 0f)
            else -> Unit
        }
    }

    @Test
    fun theScrollIsShorterThanThePagesSpacing() {
        // The sample book, stacked as the scroll stacks it (a section two lines down, a chapter four), against the desk's
        // page spacing before board B: the measure behind the boards' heights, held so a change cannot quietly undo it.
        fun height(f: BookFlow): Int = f.chapters().sumOf { c ->
            4 + stack(f, c.opener) + c.sections.sumOf { s -> 2 + stack(f, s.items) }
        }
        val before = height(flow(BookGrid.DESK, null))
        val after = height(desk)
        val wideAfter = height(wide)
        val phoneBefore = height(flow(BookGrid.PHONE, null))
        val phoneAfter = height(phone)
        val chapters = listOf("desk page" to flow(BookGrid.DESK, null), "desk" to desk, "wide" to wide, "phone page" to flow(BookGrid.PHONE, null), "phone" to phone)
            .joinToString("\n") { (name, f) -> name + ": " + f.chapters().joinToString(", ") { c -> "${c.number} " + (4 + stack(f, c.opener) + c.sections.sumOf { s -> 2 + stack(f, s.items) }) } }
        File("build/report-samples").apply { mkdirs() }.resolve("spacing.txt").writeText(
            "desk page spacing $before lines; desk scroll $after; wide desk $wideAfter; phone page spacing $phoneBefore; phone scroll $phoneAfter\n$chapters\n",
        )
        // Measured on 2026-12-08: 1159 against 1419 at the desk, 1122 on the wide desk, 1281 against 1392 on the phone.
        assertTrue(after < before * 0.85f, "the desk: $after lines against $before")
        assertTrue(wideAfter <= after, "the wide desk no taller than the desk: $wideAfter against $after")
        assertTrue(phoneAfter < phoneBefore, "the phone: $phoneAfter lines against $phoneBefore")
    }

    private fun stack(f: BookFlow, items: List<BookFlow.Item>): Int {
        var line = 1
        items.forEach { i ->
            line += f.gapLines(i.gap, line) + maxOf(i.lines, i.side?.lines ?: 0)
        }
        return line - 1
    }

    @Test
    fun aPageKeepsItsOwnSpacing() {
        // No scroll, no margin: the PDF and the slides draw what they drew.
        val page = flow(BookGrid.PHONE, null)
        assertTrue(items(page).none { it.side != null || it.wide })
        val d = labelled(page).pieces.first().drawing
        assertEquals(BookGrid.PHONE.col(2), texts(d).first { it.text == "In the lines" }.x, 0.01f)
        assertNotNull(page.chapters().firstOrNull())
        val empty = GuideBook("Empty").withIds()
        assertTrue(BookFlow.of(faces, empty, scroll = BookFlow.Scroll.WIDE).chapters().isEmpty())
    }
}
