package com.kaiharimoto.mastertool.core.duel.search

import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** W.5c: Regret's ties broken by a canonical key, only in a version that says so; every other version chooses as before. */
class CanonicalTiesTest {
    private fun w(root: Root, regret: Double, worlds: Int = 4) = Regret.Weighed(root, regret, 0.0, worlds, emptyList())

    private val end = Root.End(emptyList())
    private val summon = Root.Move(FxMove.NormalSummon(12))
    private val phase = Root.Move(FxMove.Phase(DuelPhase.BATTLE))

    @Test
    fun aTieGoesToTheFirstMetUnlessTheVersionSaysCanonical() {
        val met = listOf(w(end, 0.0), w(summon, 0.0), w(phase, 0.5))
        val metOther = listOf(w(summon, 0.0), w(end, 0.0), w(phase, 0.5))
        // As every version before W.5c: the first met.
        assertEquals(end, Regret.choose(met, 4)!!.root)
        assertEquals(summon, Regret.choose(metOther, 4)!!.root)
        // Canonical: the same way whatever the order met.
        assertEquals(Regret.choose(met, 4, canonical = true)!!.root, Regret.choose(metOther, 4, canonical = true)!!.root)
        assertEquals(summon, Regret.choose(met, 4, canonical = true)!!.root, "a move's key comes before the end's")
        // A lower regret still wins outright; a way valued in too few worlds is never chosen.
        assertEquals(phase, Regret.choose(listOf(w(end, 0.4), w(phase, 0.1)), 4, canonical = true)!!.root)
        assertNull(Regret.choose(listOf(w(end, 0.0, worlds = 1)), 4, canonical = true))
    }

    @Test
    fun theCandidateIsTheVersionInUseWithCanonicalTiesJudgedAgainstIt() {
        val v = SearchVersions.canonicalTies(SearchVersions.V0, 7)
        assertEquals(SearchVersions.CANONICAL, v.ties)
        assertEquals(0, v.parent)
        assertEquals(SearchVersions.V0.weights, v.weights)
        assertEquals(SearchVersions.PROPOSED, v.source)
        assertNull(v.verdict)
        // Never in use before its gate passes.
        assertEquals(SearchVersions.V0, SearchVersions.inUse(SearchVersions.all(listOf(v))))
        assertEquals("", SearchVersions.V0.ties)
        assertEquals("", SearchVersions.V1.ties)
    }
}
