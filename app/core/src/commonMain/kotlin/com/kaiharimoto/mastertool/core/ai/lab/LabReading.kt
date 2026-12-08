package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import kotlinx.serialization.Serializable
import kotlin.math.round
import kotlin.math.sqrt

/**
 * A trial read as pairs (`docs/harness/LAB.md` §5): run k of arm A beside run k of arm B, the same deck, connection and
 * budget, interleaved. Each measure is the pairs' differences B − A: their mean with a 95 % interval (Student's t, the pairs
 * few) and the exact sign test on the pairs that differ ([PairedMath.mcnemar], the one Shootout and the Mapper use). A pair
 * with a void or stopped run in either arm is left out and counted. "No difference shown" is said when the interval holds
 * zero — never "the same".
 */
object LabReading {
    /** One measure across the pairs. [higherIsBetter] says which way a difference reads; null for cost-like measures read as they are. */
    @Serializable
    data class Measure(
        val name: String,
        val a: Double,
        val b: Double,
        val meanDiff: Double,
        val low: Double,
        val high: Double,
        /** Pairs where B was higher, and where A was. */
        val bUp: Int,
        val aUp: Int,
        val p: Double,
        val n: Int,
        val call: String,
    )

    @Serializable
    data class Reading(
        val trial: String,
        val armA: String,
        val armB: String,
        val pairs: Int,
        val leftOut: Int,
        val measures: List<Measure>,
        /** kai's picks: pairs where kai chose A's book, B's, and pairs not yet picked. kai's pick outranks every measure. */
        val kaiA: Int = 0,
        val kaiB: Int = 0,
        val kaiOpen: Int = 0,
        val kaiP: Double = 1.0,
        /** kai's other question, asked apart: which book reads better (the prose), A's and B's. */
        val readsA: Int = 0,
        val readsB: Int = 0,
        /** The blind judge, both orders read: wins for A, for B, ties, and pairs whose verdict flipped with the order. */
        val judgeA: Int = 0,
        val judgeB: Int = 0,
        val judgeTie: Int = 0,
        val judgeFlipped: Int = 0,
        val judgeP: Double = 1.0,
    ) {
        fun words(): List<String> = buildList {
            add("Trial $trial: $armA (A) against $armB (B), $pairs pairs read" + if (leftOut > 0) ", $leftOut left out (a run void or stopped)." else ".")
            if (pairs < 6) add("Few pairs: only a large difference can show. A difference not shown here may still be there.")
            add(
                "kai's pick: " + when {
                    kaiA + kaiB == 0 -> "not given yet ($kaiOpen pairs to pick)."
                    else -> "A $kaiA, B $kaiB" + (if (kaiOpen > 0) ", $kaiOpen to pick" else "") + ", sign test p ${fmt(kaiP)}" +
                        (if (kaiP < ALPHA) " — ${if (kaiB > kaiA) "B" else "A"} preferred, shown." else " — no preference shown.")
                },
            )
            if (readsA + readsB > 0) add("Reads better, kai's word: A $readsA, B $readsB, sign test p ${fmt(PairedMath.mcnemar(readsA, readsB))}.")
            if (judgeA + judgeB + judgeTie + judgeFlipped > 0) add(
                "Blind judge (both orders): A $judgeA, B $judgeB, tie $judgeTie, flipped with the order $judgeFlipped, p ${fmt(judgeP)}" +
                    if (judgeFlipped * 2 > judgeA + judgeB + judgeTie + judgeFlipped) " — it mostly followed the order, so it is read as no verdict." else ".",
            )
            measures.forEach { m ->
                add("${m.name}: A ${num(m.a)}, B ${num(m.b)}; B − A ${num(m.meanDiff)} (${num(m.low)} to ${num(m.high)}), p ${fmt(m.p)} — ${m.call}.")
            }
        }
    }

    const val ALPHA = 0.05

    /**
     * [runs] (each with its record and measures) read as pairs of [armA] and [armB]. [picks]: kai's choices by pair (the arm
     * chosen); [judged]: the judge's verdicts by pair, each order's winning arm or "tie".
     */
    fun read(
        trial: String,
        armA: String,
        armB: String,
        runs: List<Pair<RunRecord, GuideMeasures>>,
        picks: Map<Int, String> = emptyMap(),
        judged: Map<Int, Pair<String, String>> = emptyMap(),
        /** kai's "reads better" by pair (the arm chosen). */
        reads: Map<Int, String> = emptyMap(),
    ): Reading {
        val byPair = runs.groupBy { it.first.pair }
        val paired = byPair.mapNotNull { (k, rs) ->
            val a = rs.firstOrNull { it.first.arm == armA }
            val b = rs.firstOrNull { it.first.arm == armB }
            if (a != null && b != null && a.first.counts && b.first.counts) Triple(k, a.second, b.second) else null
        }.sortedBy { it.first }
        val leftOut = byPair.size - paired.size
        val measures = METRICS.map { (name, f) -> measure(name, paired.map { f(it.second) to f(it.third) }) }
        val pickedA = picks.values.count { it == armA }
        val pickedB = picks.values.count { it == armB }
        var jA = 0; var jB = 0; var tie = 0; var flipped = 0
        judged.values.forEach { (first, second) ->
            when {
                first == second && first == armA -> jA++
                first == second && first == armB -> jB++
                first == second -> tie++
                first == "tie" || second == "tie" -> when (if (first == "tie") second else first) { armA -> jA++; armB -> jB++; else -> tie++ }
                else -> flipped++
            }
        }
        return Reading(
            trial, armA, armB, paired.size, leftOut, measures,
            kaiA = pickedA, kaiB = pickedB, kaiOpen = (paired.size - pickedA - pickedB).coerceAtLeast(0), kaiP = PairedMath.mcnemar(pickedA, pickedB),
            judgeA = jA, judgeB = jB, judgeTie = tie, judgeFlipped = flipped, judgeP = PairedMath.mcnemar(jA, jB),
            readsA = reads.values.count { it == armA }, readsB = reads.values.count { it == armB },
        )
    }

