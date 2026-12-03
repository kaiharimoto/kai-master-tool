package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookArt
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookMark
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.MarkedRun
import com.kaiharimoto.mastertool.core.ai.report.book.MarkedWords
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.TrueType
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Marks in the words (2026-12): laid out once, the same line breaks in every painter, each picture still once. */
class BookMarksTest {
    private fun bytes(name: String) = File("../table/src/commonMain/composeResources/font/$name.ttf").readBytes()
    private val raw = mapOf(Weight.REGULAR to bytes("inter_regular"), Weight.MEDIUM to bytes("inter_medium"), Weight.BOLD to bytes("inter_bold"), Weight.MONO to bytes("jetbrainsmono_regular"))
    private val fonts = GuideFonts(TrueType(raw.getValue(Weight.REGULAR)), TrueType(raw.getValue(Weight.BOLD)), TrueType(raw.getValue(Weight.MONO)), TrueType(raw.getValue(Weight.MEDIUM)))
    private val faces = Faces.of(fonts)
    private val cards = setOf("Arianna the Labrynth Servant", "Lady Labrynth of the Silver Castle")
    private val marks = BookMarks(card = { n -> n.takeIf { it in cards } }, deck = { n -> if (n == "Snake-Eye") "Lady Labrynth of the Silver Castle" else null })

    @Test
    fun aNamedCardDeckAndTermEachGetAMarkBeforeTheirName() {
        val text = "Open [[Arianna the Labrynth Servant]], play around [[Snake-Eye]], and hold your [[hand trap]] for the [[Battle Phase]]. [[Not a thing]] stays words."
        val lines = MarkedWords.lines(text, marks, faces.regular, 16f, 368f)
        val runs = lines.flatMap { it.runs }
        val kinds = runs.filterIsInstance<MarkedRun.Mark>().map { it.mark::class.simpleName }
        assertEquals(listOf("Card", "Deck", "Term", "Term"), kinds)
        val words = runs.filterIsInstance<MarkedRun.Words>().joinToString(" ") { it.text }
        assertTrue("[[" !in words && "]]" !in words, words)
        assertTrue("Not a thing stays words." in words, words)
        // Punctuation stays with the name before it.
        assertTrue(runs.filterIsInstance<MarkedRun.Words>().any { it.text.startsWith("Servant,") || it.text.contains("Servant,") }, words)
        // Every line fits, and the marks sit before their names.
        lines.forEach { l ->
            val last = l.runs.last()
            val end = last.x + if (last is MarkedRun.Words) faces.regular.width(last.text, 16f) else 0f
            assertTrue(end <= 368.5f, "a line too wide: $end")
        }
    }

    @Test
    fun aTermOnItsFirstMentionAParagraphCardsAndDecksOnEvery() {
        val text = "[[negate]] it, then [[negate]] again; [[Arianna the Labrynth Servant]] and [[Arianna the Labrynth Servant]] versus [[Snake-Eye]] and [[Snake-Eye]]."
        val kinds = MarkedWords.lines(text, marks, faces.regular, 16f, 368f).flatMap { it.runs }.filterIsInstance<MarkedRun.Mark>().map { it.mark::class.simpleName }
        assertEquals(listOf("Term", "Card", "Card", "Deck", "Deck"), kinds)
        // A new paragraph marks its terms again.
        assertEquals(1, MarkedWords.lines("And [[negate]].", marks, faces.regular, 16f, 368f).flatMap { it.runs }.count { it is MarkedRun.Mark })
    }

    @Test
    fun aSetCardWearsTheCardBackAtHalfOpacity() {
        val book = GuideBook("Set", chapters = listOf(GuideBook.Chapter(title = "C", sections = listOf(GuideBook.Section(title = "S", blocks = listOf(Block.Board(up = listOf("Arianna the Labrynth Servant"), down = listOf("Welcome Labrynth")))))))).withIds()
        val d = BookArt.of(faces, book).drawings(book.chapters[0].sections[0].blocks[0], 368f).single()
        val faded = d.ops.filterIsInstance<com.kaiharimoto.mastertool.core.ai.report.book.Drawing.Faded>()
        assertTrue(faded.any { f -> f.alpha == 0.5f && f.ops.any { it is com.kaiharimoto.mastertool.core.ai.report.book.Drawing.Back } }, "the back over the set card, at half")
        assertTrue(d.cards().any { it.name == "Welcome Labrynth" }, "the set card's own art under it")
        // The PDF embeds the back once however many set cards there are.
        val back = PdfImage(2, 3, ByteArray(18) { 1 })
        val pdf = String(BookPdf.render(book, fonts, { null }, null, back = back), Charsets.ISO_8859_1)
        assertEquals(1, Regex("/Subtype /Image").findAll(pdf).count())
    }

