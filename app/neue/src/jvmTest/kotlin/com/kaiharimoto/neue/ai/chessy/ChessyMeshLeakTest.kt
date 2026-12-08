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
 * 2. **No leak.** Thousands of `drawMesh` calls, and a minute of frames at 240 Hz, grow anonymous memory by far less than
 *    the indexed call leaks, each measured in a process of its own whose Java heap is fixed and touched whole first, so what
 *    grows is native. The indexed call is measured the same way, so the instrument is shown to see a leak of that size
 *    (Linux, where `/proc/self/status` says it).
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

    /** The picture's paint, as the app makes it once (`MeshPaints`). */
    private fun indexedPaint(image: ImageBitmap) = Paint().apply {
        isAntiAlias = true
        shader = Image.makeFromBitmap(image.asSkiaBitmap()).makeShader(
            org.jetbrains.skia.FilterTileMode.CLAMP, org.jetbrains.skia.FilterTileMode.CLAMP,
            org.jetbrains.skia.FilterMipmap(org.jetbrains.skia.FilterMode.LINEAR, org.jetbrains.skia.MipmapMode.LINEAR), null,
        )
    }

    /** What 1.2.18 drew: the same call with the index array, as Skia's own canvas takes it. */
    private fun drawIndexed(target: ImageBitmap, image: ImageBitmap, g: Grid) {
        Canvas(target).nativeCanvas.drawVertices(VertexMode.TRIANGLES, g.positions, g.colors, g.texs, g.indices, BlendMode.MODULATE, indexedPaint(image))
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
        if (!File("/proc/self/status").isFile) return // Linux only: elsewhere there is no cheap reading of anonymous memory
        val g = grid()
        val calls = 2_000
        // A step of her face: two bytes an index leaked by the indexed call, here 21,600 indices, 43 KB a call.
        val expected = (calls * (g.indices.size * 2 / 1024.0)).toLong()
        // Each measure in a process of its own (IMPROVEMENTS #47): its Java heap fixed and touched whole before anything runs,
        // so the heap's pages never come or go and what the process's anonymous memory gains is native. In this process the
        // collector's pages came and went by tens of megabytes, and a run on CI read that as the plain call leaking.
        val indexed = probe("indexed", calls)
        val flat = probe("flat", calls)
        // A minute of her face at 240 Hz, the display kai's PC drives: the leak per frame matters most where frames are most.
        val minute = probe("flat", 240 * 60)
        println("MESH LEAK: drawMesh grew $flat KB over $calls calls and $minute KB over ${240 * 60} (a minute at 240 Hz); the indexed call grew $indexed KB over $calls (a leak of 2 bytes an index is $expected KB)")
        assertTrue(indexed > expected / 2, "the instrument sees the indexed call's leak ($indexed KB of $expected KB)")
        assertTrue(flat < expected / 10, "drawMesh leaks: $flat KB over $calls calls (the indexed call: $indexed KB)")
        assertTrue(minute < expected / 10, "drawMesh leaks: $minute KB over a minute of frames at 240 Hz (the indexed call: $indexed KB over $calls)")
    }

    /** What [calls] calls of [kind] grew a fresh process's anonymous memory by, in KB ([ChessyMeshLeakProbe]). */
    private fun probe(kind: String, calls: Int): Long {
        val java = File(System.getProperty("java.home"), "bin/java").path
        val command = listOf(
            java, "-Xms160m", "-Xmx160m", "-XX:+AlwaysPreTouch", "-XX:+UseSerialGC", "-Djava.awt.headless=true",
            "-cp", System.getProperty("java.class.path"), ChessyMeshLeakProbe::class.java.name, kind, calls.toString(),
        )
        val process = ProcessBuilder(command).redirectErrorStream(true).start()
        val out = process.inputStream.bufferedReader().readText()
        check(process.waitFor() == 0) { "the probe failed: $out" }
        return out.lines().first { it.startsWith("GREW ") }.removePrefix("GREW ").trim().toLong()
    }

    internal companion object {
        /** The grid, picture and two ways of drawing, for the probe's process. */
        fun run(kind: String, calls: Int): Long {
            val t = ChessyMeshLeakTest()
            val image = t.picture()
            val g = t.grid()
            val target = ImageBitmap(t.w, t.h)
            // Drawn as the app draws her: into one canvas, with one paint, so the only native memory a call can leave is the
            // draw's own. A canvas or a shader made for every call is native garbage until the collector's cleaner frees it,
            // which a fixed heap that rarely collects reads as growth.
            val canvas = Canvas(target)
            val scope = CanvasDrawScope()
            val size = Size(t.w.toFloat(), t.h.toFloat())
            val paint = t.indexedPaint(image)
            val draw: () -> Unit = if (kind == "indexed") {
                { canvas.nativeCanvas.drawVertices(VertexMode.TRIANGLES, g.positions, g.colors, g.texs, g.indices, BlendMode.MODULATE, paint) }
            } else {
                { scope.draw(Density(1f), LayoutDirection.Ltr, canvas, size) { drawMesh(image, g.positions, g.texs, g.colors, g.indices, g.colors.size, 1f) } }
            }
            // warm: buffers made, the JIT settled, before the first reading
            repeat(200) { draw() }
            System.gc()
            val before = rssAnonKb()
            repeat(calls) { draw() }
            System.gc()
            return rssAnonKb() - before
        }

        private fun rssAnonKb(): Long = File("/proc/self/status").readLines().first { it.startsWith("RssAnon:") }.filter { it.isDigit() }.toLong()
    }
}

/** One leak measure in a process of its own: `kind` (flat, indexed) and a number of calls; prints `GREW <KB>`. */
object ChessyMeshLeakProbe {
    @JvmStatic
    fun main(args: Array<String>) {
        println("GREW " + ChessyMeshLeakTest.run(args[0], args[1].toInt()))
    }
}
