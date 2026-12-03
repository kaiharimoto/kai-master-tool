package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.ai.seminar.SeminarListening
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel

/** Seminars are recorded and written out on the desk (kai's first decision); the tablet comes later. */
actual object SeminarSpeech {
    actual val canTranscribe: Boolean = false

    actual fun segments(model: VoiceModel, samples: FloatArray, hints: String, language: String): List<SeminarListening.Raw> =
        error("Seminars are written out on the computer")
}
