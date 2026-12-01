package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** W.2a: a matchup entry measured by the person's own games, with its range; too few said, a claim the range excludes contradicted. */
class MatchupCheckTest {
    private fun g(n: Int, result: String, source: String? = null, opp: String = "w-snake", name: String = "Snake-Eye") =
        TestGame("g$n$result${source.orEmpty()}", n.toLong(), "d1", opp, name, TestGame.FIRST, result = result, source = source)

    private fun games(wins: Int, losses: Int) = (1..wins).map { g(it, TestGame.WIN) } + (1..losses).map { g(it, TestGame.LOSS) }

    private val entry = Play("m1", Play.Kind.MATCHUP, "Against Snake-Eye: favoured", against = "Snake-Eye", againstId = "w-snake")

    @Test
    fun tooFewGamesAreSaidNeverRaised() {
        val r = MatchupCheck.read(entry, games(3, 1))!!
        assertEquals(BrainState.SAID, r.state)
        assertTrue("4 games" in r.why, r.why)
    }

    @Test
    fun aRateIsMeasuredWithItsRangeAndAClaimOutsideItIsContradicted() {
        val r = MatchupCheck.read(entry, games(12, 8))!!
        assertEquals(BrainState.MEASURED, r.state)
        assertTrue("won 12 of 20" in r.why, r.why)
        assertEquals(BrainState.MEASURED, MatchupCheck.read(entry.copy(body = "about 60% after siding"), games(12, 8))!!.state)
        val wrong = MatchupCheck.read(entry.copy(body = "a 90% matchup"), games(12, 8))!!
        assertEquals(BrainState.CONTRADICTED, wrong.state)
        assertTrue("claims 90 %" in wrong.why, wrong.why)
    }

    @Test
    fun onlyThePersonsGamesAgainstThatDeckCount() {
        val ai = (1..20).map { g(it, TestGame.LOSS, source = TestGame.SOURCE_AI) }
        val other = (1..20).map { g(it, TestGame.LOSS, opp = "w-other", name = "Tenpai") }
        val r = MatchupCheck.read(entry, games(9, 1) + ai + other)!!
        assertEquals(10, r.games, "Ai's games and another deck's are not this matchup's")
        assertNull(MatchupCheck.read(entry.copy(kind = Play.Kind.LINE), games(9, 1)))
    }
}
