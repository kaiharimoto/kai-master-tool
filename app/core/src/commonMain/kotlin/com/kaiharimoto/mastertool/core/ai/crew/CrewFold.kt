package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.Usage

/** Where a task stands, read off its crew's log (`O.md` §4.1) — never stored beside it. */
enum class TaskState(val word: String) {
    QUEUED("waiting its turn"),
    RUNNING("working"),
    DONE("done"),
    FAILED("failed"),
    CANCELLED("cancelled"),

    /** Begun and never ended: the app closed under it. */
    STOPPED("stopped");

    val ended: Boolean get() = this == DONE || this == FAILED || this == CANCELLED || this == STOPPED
}

/** One task as the log tells it. */
data class TaskView(
    val id: String,
    val parent: String,
    val role: String,
    val brief: String,
    val steps: Int,
    val state: TaskState,
    /** Its latest line of progress. */
    val progress: String = "",
    val spent: Usage = Usage(),
    /** Its last words: the report, once it ended. */
    val report: String = "",
    /** Why it failed or was cancelled. */
    val why: String = "",
    val spawnedAt: Long = 0,
    val endedAt: Long? = null,
    /** O.2b: the lane it runs in (its kind and connection), from its spawn. */
    val lane: String = "",
    /** O.3c: the model its route resolved to when it started; empty before routes, or on the connection's default. */
    val model: String = "",
    /** The model the provider last said answered it (2026-12); empty until one said. */
    val served: String = "",
    /** O.2b: the part it last began, where a resume starts again. */
    val part: String = "",
    /** O.2b: false once its transcript passed its cap. */
    val resumable: Boolean = true,
    /** O.2b: the question it waits on in the Questions tray, or null. */
    val waitingOn: String? = null,
    /** O.4a: what it claimed, and what it waits for before it can begin ("playbook:d1 is being written by …"). */
    val claims: List<String> = emptyList(),
    val waitingFor: String? = null,
)

/** A crew's state at one moment: its tasks in the order they were spawned, and what all of them spent. */
data class CrewSnapshot(
    val tasks: List<TaskView> = emptyList(),
    val spent: Usage = Usage(),
    val lastSeq: Int = 0,
    /** O.2: the profile it runs under, when it was started with one. */
    val profile: RunProfile? = null,
    /** O.2: its budget's words when spent ("Its budget of 30 minutes is spent."), else null. */
    val limit: String? = null,
    /** O.2: the budget's question, while it waits for the person. */
    val asking: String? = null,
    /** O.2: what was spent after the budget's stop, while the tasks wrote their reports: said beside the stop, never hidden. */
    val overrun: Usage = Usage(),
    /** O.2: when the crew began under its profile, for a clock budget's share. */
    val begunAt: Long = 0L,
    /** O.2: a call spent with no price: a dollar budget cannot be counted. */
    val unpriced: Boolean = false,
    /** O.2: the time the crew waited on the person's answer to the budget's question, which its clock does not count. */
    val pausedMs: Long = 0L,
    /** O.2: the crew's run is over: its budget is read no more. */
    val over: Boolean = false,
    /** Why it is over, when its log says (G1, [CrewEntry.why]). */
    val overWhy: String? = null,
) {

    fun task(id: String): TaskView? = tasks.firstOrNull { it.id == id }

    val active: List<TaskView> get() = tasks.filter { !it.state.ended }

    fun children(id: String): List<TaskView> = tasks.filter { it.parent == id }

    /** How far [id] is from the root: a task the root started is 1. */
    fun depth(id: String): Int {
        var d = 0
        var at: String? = id
        while (at != null && at != CrewEntry.ROOT && d <= tasks.size) {
            at = task(at)?.parent
            d++
        }
        return d
    }

    companion object {
        val EMPTY = CrewSnapshot()
    }
}

