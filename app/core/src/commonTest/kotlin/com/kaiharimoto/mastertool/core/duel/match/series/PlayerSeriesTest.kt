package com.kaiharimoto.mastertool.core.duel.match.series

import com.kaiharimoto.mastertool.core.ai.code.PriorPackage
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** W.5d and W.4 `prior`'s gate: a plan said before it plays, judged once on every deal; a prior only from an admitted package. */
class PlayerSeriesTest {
    private fun opp(name: String, share: Double) = PlayerSeries.Opponent(SeriesDeck(name, name, Deck()), share)

    @Test
    fun thePlanIsFixedAndSaidBeforeTheFirstDeal() {
        val plan = PlayerSeries.plan(listOf(opp("Branded", 0.5), opp("Yubel", 0.3), opp("Snake-Eye", 0.2)))
        assertEquals(plan, PlayerSeries.plan(listOf(opp("Branded", 0.5), opp("Yubel", 0.3), opp("Snake-Eye", 0.2))), "the same deals every time")
        assertTrue(plan.deals.size >= 2 * PlayerSeries.SEEDS - 2)
        // Both openers on every seed.
        plan.deals.groupBy { it.seed }.values.forEach { d -> assertEquals(setOf(0, 1), d.map { it.opener }.toSet()) }
        assertTrue("Branded ×12" in plan.words && "below p" in plan.words, plan.words)
        assertEquals(0.05, plan.bar)
        assertEquals(0.025, PlayerSeries.plan(listOf(opp("Branded", 1.0)), attempts = 2).bar)
    }

    @Test
    fun judgedOnceOnEveryDealAndNeverOnAStoppedRun() {
        val plan = PlayerSeries.plan(listOf(opp("Branded", 1.0)), seeds = 3)
        val all = plan.deals.map { PlayerSeries.Paired(it, base = 1, candidate = 0) }
        assertNull(PlayerSeries.judge(plan, all.dropLast(1)), "a stopped run has no verdict")
        val v = assertNotNull(PlayerSeries.judge(plan, all))
        assertEquals(6, v.ahead)
        assertEquals(0, v.behind)
        assertTrue(v.p < 0.05 && v.pass)
        // A deal not in the plan is never counted: no deal added after.
        assertNull(PlayerSeries.judge(plan, all + PlayerSeries.Paired(PlayerSeries.Deal(0, 99L, 0), 1, 0)))
        val even = assertNotNull(PlayerSeries.judge(plan, plan.deals.map { PlayerSeries.Paired(it, 0, 0) }))
        assertFalse(even.pass)
        assertEquals(6, even.even)
    }

    @Test
    fun aPriorFeedsASearchOnlyFromAnAdmittedPackage() {
        val answer = buildJsonObject { put("Ash Blossom", 0.6); put("Maxx C", JsonPrimitive(0.3)) }
        val cards = mapOf("Ash Blossom" to 14558127, "Maxx C" to 23434538)
        assertNull(PriorPackage.read(answer, admitted = false, cards::get).prior)
        assertEquals(mapOf(14558127 to 0.6, 23434538 to 0.3), PriorPackage.read(answer, admitted = true, cards::get).prior!!.chance)
        assertNull(PriorPackage.read(buildJsonObject { put("Ash Blossom", 1.5) }, true, cards::get).prior)
        assertNull(PriorPackage.read(buildJsonObject { put("Nobody", 0.5) }, true, cards::get).prior)
    }
}
