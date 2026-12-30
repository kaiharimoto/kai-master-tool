package com.kaiharimoto.mastertool.core.ai.swarm.rate

import kotlinx.serialization.Serializable

/**
 * What one finished unit did to a part (`X.md` §7.5): the part's kind, the unit's kind, the hours it took and how far the
 * part's rating (its low end) rose. A unit whose drafts were all refused or undone gained nothing.
 */
@Serializable
data class UnitResult(val partKind: String, val unitKind: String, val hours: Double, val gain: Double, val at: Long = 0)

/**
 * How much a unit kind raises a kind of part per hour on this desk (`X.md` §7.5), read from the last [LAST] units of the
 * pair, with a [FLOOR] so a kind that has not worked yet is tried. Rejected work counts as an hour with no gain, so the swarm
 * moves off what the advisor keeps refusing.
 */
object Yield {
    const val LAST = 20
    const val FLOOR = 0.02
    /** What a pair never tried is taken to yield: enough to be tried, never more than one that measured well. */
    const val UNTRIED = 0.05

    fun of(results: List<UnitResult>, partKind: String, unitKind: String): Double {
        val mine = results.filter { it.partKind == partKind && it.unitKind == unitKind }.sortedBy { it.at }.takeLast(LAST)
        if (mine.isEmpty()) return UNTRIED
        val hours = mine.sumOf { it.hours.coerceAtLeast(0.05) }
        return (mine.sumOf { it.gain.coerceAtLeast(0.0) } / hours).coerceAtLeast(FLOOR)
    }
}

/**
 * Where the lanes go (`X.md` §7.5, D9): for each part `gap = 1 − rating.low`, and `gain per hour = weight × gap × yield`.
 * Lanes go to the highest gain, re-read as each unit ends; a tenth of the lanes, at least one, goes round-robin to the parts
 * with the fewest readings; a part not read for three cycles gets a measuring unit first; each unit queued on a part
 * multiplies its remaining gain by 0.7; the person's marks multiply it (`Steer`); the planner's admitted items get the
 * allocation's own gain × 1.5, at most a third of the lanes; a paused class halves the parts that produce it. **Marks change
 * where work goes, never a rating** — this reads ratings and never writes one.
 */
object Allocation {
    const val DIMINISH = 0.7
    const val PLANNER_BOOST = 1.5
    const val PLANNER_SHARE = 1.0 / 3
    const val STARVE_SHARE = 0.1
    const val STALE_CYCLES = 3

    /** The unit kinds that measure a part, by its kind: what a part not read for a while is given first. */
    val MEASURING: Map<String, String> = mapOf(
        Parts.PLAN to "teach-back", Parts.LINES to "check", Parts.DECISIONS to "check", Parts.RULINGS to "check",
        Parts.FIELD to "teach-back", Parts.MATCHUP to "series", Parts.SIDING to "series", Parts.GUIDE to "teach-back",
    )

    /** The unit kinds that write for a part, by its kind. */
    val WRITING: Map<String, List<String>> = mapOf(
        Parts.PLAN to listOf("chapter"), Parts.LINES to listOf("study-line"), Parts.DECISIONS to listOf("study-decision"),
        Parts.FIELD to listOf("opponent-read"), Parts.MATCHUP to listOf("matchup-study"), Parts.SIDING to listOf("matchup-study"),
        Parts.RULINGS to listOf("study-line"), Parts.GUIDE to listOf("chapter"),
    )

    /** One unit the allocation chose. */
    data class Choice(val part: String, val partKind: String, val unitKind: String, val gain: Double, val why: String, val planner: Boolean = false)

    /** A planner's admitted item, as the allocation weighs it. */
    data class Planned(val part: String, val unitKind: String, val target: String)

    data class Inputs(
        val parts: List<Part>,
        val ratings: Map<String, Rating>,
        val results: List<UnitResult>,
        /** Each part's multiplier from the person's marks (`Steer.multiplier`). */
        val marks: Map<String, Double> = emptyMap(),
        /** Units already queued or running, by part: each diminishes its part. */
        val busy: Map<String, Int> = emptyMap(),
        /** How many cycles since each part was last read. */
        val unread: Map<String, Int> = emptyMap(),
        val planned: List<Planned> = emptyList(),
        /** Part kinds whose class the person's checks paused. */
        val pausedKinds: Set<String> = emptySet(),
        /** The unit kinds this desk can run now. */
        val runnable: Set<String>,
        /** Whether writing units may start (the advisor's backlog, §5.4): if not, only measuring units go. */
        val writing: Boolean = true,
        /**
         * Whether [String] (a unit kind) can move part [Part] now (the X.4 review): a check with no line to check, say, cannot.
         * A kind that cannot is never chosen, however its gain reads.
         */
        val moves: (Part, String) -> Boolean = { _, _ -> true },
        /** The lanes the whole cycle has (every campaign's on this desk): what the starve and planner shares are of. */
        val cycleLanes: Int = 0,
        /** Units already queued this cycle for the fewest-readings share, and for the planner: their shares are of the cycle. */
        val starvedThisCycle: Int = 0,
        val plannedThisCycle: Int = 0,
        /** Units already chosen this cycle, by part: each diminishes its part as one in flight does (the X.4 review). */
        val chosenThisCycle: Map<String, Int> = emptyMap(),
        /** The parts that rest (`Rests`): no unit writes for one, and what measures it goes on. */
        val resting: Set<String> = emptySet(),
    )

