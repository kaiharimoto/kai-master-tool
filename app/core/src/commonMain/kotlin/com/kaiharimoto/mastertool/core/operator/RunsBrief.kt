package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import kotlin.math.roundToLong

/**
 * `desk_runs brief:true` (`docs/operator/REDTEAM.md` S2, IMPROVEMENTS #9): a crew's state in one compact read. One line for
 * the crew, then one a task — role, model served, state, minutes, spend, the part it is on, its last progress or its end's
 * reason — and never a brief or a report, which a full read gives. Pure, so its size is held by a test.
 */
object RunsBrief {
    const val PROGRESS = 80
    const val WHY = 140

    /** The crew [conversation] as [s] folds it, at [now]. */
    fun crew(conversation: String, s: CrewSnapshot, now: Long): String = buildString {
        val counts = s.tasks.groupingBy { it.state.word }.eachCount().entries.joinToString(", ") { "${it.value} ${it.key}" }
        append("crew $conversation · ").append(if (s.over) "over" else if (s.tasks.any { !it.state.ended }) "working" else "idle")
        append(" · ${s.tasks.size} tasks").append(if (counts.isNotEmpty()) " ($counts)" else "")
        append(" · ").append(spend(s.spent.input + s.spent.output, s.spent.costUsd))
        s.limit?.let { append(" · ").append(it) }
        s.overWhy?.let { append(" · ended: ").append(one(it, WHY)) }
        s.asking?.let { append(" · budget asks: ").append(it.take(WHY)) }
        s.tasks.filter { it.state.ended && it.state != TaskState.DONE && it.why.isNotBlank() }.maxByOrNull { it.endedAt ?: 0 }
            ?.let { append(" · last error: ${it.id}: ").append(one(it.why, WHY)) }
        s.tasks.forEach { t ->
            append("\n- ${t.id} ${t.role} · ${t.state.word}")
            val model = t.served.ifBlank { t.model }
            if (model.isNotBlank()) append(" · ").append(model)
            if (t.spawnedAt > 0) append(" · ").append(minutes((t.endedAt ?: now) - t.spawnedAt)).append(" min")
            append(" · ").append(spend(t.spent.input + t.spent.output, t.spent.costUsd))
            if (t.part.isNotBlank()) append(" · part ").append(one(t.part, 40))
            when {
                t.waitingOn != null -> append(" · waiting on the person: ").append(one(t.waitingOn, PROGRESS))
                t.state.ended && t.why.isNotBlank() -> append(" · ").append(one(t.why, WHY))
                t.progress.isNotBlank() -> append(" · ").append(one(t.progress, PROGRESS))
            }
        }
    }

    /** A reason as a model may have written it: quoted, one line (the review of G2, 15). */
    private fun one(s: String, max: Int): String = OneLine.quoted(s, max)

    private fun minutes(ms: Long): String = (ms.coerceAtLeast(0) / 60_000.0).roundToLong().toString()

    private fun spend(tokens: Long, usd: Double?): String {
        val k = if (tokens >= 1000) "${(tokens / 100.0).roundToLong() / 10.0}k tok" else "$tokens tok"
        return if (usd == null) k else k + " $" + ((usd * 100).roundToLong() / 100.0)
    }
}
