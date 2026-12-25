package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookSlides
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The guide as desktop slides (frame A, §8 `07-slide`): 16 : 9, kept chapters only, a line as its strip. */
class BookSlidesTest {
    private val type = GuideTestType.type
    private val book = BookSample.labrynth
    private val pictures = book.cards().filter { BookGlossary.find(it) == null }.associateWith { name -> PdfImage(4, 6, ByteArray(4 * 6 * 3) { (name.length * 7).toByte() }) }

    private fun pages(pdf: String) = Regex("/Type\\s*/Page[^s]").findAll(pdf).count()

    @Test
    fun theSlidesAreSixteenByNineWithContentsAndLinks() {
        val bytes = BookSlides.render(book, type, { pictures[it] }, null, "1 October 2026")
        File("build/report-samples").apply { mkdirs() }.resolve("book-slides.pdf").writeBytes(bytes)
        val pdf = String(bytes, Charsets.ISO_8859_1)
        assertTrue("/MediaBox [0 0 1280.0 720.0]" in pdf, "16 : 9")
        val written = book.chapters.filter { it.written }
        assertTrue(pages(pdf) >= 2 + written.size + written.sumOf { it.sections.size }, "the cover, the contents, an opener a chapter and a slide a section")
        assertEquals(written.size, Regex("/Subtype /Link").findAll(pdf).count(), "the contents link to the openers")
        assertTrue(Regex("/Subtype /Image").findAll(pdf).count() <= pictures.size, "each picture once")
        val sizes = Regex("""/F\d+ ([\d.]+) Tf""").findAll(pdf).map { it.groupValues[1].toFloat() }.toSet()
        assertTrue(sizes.all { it in setOf(12f, 16f, 24f) }, "$sizes")
    }

    @Test
    fun aLineIsAStripOfUpToFiveStepsTwoColumnsEach() {
        val line = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Line>().first { it.line.steps.size >= 2 }
        val g = BookGrid.SLIDES
        val slides = BookSlides.recorded(book, type)
        // The step numbers at 24/32 on line 6, one every two columns.
        val numbers = slides.map { s -> s.flat().filterIsInstance<Drawing.Text>().filter { it.size == 24f && it.text.toIntOrNull() != null && it.baseline in g.lineY(6)..g.lineY(7) } }
        val strip = numbers.first { it.size >= 2 }
        assertTrue(strip.size <= BookSlides.STRIP)
        strip.forEachIndexed { k, t -> assertEquals(g.x(1 + 2 * k), t.x, 0.01f, "step ${t.text}") }
        assertTrue(line.line.steps.isNotEmpty())
    }

    @Test
    fun theHeavySwarmsViewsNeverTravelInAnExport() {
        fun view(id: String, title: String) = GuideBook.Chapter(id = id, title = title, sections = listOf(GuideBook.Section(id = "$id/s", title = "Zzview $title", blocks = listOf(Block.Text("Not ready.", id = "$id/s/1")))))
        val withViews = book.copy(chapters = listOf(view("swarm-regional", "Front page")) + book.chapters + view("swarm-progress", "Progress"))
        assertTrue(GuideBook.isView(withViews.chapters.first()) && !GuideBook.kept(withViews.chapters.last()))
        assertEquals(book.chapters.filter { it.written }.map { it.id }, GuideBook.forExport(withViews).chapters.map { it.id })
        fun pagesOf(b: ByteArray) = pages(String(b, Charsets.ISO_8859_1))
        assertEquals(pagesOf(BookSlides.render(book, type, { pictures[it] }, null)), pagesOf(BookSlides.render(withViews, type, { pictures[it] }, null)), "the slides")
        assertEquals(pagesOf(BookPdf.render(book, type, { pictures[it] }, null)), pagesOf(BookPdf.render(withViews, type, { pictures[it] }, null)), "the phone PDF")
        val html = BookHtml.render(withViews, GuideTestType.raw, GuideTestType.faces, { null })
        assertTrue("Zzview" !in html && "swarm-" !in html, "the HTML")
    }

    @Test
    fun keptChaptersOnlyAndNeverAPlannedOne() {
        val planned = book.copy(chapters = book.chapters + GuideBook.Chapter(id = "later", title = "Planned for later")).withIds()
        assertEquals(pages(String(BookSlides.render(book, type, { pictures[it] }, null), Charsets.ISO_8859_1)), pages(String(BookSlides.render(planned, type, { pictures[it] }, null), Charsets.ISO_8859_1)))
        assertEquals(pages(String(BookPdf.render(book, type, { pictures[it] }, null), Charsets.ISO_8859_1)), pages(String(BookPdf.render(planned, type, { pictures[it] }, null), Charsets.ISO_8859_1)))
        val none = String(BookSlides.render(book.copy(sources = emptyList()), type, { pictures[it] }, null, kept = { false }), Charsets.ISO_8859_1)
        assertEquals(1, pages(none), "a cover alone")
    }

    /** As the pages do (B167): no slide of sources where there are none. */
    @Test
    fun aGuideWithNoSourcesHasNoSlideOfThem() {
        fun words(b: GuideBook) = BookSlides.recorded(b, type).map { p -> p.flat().filterIsInstance<Drawing.Text>().map { it.text } }
        val none = words(book.copy(sources = emptyList()))
        assertTrue(none.flatten().none { it == "Sources" } && "Updated 1 October 2026" in none.last())
        assertTrue("Sources" in words(book.copy(sources = listOf("The app's own"))).last())
        assertTrue(words(GuideBook("Bare")).last().any { it.startsWith("Updated") })
    }
}
