package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.data.databaseHeld
import com.kaiharimoto.neue.platform.DiagnosticLog
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull

/**
 * What must be read before the first window: the library [make]s its connection, and [read] its settings. Both wait while
 * another program holds the file (`Patience`), which before the window would be an app that never opens and says nothing
 * (B156). So the start waits [within] a limit, and past it a window says what is held and waits on, [patiently].
 */
internal class Opening<T : Any, R : Any>(private val make: () -> T, private val read: suspend (T) -> R) {
    /** The library, and its settings where they could be read. */
    class Opened<T : Any, R : Any>(val made: T, val read: R?)

    /** Made once, however often it takes to read from it. */
    private var made: T? = null

    /** Opened within [limitMs], or null where something else still holds the file. */
    fun within(limitMs: Long): Opened<T, R>? = runBlocking { withTimeoutOrNull(limitMs) { patiently() } }

    /** Opened, however long something else holds the file. Any other failure to make it is thrown, and one to read it is told. */
    suspend fun patiently(): Opened<T, R> {
        // not ambient: the start's wait for a library another program holds: it asks for no frame, and ends once that lets go
        while (true) {
            try {
                val library = made ?: make().also { made = it }
                return Opened(library, settings(library))
            } catch (e: Exception) {
                if (!databaseHeld(e)) throw e
            }
            delay(AGAIN_MS)
        }
    }

    private suspend fun settings(library: T): R? = try {
        read(library)
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        if (databaseHeld(e)) throw e
        DiagnosticLog.event("the settings were not read before the window: ${e::class.simpleName}")
        null
    }

    companion object {
        /** How long the start waits before it says why: the driver's own wait for a held file is part of it. */
        const val LIMIT_MS = 5_000L
        private const val AGAIN_MS = 250L
    }
}
