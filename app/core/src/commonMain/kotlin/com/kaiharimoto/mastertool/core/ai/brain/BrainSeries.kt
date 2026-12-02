package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import com.kaiharimoto.mastertool.core.duel.record.DuelResult

/**
 * Ai vs Ai with its brain against without (W.6b, `W.md` §12.10): the deck's seat in Ai vs Ai matches, one arm with its
 * guide, playbook and study tools and one without (`ResultSeat.noBrain`), **paired by deal** — the same seed, seat and
 * opponent deck — so the deal's luck cancels. The difference in wins with its 95 % range (Newcombe) and McNemar's p; the
 * pairs counted and the unpaired games said, never folded in. Read from the records; nothing here plays.
 *
 * **Complete pairs only.** A deal played one way is unpaired and left out. A W.6b series ended short (stopped by the person,
 * who watches the matches, or ended by a match that could not start) is said beside the number: a stop chosen while
 * watching is optional stopping and can flatter either arm. Nothing decides on this reading today; a verdict or a switch
 * that ever does must count only series played to their end ([Reading.short] empty for those it reads).
 */
object BrainSeries {
    data class Reading(
        val pairs: Int,
        val both: Int,
        val onlyWith: Int,
        val onlyWithout: Int,
        val neither: Int,
        val unpaired: Int,
        /** Each W.6b series behind it that ended short: its complete pairs and the pairs it planned. */
        val short: List<Pair<Int, Int>> = emptyList(),
        /** Games of a series played to its end that were drawn (a limit), whose deals pair nothing: said, never "stopped". */
        val drawn: Int = 0,
    ) {
        /** With minus without, in wins per game. */
        val difference: Double get() = if (pairs == 0) 0.0 else (onlyWith - onlyWithout).toDouble() / pairs
        val range: Pair<Double, Double> get() = PairedMath.newcombe(both, onlyWithout, onlyWith, neither)
        val p: Double get() = PairedMath.mcnemar(onlyWithout, onlyWith)

        fun words(): String = if (pairs == 0) {
            "not measured — no deal has been played both with the brain and without" + if (unpaired > 0) " ($unpaired games unpaired)." else "."
        } else {
            "Ai vs Ai with its brain against without, on $pairs deals played both ways: ${PairedMath.points(difference)} points of " +
                "wins (95 % ${PairedMath.points(range.first)} to ${PairedMath.points(range.second)}), McNemar p ${(p * 1000).toInt() / 1000.0}" +
                (if (unpaired > 0) "; $unpaired games unpaired, not counted." else ".") + shortWords()
        }

        private fun shortWords(): String = (if (short.isEmpty()) "" else {
            " " + short.joinToString("; ") { (k, n) -> "stopped at $k of $n pairs" }.replaceFirstChar { it.uppercase() } +
                ": read with care, a stop chosen while watching can flatter either arm."
        }) + (if (drawn == 0) "" else " $drawn ${if (drawn == 1) "game was" else "games were"} drawn at a limit; ${if (drawn == 1) "its deal pairs" else "their deals pair"} nothing.")
    }

    /**
     * [results]' Ai vs Ai games of [deck], paired by seed, seat and opponent deck. [playing] is the series still being
     * played ([BrainPairs.tag]), not said to be short while it goes on.
     */
    fun read(results: List<DuelResult>, deck: String, playing: String? = null): Reading {
        data class Arm(val key: String, val withBrain: Boolean, val won: Boolean, val series: String?)
        // Every game of a series played, a draw too, by its deal and arm: a series is short only when games are missing.
        val played = HashMap<String, MutableSet<String>>()
        results.filter { it.kind == DuelResult.AI_VS_AI && !it.whatIf && it.seed != null && it.series != null }.forEach { r ->
            val seat = r.seats.indexOfFirst { it.deckId == deck }.takeIf { it >= 0 } ?: return@forEach
            played.getOrPut(r.series!!) { HashSet() } += "${r.seed}|${r.seats[seat].noBrain}"
        }
        val drawn = results.count { it.kind == DuelResult.AI_VS_AI && !it.whatIf && it.seed != null && it.winner == null && it.series != null && it.series != playing && it.seats.any { s -> s.deckId == deck } }
        val arms = results.filter { it.kind == DuelResult.AI_VS_AI && !it.whatIf && it.seed != null && it.winner != null }.mapNotNull { r ->
            val seat = r.seats.indexOfFirst { it.deckId == deck }.takeIf { it >= 0 } ?: return@mapNotNull null
            val other = r.seats.getOrNull(1 - seat)?.deckId.orEmpty()
            Arm("${r.seed}|$seat|$other", !r.seats[seat].noBrain, r.winner == seat, r.series)
        }
        var both = 0; var onlyWith = 0; var onlyWithout = 0; var neither = 0; var unpaired = 0
        val complete = HashMap<String, Int>()
        arms.groupBy { it.key }.values.forEach { g ->
            val w = g.firstOrNull { it.withBrain }
            val wo = g.firstOrNull { !it.withBrain }
            if (w == null || wo == null) {
                unpaired += g.size
                return@forEach
            }
            unpaired += g.size - 2
            if (w.series != null && w.series == wo.series) complete[w.series] = (complete[w.series] ?: 0) + 1
            when {
                w.won && wo.won -> both++
                w.won -> onlyWith++
                wo.won -> onlyWithout++
                else -> neither++
            }
        }
        // Every series of this deck's games, planned against what was played (draws included); the one still playing left out.
        // A series with every game played is never "stopped", whatever its draws (the review of the brain's finish).
        val short = played.keys.filter { it != playing }.mapNotNull { tag ->
            val n = BrainPairs.planned(tag) ?: return@mapNotNull null
            val k = complete[tag] ?: 0
            if (played.getValue(tag).size < 2 * n) k to n else null
        }
        return Reading(both + onlyWith + onlyWithout + neither, both, onlyWith, onlyWithout, neither, unpaired, short, drawn)
    }
}
