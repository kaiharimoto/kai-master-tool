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

/** W.5b: a game of the old pairing and one of the new on the same seed are never a pair, and never pooled. */
class PairingVersionTest {
    @Test
    fun anOldGameAndANewGameOnOneSeedAreNotAPair() {
        val new = LadderGame(3, listOf("cand", "parent"), 0, bench = Bench.print, pairing = MatchTable.PAIRING)
        val old = LadderGame(3, listOf("parent", "cand"), 0, bench = Bench.print)
        val book = LadderBook(games = listOf(new, old))
        assertEquals(listOf(new), book.on())
        assertEquals(listOf(old), book.earlierPairing())
        // The gate reads what the book counts: one game on the seed, not a pair.
        val verdict = LadderGate.judge(book.on(), "cand", "parent")
        assertEquals(0, verdict.seeds)
    }
}
