package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.DeckLearning
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.AI
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.CHANGE
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.CLAUDE
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.CLEARED
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.COMMENT
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.DECLINED
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.DELETE
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.DONE
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.MOVE
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.OPEN
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.RETITLE
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Companion.WITHDRAWN
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Editor
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Signed
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Target
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Writer
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.sync.ConflictRule
import com.kaiharimoto.mastertool.core.sync.Sync
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Editor Suggestions (kai, 2026-12-08; docs/formats/SUGGESTIONS.md): never an edit; passes saved as the person works; cleared
 * one by one only when code sees the change in the guide; declined ones stay; threads signed by code; orphans; the merge.
 */
class BookSuggestionsTest {
    private val book = BookSample.labrynth.withIds()
    private val chapter = book.chapters[1]
    private val section = chapter.sections.first()
    private val block = section.blocks.first()
    private fun ai(at: Long) = Signed(AI, "Ai", "Model A", "Anthropic", at = at)
    private fun claude(at: Long) = Signed(CLAUDE, "Claude (operator)", at = at)

    private fun marked(): BookSuggestions {
        var s = Editor.newPass(BookSuggestions(), "p1", at = 1)
        s = Editor.suggest(s, book, "s1", "p1", RETITLE, Target(chapter.id), title = "What decides games", was = chapter.title, at = 10)
        s = Editor.suggest(s, book, "s2", "p1", CHANGE, Target(chapter.id, section.id, block.id), text = "Say why this card first.", was = "a quoted run", at = 11)
        s = Editor.suggest(s, book, "s3", "p1", MOVE, Target(), order = book.chapters.map { it.id }.reversed(), text = "Lessons last.", at = 12)
        s = Editor.suggest(s, book, "s4", "p1", DELETE, Target(chapter.id, section.id), text = "Says the opener again.", at = 13)
        s = Editor.suggest(s, book, "s5", "p1", COMMENT, Target(chapter.id), text = "Too long for what it teaches.", at = 14)
        return s
    }

    /** The book with [f] applied to its [chapter]. */
    private fun GuideBook.edit(f: (GuideBook.Chapter) -> GuideBook.Chapter) = copy(chapters = chapters.map { if (it.id == chapter.id) f(it) else it })

    @Test
    fun passesAreNamedSavedAndMarkedDoneByThePersonAlone() {
        var s = Editor.newPass(BookSuggestions(), "p1", at = 1)
        assertEquals("Pass 1", s.pass("p1")!!.name)
        s = Editor.newPass(s, "p2", "Second read", at = 5)
        assertEquals("p2", s.latest!!.id, "the latest is the one a writer reads when not told which")
        assertEquals("p1", s.passNamed("pass 1")!!.id)
        assertEquals("p2", s.passNamed(null)!!.id)
        assertNull(s.passNamed("Pass 9"))
        s = Editor.rename(s, "p1", "First read", at = 6)
        assertEquals("p1", s.passNamed("First read")!!.id)
        s = Editor.save(s, "p1", at = 7)
        assertEquals(7, s.pass("p1")!!.savedAt)
        s = Editor.markDone(s, "p1", true, at = 8)
        assertTrue(s.pass("p1")!!.done)
        assertEquals(s, Editor.suggest(s, book, "x", "nope", COMMENT, Target(chapter.id), text = "No pass.", at = 9), "a suggestion belongs to a pass")
        // Every change saves the pass it is in.
        s = Editor.suggest(s, book, "s1", "p1", COMMENT, Target(chapter.id), text = "Words.", at = 20)
        assertEquals(20, s.pass("p1")!!.savedAt)
        assertEquals(1, s.open("p1").size)
        assertTrue(runCatching { Editor.suggest(s, book, "s7", "p1", "rewrite", Target(), at = 1) }.isFailure, "only the five kinds")
    }

