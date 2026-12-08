package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * One line of a crew's log (Phase O, `O.md` §5): everything that happens in a crew — a task spawned, started, its progress,
 * a note between agents, its spend, its report, its end — appended and never edited. A crew's state is a fold over these
 * ([CrewFold]); every reader's view is a filter of them ([CrewView]).
 *
 * [kind] is a word, not an enum: a newer build's kind is read and passed over, never a reason to read the log as nothing.
 */
@Serializable
data class CrewEntry(
    val seq: Int,
    val at: Long,
    /** A task's id, [ROOT] (the panel's conversation), [PERSON] or [SUPERVISOR]. */
    val from: String,
    /** Whom it is for: a task's id, [ROOT], [PERSON], or empty for everyone. */
    val to: String = "",
    val kind: String,
    val text: String = "",
    /** On [SPAWNED]: the task's role and its parent. */
    val role: String? = null,
    val parent: String? = null,
    /** On [SPAWNED]: the rounds of tools it may take. */
    val steps: Int? = null,
    /** On [ENDED]: done, failed or cancelled. */
    val state: String? = null,
    /** On [SPENT]: one call's use. */
    val input: Long = 0,
    val output: Long = 0,
    val cacheRead: Long = 0,
    val cacheWrite: Long = 0,
    val costUsd: Double? = null,
    /** On [SPAWNED] (O.2b): the lane it runs in — its kind and its connection's id — so a resume runs where it began. */
    val lane: String? = null,
    /** On [SPAWNED] (O.3c): the model its route resolved to when it started — what it ran on, said once. */
    val model: String? = null,
    /** On [SPAWNED] (O.4a): what it claimed ("write playbook:d1"), so a resume claims the same. */
    val claims: List<String>? = null,
    /**
     * On [SPENT] and [ENDED] (2026-12): the model the provider said answered — not the setting, which [model] says. Null
     * when it never said, and on every entry written before this build.
     */
    val served: String? = null,
    /**
     * On [ROOT_IDLE] and the run's [BUDGET] end (G1, 2026-12): why the root's run ended — its work done, the person's Stop, an
     * error, the budget, or the supervisor's no-change stop or cap ([CrewCarryOn]). Null when nothing said, and on every entry
     * written before this build.
     */
    val why: String? = null,
) {
    companion object {
        const val ROOT = "root"
        const val PERSON = "person"
        const val SUPERVISOR = "supervisor"

        const val SPAWNED = "spawned"
        const val STARTED = "started"
        const val PROGRESS = "progress"
        const val NOTE = "note"
        const val SPENT = "spent"
        const val REPORT = "report"
        const val ENDED = "ended"

        /** O.4a: its claims taken ([text] says which), waited for ([CONFLICT], [text] says why), let go at its end. */
        const val CLAIMED = "claimed"
        const val CONFLICT = "conflict"
        const val RELEASED = "released"

        /** O.2: the crew's [RunProfile], its first entry ([text] is the profile as JSON), so a restart reads the same limits. */
        const val PROFILE = "profile"

        /** O.2: its budget asked about ([state] [ASKED], then [GOING_ON]) or spent ([state] [STOPPED]); [text] says it in words. */
        const val BUDGET = "budget"
        const val ASKED = "asked"
        const val GOING_ON = "going-on"
        const val STOPPED = "stopped"
        /** O.2b: a budget's question the app closed under, never answered: asked again if it still stands. */
        const val CLOSED = "closed"

        /** The crew's run is over: its root answered and no task works; the conversation goes on as an ordinary one. */
        const val OVER = "over"

        /** O.2b: a task taken up again after the app was closed under it, from its transcript. */
        const val RESUMED = "resumed"

        /** O.2b: a task's work begins a part ([text] names it); a resume starts again at the last part's start. */
        const val PART = "part"

        /** O.2b: the app was alive and the crew working, once a minute while a budgeted crew works: its clock's evidence. */
        const val ALIVE = "alive"

        /** O.2b: a task's transcript passed its cap: it can no longer be resumed, only started again. */
        const val TRANSCRIPT_FULL = "transcript-full"

        /** O.2b: the root (the panel's conversation) answering, and done: its share of the working clock. */
        const val ROOT_BUSY = "root-busy"
        const val ROOT_IDLE = "root-idle"

        /** O.2b: the root waiting on its agents (agent_wait), and awake again: their time counts, its own wait does not. */
        const val ROOT_WAITING = "root-waiting"
        const val ROOT_WOKE = "root-woke"

        /** O.2b: a task waiting on the person in the Questions tray ([text] the question), and its answer ([to] the task). */
        const val WAITING = "waiting"
        const val ANSWERED = "answered"

        const val DONE = "done"
        const val FAILED = "failed"
        const val CANCELLED = "cancelled"
    }
}

/** A crew's log as a file: one entry a line (`<data>/ai/crews/<id>/log.jsonl`). */
object CrewLog {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false; explicitNulls = false }

    const val FOLDER = "crews"

    /**
     * A crew's file for one run of the app, named by when it began (O.1's review: every launch numbered from 1 again into
     * one file, so reading it back merged different tasks): `crews/<conversation>/log-<started>.jsonl`.
     */
    fun file(started: Long): String = "log-$started.jsonl"

    fun line(entry: CrewEntry): String = json.encodeToString(CrewEntry.serializer(), entry)

    /** Every line that reads as an entry, in order; a line that does not (a torn last write) is passed over. */
    fun read(text: String): List<CrewEntry> = text.lineSequence()
        .filter { it.isNotBlank() }
        .mapNotNull { runCatching { json.decodeFromString(CrewEntry.serializer(), it) }.getOrNull() }
        .toList()
}
