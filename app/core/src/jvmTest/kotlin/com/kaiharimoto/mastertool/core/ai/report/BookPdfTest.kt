package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The guide as a phone PDF (frame A): its pages, contents, links and bookmarks, sizes on the scale, a file that round-trips. */
class BookPdfTest {
    private val type = GuideTestType.type
    private val book = BookSample.labrynth

    // Art for real cards only: a glossary term in `[[…]]` is drawn as its symbol, never a card's thumbnail.
    private val pictures = book.cards().filter { BookGlossary.find(it) == null }.associateWith { name -> PdfImage(4, 6, ByteArray(4 * 6 * 3) { (name.length * 7).toByte() }) }

    private fun pages(pdf: String) = Regex("/Type\\s*/Page[^s]").findAll(pdf).count()

    @Test
    fun theBookIsAPhonePdfWithContentsLinksAndBookmarks() {
        val bytes = BookPdf.render(book, type, { pictures[it] }, null, "1 October 2026")
        File("build/report-samples").apply { mkdirs() }.resolve("book.pdf").writeBytes(bytes)
        val pdf = String(bytes, Charsets.ISO_8859_1)
        assertTrue(pdf.startsWith("%PDF-"))
        assertTrue("/MediaBox [0 0 400.0 866.0]" in pdf, "phone-shaped")
        val kept = book.chapters.filter { GuideBook.kept(it) }
        val sections = kept.sumOf { it.sections.size }
        // The cover, an opener a chapter and a page at least for its sections.
        assertTrue(pages(pdf) >= 1 + 2 * kept.count { it.sections.isNotEmpty() }, "${pages(pdf)} pages for ${kept.size} chapters")
        assertEquals(kept.size, Regex("/Subtype /Link").findAll(pdf).count(), "the contents link each chapter to its opener")
        assertTrue("/Outlines" in pdf, "bookmarks for a viewer's sidebar")
        assertEquals(kept.size + sections, Regex("/Title <FEFF").findAll(pdf).count() - 1, "a bookmark a chapter and a section, and the document's title")
    }

    @Test
    fun theWordsAreThreeSizesOfOneFamily() {
        // §3: 12, 16 and 24 — with art and without it, where a card writes its name at 12.
        listOf<(String) -> PdfImage?>({ null }, { pictures[it] }).forEach { art ->
            val pdf = String(BookPdf.render(book, type, art, null, "1 October 2026"), Charsets.ISO_8859_1)
            val sizes = Regex("""/F\d+ ([\d.]+) Tf""").findAll(pdf).map { it.groupValues[1].toFloat() }.toSet()
            assertTrue(sizes.isNotEmpty())
            assertTrue(sizes.all { it in setOf(12f, 16f, 24f) }, "off the scale: $sizes")
            // Instrument Sans Regular and Medium; Inter only where a character needs it.
            val embedded = Regex("/FontFile2").findAll(pdf).count()
            assertTrue(embedded in 2..4, "$embedded fonts")
            assertTrue("JetBrains" !in pdf)
        }
    }

    @Test
    fun aSectionsHeadKeepsWithItsFirstItem() {
        val placed = BookPdf.sections(book, type) { pictures[it] }
        assertEquals(book.chapters.filter { it.written }.sumOf { it.sections.size }, placed.size)
        placed.forEach { (id, pages) -> assertEquals(pages.first, pages.second, "$id: its head on page ${pages.first}, its first item on ${pages.second}") }
        val long = book.copy(chapters = book.chapters.map { c -> c.copy(sections = c.sections.map { s -> s.copy(blocks = listOf(Block.Text("Words. ".repeat(300))) + s.blocks) }) })
        BookPdf.sections(long, type) { pictures[it] }.forEach { (id, pages) -> assertEquals(pages.first, pages.second, id) }
    }

    @Test
    fun noPieceRunsPastThePagesLastLine() {
        // A page ends where its content does (§2): never past line 29 — a long table and a long engine included.
        val chain = (1..12).map { ReaderGuide.Edge("Card $it", "Card ${it + 1}", "searches") }
        val long = book.copy(chapters = book.chapters + GuideBook.Chapter(id = "long", title = "Long", sections = listOf(GuideBook.Section(id = "long/s", title = "S", blocks = listOf(
            Block.Table(listOf("Card", "Why"), (1..60).map { listOf("Card $it", "A reason that takes a line or two to say in full.") }, id = "long/s/2"),
            Block.Text("Words. ".repeat(400), id = "long/s/3"),
        ))))).withIds()
        val bottom = BookGrid.PHONE.lineY(BookGrid.PHONE.lines) + BookGrid.LINE
        BookPdf.recorded(long, type).forEachIndexed { i, page ->
            page.flat().filterIsInstance<Drawing.Text>().forEach { t -> assertTrue(t.baseline <= bottom, "page ${i + 1}: “${t.text}” at ${t.baseline}") }
        }
        assertTrue(chain.isNotEmpty())
    }