    @Test
    fun doneClearsOnlyWhenCodeSeesTheChangeInTheGuide() {
        var s = marked()
        assertEquals(5, s.open("p1").size)
        // Not changed yet: every kind refused, saying what is missing, and nothing written.
        listOf("s1", "s2", "s3", "s4", "s5").forEach { id ->
            val (after, why) = Writer.answer(s, book, id, DONE, changed = chapter.id, signed = ai(30))
            assertNotNull(why, id)
            assertTrue(why.startsWith("not changed yet"), why)
            assertEquals(s, after)
        }
        // The retitle: the new title in place (any case), and nothing else will do.
        assertNotNull(Writer.answer(s, book.edit { it.copy(title = "Something else") }, "s1", DONE, signed = ai(30)).second)
        val retitled = book.edit { it.copy(title = "what decides games") }
        s = Writer.answer(s, retitled, "s1", DONE, changed = chapter.id, signed = ai(31)).first
        assertEquals(CLEARED, s.of("s1")!!.state)
        assertEquals("Ai", s.of("s1")!!.cleared!!.name)
        // The change: the block's content changed since it was made.
        val rewritten = book.edit { c ->
            c.copy(sections = c.sections.map { sec -> if (sec.id != section.id) sec else sec.copy(blocks = sec.blocks.map { b -> if (b.id == block.id) Block.Text("Why this card first: it searches.", id = b.id) else b }) })
        }
        s = Writer.answer(s, rewritten, "s2", DONE, changed = block.id, signed = claude(32)).first
        assertEquals(CLEARED, s.of("s2")!!.state)
        // The move: the new order; the delete: the part gone; the comment: the chapter changed.
        val moved = book.copy(chapters = book.chapters.reversed())
        s = Writer.answer(s, moved, "s3", DONE, signed = ai(33)).first
        val deleted = book.edit { c -> c.copy(sections = c.sections.filterNot { it.id == section.id }) }
        s = Writer.answer(s, deleted, "s4", DONE, signed = ai(34)).first
        s = Writer.answer(s, deleted, "s5", DONE, why = "Cut by a third.", signed = ai(35)).first
        assertEquals(listOf(CLEARED), s.items.map { it.state }.distinct())
        assertTrue(s.open("p1").isEmpty())
        assertTrue(s.finished("p1"), "a pass with nothing open reads as finished")
        assertEquals(5, s.clearedIn("p1").size, "cleared ones are kept, folded in the pass's record")
        // Cleared once, it is not answered again.
        assertNotNull(Writer.answer(s, moved, "s3", DONE, signed = ai(36)).second)
    }

    @Test
    fun aDeclinedSuggestionStaysOpenAndAReopenNeedsANewChange() {
        var s = marked()
        assertNotNull(Writer.answer(s, book, "s3", DECLINED, signed = ai(30)).second, "declined needs the reason")
        s = Writer.answer(s, book, "s3", DECLINED, why = "How it works teaches what Lines needs.", signed = ai(31)).first
        assertEquals(OPEN, s.of("s3")!!.state)
        assertTrue(s.of("s3")!!.declined)
        assertNotNull(Writer.answer(s, book, "s3", DECLINED, why = "Again.", signed = ai(32)).second, "it waits for the person")
        // The person reopens it with words: open, and owed again.
        s = Editor.reopen(s, book, "s3", "Then move only Lessons up.", at = 40)
        assertFalse(s.of("s3")!!.declined)
        // A cleared comment reopened takes the book as it is now: the same change no longer counts.
        val retitled = book.edit { it.copy(title = "What decides games") }
        s = Writer.answer(s, retitled, "s5", DONE, signed = ai(43)).first
        assertEquals(CLEARED, s.of("s5")!!.state)
        s = Editor.reopen(s, retitled, "s5", "Still long.", at = 44)
        assertEquals(OPEN, s.of("s5")!!.state)
        assertNull(s.of("s5")!!.cleared)
        assertTrue(Writer.answer(s, retitled, "s5", DONE, signed = ai(45)).second!!.startsWith("not changed yet"))
        // Withdrawn by the person, and reopenable; the writer cannot answer a withdrawn one.
        s = Editor.withdraw(s, "s2", "Fine as it is.", at = 50)
        assertEquals(WITHDRAWN, s.of("s2")!!.state)
        assertNotNull(Writer.answer(s, book, "s2", DECLINED, why = "x", signed = ai(51)).second)
        s = Editor.reopen(s, book, "s2", at = 52)
        assertEquals(OPEN, s.of("s2")!!.state)
        // Reopening an open one that is not declined does nothing.
        assertEquals(s, Editor.reopen(s, book, "s2", "again", at = 53))
    }

