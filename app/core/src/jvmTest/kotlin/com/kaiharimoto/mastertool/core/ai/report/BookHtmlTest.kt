package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookArt
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.SvgInk
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.pdf.TrueType
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The book as one HTML page (Phase H, H.6): contents that link, words as text, and the same drawings as SVG. */
class BookHtmlTest {
    private fun bytes(name: String) = File("../table/src/commonMain/composeResources/font/$name.ttf").readBytes()
    private val raw = mapOf(Weight.REGULAR to bytes("inter_regular"), Weight.MEDIUM to bytes("inter_medium"), Weight.BOLD to bytes("inter_bold"), Weight.MONO to bytes("jetbrainsmono_regular"))
    private val fonts = GuideFonts(TrueType(raw.getValue(Weight.REGULAR)), TrueType(raw.getValue(Weight.BOLD)), TrueType(raw.getValue(Weight.MONO)), TrueType(raw.getValue(Weight.MEDIUM)))
    private val faces = Faces.of(fonts)
    private val book = BookSample.labrynth
    // Art for real cards only (a glossary term in `[[…]]` is its symbol), and not for every one: a card with none is a quiet box.
    private val art: (String) -> String? = { name -> if (name.length % 3 == 0 || com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary.find(name) != null) null else "data:image/jpeg;base64,AAAA" }

