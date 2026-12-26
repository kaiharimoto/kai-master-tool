package com.kaiharimoto.mastertool.core.ai

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlin.coroutines.CoroutineContext

/**
 * Saves that land in order, the latest of each key last (1.0.92): a conversation is saved at
 * every turn, and saves launched side by side on a pool of threads could land out of order — an
 * older snapshot written over a newer one. Here one worker writes, one save at a time, each key's
 * newest value only (older ones waiting behind it are dropped, never written after it).
 *
 * [scope] must run on one thread (the app's main one): the waiting saves are kept there, and only
 * [write] goes to [io]. How each save went is told to [wrote], on [scope]'s thread: null, or why it failed (B1097). One a
 * newer save got before is not told of: it was neither written nor refused. Why a save of [flush] failed is told to [lost]
 * alone, there and then on the thread that wrote it: the app that closes holds [scope]'s.
 */
class LatestWrites<K, V>(
    private val scope: CoroutineScope,
    private val io: CoroutineContext,
    private val wrote: (K, V, Throwable?) -> Unit = { _, _, _ -> },
    private val lost: (Throwable) -> Unit = {},
    private val write: (K, V) -> Unit,
) {
    private val waiting = LinkedHashMap<K, V>()
    private var writing: Pair<K, V>? = null
    private var puts = 0L

    /** One write at a time, and which put of each key was last written, so that [flush] and the worker never go back on each other. */
    private val one = Mutex()
    private val written = HashMap<K, Long>()
    private var worker: Job? = null

    /** Saves [value] under [key], after whatever is being written now. */
    fun put(key: K, value: V) {
        waiting.remove(key)
        waiting[key] = value
        if (worker == null) worker = scope.launch { drain() }
    }

    /** Whether a value saved under [key] may not be on disk yet: then [pending] is the truth, not the file. */
    fun has(key: K): Boolean = key in waiting || writing?.first == key

    /** The newest value saved under [key] that may not be on disk yet. */
    fun pending(key: K): V? = if (key in waiting) waiting[key] else writing?.takeIf { it.first == key }?.second

    /** Forgets what waits under [key] (it is being deleted); a write already under way still finishes. */
    fun drop(key: K) {
        waiting.remove(key)
    }

    /** Forgets everything waiting. */
    fun dropAll() = waiting.clear()

    /** Waits until everything put so far is written. */
    suspend fun settle() {
        worker?.join()
    }

    /**
     * Everything put so far written without [scope]'s thread, which the app that closes holds while it waits for this: the worker
     * cannot go on without it.
     */
    fun flush(off: CoroutineScope): Job {
        // One being written may be only about to be: it is written here again, unless a newer one waits behind it.
        val left = listOfNotNull(writing?.takeIf { it.first !in waiting }) + waiting.toList()
        waiting.clear()
        val put = ++puts
        return off.launch(io) { left.forEach { (key, value) -> once(key, value, put)?.exceptionOrNull()?.let(lost) } }
    }

    /** Writes [value]: whether it could be, and why not; null when a newer one is written, and it is passed by. */
    private suspend fun once(key: K, value: V, put: Long): Result<Unit>? = one.withLock {
        if ((written[key] ?: 0L) >= put) return@withLock null
        runCatching { write(key, value) }.also { written[key] = put }
    }

    private suspend fun drain() {
        try {
            while (waiting.isNotEmpty()) {
                val key = waiting.keys.first()
                // Present, as the first key: a null here is a value (a deletion, say), not a miss.
                @Suppress("UNCHECKED_CAST")
                val value = waiting.remove(key) as V
                writing = key to value
                val put = ++puts
                try {
                    withContext(io) { once(key, value, put) }?.let { wrote(key, value, it.exceptionOrNull()) }
                } finally {
                    writing = null
                }
            }
        } finally {
            worker = null
        }
    }
}
