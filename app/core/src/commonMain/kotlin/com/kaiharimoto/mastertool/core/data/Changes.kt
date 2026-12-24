package com.kaiharimoto.mastertool.core.data

/**
 * A document as it was last known kept, and the changes made to it here that are not kept yet, in order (B430). A change is
 * made to what the file holds as it is written, never to what was read of it earlier, so what could not be read is never
 * written over; what is shown is the one with the others made to it. On one thread.
 */
class Changes<T>(kept: T) {
    /** What the file was last known to hold. */
    var kept: T = kept
        private set

    private val made = ArrayList<(T) -> T>()

    /** The changes on their way. */
    val waiting: List<(T) -> T> get() = made.toList()

    /** What is shown: [kept] with every change on its way made to it. */
    val shown: T get() = made.fold(kept) { doc, change -> change(doc) }

    /** [change] made, and what is shown then. */
    fun make(change: (T) -> T): T {
        made += change
        return shown
    }

    /** [now] is what the file holds, [done] of the changes made to it; what is shown then. */
    fun known(now: T, done: List<(T) -> T> = emptyList()): T {
        kept = now
        return dropped(done)
    }

    /** [refused] were not made, and are let go of; what is shown then. */
    fun dropped(refused: List<(T) -> T>): T {
        refused.forEach { change -> made.indexOfFirst { it === change }.takeIf { it >= 0 }?.let(made::removeAt) }
        return shown
    }
}
