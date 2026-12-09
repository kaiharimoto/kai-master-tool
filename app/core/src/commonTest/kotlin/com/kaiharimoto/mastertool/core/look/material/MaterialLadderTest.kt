package com.kaiharimoto.mastertool.core.look.material

import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The CPU path's ladder (`docs/neue-ui/MATERIAL.md` §4.4): held to 10 % of one core by the median of 30 steps' cost at kai's
 * pixel, changed at most every 10 s. A step of 27 ms (the desk at 1920 × 1080 in the studio) is 13.5 % even at 5 steps a
 * second, so it lands on rung four.
 */
class MaterialLadderTest {
    private val second = 1_000_000_000L

    /** 30 steps of [ms] each, from [from] s; the rung after them. */
    private fun MaterialLadder.costs(ms: Double, from: Long): Int {
        repeat(MaterialLadder.WINDOW) { record((ms * 1e6).toLong(), from * second + it * second / 15) }
        return rung
    }

    @Test
    fun eachRungIsWhereItsCostIsHeldToATenthOfACore() {
        val ladder = MaterialLadder(0)
        assertEquals(1, ladder.costs(5.0, 11), "5 ms a step is 7.5 % at 15 steps a second")
        assertEquals(2, ladder.costs(10.0, 30), "10 ms is 15 % at 15 a second, 7.5 % at 7.5")
        assertEquals(3, ladder.costs(15.0, 50), "15 ms is 11 % at 7.5 a second, 7.5 % at 5")
        assertEquals(4, ladder.costs(27.0, 70), "27 ms is 13.5 % even at 5 a second: the tile at twice kai's pixel")
        assertEquals(3, ladder.every)
        assertEquals(true, ladder.coarse)
        assertEquals(1, ladder.costs(4.0, 90), "back up when the steps are cheap again")
    }

    @Test
    fun itChangesAtMostEveryTenSeconds() {
        val ladder = MaterialLadder(0)
        assertEquals(1, ladder.costs(27.0, 0), "no change before ten seconds")
        assertEquals(4, ladder.costs(27.0, 11))
        assertEquals(4, ladder.costs(4.0, 15), "four seconds after a change it holds")
        assertEquals(1, ladder.costs(4.0, 22))
    }
}
