package com.kaiharimoto.neue.platform

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/**
 * The one microphone (1.0.87). [Voice] listens once at a time — one line open, one stop flag — so Ai's voice
 * (its mic button and talk mode) and the duel's push-to-talk take turns here: whoever listens next stops the
 * one listening and is told nothing it heard; the one stopped hears [listen]'s `onLost`, so talk mode ends
 * rather than listening again over the duel.
 */
object Mic {
    private class Hold(val owner: String, val job: Job, val onLost: () -> Unit)

    @Volatile
    private var hold: Hold? = null

    /** Who is listening now ("ai", "duel", [SEMINAR]), or null. */
    val owner: String? get() = hold?.takeIf { it.job.isActive }?.owner

    /**
     * [block] run as [owner]'s listening, in [scope]. Whoever listened before is stopped first — told by its
     * `onLost` when it is someone else — and given a moment to close the microphone (a transcription already
     * running is not waited for: the microphone is shut by then).
     */
    fun listen(scope: CoroutineScope, owner: String, onLost: () -> Unit = {}, block: suspend () -> Unit): Job {
        val before = hold?.takeIf { it.job.isActive }
        // A seminar being recorded (kai, 2026-12) keeps the microphone: Ai's voice and the duel's push-to-talk step aside, told
        // at once by their `onLost`, until it stops.
        if (before != null && before.owner == SEMINAR && owner != SEMINAR) {
            onLost()
            return Job().apply { complete() }
        }
        if (before != null && before.owner != owner) before.onLost()
        val job = scope.launch(start = CoroutineStart.LAZY) {
            if (before != null) {
                Voice.stopListening()
                withTimeoutOrNull(WAIT_MS) { before.job.cancelAndJoin() } ?: before.job.cancel()
            }
            block()
        }
        val mine = Hold(owner, job, onLost)
        hold = mine
        job.invokeOnCompletion { if (hold === mine) hold = null }
        job.start()
        return job
    }

    /** The owner that keeps the microphone from everyone else while it holds it: a seminar being recorded. */
    const val SEMINAR = "seminar"

    /** Whether a seminar holds the microphone now, so a mic button can say why it does nothing. */
    val seminar: Boolean get() = owner == SEMINAR

    /** How long a listening stopped is waited for to let go of the microphone. */
    private const val WAIT_MS = 400L
}
