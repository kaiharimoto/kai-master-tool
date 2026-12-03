package com.kaiharimoto.mastertool.core.ai.swarm.rate

import kotlinx.serialization.Serializable

/**
 * One measurement toward a part's rating (Phase X, `X.md` §7.4): what it measured, its value and range on 0–1, how many
 * things it rests on, and the [source] that resolves it — a check set, a series id, a ledger read, a journal range.
 */
@Serializable
data class Reading(val what: String, val value: Double, val low: Double, val high: Double, val n: Int, val source: String, val at: Long = 0) {
    companion object {
        const val COVERAGE = "coverage"
        const val CHECKED = "checked"
        const val SERIES = "series"
        const val GAMES = "games"
        const val MISPLAYS = "misplays"
        const val STRESS = "stress"
        const val HELD_UP = "held-up"
        const val TEACH_BACK = "teach-back"
    }
}

/** A part's competency: a point with its 80 % range, measured or the planner's estimate, and the readings behind it. */
@Serializable
data class Rating(
    val part: String,
    val low: Double,
    val point: Double,
    val high: Double,
    val kind: String = ESTIMATE,
    val readings: List<Reading> = emptyList(),
    val at: Long = 0,
    /** The planner's estimate kept as a note once a measurement exists (it never moves the number then). */
    val note: String = "",
) {
    companion object {
        const val MEASURED = "measured"
        const val ESTIMATE = "estimate"
    }
}

/**
 * A part's rating, combined from its readings by code (`X.md` §7.4). The objective it serves is one question: can kai read
 * the guide and win a regional with this deck? **The sealed exam is not a reading** — nothing here imports `core/ai/exam`
 * (`SwarmLawTest`).
 */
object Competency {
    /** An estimate's range is never narrower than this either side, and its point never above [ESTIMATE_CAP]. */
    const val ESTIMATE_HALF = 0.25
    const val ESTIMATE_CAP = 0.5

    /**
     * [readings] combined: the lower of coverage and the n-weighted mean of the rest; the range the widest of what it rests
     * on. With coverage only, at most coverage. With nothing measured, the planner's [estimate] stands in, capped and wide;
     * with one measured reading, the estimate is dropped from the number and kept as a note.
     */
    fun combine(part: String, readings: List<Reading>, now: Long, estimate: Pair<Double, String>? = null): Rating {
        val measured = readings.filter { it.n > 0 }
        if (measured.isEmpty()) {
            val e = estimate ?: return Rating(part, 0.0, 0.0, 1.0, Rating.ESTIMATE, emptyList(), now)
            val p = e.first.coerceIn(0.0, ESTIMATE_CAP)
            return Rating(part, (p - ESTIMATE_HALF).coerceAtLeast(0.0), p, (p + ESTIMATE_HALF).coerceAtMost(1.0), Rating.ESTIMATE, emptyList(), now, e.second)
        }
        val coverage = measured.filter { it.what == Reading.COVERAGE }
        val rest = measured.filter { it.what != Reading.COVERAGE }
        val cov = coverage.maxByOrNull { it.at }
        val mean = if (rest.isEmpty()) null else rest.sumOf { it.value * it.n } / rest.sumOf { it.n }
        val point = listOfNotNull(cov?.value, mean).minOrNull() ?: 0.0
        val low = minOf(measured.minOf { it.low }, point)
        val high = maxOf(measured.maxOf { it.high }, point)
        return Rating(part, low.coerceIn(0.0, 1.0), point.coerceIn(0.0, 1.0), high.coerceIn(0.0, 1.0), Rating.MEASURED, measured, now, estimate?.second.orEmpty())
    }

    /**
     * The next rating from [prev] and [readings] (`X.md` §7.4): **a rating rises only on a new reading** — with none newer than
     * [prev]'s time, the result is capped at [prev]. Words, a Keep count or a longer chapter move nothing.
     */
    fun next(prev: Rating?, part: String, readings: List<Reading>, now: Long, estimate: Pair<Double, String>? = null): Rating {
        val r = combine(part, readings, now, estimate)
        if (prev == null) return r
        val newer = readings.any { it.at > prev.at }
        if (newer || r.point <= prev.point) return r
        return r.copy(low = minOf(r.low, prev.low), point = prev.point, high = minOf(r.high, prev.high).coerceAtLeast(prev.point))
    }

    /** "Can kai play it from the guide": covered, grounded and followable, each measured (`X.md` §7.4). */
    data class Readiness(val covered: Boolean, val grounded: Boolean, val followable: Boolean) {
        val ready: Boolean get() = covered && grounded && followable
        val missing: List<String> get() = listOfNotNull(
            "not every target is in the guide".takeIf { !covered },
            "not every claim it cites is kept and checked".takeIf { !grounded },
            "a teach-back has not passed".takeIf { !followable },
        )
    }

    /** Whether [r] is ready: an estimate never is. */
    fun readiness(r: Rating, covered: Boolean, grounded: Boolean, teachBackPassed: Boolean): Readiness =
        if (r.kind == Rating.ESTIMATE) Readiness(false, false, false) else Readiness(covered, grounded, teachBackPassed)
}
