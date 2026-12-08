package com.kaiharimoto.mastertool.core.present.record

import kotlin.math.floor

/**
 * How the emulator walk judges the pictures a take kept (NeueSmokeTest's take, 2026-12-08). The synthetic camera's pictures
 * are made and encoded on the CPU, so on an emulator their rate is a reading of how busy the device is: the same build read
 * 2.5 to 15 a second on CI, the low ones when the emulator's own services were starting up. A fixed floor (3 a second) read
 * that as a failure of the app. So the take is held to the camera's own work timed alone on the same device just before it
 * (the baseline: a picture made and encoded as a take encodes it, at the camera's pace), at least [SHARE] of it, and never
 * under [DEAD], which only a camera that stopped reaches.
 *
 * A real regression still fails: a take that keeps under half the pictures the device could make and encode a moment
 * before means the app's own work during a take (the stage, the sound, the file) grew to crowd the camera out, or the
 * camera's slots are being dropped; a camera that stalls fails whatever the device. What no longer fails is a device that
 * was slow for both alike.
 */
object TakeRate {
    /** The share of the baseline a take must keep. */
    const val SHARE = 0.5

    /** Pictures a second under which the camera is taken to have stopped, whatever the baseline. */
    const val DEAD = 1.0

    /** Pictures a second: [count] in [ms]. */
    fun rate(count: Int, ms: Long): Double = count * 1000.0 / ms.coerceAtLeast(1)

    data class Verdict(val ok: Boolean, val words: String)

    /**
     * The take's [take] pictures a second against the camera alone's [baseline], in words either way: rounded to a tenth as the
     * walk's log line rounds them, and to a hundredth where a failing take would read the same as what it needed.
     */
    fun judge(take: Double, baseline: Double): Verdict {
        val need = maxOf(DEAD, baseline * SHARE)
        val ok = take >= need
        val places = if (!ok && said(take, 1) == said(need, 1)) 2 else 1
        val words = "the take kept ${said(take, places)} pictures a second; the camera alone made ${said(baseline, 1)} a second on " +
            "this device just before; a take must keep ${said(need, places)} (half the camera alone, at least ${said(DEAD, 1)})"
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
