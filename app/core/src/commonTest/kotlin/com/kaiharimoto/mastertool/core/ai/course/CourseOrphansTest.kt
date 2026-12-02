package com.kaiharimoto.mastertool.core.ai.course

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/** Orphaned courses (2026-12, `W.md` §12.1): kept when their deck goes, pointed at a deck by the person alone. */
class CourseOrphansTest {
    private val a = Course("a-1", "https://metafy.gg/a", title = "A", deckId = "gone", deckName = "Old deck")
    private val b = Course("b-1", "https://metafy.gg/b", title = "B", deckId = "kept")
    private val none = Course("c-1", "https://metafy.gg/c", title = "C")

    @Test
    fun aCourseWhoseDeckIsGoneIsAnOrphan() {
        assertEquals(listOf(a), CourseOrphans.orphaned(listOf(a, b, none), setOf("kept", "new")))
    }

    @Test
    fun itIsPointedOnlyAtALibraryDeckAndNeverWhileAStudyRuns() {
        val ids = setOf("kept", "new")
        val all = listOf(a, b)
        assertNull(CourseOrphans.refusal(a, "new", ids, all, busy = false))
        assertNotNull(CourseOrphans.refusal(a, "new", ids, all, busy = true))
        assertNotNull(CourseOrphans.refusal(a, "", ids, all, busy = false), "an unsaved deck")
        assertNotNull(CourseOrphans.refusal(b, "new", ids, all, busy = false), "not an orphan")
        val twin = a.copy(id = "a-2", deckId = "new")
        assertNotNull(CourseOrphans.refusal(a, "new", ids, all + twin, busy = false), "the deck already has this course")
        val moved = CourseOrphans.repoint(a, "new", "New deck", 42)
        assertEquals(a.copy(deckId = "new", deckName = "New deck", updatedAt = 42), moved)
    }
}
