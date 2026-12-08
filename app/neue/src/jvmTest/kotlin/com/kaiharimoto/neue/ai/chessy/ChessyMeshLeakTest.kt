package com.kaiharimoto.neue.ai.chessy

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asSkiaBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toComposeImageBitmap
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import org.jetbrains.skia.BlendMode
import org.jetbrains.skia.Image
import org.jetbrains.skia.Paint
import org.jetbrains.skia.Surface
import org.jetbrains.skia.VertexMode
import java.io.File
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertTrue

/**
 * Chessy's mesh is drawn without an index array (`docs/PERFORMANCE.md` §1). Skiko before 0.150 leaks every index array
 * passed to `drawVertices` (`Canvas.cc`: GetShortArrayElements with no Release), two bytes an index, every step of her
 * face, for as long as she is on screen.
 *
 * Two things are held here:
 * 1. **The same pixels.** The plain triangle list draws exactly what the indexed mesh drew.
 * 2. **No leak.** Thousands of `drawMesh` calls grow the process's anonymous memory by far less than the indexed call
 *    leaks. The indexed call is measured beside it, so the instrument is shown to see a leak of that size (Linux, where
 *    `/proc/self/status` says it).
 */
class ChessyMeshLeakTest {
    private val nx = 60
    private val ny = 60
    private val w = 240
    private val h = 240

    private class Grid(val positions: FloatArray, val texs: FloatArray, val colors: IntArray, val indices: ShortArray)

    /** A bent grid over the whole picture, shaded, as her rig makes one. */
    private fun grid(): Grid {
        val count = (nx + 1) * (ny + 1)
        val positions = FloatArray(count * 2)
        val texs = FloatArray(count * 2)
        val colors = IntArray(count)
        var v = 0
        for (j in 0..ny) for (i in 0..nx) {
            val u = w * i / nx.toFloat()
            val t = h * j / ny.toFloat()
            texs[v * 2] = u
            texs[v * 2 + 1] = t
            positions[v * 2] = 8f + u * .9f + kotlin.math.sin(t / 17f) * 6f
            positions[v * 2 + 1] = 6f + t * .92f + kotlin.math.cos(u / 23f) * 5f
            val l = 160 + (95 * i / nx)
            colors[v] = (0xFF shl 24) or (l shl 16) or (l shl 8) or l
            v++
        }
        val indices = ShortArray(nx * ny * 6)
        var k = 0
        for (j in 0 until ny) for (i in 0 until nx) {
            val a = j * (nx + 1) + i
            indices[k++] = a.toShort(); indices[k++] = (a + 1).toShort(); indices[k++] = (a + nx + 1).toShort()
            indices[k++] = (a + 1).toShort(); indices[k++] = (a + nx + 2).toShort(); indices[k++] = (a + nx + 1).toShort()
        }
        return Grid(positions, texs, colors, indices)
    }

    /** A picture with something in every pixel: a gradient with a checker over it. */
    private fun picture(): ImageBitmap {
        val s = Surface.makeRasterN32Premul(w, h)
        val p = Paint()
        for (y in 0 until h step 4) for (x in 0 until w step 4) {
            p.color = (0xFF shl 24) or ((x * 255 / w) shl 16) or ((y * 255 / h) shl 8) or (if ((x / 4 + y / 4) % 2 == 0) 200 else 40)
            s.canvas.drawRect(org.jetbrains.skia.Rect.makeXYWH(x.toFloat(), y.toFloat(), 4f, 4f), p)
        }
        return s.makeImageSnapshot().toComposeImageBitmap()
    }

    private fun drawFlat(target: ImageBitmap, image: ImageBitmap, g: Grid) {
        CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, Canvas(target), Size(w.toFloat(), h.toFloat())) {
            drawMesh(image, g.positions, g.texs, g.colors, g.indices, g.colors.size, 1f)
        }
    }

    /** What 1.2.18 drew: the same call with the index array, as Skia's own canvas takes it. */
    private fun drawIndexed(target: ImageBitmap, image: ImageBitmap, g: Grid) {
        val paint = Paint().apply {
            isAntiAlias = true
            shader = Image.makeFromBitmap(image.asSkiaBitmap()).makeShader(
                org.jetbrains.skia.FilterTileMode.CLAMP, org.jetbrains.skia.FilterTileMode.CLAMP,
                org.jetbrains.skia.FilterMipmap(org.jetbrains.skia.FilterMode.LINEAR, org.jetbrains.skia.MipmapMode.LINEAR), null,
            )
        }
        Canvas(target).nativeCanvas.drawVertices(VertexMode.TRIANGLES, g.positions, g.colors, g.texs, g.indices, BlendMode.MODULATE, paint)
    }

    private fun pixels(b: ImageBitmap): IntArray = IntArray(w * h).also { b.readPixels(it) }

    @Test
    fun thePlainListDrawsTheSamePixels() {
        val image = picture()
        val g = grid()
        val indexed = ImageBitmap(w, h).also { drawIndexed(it, image, g) }
        val flat = ImageBitmap(w, h).also { drawFlat(it, image, g) }
        val a = pixels(indexed)
        assertTrue(a.count { it != 0 } > w * h / 2, "the mesh drew over most of the picture")
        assertContentEquals(a, pixels(flat))
    }

    @Test
    fun drawingTheMeshLeaksNothing() {
        val status = File("/proc/self/status")
        if (!status.isFile) return // Linux only: elsewhere there is no cheap reading of anonymous memory
        // Anonymous memory outside the Java heap: the heap is anonymous memory too, and grows and shrinks by tens of megabytes
        // as the collector likes (a run on CI saw the plain call "grow" past the bound, one here saw it shrink by 32 MB); the
        // leak is native.
        fun anonKb(): Long =
            status.readLines().first { it.startsWith("RssAnon:") }.filter { it.isDigit() }.toLong() - Runtime.getRuntime().totalMemory() / 1024
        val image = picture()
        val g = grid()
        val target = ImageBitmap(w, h)
        val calls = 2_000
        // A step of her face: two bytes an index leaked by the indexed call, here 21,600 indices, 43 KB a call.
        val leakPerCallKb = g.indices.size * 2 / 1024.0
        repeat(50) { drawFlat(target, image, g); drawIndexed(target, image, g) } // warm: buffers made, the JIT settled
        System.gc()

        val before = anonKb()
        repeat(calls) { drawFlat(target, image, g) }
        System.gc()
        val flatGrewKb = anonKb() - before

        val before2 = anonKb()
        repeat(calls) { drawIndexed(target, image, g) }
        System.gc()
        val indexedGrewKb = anonKb() - before2

        val expected = (calls * leakPerCallKb).toLong()
        println("MESH LEAK: $calls calls; drawMesh grew ${flatGrewKb} KB, the indexed call grew ${indexedGrewKb} KB (a leak of 2 bytes an index is $expected KB)")
        assertTrue(indexedGrewKb > expected / 2, "the instrument sees the indexed call's leak ($indexedGrewKb KB of $expected KB)")
        assertTrue(flatGrewKb < expected / 10, "drawMesh leaks: $flatGrewKb KB over $calls calls (the indexed call: $indexedGrewKb KB)")
    }
}
