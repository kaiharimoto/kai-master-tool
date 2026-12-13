package com.kaiharimoto.mastertool.core.perf

/**
 * The studio's rest measure, made independent of the machine's speed (docs/PERFORMANCE.md §2.2f). The studio's frames
 * advance its clock a fixed sixtieth of a second each, whatever a repaint costs, so what ends by itself ends after a number
 * of *frames*: a 320 ms crossfade after about twenty, the deck's lean after up to ninety. Counted in wall time, the settle
 * before the rest window ended inside them on a slow machine (a software repaint of 0.3–1 s), and the window counted their
 * last frames as frames at rest. So the settle is bounded in frames ([MAX_FRAMES], ten seconds of the studio's time): what is
 * still asking past that never ends, and the window that follows counts it and names it. The one second of quiet stays,
 * in wall time, for what waits on the clock of the world (faces falling asleep at rest, a delay).
 *
 * The scene is reached through four functions: the time, whether it asks for a frame, drawing one, and a short wait.
 */
object RestSettle {
    /** At most this many frames are drawn to settle: ten seconds of the studio's time at sixty a second. */
    const val MAX_FRAMES = 600

    /** The wall time without a frame asked for that ends a settle. */
    const val QUIET_NANOS = 1_000_000_000L

    // The face also uses a wall clock. On a fast renderer 600 simulated frames can elapse
    // before its three-second transition finishes. Give that clock time during warm-up
    // only. The measurement below still draws every request without pacing.
    private const val SETTLE_FRAME_NANOS = 6_000_000L

    /** A settle: the frames it drew, and whether it stopped at [MAX_FRAMES] with the scene still asking. */
    data class Settled(val frames: Int, val bounded: Boolean)

    /** Draws while the scene asks, until [quietNanos] of wall time pass with nothing asked for, or [maxFrames] frames. */
    suspend fun settle(
        nanos: () -> Long,
        asks: () -> Boolean,
        frame: () -> Unit,
        idle: suspend () -> Unit,
        maxFrames: Int = MAX_FRAMES,
        quietNanos: Long = QUIET_NANOS,
    ): Settled {
        var frames = 0
        var quietSince = nanos()
        val started = quietSince
        while (nanos() - quietSince < quietNanos) {
            if (asks()) {
                if (frames >= maxFrames) return Settled(frames, bounded = true)
                frame()
                frames++
                while (nanos() - started < frames * SETTLE_FRAME_NANOS) idle()
                quietSince = nanos()
            } else {
                idle()
            }
        }
        return Settled(frames, bounded = false)
    }

    /** The frames the scene asks for in [windowNanos] of wall time, each drawn as a window would draw it. */
    suspend fun count(
        nanos: () -> Long,
        asks: () -> Boolean,
        frame: () -> Unit,
        idle: suspend () -> Unit,
        windowNanos: Long,
    ): Int {
        var frames = 0
        val until = nanos() + windowNanos
        while (nanos() < until) {
            if (asks()) {
                frame()
                frames++
            } else {
                idle()
            }
        }
        return frames
    }
}
