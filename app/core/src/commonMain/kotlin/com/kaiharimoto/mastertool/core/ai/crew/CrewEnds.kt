package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.web.OneLine

/**
 * Why a crew's work ended, in words for the diagnostic log and a note (kai, 2026-12: an overnight crew "failed part way and I
 * don't know why"). Names and reasons only — the crew's id, the task, its role, the connection's provider, the model, the
 * state and the end's own words ("Stalled: …", "Stopped: …", a `CrewFailure` word) — never a word of the conversation, a
 * brief or a report.
 */
object CrewEnds {
    /** The longest reason kept: a provider's message, not a page. */
    const val WHY_MAX = 240

    /**
     * One task's end, for `DiagnosticLog.event`: "crew c1 · task t3 (scout) on claude-code · claude-opus-5-5 · failed:
     * Stalled: nothing for 10 minutes." [provider] and [model] are the connection's; the served model wins over [model].
     */
    fun taskLine(crew: String, t: TaskView, provider: String, model: String): String {
        val ran = t.served.ifBlank { t.model.ifBlank { model.ifBlank { "its default" } } }
        // A task's reason may be a model's words: quoted, one line (the review of G2, 15).
        val why = t.why.trim()
        return "crew $crew · task ${t.id} (${t.role}) on ${provider.ifBlank { "?" }} · ${OneLine.of(ran)} · ${t.state.word}" +
            if (why.isNotEmpty()) ": ${OneLine.quoted(why, WHY_MAX)}" else ""
    }

    /**
     * Why the crew stopped short of finishing, or null when it finished (every task done): its budget's stop, else the
     * first task that failed, was stopped by the person or cut off, with how many ended that way.
     */
    fun stopped(s: CrewSnapshot): String? {
        s.limit?.let { return it }
        val short = s.tasks.filter { it.state == TaskState.FAILED || it.state == TaskState.CANCELLED || it.state == TaskState.STOPPED }
        if (short.isEmpty()) return null
        val first = short.first()
        val why = first.why.trim().let { if (it.isEmpty()) first.state.word else OneLine.quoted(it, WHY_MAX) }
        val more = short.size - 1
        return "${first.role} ${first.id} ${first.state.word}: $why" + if (more > 0) " (and $more more)" else ""
    }

    /** The crew's own end, for `DiagnosticLog.event`: finished, or stopped and why, with its tasks counted by state. */
    fun crewLine(crew: String, s: CrewSnapshot): String {
        val counts = s.tasks.groupingBy { it.state.word }.eachCount().entries.joinToString(", ") { "${it.value} ${it.key}" }
        val why = stopped(s)
        return "crew $crew " + (if (why == null) "finished" else "stopped: $why") + if (counts.isNotEmpty()) " · tasks $counts" else ""
    }
}
