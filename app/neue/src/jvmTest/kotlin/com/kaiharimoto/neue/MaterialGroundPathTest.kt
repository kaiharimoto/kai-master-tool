package com.kaiharimoto.neue

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.mastertool.core.look.material.MaterialTile
import com.kaiharimoto.neue.theme.MaterialGround
import com.kaiharimoto.neue.theme.MaterialGroundState
import org.jetbrains.skia.Bitmap
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Material's ground as the app draws it (`docs/neue-ui/MATERIAL.md` §4.3–§4.4), through the composable itself: the shader
 * path — its uniforms set by size, its three images, the hash window's margin — and the CPU path draw the port's own first
 * step. Skia runs the shader in software here, as a GPU would in 32-bit floats, so the shader is held to the parity test's
 * bar (`MaterialShaderParityTest`) and the CPU path to every pixel.
 */
class MaterialGroundPathTest {
    @Test
    fun theShaderPathDrawsThePortsFirstStep() = check(shader = true)

    @Test
    fun theCpuPathDrawsThePortsFirstStepExactly() = check(shader = false)

    private fun check(shader: Boolean) {
        val w = 480
        val h = 320
        val k = 2f
        val state = MaterialGroundState()
        val scene = ImageComposeScene(w, h, Density(k)) {
            MaterialGround(state, MaterialSettings.KAI, motion = false, modifier = Modifier.fillMaxSize(), shaderAllowed = shader)
        }
        try {
            val want = if (shader) "shader" else "cpu"
            val reference = MaterialTile(w / k.toDouble(), h / k.toDouble(), k.toDouble(), w, h, MaterialSettings.KAI)
            reference.step(0.0, 0.0)
            var t = 0L
            var best = Triple(0L, 1L, 255)
            val until = System.nanoTime() + 20_000_000_000L
            // The worker steps off the frame thread: render until its step is on screen (the picture is the port's), or time runs out.
            while (System.nanoTime() < until) {
                val image = scene.render(t)
                t += 16_000_000
                if (state.path == want) {
                    best = compare(Bitmap.makeFromImage(image), reference, w, h)
                    if (best.first == best.second) break
                    if (shader && best.first * 10_000 >= best.second * 9_995 && best.third <= 12) break
                }
                Thread.sleep(20)
            }
            assertEquals(want, state.path, "the ground took the other path")
            val (same, all, far) = best
            println("MATERIAL GROUND ${want.uppercase()}: ${"%.4f".format(same * 100.0 / all)} % identical, at most $far of 255 apart")
            if (shader) {
                assertTrue(same * 10_000 >= all * 9_995, "the shader path: ${same * 100.0 / all} % identical, under 99.95 %")
                assertTrue(far <= 12, "the shader path: a pixel $far of 255 apart, over 12")
            } else {
                assertEquals(all, same, "the CPU path: ${all - same} pixels not the port's (at most $far apart)")
            }
        } finally {
            scene.close()
        }
    }

    /** The window's pixels against the reference tile, each tile pixel [MaterialTile.pp] device pixels square. */
    private fun compare(shown: Bitmap, reference: MaterialTile, w: Int, h: Int): Triple<Long, Long, Int> {
        val pp = reference.pp
        var same = 0L
        var far = 0
        for (y in 0 until h) for (x in 0 until w) {
            val v = reference.tile[(y / pp) * reference.cols + x / pp]
            val c = shown.getColor(x, y)
            val d = maxOf(
                kotlin.math.abs(((c ushr 16) and 255) - (v and 255)),
                kotlin.math.abs(((c ushr 8) and 255) - ((v ushr 8) and 255)),
                kotlin.math.abs((c and 255) - ((v ushr 16) and 255)),
            )
            if (d == 0) same++ else far = maxOf(far, d)
        }
        return Triple(same, (w * h).toLong(), far)
    }
}
