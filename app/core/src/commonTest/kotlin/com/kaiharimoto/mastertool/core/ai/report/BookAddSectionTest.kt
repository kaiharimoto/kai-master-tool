package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/**
 * IMPROVEMENTS #73 (2026-12-08): a section added to a written chapter without sending the chapter back, and the "said twice"
 * check passing what the chapter already held — a 35-block chapter had been refused for a sentence two of its older examples
 * shared, written before the check existed.
 */
class BookAddSectionTest {
    private val names = listOf("Welcome Labrynth", "Lady Labrynth of the Silver Castle")
    private val ctx = BookWriter.Context(known = { n -> names.firstOrNull { it.equals(n.trim(), ignoreCase = true) } }, deck = null, now = 5000L)

    /** Said in two of the chapter's older examples, before the check existed. */
    private val shared = "Set the trap first and pass the turn so that it is ready when they move."
    private val once = "Keep one trap back for the turn they try to break the board."

    /** A chapter as an older build wrote it: two examples sharing a sentence, a 74% the check took then, a reference to nothing. */
    private val book = GuideBook(
        "Labrynth",
        chapters = listOf(
            GuideBook.Chapter(
                id = "lines", title = "Lines",
                sections = listOf(
                    GuideBook.Section("lines/opening", "Open with Welcome", listOf(Block.Text("Example one. $shared", id = "lines/opening/1"), Block.Text(once, id = "lines/opening/2"))),
                    GuideBook.Section("lines/second", "Going second", listOf(Block.Text("Example two. $shared", id = "lines/second/1"), Block.Text("It lands 74% of the time.", id = "lines/second/2"))),
                    GuideBook.Section("lines/end", "The end board", listOf(Block.Text("As [[#nowhere]] shows, the board holds.", id = "lines/end/1"))),
                ),
            ),
            GuideBook.Chapter(id = "matchups", title = "Matchups"),
        ),
    )
    private val lines = book.chapters.first()
    private val base = GuidePages.stamp(lines)

    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    private fun add(section: String, after: String? = "lines/opening", base: String? = this.base, id: String = "lines", on: GuideBook = book) = ReaderGuideTool.run(
        on,
        JsonObject(buildMap {
            put("action", JsonPrimitive("add_section"))
            put("id", JsonPrimitive(id))
            put("section", obj(section))
            after?.let { put("after", JsonPrimitive(it)) }
            base?.let { put("base", JsonPrimitive(it)) }
        }),
        ctx,
    )

    private val counting = """{"title":"Changing the count","blocks":[{"type":"text","text":"A third [[Welcome Labrynth]] is what lets the deck open through one hand trap."}]}"""

    @Test
    fun aSectionGoesAfterTheOneNamedAndEveryOtherBlockStaysAsItWas() {
        assertTrue("add_section" in ReaderGuideTool.ACTIONS && "add_section" in ReaderGuideTool.WRITES)
        val r = add(counting)
        assertTrue(r.ok, r.message)
        val c = r.book.chapters.first { it.id == "lines" }
        assertEquals(listOf("Open with Welcome", "Changing the count", "Going second", "The end board"), c.sections.map { it.title })
        // Every block that was there is there unchanged, ids and all; the new one has ids of its own.
        lines.sections.forEach { s -> assertEquals(s, c.sections.first { it.id == s.id }) }
        val added = c.sections[1]
        assertEquals("lines/changing-the-count", added.id)
        assertEquals(listOf("lines/changing-the-count/1"), added.blocks.map { it.id })
        assertEquals("Welcome Labrynth", added.blocks.single().cards().single())
        assertTrue("after \"Open with Welcome\"" in r.message, r.message)
        // The other chapter is untouched; the stamp moves, so a later rewrite reads the chapter again.
        assertEquals(book.chapters[1], r.book.chapters[1])
        assertNotEquals(base, GuidePages.stamp(c))
        // None named: at the end.
        val end = add(counting, after = null)
        assertTrue(end.ok, end.message)
        assertEquals("Changing the count", end.book.chapters.first().sections.last().title)
    }

    @Test
    fun anAddNamesTheChaptersStampAndNothingMore() {
        val none = add(counting, base = null)
        assertFalse(none.ok)
        assertTrue("read_chapter lines to its end" in none.message, none.message)
        val stale = add(counting, base = "0000000000000000")
        assertFalse(stale.ok)
        assertTrue("changed since that read" in stale.message, stale.message)
        assertEquals(book, stale.book)
        // The stamp read_chapter's last page gives is the one it names.
        val read = BookWriter.readChapter(book, "lines")
        assertTrue(base in read.message, read.message)
        assertTrue(add(counting).ok)
        // The chapter found by its title, as read_chapter finds it.
        assertTrue(add(counting, id = "Lines").ok)
    }

