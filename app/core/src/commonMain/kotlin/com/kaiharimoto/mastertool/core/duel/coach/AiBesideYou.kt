package com.kaiharimoto.mastertool.core.duel.coach

import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import com.kaiharimoto.mastertool.core.world.WorldStats
import kotlin.math.roundToInt

/**
 * Ai's misplays beside the person's, by the same judge (wave 1, 2026-11; the red team: "better than you" could not be
 * measured). One reading, so every place that shows it says the same: only reviewed replays where the person and Ai met,
 * Ai's decisions the language model's own (never the app's search playing its seat) made on what its seat could see; each
 * side's mistakes and blunders per 100 decisions judged, with its range and how many were judged at all; and a sign test
 * over the replays — "fewer than yours" only when it says so.
 */
object AiBesideYou {
    data class Side(val judged: Int, val total: Int, val misplays: Int, val inaccuracies: Int, val drop: Double) {
        /** Mistakes and blunders per 100 decisions judged. */
        val rate: Double get() = if (judged == 0) 0.0 else misplays * 100.0 / judged

        /** The rate's 95 % range (Wilson), per 100. */
        val range: Pair<Double, Double> get() = WorldStats.wilson(misplays, judged.coerceAtLeast(1)).let { (lo, hi) -> lo * 100 to hi * 100 }

        val meanDrop: Double get() = if (judged == 0) 0.0 else drop / judged
    }

    /** The reading: both sides, the replays both played in, in how many each had the lower rate, and the sign test's p. */
    data class Reading(val ai: Side, val you: Side, val replays: Int, val aiLower: Int, val youLower: Int, val p: Double) {
        /** Whether Ai's rate is lower than the person's beyond doubt: the sign test, or ranges apart. */
        val aiFewer: Boolean get() = ai.judged > 0 && you.judged > 0 && ai.rate < you.rate && (p < 0.05 || ai.range.second < you.range.first)
        val youFewer: Boolean get() = ai.judged > 0 && you.judged > 0 && you.rate < ai.rate && (p < 0.05 || you.range.second < ai.range.first)
    }

    /** Ai's decision that counts: the model's own, on what its seat could see. Older reviews say neither, and do not count. */
    fun aisOwn(j: Judged): Boolean = j.by == Provenance.AI && j.engine == null && j.knows == DuelBrief.SELF

    fun read(books: List<ReviewBook>): Reading? {
        val met = books.filter { b -> b.decisions.any { it.by == Provenance.PERSON } && b.decisions.any(::aisOwn) }
        if (met.isEmpty()) return null
        fun side(of: (Judged) -> Boolean): Side {
            val all = met.flatMap { b -> b.decisions.filter(of) }
            val judged = all.filter { it.judged }
            return Side(
                judged.size, all.size,
                judged.count { it.mark == Mark.MISTAKE.name || it.mark == Mark.BLUNDER.name },
                judged.count { it.mark == Mark.INACCURACY.name },
                judged.sumOf { it.drop },
            )
        }
        var aiLower = 0
        var youLower = 0
        for (b in met) {
            fun rate(of: (Judged) -> Boolean): Double? {
                val j = b.decisions.filter { of(it) && it.judged }
                if (j.isEmpty()) return null
                return j.count { it.mark == Mark.MISTAKE.name || it.mark == Mark.BLUNDER.name }.toDouble() / j.size
            }
            val a = rate(::aisOwn) ?: continue
            val y = rate { it.by == Provenance.PERSON } ?: continue
            if (a < y) aiLower++ else if (y < a) youLower++
        }
        return Reading(side(::aisOwn), side { it.by == Provenance.PERSON }, met.size, aiLower, youLower, PairedMath.mcnemar(aiLower, youLower))
    }

    /** The reading in words, with [aiName] for Ai and the counts behind every number. */
    fun words(r: Reading, aiName: String = "Ai"): String {
        fun side(s: Side) = "${per(s.rate)} mistakes and blunders per 100 decisions (95 % range ${per(s.range.first)}–${per(s.range.second)}), " +
            "${s.judged} of ${s.total} judged"
        val verdict = when {
            r.aiFewer -> "$aiName misplays less than you"
            r.youFewer -> "You misplay less than $aiName"
            else -> "No difference the reviews can see yet"
        }
        return "$verdict, over ${r.replays} reviewed duel${if (r.replays == 1) "" else "s"} you played against each other. " +
            "$aiName: ${side(r.ai)}. You: ${side(r.you)}. $aiName's rate was the lower in ${r.aiLower}, yours in ${r.youLower}" +
            " (sign test p ${(r.p * 1000).roundToInt() / 1000.0})."
    }

    private fun per(x: Double): String = ((x * 10).roundToInt() / 10.0).toString()
}
