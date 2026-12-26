package com.kaiharimoto.mastertool.core.duel.net

import com.kaiharimoto.mastertool.core.duel.DuelAction

/**
 * What a guest has asked of the host and not been answered: over a slow line nothing happens for a moment, and a key pressed again
 * because of it would do the thing twice. The same moves are not asked again until the first are answered; words are. A host
 * whose app does not say what it has heard ([Wire.Update.heard]) is asked as ever.
 */
class Asked {
    private var seq = 0
    /** The last answered, or null while the host has not said. */
    private var heard: Int? = null
    private var waits: Pair<Int, List<DuelAction>>? = null
    private var seen: Int? = null
    /** The line is another since the last thing was asked, and the host has not said yet what it had heard. */
    private var back = false
    private var lost: String? = null

    /** The message that asks for [actions], or null when they are on their way already; [deck] when the guest's own lies open. */
    fun intent(actions: List<DuelAction>, force: Boolean, deck: List<Int>? = null): Wire.Intent? {
        val (last, was) = waits ?: (0 to emptyList())
        val done = heard ?: Int.MAX_VALUE
        if (last > done && was == actions && actions.any { !it.social }) return null
        seq += 1
        waits = seq to actions
        return Wire.Intent(seq, actions, force, seen, deck)
    }

    /** What the host sent. */
    fun hears(w: Wire) {
        when (w) {
            // Never back below what a refusal has answered since: the table may have been sent as it stood before.
            is Wire.Update -> {
                if (back) {
                    val had = w.heard ?: 0
                    lost = waits?.let { (last) -> if (last > had) (if (had > 0) LOST else LOOK) else w.unmade.takeIf { last == had } }
                    waits = null
                    back = false
                }
                seen = w.cursor
                heard = w.heard?.let { maxOf(it, heard ?: 0) }
                // A page opened anew counts on from what was heard of the one before it.
                seq = maxOf(seq, heard ?: 0)
            }
            is Wire.Refused -> heard = heard?.let { maxOf(it, w.seq) }
            else -> Unit
        }
    }

    /** Something was asked and not answered, as far as a host that says so has said. */
    val waiting: Boolean get() = heard?.let { h -> (waits?.first ?: 0) > h } == true

    /**
     * The line went and came back to the same host, which says with its next table what it had heard. Nothing asked before is on its
     * way any more, and what was answered before it went is not spoken of again.
     */
    fun back() {
        if (!waiting && heard != null) waits = null
        back = true
        heard = null
    }

    /** What to say of the last thing asked, once, where it went nowhere as the line did, or was refused and the answer went. */
    fun lost(): String? = lost.also { lost = null }

    /** Another link, on which nothing is on its way. */
    fun again() {
        waits = null
        heard = null
        seen = null
        back = false
        lost = null
    }

    companion object {
        /** Said after a link's end that left something unanswered. */
        const val MAY_BE_LOST = " Your last move may not have reached it."
        /** Said once a line is back whose other end never heard what was asked last. */
        const val LOST = "What you did last did not reach kai's computer. Do it again if you still mean to."
        /** The same, where that end does not know what it had heard before. */
        const val LOOK = "What you did last may not have reached kai's computer. Look, and do it again if it is not there."
        const val ON_ITS_WAY = "That is on its way: the table has not answered yet."
    }
}
