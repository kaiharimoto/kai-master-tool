package com.kaiharimoto.mastertool.core.look.material

import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Rung four (`docs/neue-ui/MATERIAL.md` §4.4): the tile at twice kai's pixel while it moves, and kai's own pixel drawn at the
 * same moment before it rests. The two are one ground: what moves (the clock, the field and its parity, the pointer) does not
 * depend on the pixel, so a tile handed another's state steps exactly as one that ran all along.
 */
class MaterialRungTest {
    private fun drive(g: MaterialTile, from: Int, to: Int) {
        for (i in from until to) {
            val now = i * 1000.0 / MaterialTables.STEPS
            g.pointer(40.0 + i * 9, 50.0 + i * 3, true, (40.0 + i * 9) / 320 * 2 - 1, (50.0 + i * 3) / 200 * 2 - 1, now)
            g.ease(1.0 / MaterialTables.STEPS, now)
            g.step(1.0 / MaterialTables.STEPS, now)
        }
    }

    @Test
    fun aTileHandedAnothersStateStepsAsOneThatRanAllAlong() {
        val coarse = MaterialSettings.KAI.copy(pixel = MaterialSettings.KAI.pixel * 2)
        // Kai's pixel all along, and a coarse tile all along.
        val fine = MaterialTile(320.0, 200.0, 1.0).also { it.step(0.0, 0.0); drive(it, 1, 31) }
        val rough = MaterialTile(320.0, 200.0, 1.0, settings = coarse).also { it.step(0.0, 0.0); drive(it, 1, 31) }
        // Down to rung four after step 10, and back to kai's pixel after step 20.
        val a = MaterialTile(320.0, 200.0, 1.0).also { it.step(0.0, 0.0); drive(it, 1, 11) }
        val b = MaterialTile(320.0, 200.0, 1.0, settings = coarse).also { it.copyStateFrom(a); drive(it, 11, 21) }
        a.copyStateFrom(b)
        drive(a, 21, 31)
        assertEquals(MaterialTables.fnv(fine.tile), MaterialTables.fnv(a.tile), "back at kai's pixel, the ground is not the one that ran all along")
        val b2 = MaterialTile(320.0, 200.0, 1.0, settings = coarse).also { it.copyStateFrom(fine) }
        drive(b2, 31, 32)
        drive(rough, 31, 32)
        assertEquals(MaterialTables.fnv(rough.tile), MaterialTables.fnv(b2.tile), "the coarse tile handed the state is not the coarse ground")
    }
}
