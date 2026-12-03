package com.kaiharimoto.mastertool.core.ai.seminar

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Seminars searched by their words and actions, each hit a moment to cite. */
class SeminarSearchTest {
    private val a = Seminar(
        id = "s1", deck = "d1",
        events = listOf(SeminarEvent(5_000, SeminarEvent.DECK_EDIT, "+1 Ash Blossom & Joyous Spring to Main (now 3)")),
        speech = listOf(SpeechSegment(6_000, 12_000, "The third Ash, because going second it is the out.")),
    )
    private val b = Seminar(id = "s2", deck = "d1", speech = listOf(SpeechSegment(3_725_000, 3_730_000, "Never side out Ash here.")))

    @Test
    fun linesAreFoundByTheirWordsAndCitedByMoment() {
        val hits = SeminarSearch.search(listOf(a, b), "ash going second")
        assertEquals("s1", hits.first().seminar)
        assertTrue(" You: " in hits.first().text, "what was said ranks above what was done")
        assertEquals("seminar:s1@00:06", hits.first().source)
        assertEquals(3, hits.size)
        assertEquals("seminar:s2@1:02:05", hits.first { it.seminar == "s2" }.source)
        assertTrue(SeminarSearch.search(listOf(a, b), "  ").isEmpty())
        assertTrue(SeminarSearch.search(listOf(a, b), "nibiru").isEmpty())
    }

    @Test
    fun aSourceReadsBack() {
        assertEquals("s1" to 6_000L, SeminarSource.parse("seminar:s1@00:06"))
        assertEquals("s2" to 3_725_000L, SeminarSource.parse("seminar:s2@1:02:05"))
        assertNull(SeminarSource.parse("course:x@00:01"))
        assertNull(SeminarSource.parse("seminar:s1@later"))
    }
}
