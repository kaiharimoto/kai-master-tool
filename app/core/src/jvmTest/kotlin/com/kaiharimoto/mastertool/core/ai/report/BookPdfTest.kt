package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookArt
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.TrueType
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The guide as a book (1.0.67): a PDF with its contents, links and bookmarks; drawings that fit; a file that round-trips. */
class BookPdfTest {
    private fun font(name: String) = TrueType(File("../table/src/commonMain/composeResources/font/$name.ttf").readBytes())
    private val fonts = GuideFonts(font("inter_regular"), font("inter_bold"), font("jetbrainsmono_regular"), font("inter_medium"))
    private val book = BookSample.labrynth
    // Art for real cards only: a glossary term in `[[…]]` is drawn as its symbol, never a card's thumbnail.
    private val pictures = book.cards().filter { com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary.find(it) == null }.associateWith { name -> PdfImage(4, 6, ByteArray(4 * 6 * 3) { (name.length * 7).toByte() }) }

    private fun pages(pdf: String) = Regex("/Type\\s*/Page[^s]").findAll(pdf).count()

    @Test
    fun theBookIsAPhonePdfWithContentsLinksAndBookmarks() {
        val bytes = BookPdf.render(book, fonts, { pictures[it] }, null, "1 October 2026")
        File("build/report-samples").apply { mkdirs() }.resolve("book.pdf").writeBytes(bytes)
        val pdf = String(bytes, Charsets.ISO_8859_1)
        assertTrue(pdf.startsWith("%PDF-"))
        assertTrue("/MediaBox [0 0 400.0 866.0]" in pdf, "phone-shaped")
        val sections = book.chapters.sumOf { it.sections.size }
        // Chapters start a page; sections run on (2026-12): the cover, then at least a page a chapter, and fewer than a page
        // and a half a section of the old layout's.
        assertTrue(pages(pdf) > book.chapters.size, "a page at least a chapter: ${pages(pdf)} for ${book.chapters.size} chapters")
        assertTrue("/Subtype /Link" in pdf, "the contents link to their pages")
        val links = Regex("/Subtype /Link").findAll(pdf).count()
        assertTrue(links >= book.chapters.size + sections, "every chapter and section linked at least once: $links")
        assertTrue("/Outlines" in pdf, "bookmarks for a viewer's sidebar")
        assertEquals(book.chapters.size + sections, Regex("/Title <FEFF").findAll(pdf).count() - 1, "a bookmark a chapter and a section, and the document's title")
    }

    @Test
    fun theWordsSitOnTheGrid() {
        // Every size in the whole PDF is one of the phone's six, and none is under 11 (FORMAT.md §2) — the pictures' words,
        // the big numbers and a card with no art included.
        val noArt = String(BookPdf.render(book, fonts, { null }, null, "1 October 2026"), Charsets.ISO_8859_1)
        val withArt = String(BookPdf.render(book, fonts, { pictures[it] }, null, "1 October 2026"), Charsets.ISO_8859_1)
        val scale = BookGrid.PHONE.type.all.map { it.second.size }.toSet()
        listOf(noArt, withArt).forEach { pdf ->
            val sizes = Regex("""/F\d+ ([\d.]+) Tf""").findAll(pdf).map { it.groupValues[1].toFloat() }.toSet()
            assertTrue(sizes.isNotEmpty())
            assertTrue(sizes.all { it in scale }, "off the scale: ${sizes - scale}")
        }
    }

