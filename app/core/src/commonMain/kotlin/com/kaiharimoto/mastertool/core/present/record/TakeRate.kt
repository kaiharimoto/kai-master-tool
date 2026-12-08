package com.kaiharimoto.mastertool.core.present.record

import kotlin.math.floor

/**
 * How the emulator walk judges the pictures a take kept (NeueSmokeTest's take, 2026-12-08): by what an emulator can tell. A
 * camera that runs keeps at least [DEAD] pictures a second and never goes [GAP_MS] between two; the moments rise and none is
 * past the take's end (the walk's own checks). How much of the CPU the app's own work during a take (the stage, the preview,
 * the sound) takes from the camera is not something an emulator can answer: that is a question for kai's PC and the
 * Windows soak.
 *
 * Two rules came before this. A fixed floor of 3 a second read the emulator's busyness as the app's (the tablet kept 2.9 on
 * 2e3106d0, and 13 green walks read 8.1 to 15.1). Then the take was held to half the camera's own work timed alone for two
 * seconds just before it (5e701060), and that baseline proved to be the noise: on the same emulator image it read 7.8 one run
 * and 28.0 the next, while the take kept 12.7 and 12.8 (the tablet: 8.5 and 14.0 alone, 7.8 and 6.98 kept). On a quiet
 * emulator a healthy take keeps about half of it, so the rule failed a healthy build whenever its two seconds landed on a quiet
 * moment (android-smoke 48003494610, `docs/PERFORMANCE.md` §2.2i). The camera alone is still timed and said beside the verdict,
 * never judged.
 */
object TakeRate {
    /** Pictures a second under which the camera is taken to have stopped. */
    const val DEAD = 1.0

    /** The longest a take may go between two pictures it kept, ms: past it the camera stalled. */
    const val GAP_MS = 1_000L

    /** Pictures a second: [count] in [ms]. */
    fun rate(count: Int, ms: Long): Double = count * 1000.0 / ms.coerceAtLeast(1)

    /** The longest wait between two of [stamps] (moments in ms, in order); 0 with fewer than two. */
    fun longestGap(stamps: List<Long>): Long = stamps.zipWithNext { a, b -> b - a }.maxOrNull() ?: 0L

    data class Verdict(val ok: Boolean, val words: String)

    /**
     * The take's kept pictures, their moments [stamps] on a take of [durationMs], with the camera alone's [baseline] (pictures
     * a second, timed just before) said beside and never judged. Numbers rounded to a tenth as the walk's log rounds them, and
     * to a hundredth where a failing rate would read the same as the floor.
     */
    fun judge(stamps: List<Long>, durationMs: Long, baseline: Double): Verdict {
        val rate = rate(stamps.size, durationMs)
        val gap = longestGap(stamps)
        val ok = stamps.size >= 2 && rate >= DEAD && gap <= GAP_MS
        val places = if (rate < DEAD && said(rate, 1) == said(DEAD, 1)) 2 else 1
        val words = "the take kept ${stamps.size} pictures in $durationMs ms, ${said(rate, places)} a second " +
            "(at least ${said(DEAD, places)}), the longest wait between two $gap ms (at most $GAP_MS); the camera alone made " +
            "${said(baseline, 1)} a second on this device just before (said, not judged)"
        return Verdict(ok, words)
    }

    /** [v] rounded half up to [places] decimals (as `%.1f` rounds), always with them written: 3.0, 2.96. */
    internal fun said(v: Double, places: Int): String {
        var scale = 1L
        repeat(places) { scale *= 10 }
        val whole = floor(v * scale + 0.5).toLong()
        val frac = (whole % scale).toString().padStart(places, '0')
        return "${whole / scale}.$frac"
    }
}
