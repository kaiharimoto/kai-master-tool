package com.kaiharimoto.mastertool.core.ai.web

/**
 * A header field as Claude reads it (the review of S5, finding 1): text a model chose or a provider sent — a taint's source
 * (the url or query a tool was asked), the served model's name, a deck's name, a thread — set beside words that are wrapped
 * in [Untrusted] but not wrapped itself. Cut to one line: every control character and line or paragraph separator becomes a
 * space; invisible format characters (zero-width, direction overrides), brackets of every kind and the envelope's separator
 * are dropped; runs of spaces are one; and it is bounded. So a field can never close the envelope, start a line that reads as
 * a header, or forge one of the app's own lines. Pure.
 */
object OneLine {
    const val MAX = 160

    /** Characters a field never carries: brackets of every kind, their full-width forms, and the header's own separator. */
    private const val DROPPED = "[](){}<>\uFF3B\uFF3D\uFF08\uFF09\uFF5B\uFF5D\uFF1C\uFF1E\u00B7"

    fun of(text: String, max: Int = MAX): String {
        val b = StringBuilder(minOf(text.length, max * 2))
        var space = false
        for (c in text) {
            val blank = c.isWhitespace() || c.isISOControl() || c == '\u2028' || c == '\u2029' || c == '\u0085'
            when {
                blank -> space = b.isNotEmpty()
                c.category == CharCategory.FORMAT || c in DROPPED -> Unit
                else -> {
                    if (space) b.append(' ')
                    space = false
                    b.append(c)
                }
            }
            if (b.length >= max) break
        }
        return b.toString().take(max).trim()
    }
}
