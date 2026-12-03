package com.kaiharimoto.mastertool.core.ai.swarm

/**
 * What a campaign's loop decides on the desk, taken out of the loop so it is tested (Phase X, `X.md` §9, §11; the X.2 review):
 * whether a campaign is taken up at launch, whether a failed unit's connection is out, how long a loop backs off after
 * failing, and whether it may take another step. Pure; the desk's `SwarmCampaigns` only acts on what this says.
 */
object CampaignDecisions {
    /** What the desk does with one campaign at launch. */
    enum class AtLaunch { RUN, LEAVE, PAUSE }

    /**
     * At launch: a stopped or paused campaign is left; a running one made on another desk (a backup restored, a folder copied)
     * is paused for the person's Start, never run from a file; otherwise it runs. Only one instance of the app runs any
     * ([holdsLock]); a second runs none.
     */
    fun atLaunch(state: String, madeOn: String, thisDesk: String, holdsLock: Boolean): AtLaunch = when {
        !holdsLock -> AtLaunch.LEAVE
        state != Campaign.RUNNING -> AtLaunch.LEAVE
        madeOn.isNotBlank() && madeOn != thisDesk -> AtLaunch.PAUSE
        else -> AtLaunch.RUN
    }

    /** The units a launch queues again: running in the log, and not already at work in this process. */
    fun requeue(running: List<UnitView>, atWork: Set<String>): List<UnitView> = running.filter { it.unit !in atWork && it.draft !in atWork }

    /**
     * How a unit's end reads for its connection (§9), **from typed signals only** — never from the words of a model:
     * an HTTP status the provider answered with, the time `StudyRetry` waited on a limit, and whether the unit's own budget
     * (the swarm's clock) ended it, which is the unit's, never the connection's.
     */
    data class Ended(
        /** The HTTP status of the provider's last refusal, when the backend gave one; null otherwise. */
        val status: Int? = null,
        /** How long the unit waited out a limit before it ended. */
        val waitedMs: Long = 0,
        /** The unit's own budget cut it (its clock ran out): the unit's limit, never the connection's. */
        val ownBudget: Boolean = false,
        /** The connection's own spending limit refused it (a typed refusal, never words). */
        val spent: Boolean = false,
    )

    fun outage(e: Ended): Failover.Out? = when {
        e.ownBudget -> null
        e.status == 401 || e.status == 403 -> Failover.Out.KEY
        e.spent -> Failover.Out.SPENT
        e.status == 429 || e.status == 529 -> Failover.Out.LIMIT
        else -> Failover.out(e.waitedMs, spent = false, keyRefused = false)
    }

    /** The HTTP status a failure names as a status — "HTTP 429", "status 403", "429 Too Many Requests" — never a number in prose. */
    fun status(failure: String): Int? {
        STATUS.find(failure)?.let { m -> return m.groupValues.drop(1).firstOrNull { it.isNotEmpty() }?.toIntOrNull() }
        return null
    }

    private val STATUS = Regex("(?i)(?:\\bhttp(?:/[0-9.]+)?\\s*|\\bstatus(?:\\s*code)?[:= ]\\s*)([1-5][0-9]{2})\\b|^\\s*([1-5][0-9]{2})\\s+[A-Z][a-z]")

    /** How long a campaign's loop waits after [failures] failed steps in a row: doubling from a tick, capped at an hour. */
    fun backoffMs(failures: Int, tickMs: Long): Long {
        if (failures <= 0) return tickMs
        val shift = (failures - 1).coerceAtMost(12)
        return (tickMs shl shift).coerceAtMost(MAX_BACKOFF_MS).coerceAtLeast(tickMs)
    }

    const val MAX_BACKOFF_MS = 60L * 60_000L

    /** Whether a loop may take its next step: the campaign running, Heavy Swarm on and Ai on — read at every step. */
    fun mayStep(state: String, heavySwarm: Boolean, aiEnabled: Boolean): Boolean = state == Campaign.RUNNING && heavySwarm && aiEnabled

    /** Whether a loop should end (rather than wait): stopped, or a switch off. */
    fun ends(state: String, heavySwarm: Boolean, aiEnabled: Boolean): Boolean = state == Campaign.STOPPED || !heavySwarm || !aiEnabled

    /** A failure's words as the log keeps them: one line, capped. */
    fun why(words: String?): String = words.orEmpty().replace('\n', ' ').replace('\r', ' ').trim().take(WHY_CHARS)

    const val WHY_CHARS = 300
}
