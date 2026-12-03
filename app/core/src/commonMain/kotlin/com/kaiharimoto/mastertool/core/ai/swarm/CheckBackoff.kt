package com.kaiharimoto.mastertool.core.ai.swarm

/**
 * A said line whose check keeps failing waits before it is checked again (Phase X, the independent review): half an hour
 * after its first failure, doubling, at most half a day. Without it every free lane re-checked the same failing lines every
 * tick while writing waited. Pure; the desk keeps each line's failures for the app's run.
 */
object CheckBackoff {
    const val BASE_MS = 30L * 60_000L
    const val MOST_MS = 12L * 60L * 60_000L

    /** How long a line waits after [fails] failed checks in a row. */
    fun waitMs(fails: Int): Long {
        if (fails <= 0) return 0
        return (BASE_MS shl (fails - 1).coerceAtMost(10)).coerceAtMost(MOST_MS)
    }

    /** Whether a line that failed [fails] times, last at [lastAt], may be checked again at [now]. */
    fun due(fails: Int, lastAt: Long, now: Long): Boolean = now - lastAt >= waitMs(fails)
}
