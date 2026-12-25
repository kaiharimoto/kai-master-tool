package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.voice.Hints
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.neue.platform.Mic
import com.kaiharimoto.neue.platform.Voice
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

// Voice (1.0.57), on [AiState]: the microphone into the composer, talk mode, replies said aloud, and the speech
// model's download (the duel's push-to-talk asks for it too). The state it moves is kept on [AiState].

val AiState.voiceModel: VoiceModel
    get() = VoiceModel.of(prefs.voiceModel)

/** The words a transcriber is primed with: the open deck's cards, and the game's. */
private fun AiState.hints(): String {
    val index = h.builder.index
    val deck = h.builder.deck
    val names = (deck.main + deck.extra + deck.side).distinct().mapNotNull { index.byId(it)?.name }
    return Hints.prompt(names)
}

/** The microphone on or off: the words go into the composer, to read over before sending. */
fun AiState.toggleVoice() {
    if (hearing || transcribing) Voice.stopListening() else listen(send = false)
}

/**
 * Listening (1.0.57): the level as it goes, the words into the draft — after whatever was
 * already written — and in talk mode sent as soon as they are written out.
 */
fun AiState.listen(send: Boolean) {
    val voice = Voice
    if (hearing || transcribing || voiceJob?.isActive == true) return
    // Ai turned off hears nothing, whoever asks and however late: a download's end, an answer said aloud.
    if (!prefs.enabled) {
        talkMode = false
        return
    }
    if (ear == null && !voice.canListen) {
        h.neue.note = com.kaiharimoto.neue.Note("No microphone could be found")
        if (talkMode) talkMode = false
        return
    }
    if (Mic.seminar) {
        // A seminar being recorded keeps the microphone (kai, 2026-12): said, never fought over.
        h.neue.note = com.kaiharimoto.neue.Note("A seminar is recording: the microphone is its until it stops")
        if (talkMode) talkMode = false
        return
    }
    if (ear == null && voice.needsModel(voiceModel)) {
        askForListening()
        return
    }
    stopSpeaking()
    val inBox = HeardWords(draft)
    hearing = true
    // One microphone (1.0.87): the duel's push-to-talk, if it listens, is stopped first; holding M later takes it back.
    voiceJob = Mic.listen(scope, "ai", onLost = { micTaken() }) {
        val own = currentCoroutineContext()[Job]
        try {
            (ear?.invoke(voiceModel, hints()) ?: voice.listen(voiceModel, hints())).collect { heard ->
                when (heard) {
                    is com.kaiharimoto.neue.platform.Heard.Level -> voiceLevel = heard.rms
                    is com.kaiharimoto.neue.platform.Heard.Partial -> {
                        composerField = inBox.heard(composerField, heard.text)
                        // Speech is input: talk mode goes minutes with no key or pointer (docs/PERFORMANCE.md §1).
                        Ambient.input()
                    }
                    com.kaiharimoto.neue.platform.Heard.Transcribing -> {
                        hearing = false
                        transcribing = true
                    }
                    is com.kaiharimoto.neue.platform.Heard.Final -> {
                        composerField = inBox.heard(composerField, heard.text)
                        Ambient.input()
                        if (send && heard.text.isNotBlank()) send(draft) else focusTick++
                    }
                    is com.kaiharimoto.neue.platform.Heard.Failed -> {
                        if (talkMode) {
                            talkMode = false
                            notice = "Talk mode ended: ${heard.reason.replaceFirstChar { it.lowercase() }}"
                        } else {
                            h.neue.note = com.kaiharimoto.neue.Note(heard.reason.removeSuffix("."))
                        }
                    }
                }
            }
        } finally {
            // One let go of may still be writing out what it heard when the next has begun: the microphone is that one's now.
            if (voiceJob === own) {
                hearing = false
                transcribing = false
                voiceLevel = 0f
            }
        }
    }
}

/** The model asked for so that Ai may listen. Talk mode waits for the yes: with a no, nothing would listen for it (B348). */
internal fun AiState.askForListening() {
    // On its way already: talk mode begins with it.
    if (voiceDownload != null) return
    voiceForTalk = talkMode
    talkMode = false
    voiceForDuel = false
    voiceAsk = true
}

/** The download dialog, for Ai's voice or ([forDuel]) the duel's commands. */
fun AiState.askVoiceModel(forDuel: Boolean) {
    if (voiceDownload != null) return
    voiceForTalk = false
    voiceForDuel = forDuel
    voiceAsk = true
}

/** The model downloaded for the duel's commands with no dialog: the setup's "Duel by keys and voice" step said yes. */
fun AiState.downloadForDuel() {
    if (voiceDownload != null) return
    voiceForDuel = true
    downloadVoiceModel()
}

