package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReview
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewRecord
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewStatus
import com.kaiharimoto.mastertool.core.operator.OperatorFiles
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GuideReviewToolTest {
    private val chapter = GuideBook.Chapter(
        "math", "The math", sections = listOf(GuideBook.Section("pairs", "Pairs",
            listOf(Block.Text("I open both in 24.3% of hands.", id = "pair")))),
    )
    private val book = GuideBook("Deck", chapters = listOf(chapter), deckPrint = "saved",
        writingStyle = "private voice", methodology = "We count combinations.")
    private val ctx = BookWriter.Context({ it }, null, 20L, deckPrint = "current")
    private fun obj(value: String) = Json.parseToJsonElement(value).jsonObject
    private val request = obj("""{"action":"review_queue"}""")
    private fun read(input: JsonObject = request, current: GuideBook = book, notes: BookNotes = BookNotes()): JsonObject {
        val r = ReaderGuideTool.run(current, input, ctx, reviewNotes = notes,
            sources = { error("Reading the queue must not consume proofs") })
        assertTrue(r.ok, r.message)
        assertTrue(r.book === current)
        assertTrue(r.message.length <= GuidePages.PAGE)
        // The rights checklist mentions "private data". Check every actual secret in these fixtures.
        val secrets = listOf(current.writingStyle, notes.reviewScope) + notes.marks.map { it.note } +
            notes.reviews.values.flatMap { listOf(it.reviewer, it.independent, it.evidence, it.reason, it.counterexample) }
        secrets.filter { it.isNotBlank() }.forEach { assertFalse(it in r.message, "Private field reached the queue") }
        return obj(r.message)
    }

    @Test fun onlyPendingPublicExcerptsAndSignalsReachTheWriter() {
        assertTrue("review_queue" in ReaderGuideTool.ACTIONS && "review_queue" !in ReaderGuideTool.WRITES)
        val row = ReviewRecord("old", ReviewStatus.VERIFIED, "private evidence", "private reason",
            "private author", "private reviewer", "private counterexample", 1L)
        val notes = BookNotes(reviews = mapOf("pair" to row), reviewScope = "private scope")
            .note("pair", "private margin note", 2L)
        val before = BookNotes.write(notes)
        val item = read(notes = notes)["items"]!!.jsonArray.single { it.jsonObject["key"] == JsonPrimitive("pair") }.jsonObject
        assertEquals(setOf("id", "block", "key", "location", "text", "signals", "stale"), item.keys)
        assertEquals(JsonPrimitive("math"), item["id"])
        assertEquals(JsonPrimitive("pair"), item["block"])
        assertEquals(JsonPrimitive(true), item["stale"])
        assertTrue("24.3%" in item.getValue("text").jsonPrimitive.content)
        assertTrue(item.getValue("signals").jsonArray.isNotEmpty())
        assertEquals(before, BookNotes.write(notes))
        val changed = ReaderGuideTool.run(book, obj("""{"action":"set_front","title":"New title"}"""), ctx).book
        assertEquals(book.methodology, changed.methodology)
        assertEquals(book.writingStyle, changed.writingStyle)
    }

    @Test fun pagesMatchTheCurrentDeckScanInOrderWithoutDuplicateOrMissingIds() {
        val many = List(50) { Block.Text("Long example. ".repeat(55), id = "p-$it") }
        val chapters = listOf(chapter, GuideBook.Chapter("long", "Many", sections = listOf(GuideBook.Section("s", "Examples", many))))
        val current = book.copy(chapters = chapters)
        val expected = GuideReview.scan(current, BookNotes(), ctx.deckPrint)
            .filter { it.chapterId == "long" && (!it.complete || it.stale) }.map { it.key }
        val seen = mutableListOf<String>()
        var pages = 0
        do {
            val page = read(obj("""{"action":"review_queue","id":"Many","from":${seen.size}}"""), current)
            val items = page.getValue("items").jsonArray
            assertTrue(items.isNotEmpty())
            seen += items.map { it.jsonObject.getValue("key").jsonPrimitive.content }
            assertTrue(seen.size <= expected.size)
            pages++
            if ("next_from" !in page) break
            assertEquals(JsonPrimitive(seen.size), page["next_from"])
        } while (true)
        assertTrue(pages > 1)
        assertEquals(expected, seen)
    }

    @Test fun currentDecisionsAreAbsentUntilTheDeckChangesAndReviewKeysAreNeverEditTargets() {
        val section = chapter.sections.single().copy(blocks = listOf(Block.Text("Check this passage.", id = "front")))
        val draft = book.copy(chapters = listOf(chapter.copy(sections = listOf(section))))
        val notes = BookNotes(reviewScope = "private scope")
        val item = GuideReview.scan(draft, notes, ctx.deckPrint).single { it.blockId == "front" }
        assertTrue(item.key != item.blockId)
        val row = ReviewRecord(item.revision, ReviewStatus.VERIFIED, "private source", "private decision",
            "private editor", "private reviewer", "private exception", 10L)
        val saved = notes.copy(reviews = mapOf(item.key to row))
        fun blocks(input: BookNotes) = read(current = draft, notes = input).getValue("items").jsonArray
            .map { it.jsonObject }.filter { it["block"] == JsonPrimitive("front") }
        assertTrue(blocks(saved).isEmpty())
        val old = GuideReview.scan(draft, notes, draft.deckPrint).single { it.key == item.key }
        val stale = blocks(notes.copy(reviews = mapOf(item.key to row.copy(revision = old.revision)))).single()
        assertEquals(JsonPrimitive(true), stale["stale"])
        assertEquals(JsonPrimitive("math"), stale["id"])
        val edit = obj("""{"action":"replace_block","id":${stale["id"]},"block":${stale["block"]},"with":{"type":"text","text":"Corrected text."}}""")
        val result = ReaderGuideTool.run(draft, edit, ctx, reviewNotes = saved)
        assertTrue(result.ok, result.message)
        assertEquals("front", result.book.chapters.single().sections.single().blocks.single().id)
        assertEquals(draft.methodology, result.book.methodology)
    }

    @Test fun noSignOffNoWriteAndNoProofFromTheTextBeingReviewed() {
        for (input in listOf("""{"action":"approve"}""", """{"action":"review_queue","status":"VERIFIED"}""",
            """{"action":"review_queue","id":"gone"}""", """{"action":"review_queue","from":-1}""")) {
            val r = ReaderGuideTool.run(book, obj(input), ctx)
            assertFalse(r.ok)
            assertTrue(r.book === book)
        }
        for (name in listOf("reader_guide", "mcp__neue__reader_guide")) {
            val call = ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("t", name, request)))
            val answer = ChatTurn(Role.USER, listOf(Part.ToolResult("t", name, read().toString())))
            assertTrue(Evidence.sources(listOf(call, answer)).isEmpty())
            assertTrue(Evidence.sources(listOf(answer)).isEmpty())
        }
    }

    @Test fun rawDeskReadsCannotBypassTheProjectionEvenDuringSyncOrAnAtomicWrite() {
        for (path in listOf("ai/" + BookNotes.path("deck"), "AI/GUIDES/DECK.NOTES.JSON",
            "ai/guides/.deck.notes.json.tmp", "ai/guide-recovery/deck.notes.json/abc.json")) {
            assertNotNull(OperatorFiles.refusal(path), path)
        }
        for (path in listOf("ai/guides/deck.book.json", "ai/guides/deck.md", "updates/notes.json"))
            assertNull(OperatorFiles.refusal(path), path)
    }

    @Test fun oneTargetMustNeverReplaceMultiplePassagesOnALegacyImport() {
        val pair = chapter.sections.single()
        val duplicate = pair.copy(id = "other", blocks = listOf(Block.Text("Another passage.", id = "pair")))
        val imported = book.copy(chapters = listOf(chapter.copy(sections = listOf(pair, duplicate))))
        val input = obj("""{"action":"replace_block","id":"math","block":"pair","with":{"type":"text","text":"New"}}""")
        val r = ReaderGuideTool.run(imported, input, ctx)
        assertFalse(r.ok)
        assertTrue(r.book === imported)
    }
}
