package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Withheld

/**
 * What the operator tells and keeps, less every value the app keeps with its secrets ([Withheld.keys]). Asked of a whole text
 * before any of it is kept, cut or searched, so that no edge of a page or a limit leaves a part of a key.
 */
internal object OperatorKeys {
    /** The most gone over at once: a file may be 32 MB. */
    private const val BLOCK = 256 * 1024

    fun withheld(text: String, secrets: Collection<String>): String {
        if (text.length <= BLOCK) return Withheld.keys(text, secrets)
        // A value of more than one line may lie over a block's edge.
        val whole = secrets.filter { it.length >= Withheld.SHORTEST }.fold(text) { t, s -> t.replace(s, Withheld.KEY) }
        return buildString(whole.length) {
            var at = 0
            while (at < whole.length) {
                val till = if (whole.length - at <= BLOCK) whole.length else (whole.lastIndexOf('\n', at + BLOCK) + 1).takeIf { it > at } ?: (at + BLOCK)
                append(Withheld.keys(whole.substring(at, till), secrets))
                at = till
            }
        }
    }
}
