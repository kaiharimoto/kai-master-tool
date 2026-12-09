package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookVisuals
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.Lookups
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * The designer's visual (docs/guide/DESIGNER.md §2, §4, §6¾), the Cannons as the six panels the lead chose (2026-12-08):
 * every number the code's, both compositions inside their widths, filled boxes in a role and words in ink only, every role
 * named, an unknown composer drawing nothing, and the page painting roles through its own properties.
 */
class BookVisualsTest {
    private val faces = GuideTestType.faces
    private val stats = BookSample.cannonsStats
    private val extra = BookSample.cannonsExtra
    private val book = BookSample.textbook.withIds()
    private val visual = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Visual>().single()
    private val cannons = Lookups.Cannons.of(extra, stats)

    private fun flow(grid: BookGrid, scroll: BookFlow.Scroll? = null) =
        BookFlow.of(faces, book, BookSample.textbookMain, marks = BookMarks(stats = stats), grid = grid, extra = extra, scroll = scroll)

    private fun drawings(grid: BookGrid, scroll: BookFlow.Scroll? = null): List<Drawing> =
        flow(grid, scroll).block(visual).flatMap { it.pieces }.map { it.drawing }

    private fun words(ds: List<Drawing>) = ds.flatMap { d -> d.flat().filterIsInstance<Drawing.Text>() }

    @Test
    fun everyNumberIsTheCodesAndOnlyTheSplitsThisExtraDeckPays() {
        listOf(BookGrid.PHONE, BookGrid.DESK).forEach { grid ->
            val texts = words(drawings(grid)).map { it.text }.toSet()
            visual.targets.forEach { t ->
                assertTrue("Level or Rank $t" in texts, "${grid.name}: a panel for $t")
                val paid = cannons.splits(t).filter { it.paid }
                // Each paid split's notation, R + R + F, and its R·F under the table's mark; nothing the deck cannot pay.
                paid.forEach { s ->
                    assertEquals(s.n, 2 * s.rank + s.level)
                    assertEquals(t, s.rank + s.level)
                    assertTrue("${s.rank} + ${s.rank} + ${s.level}" in texts, "${grid.name}: $t at ${s.n}")
                    assertTrue("${s.rank}·${s.level}" in texts, "${grid.name}: the table's $t at ${s.n}")
                }
                cannons.splits(t).filter { !it.paid }.forEach { s ->
                    assertTrue("${s.rank} + ${s.rank} + ${s.level}" !in texts || paid.any { p -> p.rank == s.rank && p.level == s.level }, "${grid.name}: no faint row, $t at ${s.n}")
                }
            }
        }
        // The sample's Extra Deck pays these: the numbers the boards were drawn from (DESIGNER.md §6¾).
        assertEquals(listOf(7), cannons.splits(4).filter { it.paid }.map { it.n })
        assertEquals(listOf(9, 11), cannons.splits(7).filter { it.paid }.map { it.n })
    }

    @Test
    fun theDesktopsAndThePhonesCompositionsFitTheirWidths() {
        listOf(BookGrid.PHONE to 352f, BookGrid.DESK to 704f, BookGrid.SLIDES to BookGrid.SLIDES.span(BookGrid.SLIDES.columns)).forEach { (grid, width) ->
            val ds = drawings(grid)
            assertTrue(ds.size >= 3, "${grid.name}: the head, the panels, the foot as pieces a page may break between")
            ds.forEach { d ->
                d.flat().forEach { o ->
                    when (o) {
                        is Drawing.Paint -> assertTrue(o.x >= -0.01f && o.x + o.w <= width + 0.01f && o.top >= 0f && o.top + o.h <= d.height + 0.01f, "${grid.name}: $o")
                        is Drawing.Text -> {
                            val end = o.x + faces.byWeight.getValue(o.weight).width(o.text, o.size, o.tracking)
                            assertTrue(o.x >= -0.01f && end <= width + 0.5f, "${grid.name}: “${o.text}” runs to $end of $width")
                        }
                        else -> Unit
                    }
                }
            }
        }
        // The phone's composition is its own: a panel a piece, the full width; the desktop's three panels a row.
        val phoneTitles = drawings(BookGrid.PHONE).map { d -> d.flat().filterIsInstance<Drawing.Text>().count { it.text.startsWith("Level or Rank ") } }
        assertTrue(phoneTitles.filter { it > 0 }.all { it == 1 }, "phone: one panel a piece $phoneTitles")
        val deskTitles = drawings(BookGrid.DESK).map { d -> d.flat().filterIsInstance<Drawing.Text>().count { it.text.startsWith("Level or Rank ") } }
        assertEquals(listOf(3, 3), deskTitles.filter { it > 0 }, "desk: three panels a row")
    }

