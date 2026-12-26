package com.kaiharimoto.neue.ai.swarm

/**
 * A loop that looks while there is something to look at, and ends when there is not: one at a time, and what is asked of it is
 * never lost between its last look and its end (B1159). Whether there is more and whether it has ended are under one lock.
 */
internal class Looks {
    private var goes = false
    private var asked = false

    /** A look is asked for: true when a loop is to begin for it, false where the one that goes will look again. */
    @Synchronized
    fun ask(): Boolean {
        asked = true
        if (goes) return false
        goes = true
        return true
    }

    /** A look begins: what was asked until now is seen by it. */
    @Synchronized
    fun begins() {
        asked = false
    }

    /** Nothing is left to look at: whether that is the loop's end. Not where it was asked since its last look began: it looks again. */
    @Synchronized
    fun isOver(): Boolean {
        if (asked) return false
        goes = false
        return true
    }
}
