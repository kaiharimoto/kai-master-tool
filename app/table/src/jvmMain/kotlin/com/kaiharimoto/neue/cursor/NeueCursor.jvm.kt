package com.kaiharimoto.neue.cursor

import androidx.compose.ui.input.pointer.PointerIcon
import com.kaiharimoto.mastertool.core.input.TriangleCursor
import com.kaiharimoto.mastertool.core.input.TriangleCursor.Pointer
import java.awt.AlphaComposite
import java.awt.BasicStroke
import java.awt.Color
import java.awt.GraphicsEnvironment
import java.awt.Point
import java.awt.RenderingHints
import java.awt.Toolkit
import java.awt.geom.Path2D
import java.awt.image.BufferedImage
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min

// A one-pixel transparent image. Where the toolkit cannot make one (headless, as
// the studio runs), the normal arrow.
internal actual fun blankPointerIcon(): PointerIcon = runCatching {
    val image = BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB)
    PointerIcon(Toolkit.getDefaultToolkit().createCustomCursor(image, Point(0, 0), "neue-ui-hidden"))
}.getOrDefault(PointerIcon.Default)

/**
 * The triangle as the desk's own pointer (`docs/neue-ui/CURSOR.md`): one AWT custom cursor per state, drawn with Java2D
 * at the screen's scale into the size the toolkit says it shows best. Linux's toolkit shows a custom cursor in two colours
 * with a one-bit mask (X11's pixmap cursors), so there it is drawn without anti-aliasing — paper and ink are its only two
 * colours anyway — and "half strength" is a dither; Windows and macOS take the alpha as drawn.
 */
