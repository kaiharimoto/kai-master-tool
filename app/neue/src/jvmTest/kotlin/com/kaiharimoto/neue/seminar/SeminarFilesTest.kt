package com.kaiharimoto.neue.seminar

import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarRecovery
import com.kaiharimoto.mastertool.core.present.record.Wav
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A seminar's files on the desk: one the app closed on is kept whole, and a deck's seminars go with it, sound and all. */
class SeminarFilesTest {
    @Test
    fun aSeminarTheAppClosedOnIsRecoveredWithItsSound() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "recover-deck"
        val id = "s1"
        val working = Seminar(id = id, deck = deck, durationMs = 90_000, events = listOf(SeminarEvent(80_000, SeminarEvent.MARK, "This matters")))
        val wf = File(Platform.dataDir, SeminarPaths.working(deck, id)).apply { parentFile.mkdirs(); writeText(SeminarCodec.write(working)) }
        // The synced file, written at the last pause, is older; the raw sound's header was never finished.
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        ai.write(SeminarPaths.path(deck, id), SeminarCodec.write(working.copy(durationMs = 30_000, events = emptyList())))
        val kept = File(Platform.dataDir, SeminarPaths.audio(deck, id))
        val raw = File(kept.parentFile, "$id.raw.wav")
        raw.writeBytes(Wav.header(48_000, 1, 0) + ByteArray(96_000))

        h.seminars.recover()

        val s = SeminarCodec.read(ai.read(SeminarPaths.path(deck, id)))!!
        assertEquals(90_000, s.durationMs)
        assertTrue(SeminarRecovery.interrupted(s))
        assertFalse(wf.exists(), "the working copy is gone once kept")
        assertTrue(kept.isFile && !raw.exists(), "the sound is kept at 16 kHz")

        // The deck deleted: its seminars go, text and sound.
        ai.deleteLearning(deck)
        assertFalse(ai.file(SeminarPaths.path(deck, id)).exists())
        assertFalse(File(Platform.dataDir, SeminarPaths.audioDir(deck)).exists())
    }

    @Test
    fun aSeminarLosesItsSoundAloneOrGoesAltogether() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "delete-deck"
        val s = Seminar(id = "s9", deck = deck, deckName = "Labrynth", startedAt = 5, durationMs = 1_000)
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        ai.write(SeminarPaths.path(deck, s.id), SeminarCodec.write(s))
        val sound = File(Platform.dataDir, SeminarPaths.audio(deck, s.id)).apply { parentFile.mkdirs(); writeBytes(Wav.header(16_000, 1, 32_000) + ByteArray(32_000)) }
        val duel = File(Platform.dataDir, SeminarPaths.duel(deck, s.id, "d1")).apply { parentFile.mkdirs(); writeText("{}") }
        val listed = h.seminars.readAll().single { it.seminar.id == s.id }
        assertTrue(listed.soundBytes > 0)
        assertEquals(listOf("d1"), listed.duels)

        h.seminars.deleteFiles(s, soundOnly = true)
        assertFalse(sound.exists())
        assertTrue(ai.file(SeminarPaths.path(deck, s.id)).exists() && duel.exists(), "the text and the duels stay")
        assertEquals(0L, h.seminars.readAll().single { it.seminar.id == s.id }.soundBytes)

        h.seminars.deleteFiles(s, soundOnly = false)
        assertFalse(ai.file(SeminarPaths.path(deck, s.id)).exists())
        assertFalse(duel.exists())
        assertTrue(h.seminars.readAll().none { it.seminar.id == s.id })
    }

    @Test
    fun aSeminarDeletedWhileItIsWrittenOutIsNotWrittenBack() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        val one = Seminar(id = "s20", deck = "gone-deck", durationMs = 1_000)
        val two = Seminar(id = "s21", deck = "kept-deck", durationMs = 1_000)
        listOf(one, two).forEach { ai.write(SeminarPaths.path(it.deck, it.id), SeminarCodec.write(it)) }
        assertTrue(h.seminars.saveIfKept(two))
        // The seminar deleted: a transcription's save does not bring it back.
        h.seminars.forget(one.deck, one.id)
        h.seminars.deleteFiles(one, soundOnly = false)
        assertFalse(h.seminars.saveIfKept(one))
        assertFalse(ai.file(SeminarPaths.path(one.deck, one.id)).exists())
        // Its deck deleted: the same, for every seminar of it.
        h.seminars.forgetDeck(two.deck)
        assertFalse(h.seminars.saveIfKept(two))
    }

    @Test
    fun aFileIsWrittenWholeOrNotAtAll() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val f = File(Platform.dataDir, SeminarPaths.duel("whole-deck", "s30", "d1"))
        h.seminars.writeWhole(f, "{\"first\":1}")
        h.seminars.writeWhole(f, "{\"second\":2}")
        assertEquals("{\"second\":2}", f.readText())
        assertTrue(f.parentFile.listFiles().orEmpty().none { it.name.endsWith(".tmp") }, "no temporary file is left behind")
    }
}
