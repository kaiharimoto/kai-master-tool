package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.ResultSeat
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.6b: Ai vs Ai with the brain against without, paired by deal; unpaired games said, never counted. */
class BrainSeriesTest {
    private fun r(seed: Long, noBrain: Boolean, won: Boolean, series: String? = null) = DuelResult(
        id = "$seed-$noBrain", kind = DuelResult.AI_VS_AI, seed = seed, winner = if (won) 0 else 1, series = series,
        seats = listOf(ResultSeat(deckId = "d1", noBrain = noBrain), ResultSeat(deckId = "opp")),
    )

    @Test
    fun dealsArePairedAndTheDifferenceIsRead() {
        val games = (1L..30L).flatMap { s -> listOf(r(s, noBrain = false, won = s % 5 != 0L), r(s, noBrain = true, won = s % 2 == 0L)) } + r(99, false, true)
        val read = BrainSeries.read(games, "d1")
        assertEquals(30, read.pairs)
        assertEquals(1, read.unpaired)
        assertTrue(read.difference > 0 && read.range.first > 0, read.words())
        assertTrue("unpaired" in read.words())
    }

    @Test
    fun nothingPlayedBothWaysIsNotMeasured() {
        assertTrue(BrainSeries.read(listOf(r(1, false, true)), "d1").words().startsWith("not measured"))
    }

    /**
     * The review of slice 8 (2026-12): the person watches the matches, so a series stopped early is optional stopping. Complete
     * pairs only, and a series ended short is said beside the number; one played to its end, or still playing, is not.
     */
    @Test
    fun aSeriesStoppedShortIsSaidAndOnlyCompletePairsCount() {
        val tag = BrainPairs.tag(4100, 20)
        // Seven deals played both ways, the eighth only with the brain before the Stop.
        val stopped = BrainPairs.plan(4100, 20).take(15).map { g -> r(g.seed, g.noBrain, won = !g.noBrain, series = tag) }
        val read = BrainSeries.read(stopped, "d1")
        assertEquals(7, read.pairs, "complete pairs only")
        assertEquals(1, read.unpaired)
        assertEquals(listOf(7 to 20), read.short)
        assertTrue("Stopped at 7 of 20 pairs: read with care, a stop chosen while watching can flatter either arm." in read.words(), read.words())
        // While it still plays, nothing is said of it.
        assertTrue(BrainSeries.read(stopped, "d1", playing = tag).short.isEmpty())
        // Played to its end: nothing to say.
        val whole = BrainPairs.plan(7, 3).map { g -> r(g.seed, g.noBrain, won = true, series = BrainPairs.tag(7, 3)) }
        assertTrue(BrainSeries.read(whole, "d1").short.isEmpty())
        assertTrue("stopped" !in BrainSeries.read(whole, "d1").words())
        assertEquals(20, BrainPairs.planned(tag))
        assertEquals(null, BrainPairs.planned(null))
    }

    /**
     * The review of the brain's finish: a series played to its end with a game drawn at a limit is not "stopped" — the draw is
     * said apart; a series with games missing is.
     */
    @Test
    fun aDrawIsSaidApartFromAStop() {
        val tag = BrainPairs.tag(7, 2)
        val plan = BrainPairs.plan(7, 2)
        val all = plan.mapIndexed { i, g ->
            DuelResult(id = "g$i", kind = DuelResult.AI_VS_AI, seed = g.seed, winner = if (i == 3) null else 0, series = tag,
                seats = listOf(ResultSeat(deckId = "d1", noBrain = g.noBrain), ResultSeat(deckId = "opp")))
        }
        val read = BrainSeries.read(all, "d1")
        assertTrue(read.short.isEmpty(), "every game played: not stopped")
        assertEquals(1, read.drawn)
        assertTrue("drawn at a limit" in read.words() && "stopped" !in read.words().lowercase(), read.words())
        val missing = BrainSeries.read(all.dropLast(1), "d1")
        assertEquals(listOf(1 to 2), missing.short)
    }
}
