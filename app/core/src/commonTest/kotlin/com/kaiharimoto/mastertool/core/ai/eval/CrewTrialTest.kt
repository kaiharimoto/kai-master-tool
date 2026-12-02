package com.kaiharimoto.mastertool.core.ai.eval

import com.kaiharimoto.mastertool.core.ai.Usage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** O.md §11's crew against one loop (2026-12): read as pairs at the same budget, past it never a pass. */
class CrewTrialTest {
    private fun outcome(id: String, pass: Boolean) = ItemOutcome(id, if (pass) 1 else 0, 1, pass)

    @Test
    fun theArmsAreReadAsPairsAndOnlyAShownSplitIsACall() {
        val crew = CrewTrial.Arm("crew", (1..30).map { outcome("i$it", it <= 26) }, 3.0, 1_000_000, scouts = 40)
        val loop = CrewTrial.Arm("loop", (1..30).map { outcome("i$it", it <= 14) } + outcome("extra", true), 1.5, 500_000)
        val r = CrewTrial.read(crew, loop)
        assertEquals(30, r.n)
        assertEquals(12, r.onlyCrew)
        assertEquals(0, r.onlyLoop)
        assertEquals(1, r.unpaired)
        assertEquals(CrewTrial.Call.CREW_BETTER, r.call)
        assertEquals(3.0 / 26, r.perPassCrew!!, 1e-9)
        val even = CrewTrial.read(crew, crew.copy(label = "loop"))
        assertEquals(CrewTrial.Call.NO_DIFFERENCE, even.call)
        assertTrue(even.words().any { "not the same, just not told apart" in it })
    }

    @Test
    fun anItemPastTheBudgetIsNeverAPass() {
        val o = outcome("x", true)
        assertTrue(CrewTrial.held(o, CrewTrial.BUDGET).firstPass)
        val over = CrewTrial.held(o, CrewTrial.BUDGET + 1)
        assertFalse(over.firstPass)
        assertEquals(0, over.passes)
        assertEquals(1_500L, CrewTrial.tokens(Usage(input = 1_000, output = 200, cacheRead = 300)))
    }
}