internal actual object CursorImages {
    private val toolkit: Toolkit? by lazy {
        runCatching { if (GraphicsEnvironment.isHeadless()) null else Toolkit.getDefaultToolkit() }.getOrNull()
    }

    /** The main screen's scale (2 on a Retina display, 1.5 at 150 % on Windows). */
    private val scale: Double by lazy {
        runCatching {
            GraphicsEnvironment.getLocalGraphicsEnvironment().defaultScreenDevice.defaultConfiguration.defaultTransform.scaleX
        }.getOrDefault(1.0).coerceIn(1.0, 4.0)
    }

    private val oneBit: Boolean by lazy { System.getProperty("os.name").orEmpty().lowercase().let { "linux" in it || "bsd" in it } }

    actual val available: Boolean by lazy {
        val t = toolkit ?: return@lazy false
        runCatching { t.getBestCursorSize(32, 32) }.getOrNull()?.let { it.width > 0 && it.height > 0 } == true &&
            System.getProperty("neue.cursor") != "drawn"
    }

    private val made = HashMap<Pointer, PointerIcon?>()

    actual fun icon(pointer: Pointer): PointerIcon? {
        if (!available) return null
        return made.getOrPut(pointer) { runCatching { make(pointer) }.getOrNull() }
    }

    private fun make(pointer: Pointer): PointerIcon? {
        val t = toolkit ?: return null
        if (pointer == Pointer.SYSTEM) return PointerIcon.Default
        if (pointer == Pointer.HIDDEN) return NeueCursor.BLANK
        // The drawing's extent in dp, and where its hotspot is.
        val (wDp, hDp, hot) = when (pointer) {
            Pointer.CARET -> Triple(TriangleCursor.CARET_CAP + 2f, TriangleCursor.CARET_H + TriangleCursor.CARET_CAP * 2 + 2f, (TriangleCursor.CARET_CAP + 2f) / 2f to (TriangleCursor.CARET_H / 2f + TriangleCursor.CARET_CAP + 1f))
            Pointer.RESIZE_H -> Triple(TriangleCursor.WIDTH * 2.6f, TriangleCursor.WIDTH + 2f, TriangleCursor.WIDTH * 1.3f to (TriangleCursor.WIDTH / 2f + 1f))
            Pointer.RESIZE_V -> Triple(TriangleCursor.WIDTH + 2f, TriangleCursor.WIDTH * 2.6f, (TriangleCursor.WIDTH / 2f + 1f) to TriangleCursor.WIDTH * 1.3f)
            else -> Triple(TriangleCursor.WIDTH + 2f, TriangleCursor.HEIGHT + 3f, 1f to 1f)
        }
        val wantW = ceil(wDp * scale).toInt()
        val wantH = ceil(hDp * scale).toInt()
        val best = t.getBestCursorSize(max(wantW, wantH), max(wantW, wantH))
        if (best.width <= 0 || best.height <= 0) return null
        // Too big for the toolkit's cursor (a fixed 32 on some systems at high scales): drawn smaller, never cropped.
        val fit = min(1.0, min(best.width.toDouble() / wantW, best.height.toDouble() / wantH))
        val k = scale * fit
        val image = BufferedImage(best.width, best.height, BufferedImage.TYPE_INT_ARGB)
        val g = image.createGraphics()
        try {
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, if (oneBit) RenderingHints.VALUE_ANTIALIAS_OFF else RenderingHints.VALUE_ANTIALIAS_ON)
            g.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE)
            g.translate(hot.first * k, hot.second * k)
            g.scale(k, k)
            val paper = Color.WHITE
            val ink = Color.BLACK
            val edge = BasicStroke(TriangleCursor.EDGE)
            fun shape(points: FloatArray) = Path2D.Float().apply {
                moveTo(points[0], points[1])
                var i = 2
                while (i < points.size) { lineTo(points[i], points[i + 1]); i += 2 }
                closePath()
            }
            when (pointer) {
                Pointer.CARET -> {
                    val h = TriangleCursor.CARET_H
                    val c = TriangleCursor.CARET_CAP
                    g.color = paper
                    g.fill(java.awt.geom.Rectangle2D.Float(-1f, -h / 2f - c - 1f, 2f, h + c + 2f))
                    g.color = ink
                    g.fill(java.awt.geom.Rectangle2D.Float(-0.5f, -h / 2f, 1f, h))
                    g.fill(shape(floatArrayOf(0f, -h / 2f - c, c / 2f, -h / 2f, -c / 2f, -h / 2f)))
                }
                Pointer.RESIZE_H, Pointer.RESIZE_V -> {
                    val half = TriangleCursor.WIDTH / 2f
                    for (dir in listOf(-1f, 1f)) {
                        val p = if (pointer == Pointer.RESIZE_H) {
                            shape(floatArrayOf(dir * (2f + half * 1.4f), 0f, dir * 2f, -half, dir * 2f, half))
                        } else {
                            shape(floatArrayOf(0f, dir * (2f + half * 1.4f), -half, dir * 2f, half, dir * 2f))
                        }
                        g.color = paper; g.fill(p)
                        g.color = ink; g.stroke = edge; g.draw(p)
                    }
                }
                else -> {
                    val p = shape(TriangleCursor.triangle())
                    when (pointer) {
                        Pointer.HOLLOW -> {
                            g.color = ink; g.stroke = BasicStroke(TriangleCursor.HOLLOW); g.draw(p)
                        }
                        Pointer.HALF -> if (oneBit) {
                            // Two colours and a one-bit mask: half strength is every other pixel.
                            g.color = paper; g.fill(p)
                            g.color = ink; g.stroke = edge; g.draw(p)
                            g.dispose()
                            dither(image)
                            return PointerIcon(t.createCustomCursor(image, Point((hot.first * k).toInt(), (hot.second * k).toInt()), "neue-ui-${pointer.name.lowercase()}"))
                        } else {
                            g.composite = AlphaComposite.getInstance(AlphaComposite.SRC_OVER, 0.5f)
                            g.color = paper; g.fill(p)
                            g.color = ink; g.stroke = edge; g.draw(p)
                        }
                        else -> {
                            g.color = paper; g.fill(p)
                            g.color = ink; g.stroke = edge; g.draw(p)
                        }
                    }
                }
            }
        } finally {
            g.dispose()
        }
        val hotspot = Point((hot.first * k).toInt().coerceIn(0, best.width - 1), (hot.second * k).toInt().coerceIn(0, best.height - 1))
        return PointerIcon(t.createCustomCursor(image, hotspot, "neue-ui-${pointer.name.lowercase()}"))
    }

    /** Every other pixel cleared, in a checker: half strength in two colours and a one-bit mask. */
    private fun dither(image: BufferedImage) {
        for (y in 0 until image.height) for (x in 0 until image.width) {
            if ((x + y) % 2 == 1) image.setRGB(x, y, 0)
        }
    }
}
