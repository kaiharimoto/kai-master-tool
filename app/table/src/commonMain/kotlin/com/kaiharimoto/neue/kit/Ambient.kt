package com.kaiharimoto.neue.kit

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlin.concurrent.Volatile
import kotlin.time.TimeSource

/**
 * Whether ambient motion may ask for frames: a face's breath, a breathing square, anything that moves on its own
 * while nobody does anything (`docs/PERFORMANCE.md` §1, the native leak of 1.2.18). Every frame asked for is the
 * whole window repainted. Faces breathing at ~15 frames a second each kept kai's PC drawing more than 33 frames a
 * second all night, with nobody there.
 *
 * Ambient motion is **awake** while the window has focus and input came in the last [idleAfterMs], or while
 * something is [held] (Ai at work: its face shows it). At rest it holds still on the frame it last drew, and
 * wakes on the next input. Motion that follows a person's hand (a drag, a hover, a scroll) is input and never
 * waits on this.
 *
 * Nothing here ticks. One coroutine ([watch]) sleeps until the idle time is due, and input only writes a
 * timestamp, plus a state on the change from idle to awake.
 */
object Ambient {
    /** No input for this long and ambient motion holds still. */
    var idleAfterMs: Long = IDLE_AFTER_MS

    private val origin = TimeSource.Monotonic.markNow()
    private fun now(): Long = origin.elapsedNow().inWholeMilliseconds

    @Volatile private var lastInput = 0L
    private var idle by mutableStateOf(false)

    /** The window has focus (a minimised or covered-and-unfocused window is at rest). */
    var focused by mutableStateOf(true)

    /** Something wants ambient motion even at rest: Ai working. */
    var held by mutableStateOf(false)

    /**
     * Never at rest: ambient motion as it was before 1.2.19, for measuring the difference (the desktop's
     * `-Dneue.ambient=always`, `docs/PERFORMANCE.md` §1). Off in every shipped start.
     */
    var alwaysAwake by mutableStateOf(false)

    /** Ambient motion may ask for frames now. Snapshot state: read it in a `snapshotFlow` to wait. */
    val awake: Boolean get() = alwaysAwake || held || (focused && !idle)

    /** Input came in: a pointer event, a key. Cheap enough to call on every move. */
    fun input() {
        lastInput = now()
        if (idle) idle = false
    }

    /** At rest at once, as after [idleAfterMs] with no input (the studio's rest measure). */
    fun restNow() {
        lastInput = now() - idleAfterMs
        idle = true
    }

    /** Suspends until ambient motion may ask for frames again. Returns at once when it may. */
    suspend fun awaitAwake() {
        if (awake) return
        snapshotFlow { awake }.first { it }
    }

    /** Keeps [awake] true to the rule: launched once for the app's lifetime. Never asks for a frame. */
    suspend fun watch() {
        lastInput = now()
        while (true) {
            val wait = lastInput + idleAfterMs - now()
            if (wait > 0) {
                delay(wait)
            } else {
                idle = true
                snapshotFlow { idle }.first { !it }
            }
        }
    }

    const val IDLE_AFTER_MS = 60_000L
}
