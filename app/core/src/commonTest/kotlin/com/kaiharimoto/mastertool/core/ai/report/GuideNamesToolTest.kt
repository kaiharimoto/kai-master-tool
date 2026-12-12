package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.report.book.BookReview
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GuideNamesToolTest {
    private val cards = listOf("Ash Blossom & Joyous Spring", "King's Knight")
    private val ctx = BookWriter.Context({ n -> cards.find { it.equals(n, ignoreCase = true) } }, null, 1234L)
    private val before = GuideBook("Demo", notesHash = "original", deckPrint = "saved")
    private val edit = """{"action":"set_front","card_aliases":{" Ash ":"ash blossom & joyous spring","JP":"jack's package"},
        "archetypes":{"Jack’s Package":"The Knights in this list."}}"""
    private val read = """{"action":"outline","for":"names"}"""

    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    private fun call(book: GuideBook, request: String): BookWriter.Result {
        val args = obj(request)
        assertNull(ToolArgs.problem(AiTools.readerGuide, args))
        return ReaderGuideTool.run(book, args, ctx)
    }

    @Test
    fun theConnectorCanReadAndPatchAnIndexWithoutRewritingTheBook() {
        assertEquals(setOf(ToolTier.READ), ToolTiers.tiersOf(AiTools.readerGuide, obj(read)))
        assertEquals(setOf(ToolTier.WRITE), ToolTiers.tiersOf(AiTools.readerGuide, obj(edit)))
        assertEquals(GuideBook("Old"), GuideBook.read("""{"title":"Old"}"""))
        assertFalse("cardAliases" in GuideBook.write(before))
        val saved = call(before, edit)
        assertTrue(saved.ok, saved.message)
        val expected = before.copy(
            cardAliases = mapOf("Ash" to cards.first(), "JP" to "Jack’s Package"),
            archetypes = mapOf("Jack’s Package" to "The Knights in this list."),
            updatedAt = ctx.now,
        )
        val book = assertNotNull(GuideBook.read(GuideBook.write(saved.book)))
        assertEquals(expected, book)
        assertEquals(expected, GuideBook.forExport(book))
        assertEquals(listOf(cards.first()), book.cards())
        val fetched = call(book, read)
        assertEquals(book, fetched.book)
        assertEquals(obj("""{"card_aliases":{"Ash":"Ash Blossom & Joyous Spring","JP":"Jack’s Package"},
            "archetypes":{"Jack’s Package":"The Knights in this list."}}"""), obj(fetched.message))
        assertTrue("card_aliases" in GuidePages.outline(book))
        assertTrue("Jack’s Package" in call(book, """{"action":"outline"}""").message)
        val exact = call(book, """{"action":"set_front","card_aliases":{"King's Knight":"King's Knight"}}""")
        assertTrue(exact.ok && "King's Knight" in exact.book.cards())
        val partial = call(book, """{"action":"set_front","card_aliases":{"King":"King's Knight"}}""")
        assertEquals(book.cardAliases + ("King" to cards.last()), partial.book.cardAliases)
        val removed = call(partial.book, """{"action":"set_front","card_aliases":{"jp":null},"archetypes":{"Jack's Package":null}}""")
        assertTrue(removed.ok, removed.message)
        assertEquals(emptyMap(), removed.book.archetypes)
        assertEquals(mapOf("Ash" to cards.first(), "King" to cards.last()), removed.book.cardAliases)
    }

    @Test
    fun anInvalidIndexRefusesTheWholeEdit() {
        val book = call(before, edit).book
        for (patch in listOf(
            """"card_aliases":[]""", """"archetypes":null""", """"archetypes":{"Empty":""}""",
            """"card_aliases":{"Ash":false}""", """"card_aliases":{" ":"King's Knight"}""",
            """"card_aliases":{"#figure":"King's Knight"}""", """"archetypes":{"^note":"A note."}""",
            """"card_aliases":{"Ash":"Unknown card"}""", """"card_aliases":{"A":"Ash"}""",
            """"card_aliases":{"Sam’s":"King's Knight","sam's":"King's Knight"}""",
            """"card_aliases":{"King's Knight":"Ash Blossom & Joyous Spring"}""",
            """"archetypes":{"ASH":"Conflicts with a short form."}""", """"archetypes":{"Jack's Package":null}""",
        )) {
            val result = call(book, """{"action":"set_front","title":"Changed",$patch}""")
            assertFalse(result.ok, patch)
            assertEquals(book, result.book)
        }
    }

    @Test
    fun unrelatedEditsAndSeparateUndoKeepTheNameIndex() {
        val book = call(before, edit).book
        val titled = call(book, """{"action":"set_front","title":"Updated"}""").book
        val next = call(titled, """{"action":"write_chapter","chapter":{"title":"Plan","sections":[{"title":"Timing","blocks":[{"type":"text","text":"Hold Ash."}]}]}}""")
        assertTrue(next.ok, next.message)
        assertEquals(book.cardAliases, next.book.cardAliases)
        assertEquals(book.archetypes, next.book.archetypes)
        val old = GuideBook.write(before)
        val current = GuideBook.write(next.book)
        val undo = GuideBook.read(BookReview.revert(old, current, BookReview.NAMES, true))
        assertEquals(next.book.copy(cardAliases = emptyMap(), archetypes = emptyMap()), undo)
        val cover = GuideBook.read(BookReview.revert(old, current, BookReview.FRONT, true))
        assertEquals(next.book.copy(title = before.title), cover)
    }

    @Test
    fun longNameListsCanBeReadWithoutTruncatingTheChapterList() {
        val aliases = (1..800).associate { "Card $it" to cards.first() }
        val book = before.copy(cardAliases = aliases, chapters = listOf(GuideBook.Chapter(title = "Plan")))
        val outline = call(book, """{"action":"outline"}""").message
        assertTrue("Plan" in outline && "for=\"names\"" in outline && outline.length < GuidePages.PAGE)
        val index = StringBuilder()
        var offset = 0
        do {
            val page = call(book, """{"action":"outline","for":"names","from":$offset}""")
            assertTrue(page.ok && page.message.length <= GuidePages.PAGE)
            val data = obj(page.message)
            assertEquals(index.length, data.getValue("from").jsonPrimitive.int)
            index.append(data.getValue("chunk").jsonPrimitive.content)
            offset = data["next_from"]?.jsonPrimitive?.int ?: break
            assertEquals(index.length, offset)
        } while (offset > 0)
        assertEquals(aliases, obj(index.toString()).getValue("card_aliases").jsonObject.mapValues { it.value.jsonPrimitive.content })
    }
}
