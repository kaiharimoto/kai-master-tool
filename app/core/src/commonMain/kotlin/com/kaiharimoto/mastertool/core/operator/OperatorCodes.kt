package com.kaiharimoto.mastertool.core.operator

/**
 * The operator's error codes (`docs/operator/REDTEAM.md` E2), the ones the channel needs first: a refusal is said as
 * `[code] words`, so Claude reads why and the operator's log keeps the code ([OperatorCall.code]) without parsing sentences.
 * Codes are added, never renamed.
 */
object OperatorCodes {
    /** The target lock (REDTEAM C1.2): an Ai message holds what it is about. */
    const val LOCK = "refused_lock"

    /** A law of the operator's (a tainted write is kai's own Keep, K6). */
    const val LAW = "refused_law"

    /** The channel's governor (REDTEAM C1.4): rates, hops, no change, a spend spike. */
    const val GOVERNOR = "refused_governor"

    /** One speaker at a time (S6): Ai is answering. Retry after its answer (desk_wait). */
    const val BUSY = "busy"

    val ALL: Set<String> = setOf(LOCK, LAW, GOVERNOR, BUSY)

    /** [words] with [code] in front, as a refusal is said. */
    fun say(code: String, words: String): String {
        require(code in ALL) { "No operator code $code" }
        return "[$code] $words"
    }

    /** The code a refusal said in front of its words, or "" when it said none. */
    fun of(text: String): String {
        if (!text.startsWith("[")) return ""
        val code = text.substring(1, text.indexOf(']').takeIf { it > 0 } ?: return "")
        return code.takeIf { it in ALL }.orEmpty()
    }
}