    @Test
    fun theBookIsOnePageWithContentsThatLinkAndTheSameDrawings() {
        val html = BookHtml.render(book, raw, faces, art, "1 October 2026")
        File("build/report-samples").apply { mkdirs() }.resolve("book.html").writeText(html)
        assertTrue(html.startsWith("<!doctype html>"))
        assertTrue("@font-face{font-family:BookSans;font-weight:700;src:url(data:font/ttf;base64," in html, "the fonts inside")
        // One family (2026-12): the fixture hands in a monospace too, and the page embeds three faces of the sans alone.
        assertEquals(3, Regex("@font-face").findAll(html).count())
        assertTrue("BookMono" !in html && "monospace" !in html)
        // Every chapter and section is a place, and the contents link to each.
        book.chapters.forEach { c ->
            assertTrue("id=\"${c.id}\"" in html && "href=\"#${c.id}\"" in html, c.title)
            if (c.written) c.sections.forEach { s -> assertTrue("id=\"${s.id}\"" in html && "href=\"#${s.id}\"" in html, s.title) }
        }
        // Every picture is the drawing the app and the PDF paint: as many SVGs as the blocks have drawings.
        val art = BookArt.of(faces, book)
        val expected = book.chapters.filter { it.written }.flatMap { it.sections }.flatMap { it.blocks }.sumOf { b ->
            when (b) {
                is Block.Text -> 0
                is Block.Line -> art.drawings(b, BookHtml.COLUMN).size + when {
                    b.frames && b.line.steps.isNotEmpty() -> art.frames(b.line, BookHtml.FRAME).size
                    b.line.endBoard.isNotEmpty() || b.line.endSet.isNotEmpty() -> 1
                    else -> 0
                }
                else -> art.drawings(b, BookHtml.COLUMN).size
            }
        }
        // The drawings, without the one hidden library of pictures they use.
        val svgs = Regex("<svg .*?</svg>", RegexOption.DOT_MATCHES_ALL).findAll(html).map { it.value }.filter { "<defs>" !in it && "class=\"mk\"" !in it }.toList()
        assertTrue(expected > 0)
        // Each laid out twice: at the phone's column and the desk's (the review, 2026-12).
        assertEquals(expected * 2, svgs.size)
        assertEquals(expected, Regex("<figure class=\"ph\">").findAll(html).count() + Regex("<div class=\"frames ph\">.*?</div>", RegexOption.DOT_MATCHES_ALL).findAll(html).sumOf { Regex("<figure>").findAll(it.value).count() })
        // Each is well-formed XML, with no number a browser cannot read, and clip paths never collide.
        val parser = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }.newDocumentBuilder()
        svgs.forEach { parser.parse(it.byteInputStream()) }
        val numbers = Regex("\\s(?:x|y|x1|y1|x2|y2|width|height|font-size|stroke-width|opacity|letter-spacing)=\"([^\"]*)\"").findAll(svgs.joinToString("")).map { it.groupValues[1] }.toList()
        assertTrue(numbers.isNotEmpty())
        numbers.forEach { assertTrue(Regex("-?\\d+(\\.\\d+)?").matches(it), "a number a browser cannot read: $it") }
        val clips = Regex("clipPath id=\"(c\\d+)\"").findAll(html).map { it.groupValues[1] }.toList()
        assertEquals(clips.size, clips.toSet().size)
        // A card with no picture is a quiet box with its name, as in the PDF; one with a picture is an image, once in the
        // file however often it is drawn (2026-12), and every use of it names a picture that is there.
        assertEquals(1, Regex("href=\"data:image/jpeg;base64,AAAA\"").findAll(html).count(), "each picture once")
        val uses = Regex("<use href=\"#(p\\d+)\"").findAll(html).map { it.groupValues[1] }.toList()
        assertTrue(uses.size > 10, "the drawings use it: ${uses.size}")
        uses.toSet().forEach { assertTrue("<image id=\"$it\"" in html, it) }
        assertTrue("fill=\"#f2f2f2\"" in html)
        // Every block is a place.
        book.chapters.flatMap { it.sections }.flatMap { it.blocks }.forEach { b -> assertTrue("id=\"${b.id}\"" in html, b.id) }
        // The pictures are laid out at the phone's six columns and drawn at that size: none scaled down.
        svgs.forEach { svg ->
            val w = Regex("width=\"([\\d.]+)\"").find(svg)!!.groupValues[1].toFloat()
            assertTrue(w <= BookHtml.DESK + 0.5f, "a picture wider than the desk's column: $w")
        }
    }

    @Test
    fun theSampleDrawsATermsSymbolAndACardsThumbnailInItsWords() {
        val html = BookHtml.render(book, raw, faces, art)
        val marks = Regex("<svg [^>]*class=\"mk\".*?</svg>", RegexOption.DOT_MATCHES_ALL).findAll(html).map { it.value }.toList()
        assertTrue(marks.any { "<use " in it }, "a card's thumbnail: its art used from the page's one copy")
        assertTrue(marks.any { "<use " !in it && ("<path" in it || "<rect" in it) }, "a term's ink symbol")
    }

    @Test
    fun thePersonsMarksAreInIt() {
        val block = book.chapters.first().sections.first().blocks.first().id
        val notes = BookNotes().highlight(block, true, 1).note(block, "Mine & <yours>", 2)
        val html = BookHtml.render(book, raw, faces, art, notes = notes)
        assertTrue("<div class=\"b hl\" id=\"$block\">" in html)
        assertTrue("<aside class=\"note\"><p class=\"micro\">Your note</p><p>Mine &amp; &lt;yours&gt;</p></aside>" in html)
        assertTrue("b hl" !in BookHtml.render(book, raw, faces, art), "no marks, no bars")
    }

    @Test
    fun wordsAreTextAndEscaped() {
        val odd = GuideBook(
            "Fish & <Chips>",
            chapters = listOf(GuideBook.Chapter(title = "A \"first\" look", sections = listOf(GuideBook.Section(title = "One", blocks = listOf(Block.Text("Go <now> & win.", label = "Why")))))),
        ).withIds()
        val html = BookHtml.render(odd, raw, faces, { null })
        assertTrue("<h1>Fish &amp; &lt;Chips&gt;</h1>" in html)
        assertTrue("<p>Go &lt;now&gt; &amp; win.</p>" in html)
        assertTrue("<p class=\"label\">Why</p>" in html)
        assertTrue("&quot;first&quot;" in html || "\"first\"" in html)
    }

    @Test
    fun everySizeInThePageIsOnTheScale() {
        // The twin of the PDF's check (the review): every font-size the SVGs set is one of the six, none under 11 — with art
        // and with none, where a card's tile writes its name or nothing.
        val scale = com.kaiharimoto.mastertool.core.ai.report.book.BookGrid.PHONE.type.all.map { it.second.size }.toSet()
        listOf(art, { _: String -> null }).forEach { a ->
            val html = BookHtml.render(book, raw, faces, a)
            val sizes = Regex("font-size=\"([\\d.]+)\"").findAll(html).map { it.groupValues[1].toFloat() }.toSet()
            assertTrue(sizes.isNotEmpty())
            assertTrue(sizes.all { it in scale }, "off the scale: ${sizes - scale}")
        }
    }

    @Test
    fun noWordsInAPictureUnderElevenPoints() {
        // The grid (2026-12): pictures drawn at the size they are read, so their words are on the scale too.
        val art = BookArt.of(faces, book)
        val drawings = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.flatMap { b ->
            art.drawings(b, BookHtml.COLUMN) + if (b is Block.Line) art.frames(b.line, BookHtml.FRAME).map { it.drawing } else emptyList()
        }
        assertTrue(drawings.isNotEmpty())
        fun texts(ops: List<Drawing.Op>): List<Drawing.Text> = ops.flatMap { o ->
            when (o) {
                is Drawing.Text -> listOf(o)
                is Drawing.Clip -> texts(o.ops)
                is Drawing.Faded -> texts(o.ops)
                else -> emptyList()
            }
        }
        drawings.flatMap { texts(it.ops) }.forEach { t -> assertTrue(t.size >= 11f, "“${t.text}” at ${t.size}") }
    }

    @Test
    fun aPlannedChapterSaysSoAndANumberIsShort() {
        val planned = GuideBook("Empty", chapters = listOf(GuideBook.Chapter(title = "Lines"))).withIds()
        // An export carries kept chapters only (2026-12): a planned one is left out, unless the caller keeps it.
        assertTrue("Lines" !in BookHtml.render(planned, raw, faces, { null }).substringAfter("<main>"))
        assertTrue("Not written yet" in BookHtml.render(planned, raw, faces, { null }, kept = { true }))
        assertEquals("12.5", SvgInk.n(12.5f))
        assertEquals("-3", SvgInk.n(-3.001f))
        assertEquals("0.05", SvgInk.n(0.05f))
        assertEquals("#000000", SvgInk.gray(0f))
        assertEquals("#ffffff", SvgInk.gray(1f))
    }

    @Test
    fun aPuzzleHandKeepsItsAnswerBackUntilAskedFor() {
        // The interactive book (H.6): the reader draws a puzzle hand's question first, its verdict and answer once asked.
        val hand = Block.Hands.Hand(listOf("Ash Blossom & Joyous Spring", "Welcome Labrynth"), "keep", "Set Welcome and hold Ash.")
        val art = BookArt.of(faces, book)
        fun words(answer: Boolean) = art.puzzle(hand, 360f, answer).ops.filterIsInstance<Drawing.Text>().joinToString(" ") { it.text }
        // Micro caps set the question in capitals: compared without case.
        val asked = words(false).lowercase()
        assertTrue("what do you do with it?" in asked, asked)
        assertTrue("set welcome" !in asked && "keep" !in asked, asked)
        val answered = words(true).lowercase()
        assertTrue("set welcome" in answered && "keep" in answered, answered)
        // The PDF and the HTML print it whole, as before.
        assertEquals(art.puzzle(hand, 360f, true), art.drawings(Block.Hands(listOf(hand)), 360f).single())
    }
}
