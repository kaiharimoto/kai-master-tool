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
import kotlin.test.assertContentEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Material's ground yields (`docs/neue-ui/MATERIAL.md` §6): while anything holds [GroundRest] it takes no step and the frame
 * on screen stays, and when the last hold lets go it moves on. Holds are counted by reason, so two lists scrolling at once
 * never let each other's hold go.
 */
class GroundRestTest {
    @Test
    fun holdsAreCountedSoOneEndingNeverLetsAnotherGo() {
        assertFalse(GroundRest.still)
        GroundRest.hold(GroundRest.Why.SCROLL)
        GroundRest.hold(GroundRest.Why.SCROLL)
        GroundRest.let(GroundRest.Why.SCROLL)
        assertTrue(GroundRest.still, "one of two scrolls ended and the ground moved")
        GroundRest.let(GroundRest.Why.SCROLL)
        assertFalse(GroundRest.still)
        GroundRest.let(GroundRest.Why.SCROLL)
        assertFalse(GroundRest.still, "a let with nothing held went below zero")
        GroundRest.set(GroundRest.Why.MEMORY, true)
        GroundRest.set(GroundRest.Why.MEMORY, true)
        assertTrue(GroundRest.holding(GroundRest.Why.MEMORY))
        GroundRest.set(GroundRest.Why.MEMORY, false)
        assertFalse(GroundRest.still, "a switch set twice was let go once and still held")
    }

    @Test
    fun theGroundHoldsItsFrameWhileHeldAndMovesAfter() {
        val state = MaterialGroundState()
        val scene = ImageComposeScene(240, 160, Density(1f)) {
            MaterialGround(state, MaterialSettings.KAI, motion = true, modifier = Modifier.fillMaxSize(), shaderAllowed = false)
        }
        val was = Ambient.alwaysAwake
        Ambient.alwaysAwake = true
        var t = 0L
        fun shot(): IntArray {
            val image = scene.render(t)
            t += 16_000_000
            val bitmap = Bitmap.makeFromImage(image)
            return IntArray(240 * 160) { bitmap.getColor(it % 240, it / 240) }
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
            val first = after(600)
            val moved = after(600)
            assertFalse(first.contentEquals(moved), "the ground never moved, so a hold proves nothing")
            GroundRest.hold(GroundRest.Why.CARRY)
            // A step already computing finishes and is shown (§5): at most one more frame, within a step.
            val held = after(300)
            val stillHeld = after(900)
            assertContentEquals(held, stillHeld, "the ground took a step while held")
            GroundRest.let(GroundRest.Why.CARRY)
            val after = after(600)
            assertFalse(after.contentEquals(stillHeld), "the ground did not move again when the hold let go")
        } finally {
            GroundRest.set(GroundRest.Why.CARRY, false)
            Ambient.alwaysAwake = was
            scene.close()
        }
    }
}
