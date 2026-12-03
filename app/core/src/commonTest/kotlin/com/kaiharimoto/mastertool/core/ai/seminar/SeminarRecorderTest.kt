package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.sin
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Recording a seminar (kai, 2026-12): one clock a pause stops, edits said a card at a time, sound brought to 16 kHz. */
class SeminarRecorderTest {
    private var wall = 1_000_000L
    private val names = mapOf(1 to "Ash Blossom & Joyous Spring", 2 to "Lady Labrynth", 3 to "Nibiru")

    private fun recorder() = SeminarRecorder("s1", "d1", "Labrynth", "p", { wall }).also { it.start() }

    @Test
    fun aPauseStopsTheClockAndNothingIsStampedInIt() {
        val r = recorder()
        wall += 5_000
        r.mark()
        r.pause()
        wall += 60_000
        r.page("Duel")
        r.mark("lost in the pause")
        r.resume()
        wall += 2_000
        r.page("Duel")
        val s = r.finish()
        assertEquals(listOf(5_000L, 5_000L, 5_000L, 7_000L), s.events.map { it.at })
        assertEquals(listOf(SeminarEvent.MARK, SeminarEvent.PAUSE, SeminarEvent.RESUME, SeminarEvent.PAGE), s.events.map { it.kind })
        assertEquals(listOf(Pause(5_000, 60_000)), s.pauses)
        assertEquals(7_000L, s.durationMs)
        assertEquals(1_000_000L, s.startedAt)
    }

    @Test
    fun deckEditsAreSaidACardAtATimeAndABigChangeAtOnce() {
        val r = recorder()
        val d0 = Deck(main = listOf(CardId(1), CardId(1), CardId(2)))
        wall += 1_000
        r.deck(d0, d0.copy(main = d0.main + CardId(1))) { names[it.value] }
        wall += 1_000
        r.deck(d0.copy(main = d0.main + CardId(1)), d0.copy(main = d0.main + CardId(1), side = listOf(CardId(3)))) { names[it.value] }
        val big = Deck(main = List(40) { CardId(100 + it) })
        wall += 30_000
        r.deck(d0, big) { null }
        val words = r.finish().events.map { it.words }
        assertEquals("+1 Ash Blossom & Joyous Spring to Main (now 3)", words[0])
        assertEquals("+1 Nibiru to Side (now 1)", words[1])
        assertEquals(3, words.size, "forty cards at once are one entry")
    }

    @Test
    fun soundIsBroughtTo16kHz() {
        // A 1 kHz tone at 48 kHz: a third as many samples, the tone kept.
        val r = Resample16k(48_000)
        val tone = ShortArray(48_000) { (8_000 * sin(2 * PI * 1_000 * it / 48_000.0)).toInt().toShort() }
        val out = r.push(tone, 20_000) + r.push(tone.copyOfRange(20_000, 48_000)) + r.flush()
        assertTrue(abs(out.size - 16_000) <= 2, "${out.size}")
        val peak = out.drop(100).maxOf { it.toInt() }
        assertTrue(peak in 6_000..8_100, "the tone stays: $peak")
        // 44.1 kHz too, and silence stays silence.
        val r2 = Resample16k(44_100)
        val n = r2.push(ShortArray(44_100)).size + r2.flush().size
        assertTrue(abs(n - 16_000) <= 2, "$n")
        // Already 16 kHz: as it is.
        assertEquals(3, Resample16k(16_000).push(shortArrayOf(1, 2, 3)).size)
    }

    @Test
    fun speechIsPlacedWhereTheSoundBeganOnTheClock() {
        // The microphone opens 900 ms after the clock starts (a slow device): a word at 1 s into the sound was said at 1.9 s.
        val r = recorder()
        wall += 900
        r.soundFrom = r.elapsed
        wall += 5_000
        val s = r.finish()
        assertEquals(900L, s.soundFrom)
        val placed = SeminarListening.place(s.soundFrom + 0, s.soundFrom + 5_000, listOf(SeminarListening.Raw(100, 300, "the third Ash")))
        assertEquals(SpeechSegment(1_900, 3_900, "the third Ash"), placed.single())
    }

    @Test
    fun aSeminarTheAppClosedOnIsKeptWholeAndSaysSo() {
        val r = recorder()
        wall += 30_000
        r.mark()
        wall += 30_000
        val working = r.finish()
        // The synced file was last written at the pause, 20 s in; the working copy is newer.
        val synced = working.copy(durationMs = 20_000, events = emptyList(), speech = listOf(SpeechSegment(0, 1_000, "hello")))
        val kept = SeminarRecovery.promote(working, synced)
        assertEquals(60_000, kept.durationMs)
        assertEquals(SeminarEvent.MARK, kept.events.first().kind)
        assertTrue(SeminarRecovery.interrupted(kept))
        assertEquals(listOf("hello"), kept.speech.map { it.text }, "what was written out is never undone")
        // Recovered twice: said once.
        assertEquals(kept, SeminarRecovery.promote(kept, kept))
        assertTrue(SeminarRecovery.interrupted(SeminarRecovery.promote(working, null)))
    }
}
