package com.kaiharimoto.mastertool.core.files

/**
 * What a log, a crash and the diagnostics file leave out: anything that reads as a key or a login, whoever wrote the words
 * it stands in, and any text from a file or an answer.
 *
 * Applied as each is written, and again as the diagnostics file is made, for what an earlier version wrote.
 */
object KeyScrub {
    const val PLACE = "<left out>"

    /** Text from a file or an answer, to the trace's first frame, or its line's end where none follows. */
    private val QUOTED = Regex("""JSON input:(?:[\s\S]{0,4000}?(?=\n\tat |\\n\\tat )|[^\n]*)""")
    private val LITERAL = Regex("""((?:for input|parse literal|input string:) ?)('[^'\n]*'|"[^"\n]*")""", RegexOption.IGNORE_CASE)

    /** The shapes services give their keys. The parts of one are counted, since the JVM goes a step deeper for each. */
    private val SHAPES = Regex(
        """\b(?:sk-[\w-]{6,}|xai-[\w-]{6,}|gsk_\w{6,}|gh[a-z]_\w{6,}|github_pat_\w{6,}|AIza[\w-]{6,}|ya29\.[\w.-]{6,}|GOCSPX-[\w-]{6,}|eyJ[\w-]{6,}(?:\.[\w-]+){0,8})|\b1//[\w-]{10,}""",
    )
    private val HEADER = Regex("""\b(Bearer|Basic)[ \t]+[\w.~+/=:-]{6,}""", RegexOption.IGNORE_CASE)

    private const val NAMES = "key|token|secret|password|passcode|authorization|cookie"

    /** A header that is a login whatever its scheme: the rest of its line. */
    private val HEADER_LINE = Regex("""\b((?:proxy-)?authorization|(?:set-)?cookie)([ \t]*:[ \t]*)([^\s"'\\][^\\\n]*)""", RegexOption.IGNORE_CASE)

    /** What a program is started with: `--token value`, or the two as members of a list. A name's length is bounded, or a long
     * run of dashes is read again from each of them. */
    private val FLAG = Regex("""(--[\w-]{0,40}(?:key|token|secret|password|passcode)(?:[ \t]+|\\?["'][ \t]*,[ \t]*)\\?["']?)([^\s"'\\,\]-][^\s"'\\]*)""", RegexOption.IGNORE_CASE)

    /** A scheme and its key after an equals sign, where a header has a colon. */
    private val SCHEME = Regex("""(authorization[ \t]*=[ \t]*)(\w{1,20}[ \t]+[^\s"'\\&,;]{6,})""", RegexOption.IGNORE_CASE)

    /** A login's one-time answer in an address, and a signed address's sign. */
    private val ANSWER = Regex("""([?&](?:code|state|sig|signature|code_verifier|x-amz-signature)=)([^\s"'\\&#<>]+)""", RegexOption.IGNORE_CASE)

    /** A service saying back the key it was sent. */
    private val PROVIDED = Regex("""((?:key|token) provided:?[ \t]+)([^\s"'\\]{6,})""", RegexOption.IGNORE_CASE)

    /** A quoted value under a name that says it is a key: all of it, to the quote that closes it, or its line's end. Bounded, since
     * the JVM goes a step deeper for each piece and a log's line may be long. */
    private val QUOTED_VALUE = Regex("""((?:$NAMES)["']?\s*[:=]\s*")((?:[^"\\\n]+|\\[^\n]){1,500})""", RegexOption.IGNORE_CASE)
    private val SINGLE_QUOTED = Regex("""((?:$NAMES)["']?\s*[:=]\s*')([^'\n]+)""", RegexOption.IGNORE_CASE)

    /** The same inside another string, its quotes escaped once. */
    private val ESCAPED_VALUE = Regex("""((?:$NAMES)\\"\s*[:=]\s*\\")((?:\\\\\\"|[^"\\\n]+|\\[^"\n]){1,500})""", RegexOption.IGNORE_CASE)

    /** A value with no quotes: a password to the next space, since it may hold anything; a key by its length, since "token: 4" is none. */
    private val PASSWORD = Regex("""((?:secret|password|passcode)\s*[:=]\s*)([^\s"'\\]+)""", RegexOption.IGNORE_CASE)
    private val KEY = Regex("""((?:key|token|authorization)\s*[:=]\s*[<\[(]?)([^\s"'\\&,;<>)\]\}]{6,})""", RegexOption.IGNORE_CASE)

    /** A bare value after a quoted name, a JSON number most likely: to the comma or the bracket that ends it. */
    private val BARE_PASSWORD = Regex("""((?:secret|password|passcode)\\?["']\s*[:=]\s*)([^\s"'\\,\]\}]+)""", RegexOption.IGNORE_CASE)
    private val BARE_KEY = Regex("""((?:key|token|authorization)\\?["']\s*[:=]\s*)([^\s"'\\,\]\}]{6,})""", RegexOption.IGNORE_CASE)
    private val SAYS_NOTHING = setOf("null", "true", "false")

    /** A member of the keys file itself, whose names are `connection:…`, `sync:…` and the like. */
    private val KEPT = Regex("""(\\?"[a-z]+:[\w.:-]+\\?"\s*:\s*\\?")([^"\\\n]+)""")

    /** A name and password before an address's host; the second may hold a `/` or an `@` of its own. Each is
     * bounded, or a line of addresses is read to its end from each of them; a longer one is [NAME]'s. */
    private val LOGIN = Regex("""(://)([^\s"'<>/:@]{0,200}:[^\s"'<>]{0,1000})@""")
    private val NAME = Regex("""(://)[^/\s"'<>@]+@""")
    private val PORT = Regex("""^[^:]*:[0-9]{1,5}/""")

    /** [text] without them. The keys this device keeps, whatever they look like, are `Withheld.keys`'. */
    fun scrub(text: String): String {
        var out = QUOTED.replace(text) { "JSON input: $PLACE" }
        out = LITERAL.replace(out) { it.groupValues[1] + PLACE }
        for (value in listOf(KEPT, ESCAPED_VALUE, QUOTED_VALUE, SINGLE_QUOTED)) out = value.replace(out) { it.groupValues[1] + PLACE }
        out = HEADER_LINE.replace(out) { if (it.groupValues[3].startsWith("<left")) it.value else it.groupValues[1] + it.groupValues[2] + PLACE }
        out = HEADER.replace(out) { "${it.groupValues[1]} $PLACE" }
        // What was left out once stays as it was said: the diagnostics file goes over every line again.
        for (value in listOf(FLAG, SCHEME, ANSWER, PROVIDED, BARE_PASSWORD, BARE_KEY, PASSWORD, KEY)) out = value.replace(out) {
            if (it.groupValues[2].startsWith("<left") || it.groupValues[2] in SAYS_NOTHING) it.value else it.groupValues[1] + PLACE
        }
        out = SHAPES.replace(out) { PLACE }
        // `https://host:8443/@name` has a port and a path, not a password.
        out = LOGIN.replace(out) { if (PORT.containsMatchIn(it.groupValues[2])) it.value else "${it.groupValues[1]}$PLACE@" }
        return NAME.replace(out) { "${it.groupValues[1]}$PLACE@" }
    }
}