    @Test
    fun noDrawingIsTallerThanAPageUnderItsHead() {
        // A head and its picture always fit one fresh page (the review, 2026-12): the hub graph's tiles shrink, a table splits.
        val chain = (1..12).map { ReaderGuide.Edge("Card $it", "Card ${it + 1}", "searches") }
        val long = book.copy(chapters = book.chapters + GuideBook.Chapter(id = "long", title = "Long", sections = listOf(GuideBook.Section(id = "long/s", title = "S", blocks = listOf(
            Block.Engine(chain, id = "long/s/1"),
            Block.Table(listOf("Card", "Why"), (1..60).map { listOf("Card $it", "A reason that takes a line or two to say in full.") }, id = "long/s/2"),
        )))))
        val art = BookArt.of(Faces.of(fonts), long, maxHeight = BookPdf.MAX_DRAWING)
        long.chapters.flatMap { it.sections }.flatMap { it.blocks }.forEach { b ->
            art.drawings(b, BookPdf.CW).forEach { d -> assertTrue(d.height <= BookPdf.MAX_DRAWING + 0.5f, "${b.id}: ${d.height} over ${BookPdf.MAX_DRAWING}") }
        }
        // The table's parts keep every row.
        val parts = art.drawings(long.chapters.last().sections.single().blocks[1], BookPdf.CW)
        assertTrue(parts.size > 1)
        BookPdf.sections(long, fonts) { pictures[it] }.forEach { (id, pages) -> assertEquals(pages.first, pages.second, id) }
    }

    @Test
    fun noPageEndsOnASectionHead() {
        // A head keeps with its first block (2026-12, the review): the page its head is on is the page its first block begins.
        val placed = BookPdf.sections(book, fonts) { pictures[it] }
        assertEquals(book.chapters.filter { it.written }.sumOf { it.sections.size }, placed.size)
        placed.forEach { (id, pages) -> assertEquals(pages.first, pages.second, "$id: its head on page ${pages.first}, its first block on ${pages.second}") }
        // And with every block a long note, a long book still keeps them.
        val long = book.copy(chapters = book.chapters.map { c -> c.copy(sections = c.sections.map { s -> s.copy(blocks = listOf(Block.Text("Words. ".repeat(300))) + s.blocks) }) })
        BookPdf.sections(long, fonts) { pictures[it] }.forEach { (id, pages) -> assertEquals(pages.first, pages.second, id) }
    }

    @Test
    fun eachPictureIsEmbeddedOnce() {
        val pdf = String(BookPdf.render(book, fonts, { pictures[it] }, null), Charsets.ISO_8859_1)
        val images = Regex("/Subtype /Image").findAll(pdf).count()
        val drawn = Regex("/Im\\d+ Do").findAll(pdf).count()
        assertTrue(images <= pictures.size, "$images pictures for ${pictures.size} cards")
        assertTrue(drawn > images, "a picture is one object, drawn again and again: $drawn draws of $images")
    }

    @Test
    fun aBlockOfAKindFromALaterVersionIsKeptNotTheBookLost() {
        val later = """{"title":"X","chapters":[{"id":"c","title":"Lines","sections":[{"id":"c/s","title":"One card","blocks":[
            {"type":"text","id":"c/s/1","text":"Go."},
            {"type":"filmstrip","id":"c/s/2","boards":[{"up":["Arianna"]}],"future":{"a":1}},
            {"type":"odds","id":"c/s/3","rows":"not a list"}]}]}]}"""
        val read = assertNotNull(GuideBook.read(later), "the book reads")
        val blocks = read.chapters.single().sections.single().blocks
        assertEquals(3, blocks.size)
        assertTrue(blocks[0] is Block.Text)
        val kept = blocks[1] as Block.Unknown
        assertEquals("filmstrip", kept.kind)
        assertEquals("c/s/2", kept.id)
        assertTrue(blocks[2] is Block.Unknown, "a known kind written wrong is kept too")
        // Written back as it came, so an older device never loses what a newer one wrote.
        val again = GuideBook.read(GuideBook.write(read))!!
        assertEquals(read, again)
        val json = kotlinx.serialization.json.Json.parseToJsonElement(GuideBook.write(read)).toString()
        assertTrue(""""future":{"a":1}""" in json, json)
        // It draws as nothing, and the PDF still renders.
        assertTrue(String(BookPdf.render(read.withIds(), fonts, { null }, null), Charsets.ISO_8859_1).startsWith("%PDF-"))
    }

