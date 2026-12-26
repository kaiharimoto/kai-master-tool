package com.kaiharimoto.mastertool.core.layout

import com.kaiharimoto.mastertool.core.prefs.WindowBounds
import kotlin.math.max
import kotlin.math.min

/**
 * Where a window opens. Again where it was left, if it may (B107): the screen it stood on may have been taken away since,
 * and a window opened there is one nobody can reach. The first time, as large as usual where the screen has the room, and
 * over all of a smaller one (B569). The Rust app asks the same (`neue-app/src/place.rs`).
 */
object WindowPlace {
    /** A screen there is: its corner among all the screens and its size, in the window's own units. */
    data class Screen(val x: Float, val y: Float, val width: Float, val height: Float)

    /** How much of a window's bar has to stand on a screen for it to be taken hold of: across, and down. */
    private const val HOLD_ACROSS = 96f
    private const val HOLD_DOWN = 24f

    /** How far a window may reach past its screen with nothing of it lost: its frame, which the system counts to it. */
    private const val EDGE = 16f

    /** The size a window opens at the first time, and the least one is made. */
    private const val USUAL_WIDTH = 1440f
    private const val USUAL_HEIGHT = 900f
    private const val LEAST_WIDTH = 1024f
    private const val LEAST_HEIGHT = 680f

    /** What of a screen's height is the system's own: its bar and the window's. */
    private const val BARS = 80f

    /** How a window opens the first time: its size, and whether over all of its screen, where the size waits for it to be made smaller. */
    data class Opening(val width: Float, val height: Float, val maximised: Boolean)

    /** The opening on [screen], the system's first; one that the system does not name is taken to have the room. */
    fun opening(screen: Screen?): Opening {
        if (screen == null || (screen.width >= USUAL_WIDTH && screen.height - BARS >= USUAL_HEIGHT)) return Opening(USUAL_WIDTH, USUAL_HEIGHT, maximised = false)
        val (width, height) = least(screen)
        return Opening(width, height, maximised = true)
    }

    /** The least a window is made on [screen], its width and its height: never more than it has room for. */
    fun least(screen: Screen?): Pair<Float, Float> =
        if (screen == null) LEAST_WIDTH to LEAST_HEIGHT else min(LEAST_WIDTH, screen.width) to min(LEAST_HEIGHT, screen.height - BARS)

    /** The least a window is made where it may be moved from one of [screens] to another: what the smallest has room for. */
    fun least(screens: List<Screen>): Pair<Float, Float> =
        screens.map(::least).fold(LEAST_WIDTH to LEAST_HEIGHT) { (w, h), (width, height) -> min(w, width) to min(h, height) }

    /**
     * The size a window left at [kept] opens at: its own, but where its screen is gone no larger than the [first] has room for.
     * In the middle of a smaller screen, a larger one has its bar above the edge, where nobody can take hold of it.
     */
    fun again(kept: WindowBounds, screens: List<Screen>, first: Screen?): Pair<Float, Float> =
        if (first == null || reachable(kept, screens)) kept.width to kept.height
        else min(kept.width, first.width) to min(kept.height, first.height - BARS)

    /**
     * A window left at [kept] as it is, or over all of its screen where that has not the room for it and it hangs off: an app
     * that made every window as large as usual left it so (B569). One that fits hangs where somebody put it, and stays.
     */
    fun whole(kept: WindowBounds, screens: List<Screen>): WindowBounds {
        val own = screens.filter { held(kept, it) }.maxByOrNull { max(0f, shared(kept.x, kept.width, it.x, it.width)) * max(0f, shared(kept.y, kept.height, it.y, it.height)) } ?: return kept
        val right = kept.x + kept.width
        val bottom = kept.y + kept.height

        /** Whether some of the box is on none of the screens. */
        fun lost(x: Float, y: Float, toX: Float, toY: Float): Boolean {
            val seen = screens.sumOf { max(0f, shared(x, toX - x, it.x, it.width)).toDouble() * max(0f, shared(y, toY - y, it.y, it.height)) }
            return seen < (toX - x).toDouble() * (toY - y) * 0.999
        }
        val across = kept.width >= own.width && lost(kept.x + EDGE, max(kept.y, own.y), right - EDGE, min(bottom, own.y + own.height))
        val down = kept.height >= own.height - BARS && lost(max(kept.x, own.x), kept.y + EDGE, min(right, own.x + own.width), bottom - EDGE)
        if (!across && !down) return kept
        val (width, height) = least(own)
        return WindowBounds(own.x + (own.width - width) / 2, own.y + (own.height - BARS - height) / 2, width, height, maximised = true)
    }

    private fun shared(from: Float, long: Float, corner: Float, size: Float) = min(from + long, corner + size) - max(from, corner)

    private fun held(kept: WindowBounds, on: Screen) =
        shared(kept.x, kept.width, on.x, on.width) >= HOLD_ACROSS && shared(kept.y, HOLD_DOWN, on.y, on.height) >= HOLD_DOWN / 2

    /** Whether a window left at [kept] can be taken hold of on one of [screens]; one that names none is taken at its word. */
    fun reachable(kept: WindowBounds, screens: List<Screen>): Boolean =
        kept.x.isFinite() && kept.y.isFinite() && (screens.isEmpty() || screens.any { held(kept, it) })
}
