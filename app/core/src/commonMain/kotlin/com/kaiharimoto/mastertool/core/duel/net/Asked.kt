package com.kaiharimoto.mastertool.core.duel.net

import com.kaiharimoto.mastertool.core.duel.DuelAction

/**
 * What a guest has asked of the host and not been answered: over a slow line nothing happens for a moment, and a key pressed again
 * because of it would do the thing twice. The same moves are not asked again until the first are answered, whatever was asked
 * after them; words are. A window is answered once, whichever answer it was. A host whose app does not say what it has heard
 * ([Wire.Update.heard]) is asked as ever.
 */
class Asked {
    private var seq = 0
    /** The last answered, or null while the host has not said. */
    private var heard: Int? = null
    /** What was asked, in order: the last thing always, and before it whatever was not answered as that was asked. */
    private var waits: List<Pair<Int, List<DuelAction>>> = emptyList()
    /** The table a move was last asked to be taken back at, by its cursor. */
    private var backAt: Int? = null
    private var seen: Int? = null
    /** The line is another since the last thing was asked, and the host has not said yet what it had heard. */
    private var back = false
    private var lost: String? = null

    /** The message that asks for [actions], or null when they are on their way already; [deck] when the guest's own lies open. */
    fun intent(actions: List<DuelAction>, force: Boolean, deck: List<Int>? = null): Wire.Intent? {
        val done = heard ?: Int.MAX_VALUE
        val on = waits.filter { (n) -> n > done }
        if (actions.any { !it.social } && on.any { (_, was) -> was == actions || answers(was) && answers(actions) }) return null
        seq += 1
        waits = on + (seq to actions)
        return Wire.Intent(seq, actions, force, seen, deck)
    }

    private fun answers(actions: List<DuelAction>) = actions.isNotEmpty() && actions.all { it is DuelAction.Answer }

    /**
     * Whether to ask for a move to be taken back: once at a table as it stands, or the other player, whose yes is on its way, is
     * asked for the move before it too.
     */
    fun takesBack(): Boolean {
        val again = seen != null && backAt == seen
        backAt = seen
        return !again
    }

    /** What the host sent. */
    fun hears(w: Wire) {
        when (w) {
            // Never back below what a refusal has answered since: the table may have been sent as it stood before.
            is Wire.Update -> {
                if (back) {
                    val had = w.heard ?: 0
                    lost = waits.lastOrNull()?.let { (last) -> if (last > had) (if (had > 0) LOST else LOOK) else w.unmade.takeIf { last == had } }
                    waits = emptyList()
                    back = false
                }
                // A move taken back and another made leave the log as long as it was.
                if (backAt != w.cursor) backAt = null
                seen = w.cursor
                heard = w.heard?.let { maxOf(it, heard ?: 0) }
                // A page opened anew counts on from what was heard of the one before it.
                seq = maxOf(seq, heard ?: 0)
            }
            is Wire.Refused -> { heard = heard?.let { maxOf(it, w.seq) }; backAt = null }
            else -> Unit
        }
    }

    /** Something was asked and not answered, as far as a host that says so has said. */
    val waiting: Boolean get() = heard?.let { h -> (waits.lastOrNull()?.first ?: 0) > h } == true

    /**
     * The line went and came back to the same host, which says with its next table what it had heard. Nothing asked before is on its
     * way any more, and what was answered before it went is not spoken of again.
     */
    fun back() {
        if (!waiting && heard != null) waits = emptyList()
        back = true
        heard = null
        backAt = null
    }

    /** What to say of the last thing asked, once, where it went nowhere as the line did, or was refused and the answer went. */
    fun lost(): String? = lost.also { lost = null }

    /** Another link, on which nothing is on its way. */
    fun again() {
        waits = emptyList()
        backAt = null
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
