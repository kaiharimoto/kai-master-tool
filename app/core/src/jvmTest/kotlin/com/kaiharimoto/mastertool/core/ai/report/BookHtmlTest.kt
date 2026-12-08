package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.SvgInk
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The guide as one HTML page (frame A's scroll): the phone's column, the same pieces as SVG, the family inside. */
class BookHtmlTest {
    private val raw = GuideTestType.raw
    private val faces = GuideTestType.faces
    private val book = BookSample.labrynth
    private val art: (String) -> String? = { name -> if (name.length % 3 == 0 || BookGlossary.find(name) != null) null else "data:image/jpeg;base64,AAAA" }

    @Test
    fun theBookIsOnePageOfTheSamePieces() {
        val html = BookHtml.render(book, raw, faces, art, "1 October 2026", fallback = GuideTestType.fallback)
        File("build/report-samples").apply { mkdirs() }.resolve("book.html").writeText(html)
        assertTrue(html.startsWith("<!doctype html>"))
        assertEquals(2, Regex("@font-face\\{font-family:BookSans").findAll(html).count(), "Instrument Sans Regular and Medium")
        assertTrue("font-weight:700" !in html, "nothing at 700")
        // Every kept chapter and section a place, every chapter linked from the contents.
        book.chapters.filter { GuideBook.kept(it) }.forEach { c ->
            assertTrue("id=\"${c.id}\"" in html && "href=\"#${c.id}\"" in html, c.title)
            c.sections.forEach { s -> assertTrue("id=\"${s.id}\"" in html, s.title) }
        }
        val svgs = Regex("<svg xmlns.*?</svg>", RegexOption.DOT_MATCHES_ALL).findAll(html).map { it.value }.filter { "<defs>" !in it }.toList()
        assertTrue(svgs.size > 20)
        val parser = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }.newDocumentBuilder()
        svgs.forEach { parser.parse(it.byteInputStream()) }
        // At the phone's column, never wider.
        svgs.forEach { svg -> assertTrue(Regex("width=\"([\\d.]+)\"").find(svg)!!.groupValues[1].toFloat().let { it <= BookHtml.COLUMN + 0.5f || it == BookHtml.DESK_COLUMN }) }
        // Each picture once, used where it is shown.
        assertEquals(1, Regex("href=\"data:image/jpeg;base64,AAAA\"").findAll(html).count())
        val uses = Regex("<use href=\"#(p\\d+)\"").findAll(html).map { it.groupValues[1] }.toList()
        assertTrue(uses.size > 10)
        uses.toSet().forEach { assertTrue("<image id=\"$it\"" in html, it) }
        val clips = Regex("clipPath id=\"(c\\d+)\"").findAll(html).map { it.groupValues[1] }.toList()
        assertEquals(clips.size, clips.toSet().size)
        // Three sizes, no grey words, no rules or borders.
        val sizes = Regex("font-size=\"([\\d.]+)\"").findAll(html).map { it.groupValues[1].toFloat() }.toSet()
        assertTrue(sizes.all { it in setOf(12f, 16f, 24f) }, "$sizes")
        assertTrue(Regex("<text [^>]*fill=\"#([0-9a-f]{6})\"").findAll(html).all { it.groupValues[1] == "000000" })
        assertTrue(Regex("border(-[a-z]+)?:").find(html.substringBefore("</style>").replace("box-sizing:border-box", "").replace("border:0;", "")) == null, "no rules")
    }

    /** The site's icons (option B): the publisher hands its links to the head; an export carries none. */
    @Test
    fun theHeadLinksTheSitesIconsOnlyWhenTheSiteAsks() {
        val site = BookHtml.render(book, raw, faces, art, head = com.kaiharimoto.mastertool.core.site.SitePublish.ICON_LINKS)
        val head = site.substringBefore("</head>")
        com.kaiharimoto.mastertool.core.site.SitePublish.ICONS.forEach { assertTrue("href=\"$it\"" in head, it) }
        assertTrue("<link rel=\"icon\"" !in BookHtml.render(book, raw, faces, art).substringBefore("</head>"), "an exported page links no icon it does not carry")
    }

    @Test
    fun theFallbackTravelsOnlyWhenAPageNeedsIt() {
        val plain = BookHtml.render(book, raw, faces, art, fallback = GuideTestType.fallback)
        assertTrue("BookFallback;font-weight" !in plain, "the sample needs no fallback")
        val starred = GuideBook("Stars", chapters = listOf(GuideBook.Chapter(title = "One", sections = listOf(GuideBook.Section(title = "A", blocks = listOf(Block.Text("Evil★Twin Ki-sikil")))))))
        val html = BookHtml.render(starred.withIds(), raw, faces, { null }, fallback = GuideTestType.fallback)
        assertEquals(2, Regex("@font-face\\{font-family:BookFallback").findAll(html).count())
    }

    @Test
    fun thePersonsMarksAreWords() {
        val block = book.chapters.first().sections.first().blocks.first().id
        val notes = BookNotes().highlight(block, true, 1).note(block, "Mine & <yours>", 2)
        val html = BookHtml.render(book, raw, faces, art, notes = notes)
        assertTrue(">Highlighted</text>" in html && ">Your note</text>" in html)
        assertTrue("Mine &amp; &lt;yours&gt;" in html)
        assertTrue(">Highlighted</text>" !in BookHtml.render(book, raw, faces, art))
    }

    @Test
    fun aPlannedChapterSaysSoAndANumberIsShort() {
        val planned = GuideBook("Empty", chapters = listOf(GuideBook.Chapter(title = "Lines"))).withIds()
        assertTrue("Not written yet" !in BookHtml.render(planned, raw, faces, { null }))
        assertTrue("Not written yet" in BookHtml.render(planned, raw, faces, { null }, kept = { true }))
        assertEquals("12.5", SvgInk.n(12.5f))
        assertEquals("-3", SvgInk.n(-3.001f))
        assertEquals("0.05", SvgInk.n(0.05f))
        assertEquals("#000000", SvgInk.gray(0f))
    }
}
