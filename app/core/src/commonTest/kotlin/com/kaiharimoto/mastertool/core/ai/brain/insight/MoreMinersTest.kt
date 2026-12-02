package com.kaiharimoto.mastertool.core.ai.brain.insight

import com.kaiharimoto.mastertool.core.ai.brain.insight.Miners.Decision
import com.kaiharimoto.mastertool.core.ai.brain.insight.Miners.Hand
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.5a's other miners (2026-12, `W.md` §6.1): misplays, dead ends and Shootout's lifts — candidates only, never tested blind. */
class MoreMinersTest {
    @Test
    fun misplaysClusterByPhaseAndOpponentOverTheOverallRate() {
        val calm = List(40) { Decision("Main Phase 1", "Snake-Eye", if (it % 10 == 0) "MISTAKE" else null, "r$it") }
        val battle = List(10) { Decision("Battle Phase", "Snake-Eye", if (it < 6) (if (it % 2 == 0) "BLUNDER" else "MISTAKE") else null, "b$it") }
        val inaccuracies = List(10) { Decision("End Phase", "Snake-Eye", "INACCURACY", "e$it") }
        val found = Miners.misplays(calm + battle + inaccuracies)
        assertEquals(listOf("misplay:battle-phase:snake-eye"), found.map { it.id })
        assertEquals(6 to 10, found.single().k to found.single().n)
        assertTrue("Battle Phase against Snake-Eye: 6 of 10" in found.single().words, found.single().words)
        assertTrue(Miners.misplays(battle.take(4)).isEmpty(), "fewer than five misplays is no pattern")
    }

    @Test
    fun deadEndsAreCardsWhoseHandsReachNoBoardMoreOften() {
        val ordinary = List(100) { Hand(listOf(1, 2, 3, 4, 5), noLine = it % 5 == 0, "h$it") }
        val bricked = List(10) { Hand(listOf(1, 2, 3, 4, 99), noLine = it < 8, "x$it") }
        val found = Miners.deadEnds(ordinary + bricked) { if (it == 99) "S:P Little Knight" else "#$it" }
        assertEquals(listOf("deadend:99"), found.map { it.id })
        assertTrue("S:P Little Knight reached no board in 8 of 10" in found.single().words, found.single().words)
        assertTrue(Miners.deadEnds(emptyList()) { "" }.isEmpty())
    }

    @Test
    fun shootoutLiftsAreCandidatesOnlyAndNeverTested() {
        val found = Miners.shootout(listOf(Miners.Lift("kind:1:0", "FIRST", "With a starter: 71%", 14.0, 30), Miners.Lift("mix:0,1", "SECOND", "Both: 40%", -20.0, 12)))
        assertEquals(listOf("shootout:mix-0-1:second", "shootout:kind-1-0:first"), found.map { it.id })
        val refused = Hypotheses.register(emptyList(), found.first(), "Both brick.", "Their rate.", 1).exceptionOrNull()?.message.orEmpty()
        assertTrue("to look into" in refused, refused)
        val misplay = Miners.misplays(List(10) { Decision("Battle Phase", "X", "MISTAKE", "m$it") } + List(20) { Decision("Main Phase 1", "X", null, "n$it") }).single()
        assertTrue(Hypotheses.register(emptyList(), misplay, "s", "t", 1).isFailure, "a misplay is looked into, never tested blind")
    }
}
