package com.kaiharimoto.mastertool.studio

import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SpeechSegment
import com.kaiharimoto.mastertool.core.ai.seminar.Transcription
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.delay
import java.io.File

/**
 * Seminars (kai, 2026-12), on the real holder with a silent microphone (`-Dneue.camera=synthetic`):
 *
 * - `--seminar=recording` a seminar recording: a page turned, a moment marked, the bar with its clock on the page;
 * - `=list` the seminars kept, one written out;
 * - `=review` that one open in the reader, what was said beside what was done.
 */
internal suspend fun studioSeminar(h: NeueHolders, map: Map<String, String>, clock: FrameClock) {
    val what = map["seminar"] ?: return
    System.setProperty("neue.camera", "synthetic")
    suspend fun live(ms: Long) {
        val end = System.currentTimeMillis() + ms
        while (System.currentTimeMillis() < end) {
            clock.run(1)
            delay(15)
        }
    }
    val s = h.seminars
    if (what == "recording") {
        s.start()
        live(1_500)
        s.mark()
        live(1_200)
        println("[neue-studio] seminar: recording ${s.recording}, ${s.recorder?.elapsed} ms, sound trouble ${s.soundTrouble}")
        return
    }
    val deck = h.builder.deckId.orEmpty()
    val sample = Seminar(
        id = "s1764720000000", deck = deck, deckName = h.builder.deckName, startedAt = 1_764_720_000_000, durationMs = 754_000,
        events = listOf(
            SeminarEvent(4_000, SeminarEvent.CARD_OPENED, "Opened Ash Blossom & Joyous Spring"),
            SeminarEvent(9_500, SeminarEvent.DECK_EDIT, "+1 Ash Blossom & Joyous Spring to Main (now 3)"),
            SeminarEvent(31_000, SeminarEvent.DECK_EDIT, "Droll & Lock Bird tried in Main, taken back (now 0)"),
            SeminarEvent(62_000, SeminarEvent.PAGE, "Duel"),
            SeminarEvent(64_000, SeminarEvent.DUEL_NEW, "A new duel: ${h.builder.deckName} alone"),
            SeminarEvent(64_500, SeminarEvent.OPENING_HAND, "Opening hand: Ash Blossom & Joyous Spring, Pot of Prosperity, Called by the Grave"),
            SeminarEvent(88_000, SeminarEvent.MARK, "This matters"),
        ),
        speech = listOf(
            SpeechSegment(3_000, 12_000, "The third Ash, because going second it is the out we see most."),
            SpeechSegment(28_000, 36_000, "You'd think Droll here, but this deck can't afford a dead card going first."),
            SpeechSegment(66_000, 79_000, "Now a test hand. With Pot I'd banish six and look for the starter first."),
        ),
        transcription = Transcription(Transcription.DONE, 754_000, "base.en", "en", 1_764_720_900_000),
    )
    AiFiles(File(Platform.dataDir, "ai")).write(SeminarPaths.path(deck, sample.id), SeminarCodec.write(sample))
    s.listOpen = true
    s.refresh()
    live(800)
    if (what == "review") {
        s.reading = s.entries.firstOrNull { it.seminar.id == sample.id }?.seminar ?: sample
        live(600)
    }
    println("[neue-studio] seminar: $what, ${s.entries.size} kept")
}
