package com.kaiharimoto.mastertool.core.ai.eval

import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import com.kaiharimoto.mastertool.core.world.WorldStats

/**
 * O.md §11's fan-out measure (2026-12): a crew — a lead that may send up to [SCOUTS] scouts out at once, each a look-only
 * loop of its own — against one loop alone, on the same Test scores items and **at the same budget**: each item's every
 * token read and written, lead and scouts together, held to [BUDGET], and an item past it graded as not passed whatever it
 * said. Graded by code, read as pairs like the advisor's trial ([PairedMath.mcnemar] on the items they split), with what a
 * passed item cost each arm. A route or preset becomes a default only on numbers like these.
 */
object CrewTrial {
    /** Each item's whole spend in tokens (read and written), lead and scouts together; the same for one loop. */
    const val BUDGET = 120_000L

    /** At most this many scouts at once, a call. */
    const val SCOUTS = 3

    const val ALPHA = 0.05

    /** The sets it runs: answers graded by code, words only — the advisor trial's. */
    val SETS = AdvisorTrial.SETS

    /** The lead's one extra tool: questions sent to scouts at once, their reports back. Offered in this trial alone. */
    val SPEC = ToolSpec(
        "scouts",
        "Sends up to $SCOUTS scouts out at once, each with one question and the look-up tools; their reports come back together. " +
            "Each sees only its question. Use it when parts of the question can be looked up apart.",
        schema { strings("questions", "One question a scout, in full: at most $SCOUTS", required = true) },
        ToolGroup.META,
        phase = 2,
    )

    /** What a run spent in tokens: everything read and written. */
    fun tokens(u: Usage): Long = u.read + u.output

    /** One arm's run: its items, its dollars at list prices (null when any model is unpriced), its tokens, scouts sent and items past the budget. */
    data class Arm(val label: String, val items: List<ItemOutcome>, val dollars: Double?, val tokens: Long, val scouts: Int = 0, val overBudget: Int = 0)

    enum class Call { CREW_BETTER, LOOP_BETTER, NO_DIFFERENCE }

    data class Reading(
        val n: Int,
        val passCrew: Int,
        val passLoop: Int,
        val rangeCrew: Pair<Double, Double>,
        val rangeLoop: Pair<Double, Double>,
        val onlyCrew: Int,
        val onlyLoop: Int,
        val p: Double,
        val perPassCrew: Double?,
        val perPassLoop: Double?,
        val scouts: Int,
        val overCrew: Int,
        val overLoop: Int,
        val unpaired: Int,
    ) {
        val call: Call
            get() = when {
                p >= ALPHA -> Call.NO_DIFFERENCE
                onlyCrew > onlyLoop -> Call.CREW_BETTER
                else -> Call.LOOP_BETTER
            }

        fun words(): List<String> = buildList {
            add("A swarm passed $passCrew of $n ${pct(rangeCrew)}; one loop passed $passLoop of $n ${pct(rangeLoop)}, each held to ${BUDGET / 1000}k tokens an item.")
            add("They split on ${onlyCrew + onlyLoop} items ($onlyCrew only the swarm, $onlyLoop only the loop): exact McNemar p ${fmt(p)}.")
            add(
                when (call) {
                    Call.CREW_BETTER -> "The swarm did better, shown at 95 %."
                    Call.LOOP_BETTER -> "One loop did better, shown at 95 %."
                    Call.NO_DIFFERENCE -> "No difference was shown at 95 % on these items: not the same, just not told apart."
                },
            )
            add("Per passed item: the swarm ${perPassCrew?.let(Prices::dollars) ?: "price unknown"}, one loop ${perPassLoop?.let(Prices::dollars) ?: "price unknown"}, at list prices.")
            add("The swarm sent $scouts scouts over $n items; past the budget: the swarm $overCrew, one loop $overLoop (each graded as not passed).")
            if (unpaired > 0) add("$unpaired items were graded in one arm only and are left out.")
        }
    }

    /** The two arms read as pairs, by item id. */
    fun read(crew: Arm, loop: Arm): Reading {
        val a = crew.items.associateBy { it.id }
        val b = loop.items.associateBy { it.id }
        val both = a.keys.intersect(b.keys)
        val n = both.size
        val passA = both.count { a.getValue(it).firstPass }
        val passB = both.count { b.getValue(it).firstPass }
        val onlyA = both.count { a.getValue(it).firstPass && !b.getValue(it).firstPass }
        val onlyB = both.count { !a.getValue(it).firstPass && b.getValue(it).firstPass }
        fun perPass(arm: Arm): Double? = arm.dollars?.let { d -> arm.items.count { it.firstPass }.takeIf { it > 0 }?.let { d / it } }
        return Reading(
            n, passA, passB, WorldStats.wilson(passA, n), WorldStats.wilson(passB, n), onlyA, onlyB, PairedMath.mcnemar(onlyA, onlyB),
            perPass(crew), perPass(loop), crew.scouts, crew.overBudget, loop.overBudget, (a.keys + b.keys).size - n,
        )
    }

    /** An item's outcome held to the budget: past it, not passed, whatever was said. */
    fun held(o: ItemOutcome, spent: Long): ItemOutcome =
        if (spent <= BUDGET) o else o.copy(passes = 0, firstPass = false, read = "past the budget (${spent / 1000}k tokens): " + o.read.take(160))

    private fun pct(r: Pair<Double, Double>) = "(${(r.first * 100).toInt()}–${kotlin.math.ceil(r.second * 100).toInt()} %)"

    private fun fmt(p: Double) = if (p < 0.001) "< 0.001" else (kotlin.math.round(p * 1000) / 1000.0).toString()
}
