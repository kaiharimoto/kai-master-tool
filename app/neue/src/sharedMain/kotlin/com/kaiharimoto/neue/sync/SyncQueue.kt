package com.kaiharimoto.neue.sync

/** One worker, at most one follow-up. An idle check can wait, a save during an upload cannot. */
internal class SyncQueue {
    enum class Request { CHECK, SAVE, MANUAL }

    private var active = false
    private var pending: Request? = null

    /** True only for the caller that needs to start the worker. */
    @Synchronized
    fun offer(request: Request): Boolean {
        if (active && request == Request.CHECK) return false
        pending = maxOf(pending ?: request, request)
        if (active) return false
        active = true
        return true
    }

    /** Taking the last request and relinquishing an empty queue share the same lock as [offer]. */
    @Synchronized
    fun next(): Request? {
        val next = pending
        pending = null
        if (next == null) active = false
        return next
    }
}

/** Between full passes, Drive can cheaply tell us about edits on any other device. */
internal class SyncChecks {
    private var stamps: Map<String, String>? = null
    private var nextFull = 0L
    private var failures = 0
    private var retryAt = 0L

    // Neither is further off than it was put, but where the clock was set back since: then it is due (B1329).
    fun ready(now: Long) = now >= retryAt || retryAt - now > MOST_MS
    fun canProbe(now: Long) = stamps != null && nextFull - now in 1..MOST_MS
    fun unchanged(current: Map<String, String>?) = current != null && current == stamps

    fun complete(now: Long, current: Map<String, String>?) {
        stamps = current
        nextFull = now + MOST_MS
        failures = 0
        retryAt = 0L
    }

    /** [asked]: how long the server asked to be left alone, for no less than it would be and no more than three minutes. */
    fun failed(now: Long, asked: Long? = null) {
        stamps = null
        retryAt = now + minOf(MOST_MS, maxOf(10_000L shl failures, asked ?: 0L))
        failures = (failures + 1).coerceAtMost(5)
    }

    private companion object {
        /** The longest either waits. */
        const val MOST_MS = 180_000L
    }
}
