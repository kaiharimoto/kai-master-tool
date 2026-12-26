package com.kaiharimoto.mastertool.core.ai.usage

import kotlin.math.round

/**
 * A sum of money as a person types it (B1195). One reader for every field that takes one: a field that let go of the comma of
 * `2,50` made it 250 dollars. What can be read two ways is refused in words, never guessed, and a field keeps what it is given
 * ([kept]), so that what is read is what is seen.
 */
object Dollars {
    /** What typing comes to, in cents. */
    sealed interface Read {
        data class Sum(val cents: Long) : Read

        /** Nothing is typed. */
        data object Nothing : Read

        /** No plain sum: [UNCLEAR] says so. */
        data object Unclear : Read
    }

    /** The characters a field for a sum holds. */
    const val ROOM = 16

    /** The most a sum kept in cents may be, and why one is not. */
    const val MOST = 999_999_999L
    const val TOO_MUCH = "At most $9,999,999.99."
    const val UNCLEAR = "That is not a plain sum. Write it like 2.50 or 1,250."

    /** What a field keeps of what is typed in it: all of it, as far as it has room. */
    fun kept(typed: String): String = typed.take(ROOM)

    /**
     * A point, or a comma, with one or two figures after it at the end is the decimal mark. A comma, a space or an apostrophe
     * parts thousands, three figures each, and so do points where there are two of them or a comma ends the sum (`1.250,50`).
     */
    fun read(typed: String): Read {
        val text = typed.trim().removePrefix("$").trim()
        if (text.isEmpty()) return if (typed.isBlank()) Read.Nothing else Read.Unclear
        val runs = mutableListOf(StringBuilder())
        val marks = mutableListOf<Char>()
        for (c in text) {
            if (c in '0'..'9') {
                runs.last().append(c)
            } else {
                marks += mark(c) ?: return Read.Unclear
                runs += StringBuilder()
            }
        }
        val end = marks.lastOrNull()?.takeIf { it == '.' || it == ',' }
        val after = runs.last().length
        val decimal = end != null && after <= 2 && end !in marks.dropLast(1)
        // One point and three figures: a thousand to some, and to others a sum no money has.
        if (end == '.' && !decimal && marks.size == 1) return Read.Unclear
        val groups = if (decimal) runs.dropLast(1) else runs
        val parts = if (decimal) marks.dropLast(1) else marks
        if (parts.distinct().size > 1) return Read.Unclear
        if (parts.isNotEmpty() && (groups[0].length !in 1..3 || groups[0][0] == '0' || groups.drop(1).any { it.length != 3 })) return Read.Unclear
        if (groups.size == 1 && groups[0].isEmpty() && after == 0) return Read.Unclear
        val cents = if (decimal) runs.last().toString().padEnd(2, '0') else "00"
        val whole = groups.joinToString("").trimStart('0')
        // Twelve figures are past every limit, and are as many as are told apart.
        return Read.Sum(if (whole.length > 12) Long.MAX_VALUE else (whole + cents).toLong())
    }

    private fun mark(c: Char): Char? = when (c) {
        '.', ',' -> c
        ' ', '\u00a0', '\u2009', '\u202f' -> ' '
        '\'', '\u2019' -> '\''
        else -> null
    }

    /** [cents] as a field says them, in a way [read] takes back: `2.50`. */
    fun typed(cents: Long): String = "${cents / 100}.${(cents % 100).toString().padStart(2, '0')}"

    /** A sum worked out elsewhere, as a field says it; nothing where it is no number. */
    fun typed(dollars: Double): String =
        if (dollars.isNaN()) "" else typed(round(dollars * 100).coerceIn(0.0, MOST.toDouble()).toLong())

    /** What was understood, to be seen before anything is spent: `$1,250.50`; null where nothing was. */
    fun understood(typed: String): String? {
        val cents = (read(typed) as? Read.Sum)?.cents?.takeIf { it <= MOST } ?: return null
        val whole = (cents / 100).toString().reversed().chunked(3).joinToString(",").reversed()
        return "$" + whole + "." + (cents % 100).toString().padStart(2, '0')
    }

    /** Why [typed] is no sum to keep; null where it is one, or nothing is typed. */
    fun refusal(typed: String): String? = when (val r = read(typed)) {
        Read.Nothing -> null
        Read.Unclear -> UNCLEAR
        is Read.Sum -> TOO_MUCH.takeIf { r.cents > MOST }
    }
}
