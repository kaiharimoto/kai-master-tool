package com.kaiharimoto.mastertool.core.duel.search.ladder

import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelView
import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.search.Seen
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * W.5b: a pair's two games on one seed are dealt the same worlds whoever plays — the seat's name, which every search seeds
 * its worlds from, is its place, never its player. Before, "Search v1 · Fast (1)" and "Search v0 · Fast (1)" saw two tables.
 */
class PairedSeatsTest {
    @Test
    fun twoArmsOnOneSeedSeeTheSameTable() {
        val seed = LadderSeeds.of(1)!!
        fun view(players: List<String>, seat: Int): DuelView {
            val m = LadderMatch(seed, players)
            val header = MatchTable.header("ladder-x", seed.seed, LadderRun.seats(m), 0L)
            return DuelView.of(DuelGame.start(header).state, seat)
        }
        for (seat in 0..1) {
            val a = view(listOf(LadderPlayers.FAST, LadderPlayers.GREEDY), seat)
            val b = view(listOf(LadderPlayers.STRONG, LadderPlayers.GREEDY), seat)
            assertEquals(Seen.fingerprint(a), Seen.fingerprint(b), "seat $seat")
        }
        assertEquals(listOf("Seat 1", "Seat 2"), LadderRun.seats(LadderMatch(seed, listOf(LadderPlayers.FAST, LadderPlayers.GREEDY))).map { it.name })
    }
}
