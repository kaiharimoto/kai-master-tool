package com.kaiharimoto.mastertool.core.ai.crew

/**
 * A crew's budget, measured (Phase O, O.2; `docs/phases/O.md` §8.3): how much of its [RunBudget] it has used, as a share,
 * from the log and the clock — code, never a model's word. [CrewEngine] reads it after every model call, before every tool
 * and on a timer, asks the person once at [ASK_AT], and stops the crew at 1.
 *
 * **It fails closed.** A dollar budget with a call the app cannot price, or a plan budget with no reading of the plan, is
 * a budget that cannot be read — and a budget that cannot be read is spent: the crew stops and says why. The start
 * dialog refuses such a budget before it begins; this is the guard if it changes under a run.
 */
class CrewBudget(
    val budget: RunBudget,
    /** When the crew began, for a clock budget. */
    val started: Long,
    /** The plan's week used when it began, in percent 0–100, for a plan budget. */
    val planAtStart: Double? = null,
) {
    /** One measure: the share used (0 is nothing, 1 the whole budget), or null when it cannot be read, with why. */
    data class Measure(val used: Double?, val why: String = "")

    /**
     * The share used now. [entries] are the crew's log (its SPENT entries are summed); [planNow] is the latest reading of the
     * plan's week in percent, or null when none could be made.
     */
    fun measure(entries: List<CrewEntry>, now: Long, planNow: Double? = null): Measure {
        val spends = entries.filter { it.kind == CrewEntry.SPENT }
        val unpriced = spends.any { it.costUsd == null && (it.input + it.output + it.cacheRead + it.cacheWrite) > 0 }
        return measure(spends.sumOf { it.costUsd ?: 0.0 }, unpriced, now, planNow)
    }

    /** The share used from totals: [dollars] spent, [unpriced] when a call could not be priced. */
    fun measure(dollars: Double, unpriced: Boolean, now: Long, planNow: Double? = null): Measure {
        val b = budget.sanitised()
        return when (b.kind) {
            RunBudget.CLOCK -> Measure((now - started).coerceAtLeast(0).toDouble() / (b.minutes * 60_000.0))
            RunBudget.DOLLARS ->
                if (unpriced) Measure(null, "a call's price could not be worked out, so the dollars spent cannot be counted")
                else Measure(dollars / b.dollars)
            RunBudget.PLAN -> {
                val from = planAtStart
                when {
                    from == null || planNow == null -> Measure(null, "the plan's use could not be read")
                    // The week began again under the run: what it used is at least what the new week shows.
                    planNow < from -> Measure(planNow / b.planPercent)
                    else -> Measure((planNow - from) / b.planPercent)
                }
            }
            else -> Measure(0.0)
        }
    }

    /** The words of a stop: "Its budget of 30 minutes is spent." */
    fun spentWords(m: Measure): String = if (m.used == null) "Its budget of ${budget.words} can no longer be measured: ${m.why}." else "Its budget of ${budget.words} is spent."

    /** The words of the one question at [ASK_AT]. */
    fun askWords(m: Measure): String = "The swarm has used ${((m.used ?: 1.0) * 100).toInt()} % of its budget of ${budget.words}. Go on to the end of it?"

    companion object {
        /** The share at which the person is asked, once, whether to go on. */
        const val ASK_AT = 0.8

        /** After a stop, a task's model calls before it is cut: the one it is in and the one that writes its report. */
        const val GRACE_ROUNDS = 2

        /** After a stop, how long a task may take to write its report before it is cut. */
        const val GRACE_MS = 3 * 60_000L

        /** How often the engine reads a clock or plan budget while nothing else happens. */
        const val TICK_MS = 15_000L
    }
}