    @Test
    fun aMatchupIsNamedOnceAndCarriesItsDecksArtWhereverItIsNamed() {
        // The sample's matchups, each covered by a real card of the sample (the review, 2026-12: FORMAT.md §3's rule tested).
        val book = BookSample.labrynth
        val covers = mapOf("maliss" to "Maliss <P> Dormouse", "spell-heavy decks" to "Lady Labrynth of the Silver Castle")
        val decks = BookMarks(card = { n -> n.takeIf { BookGlossary.find(it) == null && it in book.cards() } }, deck = { n -> covers[n.lowercase()] })
        assertEquals("vs [[Maliss]]", decks.titled("vs Maliss"))
        assertEquals("Maliss", decks.deckIn("vs Maliss")?.name)
        assertEquals("vs Nobody", decks.titled("vs Nobody"))
        // The head says it with the stack; the ledger under it does not say it again.
        val html = BookHtml.render(book, raw, faces, { n -> if (n in book.cards() || n in covers.values) "data:image/jpeg;base64,${n.length}" else null }, marks = decks)
        val h3 = Regex("<h3>vs .*?</h3>", RegexOption.DOT_MATCHES_ALL).findAll(html).map { it.value }.toList()
        assertTrue(h3.size >= 2, "the matchup heads")
        h3.forEach { assertEquals(2, Regex("<use ").findAll(it).count(), "a deck's cover twice in its head: $it") }
        val section = book.chapters.flatMap { it.sections }.first { it.title == "vs Maliss" }
        val ledger = BookArt.of(faces, book, marks = decks).drawings(section.blocks.single(), 368f, section.title).single()
        val words = ledger.ops.filterIsInstance<com.kaiharimoto.mastertool.core.ai.report.book.Drawing.Text>().map { it.text }
        assertTrue(words.none { it == "Maliss" }, "not named again under its head: $words")
        // The phone PDF and the slides render with it, the slides drawing their deck and key card large.
        assertTrue(String(BookPdf.render(book, fonts, { null }, null, marks = decks), Charsets.ISO_8859_1).startsWith("%PDF-"))
        assertTrue(String(com.kaiharimoto.mastertool.core.ai.report.book.BookSlides.render(book, fonts, { null }, null, marks = decks), Charsets.ISO_8859_1).startsWith("%PDF-"))
    }

    @Test
    fun noMarksIsTheOldLayout() {
        val plain = "Open Arianna, then set two traps and pass."
        val a = MarkedWords.lines(plain, BookMarks.NONE, faces.regular, 16f, 200f).map { l -> l.runs.joinToString(" ") { (it as MarkedRun.Words).text } }
        val pen = com.kaiharimoto.mastertool.core.ai.report.book.Pen(faces, com.kaiharimoto.mastertool.core.ai.report.book.RecordingInk(), "")
        assertEquals(pen.wrap(plain, faces.regular, 16f, 200f), a)
        assertTrue(!pen.marked("[[Arianna]]"), "a pen with no marks sets words as before")
    }

    @Test
    fun thePdfAndTheHtmlDrawTheMarksAndEachPictureOnce() {
        val book = GuideBook(
            "Marks",
            chapters = listOf(GuideBook.Chapter(title = "One", sections = listOf(GuideBook.Section(title = "A", blocks = listOf(
                Block.Text("[[Arianna the Labrynth Servant]] then [[Arianna the Labrynth Servant]] again, against [[Snake-Eye]], before the [[End Phase]]."),
                Block.Ledger(ReaderGuide.Side("Snake-Eye", sideIn = listOf("Arianna the Labrynth Servant"))),
            ))))),
        ).withIds()
        val pictures = cards.associateWith { PdfImage(4, 6, ByteArray(4 * 6 * 3) { 9 }) }
        val pdf = String(BookPdf.render(book, fonts, { pictures[it] }, null, marks = marks), Charsets.ISO_8859_1)
        assertTrue(Regex("/Subtype /Image").findAll(pdf).count() <= pictures.size, "each picture once in the PDF")
        assertTrue(Regex("/Im\\d+ Do").findAll(pdf).count() >= 4, "the marks are drawn")
        val html = BookHtml.render(book, raw, faces, { n -> if (n in cards) "data:image/jpeg;base64,${n.length}" else null }, marks = marks)
        assertEquals(4, Regex("<svg [^>]*class=\"mk\"").findAll(html).count(), "a mark a name in the words: $html".take(200))
        cards.forEach { c -> assertEquals(1, Regex(Regex.escape("href=\"data:image/jpeg;base64,${c.length}\"")).findAll(html).count(), "each picture once") }
        assertTrue("[[" !in html.substringAfter("<main>"), "no markup left in the words")
        // The ledger's matchup carries its deck's art.
        val art = BookArt.of(faces, book, marks = marks)
        val ledger = art.drawings(book.chapters[0].sections[0].blocks[1], BookGrid.PHONE.content).single()
        assertTrue(ledger.cards().count { it.name == "Lady Labrynth of the Silver Castle" } >= 2, "the matchup with its deck's stack")
    }

    @Test
    fun theSampleNamesItsCardsAndTerms() {
        val all = BookSample.labrynth.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Text>().joinToString(" ") { it.text }
        val lines = MarkedWords.lines(all, BookMarks(card = { n -> n.takeIf { it in cards } }), faces.regular, 16f, 368f)
        val marked = lines.flatMap { it.runs }.filterIsInstance<MarkedRun.Mark>().map { it.mark }
        assertTrue(marked.any { it is BookMark.Card } && marked.any { it is BookMark.Term }, "$marked")
    }
}
