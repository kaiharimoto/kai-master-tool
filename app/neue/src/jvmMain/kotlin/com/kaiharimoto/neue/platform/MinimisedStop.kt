package com.kaiharimoto.neue.platform

import org.jetbrains.skiko.SkiaLayer
import java.awt.Component
import java.awt.Container
import java.awt.Window
import java.lang.reflect.Field
import java.util.Collections
import java.util.WeakHashMap
import javax.swing.SwingUtilities

/**
 * A minimised window draws nothing, whatever asks (`docs/PERFORMANCE.md` §2.2c). kai's PC on 1.2.20 drew 63 frames a second
 * minimised all night; nobody can see one of them.
 *
 * Skiko renders a window's [SkiaLayer] only while the layer says it is showing (the Direct3D, Linux OpenGL and software
 * redrawers ask `isShowing()` before each frame), and a minimised window is still "showing" to AWT. So while the window is
 * minimised its layers say they are not; Compose is never asked to draw, its frame clock waits, and everything that is not
 * drawing goes on: Ai's words stream into its state, a crew works, the minute line counts 0 frames. Restored, the layers say
 * what AWT says again and draw once at once, with everything that changed meanwhile.
 *
 * A grab of the window (the operator's desk_screenshot) needs frames: [drawing] lifts the stop for as long as it runs.
 *
 * The flag is Skiko's own cache of `isShowing` (`isShowingCached`, 0.144.6), set by reflection; where it is not there (a
 * Skiko that changed), nothing is stopped and the log says so once. The Mac's Metal redrawer does not ask `isShowing`: there
 * macOS stops a minimised window's display link itself.
 */
object MinimisedStop {
    private val windows: MutableSet<Window> = Collections.newSetFromMap(WeakHashMap())
    @Volatile private var minimised = false
    private var lifts = 0

    private val cached: Field? by lazy {
        runCatching { SkiaLayer::class.java.getDeclaredField("isShowingCached").apply { isAccessible = true } }
            .onFailure { DiagnosticLog.event("the minimised stop is off: this Skiko keeps no isShowingCached (${it.javaClass.simpleName})") }
            .getOrNull()
    }

    /** Whether a minimised window's drawing is stopped now: minimised, and no grab lifting it. */
    val stopped: Boolean get() = minimised && lifts == 0

    /** The window was minimised ([on]) or restored. On the UI thread. */
    fun minimised(window: Window, on: Boolean) {
        if (!SwingUtilities.isEventDispatchThread()) {
            SwingUtilities.invokeLater { minimised(window, on) }
            return
        }
        windows += window
        if (minimised == on) return
        minimised = on
        apply()
    }

    /** [block], with the windows drawing even while minimised: a grab of the window waits on its frames. On the UI thread. */
    suspend fun <T> drawing(block: suspend () -> T): T {
        lifts++
        if (lifts == 1 && minimised) apply()
        try {
            return block()
        } finally {
            lifts--
            if (lifts == 0 && minimised) apply()
        }
    }

    private fun apply() {
        val field = cached ?: return
        val stop = stopped
        for (window in windows.toList()) {
            for (layer in layers(window)) {
                runCatching {
                    if (stop) {
                        field.setBoolean(layer, false)
                    } else {
                        // What AWT says, as Skiko's own check computes it: visible in a window that is showing.
                        field.setBoolean(layer, layer.isVisible && window.isShowing)
                        layer.needRedraw()
                    }
                }
            }
        }
    }

    private fun layers(c: Component): List<SkiaLayer> = when (c) {
        is SkiaLayer -> listOf(c)
        is Container -> c.components.flatMap { layers(it) }
        else -> emptyList()
    }
}
