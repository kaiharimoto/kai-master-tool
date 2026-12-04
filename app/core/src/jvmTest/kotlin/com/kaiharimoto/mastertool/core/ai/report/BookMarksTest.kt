package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookMark
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookSlides
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.MarkedRun
import com.kaiharimoto.mastertool.core.ai.report.book.MarkedWords
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Marks in the words (§6a, §7): laid out once, kept to the word after them, each picture still once. */
class BookMarksTest {
    private val type = GuideTestType.type
    private val faces = GuideTestType.faces
    private val cards = setOf("Arianna the Labrynth Servant", "Lady Labrynth of the Silver Castle")
    private val marks = BookMarks(card = { n -> n.takeIf { it in cards } }, deck = { n -> if (n == "Snake-Eye") "Lady Labrynth of the Silver Castle" else null })

    private fun lines(text: String, m: BookMarks = marks, width: Float = 352f) = MarkedWords.lines(text, m, faces.regular, faces.medium, 16f, width, 0f)

    @Test
    fun aNamedCardDeckAndTermEachGetAMarkBeforeTheirName() {
        val text = "Open [[Arianna the Labrynth Servant]], play around [[Snake-Eye]], and hold your [[hand trap]] for the [[Battle Phase]]. [[Not a thing]] stays words."
        val ls = lines(text)
        val runs = ls.flatMap { it.runs }
        assertEquals(listOf("Card", "Deck", "Term", "Term"), runs.filterIsInstance<MarkedRun.Mark>().map { it.mark::class.simpleName })
        val words = runs.filterIsInstance<MarkedRun.Words>().joinToString(" ") { it.text }
        assertTrue("[[" !in words && "]]" !in words, words)
        assertTrue("Not a thing stays words." in words, words)
        ls.forEach { l ->
            val last = l.runs.last()
            val end = last.x + if (last is MarkedRun.Words) faces.regular.width(last.text, 16f) else 0f
            assertTrue(end <= 352.5f, "a line too wide: $end")
        }
    }

    @Test
    fun aMarkNeverEndsALineApartFromItsWord() {
        // §6a: at every width, a mark is followed on its own line by the word it marks.
        (120..352 step 7).forEach { w ->
            lines("Then [[Arianna the Labrynth Servant]] searches, and [[Snake-Eye]] answers with a [[hand trap]] at once.", width = w.toFloat()).forEach { l ->
                assertTrue(l.runs.last() !is MarkedRun.Mark, "at $w a line ends on a mark")
            }
        }
    }

    @Test
    fun aTermOnItsFirstMentionAParagraphCardsAndDecksOnEvery() {
        val text = "[[negate]] it, then [[negate]] again; [[Arianna the Labrynth Servant]] and [[Arianna the Labrynth Servant]] versus [[Snake-Eye]] and [[Snake-Eye]]."
        assertEquals(listOf("Term", "Card", "Card", "Deck", "Deck"), lines(text).flatMap { it.runs }.filterIsInstance<MarkedRun.Mark>().map { it.mark::class.simpleName })
        assertEquals(1, lines("And [[negate]].").flatMap { it.runs }.count { it is MarkedRun.Mark })
    }

    @Test
    fun aMatchupIsItsDecksArtThenDecklists() {
        // kai's pick of 4 Dec (§8, 06-matchup): the head with their deck's art, then In and Out as signed decklists.
        val book = BookSample.labrynth
        val covers = mapOf("maliss" to "Maliss <P> Dormouse", "spell-heavy decks" to "Lady Labrynth of the Silver Castle")
        val decks = BookMarks(card = { n -> n.takeIf { BookGlossary.find(it) == null && it in book.cards() } }, deck = { n -> covers[n.lowercase()] })
        val flow = BookFlow.of(faces, book, marks = decks)
        val ledger = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Ledger>().first { it.side.matchup == "Maliss" }
        val items = flow.block(ledger, "vs Maliss")
        val head = items.first().pieces.first().drawing
        assertTrue(head.flat().filterIsInstance<Drawing.Artwork>().any { it.name == "Maliss <P> Dormouse" && it.w == 112f }, "the deck's art, two columns")
        val words = items.flatMap { it.pieces }.flatMap { it.drawing.flat().filterIsInstance<Drawing.Text>() }
        assertTrue(listOf("vs", "Maliss", "Their choke", "Plan", "In", "Out", "Why").all { w -> words.any { it.text == w } }, words.map { it.text }.toString())
        // Signed counts in column 1, the totals right; no square art for the sided cards.
        assertTrue(words.any { it.text.startsWith("+") && it.x == 0f } && words.any { it.text.startsWith("\u2212") && it.x == 0f })
        assertTrue(items.drop(1).none { i -> i.pieces.any { p -> p.drawing.flat().any { it is Drawing.Group && it.kind == "card" } } })
        // The field is back on the opener.
        val opener = flow.chapters().flatMap { it.opener }.flatMap { it.pieces }.flatMap { it.drawing.flat() }.filterIsInstance<Drawing.Text>().map { it.text }
        assertTrue("The field" in opener)
        assertTrue(String(BookPdf.render(book, type, { null }, null, marks = decks), Charsets.ISO_8859_1).startsWith("%PDF-"))
        assertTrue(String(BookSlides.render(book, type, { null }, null, marks = decks), Charsets.ISO_8859_1).startsWith("%PDF-"))
    }