    @Test
    fun aThreadIsAConversationAndTheWriterOnlyAppends() {
        var s = marked()
        s = Editor.comment(s, "s5", "Which part drags?", at = 20)
        s = Writer.comment(s, "s5", "The second example repeats the first. Cut it?", ai(21)).first
        s = Editor.comment(s, "s5", "Yes, cut it.", at = 22)
        val t = s.of("s5")!!.thread
        assertEquals(listOf(false, true, false), t.map { it.writer })
        assertEquals("Ai · Model A · Anthropic", t[1].signed!!.words)
        assertEquals("Model A (asked for)", Signed(AI, "", "Model A", asked = true).words)
        assertEquals(listOf("Yes, cut it."), s.of("s5")!!.newForWriter().map { it.text }, "new since the writer last spoke")
        assertNotNull(Writer.comment(s, "s5", "  ", ai(23)).second, "a comment needs words")
        assertNotNull(Writer.comment(s, "nope", "x", ai(23)).second)
        // A comment on a cleared one is kept, and leaves it cleared.
        val retitled = book.edit { it.copy(title = "What decides games") }
        s = Writer.answer(s, retitled, "s1", DONE, signed = ai(30)).first
        s = Editor.comment(s, "s1", "Good.", at = 31)
        assertEquals(CLEARED, s.of("s1")!!.state)
        // Nothing the writer does changes the person's words: every one of them is where it was, as it was.
        fun theirs(d: BookSuggestions) = d.items.map { listOf(it.id, it.kind, it.target, it.text, it.title, it.was, it.order, it.at, it.pass) } +
            d.items.flatMap { i -> i.thread.filter { !it.writer } }
        val before = s
        s = Writer.comment(s, "s2", "Do you mean the first sentence?", claude(40)).first
        s = Writer.answer(s, book, "s3", DECLINED, why = "No.", signed = claude(41)).first
        assertEquals(theirs(before), theirs(s))
        // Taken back only while no writer has spoken on it; after that, withdrawn with its thread.
        assertNull(Editor.remove(s, "s4").of("s4"))
        assertNotNull(Editor.remove(s, "s5").of("s5"))
    }

    @Test
    fun aSuggestionARewriteOrphansWaits() {
        val s = marked()
        assertTrue(s.orphans(book).isEmpty())
        val rewritten = book.edit { c -> c.copy(sections = c.sections.drop(1)) }
        val lost = s.orphans(rewritten).map { it.id }.toSet()
        assertTrue("s4" in lost && (if (chapter.sections.size > 1) "s2" in lost else true), "$lost")
        assertEquals(s, BookSuggestions.read(BookSuggestions.write(s)), "never dropped: still in the file")
        // Its part gone, the change asked of it is made.
        assertNull(Writer.answer(s, rewritten, "s4", DONE, signed = ai(30)).second)
    }

    @Test
    fun itRoundTripsAndKeepsWhatItCannotRead() {
        val s = Writer.comment(marked(), "s1", "On it.", ai(31)).first
        assertEquals(s, BookSuggestions.read(BookSuggestions.write(s)))
        val odd = BookSuggestions.write(s).replace("\"items\": [", "\"items\": [{\"id\": 3, \"pass\": [\"x\"]}, ")
        val read = BookSuggestions.read(odd)
        assertEquals(5, read.items.size)
        assertEquals(1, read.unread.size)
        assertTrue("\"x\"" in BookSuggestions.write(read), "written back as it came")
        assertTrue(BookSuggestions.read("not json").whole)
        assertEquals(BookSuggestions(), BookSuggestions.read(null))
    }

