package com.kaiharimoto.mastertool.core.ai.seminar

/**
 * Seminars looked through for Ai (`seminar_search`, kai, 2026-12): every line of every seminar's timeline — what the person
 * said and what they did — matched against the words asked, each hit with its seminar and moment so it is cited as
 * `seminar:<id>@mm:ss` ([SeminarSource]) and read around with `seminar_read`. Plain word matching, case and punctuation
 * ignored; a line with more of the words ranks higher, speech above an action. Bounded: at most [MOST] hits. Pure.
 */
object SeminarSearch {
    /** One line found: which seminar, when, the line's text, and how many of the asked words it has. */
    data class Hit(val seminar: String, val deck: String, val at: Long, val text: String, val score: Int) {
        val source: String get() = SeminarSource.of(seminar, at)
    }

    const val MOST = 40

    fun search(seminars: List<Seminar>, query: String, most: Int = MOST): List<Hit> {
        val words = words(query)
        if (words.isEmpty()) return emptyList()
        return seminars.flatMap { s ->
            SeminarTimeline.lines(s).mapNotNull { line ->
                val have = words(line.text).toSet()
                val n = words.count { w -> have.any { it.startsWith(w) } }
                if (n == 0) null
                else Hit(s.id, s.deck, line.at, line.text, n * 2 + (if (" You: " in line.text) 1 else 0))
            }
        }.sortedWith(compareByDescending<Hit> { it.score }.thenBy { it.seminar }.thenBy { it.at }).take(most)
    }

    /** Lowercase words of letters and digits; everything else a break. */
    fun words(text: String): List<String> {
        val out = ArrayList<String>()
        val b = StringBuilder()
        for (ch in text) {
            if (ch.isLetterOrDigit()) b.append(ch.lowercaseChar())
            else if (b.isNotEmpty()) { out += b.toString(); b.clear() }
        }
        if (b.isNotEmpty()) out += b.toString()
        return out.distinct()
    }
}

/**
 * A moment of a seminar as a source (kai, 2026-12): `seminar:<id>@mm:ss` (or `@h:mm:ss`), what every guide and playbook entry
 * learned from a seminar cites, so the person can go back to what they said there. Pure.
 */
object SeminarSource {
    const val PREFIX = "seminar:"

    fun of(id: String, ms: Long): String = "$PREFIX$id@${SeminarTimeline.moment(ms)}"

    /** The seminar and the moment (ms) a source names; null when it is not one. */
    fun parse(source: String): Pair<String, Long>? {
        if (!source.startsWith(PREFIX)) return null
        val rest = source.removePrefix(PREFIX)
        val at = rest.lastIndexOf('@')
        if (at <= 0) return null
        val id = rest.substring(0, at)
        val parts = rest.substring(at + 1).split(':').map { it.toLongOrNull() ?: return null }
        val seconds = when (parts.size) {
            2 -> parts[0] * 60 + parts[1]
            3 -> parts[0] * 3600 + parts[1] * 60 + parts[2]
            else -> return null
        }
        return id to seconds * 1000
    }
}
