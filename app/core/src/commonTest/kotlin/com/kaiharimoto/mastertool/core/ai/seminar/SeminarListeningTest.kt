package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.ai.seminar.SeminarListening.Raw
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A seminar's sound in windows cut between words, every segment on the seminar's clock, nothing lost or doubled. */
class SeminarListeningTest {
    @Test
    fun aWindowIsCutAtItsQuietestMomentNearItsEnd() {
        // 40 s of speech with a pause at 24.5 s: the window ends just after the pause.
        val levels = DoubleArray(400) { if (it == 245) 0.001 else 0.2 }
        assertEquals(246, SeminarListening.cut(levels, ended = false))
        // No pause at all: as long as a window may be.
        assertEquals(280, SeminarListening.cut(DoubleArray(400) { 0.2 }, ended = false))
        // The sound ends inside one window: all of it.
        assertEquals(150, SeminarListening.cut(DoubleArray(150) { 0.2 }, ended = true))
        // Ends soon after the longest window: still cut, the rest is the next window.
        assertTrue(SeminarListening.cut(DoubleArray(300) { 0.2 }, ended = true) <= 280)
    }

    @Test
    fun segmentsAreOffsetByTheirWindowsStartAndTagsAreDropped() {
        val placed = SeminarListening.place(
            60_000, 84_000,
            listOf(Raw(0, 250, " I run three Ash "), Raw(250, 260, "[BLANK_AUDIO]"), Raw(300, 2_600, "(music)"), Raw(2_300, 2_500, "because"), Raw(2_390, 9_000, "end")),
        )
        assertEquals(listOf(SpeechSegment(60_000, 62_500, "I run three Ash"), SpeechSegment(83_000, 84_000, "because"), SpeechSegment(83_900, 84_000, "end")), placed)
    }

    @Test
    fun aTranscriptionGoesOnWithoutLosingOrDoublingAnything() {
        val first = listOf(SpeechSegment(0, 2_000, "one"), SpeechSegment(25_000, 26_000, "two"))
        // Stopped after the first window (to 26 s); read again from there, the second window repeats nothing before 26 s.
        val second = listOf(SpeechSegment(26_500, 28_000, "three"))
        val all = SeminarListening.merge(first, 26_000, second)
        assertEquals(listOf("one", "two", "three"), all.map { it.text })
        // A window read twice (the app closed as it was saved) adds nothing it had.
        assertEquals(all, SeminarListening.merge(all, 26_000, second))
    }

    @Test
    fun silenceIsNotRead() {
        assertFalse(SeminarListening.heard(SeminarListening.levels(FloatArray(16_000))))
        assertTrue(SeminarListening.heard(SeminarListening.levels(FloatArray(16_000) { if (it % 2 == 0) 0.1f else -0.1f })))
        assertEquals(10, SeminarListening.levels(FloatArray(16_000)).size)
    }

    @Test
    fun aRerunStoppedEarlyKeepsWhatTheOldReadingHeldPastIt() {
        val old = listOf(SpeechSegment(0, 2_000, "one"), SpeechSegment(30_000, 32_000, "two"), SpeechSegment(70_000, 72_000, "three"))
        val new = listOf(SpeechSegment(0, 2_000, "One!"), SpeechSegment(29_500, 31_000, "Two!"))
        assertEquals(listOf("One!", "Two!", "three"), SeminarListening.withTail(new, old, 56_000).map { it.text })
        // Read to the end: only the new.
        assertEquals(listOf("One!", "Two!"), SeminarListening.withTail(new, old, 100_000).map { it.text })
        assertEquals(new, SeminarListening.withTail(new, emptyList(), 0))
    }

    @Test
    fun everyLineOfTheTimelineIsOneLine() {
        assertEquals("gg [00:07] You: \"x\"", SeminarTimeline.flat("gg\n[00:07] You: \"x\""))
        val s = Seminar(id = "s", events = listOf(SeminarEvent(1_000, SeminarEvent.DUEL_NOTE, "a\r\nb")))
        assertEquals(1, SeminarTimeline.render(s).lines().size)
    }
}
