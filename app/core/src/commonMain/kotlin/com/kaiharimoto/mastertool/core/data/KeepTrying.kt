package com.kaiharimoto.mastertool.core.data

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/**
 * What the disk refused (a full one, a folder that went away) is only in memory until it is written: it is tried again until it
 * is, and said (B501). A library another program holds is waited for further down ([Patience]) and never comes here.
 */
object KeepTrying {
    /** How long after a refusal it is tried again; the tests set it. */
    var everyMs = 10_000L

    private val now = MutableStateFlow(emptyMap<String, String>())

    /** What is refused just now, each by what it is ("your settings") with why: empty once everything is written. */
    val refused: StateFlow<Map<String, String>> = now.asStateFlow()

    /**
     * [write], again every [everyMs] for as long as it is refused, [what] being named in [refused] meanwhile. Cancelled by a
     * newer one of the same, which holds all this one did, it leaves the name for that one to take away.
     */
    suspend fun written(what: String, write: suspend () -> Unit) {
        while (true) {
            try {
                write()
                now.update { it - what }
                return
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                now.update { it + (what to why(e)) }
            }
            delay(everyMs)
        }
    }

    /** Why it was refused, for the person. */
    fun why(e: Exception): String = e.message ?: "the library could not be written"
}
