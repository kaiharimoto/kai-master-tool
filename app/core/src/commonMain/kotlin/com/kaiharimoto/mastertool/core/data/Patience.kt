package com.kaiharimoto.mastertool.core.data

import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * What is done when the database is busy: another connection holds it, most often the card pool's first write on a slow or
 * busy machine (2026-12, B156). The driver waits a few seconds and then throws, which closed the app and lost the change.
 * Here it is tried again, a little later each time, for as long as it is busy. Any other failure is thrown as it was.
 */
internal class Patience {
    /** One write at a time, in the order they were asked for: an older one tried again never lands on a newer one. */
    private val turn = Mutex()

    suspend fun <T> write(block: () -> T): T = turn.withLock { read(block) }

    suspend fun <T> read(block: () -> T): T {
        var wait = FIRST_MS
        while (true) {
            try {
                return block()
            } catch (e: Exception) {
                if (!busy(e)) throw e
            }
            delay(wait)
            wait = (wait * 2).coerceAtMost(LONGEST_MS)
        }
    }

    companion object {
        const val FIRST_MS = 100L
        const val LONGEST_MS = 2_000L

        /** SQLite's own words for it, as the desktop's driver and Android's say them; a damaged or full one says others. */
        private val WORDS = listOf("SQLITE_BUSY", "SQLITE_LOCKED", "database is locked", "database table is locked")

        fun busy(error: Throwable): Boolean =
            generateSequence(error) { it.cause }.take(8).any { e -> WORDS.any { e.message?.contains(it) == true } }
    }
}
