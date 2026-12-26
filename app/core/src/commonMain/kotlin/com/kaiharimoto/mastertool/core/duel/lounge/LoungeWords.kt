package com.kaiharimoto.mastertool.core.duel.lounge

/** What people in the Lounge call themselves, their rooms and their decks, and what they say: one plain line each. */
object LoungeWords {
    /** Who the table's own lines in a room are said by: nobody may be called it. */
    const val TABLE = "The table"

    /** Signs nobody sees: those that turn the text after them round, the blanks of no width, and the letters that show nothing. */
    private const val UNSEEN = "\u200B\u200E\u200F\u061C\u202A\u202B\u202C\u202D\u202E\u2060\u2066\u2067\u2068\u2069\uFEFF\u00AD\u115F\u1160\u3164\uFFA0\u2800"

    /** What only joins its neighbours, as in a picture made of several: kept between words, and no words by itself. */
    private const val JOINS = "\u200C\u200D\uFE0E\uFE0F"

    /** [raw] as one line, what nobody sees taken out and its blanks run together; empty when nothing of it can be seen. */
    fun plain(raw: String): String {
        val b = StringBuilder(raw.length)
        var space = false
        for (c in raw) {
            if (c in UNSEEN) continue
            if (c.isWhitespace() || c.isISOControl()) { space = b.isNotEmpty(); continue }
            if (space) b.append(' ')
            space = false
            b.append(c)
        }
        return if (b.all { it == ' ' || it in JOINS }) "" else b.toString()
    }
}
