package com.kaiharimoto.mastertool.core.crash

/**
 * What of a crash goes into a public issue. A trace, kept whole on the person's own device, can hold a deck's name, a folder
 * with their name in it or what they had typed, since an error's words are often the data. So the report is **made of what is
 * known to be the app's** (the system's line, the crash's name, the kind of error, the functions it was in), never of the
 * trace with things taken out: a line it does not know is left out.
 */
object CrashReport {
    /** The most frames a report keeps, and the longest a line of it is. */
    const val FRAMES = 60
    const val LINE = 240

    private const val KEPT = "(its words stay on this device)"

    /** The packages a frame may be of: the app's, and what it is built on. */
    private val packages = listOf(
        CrashFingerprint.OURS, "java.", "javax.", "jdk.", "sun.", "kotlin.", "kotlinx.", "android.", "androidx.",
        "com.android.", "org.jetbrains.", "io.ktor.", "app.cash.", "coil3.", "okio.",
    )

    /** The report of a kept crash: `systemLine()`, an empty line and the trace, as `crash.txt` holds it; or a trace alone. */
    fun of(kept: String): String {
        val head = kept.substringBefore("\n\n", "").trim().takeIf { it.startsWith("Neue") && '\n' !in it }
        val trace = if (head == null) kept else kept.substringAfter("\n\n")
        val out = ArrayList<String>()
        var frames = 0
        trace.split('\n').forEachIndexed { n, raw ->
            val line = raw.trim()
            when {
                n == 0 -> out += headline(line)
                line.startsWith("Caused by: ") -> out += "Caused by: " + headline(line.removePrefix("Caused by: "))
                line.startsWith("at ") -> frame(line.removePrefix("at "))?.let { if (++frames <= FRAMES) out += "\tat $it" }
            }
        }
        val name = CrashFingerprint.ofTrace(out.joinToString("\n")).id
        return (listOfNotNull("Crash $name", head, "") + out).joinToString("\n") { it.take(LINE) }
    }

    /** An error's kind without its words: a class is in a package, and one word alone may be anybody's. */
    private fun headline(line: String): String {
        val kind = line.substringBefore(": ")
        return when {
            '.' !in kind || !kind.all { plain(it, "_.$") } -> "an error $KEPT"
            kind == line -> kind
            else -> "$kind: $KEPT"
        }
    }

    private fun frame(frame: String): String? =
        frame.takeIf { f -> packages.any { f.removePrefix("java.base/").startsWith(it) } && f.all { plain(it, "_.$<>:{}()-/ ") } }

    private fun plain(c: Char, others: String): Boolean = c in 'a'..'z' || c in 'A'..'Z' || c in '0'..'9' || c in others
}
