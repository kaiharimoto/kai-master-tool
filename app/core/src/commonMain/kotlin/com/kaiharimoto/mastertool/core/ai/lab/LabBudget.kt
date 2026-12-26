package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.memory.GuideBudget
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.serialization.Serializable

/**
 * What a lab run may spend (AUTONOMY A6: budgets in code). The numbers are kai's: [LabPrefs] on this device, changed in
 * Settings alone — never by a variant, never by Ai (internal), never by the operator (`OperatorReach.REFUSED_PREFS`).
 *
 * Tokens count every kind (read, cached, written): a run that loops costs rounds whatever the cache saves. Dollars are at list
 * price where the app knows the model's ([com.kaiharimoto.mastertool.core.ai.providers.Prices]), else not counted, and the
 * token caps alone hold.
 */
@Serializable
data class LabPrefs(
    /** The most one run may spend, in tokens of every kind. */
    val runTokens: Long = RUN_TOKENS,
    /** The most one run may spend at list price, in US cents. */
    val runCents: Int = RUN_CENTS,
    /** The most the lab may spend in a day (this device's local day), in tokens of every kind. */
    val dayTokens: Long = DAY_TOKENS,
    /** The most the lab may spend in a day at list price, in US cents. */
    val dayCents: Int = DAY_CENTS,
    /**
     * kai's yes to trials on this computer (the orchestrator, 2026-12-08: no trial runs until kai approves the budget). Off by
     * default: no run starts without it ([LabBudget.startRefusal]), and only Settings › The harness lab turns it on.
     */
    val allowed: Boolean = false,
    /** The most the lab may spend in all, at list price, in US cents: kai's $20 for the trials (2026-12-08). */
    val totalCents: Int = TOTAL_CENTS,
) {
    companion object {
        const val RUN_TOKENS = 8_000_000L
        const val RUN_CENTS = 200
        const val DAY_TOKENS = 60_000_000L
        const val DAY_CENTS = 1_000
        const val TOTAL_CENTS = 2_000
    }
}

object LabBudget {
    /** The most rounds any arm may take, whatever its variant says: Deep's shipped write run (120 × 2). */
    const val MAX_ROUNDS = 240

    /** Every token a usage counts. */
    fun tokens(u: Usage): Long = u.input + u.output + u.cacheRead + u.cacheWrite

    /** Why nothing runs before kai's yes ([LabPrefs.allowed]). */
    const val NOT_ALLOWED = "kai has not allowed trials on this computer yet: Settings › The harness lab › Allow trials. Nothing runs before that."

    /** A day's spend so far, kept in `lab/spend.json` by local date, and everything the lab has spent ([allTokens], [allCents]), never reset. */
    @Serializable
    data class Day(val date: String = "", val tokens: Long = 0, val cents: Double = 0.0, val allTokens: Long = 0, val allCents: Double = 0.0)

    /**
     * Why a run may not start now, or null: the day's spend with one more whole run would pass the day's cap. A run is
     * judged whole before it starts, so a day never ends over its cap by more than what was already spent.
     */
    fun startRefusal(prefs: LabPrefs, day: Day): String? = when {
        !prefs.allowed -> NOT_ALLOWED
        day.tokens + prefs.runTokens > prefs.dayTokens ->
            "The lab's day: ${grouped(day.tokens)} of ${grouped(prefs.dayTokens)} tokens spent, and a run may take ${grouped(prefs.runTokens)}. It waits for tomorrow, or kai's Settings."
        day.cents + prefs.runCents > prefs.dayCents ->
            "The lab's day: ${dollars(day.cents)} of ${dollars(prefs.dayCents.toDouble())} spent at list price, and a run may take ${dollars(prefs.runCents.toDouble())}. It waits for tomorrow, or kai's Settings."
        // kai's total: a run is reserved whole, so the lab never ends over it.
        day.allCents + prefs.runCents > prefs.totalCents ->
            "The lab's total: ${dollars(day.allCents)} of ${dollars(prefs.totalCents.toDouble())} spent at list price, and a run may take ${dollars(prefs.runCents.toDouble())}. Nothing more runs unless kai raises it in Settings."
        else -> null
    }

    /** Why a run must stop now, or null: it has spent [spent] tokens and [cents] at list price (null when unpriced). */
    fun stopRefusal(prefs: LabPrefs, spent: Usage, cents: Double?): String? = when {
        tokens(spent) >= prefs.runTokens -> "The run's budget: ${grouped(tokens(spent))} of ${grouped(prefs.runTokens)} tokens."
        cents != null && cents >= prefs.runCents -> "The run's budget: ${dollars(cents)} of ${dollars(prefs.runCents.toDouble())} at list price."
        else -> null
    }

    /** [day] with [spent] added, rolled over to [today] when the date changed. */
    fun add(day: Day, today: String, spent: Usage, cents: Double?): Day {
        val base = if (day.date == today) day else Day(today, allTokens = day.allTokens, allCents = day.allCents)
        return base.copy(
            tokens = base.tokens + tokens(spent), cents = base.cents + (cents ?: 0.0),
            allTokens = base.allTokens + tokens(spent), allCents = base.allCents + (cents ?: 0.0),
        )
    }

    /** What a day's record reads as on [today]: its day's spend once the date has passed, the lab's whole spend always. */
    fun on(day: Day, today: String): Day = if (day.date == today) day else Day(today, allTokens = day.allTokens, allCents = day.allCents)

    private fun grouped(n: Long): String = GuideBudget.grouped(n)

    private fun dollars(cents: Double): String = "$" + (kotlin.math.round(cents) / 100.0).let { d ->
        val whole = d.toLong()
        val c = kotlin.math.round((d - whole) * 100).toLong()
        "$whole.${c.toString().padStart(2, '0')}"
    }
}
