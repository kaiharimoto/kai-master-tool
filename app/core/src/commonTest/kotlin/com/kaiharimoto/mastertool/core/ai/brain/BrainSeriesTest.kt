package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.ResultSeat
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.6b: Ai vs Ai with the brain against without, paired by deal; unpaired games said, never counted. */
class BrainSeriesTest {
    private fun r(seed: Long, noBrain: Boolean, won: Boolean) = DuelResult(
        id = "$seed-$noBrain", kind = DuelResult.AI_VS_AI, seed = seed, winner = if (won) 0 else 1,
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
}
