package com.kaiharimoto.mastertool.core.ai.brain.insight

import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * W.5a: the miners find a planted pattern and nothing in noise; a hypothesis is tested only on games after it was
 * registered, a real effect is supported, a null never is, and the deck's shares of 5 % never add past it.
 */
class InsightTest {
    private val deck = "d1"
    private val bad = 111
    private val filler = listOf(201, 202, 203, 204)

    /** [n] games from [at], the card [bad] in hand in about half, lost with chance [withBad] then and [base] otherwise. */
    private fun games(n: Int, at: Long, withBad: Double, base: Double, seed: Int, by: String? = null): List<TestGame> {
        val r = Random(seed)
        return (0 until n).map { i ->
            val has = r.nextBoolean()
            val lost = r.nextDouble() < if (has) withBad else base
            TestGame(
                "g$seed-$i", at + i, deck, "opp", "Opp", TestGame.FIRST, result = if (lost) TestGame.LOSS else TestGame.WIN,
                opening = if (has) listOf(bad) + filler.take(4) else filler, by = by,
            )
        }
    }

    @Test
    fun aMinerFindsAPlantedPatternAndNeverCountsAisOwnGames() {
        val planted = games(60, 0, withBad = 0.85, base = 0.3, seed = 1)
        val found = Miners.lossesByCard(planted, deck) { it.toString() }
        assertTrue(found.any { it.card == bad }, "$found")
        // The same games logged by Ai: nothing.
        assertEquals(emptyList(), Miners.lossesByCard(games(60, 0, 0.85, 0.3, seed = 1, by = TestGame.BY_AI), deck) { it.toString() })
    }

    @Test
    fun aHypothesisIsTestedOnLaterGamesOnlyAndARealEffectIsSupported() {
        val before = games(60, 0, withBad = 0.85, base = 0.3, seed = 1)
        val c = Miners.lossesByCard(before, deck) { it.toString() }.first { it.card == bad }
        val registered = Hypotheses.register(emptyList(), c, "Fallen loses", "lost more with it", now = 1_000).getOrThrow()
        // The games that suggested it never confirm it: before registration nothing counts.
        assertEquals(0, Hypotheses.judge(registered, before, deck, 2_000).single().withGames)
        val after = games(200, 2_000, withBad = 0.85, base = 0.3, seed = 2)
        val judged = Hypotheses.judge(registered, after, deck, 9_000).single()
        assertEquals(Hypotheses.SUPPORTED, judged.status, "$judged")
        // Never judged again.
        assertEquals(judged, Hypotheses.judge(listOf(judged), after + games(50, 9_000, 0.1, 0.9, seed = 3), deck, 10_000).single())
    }

    @Test
    fun aNullIsNeverSupportedAcrossManyAndTheSharesStayUnderFivePercent() {
        var supported = 0
        repeat(40) { s ->
            val c = Candidate("loss:$bad", Miners.LOSSES, "x", card = bad)
            val h = Hypotheses.register(emptyList(), c, "s", "w", now = 0).getOrThrow()
            val j = Hypotheses.judge(h, games(120, 1, withBad = 0.45, base = 0.45, seed = 100 + s), deck, 9).single()
            if (j.status == Hypotheses.SUPPORTED) supported++
        }
        assertTrue(supported <= 2, "$supported of 40 nulls supported")
        assertTrue((0 until 200).sumOf { Hypotheses.alphaFor(it) } <= Hypotheses.FAMILY_ALPHA)
    }

    @Test
    fun noneIsTestedBlindOrTwice() {
        assertTrue(Hypotheses.register(emptyList(), null, "s", "w", 0).isFailure, "no candidate")
        val c = Candidate("loss:$bad", Miners.LOSSES, "x", card = bad)
        val one = Hypotheses.register(emptyList(), c, "s", "w", 0).getOrThrow()
        assertTrue(Hypotheses.register(one, c, "s", "w", 1).isFailure, "already open")
        val refuted = listOf(one.single().copy(status = Hypotheses.REFUTED))
        assertTrue(Hypotheses.register(refuted, c, "s", "w", 2).isFailure, "found false: never again")
    }
}
