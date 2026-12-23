package com.kaiharimoto.mastertool.core.files

/**
 * What a log, a crash and the diagnostics file leave out: anything that reads as a key or a login, whoever wrote the words
 * it stands in, and any text from a file or an answer.
 *
 * Applied as each is written, and again as the diagnostics file is made, for what an earlier version wrote.
 */
object KeyScrub {
    const val PLACE = "<left out>"

    /** The shortest kept value looked for by itself: a shorter one would take ordinary words apart. */
    private const val SHORTEST = 6

    /** Text from a file or an answer, to the trace's first frame, or its line's end where none follows. */
    private val QUOTED = Regex("""JSON input:(?:[\s\S]{0,4000}?(?=\n\tat |\\n\\tat )|[^\n]*)""")
    private val LITERAL = Regex("""((?:for input|parse literal|input string:) ?)('[^'\n]*'|"[^"\n]*")""", RegexOption.IGNORE_CASE)

    /** The shapes services give their keys. */
    private val SHAPES = Regex(
        """\b(?:sk-[\w-]{6,}|xai-[\w-]{6,}|gsk_\w{6,}|gh[a-z]_\w{6,}|github_pat_\w{6,}|AIza[\w-]{6,}|ya29\.[\w.-]{6,}|GOCSPX-[\w-]{6,}|eyJ[\w-]{6,}(?:\.[\w-]+)*)|\b1//[\w-]{10,}""",
    )
    private val HEADER = Regex("""\b(Bearer|Basic) +[\w.~+/=:-]{6,}""", RegexOption.IGNORE_CASE)

    /** A value under a name that says it is a key: a JSON member, an address's part, a header; its quotes may be escaped. */
    private val NAMED = Regex(
        """((?:key|token|secret|password|passcode|authorization)\\?["']?\s*[:=]\s*\\?["']?)([^\s"'\\&,;<>)\]\}]{6,})""", RegexOption.IGNORE_CASE,
    )

    /** A member of the keys file itself, whose names are `connection:…`, `sync:…` and the like. */
    private val KEPT = Regex("""(\\?"[a-z]+:[\w.:-]+\\?"\s*:\s*\\?")([^"\\\n]+)""")
    private val LOGIN = Regex("""(://)[^/\s"'@]+@""")

    /** [text] without them; [kept] are the values this device keeps now, looked for as they are. */
    fun scrub(text: String, kept: Collection<String> = emptyList()): String {
        var out = text
        for (value in kept.filter { it.length >= SHORTEST }.sortedByDescending { it.length }) out = out.replace(value, PLACE)
        out = QUOTED.replace(out) { "JSON input: $PLACE" }
        out = LITERAL.replace(out) { it.groupValues[1] + PLACE }
        out = KEPT.replace(out) { it.groupValues[1] + PLACE }
        out = HEADER.replace(out) { "${it.groupValues[1]} $PLACE" }
        out = NAMED.replace(out) { it.groupValues[1] + PLACE }
        out = SHAPES.replace(out) { PLACE }
        return LOGIN.replace(out) { "${it.groupValues[1]}$PLACE@" }
    }
}
