package com.kaiharimoto.mastertool.core.async

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Limits in time that this computer is awake (B1224): on Windows the clock that [kotlinx.coroutines.delay] goes by runs on while the
 * machine sleeps, so a limit of ten minutes was over as the lid opened. Here a limit is so many beats, and a night is one of them.
 */
object Awake {
    const val BEAT_MS = 15_000L

    /** Waits [ms] of it. */
    suspend fun delay(ms: Long) = beats(ms) { kotlinx.coroutines.delay(it); null }

    /** What [look] comes to within [ms] of it, else null. It may be begun again at every beat, so it must only wait for something. */
    suspend fun <T : Any> until(ms: Long, look: suspend () -> T): T? = beats(ms) { withTimeoutOrNull(it) { look() } }

    /** What [work] comes to within [ms] of it; null when it was not done by then, and is stopped. */
    suspend fun <T : Any> within(ms: Long, work: suspend CoroutineScope.() -> T): T? = coroutineScope {
        val doing = async(start = CoroutineStart.UNDISPATCHED) { work() }
        val clock = launch { delay(ms) }
        select {
            doing.onAwait { clock.cancel(); it }
            clock.onJoin { doing.cancelAndJoin(); null }
        }
    }

    private suspend fun <T : Any> beats(ms: Long, beat: suspend (Long) -> T?): T? {
        var left = ms
        while (left > 0) {
            beat(minOf(left, BEAT_MS))?.let { return it }
            left -= BEAT_MS
        }
        return null
    }
}