/**
 * Someone else took the microphone (1.0.87, the duel's M held): talk mode would only listen again over them,
 * so it ends, and anything being said aloud stops.
 */
fun AiState.micTaken() {
    if (talkMode) {
        talkMode = false
        notice = if (Mic.seminar) "Talk mode ended: a seminar is recording." else "Talk mode ended: the duel's microphone is in use."
    }
    stopSpeaking()
}

/** The speech model, downloaded once with the person's yes; then the microphone opens (not for the duel: see [voiceForDuel]). */
fun AiState.downloadVoiceModel() {
    voiceAsk = false
    if (voiceForTalk) talkMode = true
    voiceForTalk = false
    val model = voiceModel
    val forDuel = voiceForDuel
    voiceForDuel = false
    voiceDownload = 0f
    scope.launch {
        val done = fetches(model) { bytes -> voiceDownload = (bytes.toFloat() / model.bytes).coerceIn(0f, 1f) }
        voiceDownload = null
        done.fold(
            {
                if (forDuel) {
                    h.neue.note = com.kaiharimoto.neue.Note("Voice is ready. Hold M, or the microphone, to speak a command")
                    h.duelVoice.prewarm()
                    // Talk mode, begun while it was on its way for the table, waited for it too (B348).
                    if (talkMode) listen(send = true)
                } else {
                    listen(send = talkMode)
                }
            },
            {
                talkMode = false
                h.neue.note = com.kaiharimoto.neue.Note("The speech model could not be downloaded: ${it.message ?: "try again"}")
            },
        )
    }
}

/** Talk mode on or off (1.0.57): a conversation out loud. */
fun AiState.toggleTalk() {
    if (talkMode) {
        endTalk()
    } else {
        if (!configured) {
            openWizard()
            return
        }
        talkMode = true
        notice = if (Voice.canSpeak || prefs.speakReplies == AiPrefs.SPEAK_NEVER) null
        else "This computer has no voice to speak with, so replies stay on screen."
        listen(send = true)
    }
}

fun AiState.endTalk() {
    talkMode = false
    Voice.stopListening()
    stopSpeaking()
}

/**
 * Ai turned off: its microphone shut and what was heard let go of, never sent; talk mode over; nothing said aloud. The duel's
 * push-to-talk and a seminar have the microphone in their own name, and keep it.
 */
internal fun AiState.shutVoice() {
    talkMode = false
    letGoOfMicrophone()
    if (!voiceForDuel) voiceAsk = false
    stopSpeaking()
}

/** The microphone let go of: nothing heard since it opened is written or sent. Its job, to be waited for until it is shut. */
private fun AiState.letGoOfMicrophone(): Job? {
    val open = voiceJob?.takeIf { it.isActive }
    open?.cancel()
    voiceJob = null
    hearing = false
    transcribing = false
    voiceLevel = 0f
    return open
}

/** Talk mode over as an answer was stopped or went wrong: what was half heard goes with it, unsent (B346). */
internal fun AiState.cutTalk() {
    letGoOfMicrophone()
    endTalk()
}

fun AiState.stopSpeaking() {
    speakJob?.cancel()
    speakJob = null
    Voice.stopSpeaking()
    aloud = false
}

/**
 * In talk mode, after an answer: say it, then listen again. Where a message was typed the microphone is open yet: it is let go
 * of first, or Ai would hear itself, and what it said would be sent as the person's own words (B346).
 */
internal fun AiState.answerAloud() {
    val reply = session?.turns?.lastOrNull { it.role == Role.ASSISTANT && it.text.isNotBlank() }?.text
    val reads = reply != null && speaks() && prefs.speakReplies != AiPrefs.SPEAK_NEVER
    val open = if (reads) letGoOfMicrophone() else null
    speakJob = scope.launch {
        if (reads && reply != null) {
            aloud = true
            try {
                if (open != null) {
                    Voice.stopListening()
                    withTimeoutOrNull(SHUTS_MS) { open.join() }
                }
                says(com.kaiharimoto.mastertool.core.ai.voice.Spoken.of(host.asTheLogSays(reply)), prefs.speechRate)
            } finally {
                aloud = false
            }
        }
        if (talkMode) listen(send = true)
    }
}

/** How long a microphone let go of is waited for to shut, before an answer is read. */
private const val SHUTS_MS = 400L

/** The studio's pictures of voice (1.0.57): listening at a level, talk mode, speaking aloud. */
fun AiState.previewVoice(listening: Boolean, level: Float, talk: Boolean, speaking: Boolean) {
    hearing = listening
    voiceLevel = level
    talkMode = talk
    aloud = speaking
}