    @Test
    fun aFileThatIsThereButCannotBeReadIsNeverWrittenOver() {
        assertEquals("New", GuideBook.readForWrite(null) { GuideBook("New") }.getOrThrow().title)
        assertEquals("New", GuideBook.readForWrite("  ") { GuideBook("New") }.getOrThrow().title)
        assertEquals("Old", GuideBook.readForWrite(GuideBook.write(GuideBook("Old"))) { GuideBook("New") }.getOrThrow().title)
        assertTrue(GuideBook.readForWrite("{ this is not a book") { GuideBook("New") }.isFailure)
    }

    @Test
    fun thePersonsMarksPrintBesideTheirBlocks() {
        val ids = book.chapters.flatMap { c -> c.sections.flatMap { s -> s.blocks.map { it.id } } }
        // Every block marked, the longest note: the pages still lay out, and there are more of them.
        val notes = ids.fold(BookNotes()) { n, id -> n.highlight(id, true, 1).note(id, "A note. ".repeat(40), 2) }
        val plain = String(BookPdf.render(book, fonts, { pictures[it] }, null), Charsets.ISO_8859_1)
        val marked = String(BookPdf.render(book, fonts, { pictures[it] }, null, notes = notes), Charsets.ISO_8859_1)
        assertTrue(marked.startsWith("%PDF-"))
        assertTrue(pages(marked) > pages(plain), "${pages(marked)} against ${pages(plain)}")
    }

    @Test
    fun aBookWithNothingWrittenStillRenders() {
        val planned = GuideBook("Empty", chapters = listOf(GuideBook.Chapter(title = "Lines"))).withIds()
        assertTrue(String(BookPdf.render(planned, fonts, { null }, null), Charsets.ISO_8859_1).startsWith("%PDF-"))
    }

    @Test
    fun theBookRoundTripsAndReadsTolerantly() {
        val again = GuideBook.read(GuideBook.write(book))
        assertEquals(book, again)
        assertNull(GuideBook.read("not json"))
        val written = GuideBook.read("""{"title":"X","chapters":[{"title":"Lines","sections":[{"title":"One card","blocks":[{"type":"text","text":"Go."},{"type":"callout","text":"Careful.","kind":"misplay","later":1}]}]}]}""")
        assertNotNull(written)
        assertTrue(written.chapters.single().sections.single().blocks[1] is Block.Callout)
        // Ids are given where they are missing, and are unique.
        val ids = book.chapters.flatMap { c -> listOf(c.id) + c.sections.flatMap { s -> listOf(s.id) + s.blocks.map { it.id } } }
        assertEquals(ids.size, ids.distinct().size)
        assertTrue(ids.none { it.isBlank() })
    }

    @Test
    fun everyDrawingStaysInsideItsWidth() {
        val faces = Faces.of(fonts)
        val art = BookArt(faces, book, GuideFacts.of(book.roles, null), { if (it.contains("Welcome") || it.contains("Trap") || it.contains("Cannon")) 'T' else 'M' }, { 3 })
        val width = 360f
        book.chapters.flatMap { it.sections }.flatMap { it.blocks }.forEach { b ->
            art.drawings(b, width).forEach { d ->
                d.ops.filterIsInstance<com.kaiharimoto.mastertool.core.ai.report.book.Drawing.Card>().forEach { c ->
                    assertTrue(c.x >= -0.5f && c.x + c.w <= width + 0.5f, "${b::class.simpleName}: ${c.name} at ${c.x}+${c.w}")
                }
                assertTrue(d.height > 0f, "${b::class.simpleName} has a height")
            }
        }
        // A line's frames: one a step, the last its end board.
        val line = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Line>().first()
        val frames = art.frames(line.line, 170f)
        assertEquals(line.line.steps.size, frames.size)
        assertTrue(line.line.endBoard.all { n -> frames.last().drawing.cards().any { it.name == n } })
    }
}
