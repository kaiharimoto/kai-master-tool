package com.kaiharimoto.neue.ai.chessy

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asSkiaBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import org.jetbrains.skia.BlendMode
import org.jetbrains.skia.FilterMipmap
import org.jetbrains.skia.FilterMode
import org.jetbrains.skia.FilterTileMode
import org.jetbrains.skia.Image
import org.jetbrains.skia.MipmapMode
import org.jetbrains.skia.Paint
import org.jetbrains.skia.VertexMode
import java.util.WeakHashMap

internal actual fun DrawScope.drawMesh(
    image: ImageBitmap,
    positions: FloatArray,
    texs: FloatArray,
    colors: IntArray,
    indices: ShortArray,
    vertexCount: Int,
    alpha: Float,
) {
    val paint = MeshPaints.paint(image)
    paint.setAlphaf(alpha.coerceIn(0f, 1f))
    // Never with an index array (docs/PERFORMANCE.md §1): Skiko before 0.150 takes the indices with
    // GetShortArrayElements and never releases them, so every indexed draw leaked two bytes an index of native memory,
    // hundreds of kilobytes a step of her face. The same triangles as a plain list draw the same pixels.
    val flat = MeshFlat.of(positions, texs, colors, indices)
    drawIntoCanvas { it.nativeCanvas.drawVertices(VertexMode.TRIANGLES, flat.positions, flat.colors, flat.texs, null, BlendMode.MODULATE, paint) }
}

/**
 * A mesh's triangles as a plain list: each index's vertex written out in turn. Kept per mesh (by its index array, which a
 * mesh keeps for life), so a step of her face writes into the same three arrays and allocates nothing.
 */
internal class MeshFlat(val positions: FloatArray, val texs: FloatArray, val colors: IntArray) {
    companion object {
        private val kept = WeakHashMap<ShortArray, MeshFlat>()

        fun of(positions: FloatArray, texs: FloatArray, colors: IntArray, indices: ShortArray): MeshFlat {
            val n = indices.size
            val flat = synchronized(kept) {
                kept[indices]?.takeIf { it.colors.size == n } ?: MeshFlat(FloatArray(n * 2), FloatArray(n * 2), IntArray(n)).also { kept[indices] = it }
            }
            for (k in 0 until n) {
                val v = indices[k].toInt() and 0xFFFF
                flat.positions[2 * k] = positions[2 * v]
                flat.positions[2 * k + 1] = positions[2 * v + 1]
                flat.texs[2 * k] = texs[2 * v]
                flat.texs[2 * k + 1] = texs[2 * v + 1]
                flat.colors[k] = colors[v]
            }
            return flat
        }
    }
}

/** A picture's paint, its shader made once: the same picture drawn every frame needs no new native objects. */
private object MeshPaints {
    private val paints = WeakHashMap<ImageBitmap, Paint>()
    // mipmapped: she is drawn far smaller than her pictures (the bar), and plain linear sampling would shimmer
    private val sampling = FilterMipmap(FilterMode.LINEAR, MipmapMode.LINEAR)

    fun paint(image: ImageBitmap): Paint = synchronized(paints) {
        paints.getOrPut(image) {
            Paint().apply {
                isAntiAlias = true
                shader = Image.makeFromBitmap(image.asSkiaBitmap()).makeShader(FilterTileMode.CLAMP, FilterTileMode.CLAMP, sampling, null)
            }
        }
    }
}