    @Test
    fun aSetCardFadesIntoTheBackAndTheBackIsOnePicture() {
        val book = GuideBook("Set", chapters = listOf(GuideBook.Chapter(title = "C", sections = listOf(GuideBook.Section(title = "S", blocks = listOf(
            Block.Board(up = listOf("Arianna the Labrynth Servant"), down = listOf("Welcome Labrynth", "Big Welcome Labrynth")),
        )))))).withIds()
        val d = BookFlow.of(faces, book).block(book.chapters[0].sections[0].blocks[0]).single().pieces.single().drawing
        assertTrue(d.flat().any { it is Drawing.Faded && it.ops.any { o -> o is Drawing.Back } }, "the back faded in")
        assertTrue(d.cards().any { it.name == "Welcome Labrynth" }, "the set card's own picture under it")
        val back = PdfImage(2, 3, ByteArray(18) { 1 })
        val pdf = String(BookPdf.render(book, type, { null }, null, back = back), Charsets.ISO_8859_1)
        assertEquals(1, Regex("/Subtype /Image").findAll(pdf).count())
    }

    @Test
    fun thePdfAndTheHtmlDrawTheMarksAndEachPictureOnce() {
        val book = GuideBook(
            "Marks",
            chapters = listOf(GuideBook.Chapter(title = "One", sections = listOf(GuideBook.Section(title = "A", blocks = listOf(
                Block.Text("[[Arianna the Labrynth Servant]] then [[Arianna the Labrynth Servant]] again, against [[Snake-Eye]], before the [[End Phase]]."),
            ))))),
        ).withIds()
        val pictures = cards.associateWith { PdfImage(4, 6, ByteArray(4 * 6 * 3) { 9 }) }
        val pdf = String(BookPdf.render(book, type, { pictures[it] }, null, marks = marks), Charsets.ISO_8859_1)
        assertTrue(Regex("/Subtype /Image").findAll(pdf).count() <= pictures.size, "each picture once in the PDF")
        assertTrue(Regex("/Im\\d+ Do").findAll(pdf).count() >= 4, "the marks are drawn")
        val html = BookHtml.render(book, GuideTestType.raw, faces, { n -> if (n in cards) "data:image/jpeg;base64,${n.length}" else null }, marks = marks)
        cards.forEach { c -> assertTrue(Regex(Regex.escape("href=\"data:image/jpeg;base64,${c.length}\"")).findAll(html).count() <= 1, "each picture once") }
        assertTrue("[[" !in html.substringAfter("<main>"), "no markup left in the words")
        assertTrue("class=\"mark\"" in html)
    }

    @Test
    fun aPuzzleHandKeepsItsAnswerBackUntilAskedFor() {
        val hand = Block.Hands.Hand(listOf("Ash Blossom & Joyous Spring", "Welcome Labrynth"), "keep", "Set Welcome and hold Ash.")
        val flow = BookFlow.of(faces, BookSample.labrynth)
        fun words(answer: Boolean) = flow.puzzle(hand, answer).drawing.flat().filterIsInstance<Drawing.Text>().joinToString(" ") { it.text }.lowercase()
        val asked = words(false)
        assertTrue("what do you do with it?" in asked, asked)
        assertTrue("set welcome" !in asked && "keep" !in asked, asked)
        val answered = words(true)
        assertTrue("set welcome" in answered && "keep" in answered, answered)
        // The printed cards of a hand, one column each.
        assertTrue(flow.puzzle(hand, true).drawing.cards().all { it.w == 52f })
        assertTrue(BookMark.Card("A", "A") is BookMark)
    }
}