    @Test
    fun eachPictureIsEmbeddedOnce() {
        val pdf = String(BookPdf.render(book, type, { pictures[it] }, null), Charsets.ISO_8859_1)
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
        val again = GuideBook.read(GuideBook.write(read))!!
        assertEquals(read, again)
        val json = kotlinx.serialization.json.Json.parseToJsonElement(GuideBook.write(read)).toString()
        assertTrue(""""future":{"a":1}""" in json, json)
        assertTrue(String(BookPdf.render(read.withIds(), type, { null }, null), Charsets.ISO_8859_1).startsWith("%PDF-"))
    }

    @Test
    fun aFileThatIsThereButCannotBeReadIsNeverWrittenOver() {
        assertEquals("New", GuideBook.readForWrite(null) { GuideBook("New") }.getOrThrow().title)
        assertEquals("New", GuideBook.readForWrite("  ") { GuideBook("New") }.getOrThrow().title)
        assertEquals("Old", GuideBook.readForWrite(GuideBook.write(GuideBook("Old"))) { GuideBook("New") }.getOrThrow().title)
        assertTrue(GuideBook.readForWrite("{ this is not a book") { GuideBook("New") }.isFailure)
    }

    @Test
    fun thePersonsMarksPrintAsWordsBesideTheirBlocks() {
        val ids = book.chapters.flatMap { c -> c.sections.flatMap { s -> s.blocks.map { it.id } } }
        val notes = ids.fold(BookNotes()) { n, id -> n.highlight(id, true, 1).note(id, "A note. ".repeat(40), 2) }
        val plain = String(BookPdf.render(book, type, { pictures[it] }, null), Charsets.ISO_8859_1)
        val marked = String(BookPdf.render(book, type, { pictures[it] }, null, notes = notes), Charsets.ISO_8859_1)
        assertTrue(pages(marked) > pages(plain), "${pages(marked)} against ${pages(plain)}")
        // Words, not bars or boxes (§5): the recording has the labels and no rectangle outside a card.
        val words = BookPdf.recorded(book, type, notes).flatMap { p -> p.flat().filterIsInstance<Drawing.Text>().map { it.text } }
        assertTrue("Highlighted" in words && "Your note" in words)
    }

    @Test
    fun aBookWithNothingWrittenStillRenders() {
        val planned = GuideBook("Empty", chapters = listOf(GuideBook.Chapter(title = "Lines"))).withIds()
        assertTrue(String(BookPdf.render(planned, type, { null }, null), Charsets.ISO_8859_1).startsWith("%PDF-"))
    }

    @Test
    fun theBookRoundTripsAndReadsTolerantly() {
        assertEquals(book, GuideBook.read(GuideBook.write(book)))
        assertNull(GuideBook.read("not json"))
        val written = GuideBook.read("""{"title":"X","chapters":[{"title":"Lines","sections":[{"title":"One card","blocks":[{"type":"text","text":"Go."},{"type":"callout","text":"Careful.","kind":"misplay","later":1}]}]}]}""")
        assertNotNull(written)
        assertTrue(written.chapters.single().sections.single().blocks[1] is Block.Callout)
        val ids = book.chapters.flatMap { c -> listOf(c.id) + c.sections.flatMap { s -> listOf(s.id) + s.blocks.map { it.id } } }
        assertEquals(ids.size, ids.distinct().size)
        assertTrue(ids.none { it.isBlank() })
    }

    /** A page headed "Sources" closed a guide that has none (B167): the day it was updated stands under its last words. */
    @Test
    fun aGuideWithNoSourcesHasNoPageOfThem() {
        fun words(b: GuideBook) = BookPdf.recorded(b, type).map { p -> p.flat().filterIsInstance<Drawing.Text>().map { it.text } }
        val none = words(book.copy(sources = emptyList()))
        assertTrue(none.flatten().none { it == "Sources" } && "Updated 1 October 2026" in none.last())
        val some = words(book.copy(sources = listOf("The app's own")))
        assertEquals(none.size + 1, some.size)
        assertTrue("Sources" in some.last() && "Updated 1 October 2026" in some.last())
        assertTrue(words(GuideBook("Bare")).last().any { it.startsWith("Updated") })
    }
}
