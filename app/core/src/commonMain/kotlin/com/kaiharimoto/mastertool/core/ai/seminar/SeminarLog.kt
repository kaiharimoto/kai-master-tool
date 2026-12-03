package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent.Companion.AFTER
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent.Companion.BEFORE
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent.Companion.CARD
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent.Companion.SECTION
import kotlin.math.abs

/**
 * A seminar's events as they happen, on its clock: appended in order, a burst of the same thing coalesced into one entry —
 * three copies of a card added in a breath are "+3 Ash Blossom to Main (now 3)", not three lines; the same card opened twice
 * running is one — and bounded at [MOST], what is past it counted ([dropped]), never silently lost. Pure; not thread-safe.
 */
class SeminarLog(initial: List<SeminarEvent> = emptyList()) {
    private val out = ArrayList(initial)

    /** Events left out once the log was full. */
    var dropped: Int = 0
        private set

    val events: List<SeminarEvent> get() = out.toList()

    val size: Int get() = out.size

    /** [e] appended; false when the log is full and it was left out (counted). */
    fun add(e: SeminarEvent): Boolean {
        val last = out.lastOrNull()
        // The same card opened or selected again at once, or the same page again: nothing new happened.
        if (last != null && last.kind == e.kind && e.at - last.at <= REPEAT_MS && repeats(last, e)) return true
        if (out.size >= MOST) {
            dropped++
            return false
        }
        out += e
        return true
    }

    /**
     * One card's copies in a section went from [before] to [after]: coalesced with the entry before it when that was the same
     * card in the same section within [BURST_MS], so the entry says the whole change, from its first count to its last.
     */
    fun deckEdit(at: Long, card: Int, name: String, section: String, before: Int, after: Int): Boolean {
        val last = out.lastOrNull()
        if (last != null && last.kind == SeminarEvent.DECK_EDIT && at - last.at <= BURST_MS &&
            last.refs[CARD] == card.toString() && last.refs[SECTION] == section && last.refs[BEFORE] != last.refs[AFTER]
        ) {
            val first = last.refs[BEFORE]?.toIntOrNull() ?: before
            // Tried and taken straight back is kept as a trace (the review, 2026-12): in a seminar the quick in-and-out is often
            // the lesson ("you'd think Droll here, but no"), and what was said about it must have something to point at.
            val words = if (first == after) triedWords(name, section, first, maxOf(first, last.refs[PEAK]?.toIntOrNull() ?: first, before, after), after) else editWords(name, section, first, after)
            val peak = maxOf(last.refs[PEAK]?.toIntOrNull() ?: maxOf(first, before), before, after)
            out[out.lastIndex] = last.copy(words = words, refs = last.refs + (AFTER to after.toString()) + (PEAK to peak.toString()))
            return true
        }
        return add(
            SeminarEvent(
                at, SeminarEvent.DECK_EDIT, editWords(name, section, before, after),
                mapOf(CARD to card.toString(), SECTION to section, BEFORE to before.toString(), AFTER to after.toString()),
            ),
        )
    }

    private fun repeats(a: SeminarEvent, b: SeminarEvent): Boolean = when (a.kind) {
        SeminarEvent.CARD_OPENED, SeminarEvent.CARD_SELECTED -> a.refs[CARD] == b.refs[CARD]
        SeminarEvent.PAGE -> a.words == b.words
        else -> false
    }

    companion object {
        /** The most events a seminar keeps: hours of steady work, and a bound on what a runaway hook can write. */
        const val MOST = 20_000

        /** A run of edits to one card within this coalesces. */
        const val BURST_MS = 5_000L

        /** The same card opened or page shown again within this is not news. */
        const val REPEAT_MS = 2_000L

        /** The most copies a burst reached, so a card tried and taken back says what was tried. */
        const val PEAK = "peak"

        /** "Ash Blossom tried in Main, taken back (now 2)"; "2 Ash Blossom tried …" when more than one copy was. */
        fun triedWords(name: String, section: String, first: Int, peak: Int, after: Int): String {
            val tried = (peak - first).coerceAtLeast(1)
            return (if (tried > 1) "$tried $name" else name) + " tried in $section, taken back (now $after)"
        }

        /** "+2 Ash Blossom to Main (now 3)", "−1 Called by the Grave from Side (now 0)". */
        fun editWords(name: String, section: String, before: Int, after: Int): String {
            val d = after - before
            val sign = if (d >= 0) "+" else "−"
            val dir = if (d >= 0) "to" else "from"
            return "$sign${abs(d)} $name $dir $section (now $after)"
        }
    }
}
