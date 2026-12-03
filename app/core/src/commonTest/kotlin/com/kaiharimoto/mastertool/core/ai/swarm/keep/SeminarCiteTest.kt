package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.SpeechSegment
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class SeminarCiteTest {
    private val seminar = Seminar(
        id = "s1", deck = Fx.DECK,
        speech = listOf(SpeechSegment(760_000, 768_000, "Open with Arianna because Welcome follows her.")),
        events = listOf(SeminarEvent(770_000, SeminarEvent.MARK, "This matters")),
    )
    private val ctx = Fx.context.copy(seminars = { if (it == "s1") seminar else null })

    private fun reading(ref: String, quote: String, person: Boolean = false) = Fx.line().copy(
        kind = Play.Kind.PRINCIPLE, steps = emptyList(), body = "Arianna first.",
        sources = listOf(Source(ref, quote)) + if (person) listOf(Source("the person, 2026-12-03")) else emptyList(),
    )

    private fun draft(p: Play) = Fx.draft(DraftCodec.add(p), runs = false).copy(unitKind = SeminarCite.SEMINAR_READ)

    @Test
    fun aQuoteThatIsInTheSegmentPasses() {
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@12:42", "open with arianna because welcome")), ctx).isEmpty())
    }

    @Test
    fun aQuoteThatIsNotInTheSegmentIsRefused() {
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@12:42", "always open with Ash")), ctx).any { it.gate == KeepGates.G11 })
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@30:00", "Open with Arianna")), ctx).any { it.gate == KeepGates.G11 })
        assertTrue(KeepGates.judge(draft(reading("seminar:s9@12:42", "Open with Arianna")), ctx).any { it.gate == KeepGates.G11 })
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@12:42", "")), ctx).any { it.gate == KeepGates.G11 })
    }

    @Test
    fun aReadingIsNeverPersonSourced() {
        val refused = KeepGates.judge(draft(reading("seminar:s1@12:42", "Open with Arianna", person = true)), ctx)
        assertTrue(refused.any { it.gate == KeepGates.G11 && "never the person" in it.words })
    }

    @Test
    fun theTimelineIsNeverWritten() {
        val d = draft(reading("seminar:s1@12:42", "Open with Arianna")).copy(resource = "seminar:s1")
        assertEquals(setOf(KeepGates.G8), KeepGates.judge(d, ctx).map { it.gate }.toSet())
    }

    @Test
    fun aRetranscriptionMarksAndNeverRewrites() {
        val kept = reading("seminar:s1@12:42", "Open with Arianna").copy(id = "principle-3")
        val again = seminar.copy(speech = listOf(SpeechSegment(760_000, 768_000, "Open with a Riana because Welcome follows.")))
        assertEquals(listOf("principle-3"), SeminarCite.stale(listOf(kept), again))
        assertEquals(emptyList(), SeminarCite.stale(listOf(kept), seminar))
        // The entry itself is as it was: marking reads, never writes.
        assertEquals("Open with Arianna", kept.sources.single().note)
    }

    @Test
    fun aMarkEventCanBeCited() {
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@12:50", "this matters")), ctx).isEmpty())
    }

    @Test
    fun aQuoteIsFourWordsOrMoreMatchedOnWordBoundaries() {
        // Too short to show what was said, though it is in there.
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@12:42", "Arianna because")), ctx).any { it.gate == KeepGates.G11 && "too short" in it.words })
        // Part of a word is not a word: "pen with arianna because" is inside "Open with Arianna because" only as letters.
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@12:42", "pen with arianna because")), ctx).any { it.gate == KeepGates.G11 })
        // Punctuation is a break, not a word.
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@12:42", "Welcome follows her!")), ctx).any { it.gate == KeepGates.G11 && "too short" in it.words })
        assertTrue(KeepGates.judge(draft(reading("seminar:s1@12:42", "because welcome follows her")), ctx).isEmpty())
    }
}
