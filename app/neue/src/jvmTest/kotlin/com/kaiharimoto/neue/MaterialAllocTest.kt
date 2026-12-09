package com.kaiharimoto.neue

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.theme.MaterialGround
import com.kaiharimoto.neue.theme.MaterialGroundState
import org.jetbrains.skia.Bitmap
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Nothing native is made per step, on either path (`docs/neue-ui/MATERIAL.md` §4.4): the ground's bitmaps are made once for
 * its size — the CPU path's two tiles; the shader path's colour table, two field images and two hash windows — and a
 * second of steps makes none.
 */
class MaterialAllocTest {
    @Test
    fun theCpuPathMakesNoBitmapAStep() = check(shader = false, once = 2)

    @Test
    fun theShaderPathMakesNoBitmapAStep() = check(shader = true, once = 5)

    private fun check(shader: Boolean, once: Int) {
        val (w, h) = 240 to 160
        val state = MaterialGroundState()
        val scene = ImageComposeScene(w, h, Density(1f)) {
            MaterialGround(state, MaterialSettings.KAI, motion = true, modifier = Modifier.fillMaxSize(), shaderAllowed = shader)
        }
        val was = Ambient.alwaysAwake
        Ambient.alwaysAwake = true
        var t = 0L
        fun shot(): IntArray {
            val bitmap = Bitmap.makeFromImage(scene.render(t))
            t += 16_000_000
            return IntArray(w * h) { bitmap.getColor(it % w, it / w) }
        }
        fun after(ms: Long): IntArray {
            val until = System.nanoTime() + ms * 1_000_000
            var last = shot()
            while (System.nanoTime() < until) {
                Thread.sleep(16)
                last = shot()
            }
            return last
        }
        try {
            val first = after(500)
            assertEquals(if (shader) "shader" else "cpu", state.path)
            assertEquals(once, state.bitmapsMade, "the ground's bitmaps for its size")
            val later = after(1_200)
            assertTrue(!first.contentEquals(later), "the ground took no step, so the count proves nothing")
            assertEquals(once, state.bitmapsMade, "a second of steps made bitmaps")
        } finally {
            Ambient.alwaysAwake = was
            scene.close()
        }
    }
}
