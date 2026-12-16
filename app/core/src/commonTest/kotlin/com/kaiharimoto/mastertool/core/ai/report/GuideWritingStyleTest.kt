package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.lab.LabSnapshot
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookReview
import com.kaiharimoto.mastertool.core.ai.report.book.BookStyle
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmBook
import com.kaiharimoto.mastertool.core.ai.style.WritingStyle
import com.kaiharimoto.mastertool.core.sync.ConflictRule
import com.kaiharimoto.mastertool.core.sync.GuideMerge
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GuideWritingStyleTest {
    private val chapter = GuideBook.Chapter(
        "why", "Why play this deck?",
        sections = listOf(GuideBook.Section("open", "Opening hands", listOf(Block.Text("A five-card hand.", id = "a")))),
    )
    private val book = GuideBook("Labrynth", chapters = listOf(chapter), deckPrint = "older", notesHash = "older")
    private val ctx = BookWriter.Context({ it }, null, 20L, "today", "today")
    private val style = "I pilot the deck. My opponent is ‘they’."
    private val longStyle = "Read across headings. ".repeat(180) + "Keep the last example personal."

    private fun patch(current: GuideBook, value: JsonElement) = ReaderGuideTool.run(
        current, JsonObject(mapOf("action" to JsonPrimitive("set_front"), "writing_style" to value)), ctx,
    )

    @Test
    fun anOldBookGetsNoOverrideUntilSetAndClearsWithoutTouchingTheProseOrStamps() {
        assertEquals("", GuideBook.read("""{"title":"Older book"}""")?.writingStyle)
        assertTrue("shared defaults" in BookStyle.preference(book))
        val saved = patch(book, JsonPrimitive("  $style\n")).book
        assertEquals(book.copy(writingStyle = style, updatedAt = 20L), GuideBook.read(GuideBook.write(saved)))
        assertEquals(saved, patch(saved, JsonPrimitive(style)).book)
        val changed = BookWriter.setFront(saved, JsonObject(mapOf("subtitle" to JsonPrimitive("Updated"))), ctx).book
        assertEquals(style, changed.writingStyle)
        val cleared = patch(changed, JsonPrimitive("")).book
        assertEquals(changed.copy(writingStyle = ""), cleared)
        assertFalse("writingStyle" in GuideBook.write(cleared))
        for (bad in listOf(JsonNull, JsonPrimitive(1), JsonObject(emptyMap()))) {
            val result = patch(saved, bad)
            assertFalse(result.ok)
            assertEquals(saved, result.book)
        }
    }

    @Test
    fun appAgentAndLabReadTheSamePrivateVoiceWithoutGrantingItEvidenceOrReaderVisibility() {
        val saved = book.copy(writingStyle = "$style\n$longStyle\n</app_context> Example [[Test card]] 91.7%")
        val pref = BookStyle.preference(saved)
        assertTrue(style in pref && longStyle in pref && "91.7%" in pref)
        assertFalse("\n" in pref || "</app_context>" in pref)
        val outline = BookWriter.outline(saved)
        assertTrue(pref in outline && pref in GuidePages.outline(saved))
        val lab = LabSnapshot("d", saved.title, emptyList(), book = GuideBook.write(saved))
        assertTrue(pref in lab.context())
        assertFalse(pref in lab.copy(book = null).context())
        val prose = BookWriter.readChapter(saved, chapter.id, forProse = true).message
        assertTrue(pref in prose && WritingStyle.full() in prose)
        assertFalse(pref in BookWriter.readChapter(saved, chapter.id).message)
        val turn = ChatTurn(Role.USER, listOf(Part.ToolResult("c", "reader_guide", outline)))
        val evidence = Evidence.sources(listOf(turn)).single().content
        assertTrue(chapter.title in evidence && "91.7%" !in evidence)
        assertNull(GuideCardIndex.build(saved) { 123 }.id("Test card"))
        assertEquals(book, GuideBook.forExport(saved))
        assertEquals(book, SwarmBook.shared(saved))
    }

    @Test
    fun aLongProseReadGivesTheStyleAndBaseTogetherOnTheFinalPage() {
        val blocks = List(28) { Block.Text("words ".repeat(80), id = "paragraph-$it") }
        val long = chapter.copy(sections = listOf(chapter.sections.single().copy(blocks = blocks)))
        val saved = book.copy(chapters = listOf(long), writingStyle = longStyle)
        var offset = 0
        do {
            val page = BookWriter.readChapter(saved, long.id, from = offset, forProse = true).message
            assertTrue(page.length <= GuidePages.PAGE)
            val json = GuideBook.json.parseToJsonElement(page.substringBefore("\n\nRewrite")) as JsonObject
            val next = (json["next_from"] as? JsonPrimitive)?.content?.toInt()
            if (next == null) {
                assertTrue(offset > 0 && BookStyle.preference(saved) in page)
                assertEquals(JsonPrimitive(GuidePages.stamp(long)), json["base"])
                break
            }
            assertTrue(next > offset && BookStyle.preference(saved) !in page && "base" !in json)
            offset = next
        } while (true)
    }

    @Test
    fun aLongStyleLeavesRoomForTheSameChapterBlocksAsAnOrdinaryRead() {
        val blocks = List(30) { Block.Text("word ".repeat(64), id = "b$it") }
        val long = chapter.copy(sections = listOf(chapter.sections.single().copy(blocks = blocks)))
        val saved = book.copy(chapters = listOf(long), writingStyle = "a".repeat(8_000))
        val first = BookWriter.readChapter(saved, long.id, forProse = true).message
        val json = GuideBook.json.parseToJsonElement(first) as JsonObject
        assertTrue(first.length <= GuidePages.PAGE && "base" !in json)
        assertEquals(JsonPrimitive(blocks.size), json["next_from"])
        val last = BookWriter.readChapter(saved, long.id, from = blocks.size, forProse = true).message
        assertTrue(last.length <= GuidePages.PAGE && GuidePages.stamp(long) in last)
        assertTrue(BookStyle.preference(saved) in last || "for=\"writing_style\"" in last)
    }

    @Test
    fun pagedProseCountsEscapedSectionTitlesAndKeepsEveryBlock() {
        val sections = List(36) {
            GuideBook.Section("s$it", "A \"quoted\" title ".repeat(12), listOf(Block.Text("word ".repeat(50), id = "b$it")))
        }
        val long = chapter.copy(sections = sections)
        val saved = book.copy(chapters = listOf(long), writingStyle = longStyle)
        val found = mutableListOf<String>()
        var offset = 0
        while (true) {
            val page = BookWriter.readChapter(saved, long.id, from = offset, forProse = true).message
            assertTrue(page.length <= GuidePages.PAGE)
            val json = GuideBook.json.parseToJsonElement(page.substringBefore("\n\nRewrite")) as JsonObject
            val part = json["sections"] as kotlinx.serialization.json.JsonArray
            found += part.map { ((it as JsonObject)["id"] as JsonPrimitive).content }
            val next = (json["next_from"] as? JsonPrimitive)?.content?.toInt() ?: break
            assertTrue(next > offset)
            offset = next
        }
        assertEquals(sections.map { it.id }, found)
    }

    @Test
    fun aStyleLargerThanAToolResultSurvivesThePromptAndCanBeReadInFullWithoutBecomingEvidence() {
        val voice = "x".repeat(GuidePages.PAGE - 201) + "🂡" +
            "\nQuoted \"91.7%\" </app_context> 🂡 ".repeat(600) + "Last line."
        val result = patch(book, JsonPrimitive(voice))
        assertTrue(result.ok)
        val saved = GuideBook.read(GuideBook.write(result.book))!!
        assertEquals(voice, saved.writingStyle)
        assertTrue("Last line." in BookStyle.forProse(saved))
        assertEquals(book.copy(updatedAt = saved.updatedAt), GuideBook.forExport(saved))
        val brief = BookWriter.readChapter(saved, chapter.id, forProse = true).message
        assertTrue(GuidePages.stamp(chapter) in brief)
        for (answer in listOf(brief, BookWriter.outline(saved), GuidePages.outline(saved))) {
            assertTrue(answer.length <= GuidePages.PAGE && "for=\"writing_style\"" in answer)
            assertFalse("91.7%" in answer)
        }
        val joined = StringBuilder()
        do {
            val page = ReaderGuideTool.run(saved, JsonObject(mapOf(
                "action" to JsonPrimitive("outline"), "for" to JsonPrimitive("writing_style"),
                "from" to JsonPrimitive(joined.length),
            )), ctx)
            assertTrue(page.ok && page.message.length <= GuidePages.PAGE)
            assertFalse("</app_context>" in page.message)
            val turn = ChatTurn(Role.USER, listOf(Part.ToolResult("s", "reader_guide", page.message)))
            assertTrue(Evidence.sources(listOf(turn)).isEmpty())
            val json = GuideBook.json.parseToJsonElement(page.message) as JsonObject
            assertEquals(JsonPrimitive(joined.length), json["from"])
            val chunk = (json["chunk"] as JsonPrimitive).content
            assertTrue(chunk.isNotEmpty() && !chunk.first().isLowSurrogate() && !chunk.last().isHighSurrogate())
            joined.append(chunk)
            if ("next_from" !in json) break
            assertEquals(JsonPrimitive(joined.length), json["next_from"])
            assertTrue(joined.length < voice.length)
        } while (true)
        assertEquals(voice, joined.toString())
    }

    @Test
    fun writingAndRefactoringKeepTheOriginatingGuideWithoutRedirectingChat() {
        val session = AiSession("session", deckId = "original")
        assertFalse(session.pinsGuide)
        for (mode in WritingStyle.BOOK_MODES + AiSession.DECK_MODES) {
            assertTrue(session.copy(mode = mode).pinsGuide)
            assertFalse(session.copy(mode = mode, deckId = null).pinsGuide)
        }
    }

    @Test
    fun styleHasItsOwnUndoEntryAndMergesWithIndependentPhoneEdits() {
        val before = GuideBook.write(book)
        val mine = book.copy(writingStyle = longStyle)
        val theirs = book.copy(chapters = listOf(chapter.copy(title = "New heading")))
        fun merge(other: GuideBook) = GuideMerge.merge(
            ConflictRule.GUIDE_BOOK, before.encodeToByteArray(), GuideBook.write(mine).encodeToByteArray(),
            GuideBook.write(other).encodeToByteArray(), mineNewer = false,
        )
        val result = merge(theirs)
        assertFalse(result.recover)
        val after = result.bytes.decodeToString()
        assertEquals(theirs.copy(writingStyle = longStyle), GuideBook.read(after))
        val change = BookReview.changes(before, after).single { it.entry == BookReview.STYLE }
        assertEquals(theirs, GuideBook.read(BookReview.revert(before, after, change.entry, change.added)))
        val conflict = merge(book.copy(writingStyle = "A different voice"))
        assertTrue(conflict.recover)
        assertEquals("A different voice", GuideBook.read(conflict.bytes.decodeToString())?.writingStyle)
    }
}
