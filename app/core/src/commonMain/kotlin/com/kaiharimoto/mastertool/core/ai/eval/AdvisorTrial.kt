package com.kaiharimoto.mastertool.core.ai.eval

import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import com.kaiharimoto.mastertool.core.world.WorldStats

/**
 * O.3's measurement (`docs/phases/O.md` §11): a cheaper model that may `consult` a stronger advisor, against the stronger
 * model alone, on the same Test scores items — graded by code, never by either model's word. The two arms are read as
 * pairs: each item's first try in both, the items they split counted, and the exact McNemar test on that split
 * ([PairedMath.mcnemar], the one the Mapper and Shootout use) decides whether a difference was shown at all. Beside it, what
 * a passed item cost each arm at list prices (the advised arm's executor and advisor together) and how often the
 * executor asked.
 *
 * The models are families resolved from the connection's live list when a run starts ([EXECUTOR], [ADVISOR], [ALONE]:
 * the newest of each, as Agents' models resolves its routes), never ids written here. The live run is the
 * `AdvisorLiveTrial` test, behind [ENV]; CI runs the same code on scripted models.
 */
object AdvisorTrial {
    /** The env var that lets the live run spend: set it to 1, with an Anthropic key in `ANTHROPIC_API_KEY`. */
    const val ENV = "NEUE_LIVE_ADVISOR"

    const val EXECUTOR = "sonnet"
    const val ADVISOR = "opus"
    const val ALONE = "opus"

    /** Below this p the split is read as a difference; at or above, "no difference shown" — never "the same". */
    const val ALPHA = 0.05

    /** The sets it runs: answers graded by code, words only (a picture would measure sight, not advice). */
    val SETS = listOf(EvalSets.HAND_ODDS, EvalSets.RULINGS, EvalSets.CARD_TRUTH)

    /** One arm's run: each item's outcome, what it spent (null when any model in it has no price) and its consults. */
    data class Arm(val label: String, val items: List<ItemOutcome>, val dollars: Double?, val consults: Int = 0)

    enum class Call { ADVISED_BETTER, ALONE_BETTER, NO_DIFFERENCE }

    data class Reading(
        val n: Int,
        val passAdvised: Int,
        val passAlone: Int,
        val rangeAdvised: Pair<Double, Double>,
        val rangeAlone: Pair<Double, Double>,
        /** Items only the advised arm passed, and only the alone arm. */
        val onlyAdvised: Int,
        val onlyAlone: Int,
        val p: Double,
        val perPassAdvised: Double?,
        val perPassAlone: Double?,
        val consults: Int,
        /** Items one arm graded and the other did not (a stopped run): left out of every number above. */
        val unpaired: Int,
    ) {
        val call: Call
            get() = when {
                p >= ALPHA -> Call.NO_DIFFERENCE
                onlyAdvised > onlyAlone -> Call.ADVISED_BETTER
                else -> Call.ALONE_BETTER
            }

        fun words(advised: String, alone: String): List<String> = buildList {
            add("$advised passed $passAdvised of $n ${pct(rangeAdvised)}; $alone passed $passAlone of $n ${pct(rangeAlone)}.")
            add("They split on ${onlyAdvised + onlyAlone} items ($onlyAdvised only $advised, $onlyAlone only $alone): exact McNemar p ${fmt(p)}.")
            add(
                when (call) {
                    Call.ADVISED_BETTER -> "$advised did better, shown at 95 %."
                    Call.ALONE_BETTER -> "$alone did better, shown at 95 %."
                    Call.NO_DIFFERENCE -> "No difference was shown at 95 % on these items: not the same, just not told apart."
                },
            )
            add("Per passed item: $advised ${perPassAdvised?.let(Prices::dollars) ?: "price unknown"}, $alone ${perPassAlone?.let(Prices::dollars) ?: "price unknown"}, at list prices.")
            add("$advised asked its advisor $consults times over $n items.")
            if (unpaired > 0) add("$unpaired items were graded in one arm only and are left out.")
        }
    }

    /** The two arms read as pairs, by item id. */
    fun read(advised: Arm, alone: Arm): Reading {
        val a = advised.items.associateBy { it.id }
        val b = alone.items.associateBy { it.id }
        val both = a.keys.intersect(b.keys)
        val n = both.size
        val passA = both.count { a.getValue(it).firstPass }
        val passB = both.count { b.getValue(it).firstPass }
        val onlyA = both.count { a.getValue(it).firstPass && !b.getValue(it).firstPass }
        val onlyB = both.count { !a.getValue(it).firstPass && b.getValue(it).firstPass }
        // Dollars are the whole arm's; per passed item over the items it passed in the whole run, so a stopped arm is not flattered.
        fun perPass(arm: Arm): Double? = arm.dollars?.let { d -> arm.items.count { it.firstPass }.takeIf { it > 0 }?.let { d / it } }
        return Reading(
            n, passA, passB, WorldStats.wilson(passA, n), WorldStats.wilson(passB, n), onlyA, onlyB, PairedMath.mcnemar(onlyA, onlyB),
            perPass(advised), perPass(alone), advised.consults, (a.keys + b.keys).size - n,
        )
    }

    private fun pct(r: Pair<Double, Double>) = "(${(r.first * 100).toInt()}–${kotlin.math.ceil(r.second * 100).toInt()} %)"

    private fun fmt(p: Double) = if (p < 0.001) "< 0.001" else (kotlin.math.round(p * 1000) / 1000.0).toString()
}
