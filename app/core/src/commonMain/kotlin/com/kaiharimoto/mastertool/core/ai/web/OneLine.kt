package com.kaiharimoto.mastertool.core.ai.web

/**
 * A header field as Claude reads it (the review of S5, finding 1, and its second review, L7): text a model chose or a
 * provider sent — a taint's source (the url or query a tool was asked), the served model's name, a deck's name, a thread —
 * set beside words that are wrapped in [Untrusted] but not wrapped itself. Read by code point, never by half a pair: every
 * control character and line or paragraph separator becomes a space; dropped are characters outside the basic plane (tag
 * characters, their variation selectors and private planes among them), format, private-use, unassigned and lone surrogate
 * characters, variation selectors, brackets of every kind, the header's separator and its look-alikes, and commas and
 * semicolons (which could make one field read as two). Runs of spaces are one, and it is bounded without splitting a
 * character. So a field can never close the envelope, start a line that reads as a header, or forge a neighbour. Pure.
 */
object OneLine {
    const val MAX = 160

    /** Characters a field never carries: brackets of every kind, the separators and the dots that look like the header's. */
    private const val DROPPED = "[](){}<>,;\uFF3B\uFF3D\uFF08\uFF09\uFF5B\uFF5D\uFF1C\uFF1E\uFF0C\uFF1B\u00B7\u0387\u2022\u2027\u2219\u22C5\u30FB\uFF65\u16EB"

    /**
     * [text] made one line as a field is, but its punctuation kept: for the app's own words after a line's head, where there is
     * no neighbour to fake and a parenthesis or a comma is only read.
     */
    fun flat(text: String, max: Int = MAX): String = of(text, max, punctuation = true)

    /**
     * Words a model wrote (a proposal's title, a draft's, a task's reason, a question), set inside an answer the app computes:
     * one field as [of] makes it, its quotation marks dropped too, inside “ ” — so it reads as quoted words, can close nothing,
     * and can never start a row of its own or pose as the field after it (the review of G2, findings 4 and 15).
     */
    fun quoted(text: String, max: Int = MAX): String = "“" + of(text, max).filterNot { it in QUOTES }.trim() + "”"

    private const val QUOTES = "\"“”„‟«»‹›＂'‘’`"

    fun of(text: String, max: Int = MAX, punctuation: Boolean = false): String {
        val b = StringBuilder(minOf(text.length, max * 2))
        var space = false
        var i = 0
        while (i < text.length && b.length < max) {
            val c = text[i]
            // A pair is one character outside the basic plane: dropped whole, so it is never split and nothing hides in it.
            if (c.isHighSurrogate() && i + 1 < text.length && text[i + 1].isLowSurrogate()) {
                i += 2
                continue
            }
            i++
            val blank = c.isWhitespace() || c.isISOControl() || c == '\u2028' || c == '\u2029' || c == '\u0085'
            when {
                blank -> space = b.isNotEmpty()
                dropped(c, punctuation) -> Unit
                else -> {
                    if (space) b.append(' ')
                    space = false
                    b.append(c)
                }
            }
        }
        return b.toString().take(max).trim()
    }

    private fun dropped(c: Char, punctuation: Boolean): Boolean = (!punctuation && c in DROPPED) || hidden(c)

    /** Characters that show as nothing though their category is a letter's, a mark's or a symbol's. */
    private const val BLANK = "\u034F\u115F\u1160\u17B4\u17B5\u180B\u180C\u180D\u180F\u2800\u3164\uFFA0"

    /**
     * Whether [c] shows as nothing, or as no known character. The one table of them: a field drops these, and [Untrusted]
     * reads past them when it looks for its tag. White space is not among them.
     */
    internal fun hidden(c: Char): Boolean = c in BLANK || c in '\uFE00'..'\uFE0F' ||
        c.category == CharCategory.FORMAT || c.category == CharCategory.PRIVATE_USE || c.category == CharCategory.UNASSIGNED ||
        c.category == CharCategory.SURROGATE
}
