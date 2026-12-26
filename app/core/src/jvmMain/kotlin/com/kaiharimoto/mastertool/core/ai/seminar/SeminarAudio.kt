package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.present.record.WavReader
import com.kaiharimoto.mastertool.core.present.record.WavWriter
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * A seminar's sound on this device (kai, 2026-12): recorded at the microphone's own rate into [raw], then kept as 16 kHz mono
 * (what Whisper reads) in [out]. A raw file a crash left behind is converted the next time the seminar is opened, so nothing
 * said is lost. The raw file goes once the kept one is whole.
 */
object SeminarAudio {
    /** The raw recording beside [kept] (`<id>.wav` → `<id>.raw.wav`). */
    fun rawOf(kept: File): File = File(kept.parentFile, kept.name.removeSuffix(".wav") + ".raw.wav")

    /** [raw] brought to 16 kHz mono in [out]; false (and [raw] kept) when it is not a WAV that can be read. */
    fun to16k(raw: File, out: File): Boolean {
        val reader = runCatching { WavReader.open(raw) }.getOrNull() ?: return false
        val part = File(out.parentFile, out.name + ".part")
        out.parentFile?.mkdirs()
        try {
            val rs = Resample16k(reader.rate.coerceAtLeast(Resample16k.RATE))
            WavWriter(part, Resample16k.RATE, 1).use { w ->
                var through = 0L
                while (true) {
                    // A second at a time, never past the file's end (the reader would pad it with silence).
                    val n = minOf(reader.rate.toLong(), reader.framesLeft)
                    if (n <= 0L) break
                    through += n
                    write(w, rs.push(mono(reader.take(through), reader.channels)))
                }
                write(w, rs.flush())
            }
        } finally {
            reader.close()
        }
        if (runCatching { WholeFiles.place(part, out) }.isFailure) return false
        raw.delete()
        return true
    }

    private fun mono(block: ShortArray, channels: Int): ShortArray {
        if (channels <= 1) return block
        return ShortArray(block.size / channels) { i ->
            var sum = 0
            for (c in 0 until channels) sum += block[i * channels + c]
            (sum / channels).toShort()
        }
    }

    private fun write(w: WavWriter, samples: ShortArray) {
        if (samples.isEmpty()) return
        val b = ByteBuffer.allocate(samples.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        b.asShortBuffer().put(samples)
        w.write(b.array(), samples.size * 2)
    }
}
