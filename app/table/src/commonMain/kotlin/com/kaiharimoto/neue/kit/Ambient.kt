package com.kaiharimoto.neue.kit

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.concurrent.Volatile
import kotlin.time.TimeSource

/**
 * Whether ambient motion may ask for frames: a face's breath, a breathing square, slides that turn by themselves,
 * anything that moves on its own while nobody does anything (`docs/PERFORMANCE.md` §1, the native leak of 1.2.18).
 * Every frame asked for is the whole window repainted. kai's PC drew more than 33 frames a second all night, with
 * nobody there.
 *
 * One clock, the last input (a pointer, a key, speech heard):
 * - **awake** for [idleAfterMs] after it;
 * - **held** awake past that while something shows work or plays by itself ([held]: Ai working, talk mode, the
 *   takeover, Chessy's room), but only until [awayAfterMs] after the last input. Crews run all night with nobody there,
 *   and their faces must rest too;
 * - **at rest at once** when the window loses focus ([rest]), and **away** at once when it is minimised or the session
 *   locks ([gone]). The next input wakes it either way. Two windows (a handover, the presenter's console) cannot leave a
 *   stale flag behind: there is only the clock.
 *
 * At rest, motion holds the frame it last drew and asks for nothing. **Real content is never ambient**: streaming text, a
 * replay or a take playing, a presentation, dice in the air, a card carried. Those move because someone asked for them,
 * and never wait on this.
 *
 * Nothing here ticks. One coroutine ([watch]) sleeps until the next deadline, and input only writes a timestamp, plus a
 * state on the change to awake.
 */
object Ambient {
    /** No input for this long and ambient motion holds still. */
    var idleAfterMs: Long = IDLE_AFTER_MS

    /** No input for this long and even work in hand ([held]) no longer keeps it moving. */
    var awayAfterMs: Long = AWAY_AFTER_MS

    private val origin = TimeSource.Monotonic.markNow()
    private fun now(): Long = origin.elapsedNow().inWholeMilliseconds

    @Volatile private var lastInput = 0L
    private var idle by mutableStateOf(false)
    private var away by mutableStateOf(false)

    /** Something shows work or plays by itself: keeps motion awake past [idleAfterMs], never past [awayAfterMs]. */
    var held by mutableStateOf(false)

    /**
     * Never at rest: ambient motion as it was before 1.2.19, for measuring the difference (the desktop's
     * `-Dneue.ambient=always`, `docs/PERFORMANCE.md` §1). Off in every shipped start.
     */
    var alwaysAwake by mutableStateOf(false)

    /**
     * Nobody can see the window: minimised, the session locked, the system asleep ([gone]), or [awayAfterMs] since the last
     * input, until the next input. Snapshot state. Motion with a longer hold of its own (zen's float, `ZenClockwork`) stops on
     * it; [awake] is unchanged by it.
     */
    val isAway: Boolean get() = away

    /** Ambient motion may ask for frames now. Snapshot state: read it in a `snapshotFlow` to wait. */
    val awake: Boolean get() = alwaysAwake || !idle || (held && !away)

    /** Input came in: a pointer event, a key, speech heard, the window focused. Cheap enough for every move. */
    fun input() {
        lastInput = now()
        if (idle) idle = false
        if (away) away = false
    }

    /** How long since the last input, in milliseconds (the memory guard's "nobody is using it"). */
    fun sinceInputMs(): Long = now() - lastInput

    /** At rest now: the window lost focus. Work in hand keeps it moving until [awayAfterMs] after the last input. */
    fun rest() {
        if (!idle) idle = true
    }

    /** Nobody can see it: minimised, the session locked, the system asleep. Nothing moves until the next input. */
    fun gone() {
        rest()
        if (!away) away = true
    }

    /** At rest at once, as after [idleAfterMs] with no input (the studio's rest measure). */
    fun restNow() {
        lastInput = now() - idleAfterMs
        rest()
    }

    /** Suspends until ambient motion may ask for frames again. Returns at once when it may. */
    suspend fun awaitAwake() {
        if (awake) return
        snapshotFlow { awake }.first { it }
    }

    /**
     * [awaitAwake], saying how long it waited in milliseconds: 0 when motion may move now, at least 1 when it rested. A loop on
     * a clock of its own adds it to where it started, or starts its clock again, and takes up where it stopped rather than
     * jumping by the time held (docs/PERFORMANCE.md §2.2).
     */
    suspend fun restUntilAwake(): Long {
        if (awake) return 0L
        val from = now()
        snapshotFlow { awake }.first { it }
        return (now() - from).coerceAtLeast(1L)
    }

    /** Keeps the clock: launched once for the app's lifetime. Never asks for a frame. */
    suspend fun watch() {
        lastInput = now()
        // not ambient: Ambient's own clock: it sleeps to the next deadline and asks for no frame
        while (true) {
            val since = now() - lastInput
            when {
                !idle && since < idleAfterMs -> delay(idleAfterMs - since)
                !away && since < awayAfterMs -> {
                    if (!idle) idle = true
                    // Until away is due, or input wakes it (and its minute must be counted again).
                    withTimeoutOrNull(awayAfterMs - since) { snapshotFlow { idle }.first { !it } }
                }
                else -> {
                    if (!idle) idle = true
                    if (!away) away = true
                    // Nothing is due until input comes: wait for it, then look at the clock again.
                    snapshotFlow { !idle }.first { it }
                }
            }
        }
    }

    const val IDLE_AFTER_MS = 60_000L
    const val AWAY_AFTER_MS = 10 * 60_000L
}
