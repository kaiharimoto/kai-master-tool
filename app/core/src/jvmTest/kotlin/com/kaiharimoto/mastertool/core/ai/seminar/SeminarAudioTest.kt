package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.present.record.Wav
import com.kaiharimoto.mastertool.core.present.record.WavReader
import com.kaiharimoto.mastertool.core.present.record.WavWriter
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.io.path.createTempDirectory
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A seminar's sound kept at 16 kHz mono: every second of it, the raw file gone once the kept one is whole. */
class SeminarAudioTest {
    @Test
    fun aRecordingAt48kIsKeptAt16kWholeAndTheRawGoes() {
        val dir = createTempDirectory("seminar-audio").toFile()
        try {
            val kept = File(dir, "s1.wav")
            val raw = SeminarAudio.rawOf(kept)
            assertEquals("s1.raw.wav", raw.name)
            // 2.5 seconds at 48 kHz, stereo, a ramp.
            WavWriter(raw, 48_000, 2).use { w ->
                val frames = 120_000
                val b = ByteBuffer.allocate(frames * 4).order(ByteOrder.LITTLE_ENDIAN)
                for (i in 0 until frames) { val v = (i % 2000).toShort(); b.putShort(v); b.putShort(v) }
                w.write(b.array(), b.capacity())
            }
            assertTrue(SeminarAudio.to16k(raw, kept))
            assertFalse(raw.exists())
            val r = WavReader.open(kept)!!
            r.use {
                assertEquals(16_000, it.rate)
                assertEquals(1, it.channels)
                assertTrue(abs(it.framesLeft - 40_000) <= 2, "${it.framesLeft}")
            }
            // Not a WAV: kept as it is, nothing made.
            val junk = File(dir, "x.raw.wav").apply { writeText("not sound") }
            assertFalse(SeminarAudio.to16k(junk, File(dir, "x.wav")))
            assertTrue(junk.exists())
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun aRecordingTheAppClosedOnIsStillKept() {
        // The header was never finished (its sizes say nothing was written): every sample to the file's end is read.
        val dir = createTempDirectory("seminar-audio").toFile()
        try {
            val kept = File(dir, "s2.wav")
            val raw = SeminarAudio.rawOf(kept)
            val b = ByteBuffer.allocate(44_100 * 2).order(ByteOrder.LITTLE_ENDIAN)
            repeat(44_100) { b.putShort((it % 500).toShort()) }
            raw.writeBytes(Wav.header(44_100, 1, 0) + b.array())
            assertTrue(SeminarAudio.to16k(raw, kept))
            WavReader.open(kept)!!.use { assertTrue(abs(it.framesLeft - 16_000) <= 2, "${it.framesLeft}") }
        } finally {
            dir.deleteRecursively()
        }
    }
}
