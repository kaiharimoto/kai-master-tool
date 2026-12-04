package com.kaiharimoto.mastertool.core.ai

/**
 * A message the person wrote while Ai worked (kai, 2026-12: "queue messages while the ai works without interrupting"):
 * its words and pictures, taken in at the run's next step — with the next tool results on an API, through stdin on Claude
 * Code — or sent as the next message once the answer lands. The pictures are files already, their bytes put in for the wire.
 */
data class Queued(val text: String, val images: List<Part.Image> = emptyList())

/**
 * How queued words travel and are read back. They go as ordinary [Part.Text] (no new part: a stored conversation stays
 * readable by older builds), led by [LEAD] so the model knows the person wrote them while it worked, and so the chat can
 * draw them as the person's own words where they were read.
 */
object QueuedWords {
    const val LEAD = "While you worked, the person wrote: "

    /** What a picture-only message says in words. */
    const val PICTURE = "(a picture)"

    /** [q]'s parts for the turn that carries them: each message's words, then its pictures. */
    fun parts(q: List<Queued>): List<Part> = q.flatMap { m -> listOf(Part.Text(LEAD + m.text.ifBlank { PICTURE })) + m.images }

    /** The person's words, when [part] is queued words; null for any other text. */
    fun of(part: Part): String? = (part as? Part.Text)?.text?.takeIf { it.startsWith(LEAD) }?.removePrefix(LEAD)

    /** The words for a command-line app's stdin: every message, led, in order. */
    fun line(q: List<Queued>): String = q.joinToString("\n\n") { LEAD + it.text.ifBlank { PICTURE } }
}
