package com.kaiharimoto.mastertool.core.data

import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Whether [error] says that something else holds the database, and no other thing: worth trying again. */
fun databaseHeld(error: Throwable): Boolean = Patience.busy(error)

/** Whether something else has held the database for some seconds, so that what is changed waits to be written: to be said. */
val databaseWaits: Flow<Boolean> = Patience.held.map { it > 0 }.distinctUntilChanged()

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
        var tries = 0
        try {
            while (true) {
                try {
                    return block()
                } catch (e: Exception) {
                    if (!busy(e)) throw e
                }
                if (++tries == TOLD_AFTER) held.update { it + 1 }
                delay(wait)
                wait = (wait * 2).coerceAtMost(LONGEST_MS)
            }
        } finally {
            if (tries >= TOLD_AFTER) held.update { it - 1 }
        }
    }

    companion object {
        const val FIRST_MS = 100L
        const val LONGEST_MS = 2_000L

        /** The tries after which a wait is long enough to be spoken of: three seconds of them, and the driver's own waits. */
        private const val TOLD_AFTER = 6

        /** How many reads and writes have waited that long and wait still. */
        internal val held = MutableStateFlow(0)

        /** SQLite's own words for it, as the desktop's driver and Android's say them; a damaged or full one says others. */
        private val WORDS = listOf("SQLITE_BUSY", "SQLITE_LOCKED", "database is locked", "database table is locked")

        fun busy(error: Throwable): Boolean =
            generateSequence(error) { it.cause }.take(8).any { e -> WORDS.any { e.message?.contains(it) == true } }
    }
}
