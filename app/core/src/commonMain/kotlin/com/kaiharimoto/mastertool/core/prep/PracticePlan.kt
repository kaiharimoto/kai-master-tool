package com.kaiharimoto.mastertool.core.prep

import kotlin.math.sqrt

/**
 * What to practise next (Phase G, G.5; the red team's M1). Practice narrows what the person knows — it does not fix a weak
 * matchup — so the next games are the ones that narrow the field's range most: for each opponent with a share and each of
 * the four kinds of game (Game 1 or sided, first or second), how much five more games there would take off the width of
 * the expected match win's 95 % range.
 *
 * Read by the delta method on the range [MatchMath.field] draws, and so on the same evidence: each kind of game a Beta
 * posterior leaning on the other kind of its turn, or drawn from it whole where it has no games of its own (B985: read as if
 * it had none, the sided games were always named first, where Game 1s narrowed the range twice as much). Its variance is
 * carried to the match win through the walk's slope, each opponent weighted by share. The games to play are taken at the
 * rate as it stands, so the plan never assumes they go well or badly.
 */
object PracticePlan {
    /** Game 1 first, Game 1 second, sided first, sided second: the order [TestStats.smoothed] returns. */
    enum class Kind(val words: String) {
        G1_FIRST("Game 1s going first"),
        G1_SECOND("Game 1s going second"),
        SIDED_FIRST("sided games going first"),
        SIDED_SECOND("sided games going second"),
    }

    /** Playing [games] of [kind] against [opponent] would narrow the field's range from [before] to [after] (points, full width). */
    data class Step(val opponent: String, val name: String, val kind: Kind, val games: Int, val before: Double, val after: Double) {
        val gain: Double get() = before - after

        /** The same against a deck as [names] has it by its id, where no game says what it is called: it was named by that id (B89). */
        fun named(names: Map<String, String>): Step = if (name != opponent) this else copy(name = names[opponent]?.ifBlank { "Untitled Deck" } ?: "a deck")
    }

    /** Every opponent with a share, every kind of game, the most narrowing first. */
    fun steps(rows: List<TestStats.Row>, shares: Map<String, Int>, games: Int = 5, other: TestStats.Other? = null): List<Step> {
        val weighed = shares.filterValues { it > 0 }
        if (weighed.isEmpty()) return emptyList()
        val byKey = rows.associateBy { it.opponent }
        val total = weighed.values.sum() + (other?.share?.coerceAtLeast(0) ?: 0)
        // Each opponent's slopes, as its rates stand, and the variance of the match win against it.
        val rates = weighed.mapValues { (k, _) -> TestStats.smoothed(byKey[k]) }
        val slopes = rates.mapValues { (_, r) -> DoubleArray(4) { slope(r, it) } }
        fun variance(add: Pair<String, Kind>?): Double = weighed.entries.sumOf { (k, share) ->
            val w = share.toDouble() / total
            val s = slopes.getValue(k)
            val row = byKey[k]
            fun more(kind: Kind) = if (add != null && add.first == k && add.second == kind) Known(rates.getValue(k)[kind.ordinal] * games, games.toDouble()) else null
            w * w * (
                turn(row?.preFirst, row?.postFirst, row?.first, more(Kind.G1_FIRST), more(Kind.SIDED_FIRST), s[0], s[2]) +
                    turn(row?.preSecond, row?.postSecond, row?.second, more(Kind.G1_SECOND), more(Kind.SIDED_SECOND), s[1], s[3])
                )
        }
        val before = width(variance(null))
        return weighed.keys.flatMap { k ->
            Kind.entries.map { kind -> Step(k, byKey[k]?.name ?: k, kind, games, before, width(variance(k to kind))) }
        }.sortedByDescending { it.gain }
    }

    /** The one step that narrows the range most, or null with no field. */
    fun next(rows: List<TestStats.Row>, shares: Map<String, Int>, games: Int = 5, other: TestStats.Other? = null): Step? =
        steps(rows, shares, games, other).firstOrNull()

    /** Games' worth of prior each rate leans on ([TestStats.smooth]). */
    private const val PRIOR = 4

    private fun width(variance: Double) = 2 * 1.96 * sqrt(variance.coerceAtLeast(0.0)) * 100

    /** Games of a kind and how many were won: those logged, and those to play at the rate as it stands. */
    private class Known(val wins: Double, val games: Double) {
        operator fun plus(more: Known?) = if (more == null) this else Known(wins + more.wins, games + more.games)
    }

    private fun known(r: TestStats.Rate?) = Known((r?.wins ?: 0).toDouble(), (r?.games ?: 0).toDouble())

    /** The variance of a rate drawn from [k] leaning [PRIOR] games on another, whose mean is [on] and variance [spread]. */
    private fun leaning(k: Known, on: Double, spread: Double): Double {
        val n = k.games + PRIOR
        val mean = (k.wins + PRIOR * on) / n
        val moves = PRIOR * PRIOR * spread / (n * n)
        return (mean * (1 - mean) - moves) / (n + 1) + moves
    }

    /**
     * What one turn's two kinds of game add to the variance, as [MatchMath.field] draws them: with games in neither, one draw
     * of the pooled rate for both; else each leaning on a draw of the other alone, or that draw itself where it has none.
     */
    private fun turn(pre: TestStats.Rate?, post: TestStats.Rate?, pooled: TestStats.Rate?, morePre: Known?, morePost: Known?, preSlope: Double, postSlope: Double): Double {
        val split = (pre?.games ?: 0) > 0 || (post?.games ?: 0) > 0
        val old = !split && (pooled?.games ?: 0) > 0
        if (old || (!split && morePre == null && morePost == null)) {
            val both = preSlope + postSlope
            return both * both * leaning(known(pooled) + morePre + morePost, 0.5, 0.0)
        }
        val g1 = known(pre) + morePre
        val sided = known(post) + morePost
        val g1Alone = leaning(g1, 0.5, 0.0)
        val sidedAlone = leaning(sided, 0.5, 0.0)
        val g1Mean = (g1.wins + PRIOR * 0.5) / (g1.games + PRIOR)
        val sidedMean = (sided.wins + PRIOR * 0.5) / (sided.games + PRIOR)
        val g1Spread = if (g1.games == 0.0) sidedAlone else leaning(g1, sidedMean, sidedAlone)
        val sidedSpread = if (sided.games == 0.0) g1Alone else leaning(sided, g1Mean, g1Alone)
        return preSlope * preSlope * g1Spread + postSlope * postSlope * sidedSpread
    }

    /** The match win's slope in the rate of kind [i], read by a small step either side. */
    private fun slope(r: DoubleArray, i: Int): Double {
        val h = 1e-4
        val up = r.copyOf().also { it[i] = (it[i] + h).coerceAtMost(1.0) }
        val down = r.copyOf().also { it[i] = (it[i] - h).coerceAtLeast(0.0) }
        return (TestStats.matchWin(up[0], up[1], up[2], up[3]) - TestStats.matchWin(down[0], down[1], down[2], down[3])) / (up[i] - down[i])
    }

    /** "5 sided games going second against Yubel (−4 points of width)". */
    fun words(step: Step): String =
        "${step.games} ${step.kind.words} against ${step.name} (−${kotlin.math.round(step.gain).toInt().coerceAtLeast(0)} points of width)"
}