    /** The part's gain per hour for [unitKind], before diminishing. */
    fun gain(p: Part, r: Rating?, unitKind: String, i: Inputs): Double {
        val gap = 1.0 - (r?.low ?: 0.0)
        var g = p.weight * gap * Yield.of(i.results, p.kind, unitKind)
        g *= i.marks[p.id] ?: 1.0
        if (p.kind in i.pausedKinds) g /= 2
        return g
    }

    /** [lanes] units chosen in order (`X.md` §7.5). */
    fun choose(i: Inputs, lanes: Int): List<Choice> {
        if (lanes <= 0) return emptyList()
        val out = ArrayList<Choice>()
        // In flight and already chosen this cycle both diminish a part: at one lane nothing is ever in flight when a lane is chosen.
        val busy = HashMap(i.busy)
        i.chosenThisCycle.forEach { (part, n) -> busy[part] = (busy[part] ?: 0) + n }
        fun dim(part: String) = power(DIMINISH, busy[part] ?: 0)
        fun take(c: Choice) { out += c; busy[c.part] = (busy[c.part] ?: 0) + 1 }
        val parts = i.parts.filter { (i.marks[it.id] ?: 1.0) > 0.0 }
        val total = maxOf(lanes, i.cycleLanes)
        // 1. A part not read for three cycles: a measuring unit before anything else of its own.
        parts.filter { (i.unread[it.id] ?: 0) >= STALE_CYCLES }.forEach { p ->
            val k = MEASURING[p.kind] ?: return@forEach
            if (out.size < lanes && can(p, k, i)) take(Choice(p.id, p.kind, k, gain(p, i.ratings[p.id], k, i), "not read for ${i.unread[p.id]} cycles"))
        }
        // 2. Never starved: a tenth of the cycle's lanes, at least one, round-robin to the parts with the fewest readings —
        // less what this cycle already gave them.
        val starve = (maxOf(1, (total * STARVE_SHARE).toInt()) - i.starvedThisCycle).coerceAtLeast(0)
        // Only parts a unit can work on now are offered (the X.4 review): a part with no runnable, movable kind is passed over
        // before the share is counted, so the slot is never lost to it.
        parts.filter { best(it, i) != null && busy[it.id] == null }
            .sortedWith(compareBy<Part>({ i.ratings[it.id]?.readings?.size ?: 0 }, { it.id })).take(starve).forEach { p ->
                if (out.size >= lanes) return@forEach
                val k = best(p, i) ?: return@forEach
                take(Choice(p.id, p.kind, k.first, k.second, FEWEST))
            }
        // 3. The planner's items: a third of the cycle's lanes, and at least one slot a cycle while it has an item to offer, so
        // at one or two lanes it is not paid for and never chosen. The first is taken outright, the rest compete at ×1.5.
        fun planned() = i.planned.mapNotNull { pl ->
            val p = parts.firstOrNull { it.id == pl.part } ?: return@mapNotNull null
            if (!can(p, pl.unitKind, i)) return@mapNotNull null
            Triple(p, pl.unitKind, gain(p, i.ratings[p.id], pl.unitKind, i) * PLANNER_BOOST * dim(p.id))
        }
        val plannerMost = (maxOf(if (i.planned.isEmpty()) 0 else 1, (total * PLANNER_SHARE).toInt()) - i.plannedThisCycle).coerceAtLeast(0)
        var plannerTaken = 0
        if (plannerMost > 0 && out.size < lanes) {
            planned().maxByOrNull { it.third }?.let { (p, k, g) ->
                take(Choice(p.id, p.kind, k, g, PLANNED, planner = true))
                plannerTaken++
            }
        }
        // 4. The rest by gain per hour, diminishing as each unit is queued on a part.
        while (out.size < lanes) {
            val candidates = parts.flatMap { p -> kindsFor(p, i).map { k -> Triple(p, k, gain(p, i.ratings[p.id], k, i) * dim(p.id)) } } +
                if (plannerTaken < plannerMost) planned().map { (p, k, g) -> Triple(p, "planner:$k", g) } else emptyList()
            val top = candidates.maxByOrNull { it.third } ?: break
            if (top.third <= 0.0) break
            val planner = top.second.startsWith("planner:")
            if (planner) plannerTaken++
            take(Choice(top.first.id, top.first.kind, top.second.removePrefix("planner:"), top.third, if (planner) PLANNED else "the largest gain per hour", planner))
        }
        return out
    }

    private fun kindsFor(p: Part, i: Inputs): List<String> =
        ((if (i.writing) WRITING[p.kind].orEmpty() else emptyList()) + listOfNotNull(MEASURING[p.kind])).filter { can(p, it, i) }

    private fun can(p: Part, kind: String, i: Inputs) = kind in i.runnable && i.moves(p, kind) && !(p.id in i.resting && kind in WRITING[p.kind].orEmpty())

    /** Why a unit was queued, as the log keeps it: the shares of a cycle are counted from these words. */
    const val FEWEST = "fewest readings"
    const val PLANNED = "the planner proposed it"

    private fun best(p: Part, i: Inputs): Pair<String, Double>? =
        kindsFor(p, i).map { it to gain(p, i.ratings[p.id], it, i) }.maxByOrNull { it.second }

    private fun power(b: Double, e: Int): Double {
        var r = 1.0
        repeat(e) { r *= b }
        return r
    }
}
