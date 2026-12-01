package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.coroutines.sync.Mutex

/**
 * One holder of a thing at a time (Phase O, `O.md` §8.5; O.2c's first claim, the study's browser): a task takes a claim
 * on [resource] before it uses it, and keeps it until it ends; a second task waits its turn, never interleaved with the
 * first. A task holding a claim takes it again at once. What a crew's tasks hold is released when each ends.
 */
class Claims {
    private val locks = HashMap<String, Mutex>()
    private val holders = HashMap<String, String>()
    private val guard = Mutex()

    /** Waits until [task] holds [resource]. */
    suspend fun take(resource: String, task: String) {
        val lock = guard.withLockSuspend {
            if (holders[resource] == task) return
            locks.getOrPut(resource) { Mutex() }
        }
        lock.lock()
        guard.withLockSuspend { holders[resource] = task }
    }

    /** Lets go of everything [task] holds: the next waiting its turn takes it. */
    suspend fun releaseAll(task: String) {
        val held = guard.withLockSuspend {
            val mine = holders.filterValues { it == task }.keys.toList()
            mine.forEach { holders.remove(it) }
            mine.mapNotNull { locks[it] }
        }
        held.forEach { it.unlock() }
    }

    /** Who holds [resource] now, or null. */
    suspend fun holder(resource: String): String? = guard.withLockSuspend { holders[resource] }

    private suspend inline fun <T> Mutex.withLockSuspend(block: () -> T): T {
        lock()
        try {
            return block()
        } finally {
            unlock()
        }
    }

    companion object {
        /** The study's browser: one Chrome profile, `<data>/browser/`, driven by one task at a time. */
        const val BROWSER = "browser"
    }
}
