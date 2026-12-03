package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.ai.seminar.SeminarListening
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel

actual object SeminarSpeech {
    actual val canTranscribe: Boolean = true

    actual fun segments(model: VoiceModel, samples: FloatArray, hints: String, language: String): List<SeminarListening.Raw> =
        Voice.segments(Voice.modelFile(model), model == VoiceModel.BASE, samples, hints, language)
}
