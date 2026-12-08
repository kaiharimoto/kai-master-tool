package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** `docs/operator/REDTEAM.md` S3 (IMPROVEMENTS #10, #17): the guide read whole a page at a time, never rewritten from a cut read. */
class GuidePagesTest {
    private val ctx = BookWriter.Context(known = { it }, deck = List(40) { "Lady Labrynth of the Silver Castle" }, now = 1000L)

    private fun big(): GuideBook {
        val blocks = List(60) { n -> Block.Text("Paragraph $n " + "words ".repeat(80), id = "b$n") }
        val c = GuideBook.Chapter(id = "lines", title = "Lines", sections = listOf(GuideBook.Section("s1", "First", blocks.take(30)), GuideBook.Section("s2", "Second", blocks.drop(30))))
        return GuideBook("Labrynth", chapters = listOf(c))
    }

    @Test
    fun aLongChapterIsReadWholeInPagesAndOnlyTheLastGivesItsBase() {
        val c = big().chapters.single()
        var from: Int? = 0
        val seen = mutableListOf<String>()
        var base: String? = null
        while (from != null) {
            val p = GuidePages.json(c, from)
            assertTrue(p.text.length <= GuidePages.PAGE, "a page fits: ${p.text.length}")
            val o = Json.parseToJsonElement(p.text).jsonObject
            o["sections"].toString().let { s -> Regex("\"id\":\"(b\\d+)\"").findAll(s).forEach { seen += it.groupValues[1] } }
            if (p.next == null) base = o["base"]?.jsonPrimitive?.content else assertNull(o["base"], "never a base before the end")
            from = p.next
        }
        assertEquals((0 until 60).map { "b$it" }, seen, "every block once, in order")
        assertEquals(GuidePages.stamp(c), base)
        // The words read the same way.
        var t: Int? = 0
        var pages = 0
        while (t != null) { val p = GuidePages.text(c, t); assertTrue(p.text.length <= GuidePages.PAGE); t = p.next; pages++ }
        assertTrue(pages > 1)
    }

    @Test
    fun aWrittenChapterIsRewrittenWholeOnlyWithItsBase() {
        val book = big()
        val c = book.chapters.single()
        val rewrite = Json.parseToJsonElement("""{"id":"lines","title":"Lines","sections":[{"title":"Short","blocks":[{"type":"text","text":"Short."}]}]}""")
        assertNotNull(BookWriter.baseRefusal(book, rewrite, null), "no base: read it to its end first")
        assertNotNull(BookWriter.baseRefusal(book, rewrite, "0000000000000000"), "a base from another version of it")
        assertNull(BookWriter.baseRefusal(book, rewrite, GuidePages.stamp(c)))
        // A new chapter needs none.
        assertNull(BookWriter.baseRefusal(book, Json.parseToJsonElement("""{"title":"Matchups","sections":[]}"""), null))
    }

    @Test
    fun oneBlockIsFixedAndEveryOtherKept() {
        val book = big()
        val r = BookWriter.replaceBlock(book, "lines", "b7", Json.parseToJsonElement("""{"type":"text","text":"Fixed."}"""), ctx)
        assertTrue(r.ok, r.message)
        val after = r.book.chapters.single()
        val blocks = after.sections.flatMap { it.blocks }
        assertEquals(60, blocks.size)
        assertEquals("Fixed.", (blocks.first { it.id == "b7" } as Block.Text).text)
        assertEquals(book.chapters.single().sections[0].blocks[8], after.sections[0].blocks[8])
        assertNotEquals(GuidePages.stamp(book.chapters.single()), GuidePages.stamp(after), "a fix changes the base")
        assertTrue(!BookWriter.replaceBlock(book, "lines", "nope", Json.parseToJsonElement("""{"type":"text","text":"x"}"""), ctx).ok)
    }
}
