package com.kaiharimoto.mastertool.core.ai

/**
 * A message the person wrote while Ai worked (kai, 2026-12: "queue messages while the ai works without interrupting"): its
 * words, taken in at the run's next step — with the next tool results on an API, through stdin on Claude Code — or sent as
 * the next message once the answer lands. A message with pictures is never taken mid-run: it waits for the answer.
 */
data class Queued(val text: String)

/**
 * How queued words travel and are read back. On an API they ride on the last result of the next results turn
 * ([Part.ToolResult.queued], added to its content on the wire), so the turn stays all results on every wire and in every
 * build. On Claude Code they go in through stdin and are kept as a user turn of [Part.Text] led by [LEAD]. Either way the
 * model reads them led by [LEAD], so it knows the person wrote them while it worked. No new [Part].
 */
object QueuedWords {
    const val LEAD = "While you worked, the person wrote: "

    /** [content] as the model is sent it: then each of [words], led by [LEAD]. */
    fun appended(content: String, words: List<String>): String =
        if (words.isEmpty()) content else content + words.joinToString("") { "\n\n" + LEAD + it }

    /** [results] with [q] on the last of them: the turn that answers the calls carries the person's words. */
    fun onResults(results: List<Part.ToolResult>, q: List<Queued>): List<Part.ToolResult> {
        if (q.isEmpty() || results.isEmpty()) return results
        val last = results.last()
        return results.dropLast(1) + last.copy(queued = last.queued + q.map { it.text })
    }

    /** The turn a command-line app read [q] in: one [Part.Text] a message, each led by [LEAD]. */
    fun turn(q: List<Queued>, at: Long = 0): ChatTurn = ChatTurn(Role.USER, q.map { Part.Text(LEAD + it.text) }, at)

    /** The person's words, when [part] is queued words a command-line app read; null for any other part. */
    fun of(part: Part): String? = (part as? Part.Text)?.text?.takeIf { it.startsWith(LEAD) }?.removePrefix(LEAD)

    /** The words for a command-line app's stdin: every message, led, in order. */
    fun line(q: List<Queued>): String = q.joinToString("\n\n") { LEAD + it.text }
}
