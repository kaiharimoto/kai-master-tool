package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part

/**
 * What a crew that assumes no went on without (Overnight, kai's decision of 2026-12-01): every yes an agent needed and did
 * not get is said by the app in its report, read off its own transcript — never left to the model to mention.
 */
object Assumptions {
    /** The words an agent is answered with when its crew assumes no (`RunProfile.ASSUME`). */
    fun assumedNo(tool: String, title: String): String =
        "$PREFIX $tool needs the person's yes ($title)$MARK. Go on without it, and say in your report what you would have done and why."

    /** Each assumption in [turns], in order, once each: "tool: what it would have done". */
    fun of(turns: List<ChatTurn>): List<String> = turns.asSequence()
        .flatMap { it.parts.asSequence() }
        .filterIsInstance<Part.ToolResult>()
        .mapNotNull { r -> r.content.takeIf { it.startsWith(PREFIX) && MARK in it }?.removePrefix(PREFIX)?.substringBefore(MARK)?.trim() }
        .distinct()
        .toList()

    /** [report] with the app's own list of what was assumed under it; unchanged when nothing was. */
    fun appended(report: String, turns: List<ChatTurn>): String {
        val all = of(turns)
        if (all.isEmpty()) return report
        return report.trimEnd() + "\n\n" + HEADING + "\n" + all.joinToString("\n") { "- Assumed no: $it" }
    }

    const val PREFIX = "Not done:"
    private const val MARK = ", and this crew assumes no"
    const val HEADING = "Assumed while you were away (counted by the app):"
}
