package com.kaiharimoto.neue.platform

import org.jetbrains.skiko.SkiaLayer
import org.jetbrains.skiko.SkikoRenderDelegate
import java.awt.Component
import java.awt.Container
import java.lang.management.ManagementFactory
import java.util.Collections
import java.util.WeakHashMap

/**
 * The frames the window draws, counted where Skia draws them, and the render API it draws with (`docs/PERFORMANCE.md`
 * §1). It asks for no frame: each window's [SkiaLayer] keeps the delegate Compose gave it, and a wrapper round that
 * delegate counts a frame each time it is called. The minute line and desk_status read [lastMinute] and [api], so a
 * window that draws at rest shows in kai's log.
 */
object WindowFrames {
    private val counted: MutableSet<SkiaLayer> = Collections.newSetFromMap(WeakHashMap())

    // Frames per second for the last sixty seconds: slot i holds second `seconds[i]`'s count.
    private val seconds = LongArray(SLOTS) { -1L }
    private val counts = IntArray(SLOTS)
    @Volatile private var lastLayer: SkiaLayer? = null

    /** Wraps the drawing of every Skia layer inside [root] (a window), once each. Call on the UI thread, once it is shown. */
    fun attach(root: Component) {
        layers(root).forEach { layer ->
            lastLayer = layer
            if (!counted.add(layer)) return@forEach
            val inner = layer.renderDelegate ?: return@forEach
            layer.renderDelegate = SkikoRenderDelegate { canvas, width, height, nanoTime ->
                tick()
                inner.onRender(canvas, width, height, nanoTime)
            }
        }
    }

    @Volatile private var drawn = false

    private fun tick() {
        // The first frame any window draws, in the log with how long the start took (docs/PERFORMANCE.md §2, opening things).
        if (!drawn) {
            drawn = true
            DiagnosticLog.event("first frame drawn, ${sinceStartMs()} ms after the process began, ${DiagnosticLog.sinceStartedMs()} ms after its log")
        }
        val second = System.nanoTime() / 1_000_000_000L
        val i = (second % SLOTS).toInt()
        synchronized(counts) {
            if (seconds[i] != second) {
                seconds[i] = second
                counts[i] = 0
            }
            counts[i]++
        }
    }

    /** Frames drawn in the last sixty seconds, by every window counted. */
    fun lastMinute(): Int {
        val now = System.nanoTime() / 1_000_000_000L
        synchronized(counts) {
            var sum = 0
            for (i in 0 until SLOTS) if (seconds[i] in (now - SLOTS + 1)..now) sum += counts[i]
            return sum
        }
    }

    /** Milliseconds since this process began: the JVM's own start time, which the launcher's process shares. */
    fun sinceStartMs(): Long = System.currentTimeMillis() - ManagementFactory.getRuntimeMXBean().startTime

    /** The render API the last window counted draws with (DIRECT3D, OPENGL, SOFTWARE_FAST…), null before one is. */
    fun api(): String? = runCatching { lastLayer?.renderApi?.name }.getOrNull()

    private fun layers(c: Component): List<SkiaLayer> = when (c) {
        is SkiaLayer -> listOf(c)
        is Container -> c.components.flatMap { layers(it) }
        else -> emptyList()
    }

    private const val SLOTS = 60
}
