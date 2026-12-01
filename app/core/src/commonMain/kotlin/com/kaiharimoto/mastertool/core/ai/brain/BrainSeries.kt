package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import com.kaiharimoto.mastertool.core.duel.record.DuelResult

/**
 * Ai vs Ai with its brain against without (W.6b, `W.md` §12.10): the deck's seat in Ai vs Ai matches, one arm with its
 * guide, playbook and study tools and one without (`ResultSeat.noBrain`), **paired by deal** — the same seed, seat and
 * opponent deck — so the deal's luck cancels. The difference in wins with its 95 % range (Newcombe) and McNemar's p; the
 * pairs counted and the unpaired games said, never folded in. Read from the records; nothing here plays.
 */
object BrainSeries {
    data class Reading(val pairs: Int, val both: Int, val onlyWith: Int, val onlyWithout: Int, val neither: Int, val unpaired: Int) {
        /** With minus without, in wins per game. */
        val difference: Double get() = if (pairs == 0) 0.0 else (onlyWith - onlyWithout).toDouble() / pairs
        val range: Pair<Double, Double> get() = PairedMath.newcombe(both, onlyWithout, onlyWith, neither)
        val p: Double get() = PairedMath.mcnemar(onlyWithout, onlyWith)

        fun words(): String = if (pairs == 0) {
            "not measured — no deal has been played both with the brain and without" + if (unpaired > 0) " ($unpaired games unpaired)." else "."
        } else {
            "Ai vs Ai with its brain against without, on $pairs deals played both ways: ${PairedMath.points(difference)} points of " +
                "wins (95 % ${PairedMath.points(range.first)} to ${PairedMath.points(range.second)}), McNemar p ${(p * 1000).toInt() / 1000.0}" +
                (if (unpaired > 0) "; $unpaired games unpaired, not counted." else ".")
        }
    }

    /** [results]' Ai vs Ai games of [deck], paired by seed, seat and opponent deck. */
    fun read(results: List<DuelResult>, deck: String): Reading {
        data class Arm(val key: String, val withBrain: Boolean, val won: Boolean)
        val arms = results.filter { it.kind == DuelResult.AI_VS_AI && !it.whatIf && it.seed != null && it.winner != null }.mapNotNull { r ->
            val seat = r.seats.indexOfFirst { it.deckId == deck }.takeIf { it >= 0 } ?: return@mapNotNull null
            val other = r.seats.getOrNull(1 - seat)?.deckId.orEmpty()
            Arm("${r.seed}|$seat|$other", !r.seats[seat].noBrain, r.winner == seat)
        }
        var both = 0; var onlyWith = 0; var onlyWithout = 0; var neither = 0; var unpaired = 0
        arms.groupBy { it.key }.values.forEach { g ->
            val w = g.firstOrNull { it.withBrain }
            val wo = g.firstOrNull { !it.withBrain }
            if (w == null || wo == null) {
                unpaired += g.size
                return@forEach
            }
            unpaired += g.size - 2
            when {
                w.won && wo.won -> both++
                w.won -> onlyWith++
                wo.won -> onlyWithout++
                else -> neither++
            }
        }
        return Reading(both + onlyWith + onlyWithout + neither, both, onlyWith, onlyWithout, neither, unpaired)
    }
}
