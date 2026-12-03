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
}