/** A crew's log folded into its state (`O.md` §5.2: one log, many views). Pure. */
object CrewFold {
    /**
     * [live]: the crew is running in this app now. Read back later ([live] false), a task begun and never ended is
     * [TaskState.STOPPED] — the app closed under it.
     */
    fun fold(entries: List<CrewEntry>, live: Boolean = true): CrewSnapshot {
        val tasks = LinkedHashMap<String, TaskView>()
        var spent = Usage()
        var last = 0
        var profile: RunProfile? = null
        var limit: String? = null
        var asking: String? = null
        var overrun = Usage()
        var begunAt = 0L
        var unpriced = false
        var pausedMs = 0L
        var askedAt = 0L
        var over = false
        var overWhy: String? = null
        for (e in entries) {
            last = maxOf(last, e.seq)
            when (e.kind) {
                CrewEntry.SPAWNED -> tasks[e.from] = TaskView(
                    id = e.from,
                    parent = e.parent ?: CrewEntry.ROOT,
                    role = e.role.orEmpty(),
                    brief = e.text,
                    steps = e.steps ?: 0,
                    state = TaskState.QUEUED,
                    spawnedAt = e.at,
                    lane = e.lane.orEmpty(),
                    model = e.model.orEmpty(),
                    claims = e.claims.orEmpty(),
                )
                CrewEntry.STARTED -> tasks.update(e.from) { it.copy(state = TaskState.RUNNING) }
                CrewEntry.CONFLICT -> tasks.update(e.from) { it.copy(waitingFor = e.text) }
                CrewEntry.CLAIMED -> tasks.update(e.from) { it.copy(waitingFor = null) }
                CrewEntry.RESUMED -> tasks.update(e.from) { it.copy(state = TaskState.RUNNING, why = "", endedAt = null) }
                CrewEntry.PART -> tasks.update(e.from) { it.copy(part = e.text) }
                CrewEntry.TRANSCRIPT_FULL -> tasks.update(e.from) { it.copy(resumable = false) }
                CrewEntry.WAITING -> tasks.update(e.from) { it.copy(waitingOn = e.text) }
                CrewEntry.ANSWERED -> tasks.update(e.to) { it.copy(waitingOn = null) }
                CrewEntry.PROGRESS -> tasks.update(e.from) { it.copy(progress = e.text) }
                CrewEntry.SPENT -> {
                    val u = Usage(e.input, e.output, e.cacheRead, e.cacheWrite, e.costUsd)
                    spent += u
                    if (limit != null) overrun += u
                    if (e.costUsd == null && e.input + e.output + e.cacheRead + e.cacheWrite > 0) unpriced = true
                    tasks.update(e.from) { it.copy(spent = it.spent + u, served = e.served ?: it.served) }
                }
                CrewEntry.REPORT -> tasks.update(e.from) { it.copy(report = e.text) }
                CrewEntry.ENDED -> tasks.update(e.from) {
                    it.copy(
                        served = e.served ?: it.served,
                        state = when (e.state) {
                            CrewEntry.DONE -> TaskState.DONE
                            CrewEntry.CANCELLED -> TaskState.CANCELLED
                            CrewEntry.STOPPED -> TaskState.STOPPED
                            else -> TaskState.FAILED
                        },
                        why = if (e.state == CrewEntry.DONE) "" else e.text,
                        endedAt = e.at,
                        waitingOn = null,
                    )
                }
                CrewEntry.PROFILE -> {
                    profile = RunProfile.decode(e.text)
                    begunAt = e.at
                }
                CrewEntry.BUDGET -> {
                    if (asking != null && e.state != CrewEntry.ASKED) pausedMs += (e.at - askedAt).coerceAtLeast(0)
                    when (e.state) {
                        CrewEntry.ASKED -> {
                            asking = e.text
                            askedAt = e.at
                        }
                        CrewEntry.STOPPED -> {
                            asking = null
                            limit = e.text
                        }
                        CrewEntry.OVER -> {
                            asking = null
                            over = true
                            overWhy = e.why
                        }
                        else -> asking = null
                    }
                }
                else -> Unit // a note, or a kind of a newer build's: nothing to fold
            }
        }
        val views = tasks.values.map { if (!live && !it.state.ended) it.copy(state = TaskState.STOPPED) else it }
        return CrewSnapshot(views, spent, last, profile, limit, if (live) asking else null, overrun, begunAt, unpriced, pausedMs, over, overWhy)
    }

    private inline fun LinkedHashMap<String, TaskView>.update(id: String, change: (TaskView) -> TaskView) {
        get(id)?.let { put(id, change(it)) }
    }
}

/** What each reader of a crew's log is shown (`O.md` §5.2–5.3). */
object CrewView {
    /** [id]'s inbox after [after]: notes sent to it, and its children's reports and ends. */
    fun inbox(entries: List<CrewEntry>, id: String, after: Int): List<CrewEntry> =
        entries.filter { it.seq > after && it.to == id && it.kind in INBOX }

    private val INBOX = setOf(CrewEntry.NOTE, CrewEntry.REPORT, CrewEntry.ENDED)

    /** What a tool's answer carries when its caller has unread messages: the only way they reach an agent mid-run. */
    fun footer(unread: Int): String = when (unread) {
        0 -> ""
        1 -> "\n\n(1 new message: agent_inbox to read it.)"
        else -> "\n\n($unread new messages: agent_inbox to read them.)"
    }
}
