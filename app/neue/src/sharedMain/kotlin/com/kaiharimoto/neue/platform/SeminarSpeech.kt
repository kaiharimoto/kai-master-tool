package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.ai.seminar.SeminarListening
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel

/**
 * A seminar's sound written out with the time of every segment (kai, 2026-12): Whisper on the computer. The desk alone, as
 * recording is; on a phone or tablet [canTranscribe] is false.
 */
expect object SeminarSpeech {
    val canTranscribe: Boolean

    /** One window (16 kHz mono, at most 30 s) read by [model]: its segments, timed in centiseconds into the window. */
    fun segments(model: VoiceModel, samples: FloatArray, hints: String, language: String): List<SeminarListening.Raw>
}
