package com.kaiharimoto.neue

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.theme.GroundRest
import com.kaiharimoto.neue.theme.MaterialGround
import com.kaiharimoto.neue.theme.MaterialGroundState
import org.jetbrains.skia.Bitmap
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Rung four on the CPU path (`docs/neue-ui/MATERIAL.md` §4.4), through the composable: while it moves the tile is at twice
 * kai's pixel (every 2 × 2 block of the window one colour), and when the ground comes to rest — here, a yield — kai's own
 * pixel is drawn at that moment before it holds (blocks no longer whole). The ladder is made to see steps as dear and to
 * hold a rung for no time, so it reaches rung four in a couple of seconds.
 */
class MaterialRungFourTest {
    @Test
    fun rungFourMovesAtTwiceKaisPixelAndRestsAtKais() {
        val (w, h) = 320 to 200
        val state = MaterialGroundState(costScale = 1_000.0, ladderHoldNs = 0)
        val scene = ImageComposeScene(w, h, Density(1f)) {
            MaterialGround(state, MaterialSettings.KAI, motion = true, modifier = Modifier.fillMaxSize(), shaderAllowed = false)
        }
        val was = Ambient.alwaysAwake
        Ambient.alwaysAwake = true
        var t = 0L
        fun shot(): IntArray {
            val bitmap = Bitmap.makeFromImage(scene.render(t))
            t += 16_000_000
            return IntArray(w * h) { bitmap.getColor(it % w, it / w) }
        }
        /** The share of 2 × 2 blocks that are not one colour. */
        fun broken(px: IntArray): Double {
            var n = 0
            var all = 0
            for (y in 0 until h - 1 step 2) for (x in 0 until w - 1 step 2) {
                val c = px[y * w + x]
                all++
                if (px[y * w + x + 1] != c || px[(y + 1) * w + x] != c || px[(y + 1) * w + x + 1] != c) n++
            }
            return n.toDouble() / all
        }
        fun until(seconds: Int, done: (IntArray) -> Boolean): IntArray {
            val end = System.nanoTime() + seconds * 1_000_000_000L
            var px = shot()
            while (!done(px) && System.nanoTime() < end) {
                Thread.sleep(16)
                px = shot()
            }
            return px
        }
        try {
            val first = until(5) { state.path == "cpu" && state.bitmapsMade > 0 && it.distinct().size > 8 }
            println("RUNG FOUR: kai's pixel breaks ${broken(first)} of 2 × 2 blocks at the start")
            assertTrue(broken(first) > 0.2, "kai's pixel at the start should break most 2 × 2 blocks (${broken(first)})")
            until(15) { state.rung == 4 }
            assertEquals(4, state.rung, "the ladder never reached rung four")
            val coarse = until(5) { broken(it) == 0.0 }
            assertEquals(0.0, broken(coarse), "on rung four, moving, every 2 × 2 block should be one colour")
            GroundRest.hold(GroundRest.Why.CARRY)
            val rest = until(5) { broken(it) > 0.2 }
            assertTrue(broken(rest) > 0.2, "resting on rung four, kai's pixel was not drawn (${broken(rest)} of blocks broken)")
            assertEquals(4, state.rung, "the rung is kept through the rest")
        } finally {
            GroundRest.set(GroundRest.Why.CARRY, false)
            Ambient.alwaysAwake = was
            scene.close()
        }
    }
}