    /** The measures read, by name: each a number from a run's [GuideMeasures]. */
    val METRICS: List<Pair<String, (GuideMeasures) -> Double>> = listOf(
        "completed (1 = finished with its chapters)" to { m -> if (m.completed) 1.0 else 0.0 },
        "chapters written" to { m -> m.chaptersWritten.toDouble() },
        "writes refused" to { m -> m.writesRefused.toDouble() },
        "cards played that the deck does not run" to { m -> m.playedNotInDeck.toDouble() },
        "line steps supported by their card's text (share)" to { m -> m.stepSupport },
        "numbers proven (share)" to { m -> m.provenShare },
        "deck cards covered (share)" to { m -> m.deckCoverage },
        "main deck in roles (share)" to { m -> m.rolesCoverage },
        "lines" to { m -> m.lines.toDouble() },
        "field matchups covered (share)" to { m -> m.matchupCoverage },
        "coverage per 1,000 words" to { m -> m.coveragePerKiloword },
        "words" to { m -> m.words.toDouble() },
        "tokens (every kind)" to { m -> m.tokens.toDouble() },
        "output tokens" to { m -> m.output.toDouble() },
        "rounds" to { m -> m.rounds.toDouble() },
        "tool errors" to { m -> m.toolErrors.toDouble() },
        "minutes" to { m -> m.ms / 60_000.0 },
        "cents at list price" to { m -> m.cents ?: Double.NaN },
        // Style, reported and never a verdict (WritingStyle): kai's "reads better" decides.
        "style: sentence-length spread (reported)" to { m -> m.styleSpread },
        "style: longest run of like sentences (reported)" to { m -> m.styleFlatRun.toDouble() },
        "style: stock phrases per 1,000 words (reported)" to { m -> m.styleStockPerK },
    )

    /** One measure over the pairs (A's value, B's value). NaN pairs (an unpriced model) are left out of it. */
    fun measure(name: String, pairs: List<Pair<Double, Double>>): Measure {
        val ok = pairs.filter { !it.first.isNaN() && !it.second.isNaN() }
        val n = ok.size
        if (n == 0) return Measure(name, 0.0, 0.0, 0.0, 0.0, 0.0, 0, 0, 1.0, 0, "nothing to read")
        val d = ok.map { it.second - it.first }
        val mean = d.average()
        val sd = if (n > 1) sqrt(d.sumOf { (it - mean) * (it - mean) } / (n - 1)) else 0.0
        val half = if (n > 1) t95(n - 1) * sd / sqrt(n.toDouble()) else Double.POSITIVE_INFINITY
        val low = mean - half
        val high = mean + half
        val bUp = d.count { it > 0 }
        val aUp = d.count { it < 0 }
        val call = when {
            n < 2 -> "one pair: no interval"
            low > 0 -> "B higher, shown at 95 %"
            high < 0 -> "A higher, shown at 95 %"
            else -> "no difference shown"
        }
        return Measure(name, ok.map { it.first }.average(), ok.map { it.second }.average(), mean, low, high, bUp, aUp, PairedMath.mcnemar(aUp, bUp), n, call)
    }

    /** Student's t at 97.5 % for [df] degrees of freedom (two-sided 95 %). */
    fun t95(df: Int): Double = when {
        df < 1 -> Double.POSITIVE_INFINITY
        df <= T95.size -> T95[df - 1]
        df <= 40 -> 2.021
        df <= 60 -> 2.000
        df <= 120 -> 1.980
        else -> 1.960
    }

    private val T95 = doubleArrayOf(
        12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228,
        2.201, 2.179, 2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086,
        2.080, 2.074, 2.069, 2.064, 2.060, 2.056, 2.052, 2.048, 2.045, 2.042,
    )

    private fun fmt(p: Double) = if (p < 0.001) "< 0.001" else (round(p * 1000) / 1000.0).toString()

    private fun num(x: Double): String = when {
        x.isInfinite() -> if (x > 0) "∞" else "−∞"
        x.isNaN() -> "—"
        kotlin.math.abs(x) >= 1000 -> round(x).toLong().toString()
        else -> (round(x * 1000) / 1000.0).toString()
    }
}
