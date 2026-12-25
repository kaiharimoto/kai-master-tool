package com.kaiharimoto.mastertool.core.layout

import com.kaiharimoto.mastertool.core.prefs.WindowBounds
import kotlin.math.max
import kotlin.math.min

/**
 * Whether a window may open again where it was left (B107). The screen it stood on may have been taken away since, and a
 * window opened there is one nobody can reach. The Rust app asks the same (`neue-app/src/place.rs`).
 */
object WindowPlace {
    /** A screen there is: its corner among all the screens and its size, in the window's own units. */
    data class Screen(val x: Float, val y: Float, val width: Float, val height: Float)

    /** How much of a window's bar has to stand on a screen for it to be taken hold of: across, and down. */
    private const val HOLD_ACROSS = 96f
    private const val HOLD_DOWN = 24f

    /** Whether a window left at [kept] can be taken hold of on one of [screens]; one that names none is taken at its word. */
    fun reachable(kept: WindowBounds, screens: List<Screen>): Boolean {
        if (!kept.x.isFinite() || !kept.y.isFinite()) return false
        fun shared(from: Float, long: Float, corner: Float, size: Float) = min(from + long, corner + size) - max(from, corner)
        return screens.isEmpty() || screens.any { s ->
            shared(kept.x, kept.width, s.x, s.width) >= HOLD_ACROSS && shared(kept.y, HOLD_DOWN, s.y, s.height) >= HOLD_DOWN / 2
        }
    }
}
