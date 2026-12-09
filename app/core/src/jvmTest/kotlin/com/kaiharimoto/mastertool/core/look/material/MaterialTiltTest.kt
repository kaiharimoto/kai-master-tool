package com.kaiharimoto.mastertool.core.look.material

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals

/**
 * Part on a phone follows the tilt (`docs/neue-ui/MATERIAL.md` §12): [MaterialTile.tilt] is the parallax's target, eased as
 * the pointer's is, so a tilt draws exactly what a pointer at that place across the window draws with nothing under it —
 * and it moves the layers, where no tilt leaves them still.
 */
class MaterialTiltTest {
    private fun run(apply: (MaterialTile) -> Unit): List<String> {
        val g = MaterialTile(320.0, 200.0, 1.0)
        g.step(0.0, 0.0)
        return (1..20).map { i ->
            val now = i * 1000.0 / MaterialTables.STEPS
            apply(g)
            g.ease(1.0 / MaterialTables.STEPS, now)
            MaterialTables.fnv(g.step(1.0 / MaterialTables.STEPS, now))
        }
    }

    @Test
    fun aTiltIsThePointersPlaceAcrossTheWindowForPart() {
        val tilted = run { it.tilt(0.8, -0.4) }
        val pointed = run { it.pointer(0.0, 0.0, false, 0.8, -0.4, 0.0) }
        assertEquals(pointed, tilted, "a tilt drew other than the pointer's place across the window")
        assertNotEquals(run { }, tilted, "a tilt left the layers where no tilt does")
    }
}
