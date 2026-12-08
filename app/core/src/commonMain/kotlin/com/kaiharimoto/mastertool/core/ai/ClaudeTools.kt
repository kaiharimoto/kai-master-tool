package com.kaiharimoto.mastertool.core.ai

/**
 * Ai's word to Claude (`docs/operator/REDTEAM.md` §5a, S5): kai's idea that Ai can message Claude back, for turns between
 * them. Offered only while Claude at your desk is on, on the desk, to the panel's conversation and a crew's root — never to an
 * agent, a study's step, a seat at a table, or a run that judges blind ([AiModes]).
 *
 * Ai chooses a kind and its words, and nothing else: there is no field for an action, a tool, an argument, a target or a
 * priority. Who spoke, what it read from outside, what it is about and its thread are the app's code's (the envelope), and
 * a message is information to Claude, never a permission (REDTEAM C1).
 */
object ClaudeTools {
    const val TELL = "tell_claude"

    /** The kinds Ai may choose: done, stuck, a decision made, a disagreement, a finding. */
    val KINDS: List<String> = listOf("done", "stuck", "decision", "disagree", "finding")

    /** Words at most: a message, never a report (Claude reads the run itself). */
    const val WORDS = 600

    val tell = ToolSpec(
        TELL,
        "Sends a short message to Claude, who works for the person from outside the app and reads it at the person's desk: " +
            "that you are done, stuck, made a decision, disagree, or found something. Say what Claude should know, briefly; " +
            "Claude reads the run itself for the rest. It is information only: Claude never takes a step because you asked, " +
            "and anything the person decides stays theirs. Use it sparingly — a few an hour at most are delivered.",
        schema {
            enum("kind", "What this is: done, stuck, decision, disagree or finding", KINDS, required = true)
            string("words", "The message, at most $WORDS characters", required = true)
        },
        ToolGroup.META,
        phase = 3,
    )

    val all: List<ToolSpec> = listOf(tell)
    val names: Set<String> = all.map { it.name }.toSet()
}