    @Test
    fun twoDevicesMergeBySuggestion() {
        val base = marked()
        // This device: the writer cleared s1; the person added s6.
        val retitled = book.edit { it.copy(title = "What decides games") }
        val mine = Editor.suggest(Writer.answer(base, retitled, "s1", DONE, signed = ai(40)).first, book, "s6", "p1", COMMENT, Target(chapter.id), text = "Mine.", at = 41)
        // That device: the writer declined s3 and commented on s5; the person added s7 and renamed the pass.
        var theirs = Writer.answer(base, book, "s3", DECLINED, why = "No.", signed = claude(42)).first
        theirs = Writer.comment(theirs, "s5", "Which part?", claude(43)).first
        theirs = Editor.rename(Editor.suggest(theirs, book, "s7", "p1", COMMENT, Target(chapter.id), text = "Theirs.", at = 44), "p1", "First read", at = 45)
        val merged = BookSuggestions.read(assertNotNull(BookSuggestions.merge(BookSuggestions.write(base), BookSuggestions.write(mine), BookSuggestions.write(theirs))))
        assertEquals(setOf("s1", "s2", "s3", "s4", "s5", "s6", "s7"), merged.items.map { it.id }.toSet())
        assertEquals(CLEARED, merged.of("s1")!!.state)
        assertTrue(merged.of("s3")!!.declined)
        assertEquals(1, merged.of("s5")!!.thread.size)
        assertEquals("First read", merged.pass("p1")!!.name)
        // Both sides spoke on one thread: every entry, once each, in order.
        val a = Editor.comment(base, "s2", "One.", at = 50)
        val b = Writer.comment(base, "s2", "Two.", ai(51)).first
        assertEquals(listOf("One.", "Two."), BookSuggestions.read(BookSuggestions.merge(BookSuggestions.write(base), BookSuggestions.write(a), BookSuggestions.write(b))!!).of("s2")!!.thread.map { it.text })
        // Taken back on one side since the base goes; the person's newer words win; the newer state wins.
        val gone = Editor.remove(base, "s4")
        assertNull(BookSuggestions.read(BookSuggestions.merge(BookSuggestions.write(base), BookSuggestions.write(gone), BookSuggestions.write(base))!!).of("s4"))
        val reworded = Editor.edit(base, "s4", text = "second", at = 60)
        val later = Editor.edit(base, "s4", text = "third", at = 61)
        assertEquals("third", BookSuggestions.read(BookSuggestions.merge(BookSuggestions.write(base), BookSuggestions.write(reworded), BookSuggestions.write(later))!!).of("s4")!!.text)
        val withdrawn = Editor.withdraw(base, "s4", at = 70)
        assertEquals(WITHDRAWN, BookSuggestions.read(BookSuggestions.merge(BookSuggestions.write(base), BookSuggestions.write(reworded), BookSuggestions.write(withdrawn))!!).of("s4")!!.state)
        assertNull(BookSuggestions.merge(null, "not json", BookSuggestions.write(a)), "a side that will not read is never merged into")
    }

    @Test
    fun itSyncsByEntryAndMovesWithTheDeck() {
        assertEquals("guides/d1.suggestions.json", BookSuggestions.path("d1"))
        assertEquals(ConflictRule.SUGGESTIONS, Sync.rule("ai/" + BookSuggestions.path("d1")))
        assertTrue(BookSuggestions.path("d1") in DeckLearning.paths("d1"))
        assertTrue(BookSuggestions.path("a") to BookSuggestions.path("b") in DeckLearning.carried("a", "b"))
        assertTrue("guides" in DeckLearning.FORGOTTEN)
    }
}
