package com.kaiharimoto.mastertool.core.async

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * One write at a time, in the order they were asked for, whoever asks. The turn is taken and given back on a thread of its own, never
 * the asker's: the app that closes holds the window's thread while it waits for its last writes, and a turn that a write from that
 * thread has to give back there is never given back to them.
 */
class OneAtATime {
    private val line = Dispatchers.Default.limitedParallelism(1)
    private val lock = Mutex()

    suspend fun <T> withLock(does: suspend () -> T): T = withContext(line) { lock.withLock { does() } }
}
