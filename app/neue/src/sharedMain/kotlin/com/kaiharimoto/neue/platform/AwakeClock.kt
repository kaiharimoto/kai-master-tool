package com.kaiharimoto.neue.platform

/**
 * The time a recording goes by (B1305): [now], in milliseconds, without what this computer slept through and without what its clock was
 * set on or back meanwhile. The lid shut for an hour in a seminar put all that was done after it an hour past the sound of the same
 * moment, and in a take the camera's pictures past its sound; a clock set back stood the seminar still for as long.
 *
 * Whoever records reads it at least every few seconds ([read]), paused or not: thirty seconds without a look is sleep, as for a crew.
 */
class AwakeClock(private val now: () -> Long) {
    private var seen = now()
    private var left = 0L

    @Synchronized
    fun read(): Long {
        val at = now()
        val step = at - seen
        // Back by less than a second is two looks that crossed: it stands still for that long.
        if (step in -A_SECOND_MS until 0L) return seen - left
        if (step < 0 || step >= ASLEEP_MS) left += step
        seen = at
        return at - left
    }

    companion object {
        const val ASLEEP_MS = 30_000L
        private const val A_SECOND_MS = 1_000L
        /** How often one that records looks, whatever else does. */
        const val LOOK_MS = 1_000L
    }
}
