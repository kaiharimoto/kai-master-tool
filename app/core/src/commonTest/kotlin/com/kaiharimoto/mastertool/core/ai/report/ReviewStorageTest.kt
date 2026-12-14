package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewRecord
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewStatus
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class ReviewStorageTest {
    private val book = BookSample.labrynth
    private val key = book.chapters.first().sections.first().blocks.first().id
    private val row = ReviewRecord("revision", ReviewStatus.VERIFIED, "private evidence", "private reason",
        "private editor", "private reviewer", "private counterexample", 37L)
    private fun roundTrip(notes: BookNotes) = BookNotes.read(BookNotes.write(notes))

    @Test fun legacyMarksAndAllReviewStatusesSurviveEachOthersEdits() {
        val raw = """{"marks":[{"block":"a","note":"keep","highlight":true,"ticks":[1],"got":[2],"missed":[3]},
            {"block":"b","note":null}]}"""
        val original = BookNotes.read(raw)
        assertTrue(original.reviews.isEmpty() && original.reviewScope.isEmpty())
        val rows = ReviewStatus.entries.associate { it.name to row.copy(status = it) }
        val saved = roundTrip(original.copy(reviewScope = "region and date", reviews = rows))
        assertEquals(original.marks, saved.marks)
        assertEquals(original.unread, saved.unread)
        assertEquals(rows, saved.reviews)
        val cleared = roundTrip(saved.remove("a"))
        assertTrue(cleared.marks.isEmpty())
        assertEquals(rows, cleared.reviews)
        assertEquals("region and date", cleared.reviewScope)
        assertEquals(original.unread, cleared.unread)
    }

    @Test fun reviewsNeverBecomeMarksOrReachAiOrSharedHtml() {
        val notes = roundTrip(BookNotes(reviews = mapOf(key to row, "orphan" to row), reviewScope = "private scope"))
        assertTrue(notes.marks.isEmpty() && notes.orphans(book).isEmpty())
        assertEquals("", BookNotes.words(notes, book))
        val marked = notes.note(key, "Visible margin note", 45L)
        val plain = BookNotes().note(key, "Visible margin note", 45L)
        assertEquals(BookNotes.words(plain, book), BookNotes.words(marked, book))
        assertEquals(Json.encodeToString(BookNotes.serializer(), plain), Json.encodeToString(BookNotes.serializer(), marked))
        assertEquals(GuideReadingHtml.render(book, null, plain), GuideReadingHtml.render(book, null, marked))
    }

    @Test fun unrecognizedReviewsAreKeptPrivatelyAndNeverCountAsApprovals() {
        val raw = """{"future":42,"marks":[{"block":"a","note":"kept","future":true}],
            "reviews":{"ok":{"revision":"a","status":"TESTING"},"future":{"revision":"b","status":"NEW"},
            "shape":{"status":"VERIFIED","revision":"c","unseen":1},"broken":null,
            "empty":{"status":"VERIFIED","revision":""},"missing":{"status":"VERIFIED"}}}"""
        val original = BookNotes.read(raw)
        assertTrue(original.reviewStorageReadable)
        assertEquals(setOf("ok"), original.reviews.keys)
        assertEquals(setOf("future", "shape", "broken", "empty", "missing"), original.unreadReviews.keys)
        assertTrue(original.unread.isEmpty())
        val after = original.note("other", "a new note", 16L).copy(reviews = original.reviews + ("next" to row))
        val saved = roundTrip(after)
        assertEquals(after, saved)
        val root = Json.parseToJsonElement(BookNotes.write(saved)).jsonObject
        assertEquals(Json.parseToJsonElement(raw).jsonObject["future"], root["future"])
        assertFailsWith<IllegalArgumentException> { BookNotes.write(saved.copy(reviews = mapOf("future" to row))) }
    }

    @Test fun malformedLedgerOrScopeDoesNotPreventMarkEditsOrGetOverwritten() {
        for (fields in listOf(""""reviews":[{"new":true}]""", """"reviews":null""",
            """"reviewScope":42,"reviews":{"x":{"revision":"r","status":"VERIFIED"}}""")) {
            val raw = """{"marks":[],$fields}"""
            val loaded = BookNotes.read(raw)
            assertFalse(loaded.reviewStorageReadable)
            assertTrue(loaded.reviews.isEmpty())
            val saved = BookNotes.write(loaded.note("b", "safe", 1L))
            assertEquals("safe", BookNotes.read(saved).of("b")?.note)
            val root = Json.parseToJsonElement(saved).jsonObject
            for (name in listOf("reviews", "reviewScope")) {
                assertEquals(Json.parseToJsonElement(raw).jsonObject[name], root[name])
            }
            assertFailsWith<IllegalArgumentException> { BookNotes.write(loaded.copy(reviews = mapOf("x" to row))) }
        }
    }
}
