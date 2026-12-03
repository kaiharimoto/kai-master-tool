package com.kaiharimoto.mastertool.core.ai.seminar

/**
 * A seminar as text for Ai (and the viewer): what was said and what was done, merged in time order, one line each —
 * `[mm:ss–mm:ss] You: "…"` and `[mm:ss] Builder · +1 Ash Blossom to Main (now 3)` — read a part at a time ([chunks]), so a seminar
 * of hours is never one prompt. Pure.
 */
object SeminarTimeline {
    /** One line of the timeline: when, and the words. */
    data class Line(val at: Long, val text: String)

    /** A part of the timeline for one read: its lines' span on the seminar's clock and their text. */
    data class Chunk(val from: Long, val to: Long, val text: String)

    /** Every line of [s] from [from] (inclusive) to [to] (exclusive) ms, speech before an action at the same moment. */
    fun lines(s: Seminar, from: Long = 0L, to: Long = Long.MAX_VALUE): List<Line> {
        // A line of speech says when it ends too (the review, 2026-12): a segment runs up to half a minute, and the actions
        // inside it happened while it was being said.
        val said = s.speech.filter { it.text.isNotBlank() && it.from in from until to }.map { Line(it.from, "${span(it.from, it.to)} You: \"${flat(it.text)}\"") to 0 }
        // Every line is one line (the review): a note or a name holding a newline can never start a line of its own.
        val done = s.events.filter { it.at in from until to }.map { Line(it.at, "${clock(it.at)} ${area(it)} · ${flat(it.words)}") to 1 }
        return (said + done).sortedWith(compareBy({ it.first.at }, { it.second })).map { it.first }
    }

    /** [s] from [from] to [to] as text, one line each. */
    fun render(s: Seminar, from: Long = 0L, to: Long = Long.MAX_VALUE): String = lines(s, from, to).joinToString("\n") { it.text }

    /**
     * The whole of [s] in parts of at most [most] characters, each part whole lines; a line longer than [most] is a part of its
     * own, cut there and said so.
     */
    fun chunks(s: Seminar, most: Int = CHUNK): List<Chunk> {
        val all = lines(s)
        val out = ArrayList<Chunk>()
        var start = 0
        while (start < all.size) {
            var end = start
            var size = 0
            while (end < all.size && (end == start || size + all[end].text.length + 1 <= most)) {
                size += all[end].text.length + 1
                end++
            }
            val part = all.subList(start, end)
            val text = part.joinToString("\n") { it.text }.let { if (it.length > most) it.take(most - 12) + " … (cut)" else it }
            val next = all.getOrNull(end)?.at ?: (part.last().at + 1)
            out += Chunk(part.first().at, next, text)
            start = end
        }
        return out
    }

    /** `[mm:ss]`, or `[h:mm:ss]` past an hour, on the seminar's clock. */
    fun clock(ms: Long): String {
        val total = (ms.coerceAtLeast(0L) / 1000)
        val h = total / 3600
        val m = (total % 3600) / 60
        val sec = total % 60
        fun two(n: Long) = n.toString().padStart(2, '0')
        return if (h > 0) "[$h:${two(m)}:${two(sec)}]" else "[${two(m)}:${two(sec)}]"
    }

    /** [text] on one line: every run of line breaks and tabs a space, trimmed. */
    fun flat(text: String): String = buildString(text.length) {
        var gap = false
        for (ch in text) {
            if (ch == '\n' || ch == '\r' || ch == '\t' || ch == '\u2028' || ch == '\u2029') { gap = true; continue }
            if (gap) { if (isNotEmpty()) append(' '); gap = false }
            append(ch)
        }
    }.trim()

    /** `[mm:ss–mm:ss]`: a line of speech from its start to its end; `[mm:ss]` when they are the same second. */
    fun span(from: Long, to: Long): String {
        val a = moment(from)
        val b = moment(maxOf(from, to))
        return if (a == b) "[$a]" else "[$a–$b]"
    }

    /** A moment as the sources write it: `mm:ss`, or `h:mm:ss`. */
    fun moment(ms: Long): String = clock(ms).removePrefix("[").removeSuffix("]")

    /** Where an event happened, in a word. */
    fun area(e: SeminarEvent): String = when (e.kind) {
        SeminarEvent.DECK_EDIT, SeminarEvent.DECK_OPENED, SeminarEvent.GROUPS -> "Builder"
        SeminarEvent.CARD_OPENED, SeminarEvent.CARD_SELECTED -> "Builder"
        SeminarEvent.DUEL_NEW, SeminarEvent.OPENING_HAND, SeminarEvent.DUEL_MOVE, SeminarEvent.DUEL_NOTE, SeminarEvent.REPLAY -> "Duel"
        SeminarEvent.MARK -> "Mark"
        SeminarEvent.PAGE -> "Page"
        SeminarEvent.PAUSE, SeminarEvent.RESUME -> "Recording"
        else -> "Note"
    }

    /** How long a part of a seminar Ai reads at once, in characters: a part fits a prompt with room to spare. */
    const val CHUNK = 12_000
}