    @Test
    fun whatTheChapterAlreadySaidTwicePassesAndWhatTheSectionSaysAgainDoesNot() {
        // The chapter as it was: refused whole on a build with the check, never by an add beside it.
        assertEquals(1, BookWriter.repeated(lines).size)
        assertTrue(BookWriter.repeated(lines, lines).isEmpty())
        assertTrue(add(counting).ok)
        // The section says what the chapter said once: twice now, refused.
        val again = add("""{"title":"Holding back","blocks":[{"type":"text","text":"Remember this. $once"}]}""")
        assertFalse(again.ok)
        assertTrue("said twice" in again.message && "Keep one trap back" in again.message, again.message)
        // The section says the shared sentence a third time: more than it was, refused.
        val third = add("""{"title":"Example three","blocks":[{"type":"text","text":"Example three. $shared"}]}""")
        assertFalse(third.ok)
        assertTrue("said twice" in third.message, third.message)
        // The section says a thing twice inside itself: refused.
        val inside = add("""{"title":"Twice","blocks":[{"type":"text","text":"Draw into the Normal Trap before you commit the whole turn."},{"type":"text","text":"So: draw into the Normal Trap before you commit the whole turn."}]}""")
        assertFalse(inside.ok)
    }

    @Test
    fun aRewriteKeepsARepetitionTheChapterHeldButNeverAddsOne() {
        // The chapter without its reference to nothing: a whole rewrite holds every other check as it always did.
        val clean = lines.copy(sections = lines.sections.dropLast(1))
        val held = book.copy(chapters = listOf(clean))
        fun write(c: GuideBook.Chapter) = BookWriter.writeChapter(held, GuideBook.json.encodeToJsonElement(GuideBook.Chapter.serializer(), c), ctx)
        val plus = clean.copy(sections = clean.sections + GuideBook.Section(title = "Changing the count", blocks = listOf(Block.Text("A third copy opens through one hand trap more often."))))
        val kept = write(plus)
        assertTrue(kept.ok, kept.message)
        // A third copy of the shared sentence is more than the chapter held.
        val more = clean.copy(sections = clean.sections + GuideBook.Section(title = "Again", blocks = listOf(Block.Text("Example three. $shared"))))
        val refused = write(more)
        assertFalse(refused.ok)
        assertTrue("said twice" in refused.message, refused.message)
        // The same chapter written fresh, beside nothing, is refused as before.
        val fresh = BookWriter.writeChapter(GuideBook("Labrynth"), GuideBook.json.encodeToJsonElement(GuideBook.Chapter.serializer(), clean.copy(id = "", title = "New")), ctx)
        assertFalse(fresh.ok)
        assertTrue("said twice" in fresh.message, fresh.message)
    }

    @Test
    fun theSectionsNumbersAreHeldToTheirProofAndTheChaptersOwnPassAgain() {
        val number = add("""{"title":"How often","blocks":[{"type":"text","text":"Welcome resolves 91% of the time."}]}""")
        assertFalse(number.ok)
        assertTrue(number.message.startsWith(ReaderGuideTool.NUMBERS_REFUSAL), number.message)
        // The 74% the chapter holds was judged when it was written.
        val carried = add("""{"title":"How often","blocks":[{"type":"text","text":"That 74% is why the line comes first."}]}""")
        assertTrue(carried.ok, carried.message)
    }

    @Test
    fun anOldProblemOfTheChapterPassesAndTheSectionsOwnDoNot() {
        // The chapter's [[#nowhere]] was there before: the add is kept.
        assertTrue(add(counting).ok)
        val dangling = add("""{"title":"See it","blocks":[{"type":"text","text":"As [[#elsewhere]] shows."}]}""")
        assertFalse(dangling.ok)
        assertTrue("[[#elsewhere]]" in dangling.message && "[[#nowhere]]" !in dangling.message, dangling.message)
        val notACard = add("""{"title":"A card","blocks":[{"type":"lesson","maxim":"Play it","card":"Not A Card"}]}""")
        assertFalse(notACard.ok)
        assertTrue("Not A Card" in notACard.message, notACard.message)
    }

    @Test
    fun theSectionTakesNoIdOfTheBooksAndWhatItNamesMustBeThere() {
        // Ids sent with the section are never taken: they could name another section or block.
        val r = add("""{"id":"lines/second","title":"Changing the count","blocks":[{"type":"text","id":"lines/second/1","text":"A third copy opens through one hand trap more often."}]}""")
        assertTrue(r.ok, r.message)
        val c = r.book.chapters.first()
        assertEquals(c.sections.map { it.id }.distinct().size, c.sections.size)
        assertEquals(lines.sections[1], c.sections.first { it.title == "Going second" })
        assertEquals(1, c.sections.flatMap { it.blocks }.count { it.id == "lines/second/1" })
        // A section after one the chapter does not have, a title it has, a chapter not written, a chapter not there.
        val nowhere = add(counting, after = "lines/nope")
        assertFalse(nowhere.ok)
        assertTrue("[lines/opening] Open with Welcome" in nowhere.message, nowhere.message)
        assertFalse(add("""{"title":"going second","blocks":[{"type":"text","text":"x"}]}""").ok)
        assertFalse(BookWriter.addSection(book, "matchups", null, obj(counting), ctx).ok)
        assertFalse(BookWriter.addSection(book, "nothing", null, obj(counting), ctx).ok)
        assertFalse(add("""{"title":"Empty","blocks":[]}""").ok)
    }
}
