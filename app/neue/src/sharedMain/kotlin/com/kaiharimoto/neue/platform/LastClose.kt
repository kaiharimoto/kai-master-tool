package com.kaiharimoto.neue.platform

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * What became of the app's close (`NeueHolders.closing`), for the last line of the log. The system may end the process with no
 * word to the window (a signal: a session that ends, a shutdown from the terminal, Windows' own): the log then said "closed" over
 * changes that nobody had kept (B1127). Now the same close runs first, once, and the line says what became of it.
 */
internal class LastClose {
    private enum class At { NEVER, BEGUN, DONE, FAILED }

    @Volatile
    private var at = At.NEVER

    @Volatile
    private var lost: List<String> = emptyList()
    private val over = CountDownLatch(1)

    /** Whether a close came to its end, well or not. */
    val isOver: Boolean get() = over.count == 0L

    fun begun() {
        if (!isOver) at = At.BEGUN
    }

    /** All that waited was written, but [notInTime]. */
    fun done(notInTime: List<String>) {
        lost = notInTime
        at = At.DONE
        over.countDown()
    }

    fun failed() {
        at = At.FAILED
        over.countDown()
    }

    /**
     * How the log's last line begins. [ask] has the window close, where the system ends the process and there is a window that has
     * not; it is waited for, [limitMs] at most. A line that does not begin with "closed" is a run the next start tells of
     * (`CrashJournal.lastRun`).
     */
    fun words(limitMs: Long, ask: (() -> Unit)?): String {
        if (ask != null && !isOver) {
            ask()
            over.await(limitMs, TimeUnit.MILLISECONDS)
        }
        return when (at) {
            At.DONE -> "closed" + if (lost.isEmpty()) "" else " · not kept in time: ${lost.joinToString(", ")}"
            At.FAILED -> "cut short · the close failed, and what waited may not be kept"
            At.BEGUN -> "cut short · the process ended before the close was over"
            At.NEVER -> if (ask == null) "closed" else "cut short · the window did not answer, and what waited is not kept"
        }
    }

    companion object {
        /** This process's own. */
        val app = LastClose()
    }
}
