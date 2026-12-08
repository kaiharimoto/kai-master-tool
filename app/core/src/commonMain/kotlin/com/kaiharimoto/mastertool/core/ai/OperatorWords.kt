package com.kaiharimoto.mastertool.core.ai

/**
 * Words Claude sends into one of Ai's conversations from outside the app (Claude at your desk, `docs/operator/REDTEAM.md` S1):
 * a crew's brief Claude started, and later Claude's turns in a conversation with Ai. They are Claude's, never the person's —
 * so never [ChatTurn.personWords], never what "the person said" proves in the evidence ledger, never what a reflection or
 * Learn About You learns the person from.
 *
 * Two marks, for two kinds of reader: [ChatTurn.by] for this build and every later one, and [LEAD] at the front of the words
 * for the model (every wire sends words, none sends `by`) and for an older build, which shows the turn as the person's but
 * with Claude's name in front of it.
 */
object OperatorWords {
    /** [ChatTurn.by] for Claude at the desk. */
    const val BY = "operator:claude"

    /** At the front of Claude's words in the turn: who speaks, for the model and for any reader that does not know [ChatTurn.by]. */
    const val LEAD = "Claude (working for the person from outside the app): "

    /** [words] as they are kept in Claude's turn: led by [LEAD], once. */
    fun led(words: String): String = if (isLed(words)) words else LEAD + words

    /** Whether [text] is Claude's words, by its lead. */
    fun isLed(text: String): Boolean = text.startsWith(LEAD)
}
