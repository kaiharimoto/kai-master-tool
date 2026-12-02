package com.kaiharimoto.mastertool.core.ai.brain

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.6b's automatic series (2026-12): every deal played both ways, the order alternating, planned before the first game. */
class BrainPairsTest {
    @Test
    fun everyDealIsPlayedBothWaysOnItsOwnSeedAndTheOrderAlternates() {
        val plan = BrainPairs.plan(4100, 3)
        assertEquals(6, plan.size)
        assertEquals(listOf(4100L, 4100, 4101, 4101, 4102, 4102), plan.map { it.seed })
        plan.groupBy { it.pair }.values.forEach { g -> assertEquals(setOf(true, false), g.map { it.noBrain }.toSet()) }
        assertEquals(listOf(false, true, true, false, false, true), plan.map { it.noBrain })
        assertTrue(BrainPairs.plan(1, 0).isEmpty(), "0 is off")
        assertEquals(2 * BrainPairs.MOST, BrainPairs.plan(1, 10_000).size, "bounded")
        assertEquals("2 pairs (4 matches) on seeds 7–8, each deal played with the brain and without", BrainPairs.words(7, 2))
    }
}
