package com.kaiharimoto.mastertool.core.ai.seminar

/**
 * A seminar the app closed on (the review, 2026-12: "a crash mid-recording loses nothing"): its working copy, left beside its
 * sound, set against the synced file. The longer of the two is kept — the working copy is written every few seconds, the
 * synced file only on pause and stop — and it ends with a `pause` saying the app closed there, once. Pure.
 */
object SeminarRecovery {
    const val CLOSED = "The app closed here"

    /** What to keep of [working] and [synced] (null when it was never written). */
    fun promote(working: Seminar, synced: Seminar?): Seminar {
        val kept = if (synced == null || working.durationMs >= synced.durationMs) working else synced
        // Whatever the synced file had written out stays: a transcription is never undone by a recovery.
        val speech = if (synced != null && synced.speech.size > kept.speech.size) synced else kept
        val base = kept.copy(speech = speech.speech, transcription = speech.transcription)
        val last = base.events.lastOrNull()
        if (last?.kind == SeminarEvent.PAUSE && last.words == CLOSED) return base
        return base.copy(events = base.events + SeminarEvent(base.durationMs, SeminarEvent.PAUSE, CLOSED))
    }

    /** Whether [s] ended with the app closing rather than a Stop. */
    fun interrupted(s: Seminar): Boolean = s.events.lastOrNull()?.let { it.kind == SeminarEvent.PAUSE && it.words == CLOSED } == true
}
