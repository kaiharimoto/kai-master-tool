package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.swarm.rate.Allocation
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Part
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Rating

/**
 * The board (Phase X, `X.md` §7.6): the parts with their ratings, gaps and the queue they imply, computed from the stores
 * only — what the planner and the progress chapter read. It also lists what blocks checks (field cards with no written
 * effect), the `REBASE` flags, and chapters behind their sources. Nothing of the exam is read (`SwarmLawTest`).
 */
data class GapBoard(
    val parts: List<Row>,
    val queue: List<Allocation.Choice>,
    val blockedCards: List<String> = emptyList(),
    val rebase: List<Int> = emptyList(),
    val behind: List<String> = emptyList(),
) {
    data class Row(val part: Part, val rating: Rating?, val gap: Double, val weighted: Double)

    /** The parts with the largest weighted gap: "Still weak" on the regional view. */
    fun weakest(k: Int = 5): List<Row> = parts.sortedByDescending { it.weighted }.take(k)

    /** The board in words, for the planner's brief: no prompt of anyone's, only the app's numbers and their parts. */
    fun words(): String = buildString {
        append("Parts, weakest first (gap = 1 − the low end of its rating):\n")
        weakest(parts.size).forEach { r ->
            val rt = r.rating
            append("- ${r.part.id} (${r.part.words}), weight ${fmt(r.part.weight)}: ")
            append(if (rt == null) "not rated" else "${rt.kind} ${fmt(rt.low)}–${fmt(rt.high)}, ${rt.readings.size} readings")
            append(", gap ${fmt(r.gap)}\n")
        }
        if (blockedCards.isNotEmpty()) append("\nChecks blocked for want of written effects: ${blockedCards.take(20).joinToString()}\n")
        if (rebase.isNotEmpty()) append("\nBuilt on something the person undid (journal entries): ${rebase.joinToString()}\n")
        if (behind.isNotEmpty()) append("\nChapters behind their sources: ${behind.joinToString()}\n")
        if (queue.isNotEmpty()) append("\nThe queue the allocation implies:\n").append(queue.joinToString("\n") { "- ${it.unitKind} on ${it.part}: ${it.why}" }).append("\n")
    }

    companion object {
        fun compute(parts: List<Part>, ratings: Map<String, Rating>, queue: List<Allocation.Choice>, blocked: List<String> = emptyList(), rebase: List<Int> = emptyList(), behind: List<String> = emptyList()): GapBoard =
            GapBoard(parts.map { p ->
                val r = ratings[p.id]
                val gap = 1.0 - (r?.low ?: 0.0)
                Row(p, r, gap, gap * p.weight)
            }, queue, blocked, rebase, behind)

        private fun fmt(x: Double) = ((x * 100).toInt() / 100.0).toString()
    }
}
