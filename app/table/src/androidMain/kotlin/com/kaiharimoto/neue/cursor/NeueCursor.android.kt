package com.kaiharimoto.neue.cursor

import android.content.res.Resources
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import androidx.compose.ui.input.pointer.PointerIcon
import com.kaiharimoto.mastertool.core.input.TriangleCursor
import com.kaiharimoto.mastertool.core.input.TriangleCursor.Pointer
import kotlin.math.ceil

// On a tablet the system's own pointer is the one a mouse sees; hidden, it is the null pointer.
internal actual fun blankPointerIcon(): PointerIcon = runCatching { PointerIcon(android.view.PointerIcon.TYPE_NULL) }.getOrDefault(PointerIcon.Default)

/**
 * The triangle as Android's own pointer for a mouse (`docs/neue-ui/CURSOR.md`): a bitmap at the display's density per
 * state, through the framework's `PointerIcon.create` (API 24; the APK's least is 26). A finger has no pointer; the caption
 * is the desk's, so on a tablet a mouse sees the triangle and the states it can know without the cursor's hover (solid,
 * and hollow while pressed is the system's own business there).
 */
internal actual object CursorImages {
    actual val available: Boolean = true

    private val made = HashMap<Pointer, PointerIcon?>()

    actual fun icon(pointer: Pointer): PointerIcon? = made.getOrPut(pointer) { runCatching { make(pointer) }.getOrNull() }

    private fun make(pointer: Pointer): PointerIcon? {
        if (pointer == Pointer.SYSTEM) return PointerIcon.Default
        if (pointer == Pointer.HIDDEN) return blankPointerIcon()
        val k = Resources.getSystem().displayMetrics.density.coerceIn(1f, 4f)
        val w = ceil((TriangleCursor.WIDTH * 2.6f + 4f) * k).toInt()
        val h = ceil((TriangleCursor.HEIGHT + TriangleCursor.CARET_H + 4f) * k).toInt()
        val bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL; color = android.graphics.Color.WHITE }
        val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = TriangleCursor.EDGE; color = android.graphics.Color.BLACK }
        fun shape(points: FloatArray) = Path().apply {
            moveTo(points[0], points[1])
            var i = 2
            while (i < points.size) { lineTo(points[i], points[i + 1]); i += 2 }
            close()
        }
        val hot: Pair<Float, Float>
        canvas.scale(k, k)
        when (pointer) {
            Pointer.CARET -> {
                hot = (TriangleCursor.CARET_CAP / 2f + 1f) to (TriangleCursor.CARET_H / 2f + TriangleCursor.CARET_CAP + 1f)
                canvas.translate(hot.first, hot.second)
                val ch = TriangleCursor.CARET_H
                val c = TriangleCursor.CARET_CAP
                val ink = Paint(fill).apply { color = android.graphics.Color.BLACK }
                canvas.drawRect(-0.5f, -ch / 2f, 0.5f, ch / 2f, ink)
                canvas.drawPath(shape(floatArrayOf(0f, -ch / 2f - c, c / 2f, -ch / 2f, -c / 2f, -ch / 2f)), ink)
            }
            Pointer.RESIZE_H, Pointer.RESIZE_V -> {
                val half = TriangleCursor.WIDTH / 2f
                hot = (TriangleCursor.WIDTH * 1.3f + 1f) to (TriangleCursor.WIDTH * 1.3f + 1f)
                canvas.translate(hot.first, hot.second)
                for (dir in listOf(-1f, 1f)) {
                    val p = if (pointer == Pointer.RESIZE_H) {
                        shape(floatArrayOf(dir * (2f + half * 1.4f), 0f, dir * 2f, -half, dir * 2f, half))
                    } else {
                        shape(floatArrayOf(0f, dir * (2f + half * 1.4f), -half, dir * 2f, half, dir * 2f))
                    }
                    canvas.drawPath(p, fill)
                    canvas.drawPath(p, edge)
                }
            }
            else -> {
                hot = 1f to 1f
                canvas.translate(hot.first, hot.second)
                val p = shape(TriangleCursor.triangle())
                when (pointer) {
                    Pointer.HOLLOW -> canvas.drawPath(p, Paint(edge).apply { strokeWidth = TriangleCursor.HOLLOW })
                    Pointer.HALF -> {
                        canvas.drawPath(p, Paint(fill).apply { alpha = 128 })
                        canvas.drawPath(p, Paint(edge).apply { alpha = 128 })
                    }
                    else -> {
                        canvas.drawPath(p, fill)
                        canvas.drawPath(p, edge)
                    }
                }
            }
        }
        return PointerIcon(android.view.PointerIcon.create(bitmap, hot.first * k, hot.second * k))
    }
}
