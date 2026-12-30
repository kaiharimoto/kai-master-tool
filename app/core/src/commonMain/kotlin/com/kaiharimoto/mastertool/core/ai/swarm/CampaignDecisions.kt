package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.crew.CrewFailure
import com.kaiharimoto.mastertool.core.ai.web.OneLine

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
        /** The HTTP status of the provider's last refusal, when its words carry one as a status; null otherwise. */
        val status: Int? = null,
        /** How long the connection has stayed busy, across its units, when this one ended busy. */
        val waitedMs: Long = 0,
        /** The unit's own budget (the swarm's clock) ended it: the unit's limit, never the connection's. */
        val ownBudget: Boolean = false,
        /** The connection's own spending limit refused it (a typed refusal, never words). */
        val spent: Boolean = false,
        /** The backend said the key was refused (`AgentEvent.Failed.auth`, kept by `CrewFailure`). */
        val keyRefused: Boolean = false,
        /** The backend said it stayed busy past its retries (`retryable`, kept by `CrewFailure`). */
        val busy: Boolean = false,
    ) {
        /** Busy or rate-limited by the provider: the connection may answer again later. */
        val limited: Boolean get() = busy || status == 429 || status == 529
    }

    /** [failure] (a unit's task's words) read for its typed signals, with how long its connection has been busy. */
    fun ended(failure: String, ownBudget: Boolean, busySinceMs: Long?, now: Long): Ended {
        val status = status(failure)
        val busy = CrewFailure.busy(failure)
        val limited = busy || status == 429 || status == 529
        return Ended(
            status = status, ownBudget = ownBudget, spent = status == NO_CREDIT, keyRefused = CrewFailure.keyRefused(failure), busy = busy,
            waitedMs = if (limited && busySinceMs != null) (now - busySinceMs).coerceAtLeast(0) else 0,
        )
    }

    /**
     * The connection out, or null (§9): a refused key at once; a limit only once the connection has stayed busy past
     * [Failover.PATIENCE_MS] — before that the unit is queued again on it ([retryLater]). Never from a model's words.
     */
    fun outage(e: Ended): Failover.Out? = when {
        e.ownBudget -> null
        e.keyRefused || e.status == 401 || e.status == 403 -> Failover.Out.KEY
        e.spent -> Failover.Out.SPENT
        e.limited -> Failover.out(e.waitedMs, spent = false, keyRefused = false)
        else -> null
    }

    /** The status that says nothing is left to pay with: waiting mends it for nobody, so the unit moves at once (B483). */
    private const val NO_CREDIT = 402

    /** A limited connection not yet waited out: the unit goes back in the queue, its draft carried, on the same order. */
    fun retryLater(e: Ended): Boolean = !e.ownBudget && e.limited && outage(e) == null

    /**
     * The HTTP status a failure names as a status — "HTTP 429", "status 403", "429 Too Many Requests", Anthropic's own
     * "Anthropic answered 529: …", Claude Code's "API Error: 529" — never a number in prose.
     */
    fun status(failure: String): Int? {
        val m = STATUS.find(failure) ?: return null
        return m.groupValues.drop(1).firstOrNull { it.isNotEmpty() }?.toIntOrNull()
    }

    private val STATUS = Regex(
        "(?i)(?:\\bhttp(?:/[0-9.]+)?\\s*|\\bstatus(?:\\s*code)?[:= ]\\s*)([1-5][0-9]{2})\\b|^\\s*([1-5][0-9]{2})\\s+[A-Z][a-z]|\\b(?:Anthropic|OpenAI|The provider) answered ([1-5][0-9]{2})\\b|\\bAPI Error[: (]{1,3}([1-5][0-9]{2})\\b",
    )

    /**
     * Whether a unit's end pauses its campaign for the person (the on-path review): a unit that could not start (its crew
     * refused it) or a provider's 400 or 404 (a request it will never accept, a model it does not have) would fail the same
     * way on every relaunch there. That connection is passed over for a while and the unit goes on with the next; with no other
     * left the campaign pauses, the reason said, never relaunched into the same refusal every tick (B1378).
     */
    fun pauses(failure: String): Boolean {
        if (failure.startsWith(COULD_NOT_START)) return true
        val s = status(failure)
        return s == 400 || s == 404
    }

    /**
     * Whether a unit's end is no end of its work: Ai was turned off or its connection removed under it (B1335). It is queued again
     * with its draft, as one stopped with its campaign is. [failure] begins with the app's own words, never a model's.
     */
    fun cutOff(failure: String): Boolean = HeldBackend.ends(failure)

    /** How a unit that could not start says so: what [pauses] reads, typed by the desk, never a model's words. */
    const val COULD_NOT_START = "The unit could not start"

    /** What the person is told as the last connection that could do [campaign]'s units' work refused them. */
    fun pausedNote(campaign: String, connection: String, failure: String): String =
        "$campaign is paused, since no connection is left for its work: $connection refused it (${OneLine.flat(failure)})."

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
