package com.kaiharimoto.mastertool.core.ai.crew

/**
 * How a crew task's failure is worded when its backend said why in a typed way (Heavy Swarm's review): the loop's
 * `AgentEvent.Failed` carries `auth` (the key was refused) and `retryable` (busy, rate-limited or unreachable past its
 * retries). The crew keeps those as a fixed opening of the task's words, so code that reads a task's end — a campaign's
 * failover — reads the backend's own flags, never a model's text.
 */
object CrewFailure {
    const val KEY = "The connection refused its key: "
    const val BUSY = "The connection stayed busy: "

    /** [message] with the typed reason in front, once. */
    fun word(message: String, auth: Boolean, retryable: Boolean): String = when {
        auth && !message.startsWith(KEY) -> KEY + message
        retryable && !auth && !message.startsWith(BUSY) -> BUSY + message
        else -> message
    }

    fun keyRefused(why: String): Boolean = why.startsWith(KEY)

    fun busy(why: String): Boolean = why.startsWith(BUSY)
}
