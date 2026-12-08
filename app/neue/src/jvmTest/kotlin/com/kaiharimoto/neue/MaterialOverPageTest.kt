package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.mastertool.core.look.material.MaterialTile
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.recede
import com.kaiharimoto.neue.theme.LocalMaterialGround
import com.kaiharimoto.neue.theme.MaterialGround
import com.kaiharimoto.neue.theme.MaterialGroundState
import org.jetbrains.skia.Bitmap
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Material over the page (`docs/neue-ui/MATERIAL.md` §10), through the kit as the app uses it, on a still ground (motion off,
 * so the hold and the recede are drawn by the still ground's own redraw):
 * - a menu's [holdOver]: the layers fade to the flat ground inside its rect, and the ground drawn again there, so the
 *   rect reads as the flat ground with no edge;
 * - a dialog's [recede]: the whole ground recedes and is drawn again over the page, so the window reads as the port's
 *   receded ground.
 * Both paths: the shader (Skia in software here) and the CPU.
 */
class MaterialOverPageTest {
    private val w = 320
    private val h = 200

    @Test
    fun aMenuStandsOnTheFlatGroundWithNoEdgeByTheShader() = held(shader = true)

    @Test
    fun aMenuStandsOnTheFlatGroundWithNoEdgeByTheCpu() = held(shader = false)

    @Test
    fun aDialogRecedesTheWholeGroundByTheShader() = receded(shader = true)

    @Test
    fun aDialogRecedesTheWholeGroundByTheCpu() = receded(shader = false)

    private fun held(shader: Boolean) {
        var open by mutableStateOf(false)
        val state = MaterialGroundState()
        // The menu: 120 × 80 dp at (100, 60), on a window 320 × 200 dp.
        val scene = scene(state, shader) {
            if (open) Box(Modifier.offset(100.dp, 60.dp).size(120.dp, 80.dp).holdOver())
        }
        try {
            fun port(holds: List<MaterialTile.Hold>) = MaterialTile(w.toDouble(), h.toDouble(), 1.0, w, h, MaterialSettings.KAI, holds = holds).also { it.step(0.0, 0.0) }
            val bare = port(emptyList())
            val menu = port(listOf(MaterialTile.Hold(100.0, 60.0, 120.0, 80.0)))
            fun share(px: IntArray, ref: MaterialTile) = (0 until w * h).count { far(px[it], ref.tile[it]) <= TOLERANCE } * 100.0 / (w * h)
            val differ = (0 until w * h).count { bare.tile[it] != menu.tile[it] }
            assertTrue(differ > 2_000, "a held rect changed only $differ pixels of the port's tile, so the hold proves nothing")
            settle(scene, state, shader)
            open = true
            // The whole window, menu and all, is the port's tile with the rect held: the layers faded to the flat ground inside
            // it over 28 dp, and the ground drawn again over the page there with no edge.
            val held = settleUntil(scene) { share(it, menu) >= 99.9 }
            println("MATERIAL HOLD ${if (shader) "SHADER" else "CPU"}: ${share(held, menu)} % of pixels the port's held ground (within $TOLERANCE)")
            assertTrue(share(held, menu) >= 99.9, "with a menu open only ${share(held, menu)} % of pixels are the port's held ground")
            open = false
            val closed = settleUntil(scene) { share(it, bare) >= 99.9 }
            assertTrue(share(closed, bare) >= 99.9, "the menu closed and the ground did not come back (${share(closed, bare)} %)")
        } finally {
            scene.close()
        }
    }

    private fun receded(shader: Boolean) {
        var open by mutableStateOf(false)
        val state = MaterialGroundState()
        val scene = scene(state, shader) {
            if (open) Box(Modifier.fillMaxSize().recede())
        }
        try {
            settle(scene, state, shader)
            open = true
            val reference = MaterialTile(w.toDouble(), h.toDouble(), 1.0, w, h, MaterialSettings.KAI, recede = true).also { it.step(0.0, 0.0) }
            fun same(px: IntArray) = (0 until w * h).count { far(px[it], reference.tile[it]) <= TOLERANCE }
            val after = settleUntil(scene) { same(it) * 10_000L >= w * h * 9_990L }
            val share = same(after) * 100.0 / (w * h)
            println("MATERIAL RECEDE ${if (shader) "SHADER" else "CPU"}: $share % of pixels the port's receded ground (within $TOLERANCE)")
            assertTrue(share >= 99.9, "under a dialog only $share % of pixels are the port's receded ground")
        } finally {
            scene.close()
        }
    }

    private fun scene(state: MaterialGroundState, shader: Boolean, over: @androidx.compose.runtime.Composable () -> Unit) =
        ImageComposeScene(w, h, Density(1f)) {
            CompositionLocalProvider(LocalMaterialGround provides state) {
                Box(Modifier.fillMaxSize()) {
                    MaterialGround(state, MaterialSettings.KAI, motion = false, modifier = Modifier.fillMaxSize(), shaderAllowed = shader)
                    over()
                }
            }
        }

    private var t = 0L

    private fun shot(scene: ImageComposeScene): IntArray {
        val bitmap = Bitmap.makeFromImage(scene.render(t))
        t += 16_000_000
        return IntArray(w * h) { bitmap.getColor(it % w, it / w) }
    }

    /** Renders until the worker has drawn its first step by the path asked for. */
    private fun settle(scene: ImageComposeScene, state: MaterialGroundState, shader: Boolean): IntArray {
        val want = if (shader) "shader" else "cpu"
        return settleUntil(scene) { state.path == want && it.distinct().size > 4 }
    }

    /** Renders until [done] holds of a frame (the worker draws off the frame thread), or ten seconds pass. */
    private fun settleUntil(scene: ImageComposeScene, done: (IntArray) -> Boolean): IntArray {
        val until = System.nanoTime() + 10_000_000_000L
        var px = shot(scene)
        while (!done(px) && System.nanoTime() < until) {
            Thread.sleep(20)
            px = shot(scene)
        }
        return px
    }

    /** A window pixel (ARGB) as the tile's little-endian RGB. */
    private fun rgb(c: Int) = ((c ushr 16) and 255) or (c and 0xff00) or ((c and 255) shl 16)

    private fun far(c: Int, v: Int) = maxOf(
        kotlin.math.abs(((c ushr 16) and 255) - (v and 255)),
        kotlin.math.abs(((c ushr 8) and 255) - ((v ushr 8) and 255)),
        kotlin.math.abs((c and 255) - ((v ushr 16) and 255)),
    )

    private companion object {
        /** Drawn over itself at the veil's alpha, a pixel may round one step; the shader's floats a few more (§4.5). */
        const val TOLERANCE = 2
    }
}