    @Test
    fun boxesInARoleAndWordsInInkOnlyEveryRoleNamed() {
        listOf(BookGrid.PHONE, BookGrid.DESK).forEach { grid ->
            val ds = drawings(grid)
            ds.forEach { d ->
                d.ops.forEach { o -> assertTrue(o is Drawing.Group && o.kind == "visual", "${grid.name}: everything inside the visual's group: $o") }
                d.flat().filter { it !is Drawing.Group }.forEach { o -> assertTrue(o is Drawing.Paint || o is Drawing.Text, "${grid.name}: $o") }
            }
            val texts = words(ds)
            texts.forEach { t ->
                assertEquals(0f, t.gray, "ink words")
                when (t.size) {
                    12f -> assertEquals(Weight.MEDIUM, t.weight)
                    16f -> assertTrue(t.weight == Weight.REGULAR || t.weight == Weight.MEDIUM)
                    24f -> assertEquals(Weight.REGULAR, t.weight)
                    else -> error("“${t.text}” at ${t.size}")
                }
            }
            val roles = ds.flatMap { d -> d.flat().filterIsInstance<Drawing.Paint>().map { it.role } }.toSet()
            assertEquals(BookVisuals.Palette.ROLES.toSet(), roles, grid.name)
            val said = texts.joinToString(" ") { it.text }
            listOf("Xyz Monster", "Fusion Monster", "their monster").forEach { assertTrue(it in said, "${grid.name}: “$it” named in type") }
            assertTrue("Effect" !in said, "their monster is a Level or Rank, never an Effect Monster (kai)")
        }
    }

    @Test
    fun aTargetNoTotalPaysSaysSoAndAnUnknownComposerDrawsNothing() {
        val f = flow(BookGrid.PHONE)
        // The sample's Extra Deck pays nothing at Level or Rank 2 (it would need two Rank 1 Xyz).
        assertTrue(cannons.splits(2).none { it.paid })
        val two = f.block(visual.copy(targets = listOf(2, 7))).flatMap { it.pieces }.flatMap { it.drawing.flat() }.filterIsInstance<Drawing.Text>().map { it.text }
        assertTrue(two.any { it.startsWith("No total pays a Level or Rank 2") }, "$two")
        assertTrue(f.block(visual.copy(of = "cannons.towers")).isEmpty(), "a composer this build does not have: the table it explains is there")
        assertTrue(flow(BookGrid.PHONE).let { BookFlow.of(faces, book, marks = BookMarks(stats = stats)) }.block(visual).isEmpty(), "no Extra Deck, nothing")
    }

    @Test
    fun itReadsAndRoundTripsAndAnOlderBuildKeepsIt() {
        val json = """{"title":"T","chapters":[{"id":"c","title":"C","sections":[{"id":"c/a","title":"A","blocks":[
            {"type":"lookup","id":"c/a/1","of":"cannons"},
            {"type":"visual","id":"c/a/2","of":"cannons.panels","for":"c/a/1","targets":[6,7,8],"desk":"panels-across","phone":"panels-down","checked":["desk","phone"]}
            ]}]}]}"""
        val read = assertNotNull(GuideBook.read(json))
        val v = read.chapters.single().sections.single().blocks[1] as Block.Visual
        assertEquals(Block.Visual("cannons.panels", "c/a/1", listOf(6, 7, 8), "panels-across", "panels-down", listOf("desk", "phone"), "c/a/2"), v)
        assertEquals(read, GuideBook.read(GuideBook.write(read)))
        // An older build has no "visual" kind: its BlockList keeps the block as Unknown and writes it back as it came.
        val later = json.replace("\"type\":\"visual\"", "\"type\":\"visual-from-a-later-build\"")
        val kept = assertNotNull(GuideBook.read(later)).chapters.single().sections.single().blocks[1]
        assertTrue(kept is Block.Unknown, "$kept")
        assertEquals(GuideBook.read(later), GuideBook.read(GuideBook.write(assertNotNull(GuideBook.read(later)))))
    }

    @Test
    fun theWriterRefusesAComposerItLacksOrABlockNotThere() {
        val chapter = book.chapters.first { c -> c.sections.any { s -> s.blocks.any { it is Block.Visual } } }
        assertEquals(emptyList(), BookWriter.visual(visual, chapter))
        assertTrue(BookWriter.visual(visual.copy(of = "cannons.towers"), chapter).single().contains("cannons.panels"))
        assertTrue(BookWriter.visual(visual.copy(explains = "nowhere"), chapter).single().contains("\"for\""))
        assertTrue(BookWriter.visual(visual.copy(targets = listOf(0, 14)), chapter).single().contains("1 to 13"))
    }

    @Test
    fun thePagePaintsRolesThroughItsOwnPropertiesAndThePdfInItsLightSteps() {
        val html = BookHtml.render(book, GuideTestType.raw, faces, { null }, extra = extra, marks = BookMarks(stats = stats), deck = BookSample.textbookMain)
        BookVisuals.Palette.ROLES.forEach { role ->
            val hex = BookVisuals.Palette.hex(BookVisuals.Palette.light(role))
            assertTrue("--v-$role:$hex" in html, "the page's property for $role")
            assertTrue("fill=\"var(--v-$role,$hex)\"" in html, "a box painted through it, $role")
        }
        // The dark steps differ from the light ones for every role: the Xyz above all, which on black is lit, not black.
        BookVisuals.Palette.ROLES.forEach { assertTrue(BookVisuals.Palette.light(it) != BookVisuals.Palette.dark(it), it) }
        assertEquals(0x616161, BookVisuals.Palette.dark(BookVisuals.Palette.XYZ))
    }
}
