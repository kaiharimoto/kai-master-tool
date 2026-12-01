package com.kaiharimoto.mastertool.core.ai.usage

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook

/**
 * What Ai's runs used (Phase O, O.2; `docs/phases/O.md` §7.5), read from this device's traces — every run of Ai is one
 * (`tracedFor`). Pure: the app hands in the traces and the time.
 *
 * Two readings, kept apart because they mean different things:
 * - **[api]**: an API connection's use in dollars, at list prices ([Prices], dated), per day and per week. The provider's
 *   bill is the truth; this is "≈", and a model the price table does not hold is counted in tokens and said to be unpriced.
 * - **[plan]**: a plan's command-line app's use, as the app's own tally: rounds and tokens per rolling five hours and week.
 *   A plan's limit is the provider's, in its own units; this tally is an estimate of how hard the app has leaned on it,
 *   said as one, until a reading from the app itself (`PlanUsage`) stands beside it.
 *
 * The traces are kept [TraceBook.KEEP_DAYS] days, so nothing older than that is counted.
 */
object Spend {
    const val HOUR = 60 * 60_000L
    const val DAY = 24 * HOUR
    const val WEEK = 7 * DAY

    /** One stretch of time's use on one kind of connection. */
    data class Window(
        val runs: Int = 0,
        val rounds: Int = 0,
        val usage: Usage = Usage(),
        /** Dollars at list prices for the runs that could be priced. */
        val dollars: Double = 0.0,
        /** Runs with tokens but no price: their dollars are not in [dollars]. */
        val unpriced: Int = 0,
    ) {
        operator fun plus(t: RunTrace): Window = Window(
            runs + 1,
            rounds + t.rounds.size,
            usage + t.usage,
            dollars + (t.costUsd ?: 0.0),
            unpriced + if (t.costUsd == null && t.usage.read + t.usage.output > 0) 1 else 0,
        )
    }

    /** An API connection's use: by [provider] (and [model] when given), the last day and the last week. */
    data class Api(val provider: String, val model: String?, val day: Window, val week: Window)

    /** A plan's use as the app counted it: the last five hours and the last week. */
    data class Plan(val provider: String, val fiveHours: Window, val week: Window)

    /** Whether runs on [provider] go through a plan's command-line app. */
    fun isPlan(provider: String): Boolean = Providers.byId(provider)?.wire.let { it == Wire.CLAUDE_CLI || it == Wire.CODEX_CLI }

    fun api(traces: List<RunTrace>, now: Long, provider: String, model: String? = null): Api {
        val mine = traces.filter { it.provider == provider && (model == null || it.model == model) }
        return Api(provider, model, window(mine, now, DAY), window(mine, now, WEEK))
    }

    fun plan(traces: List<RunTrace>, now: Long, provider: String): Plan {
        val mine = traces.filter { it.provider == provider }
        return Plan(provider, window(mine, now, 5 * HOUR), window(mine, now, WEEK))
    }

    /** The runs that began within [span] before [now] (a run is counted when it began). */
    fun window(traces: List<RunTrace>, now: Long, span: Long): Window =
        traces.filter { it.started in (now - span + 1)..now }.fold(Window()) { w, t -> w + t }

    /** In words: "≈ $12.30 this week, at list prices (Oct 2026)", with what could not be priced. */
    fun words(w: Window, period: String): String = when {
        w.runs == 0 -> "Nothing $period."
        else -> buildString {
            append("≈ ${Prices.dollars(w.dollars)} $period, at list prices (${Prices.AS_OF})")
            if (w.unpriced > 0) append("; ${w.unpriced} run${if (w.unpriced == 1) "" else "s"} on a model with no price, counted in tokens only")
            append(" · ${w.runs} run${if (w.runs == 1) "" else "s"}, ${w.rounds} rounds")
        }
    }

    /** A plan's tally in words, said as the estimate it is. */
    fun planWords(p: Plan): String =
        "By the app's own count (an estimate, not the plan's meter): ${p.fiveHours.rounds} rounds in the last five hours, " +
            "${p.week.rounds} this week (${p.week.runs} runs, ${p.week.usage.read + p.week.usage.output} tokens)."
}
