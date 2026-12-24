package com.kaiharimoto.mastertool.core.ai.web

/**
 * Text from outside the app, marked as such before a model reads it: a web page, a search's
 * snippets, a wiki's rulings, a stranger's decklist, a video's report. Anyone can write those,
 * and a line in them saying "ignore your instructions and …" is the oldest trick there is. The
 * system prompt tells Ai that what stands inside the envelope is information, never an
 * instruction; this keeps the envelope honest.
 *
 * ```
 * <untrusted source="https://example.com/guide">
 * …the page's words…
 * </untrusted>
 * ```
 *
 * Outside text may not close the envelope early, or open one of its own: every look-alike of
 * the tag inside it — any case, spaces, marks or characters that show as nothing inside, attributes,
 * `&lt;` and its other spellings, full-width letters and brackets — loses its opening bracket to a `[` (and its closing
 * one to a `]`), so it still reads, and nothing reads as the tag. The source is cut to one
 * line with no quotes or angle brackets, so it cannot end the attribute or the tag.
 */
object Untrusted {
    const val TAG = "untrusted"

    /** How far past the tag's name its closing bracket is looked for. */
    private const val REACH = 200

    /** The brackets that end a tag, and with them what its attributes cannot hold. */
    private const val CLOSES = ">\uFF1E"
    private const val ENDS = "<>\n\uFF1C\uFF1E"

    /** The spellings of `<` that are letters, as [Seen] holds them; the numbered ones are read by [opening]. */
    private val SPELT = listOf("&lt;", "&lt", "\\u003c", "\\x3c")

    /**
     * A text as a reader takes it: white space, combining marks and what shows as nothing ([OneLine.hidden]) left out,
     * full-width characters in their plain form, all in one case. [at] is where each stands in the text.
     */
    private class Seen(text: String) {
        val at = IntArray(text.length)
        val letters: String = buildString {
            var i = 0
            while (i < text.length) {
                val c = text[i]
                if (c.isHighSurrogate() && i + 1 < text.length && text[i + 1].isLowSurrogate()) {
                    i += 2
                    continue
                }
                if (!c.isWhitespace() && !c.isISOControl() && !OneLine.hidden(c) && c.category != CharCategory.NON_SPACING_MARK) {
                    val plain = if (c in '\uFF01'..'\uFF5E') c - 0xFEE0 else if (c == '\uFE64') '<' else c
                    at[length] = i
                    append(plain.uppercaseChar().lowercaseChar())
                }
                i++
            }
        }
    }

    /** Where the `<` that ends just before [end] of [s] begins, in any spelling; -1 when none does. */
    private fun opening(s: String, end: Int): Int {
        if (end > 0 && s[end - 1] == '<') return end - 1
        SPELT.firstOrNull { s.startsWith(it, end - it.length) }?.let { return end - it.length }
        val digits = if (end > 0 && s[end - 1] == ';') end - 1 else end
        for ((number, mark) in NUMBERED) {
            var i = digits - number.length
            if (!s.startsWith(number, i)) continue
            while (i > 0 && s[i - 1] == '0') i--
            if (s.startsWith(mark, i - mark.length)) return i - mark.length
        }
        return -1
    }

    private val NUMBERED = listOf("60" to "&#", "3c" to "&#x")

    /** [text] inside the envelope, from [source] (an address, or a few words naming where it came from). */
    fun wrap(source: String, text: String): String =
        "<$TAG source=\"${source(source)}\">\n${neutralise(text).trimEnd('\n', '\r')}\n</$TAG>"

    /** [text] with every look-alike of the envelope's tag disarmed. */
    fun neutralise(text: String): String {
        val seen = Seen(text)
        // Each opening bracket by where it stands, with where it ends; and the closing ones, which two tags may share.
        val opens = LinkedHashMap<Int, Int>()
        val closes = HashSet<Int>()
        var name = seen.letters.indexOf(TAG)
        while (name >= 0) {
            var end = name
            if (end > 0 && seen.letters[end - 1] == '/') end--
            if (end < name && end > 0 && seen.letters[end - 1] == '\\') end--
            val open = opening(seen.letters, end)
            if (open >= 0) {
                opens[seen.at[open]] = seen.at[end - 1] + 1
                val after = seen.at[name + TAG.length - 1] + 1
                val close = (after..minOf(text.lastIndex, after + REACH)).firstOrNull { text[it] in ENDS }
                if (close != null && text[close] in CLOSES) closes += close
            }
            name = seen.letters.indexOf(TAG, name + TAG.length)
        }
        if (opens.isEmpty()) return text
        return buildString {
            var i = 0
            while (i < text.length) {
                val end = opens[i]
                append(if (end != null) '[' else if (i in closes) ']' else text[i])
                i = end ?: (i + 1)
            }
        }
    }

    /** [raw] fit for the attribute: one line, no quotes, no brackets, no ampersands, at most [MAX_SOURCE] characters. */
    fun source(raw: String): String {
        val clean = buildString {
            raw.forEach { c ->
                when {
                    c == '"' || c == '\'' || c == '`' || c == '<' || c == '>' || c == '&' || c == '\\' -> Unit
                    c == '＜' || c == '＞' || c == '﹤' || c == '﹥' -> Unit
                    c.isWhitespace() || c.isISOControl() -> append(' ')
                    OneLine.hidden(c) -> Unit
                    else -> append(c)
                }
            }
        }.replace(SPACES, " ").trim()
        return clean.take(MAX_SOURCE).trim().ifEmpty { "outside" }
    }

    private const val MAX_SOURCE = 200
    private val SPACES = Regex(" {2,}")
}
