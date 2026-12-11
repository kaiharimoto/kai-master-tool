package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.crew.CrewBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.ai.usage.PlanUsage
import com.kaiharimoto.mastertool.core.ai.usage.Spend
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.serialization.json.JsonObject

/**
 * `usage_status` (Phase O, O.2): what Ai's runs used, by connection, read from this device's traces ([Spend]) — an API's
 * dollars at dated list prices, a plan's use as the app counted it, said as an estimate ([PlanUsage.NONE_WORDS]) — and the
 * running crew's budget. Reading only.
 */
internal class AiUsageTools(private val ai: AiState) {
    suspend fun run(name: String, @Suppress("UNUSED_PARAMETER") i: JsonObject): MetaAnswer? {
        return when (name) {
            "usage_status" -> {
                val lines = usageLines(ai.traces.read(8), System.currentTimeMillis(), ai.prefs.connections) + crewLines()
                MetaAnswer(lines.joinToString("\n"), "Read what the runs used")
            }
            else -> null
        }
    }

    private fun crewLines(): List<String> {
        val s = ai.session?.id?.let { ai.crews.shown[it] } ?: return emptyList()
        val p = s.profile ?: return emptyList()
        return listOfNotNull(
            "This conversation's swarm runs under '${p.name}', with a budget of ${p.budget.words}.",
            s.asking?.let { "Waiting for the person: $it" },
            s.limit?.let { "$it" + if (s.overrun.output + s.overrun.read > 0) " Its reports took ${s.overrun.read + s.overrun.output} tokens more." else "" },
        )
    }

    companion object {
        /** Each connection's use in a line or two; pure but for the clock, for Settings › Ai › Usage too. */
        fun usageLines(traces: List<RunTrace>, now: Long, connections: List<AiConnection>): List<String> {
            if (connections.isEmpty()) return listOf("No connection is set up.")
            return connections.flatMap { c ->
                val name = c.label.ifBlank { c.provider + if (c.model.isNotBlank()) " · ${c.model}" else "" }
                if (Spend.isPlan(c.provider)) {
                    listOf("$name (a plan): ${PlanUsage.NONE_WORDS}", "  " + Spend.planWords(Spend.plan(traces, now, c.provider)))
                } else {
                    val s = Spend.api(traces, now, c.provider, c.model.ifBlank { null })
                    listOf("$name: " + Spend.words(s.week, "this week"), "  Today: " + Spend.words(s.day, "in the last 24 hours"))
                }
            } + "Spend is never refunded: Undo takes back writes, not what a run used."
        }

        /** The words of a budget's line in the crew's block. */
        fun budgetLine(budget: RunBudget, used: Double?): String = when {
            budget.sanitised().kind == RunBudget.NONE -> "No budget set."
            used == null -> "Budget ${budget.words}: cannot be measured."
            else -> "Budget ${budget.words}: ${(used * 100).toInt().coerceAtMost(999)} % used" + if (used >= CrewBudget.ASK_AT) " — near its end." else "."
        }
    }
}
