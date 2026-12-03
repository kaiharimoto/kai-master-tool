package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookSlides
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.TrueType
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The guide as desktop slides (2026-12, `docs/guide/FORMAT.md` §2): 16 : 9, kept chapters only, contents that link. */
class BookSlidesTest {
    private fun font(name: String) = TrueType(File("../table/src/commonMain/composeResources/font/$name.ttf").readBytes())
    private val fonts = GuideFonts(font("inter_regular"), font("inter_bold"), font("jetbrainsmono_regular"), font("inter_medium"))
    private val book = BookSample.labrynth
    // Art for real cards only: a glossary term in `[[…]]` is drawn as its symbol, never a card's thumbnail.
    private val pictures = book.cards().filter { com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary.find(it) == null }.associateWith { name -> PdfImage(4, 6, ByteArray(4 * 6 * 3) { (name.length * 7).toByte() }) }

    private fun pages(pdf: String) = Regex("/Type\\s*/Page[^s]").findAll(pdf).count()

    @Test
    fun theSlidesAreSixteenByNineWithContentsLinksAndBookmarks() {
        val bytes = BookSlides.render(book, fonts, { pictures[it] }, null, "1 October 2026")
        File("build/report-samples").apply { mkdirs() }.resolve("book-slides.pdf").writeBytes(bytes)
        val pdf = String(bytes, Charsets.ISO_8859_1)
        assertTrue("/MediaBox [0 0 1280.0 720.0]" in pdf, "16 : 9")
        val written = book.chapters.filter { it.written }
        // The cover, the contents, an opener a chapter and a slide at least a block.
        val blocks = written.sumOf { c -> c.sections.sumOf { it.blocks.size } }
        assertTrue(pages(pdf) >= 2 + written.size + blocks / 2, "${pages(pdf)} slides for ${written.size} chapters, $blocks blocks")
        assertTrue(Regex("/Subtype /Link").findAll(pdf).count() >= written.size, "the contents link to the openers")
        assertEquals(written.size, Regex("/Title <FEFF").findAll(pdf).count() - 1, "a bookmark a chapter, and the document's title")
        // Each picture once, drawn again and again.
        assertTrue(Regex("/Subtype /Image").findAll(pdf).count() <= pictures.size)
        // A slide's words are at the slides' sizes: body 24.
        assertTrue(" 24 Tf" in pdf)
    }

    @Test
    fun theHeavySwarmsViewsNeverTravelInAnExport() {
        fun view(id: String, title: String) = GuideBook.Chapter(id = id, title = title, sections = listOf(GuideBook.Section(id = "$id/s", title = "Zzview $title", blocks = listOf(com.kaiharimoto.mastertool.core.ai.report.book.Block.Text("Not ready.", id = "$id/s/1")))))
        val withViews = book.copy(chapters = listOf(view("swarm-regional", "Front page")) + book.chapters + view("swarm-progress", "Progress"))
        assertTrue(GuideBook.isView(withViews.chapters.first()) && !GuideBook.kept(withViews.chapters.last()))
        assertEquals(book.chapters.filter { it.written }.map { it.id }, GuideBook.forExport(withViews).chapters.map { it.id })
        fun pagesOf(b: ByteArray) = pages(String(b, Charsets.ISO_8859_1))
        assertEquals(pagesOf(BookSlides.render(book, fonts, { pictures[it] }, null)), pagesOf(BookSlides.render(withViews, fonts, { pictures[it] }, null)), "the slides")
        assertEquals(pagesOf(BookPdf.render(book, fonts, { pictures[it] }, null)), pagesOf(BookPdf.render(withViews, fonts, { pictures[it] }, null)), "the phone PDF")
        val raw = mapOf(
            com.kaiharimoto.mastertool.core.ai.report.book.Weight.REGULAR to File("../table/src/commonMain/composeResources/font/inter_regular.ttf").readBytes(),
        )
        val html = com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.render(withViews, raw, com.kaiharimoto.mastertool.core.ai.report.book.Faces.of(fonts), { null })
        assertTrue("Zzview" !in html && "swarm-" !in html, "the HTML")
    }

    @Test
    fun oneTypefaceFamilyAndNoMonospace() {
        // kai (2026-12): one family for everything. The fixture's fonts carry JetBrains Mono; the book never embeds it.
        val mono = fonts.mono
        listOf(BookSlides.render(book, fonts, { pictures[it] }, null), BookPdf.render(book, fonts, { pictures[it] }, null)).forEach { bytes ->
            val pdf = String(bytes, Charsets.ISO_8859_1)
            assertEquals(3, Regex("/FontFile2").findAll(pdf).count(), "regular, medium and bold, each once")
            assertTrue("JetBrains" !in pdf, "no monospace in the book")
        }
        val faces = com.kaiharimoto.mastertool.core.ai.report.book.Faces.of(fonts)
        assertTrue(faces.figures.metrics === fonts.regular && faces.figures.metrics !== mono, "figures are the family's own")
        // A family without a medium sets it in its bold.
        val two = com.kaiharimoto.mastertool.core.ai.report.book.BookType(fonts.regular, fonts.bold)
        assertTrue(com.kaiharimoto.mastertool.core.ai.report.book.Faces.of(two).medium.metrics === fonts.bold)
    }

    @Test
    fun keptChaptersOnlyAndNeverAPlannedOne() {
        val planned = book.copy(chapters = book.chapters + GuideBook.Chapter(id = "later", title = "Planned for later")).withIds()
        val pdf = String(BookSlides.render(planned, fonts, { pictures[it] }, null), Charsets.ISO_8859_1)
        val plain = String(BookSlides.render(book, fonts, { pictures[it] }, null), Charsets.ISO_8859_1)
        assertEquals(pages(plain), pages(pdf), "a planned chapter adds no slide")
        // And the phone's PDF the same: kept chapters only.
        val phone = String(BookPdf.render(planned, fonts, { pictures[it] }, null), Charsets.ISO_8859_1)
        val phonePlain = String(BookPdf.render(book, fonts, { pictures[it] }, null), Charsets.ISO_8859_1)
        assertEquals(pages(phonePlain), pages(phone))
        // A drafts' filter is the caller's: none kept is a cover alone.
        val none = String(BookSlides.render(book.copy(sources = emptyList()), fonts, { pictures[it] }, null, kept = { false }), Charsets.ISO_8859_1)
        assertEquals(1, pages(none))
    }
}
